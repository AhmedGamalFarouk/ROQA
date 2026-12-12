use crate::pins::{self, Pins};
use crate::sort;
use crate::window_model::{Identity, WindowKey, WindowModel};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Globalization::{
        GetLocaleInfoW, GetUserDefaultUILanguage, LOCALE_IREADINGLAYOUT, LOCALE_RETURN_NUMBER,
    },
    System::Threading::GetCurrentProcessId,
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
            VIRTUAL_KEY, VK_D, VK_LWIN, VK_S, VK_TAB,
        },
        Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::{
            GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
            HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
            SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SetForegroundWindow, SetWindowPos, ShowWindowAsync, WM_CLOSE, WS_EX_TOPMOST,
        },
    },
};
use windows::core::{HSTRING, PCWSTR};

/// Dock geometry in DIPs. Slots are the app groups, in `items` order.
pub const SLOT_DIPS: i32 = 56;
pub const PAD_DIPS: i32 = 8;
pub const ICON_DIPS: i32 = 40;
pub const HEIGHT_DIPS: i32 = 64;
/// The bar's corner radius: a capsule, half the bar's height (the floating bar's, and the attached dock's top corners).
pub const RADIUS_DIPS: i32 = HEIGHT_DIPS / 2;

/// A title-derived indicator. Counts saturate at 100, displayed as 99+.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Badge {
    #[default]
    None,
    Dot,
    Count(u8),
}

/// Only edge tokens are interpreted, avoiding numbers embedded in ordinary titles.
fn title_badge(title: &str) -> Badge {
    let title = title.trim();
    let mut badge = Badge::None;
    if title.starts_with('?') || title.ends_with('?') {
        badge = Badge::Dot;
    }
    for (open, close) in [('(', ')'), ('[', ']')] {
        let token = if let Some(rest) = title.strip_prefix(open) {
            rest.split_once(close).map(|(value, _)| value)
        } else if let Some(rest) = title.strip_suffix(close) {
            rest.rsplit_once(open).map(|(_, value)| value)
        } else {
            None
        };
        if let Some(token) = token {
            let (digits, plus) = token
                .strip_suffix('+')
                .map_or((token, false), |v| (v, true));
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                let value = digits
                    .bytes()
                    .fold(0u8, |n, b| n.saturating_mul(10).saturating_add(b - b'0'))
                    .min(100);
                if value > 0 {
                    badge = badge.max(Badge::Count(if plus && value >= 99 { 100 } else { value }));
                }
            }
        }
    }
    badge
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockItem {
    pub identity: Identity,
    pub executable: Option<String>,
    pub windows: Vec<WindowKey>,
    pub active: bool,
    pub badge: Badge,
    pub members: Vec<DockItem>,
    /// A recently closed app, kept faded at the end until it opens again (`with_recent`); never stored.
    pub recent: bool,
}

/// How many recently closed apps the dock keeps.
const RECENT: usize = 3;

/// Apps that closed since `before` (unpinned, launchable, with no window left on any desktop) go to the front of
/// `recent`, which keeps `RECENT`; an app back on the dock, pinned or hidden leaves it. The rest end `items`, faded.
pub fn with_recent(
    items: &mut Vec<DockItem>,
    recent: &mut Vec<DockItem>,
    before: &[DockItem],
    pins: &Pins,
    model: &WindowModel,
) {
    let same = |a: &DockItem, b: &DockItem| {
        a.identity == b.identity || (a.executable.is_some() && a.executable == b.executable)
    };
    for item in before {
        if item.windows.is_empty()
            || !item.members.is_empty()
            || pins::launch_target(&item.identity).is_none()
            || model.windows.iter().any(|w| w.identity == item.identity)
            || items.iter().any(|now| same(now, item))
        {
            continue;
        }
        recent.retain(|old| !same(old, item));
        recent.insert(
            0,
            DockItem {
                windows: Vec::new(),
                active: false,
                badge: Badge::None,
                recent: true,
                ..item.clone()
            },
        );
    }
    recent.truncate(RECENT);
    recent.retain(|old| {
        !items.iter().any(|now| same(now, old))
            && pinned_as(old, pins).is_none()
            && !pins.hides(&old.identity, old.executable.as_deref())
    });
    items.extend(recent.iter().cloned());
}

/// One item per real catalog group, in stable identity order. No placeholder rows. With `desktop_only`, a
/// window on another virtual desktop does not count (and a group with no other window disappears).
pub fn items(model: &WindowModel, desktop_only: bool) -> Vec<DockItem> {
    let mut items: Vec<DockItem> = Vec::new();
    let mut windows: Vec<_> = model
        .windows
        .iter()
        .filter(|window| window.current_desktop || !desktop_only)
        .collect();
    sort::by(&mut windows, |a, b| {
        (&a.identity, a.key).cmp(&(&b.identity, b.key))
    });
    for window in windows {
        match items.last_mut() {
            Some(item) if item.identity == window.identity => {
                item.windows.push(window.key);
                item.active |= window.foreground;
                item.badge = item.badge.max(title_badge(&window.title));
                if item.executable.is_none() {
                    item.executable.clone_from(&window.executable);
                }
            }
            _ => items.push(DockItem {
                identity: window.identity.clone(),
                executable: window.executable.clone(),
                windows: vec![window.key],
                active: window.foreground,
                badge: title_badge(&window.title),
                recent: false,
                members: Vec::new(),
            }),
        }
    }
    items
}

/// Pins first, in pin order (running group or a launcher with no windows), then unpinned groups in `items` order.
/// An `Executable` pin also claims a group whose AUMID identity has the same exe, so a pin survives that upgrade.
/// With no pins this equals `items(model, desktop_only)`. A pin with no window left on this desktop stays, as a launcher.
pub fn items_with_pins(model: &WindowModel, pins: &Pins, desktop_only: bool) -> Vec<DockItem> {
    let mut running: Vec<Option<DockItem>> = items(model, desktop_only)
        .into_iter()
        .filter(|item| !pins.hides(&item.identity, item.executable.as_deref()))
        .map(Some)
        .collect();
    let find = |running: &[Option<DockItem>], matches: &dyn Fn(&DockItem) -> bool| {
        running
            .iter()
            .position(|item| item.as_ref().is_some_and(matches))
    };
    let mut merged = Vec::with_capacity(pins.items().len() + running.len());
    for pin in pins.items() {
        let found = find(&running, &|item| item.identity == *pin).or_else(|| match pin {
            Identity::Executable(path) => {
                find(&running, &|item| item.executable.as_deref() == Some(path))
            }
            _ => None,
        });
        merged.push(
            found
                .and_then(|at| running[at].take())
                .unwrap_or_else(|| DockItem {
                    identity: pin.clone(),
                    executable: match pin {
                        Identity::Executable(path) => Some(path.clone()),
                        _ => None,
                    },
                    windows: Vec::new(),
                    active: false,
                    badge: Badge::None,
                    recent: false,
                    members: Vec::new(),
                }),
        );
    }
    merged.extend(running.into_iter().flatten());
    if !pins.has_folders() {
        return merged;
    }
    let other_desktops = if desktop_only {
        items(model, false)
    } else {
        Vec::new()
    };
    let mut folded = Vec::with_capacity(merged.len());
    let mut claimed = Vec::new();
    for item in &merged {
        let pin = pinned_as(item, pins);
        if pin.as_ref().is_some_and(|pin| claimed.contains(pin)) {
            continue;
        }
        if let Some(folder) = pin.as_ref().and_then(|pin| pins.folder(pin)) {
            let members: Vec<_> = folder
                .members
                .iter()
                .filter_map(|identity| {
                    merged
                        .iter()
                        .find(|item| pinned_as(item, pins).as_ref() == Some(identity))
                        .cloned()
                        .map(|member| {
                            if member.windows.is_empty() {
                                other_desktops
                                    .iter()
                                    .find(|running| {
                                        pinned_as(running, pins).as_ref() == Some(identity)
                                    })
                                    .cloned()
                                    .unwrap_or(member)
                            } else {
                                member
                            }
                        })
                })
                .collect();
            claimed.extend(folder.members.iter().cloned());
            let mut tile = item.clone();
            tile.identity = pin.unwrap_or_else(|| item.identity.clone());
            tile.windows = members
                .iter()
                .flat_map(|item| item.windows.iter().copied())
                .collect();
            tile.active = members.iter().any(|item| item.active);
            tile.badge = members
                .iter()
                .map(|item| item.badge)
                .max()
                .unwrap_or_default();
            tile.members = members;
            folded.push(tile);
        } else {
            folded.push(item.clone());
        }
    }
    folded
}

/// Taskbar-style buttons beside the app slots (features D2). Start, Search and Task View sit left of the
/// slots; quick settings, the hidden-icons chevron and the show-desktop pill sit at the right end.
const BTN_DIPS: i32 = 44;
/// The Timer tile: wide enough for `59:59`, and for `h:mm:ss` once an hour or more is left.
pub const TIMER_DIPS: u16 = 86;
pub const TIMER_LONG_DIPS: u16 = 96;
const SEP_DIPS: i32 = 8;
/// The extra room, with a hairline in it, between the tail's sets.
const GROUP_DIPS: i32 = 10;
/// The show-desktop cell: a full button plus the end pad. Its pill hugs the dock's end and the click target runs
/// to the edge.
const STRIP_DIPS: i32 = BTN_DIPS + PAD_DIPS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Start,
    Search,
    TaskView,
    Desktop,
    /// Volume, Wi-Fi, Bluetooth and power mode in ROQA's own popover.
    Quick,
    /// The Recycle Bin and the drives, in ROQA's own popup.
    Places,
    /// Windows' own hidden-icons flyout, opened with Win+B and Enter and set beside the button.
    Tray,
    /// Connected wireless-device battery reports. Always present; no stored setting.
    Battery,
    /// AI plan limits: hover or a click shows them, the Refresh row reads. Shown by the Limits switch; no button key.
    Limits,
    /// Today's moon phase; hover or a click shows the moon's popup. Shown by "Moon on the dock"; no button key.
    Moon,
    /// The master volume and one brightness slider per monitor, in a hover popup. Shown by "Volume on the dock" and
    /// "Brightness on the dock"; no button key.
    Volume,
    Brightness,
    /// ROQA's own Settings: a cog after the chevron. Always present; no stored setting.
    Settings,
    /// Hides the dock like the Dock shortcut. Always present; no stored setting. Rides on `Buttons::settings`.
    Hide,
    Weather,
    Prayer,
    Calendar,
    Water,
    System,
    Timer,
    /// Opens the Weather, Prayer, Calendar, Water and System tiles together (`Buttons::group`).
    Group,
}
impl Button {
    pub const WIDGETS: [Self; 6] = [
        Self::Weather,
        Self::Prayer,
        Self::Calendar,
        Self::Water,
        Self::System,
        Self::Timer,
    ];

    /// The tail set: 0 glanceable readings, 1 device controls, 2 Windows shortcuts and Settings.
    fn set(self) -> u8 {
        match self {
            Button::Limits
            | Button::Quick
            | Button::Volume
            | Button::Brightness
            | Button::Battery => 1,
            Button::Tray | Button::Settings | Button::Hide | Button::Desktop => 2,
            _ => 0,
        }
    }

    pub fn widget(self) -> Option<usize> {
        self.index()
            .checked_sub(Self::Weather.index())
            .filter(|&index| index < Self::WIDGETS.len())
    }
    /// The buttons a switch elsewhere shows, after the configurable ones.
    pub const EXTRA: [Button; 8] = [
        Button::Battery,
        Button::Limits,
        Button::Moon,
        Button::Volume,
        Button::Brightness,
        Button::Settings,
        Button::Hide,
        Button::Group,
    ];
    /// Configurable buttons; Battery is fixed and never stored.
    pub const ALL: [Button; 7] = [
        Button::Start,
        Button::Search,
        Button::TaskView,
        Button::Desktop,
        Button::Quick,
        Button::Places,
        Button::Tray,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    /// Settings store key.
    pub fn key(self) -> &'static str {
        [
            "dbstart", "dbsearch", "dbtask", "dbdesk", "dbquick", "dbplaces", "dbtray",
        ][self.index()]
    }
    /// The keys a click sends: the Windows key alone opens Start; the rest are shell shortcuts. None for the
    /// tray chevron, quick settings and places, which open their own popups.
    pub fn keys(self) -> Option<&'static [VIRTUAL_KEY]> {
        match self {
            Button::Start => Some(&[VK_LWIN]),
            Button::Search => Some(&[VK_LWIN, VK_S]),
            Button::TaskView => Some(&[VK_LWIN, VK_TAB]),
            Button::Desktop => Some(&[VK_LWIN, VK_D]),
            Button::Quick
            | Button::Places
            | Button::Tray
            | Button::Battery
            | Button::Limits
            | Button::Moon
            | Button::Volume
            | Button::Brightness
            | Button::Settings
            | Button::Hide
            | Button::Weather
            | Button::Prayer
            | Button::Calendar
            | Button::Water
            | Button::System
            | Button::Timer
            | Button::Group => None,
        }
    }
}

/// Which buttons are on, and the dock's reading direction. Default: Start, Search, quick settings, the hidden-icons chevron and show-desktop; Task View off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buttons {
    pub shown: [bool; 7],
    pub battery: bool,
    /// The Settings cog; the host always sets it.
    pub settings: bool,
    pub limits: bool,
    /// The moon button with today's phase as its icon draws it: lit share in percent and the lit limb on the
    /// right; `None` with the switch off.
    pub moon: Option<(u8, bool)>,
    /// The volume and brightness buttons.
    pub volume: bool,
    pub brightness: bool,
    pub widgets: [bool; 6],
    /// The group button takes this tile's place; `widgets` then leaves the grouped tiles out.
    pub group: Option<Button>,
    /// The Timer tile's width in DIPs: 0 to `TIMER_DIPS` (or `TIMER_LONG_DIPS`) while its chip grows or leaves.
    pub timer_dips: u16,
    /// The width that tile grows to (`TIMER_DIPS`, or `TIMER_LONG_DIPS` for an hour or more): `fit_widgets`
    /// reserves it at once, so the room is right before the first DIP grows.
    pub timer_full: u16,
    /// Mirrored for a right-to-left UI language: the dock runs from the right edge, as the taskbar does.
    /// The host sets it from the system; it is not a stored setting.
    pub rtl: bool,
    /// App slots to centre in a bar wider than they are; 0 leaves them at the start.
    /// The host sets it from the "Icons at the start" setting and the dock's slot count; it is not stored.
    pub centre: usize,
    /// The first app slot shown when the slots are too many to fit: the wheel scrolls it. The host clamps it
    /// (`scrolled`); it is not stored.
    pub first: usize,
}
impl Buttons {
    #[cfg(test)]
    pub const NONE: Buttons = Buttons::of([false; 7]);
    pub const fn of(shown: [bool; 7]) -> Self {
        Self {
            shown,
            battery: false,
            settings: false,
            limits: false,
            moon: None,
            volume: false,
            brightness: false,
            widgets: [false; 6],
            group: None,
            timer_dips: TIMER_DIPS,
            timer_full: TIMER_DIPS,
            rtl: false,
            centre: 0,
            first: 0,
        }
    }
    /// The first slot to show, kept so the last slot can sit at the end of the room `width_px` wide: 0 when all fit.
    pub fn scrolled(mut self, first: usize, width_px: i32, dpi: u32, slots: usize) -> Self {
        self.first = 0;
        self.first = first.min(slots.saturating_sub(visible_slots(self, width_px, dpi, slots)));
        self
    }
    pub fn fit_widgets(mut self, width: i32, dpi: u32) -> Self {
        // The Timer tile counts at its full width, so a growing chip never drops another tile or slot.
        let dips = std::mem::replace(&mut self.timer_dips, self.timer_full);
        for index in (0..self.widgets.len()).rev() {
            if width_px(self, 1, dpi) <= width {
                break;
            }
            self.widgets[index] = false;
        }
        self.timer_dips = dips;
        self
    }

    pub fn on(self, button: Button) -> bool {
        if let Some(index) = button.widget() {
            return self.widgets[index];
        }
        match button {
            Button::Battery => self.battery,
            Button::Settings | Button::Hide => self.settings,
            Button::Limits => self.limits,
            Button::Moon => self.moon.is_some(),
            Button::Volume => self.volume,
            Button::Brightness => self.brightness,
            Button::Group => self.group.is_some(),
            _ => self.shown[button.index()],
        }
    }
    /// Start, Search, Task View and Places, in that order.
    fn lead(self) -> impl Iterator<Item = Button> {
        [
            Button::Start,
            Button::Search,
            Button::TaskView,
            Button::Places,
        ]
        .into_iter()
        .filter(move |b| self.on(*b))
    }
    fn has_tail(self) -> bool {
        self.tail().next().is_some()
    }
    /// Each tail button with the extra DIPs before it: a group gap where its set (readings, controls, system)
    /// differs from the previous shown button's, none before the first.
    fn tail_gaps(self) -> impl Iterator<Item = (Button, i32)> {
        let mut before = None;
        self.tail().map(move |button| {
            let set = button.set();
            let gap = before.map_or(0, |last| if last == set { 0 } else { GROUP_DIPS });
            before = Some(set);
            (button, gap)
        })
    }
    /// Glanceable readings, device controls, then Windows shortcuts.
    fn tail(self) -> impl Iterator<Item = Button> {
        [
            Button::Weather,
            Button::Prayer,
            Button::Calendar,
            Button::Moon,
            Button::Water,
            Button::System,
            Button::Timer,
            Button::Limits,
            Button::Quick,
            Button::Volume,
            Button::Brightness,
            Button::Battery,
            Button::Tray,
            Button::Settings,
            Button::Hide,
            Button::Desktop,
        ]
        .into_iter()
        .filter_map(move |b| {
            if self.group == Some(b) {
                Some(Button::Group)
            } else {
                self.on(b).then_some(b)
            }
        })
    }
}
impl Default for Buttons {
    fn default() -> Self {
        Buttons::of([true, true, false, true, true, false, true])
    }
}

/// What a point is: an app slot or a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Slot(usize),
    Button(Button),
}
impl Hit {
    pub fn slot(self) -> Option<usize> {
        match self {
            Hit::Slot(slot) => Some(slot),
            Hit::Button(_) => None,
        }
    }
}

// The layout functions below are `#[inline(never)]`: each has many callers (paint, hit-testing, menus),
// and inlining every copy cost ~2.5 KB of release binary.

/// Cells in visual order: lead buttons, `slots` slots, tail buttons.
#[inline(never)]
pub fn cell_count(buttons: Buttons, slots: usize) -> usize {
    buttons.lead().count() + slots + buttons.tail().count()
}
#[inline(never)]
pub fn cell(buttons: Buttons, slots: usize, index: usize) -> Option<Hit> {
    let lead = buttons.lead().count();
    if index < lead {
        buttons.lead().nth(index).map(Hit::Button)
    } else if index < lead + slots {
        Some(Hit::Slot(index - lead))
    } else {
        buttons.tail().nth(index - lead - slots).map(Hit::Button)
    }
}
#[inline(never)]
pub fn cell_index(buttons: Buttons, slots: usize, hit: Hit) -> Option<usize> {
    let lead = buttons.lead().count();
    match hit {
        Hit::Slot(slot) => (slot < slots).then_some(lead + slot),
        Hit::Button(button) => match buttons.lead().position(|b| b == button) {
            Some(at) => Some(at),
            None => buttons
                .tail()
                .position(|b| b == button)
                .map(|at| lead + slots + at),
        },
    }
}

/// Whether the user's Windows display language reads right to left (Arabic, Hebrew, ...), which mirrors the
/// dock. Read once at startup: changing the display language needs a new sign-in.
pub fn system_rtl() -> bool {
    let mut layout = [0u16; 2]; // LOCALE_RETURN_NUMBER fills a DWORD
    // SAFETY: the buffer holds the DWORD the flag asks for; a language id is a valid locale id.
    let read = unsafe {
        GetLocaleInfoW(
            u32::from(GetUserDefaultUILanguage()),
            LOCALE_IREADINGLAYOUT | LOCALE_RETURN_NUMBER,
            Some(&mut layout),
        )
    };
    read > 0 && layout[0] == 1
}

/// Pixels the dock content is pushed below its window at slide `progress` (0 hidden, 1 settled): the
/// whole `height` at 0 and nothing at 1. Only the window's rows from here down are visible and hit.
pub fn slide_offset(progress: f32, height: i32) -> i32 {
    ((1.0 - progress.clamp(0.0, 1.0)) * height as f32).round() as i32
}

pub fn px(dips: i32, dpi: u32) -> i32 {
    ((i64::from(dips) * i64::from(dpi.max(1)) + 48) / 96) as i32
}

/// Window x of the first slot, and the width the tail takes at the right end (pixels).
#[inline(never)]
fn lead_px(buttons: Buttons, dpi: u32) -> i32 {
    let lead = buttons.lead().count() as i32;
    px(PAD_DIPS, dpi)
        + if lead > 0 {
            lead * px(BTN_DIPS, dpi) + px(SEP_DIPS, dpi)
        } else {
            0
        }
}
#[inline(never)]
fn tail_px(buttons: Buttons, dpi: u32) -> i32 {
    if !buttons.has_tail() {
        return px(PAD_DIPS, dpi);
    }
    px(SEP_DIPS, dpi)
        + buttons
            .tail_gaps()
            .map(|(button, gap)| {
                px(gap, dpi)
                    + if button == Button::Desktop {
                        0
                    } else {
                        cell_width(buttons, button, dpi)
                    }
            })
            .sum::<i32>()
        + px(
            if buttons.on(Button::Desktop) {
                STRIP_DIPS
            } else {
                PAD_DIPS
            },
            dpi,
        )
}

/// How far a wide bar pushes the slots right so they sit in the middle of the room between the buttons.
fn centre_px(buttons: Buttons, width_px: i32, dpi: u32) -> i32 {
    let room = width_px - lead_px(buttons, dpi) - tail_px(buttons, dpi);
    let used = px(SLOT_DIPS, dpi) * buttons.centre as i32;
    if buttons.centre == 0 {
        0
    } else {
        ((room - used) / 2).max(0)
    }
}

/// Total width in pixels, the sum of the scaled parts so no cell is clipped by rounding. With no buttons:
/// the pad, the slots and the pad.
#[inline(never)]
pub fn width_px(buttons: Buttons, slots: usize, dpi: u32) -> i32 {
    lead_px(buttons, dpi) + px(SLOT_DIPS, dpi) * slots.max(1) as i32 + tail_px(buttons, dpi)
}

/// The largest extra size of a magnified icon: 1.25x on the hovered icon.
pub const MAGNIFY: f32 = 0.25;

/// Window-pixel span `(left, width)` of a slot or button in a dock `width_px` wide.
pub fn span(buttons: Buttons, width_px: i32, dpi: u32, hit: Hit) -> (i32, i32) {
    let (left, cell) = ltr_span(buttons, width_px, dpi, hit);
    (
        if buttons.rtl {
            width_px - left - cell
        } else {
            left
        },
        cell,
    )
}

/// Window x as the left-to-right layout sees it: a mirrored dock flips pixel columns.
fn ltr_x(buttons: Buttons, x_px: i32, width_px: i32) -> i32 {
    if buttons.rtl {
        width_px - 1 - x_px
    } else {
        x_px
    }
}

/// `span` of the left-to-right layout; the others mirror it.
#[inline(never)]
/// A button's width in DIPs: a widget tile is its glyph and its short reading (`29°`, `Tue`, `3/8`, `18:04`).
fn button_dips(button: Button) -> i32 {
    match button {
        Button::Weather => 72,
        Button::Calendar => 66,
        Button::Water => 76,
        Button::Timer => TIMER_DIPS as i32,
        Button::Prayer => 124,
        _ => BTN_DIPS,
    }
}

/// The DIPs a widget tile leaves for its reading: its width less the 9 gutter, the 20 glyph and two 5 gaps.
#[cfg(test)]
pub fn reading_room(button: Button) -> i32 {
    button_dips(button) - 39
}

fn button_width(button: Button, dpi: u32) -> i32 {
    px(button_dips(button), dpi)
}

/// The Timer tile's width in DIPs for its reading (`m:ss` or `h:mm:ss`) at `grow` (0 to 1, the chip's tween).
pub fn timer_dips(long: bool, grow: f32) -> u16 {
    let full = if long { TIMER_LONG_DIPS } else { TIMER_DIPS };
    (f32::from(full) * grow.clamp(0.0, 1.0)).round() as u16
}

/// A button's cell width in pixels: the Timer tile's is the animated one in `buttons`.
fn cell_width(buttons: Buttons, button: Button, dpi: u32) -> i32 {
    if button == Button::Timer {
        px(i32::from(buttons.timer_dips), dpi)
    } else {
        button_width(button, dpi)
    }
}

fn ltr_span(buttons: Buttons, width_px: i32, dpi: u32, hit: Hit) -> (i32, i32) {
    let (btn, strip) = (px(BTN_DIPS, dpi), px(STRIP_DIPS, dpi));
    match hit {
        Hit::Slot(slot) => (
            lead_px(buttons, dpi)
                + centre_px(buttons, width_px, dpi)
                + px(SLOT_DIPS, dpi) * (slot as i32 - buttons.first as i32),
            px(SLOT_DIPS, dpi),
        ),
        Hit::Button(Button::Desktop) => (width_px - strip, strip),
        Hit::Button(button) if buttons.tail().any(|tail| tail == button) => {
            let end = if buttons.on(Button::Desktop) {
                STRIP_DIPS
            } else {
                PAD_DIPS
            };
            // Each button sits left of the tail buttons after it (all but the pill).
            let beside = buttons
                .tail_gaps()
                .skip_while(|(b, _)| *b != button)
                .skip(1)
                .map(|(next, gap)| {
                    px(gap, dpi)
                        + if next == Button::Desktop {
                            0
                        } else {
                            cell_width(buttons, next, dpi)
                        }
                })
                .sum::<i32>();
            let width = cell_width(buttons, button, dpi);
            (width_px - px(end, dpi) - width - beside, width)
        }
        Hit::Button(button) => {
            let at = buttons.lead().position(|b| b == button).unwrap_or(0) as i32;
            (px(PAD_DIPS, dpi) + at * btn, btn)
        }
    }
}

/// The centre of dock slot `slot` for a dock `width_px` wide whose left edge is `dock_x`.
pub fn slot_center_x(dock_x: i32, buttons: Buttons, width_px: i32, slot: usize, dpi: u32) -> i32 {
    let (left, width) = span(buttons, width_px, dpi, Hit::Slot(slot));
    dock_x + left + width / 2
}

/// Slots shown from `buttons.first` inside the realized window width; the rest are clipped.
#[inline(never)]
pub fn visible_slots(buttons: Buttons, width_px: i32, dpi: u32, slots: usize) -> usize {
    let room = width_px - lead_px(buttons, dpi) - tail_px(buttons, dpi);
    slots
        .saturating_sub(buttons.first)
        .min((room / px(SLOT_DIPS, dpi).max(1)).max(0) as usize)
}

/// What is under window x `x_px`: a button, or a fully visible slot.
#[inline(never)]
pub fn hit_at(buttons: Buttons, x_px: i32, width_px: i32, dpi: u32, slots: usize) -> Option<Hit> {
    let x_px = ltr_x(buttons, x_px, width_px);
    let on_button = Button::ALL
        .into_iter()
        .chain(Button::EXTRA)
        .chain(Button::WIDGETS)
        .filter(|b| buttons.on(*b))
        .find(|b| {
            let (left, width) = ltr_span(buttons, width_px, dpi, Hit::Button(*b));
            (left..left + width).contains(&x_px)
        });
    if let Some(button) = on_button {
        return Some(Hit::Button(button));
    }
    let offset = x_px - lead_px(buttons, dpi) - centre_px(buttons, width_px, dpi);
    if offset < 0 {
        return None;
    }
    let slot = (offset / px(SLOT_DIPS, dpi).max(1)) as usize;
    (slot < visible_slots(buttons, width_px, dpi, slots)).then_some(Hit::Slot(buttons.first + slot))
}

/// Window x of the hairline between the lead buttons and the slots, and between the slots and the tail,
/// for the groups that exist.
pub fn separators(buttons: Buttons, width_px: i32, dpi: u32) -> [Option<i32>; 2] {
    let at = |x| if buttons.rtl { width_px - x } else { x };
    // Each hairline sits midway between the two neighbours' visible edges: glyphs have wider margins than
    // 40 DIP icons, so it leans toward the buttons on the lead side and falls on the cell start on the tail.
    [
        (buttons.lead().count() > 0).then(|| at(lead_px(buttons, dpi) - px(6, dpi))),
        buttons
            .has_tail()
            .then(|| at(width_px - tail_px(buttons, dpi) + px(SEP_DIPS, dpi))),
    ]
}

/// Window x of the hairline in each gap between the tail's sets, mirrored like `separators`.
pub fn group_lines(buttons: Buttons, width_px: i32, dpi: u32) -> impl Iterator<Item = i32> {
    buttons
        .tail_gaps()
        .filter(|(_, gap)| *gap > 0)
        .map(move |(button, gap)| {
            let (left, _) = ltr_span(buttons, width_px, dpi, Hit::Button(button));
            let x = left - px(gap, dpi) / 2;
            if buttons.rtl { width_px - x } else { x }
        })
}

/// How long a file dragged over a dock slot rests there before that app's window comes forward.
pub const RAISE_DELAY: std::time::Duration = std::time::Duration::from_millis(600);

/// Pointer travel (DIPs) before a press on a pinned slot becomes a reorder drag instead of a click.
const DRAG_DIPS: i32 = 6;

pub fn folder_drop(offset: i32, width: i32, dpi: u32) -> bool {
    (offset - width / 2).abs() <= px(14, dpi)
}

/// A folder tile's 2x2 grid cell (left, top, side as fractions of the tile): a 0.13 inset, 0.08 gutter.
pub fn mini_cell(index: usize) -> Option<(f32, f32, f32)> {
    (index < 4).then_some({
        (
            0.13 + (index % 2) as f32 * 0.41,
            0.13 + (index / 2) as f32 * 0.41,
            0.33,
        )
    })
}

pub fn drag_started(origin_x: i32, x: i32, dpi: u32) -> bool {
    (x - origin_x).abs() >= px(DRAG_DIPS, dpi)
}

/// Pin index a drag released at `x_px` drops on: the slot under the pointer (clamped to the visible pins, so
/// releasing beyond either end drops on the first or last), or `None` with no visible pin. Item `i` is pin `i`.
pub fn drop_index(
    buttons: Buttons,
    x_px: i32,
    width_px: i32,
    dpi: u32,
    slots: usize,
    pins: usize,
) -> Option<usize> {
    let last = (buttons.first + visible_slots(buttons, width_px, dpi, slots))
        .min(pins)
        .checked_sub(1)?;
    let x_px = ltr_x(buttons, x_px, width_px);
    let offset = x_px - lead_px(buttons, dpi) - centre_px(buttons, width_px, dpi);
    let slot = offset.div_euclid(px(SLOT_DIPS, dpi).max(1)) + buttons.first as i32;
    Some(slot.clamp(0, last as i32) as usize)
}

/// Whether a drag released at `(x, y)` is inside the app lane: between the lead and tail buttons and within the
/// bar's height. Outside it the drag cancels (a captured pointer reports places far off the bar).
pub fn in_lane(
    buttons: Buttons,
    (x_px, y_px): (i32, i32),
    (width_px, height_px): (i32, i32),
    dpi: u32,
) -> bool {
    let x_px = ltr_x(buttons, x_px, width_px);
    (lead_px(buttons, dpi)..width_px - tail_px(buttons, dpi)).contains(&x_px)
        && in_bar((x_px, y_px), (width_px, height_px))
}

/// Whether a window point is inside the bar in both axes (a captured release reports places far off it).
pub fn in_bar((x_px, y_px): (i32, i32), (width_px, height_px): (i32, i32)) -> bool {
    (0..width_px).contains(&x_px) && (0..height_px).contains(&y_px)
}

/// What releasing a dragged item over a slot does.
#[derive(Debug, PartialEq, Eq)]
pub enum DropKind {
    /// Moves it to the slot (a running app that is not pinned pins there).
    Reorder(usize),
    /// Joins the slot's folder: the only drop that lights the folder cue.
    Group(usize),
    /// A group the pin limit refuses: no cue, a notice, no write.
    Full,
    /// A middle drop that cannot succeed (no usable pin, already together): no cue, no write.
    Refused,
}

/// Classifies a drop of item `from` once, for the hover cue and the release alike, so the cue never promises a
/// group the release will not make. Only a plain app dropped on another slot's middle groups (a folder reorders).
pub fn classify_drop(
    drop: Option<(usize, bool)>,
    from: usize,
    items: &[DockItem],
    pins: &Pins,
) -> Option<DropKind> {
    let (slot, middle) = drop?;
    let (source, target) = (items.get(from)?, items.get(slot)?);
    if !(middle && slot != from && source.members.is_empty()) {
        return Some(DropKind::Reorder(slot));
    }
    let key = |item: &DockItem| pinned_as(item, pins).unwrap_or_else(|| item.identity.clone());
    let (source, target) = (key(source), key(target));
    Some(if pins.can_group(&source, &target) {
        DropKind::Group(slot)
    } else if pins.group_full(&source, &target) {
        DropKind::Full
    } else {
        DropKind::Refused
    })
}

/// A left press on a dock: its window, what it hit and, on an app slot, which app. A click needs its release on
/// the same (`matches`).
#[derive(PartialEq)]
pub struct Press {
    window: usize,
    hit: Option<Hit>,
    app: Option<Identity>,
}
impl Press {
    pub fn new(window: usize, hit: Option<Hit>, items: &[DockItem]) -> Self {
        let app = hit.and_then(Hit::slot).and_then(|slot| items.get(slot));
        Self {
            window,
            hit,
            app: app.map(|item| item.identity.clone()),
        }
    }
    /// The dock window this press went down on.
    pub fn window(&self) -> usize {
        self.window
    }
    /// Whether a release on `window` over `hit` ends this press as a click: the same dock, button or app (a slot
    /// that now holds another app is not it).
    pub fn matches(&self, window: usize, hit: Option<Hit>, items: &[DockItem]) -> bool {
        *self == Self::new(window, hit, items)
    }
}

/// How far item `index` sits from its place, in slots (+1 toward the end), while item `from` is held and the gap
/// is at `gap` (a slot position that eases between slots): items between the held one and the gap close up
/// around it and the gap opens at its end.
pub fn drag_shift(from: usize, gap: f32, index: usize) -> f32 {
    let at = index as f32;
    match index.cmp(&from) {
        std::cmp::Ordering::Greater => -(gap - at + 1.0).clamp(0.0, 1.0),
        std::cmp::Ordering::Less => (at - gap + 1.0).clamp(0.0, 1.0),
        std::cmp::Ordering::Equal => 0.0,
    }
}

/// The pin that represents `item`, if any: its identity, or the executable pin that claimed it.
pub fn pinned_as(item: &DockItem, pins: &Pins) -> Option<Identity> {
    let exe = item.executable.clone().map(Identity::Executable);
    [Some(item.identity.clone()), exe]
        .into_iter()
        .flatten()
        .find(|identity| pins.position(identity).is_some())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Activate(WindowKey),
    Minimize(WindowKey),
    /// Shell target of a pinned app with no window; `launch` runs it (`perform` only handles window actions).
    Launch(String),
}

pub fn open_action(item: &DockItem) -> Option<Action> {
    item.windows
        .first()
        .copied()
        .map(Action::Activate)
        .or_else(|| pins::launch_target(&item.identity).map(Action::Launch))
}

/// Taskbar-like click: focus the group (its `recent` window, the one its preview lists first), cycle within an
/// already focused group, minimize a lone focused window. A pinned item with no windows launches instead.
pub fn action(
    item: &DockItem,
    foreground: Option<WindowKey>,
    recent: Option<WindowKey>,
) -> Option<Action> {
    let Some(&first) = item.windows.first() else {
        return pins::launch_target(&item.identity).map(Action::Launch);
    };
    let Some(position) = foreground.and_then(|key| item.windows.iter().position(|w| *w == key))
    else {
        let recent = recent.filter(|key| item.windows.contains(key));
        return Some(Action::Activate(recent.unwrap_or(first)));
    };
    if item.windows.len() == 1 {
        Some(Action::Minimize(first))
    } else {
        Some(Action::Activate(
            item.windows[(position + 1) % item.windows.len()],
        ))
    }
}

/// The window one wheel step over an app's slot brings forward: the one after (`forward`) or before the
/// foreground one among the app's windows, or its first or last when none of them is in front.
pub fn wheel_target(
    item: &DockItem,
    foreground: Option<WindowKey>,
    forward: bool,
) -> Option<WindowKey> {
    let count = item.windows.len();
    let index = match (
        foreground.and_then(|key| item.windows.iter().position(|w| *w == key)),
        forward,
    ) {
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
        (None, true) => 0,
        (None, false) => count.checked_sub(1)?,
    };
    item.windows.get(index).copied()
}

/// Brings `key` forward on a wheel turn. Windows does not count a wheel turn as input that may switch the
/// foreground, so one empty mouse input (no move, no button) is injected first, as a click would have been.
pub fn activate_on_wheel(key: WindowKey) -> bool {
    let nothing = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    send_events(&[nothing]) && perform(Action::Activate(key))
}

pub fn foreground_key() -> Option<WindowKey> {
    // SAFETY: scalar HWND/PID metadata; no cross-process dereference or messages.
    unsafe {
        let window = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        (!window.0.is_null() && process != 0).then_some(WindowKey {
            handle: window.0 as usize,
            process,
        })
    }
}

/// Revalidates a catalog key immediately before acting on it: same PID, still a visible top-level window, not ROQA.
pub fn valid_target(key: WindowKey) -> bool {
    // SAFETY: only scalar metadata checks on a transient foreign HWND, immediately before the action.
    unsafe {
        let window = HWND(key.handle as *mut _);
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        process == key.process
            && process != GetCurrentProcessId()
            && IsWindow(Some(window)).as_bool()
            && IsWindowVisible(window).as_bool()
    }
}

/// After an explicit dismissal, gives the foreground back to `to` if ROQA's `from` window still
/// holds it and `to` is still a valid target.
pub fn restore_foreground(from: HWND, to: Option<WindowKey>) {
    // SAFETY: scalar foreground query and request; `to` is revalidated immediately before.
    unsafe {
        if GetForegroundWindow() == from
            && let Some(key) = to.filter(|key| valid_target(*key))
        {
            let _ = SetForegroundWindow(HWND(key.handle as *mut _));
        }
    }
}

/// Starts a not-running pin through the shell, on the user's click only. No UI on failure (a missing target
/// would otherwise open a modal error box on the host thread); false means it did not start.
pub fn launch(target: &str) -> bool {
    launch_with(target, None)
}

/// `launch` with command-line `parameters`, for the file shelf's reveal and files dropped on a pin. A UNC path or
/// mapped drive can stall the shell on a dead share: it starts on the Shelf's worker, so `true` means asked, not
/// started, and `false` that the worker is busy or could not start.
pub fn launch_with(target: &str, parameters: Option<&str>) -> bool {
    if crate::shelf_os::is_network(target) {
        return crate::shelf_os::open_network(target, parameters);
    }
    shell(target, parameters, false)
}

/// The shell call itself. `wait` is for a short-lived thread with no message loop (the network worker), where the
/// call must finish its launch before the thread ends (`SEE_MASK_NOASYNC`).
pub fn shell(target: &str, parameters: Option<&str>, wait: bool) -> bool {
    let file = HSTRING::from(target);
    let parameters = parameters.map(HSTRING::from);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | if wait { SEE_MASK_NOASYNC } else { 0 },
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: parameters
            .as_ref()
            .map_or(PCWSTR::null(), |text| PCWSTR(text.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info`, `file` and `parameters` outlive the call; no process handle is requested, so nothing is left to close.
    unsafe { ShellExecuteExW(&mut info).is_ok() }
}

/// Taps `keys` together (down in order, up in reverse) with one `SendInput`, on the user's click only. No
/// hook and nothing stays pressed. False when Windows injected fewer events than asked.
pub fn send_keys(keys: &[VIRTUAL_KEY]) -> bool {
    let events: Vec<INPUT> = keys
        .iter()
        .map(|&vk| key_event(vk, false))
        .chain(keys.iter().rev().map(|&vk| key_event(vk, true)))
        .collect();
    send_events(&events)
}

/// Lifts `keys` (key-up only) while the user still holds them, so the keys sent next are not combined with them.
pub fn release_keys(keys: &[VIRTUAL_KEY]) -> bool {
    let events: Vec<INPUT> = keys.iter().map(|&vk| key_event(vk, true)).collect();
    send_events(&events)
}

fn key_event(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                ..Default::default()
            },
        },
    }
}

fn send_events(events: &[INPUT]) -> bool {
    // SAFETY: `events` is a live slice of fully initialized INPUT structs and the size is theirs.
    unsafe { SendInput(events, std::mem::size_of::<INPUT>() as i32) as usize == events.len() }
}

/// Asks each window to close (`WM_CLOSE`, posted: an app may refuse or prompt, and ROQA never waits).
pub fn close(windows: &[WindowKey]) {
    for key in windows.iter().filter(|&&key| valid_target(key)) {
        // SAFETY: a scalar post to a revalidated foreign HWND.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(key.handle as *mut _)),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

/// Whether the window is kept above all others right now.
pub fn is_on_top(key: WindowKey) -> bool {
    // SAFETY: a scalar style read on a revalidated foreign HWND.
    valid_target(key)
        && unsafe { GetWindowLongPtrW(HWND(key.handle as *mut _), GWL_EXSTYLE) } as u32
            & WS_EX_TOPMOST.0
            != 0
}

/// Keeps the window above all others, or lets it fall back. Windows may decline (an elevated window).
pub fn set_on_top(key: WindowKey, on: bool) {
    if !valid_target(key) {
        return;
    }
    let order = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: a z-order change only (no move, size or activation) on a revalidated foreign HWND.
    let _ = unsafe {
        SetWindowPos(
            HWND(key.handle as *mut _),
            Some(order),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

/// Executes a dock action and describes the recovery when Windows declines it.
pub fn action_failure(action: Action) -> Option<&'static str> {
    let (succeeded, message) = match action {
        Action::Launch(target) => (launch(&target), "Windows couldn't open this app."),
        Action::Activate(_) => (perform(action), "Can't switch. Try the Windows taskbar."),
        Action::Minimize(_) => (perform(action), "Windows couldn't minimize this window."),
    };
    (!succeeded).then_some(message)
}

/// Returns false when the target is gone or Windows refused foreground; never forces focus.
pub fn perform(action: Action) -> bool {
    let (Action::Activate(key) | Action::Minimize(key)) = action else {
        return false; // Launch goes through `launch`.
    };
    if !valid_target(key) {
        return false;
    }
    let window = HWND(key.handle as *mut _);
    // SAFETY: revalidated foreign HWND; asynchronous show calls never block on its message procedure.
    unsafe {
        match action {
            Action::Minimize(_) => ShowWindowAsync(window, SW_MINIMIZE).as_bool(),
            Action::Activate(_) => {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindowAsync(window, SW_RESTORE);
                }
                SetForegroundWindow(window).as_bool()
            }
            Action::Launch(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::motion::{PAGE_TIME, SLIDE, Tween};
    use std::time::Instant;

    #[test]
    fn scrolling_shows_a_later_run_of_slots_and_clamps_at_the_end() {
        let narrow = Buttons::default();
        let width = width_px(narrow, 4, 96);
        let (slots, fit) = (10, visible_slots(narrow, width, 96, 10));
        assert!(fit < slots);
        let end = narrow.scrolled(99, width, 96, slots);
        assert_eq!(end.first, slots - fit);
        let moved = narrow.scrolled(2, width, 96, slots);
        let (left, size) = span(moved, width, 96, Hit::Slot(2));
        assert_eq!(
            hit_at(moved, left + size / 2, width, 96, slots),
            Some(Hit::Slot(2))
        );
        assert_eq!(drop_index(moved, left, width, 96, slots, slots), Some(2));
        assert_eq!(narrow.scrolled(3, width_px(narrow, 3, 96), 96, 3).first, 0);
    }

    #[test]
    fn the_settings_cog_follows_the_chevron_and_hits_its_own_cell() {
        for dpi in [96, 144] {
            for rtl in [false, true] {
                let buttons = Buttons {
                    settings: true,
                    rtl,
                    ..Buttons::default()
                };
                let width = width_px(buttons, 3, dpi);
                let (left, size) = span(buttons, width, dpi, Hit::Button(Button::Settings));
                assert_eq!(size, px(BTN_DIPS, dpi));
                assert_eq!(
                    hit_at(buttons, left + size / 2, width, dpi, 3),
                    Some(Hit::Button(Button::Settings))
                );
                let tray = cell_index(buttons, 3, Hit::Button(Button::Tray)).unwrap();
                let cog = cell_index(buttons, 3, Hit::Button(Button::Settings)).unwrap();
                let pill = cell_index(buttons, 3, Hit::Button(Button::Desktop)).unwrap();
                let hide = cell_index(buttons, 3, Hit::Button(Button::Hide)).unwrap();
                assert_eq!((cog, hide, pill), (tray + 1, tray + 2, tray + 3));
            }
        }
    }

    #[test]
    fn battery_is_beside_tray_and_hits_its_own_cell_at_all_scales() {
        for dpi in [96, 120, 144, 192] {
            for rtl in [false, true] {
                let buttons = Buttons {
                    battery: true,
                    rtl,
                    ..Buttons::default()
                };
                let width = width_px(buttons, 3, dpi);
                let (left, size) = span(buttons, width, dpi, Hit::Button(Button::Battery));
                assert_eq!(
                    hit_at(buttons, left + size / 2, width, dpi, 3),
                    Some(Hit::Button(Button::Battery))
                );
                let tray = cell_index(buttons, 3, Hit::Button(Button::Tray)).unwrap();
                let battery = cell_index(buttons, 3, Hit::Button(Button::Battery)).unwrap();
                assert_eq!(tray, battery + 1);
                assert_eq!(
                    cell(buttons, 3, battery),
                    Some(Hit::Button(Button::Battery))
                );
                assert_eq!(size, px(BTN_DIPS, dpi));
                // AI limits leads the tail and has its own hit when switched on.
                let with = Buttons {
                    limits: true,
                    ..buttons
                };
                let width = width_px(with, 3, dpi);
                assert_eq!(width - width_px(buttons, 3, dpi), px(BTN_DIPS, dpi));
                let limits = cell_index(with, 3, Hit::Button(Button::Limits)).unwrap();
                assert_eq!(limits, battery - 1);
                let (left, _) = span(with, width, dpi, Hit::Button(Button::Limits));
                let (beside, _) = span(with, width, dpi, Hit::Button(Button::Battery));
                assert_eq!(left - beside, if rtl { 2 * size } else { -2 * size });
                assert_eq!(
                    hit_at(with, left + size / 2, width, dpi, 3),
                    Some(Hit::Button(Button::Limits))
                );
                assert_eq!(cell_index(buttons, 3, Hit::Button(Button::Limits)), None);
                // The moon sits before limits, with its own hit.
                let moon = Buttons {
                    moon: Some((84, true)),
                    ..with
                };
                let width = width_px(moon, 3, dpi);
                assert_eq!(cell_index(moon, 3, Hit::Button(Button::Moon)), Some(limits));
                let (left, _) = span(moon, width, dpi, Hit::Button(Button::Moon));
                assert_eq!(
                    hit_at(moon, left + size / 2, width, dpi, 3),
                    Some(Hit::Button(Button::Moon))
                );
                assert_eq!(cell_index(with, 3, Hit::Button(Button::Moon)), None);
                // Volume and brightness each take a cell and their own hit, and are absent when off.
                let both = Buttons {
                    volume: true,
                    brightness: true,
                    ..moon
                };
                let width = width_px(both, 3, dpi);
                assert_eq!(
                    width - width_px(moon, 3, dpi),
                    2 * px(BTN_DIPS, dpi),
                    "two cells"
                );
                for button in [Button::Volume, Button::Brightness] {
                    let (left, _) = span(both, width, dpi, Hit::Button(button));
                    assert_eq!(
                        hit_at(both, left + size / 2, width, dpi, 3),
                        Some(Hit::Button(button))
                    );
                    assert_eq!(cell_index(moon, 3, Hit::Button(button)), None);
                }
            }
        }
    }

    #[test]
    fn tail_groups_readings_before_controls_and_windows_shortcuts() {
        use Button::{
            Battery, Brightness, Calendar, Desktop, Limits, Moon, Prayer, Quick, System, Timer,
            Tray, Volume, Water, Weather,
        };
        let all = Buttons {
            battery: true,
            limits: true,
            moon: Some((84, true)),
            volume: true,
            brightness: true,
            widgets: [true; 6],
            ..ALL
        };
        let full = [
            Weather, Prayer, Calendar, Moon, Water, System, Timer, Limits, Quick, Volume,
            Brightness, Battery, Tray, Desktop,
        ];
        let sparse = Buttons {
            brightness: true,
            ..only(Tray)
        };
        for (config, expected) in [
            (all, full.as_slice()),
            (Buttons::default(), &[Quick, Tray, Desktop]),
            (sparse, &[Brightness, Tray]),
            (only(Desktop), &[Desktop]),
            (N, &[]),
        ] {
            assert!(config.tail().eq(expected.iter().copied()));
            for dpi in [96, 120, 144, 192] {
                for rtl in [false, true] {
                    let config = Buttons { rtl, ..config };
                    for extra_width in [0, px(240, dpi)] {
                        let width = width_px(config, 3, dpi) + extra_width;
                        for &button in expected {
                            let hit = Hit::Button(button);
                            let (left, size) = span(config, width, dpi, hit);
                            assert_eq!(hit_at(config, left + size / 2, width, dpi, 3), Some(hit));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn slide_offset_runs_from_the_full_height_to_zero_and_stays_inside_the_window() {
        assert_eq!(super::slide_offset(0.0, 64), 64);
        assert_eq!(super::slide_offset(1.0, 64), 0);
        assert_eq!(super::slide_offset(0.5, 64), 32);
        // The easing may leave 0..1 by float error; the content never rises above or sinks below the window.
        assert_eq!(
            (super::slide_offset(-0.3, 64), super::slide_offset(1.4, 64)),
            (64, 0)
        );
        assert_eq!(super::slide_offset(0.5, 0), 0);
        let steps: Vec<i32> = (0..=10)
            .map(|i| super::slide_offset(i as f32 / 10.0, 63))
            .collect();
        assert!(steps.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn the_slide_timeline_starts_hidden_ends_settled_and_is_idle_afterwards() {
        let mut slide = Tween::rest(0.0);
        let start = Instant::now();
        assert_eq!(super::slide_offset(slide.value(start), 64), 64);
        slide.retarget(1.0, PAGE_TIME, SLIDE);
        // Past its end the tween sits exactly on 1 and reports no running frames, so nothing keeps ticking.
        let end = Instant::now() + PAGE_TIME * 2;
        assert_eq!(slide.value(end), 1.0);
        assert!(!slide.running(end));
        assert_eq!(super::slide_offset(slide.value(end), 64), 0);
        // Leaving again starts from where it is, so an interruption never jumps.
        slide.retarget(0.0, PAGE_TIME, SLIDE);
        assert!(slide.running(Instant::now()));
    }

    use super::*;
    use crate::window_model::WindowRecord;

    #[test]
    fn folder_open_focuses_running_members_without_minimizing_or_launching_again() {
        let mut pins = Pins::default();
        let exe = Identity::Executable(r"c:\vendor.exe".into());
        pins.group(&exe, &Identity::Application("Idle".into()));
        let mut window = record(1, Identity::Application("Vendor!App".into()), true);
        window.executable = Some(r"c:\vendor.exe".into());
        window.current_desktop = false;
        let model = WindowModel {
            windows: vec![window],
            ..Default::default()
        };
        let tiles = items_with_pins(&model, &pins, true);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].members.len(), 2);
        let running = tiles[0]
            .members
            .iter()
            .find(|member| !member.windows.is_empty())
            .unwrap();
        assert_eq!(open_action(running), Some(Action::Activate(key(1))));
        let idle = tiles[0]
            .members
            .iter()
            .find(|member| member.windows.is_empty())
            .unwrap();
        assert!(matches!(open_action(idle), Some(Action::Launch(_))));
        assert_eq!(pins.folder(&tiles[0].identity).unwrap().members.len(), 2);
    }

    #[test]
    fn cross_desktop_folder_claims_canonical_pins_in_either_order() {
        let executable = Identity::Executable(r"c:\vendor.exe".into());
        let idle = Identity::Application("Idle".into());
        let mut window = record(1, Identity::Application("Vendor!App".into()), true);
        window.executable = Some(r"c:\vendor.exe".into());
        window.current_desktop = false;
        let model = WindowModel {
            windows: vec![window],
            ..Default::default()
        };
        for (source, target) in [(&executable, &idle), (&idle, &executable)] {
            let mut pins = Pins::default();
            assert!(pins.group(source, target));
            let tiles = items_with_pins(&model, &pins, true);
            assert_eq!(tiles.len(), 1);
            assert_eq!(tiles[0].members.len(), 2);
            assert_eq!(tiles[0].windows, [key(1)]);
            assert_eq!(
                tiles[0]
                    .members
                    .iter()
                    .filter(|member| !member.windows.is_empty())
                    .count(),
                1
            );
        }
    }

    #[test]
    fn folder_drop_has_a_center_target_and_reorder_edges_at_every_scale() {
        for dpi in [96, 120, 144, 192] {
            let width = px(SLOT_DIPS, dpi);
            assert!(folder_drop(width / 2, width, dpi));
            assert!(!folder_drop(0, width, dpi));
            assert!(!folder_drop(width - 1, width, dpi));
        }
        let previews: Vec<_> = (0..4).map(|index| mini_cell(index).unwrap()).collect();
        assert!(mini_cell(4).is_none());
        assert!(previews.iter().all(|&(left, top, side)| left >= 0.0
            && top >= 0.0
            && left + side <= 1.0
            && top + side <= 1.0));
        assert!(previews[0].0 + previews[0].2 < previews[1].0);
        assert!(previews[0].1 + previews[0].2 < previews[2].1);
    }

    #[test]
    fn folders_fold_badges_and_windows_but_keep_every_launcher() {
        let mut pins = Pins::default();
        pins.group(
            &Identity::Application("A".into()),
            &Identity::Application("B".into()),
        );
        pins.add(Identity::Application("C".into())).unwrap();
        let mut window = record(1, Identity::Application("B".into()), true);
        window.title = "Inbox (7)".into();
        let model = WindowModel {
            windows: vec![window],
            ..Default::default()
        };
        let folded = items_with_pins(&model, &pins, false);
        assert_eq!(folded.len(), 2);
        assert_eq!(folded[0].members.len(), 2);
        assert_eq!(folded[0].windows, [key(1)]);
        assert!(folded[0].active);
        assert_eq!(folded[0].badge, Badge::Count(7));
        assert!(
            folded[0]
                .members
                .iter()
                .any(|member| member.windows.is_empty())
        );
    }

    const N: Buttons = Buttons::NONE;
    fn slot_at(x: i32, width: i32, dpi: u32, slots: usize) -> Option<usize> {
        hit_at(N, x, width, dpi, slots).and_then(Hit::slot)
    }

    fn record(handle: usize, identity: Identity, foreground: bool) -> WindowRecord {
        WindowRecord {
            key: WindowKey {
                handle,
                process: handle as u32,
            },
            title: format!("w{handle}"),
            identity,
            executable: Some(format!("c:\\{handle}.exe")),
            minimized: false,
            foreground,
            current_desktop: true,
            unlaunchable_id: None,
        }
    }
    fn key(handle: usize) -> WindowKey {
        WindowKey {
            handle,
            process: handle as u32,
        }
    }

    #[test]
    fn groups_real_windows_by_identity_in_stable_order() {
        let app = Identity::Application("Contoso.Mail".into());
        let exe = Identity::Executable("c:\\editor.exe".into());
        let model = WindowModel {
            generation: 1,
            windows: vec![
                record(9, exe.clone(), false),
                record(3, app.clone(), false),
                record(5, exe, true),
                record(7, Identity::Unavailable(7), false),
            ],
            incomplete: None,
        };
        let items = items(&model, false);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].identity, app);
        assert_eq!(items[1].windows, vec![key(5), key(9)]);
        assert!(items[1].active && !items[0].active);
        assert_eq!(items[2].identity, Identity::Unavailable(7));
        assert!(super::items(&WindowModel::default(), false).is_empty());
    }

    #[test]
    fn closed_apps_stay_faded_until_they_open_again() {
        let app = |name: &str, windows: Vec<WindowKey>| DockItem {
            identity: Identity::Executable(format!("c:\\{name}.exe")),
            executable: Some(format!("c:\\{name}.exe")),
            windows,
            active: false,
            badge: Badge::Count(2),
            members: Vec::new(),
            recent: false,
        };
        let pins = pins_of(&[Identity::Executable("c:\\pinned.exe".into())]);
        let none = WindowModel::default();
        // "web" still has a window somewhere (another virtual desktop).
        let open = WindowModel {
            generation: 1,
            windows: vec![record(3, Identity::Executable("c:\\web.exe".into()), false)],
            incomplete: None,
        };
        let mut recent = Vec::new();
        // A pin's last window closing leaves its launcher; only the unpinned app becomes recent.
        let before = vec![app("pinned", vec![key(1)]), app("mail", vec![key(2)])];
        let mut items = vec![app("pinned", Vec::new())];
        with_recent(&mut items, &mut recent, &before, &pins, &none);
        assert_eq!(items.len(), 2);
        assert!(items[1].recent && items[1].windows.is_empty());
        assert_eq!(items[1].badge, Badge::None);
        // Still open on another desktop: not closed.
        let mut items = Vec::new();
        let mut others = Vec::new();
        with_recent(
            &mut items,
            &mut others,
            &[app("web", vec![key(3)])],
            &pins,
            &open,
        );
        assert!(items.is_empty() && others.is_empty());
        // Newest first, at most RECENT; a reopened app leaves the list.
        for name in ["a", "b", "c"] {
            let mut items = vec![app("pinned", Vec::new())];
            with_recent(
                &mut items,
                &mut recent,
                &[app(name, vec![key(4)])],
                &pins,
                &none,
            );
        }
        let names: Vec<_> = recent
            .iter()
            .map(|r| r.executable.clone().unwrap())
            .collect();
        assert_eq!(names, ["c:\\c.exe", "c:\\b.exe", "c:\\a.exe"]);
        let mut items = vec![app("b", vec![key(5)])];
        with_recent(&mut items, &mut recent, &[], &pins, &none);
        assert_eq!(items.len(), 3);
        assert!(!items[0].recent && items[1..].iter().all(|item| item.recent));
        // Pinning one takes it off the list (it is a pin now).
        let pins = pins_of(&[Identity::Executable("c:\\c.exe".into())]);
        let mut items = Vec::new();
        with_recent(&mut items, &mut recent, &[], &pins, &none);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].executable.as_deref(), Some("c:\\a.exe"));
    }

    fn pins_of(identities: &[Identity]) -> Pins {
        let mut pins = Pins::default();
        for identity in identities {
            pins.add(identity.clone()).unwrap();
        }
        pins
    }

    fn sample_model() -> WindowModel {
        WindowModel {
            generation: 1,
            windows: vec![
                record(9, Identity::Executable("c:\\9.exe".into()), false),
                record(3, Identity::Application("Contoso.Mail".into()), true),
                record(5, Identity::Executable("c:\\5.exe".into()), false),
                record(7, Identity::Unavailable(7), false),
            ],
            incomplete: None,
        }
    }

    #[test]
    fn empty_pins_equal_todays_items() {
        let model = sample_model();
        assert_eq!(
            items_with_pins(&model, &Pins::default(), false),
            items(&model, false)
        );
        assert!(items_with_pins(&WindowModel::default(), &Pins::default(), false).is_empty());
    }

    #[test]
    fn a_hidden_app_leaves_the_dock_and_comes_back() {
        let model = sample_model();
        let mut pins = Pins::default();
        assert!(pins.hide(Identity::Executable("c:\\9.exe".into())));
        let shown = items_with_pins(&model, &pins, false);
        assert_eq!(shown.len(), items(&model, false).len() - 1);
        assert!(
            shown
                .iter()
                .all(|item| item.executable.as_deref() != Some("c:\\9.exe"))
        );
        assert!(pins.unhide(0));
        assert_eq!(items_with_pins(&model, &pins, false), items(&model, false));
    }

    #[test]
    fn merge_orders_pinned_first_then_running_in_stable_order() {
        let model = sample_model();
        let missing = Identity::Executable("c:\\gone.exe".into());
        let pinned = [
            Identity::Executable("c:\\9.exe".into()), // running, pinned
            missing.clone(),                          // pinned only
            Identity::Application("Contoso.Mail".into()),
        ];
        let merged = items_with_pins(&model, &pins_of(&pinned), false);
        let ids: Vec<_> = merged.iter().map(|i| i.identity.clone()).collect();
        // Pin order, then unpinned running (5.exe, Unavailable) in the old identity order.
        assert_eq!(
            ids,
            [
                pinned[0].clone(),
                missing,
                pinned[2].clone(),
                Identity::Executable("c:\\5.exe".into()),
                Identity::Unavailable(7)
            ]
        );
        assert_eq!(merged[0].windows, vec![key(9)]);
        assert!(merged[1].windows.is_empty() && !merged[1].active);
        assert_eq!(merged[1].executable.as_deref(), Some("c:\\gone.exe"));
        assert!(merged[2].active);
        // Stable: the same inputs give the same order, and a window churn does not reorder pins.
        assert_eq!(merged, items_with_pins(&model, &pins_of(&pinned), false));
        let mut fewer = sample_model();
        fewer.windows.retain(|w| w.key != key(9));
        let ids: Vec<_> = items_with_pins(&fewer, &pins_of(&pinned), false)
            .iter()
            .map(|i| i.identity.clone())
            .collect();
        assert_eq!(ids[..3], pinned);
    }

    #[test]
    fn executable_pin_claims_a_group_that_gained_an_aumid() {
        let mut model = WindowModel::default();
        model
            .windows
            .push(record(4, Identity::Application("Vendor.App".into()), false));
        model.windows[0].executable = Some("c:\\vendor.exe".into());
        let merged = items_with_pins(
            &model,
            &pins_of(&[Identity::Executable("C:\\Vendor.exe".into())]),
            false,
        );
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].windows, vec![key(4)]);
        // An exact identity match wins and a group is claimed once.
        model.windows.push(record(
            6,
            Identity::Executable("c:\\vendor.exe".into()),
            false,
        ));
        let pins = pins_of(&[Identity::Executable("c:\\vendor.exe".into())]);
        let merged = items_with_pins(&model, &pins, false);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].windows, vec![key(6)]);
        assert_eq!(merged[1].windows, vec![key(4)]);
    }

    #[test]
    fn desktop_filter_drops_other_desktop_windows_but_keeps_pins() {
        let mut model = sample_model();
        // 9.exe (pinned) and 5.exe live only on another desktop; Mail (3) and 7 are here.
        for window in &mut model.windows {
            window.current_desktop = !matches!(window.key.handle, 9 | 5);
        }
        let pin = Identity::Executable("c:\\9.exe".into());
        let pins = pins_of(std::slice::from_ref(&pin));
        let ids = |desktop_only| -> Vec<_> {
            items_with_pins(&model, &pins, desktop_only)
                .into_iter()
                .map(|item| (item.identity, item.windows.len()))
                .collect()
        };
        // Off: everything, pin first. On: the pin stays as a launcher (no windows), 5.exe is gone.
        assert_eq!(ids(false).len(), 4);
        assert_eq!(
            ids(true),
            [
                (pin, 0),
                (Identity::Application("Contoso.Mail".into()), 1),
                (Identity::Unavailable(7), 1)
            ]
        );
        // A group keeps the windows that are here: only the other desktop's one leaves.
        model.windows.push(record(
            8,
            Identity::Application("Contoso.Mail".into()),
            false,
        ));
        model.windows[4].current_desktop = false;
        let mail = items(&model, true)
            .into_iter()
            .find(|item| item.identity == Identity::Application("Contoso.Mail".into()))
            .unwrap();
        assert_eq!(mail.windows, vec![key(3)]);
        assert_eq!(items(&model, false).len(), 4);
    }

    #[test]
    fn launcher_items_get_names_and_a_launch_action() {
        let pins = pins_of(&[
            Identity::Application("Contoso.Mail_abc!App".into()),
            Identity::Executable("c:\\tools\\edit.exe".into()),
        ]);
        let model = WindowModel::default();
        let merged = items_with_pins(&model, &pins, false);
        assert_eq!(
            action(&merged[0], None, None),
            Some(Action::Launch(
                "shell:AppsFolder\\Contoso.Mail_abc!App".into()
            ))
        );
        assert_eq!(
            action(&merged[1], Some(key(1)), None),
            Some(Action::Launch("c:\\tools\\edit.exe".into()))
        );
        assert!(!perform(Action::Launch("c:\\tools\\edit.exe".into()))); // S4 wires the launch
    }

    #[test]
    fn a_failed_activation_points_to_the_windows_taskbar() {
        let missing = WindowKey {
            handle: 0,
            process: 0,
        };
        assert_eq!(
            action_failure(Action::Activate(missing)),
            Some("Can't switch. Try the Windows taskbar.")
        );
        assert_eq!(
            action_failure(Action::Minimize(missing)),
            Some("Windows couldn't minimize this window.")
        );
    }

    #[test]
    fn title_indicators_and_group_badges() {
        assert_eq!(title_badge("(3) Mail"), Badge::Count(3));
        assert_eq!(title_badge("Chat [2]"), Badge::Count(2));
        assert_eq!(title_badge("(99+) Chat"), Badge::Count(100));
        assert_eq!(title_badge("? Downloads"), Badge::Dot);
        for title in [
            "Mail (0)",
            "Report (2026) draft",
            "[abc] chat",
            "(3x) chat",
            "hello",
        ] {
            assert_eq!(title_badge(title), Badge::None, "{title}");
        }
        assert_eq!(title_badge("(999999999999) Mail"), Badge::Count(100));
        let id = Identity::Unavailable(1);
        let make = |handle, title: &str, current_desktop| WindowRecord {
            key: WindowKey { handle, process: 1 },
            title: title.into(),
            identity: id.clone(),
            executable: None,
            minimized: false,
            foreground: false,
            current_desktop,
            unlaunchable_id: None,
        };
        let model = WindowModel {
            windows: vec![make(1, "(3) A", true), make(2, "[7] B", false)],
            ..Default::default()
        };
        assert_eq!(items(&model, false)[0].badge, Badge::Count(7));
        assert_eq!(items(&model, true)[0].badge, Badge::Count(3));
    }

    #[test]
    fn click_activates_cycles_and_minimizes_like_a_taskbar() {
        let item = |handles: &[usize]| DockItem {
            members: Vec::new(),
            identity: Identity::Unavailable(0),
            executable: None,
            windows: handles.iter().map(|h| key(*h)).collect(),
            active: false,
            badge: Badge::None,
            recent: false,
        };
        assert_eq!(
            action(&item(&[1, 2]), Some(key(8)), None),
            Some(Action::Activate(key(1)))
        );
        assert_eq!(
            action(&item(&[1, 2]), None, None),
            Some(Action::Activate(key(1)))
        );
        assert_eq!(
            action(&item(&[1, 2, 3]), Some(key(3)), None),
            Some(Action::Activate(key(1)))
        );
        assert_eq!(
            action(&item(&[1]), Some(key(1)), None),
            Some(Action::Minimize(key(1)))
        );
        assert_eq!(action(&item(&[]), None, None), None);
        // A background group comes forward on the window its preview lists first; a stranger is ignored, and a
        // focused group still cycles.
        assert_eq!(
            action(&item(&[1, 2, 3]), None, Some(key(3))),
            Some(Action::Activate(key(3)))
        );
        assert_eq!(
            action(&item(&[1, 2, 3]), Some(key(8)), Some(key(9))),
            Some(Action::Activate(key(1)))
        );
        assert_eq!(
            action(&item(&[1, 2, 3]), Some(key(2)), Some(key(3))),
            Some(Action::Activate(key(3)))
        );
        // The wheel steps both ways and wraps; it never minimizes a lone window.
        let three = item(&[1, 2, 3]);
        assert_eq!(wheel_target(&three, Some(key(3)), true), Some(key(1)));
        assert_eq!(wheel_target(&three, Some(key(1)), false), Some(key(3)));
        assert_eq!(wheel_target(&three, Some(key(8)), false), Some(key(3)));
        assert_eq!(wheel_target(&three, None, true), Some(key(1)));
        assert_eq!(wheel_target(&item(&[1]), Some(key(1)), true), Some(key(1)));
        assert_eq!(wheel_target(&item(&[]), None, false), None);
    }

    #[test]
    fn slot_hit_testing_matches_scaled_geometry_and_clipping() {
        // 150%: pad 12px, slot 84px. Three slots need 276px.
        assert_eq!(width_px(N, 3, 144), 276);
        assert_eq!(slot_at(11, 276, 144, 3), None);
        assert_eq!(slot_at(12, 276, 144, 3), Some(0));
        assert_eq!(slot_at(95, 276, 144, 3), Some(0));
        assert_eq!(slot_at(96, 276, 144, 3), Some(1));
        assert_eq!(slot_at(263, 276, 144, 3), Some(2));
        assert_eq!(slot_at(264, 276, 144, 3), None);
        // Work area narrower than the content: only fully visible slots are hit targets.
        assert_eq!(visible_slots(N, 200, 144, 3), 2);
        assert_eq!(slot_at(190, 200, 144, 3), None);
        assert_eq!(width_px(N, 0, 96), width_px(N, 1, 96));
    }

    #[test]
    fn drag_starts_only_past_the_threshold_at_any_scale() {
        assert!(!drag_started(100, 105, 96) && drag_started(100, 106, 96));
        assert!(!drag_started(100, 95, 96) && drag_started(100, 94, 96));
        // 150%: 9 px.
        assert!(!drag_started(100, 108, 144) && drag_started(100, 109, 144));
        assert!(!drag_started(0, 0, 96));
    }

    #[test]
    fn drop_index_uses_the_dock_slots_and_clamps_to_the_pins() {
        // 96 dpi: pad 8, slot 56; item i is slot i at x = 8 + 56 * i.
        let at = |x, slots, pins| drop_index(N, x, width_px(N, slots, 96), 96, slots, pins);
        // 4 pins among 7 slots (4 pins, 3 running): slots 0..=3 are pins.
        assert_eq!(at(8, 7, 4), Some(0));
        assert_eq!(at(8 + 56 * 2 + 55, 7, 4), Some(2));
        assert_eq!(at(8 + 56 * 3, 7, 4), Some(3));
        // Left of the bar, or beyond the pins: first and last pin.
        assert_eq!(at(-300, 7, 4), Some(0));
        assert_eq!(at(8 + 56 * 6, 7, 4), Some(3));
        assert_eq!(at(10_000, 7, 4), Some(3));
        // No pins: nothing to drop on.
        assert_eq!(at(70, 7, 0), None);
        // Clipped bar (width for 2 slots, so only 2 pins visible): the drop never lands on a hidden pin.
        assert_eq!(drop_index(N, 10_000, width_px(N, 2, 96), 96, 7, 4), Some(1));
        // Agrees with `slot_at`: the slot a click would hit is the slot a drop lands on.
        let width = width_px(N, 7, 96);
        for x in 0..width {
            if let Some(slot @ 0..=3) = slot_at(x, width, 96, 7) {
                assert_eq!(drop_index(N, x, width, 96, 7, 4), Some(slot), "x {x}");
            }
        }
        // 150%: pad 12, slot 84.
        assert_eq!(
            drop_index(N, 12 + 84 * 2, width_px(N, 5, 144), 144, 5, 3),
            Some(2)
        );
    }

    #[test]
    fn a_drag_released_off_the_app_lane_has_no_drop() {
        // 96 dpi, no buttons but the pads: lane x 8..8 + 56 * 5, height 64.
        let width = width_px(N, 5, 96);
        let lane = |x, y| in_lane(N, (x, y), (width, 64), 96);
        assert!(lane(8, 0) && lane(width - 9, 63));
        // The empty room at either end of the lane is still the lane (it clamps to the first or last pin).
        assert!(lane(20, 32) && lane(width - 20, 32));
        // Above, below, left of or right of the bar: no drop.
        assert!(!lane(100, -1) && !lane(100, 64) && !lane(100, 500));
        assert!(!lane(7, 32) && !lane(width - 8, 32) && !lane(-300, 32) && !lane(10_000, 32));
        // Over the lead or tail buttons is not the lane either.
        let wide = Buttons::of([true; 7]);
        let width = width_px(wide, 5, 96);
        assert!(!in_lane(wide, (10, 32), (width, 64), 96));
        assert!(in_lane(wide, (width / 2, 32), (width, 64), 96));
        // A mirrored bar flips the columns.
        let rtl = Buttons { rtl: true, ..wide };
        assert!(in_lane(rtl, (width / 2, 32), (width, 64), 96));
        assert!(!in_lane(rtl, (width - 11, 32), (width, 64), 96));
        assert!(!in_lane(rtl, (10, 32), (width, 64), 96));
    }

    fn plain_item(id: &str) -> DockItem {
        DockItem {
            members: Vec::new(),
            identity: Identity::Application(id.into()),
            executable: None,
            windows: Vec::new(),
            active: false,
            badge: Badge::None,
            recent: false,
        }
    }

    #[test]
    fn only_a_plain_app_dropped_on_another_slots_middle_groups() {
        let mut folder = plain_item("F");
        folder.members = vec![plain_item("A"), plain_item("B")];
        let items = [plain_item("X"), plain_item("Y"), folder];
        let pins = pins_of(&[
            Identity::Application("X".into()),
            Identity::Application("Y".into()),
            Identity::Application("F".into()),
        ]);
        let kind = |drop, from| classify_drop(drop, from, &items, &pins);
        // Another slot's middle groups a plain app; its edge, its own slot, no drop and a stale index do not.
        assert_eq!(kind(Some((1, true)), 0), Some(DropKind::Group(1)));
        assert_eq!(kind(Some((1, false)), 0), Some(DropKind::Reorder(1)));
        assert_eq!(kind(Some((0, true)), 0), Some(DropKind::Reorder(0)));
        assert_eq!(kind(None, 0), None);
        assert_eq!(kind(Some((1, true)), 9), None);
        assert_eq!(kind(Some((9, true)), 0), None);
        // A folder only reorders: its drag never lights or commits a group.
        assert_eq!(kind(Some((1, true)), 2), Some(DropKind::Reorder(1)));
        // A plain app may still drop on a folder tile (it joins that folder).
        assert_eq!(kind(Some((2, true)), 0), Some(DropKind::Group(2)));
    }

    #[test]
    fn the_folder_cue_and_the_release_share_one_eligibility() {
        let items = [plain_item("X"), plain_item("Y"), plain_item("Z")];
        let middle = Some((1, true));
        // At the pin limit a new target cannot join: refused with the notice, never a cue.
        let mut full = Pins::default();
        for n in 0..crate::pins::MAX_PINS - 1 {
            full.add(Identity::Application(format!("p{n}"))).unwrap();
        }
        full.add(Identity::Application("X".into())).unwrap();
        assert_eq!(
            classify_drop(middle, 0, &items, &full),
            Some(DropKind::Full)
        );
        // A dock item with no usable pin identity is refused quietly.
        let mut unusable = plain_item("U");
        unusable.identity = Identity::Unavailable(5);
        let pins = pins_of(&[Identity::Application("X".into())]);
        let with_unusable = [plain_item("X"), unusable, plain_item("Z")];
        assert_eq!(
            classify_drop(middle, 0, &with_unusable, &pins),
            Some(DropKind::Refused)
        );
        // Already together: refused quietly.
        let mut together = pins_of(&[
            Identity::Application("X".into()),
            Identity::Application("Y".into()),
        ]);
        assert!(together.group(
            &Identity::Application("X".into()),
            &Identity::Application("Y".into())
        ));
        assert_eq!(
            classify_drop(middle, 0, &items, &together),
            Some(DropKind::Refused)
        );
    }

    #[test]
    fn a_release_must_be_inside_the_bar_in_both_axes() {
        assert!(in_bar((0, 0), (100, 64)) && in_bar((99, 63), (100, 64)));
        assert!(!in_bar((50, -1), (100, 64)) && !in_bar((50, 64), (100, 64)));
        assert!(!in_bar((-1, 10), (100, 64)) && !in_bar((100, 10), (100, 64)));
    }

    #[test]
    fn a_click_needs_its_release_on_the_same_dock_and_item() {
        let item = plain_item;
        let items = [item("A"), item("B")];
        let slot = |n| Some(Hit::Slot(n));
        let press = Press::new(7, slot(0), &items);
        assert!(press.matches(7, slot(0), &items));
        // Another cell, another dock, no hit at all, or no press-time hit.
        assert!(!press.matches(7, slot(1), &items));
        assert!(!press.matches(8, slot(0), &items));
        assert!(!press.matches(7, None, &items));
        assert!(!Press::new(7, None, &items).matches(7, slot(0), &items));
        // The slot now holds another app (an item replaced between press and release).
        assert!(!press.matches(7, slot(0), &[item("B"), item("A")]));
        assert!(!press.matches(7, slot(0), &[]));
        // A button matches itself only.
        let button = Some(Hit::Button(Button::Start));
        let press = Press::new(7, button, &items);
        assert!(press.matches(7, button, &items));
        assert!(!press.matches(7, Some(Hit::Button(Button::Search)), &items));
    }

    #[test]
    fn drag_shift_opens_the_gap_at_either_end_and_in_a_one_icon_dock() {
        // Holding item 1 of 4, gap at rest on 1: nothing moves.
        assert!((0..4).all(|i| drag_shift(1, 1.0, i) == 0.0));
        // Gap dragged right to 3: items 2 and 3 close left, item 0 stays.
        let to = |gap| [0, 2, 3].map(|i| drag_shift(1, gap, i));
        assert_eq!(to(3.0), [0.0, -1.0, -1.0]);
        // Gap dragged left to 0: item 0 steps right, the later items stay.
        assert_eq!(drag_shift(1, 0.0, 0), 1.0);
        assert_eq!(drag_shift(1, 0.0, 2), 0.0);
        // Halfway between slots is halfway shifted.
        assert_eq!(drag_shift(1, 1.5, 2), -0.5);
        // A one-icon dock has nothing to shift.
        assert_eq!(drag_shift(0, 0.0, 0), 0.0);
    }

    #[test]
    fn pin_toggle_target_follows_the_claiming_pin() {
        let running = |identity, exe: &str| DockItem {
            members: Vec::new(),
            identity,
            executable: Some(exe.into()),
            windows: vec![key(1)],
            active: false,
            badge: Badge::None,
            recent: false,
        };
        let aumid = running(Identity::Application("Vendor.App".into()), r"c:\vendor.exe");
        let mut pins = Pins::default();
        assert_eq!(pinned_as(&aumid, &pins), None);
        // An executable pin that claimed this group is the one to remove.
        pins.add(Identity::Executable(r"c:\vendor.exe".into()))
            .unwrap();
        assert_eq!(
            pinned_as(&aumid, &pins),
            Some(Identity::Executable(r"c:\vendor.exe".into()))
        );
        // The exact identity wins when both exist.
        pins.add(aumid.identity.clone()).unwrap();
        assert_eq!(pinned_as(&aumid, &pins), Some(aumid.identity.clone()));
        // A pin-only item and an unpinnable one.
        let gone = DockItem {
            members: Vec::new(),
            identity: Identity::Application("Gone".into()),
            executable: None,
            windows: vec![],
            active: false,
            badge: Badge::None,
            recent: false,
        };
        assert_eq!(pinned_as(&gone, &pins), None);
        let unavailable = running(Identity::Unavailable(3), r"c:\other.exe");
        assert_eq!(pinned_as(&unavailable, &pins), None);
    }

    fn only(button: Button) -> Buttons {
        let mut on = [false; 7];
        on[button.index()] = true;
        Buttons::of(on)
    }
    const ALL: Buttons = Buttons::of([true; 7]);

    #[test]
    fn width_grows_by_each_button_and_none_keeps_the_old_dock() {
        let base = width_px(N, 3, 96);
        assert_eq!(base, PAD_DIPS * 2 + SLOT_DIPS * 3);
        // Lead buttons share one separator; the tail has one separator, the hidden-icons chevron and the strip.
        assert_eq!(
            width_px(only(Button::Start), 3, 96),
            base + BTN_DIPS + SEP_DIPS
        );
        assert_eq!(
            width_px(only(Button::TaskView), 3, 96),
            base + BTN_DIPS + SEP_DIPS
        );
        assert_eq!(
            width_px(only(Button::Tray), 3, 96),
            base + SEP_DIPS + BTN_DIPS
        );
        assert_eq!(
            width_px(only(Button::Desktop), 3, 96),
            base - PAD_DIPS + SEP_DIPS + STRIP_DIPS
        );
        assert_eq!(
            width_px(ALL, 3, 96),
            PAD_DIPS
                + 4 * BTN_DIPS
                + SEP_DIPS
                + SLOT_DIPS * 3
                + SEP_DIPS
                + 2 * BTN_DIPS
                + GROUP_DIPS
                + STRIP_DIPS
        );
        assert_eq!(
            Buttons::default().shown,
            [true, true, false, true, true, false, true]
        );
    }

    #[test]
    fn cells_never_overlap_and_tile_the_dock_at_any_scale() {
        for dpi in [96, 120, 144, 192] {
            for mask in 0..64u32 {
                let b = Buttons::of(std::array::from_fn(|i| mask >> i & 1 == 1));
                let slots = 4;
                let width = width_px(b, slots, dpi);
                assert_eq!(cell_count(b, slots), slots + mask.count_ones() as usize);
                let mut end = 0;
                for index in 0..cell_count(b, slots) {
                    let hit = cell(b, slots, index).unwrap();
                    assert_eq!(cell_index(b, slots, hit), Some(index));
                    let (left, w) = span(b, width, dpi, hit);
                    assert!(left >= end && w > 0, "mask {mask} dpi {dpi} cell {index}");
                    end = left + w;
                    // The centre of every cell hits that cell.
                    assert_eq!(hit_at(b, left + w / 2, width, dpi, slots), Some(hit));
                }
                assert!(end <= width);
                assert_eq!(cell(b, slots, cell_count(b, slots)), None);
            }
        }
    }

    #[test]
    fn widgets_fit_in_order_and_hit_the_same_cells_in_both_directions() {
        for rtl in [false, true] {
            for dpi in [96, 120, 144, 192] {
                let all = Buttons {
                    limits: true,
                    moon: Some((84, true)),
                    widgets: [true; 6],
                    rtl,
                    ..Buttons::NONE
                };
                for count in 0..=Button::WIDGETS.len() {
                    let expected = Buttons {
                        widgets: std::array::from_fn(|index| index < count),
                        ..all
                    };
                    let width = width_px(expected, 1, dpi);
                    let fitted = all.fit_widgets(width, dpi);
                    assert_eq!(fitted, expected);
                    for button in Button::WIDGETS[..count].iter().copied() {
                        let hit = Hit::Button(button);
                        let (left, size) = span(fitted, width, dpi, hit);
                        assert_eq!(hit_at(fitted, left + size / 2, width, dpi, 1), Some(hit));
                    }
                    assert_eq!(visible_slots(fitted, width, dpi, 1), 1);
                }
            }
        }
    }

    #[test]
    fn a_widget_tile_is_as_wide_as_its_short_reading() {
        let dips = Button::WIDGETS.map(button_dips);
        assert_eq!(dips, [72, 124, 66, 76, BTN_DIPS, 86]);
        // The glyph-only System tile is a plain button; every reading tile has room for glyph and text.
        assert!(dips.iter().all(|&width| width >= BTN_DIPS));
        assert_eq!(button_width(Button::Weather, 192), 144);
    }

    #[test]
    fn the_timer_tile_grows_from_nothing_to_its_reading_and_never_overshoots() {
        assert_eq!(timer_dips(false, 0.0), 0);
        assert_eq!(timer_dips(false, 1.0), TIMER_DIPS);
        assert_eq!(timer_dips(true, 1.0), TIMER_LONG_DIPS);
        assert_eq!(
            timer_dips(false, 1.06),
            TIMER_DIPS,
            "the pop's overshoot is clamped"
        );
        assert_eq!(timer_dips(false, -0.1), 0);
        assert!(timer_dips(true, 0.5) > timer_dips(false, 0.5));
        // The dock is as wide as its tile: each DIP the tile gains is a DIP the dock gains.
        for dpi in [96, 144] {
            let at = |dips| {
                let tile = Buttons {
                    widgets: [false, false, false, false, false, true],
                    timer_dips: dips,
                    ..Buttons::NONE
                };
                width_px(tile, 1, dpi)
            };
            for dips in [TIMER_DIPS, TIMER_LONG_DIPS] {
                assert_eq!(at(dips) - at(0), px(i32::from(dips), dpi));
            }
        }
    }

    #[test]
    fn a_dock_too_narrow_for_the_long_tile_never_admits_it() {
        let tile = Buttons {
            widgets: [false, false, false, false, false, true],
            timer_dips: 0,
            ..Buttons::NONE
        };
        // Room for the short tile, one DIP short of the long one: the fit counts the width it grows to.
        let room = width_px(
            Buttons {
                timer_dips: TIMER_DIPS,
                ..tile
            },
            1,
            96,
        );
        assert!(tile.fit_widgets(room, 96).widgets[5]);
        let long = Buttons {
            timer_full: TIMER_LONG_DIPS,
            ..tile
        };
        let fitted = long.fit_widgets(room, 96);
        assert!(
            !fitted.widgets[5],
            "dropped before it grows, so no slot is lost later"
        );
        assert_eq!(fitted.timer_dips, 0, "the animated width is kept");
        // Given the room it grows to, it stays through the whole growth.
        let wide = width_px(
            Buttons {
                timer_dips: TIMER_LONG_DIPS,
                ..tile
            },
            1,
            96,
        );
        for dips in [0, 40, TIMER_LONG_DIPS] {
            let step = Buttons {
                timer_dips: dips,
                ..long
            };
            assert!(step.fit_widgets(wide, 96).widgets[5]);
        }
    }

    #[test]
    fn hit_testing_maps_buttons_slots_and_gaps() {
        // 96 dpi, Start + Search + hidden-icons chevron + strip, 2 slots: pad 8, buttons 44, sep 8, slots 56.
        let b = Buttons::of([true, true, false, true, false, false, true]);
        let width = width_px(b, 2, 96);
        let at = |x| hit_at(b, x, width, 96, 2);
        assert_eq!(at(7), None);
        assert_eq!(at(8), Some(Hit::Button(Button::Start)));
        assert_eq!(at(8 + 44), Some(Hit::Button(Button::Search)));
        assert_eq!(at(8 + 88), None); // the separator
        assert_eq!(at(8 + 88 + 8), Some(Hit::Slot(0)));
        assert_eq!(at(8 + 88 + 8 + 56), Some(Hit::Slot(1)));
        assert_eq!(at(8 + 88 + 8 + 112), None); // the tail separator
        assert_eq!(at(width - STRIP_DIPS - 44), Some(Hit::Button(Button::Tray)));
        assert_eq!(at(width - STRIP_DIPS), Some(Hit::Button(Button::Desktop)));
        assert_eq!(at(width - 1), Some(Hit::Button(Button::Desktop)));
        // Without a strip the chevron ends one pad from the edge.
        let b = only(Button::Tray);
        let width = width_px(b, 1, 96);
        assert_eq!(
            hit_at(b, width - 8 - 1, width, 96, 1),
            Some(Hit::Button(Button::Tray))
        );
        assert_eq!(hit_at(b, width - 1, width, 96, 1), None);
        // A narrow work area clips slots, never the buttons at either end.
        let b = ALL;
        let narrow = width_px(b, 1, 96) + 56;
        assert_eq!(visible_slots(b, narrow, 96, 5), 2);
        assert_eq!(
            hit_at(b, narrow - 1, narrow, 96, 5),
            Some(Hit::Button(Button::Desktop))
        );
        assert_eq!(
            hit_at(b, 8, narrow, 96, 5),
            Some(Hit::Button(Button::Start))
        );
    }

    #[test]
    fn slot_centres_and_drops_follow_the_lead_buttons() {
        let b = Buttons::of([true, true, false, false, false, false, false]);
        // pad 8 + two buttons 88 + separator 8 = 104; slot 1 centre = 104 + 56 + 28.
        let width = width_px(b, 6, 96);
        assert_eq!(slot_center_x(1000, b, width, 1, 96), 1000 + 104 + 56 + 28);
        assert_eq!(slot_center_x(1000, N, 0, 0, 96), 1000 + 8 + 28);
        assert_eq!(drop_index(b, 104 + 56, width, 96, 6, 3), Some(1));
        assert_eq!(drop_index(b, 0, width, 96, 6, 3), Some(0));
        // A wide bar centres its slots: a drop reads the same shifted columns the icons are drawn in.
        let wide = Buttons { centre: 3, ..b };
        let room = width + 400;
        let shift = centre_px(wide, room, 96);
        assert!(shift > 0);
        assert_eq!(drop_index(wide, 104 + shift + 56, room, 96, 6, 3), Some(1));
    }

    #[test]
    fn keys_follow_the_buttons() {
        assert_eq!(Button::Start.keys(), Some(&[VK_LWIN][..]));
        assert_eq!(Button::Search.keys(), Some(&[VK_LWIN, VK_S][..]));
        assert_eq!(Button::TaskView.keys(), Some(&[VK_LWIN, VK_TAB][..]));
        assert_eq!(Button::Desktop.keys(), Some(&[VK_LWIN, VK_D][..]));
        assert_eq!(Button::Quick.keys(), None);
        assert_eq!(Button::Tray.keys(), None);
        let keys: Vec<_> = Button::ALL.iter().map(|b| b.key()).collect();
        assert_eq!(
            keys,
            [
                "dbstart", "dbsearch", "dbtask", "dbdesk", "dbquick", "dbplaces", "dbtray"
            ]
        );
    }

    fn mirrored(b: Buttons) -> Buttons {
        Buttons { rtl: true, ..b }
    }

    #[test]
    fn a_mirrored_dock_is_the_exact_mirror_of_the_left_to_right_one() {
        for dpi in [96, 144, 192] {
            for mask in 0..64u32 {
                let ltr = Buttons::of(std::array::from_fn(|i| mask >> i & 1 == 1));
                let rtl = mirrored(ltr);
                let slots = 4;
                let width = width_px(ltr, slots, dpi);
                assert_eq!(width_px(rtl, slots, dpi), width);
                for index in 0..cell_count(ltr, slots) {
                    let hit = cell(ltr, slots, index).unwrap();
                    let (left, w) = span(ltr, width, dpi, hit);
                    // The same cell sits at the opposite edge, and the first cell is now the rightmost.
                    assert_eq!(span(rtl, width, dpi, hit), (width - left - w, w));
                    assert_eq!(
                        hit_at(rtl, width - left - w / 2 - 1, width, dpi, slots),
                        Some(hit)
                    );
                }
                for x in 0..width {
                    assert_eq!(
                        hit_at(rtl, x, width, dpi, slots),
                        hit_at(ltr, width - 1 - x, width, dpi, slots),
                        "mask {mask} dpi {dpi} x {x}"
                    );
                    assert_eq!(
                        drop_index(rtl, x, width, dpi, slots, 3),
                        drop_index(ltr, width - 1 - x, width, dpi, slots, 3)
                    );
                }
                let flipped = separators(ltr, width, dpi).map(|x| x.map(|x| width - x));
                assert_eq!(separators(rtl, width, dpi), flipped);
                assert_eq!(
                    slot_center_x(0, rtl, width, 1, dpi),
                    width - slot_center_x(0, ltr, width, 1, dpi)
                );
            }
        }
    }

    #[test]
    fn a_hairline_marks_each_gap_between_tail_sets() {
        let mut shown = Buttons::default();
        shown.widgets[0] = true;
        let width = width_px(shown, 2, 96);
        let lines: Vec<i32> = group_lines(shown, width, 96).collect();
        let (quick, _) = span(shown, width, 96, Hit::Button(Button::Quick));
        assert_eq!((lines.len(), lines[0]), (2, quick - GROUP_DIPS / 2));
    }

    #[test]
    fn separators_sit_between_the_button_groups_and_the_slots() {
        let width = width_px(Buttons::default(), 2, 96);
        // Lead: pad 8 + two buttons 88 = 96, then half of the 8 separator.
        let [lead, tail] = separators(Buttons::default(), width, 96);
        assert_eq!(lead, Some(8 + 88 + 2));
        // Tail: separator 8, quick settings 44, hidden icons 44, the desktop control at the right edge.
        assert_eq!(
            tail,
            Some(width - (8 + 44 + GROUP_DIPS + 44 + STRIP_DIPS) + 8)
        );
        assert_eq!(separators(N, width, 96), [None, None]);
        assert_eq!(separators(only(Button::Start), width, 96)[1], None);
        assert_eq!(separators(only(Button::Desktop), width, 96)[0], None);
    }

    #[test]
    fn a_narrow_bar_hides_the_last_slots() {
        let b = Buttons::default();
        let narrow = width_px(b, 4, 96) - 2 * px(SLOT_DIPS, 96);
        assert_eq!(visible_slots(b, narrow, 96, 4), 2);
    }

    #[test]
    fn a_wide_bar_centres_its_slots_only_when_asked() {
        let b = Buttons::default();
        let wide = width_px(b, 3, 96) + 400;
        let left = span(b, wide, 96, Hit::Slot(0)).0;
        let centred = Buttons { centre: 3, ..b };
        let mid = span(centred, wide, 96, Hit::Slot(0)).0;
        assert_eq!(mid - left, 200);
        let (at, w) = span(centred, wide, 96, Hit::Slot(1));
        assert_eq!(hit_at(centred, at + w / 2, wide, 96, 3), Some(Hit::Slot(1)));
        // A dock exactly as wide as its slots does not move.
        let snug = width_px(b, 3, 96);
        assert_eq!(
            span(centred, snug, 96, Hit::Slot(0)).0,
            span(b, snug, 96, Hit::Slot(0)).0
        );
    }
}
