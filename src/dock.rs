use crate::pins::{self, Pins};
use crate::sort;
use crate::window_model::{Identity, WindowKey, WindowModel};
use windows::Win32::{
    Foundation::{ERROR_CANCELLED, HWND, LPARAM, WPARAM},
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
            SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
            ShowWindowAsync, WM_CLOSE, WS_EX_TOPMOST,
        },
    },
};
use windows::core::{HSTRING, PCWSTR, w};

mod arrange;
pub use arrange::{WindowState, move_to, window_state};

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

/// Browser titles belong to the selected tab. Only a separately grouped web app
/// has a title of its own. Windows taskbar flashes are handled by the host.
fn window_badge(window: &crate::window_model::WindowRecord) -> Badge {
    let exe = window
        .executable
        .as_deref()
        .and_then(|path| path.rsplit(['\\', '/']).next());
    let browser = matches!(
        exe,
        Some(
            "ardia.exe"
                | "arc.exe"
                | "brave.exe"
                | "chrome.exe"
                | "chromium.exe"
                | "firefox.exe"
                | "msedge.exe"
                | "opera.exe"
                | "vivaldi.exe"
                | "zen.exe"
        )
    );
    if browser && !matches!(&window.identity, Identity::Application(id) if id.contains("._crx_")) {
        return Badge::None;
    }
    title_badge(&window.title)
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
    /// The letter drawn on its tile: a routine's, or an app's whose picture cannot be had.
    pub letter: Option<char>,
    /// A recently closed app, kept faded at the end until it opens again (`with_recent`); never stored.
    pub recent: bool,
}

impl DockItem {
    /// An app or routine with no window.
    pub fn idle(identity: Identity) -> Self {
        Self {
            executable: match &identity {
                Identity::Executable(path) => Some(path.clone()),
                _ => None,
            },
            identity,
            windows: Vec::new(),
            active: false,
            badge: Badge::None,
            recent: false,
            members: Vec::new(),
            letter: None,
        }
    }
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
        let badge = window_badge(window);
        match items.last_mut() {
            Some(item) if item.identity == window.identity => {
                item.windows.push(window.key);
                item.active |= window.foreground;
                item.badge = item.badge.max(badge);
                if item.executable.is_none() {
                    item.executable.clone_from(&window.executable);
                }
            }
            _ => items.push(DockItem {
                identity: window.identity.clone(),
                executable: window.executable.clone(),
                windows: vec![window.key],
                active: window.foreground,
                badge,
                recent: false,
                members: Vec::new(),
                letter: None,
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
                    letter: pins.routine(pin).map(|routine| routine.letter()),
                    ..DockItem::idle(pin.clone())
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
pub(crate) const BTN_DIPS: i32 = 52;
/// The Timer tile: wide enough for `59:59`, and for `h:mm:ss` once an hour or more is left.
pub const TIMER_DIPS: u16 = 88;
pub const TIMER_LONG_DIPS: u16 = 96;
/// The room, with a hairline centred in it, between the lead or tail buttons and the slots.
const SEP_DIPS: i32 = 8;
/// The room, with a hairline centred in it, between the tail's sets.
const GROUP_DIPS: i32 = 8;
/// A button beside a hairline reaches this far into its room, so its 28 DIP glyph sits 12 from the hairline,
/// the same as an app icon's edge (40 in a 56 slot) on the other side.
const INNER_DIPS: i32 = 4;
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
    /// Windows' own notification panel, opened with Win+N.
    Notices,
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
            Button::Tray | Button::Notices | Button::Settings | Button::Hide | Button::Desktop => 2,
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
    pub const ALL: [Button; 8] = [
        Button::Start,
        Button::Search,
        Button::TaskView,
        Button::Desktop,
        Button::Quick,
        Button::Places,
        Button::Tray,
        Button::Notices,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    /// What it is called, in Settings and over its own menu.
    pub fn name(self) -> &'static str {
        match self {
            Button::Start => "Start",
            Button::Search => "Search",
            Button::TaskView => "Task View",
            Button::Desktop => "Show desktop",
            Button::Quick => "Command center",
            Button::Places => "Drives and Recycle Bin",
            Button::Tray => "Hidden icons",
            Button::Notices => "Notifications",
            Button::Battery => "Batteries",
            Button::Limits => "AI limits",
            Button::Moon => "Moon",
            Button::Volume => "Volume",
            Button::Brightness => "Brightness",
            Button::Settings => "Settings",
            Button::Hide => "Hide dock",
            Button::Weather => "Weather",
            Button::Prayer => "Prayer",
            Button::Calendar => "Calendar",
            Button::Water => "Water",
            Button::System => "System",
            Button::Timer => "Timer",
            Button::Group => "Readings",
        }
    }
    /// Settings store key.
    pub fn key(self) -> &'static str {
        [
            "dbstart", "dbsearch", "dbtask", "dbdesk", "dbquick", "dbplaces", "dbtray", "dbnotify",
        ][self.index()]
    }
    /// The keys a click sends: the Windows key alone opens Start; the rest are shell shortcuts. None for the
    /// tray chevron and the bell (`anchored`), and quick settings and places, which open their own popups.
    pub fn keys(self) -> Option<&'static [VIRTUAL_KEY]> {
        match self {
            Button::Start => Some(&[VK_LWIN]),
            Button::Search => Some(&[VK_LWIN, VK_S]),
            Button::TaskView => Some(&[VK_LWIN, VK_TAB]),
            Button::Desktop => Some(&[VK_LWIN, VK_D]),
            Button::Quick
            | Button::Places
            | Button::Tray
            | Button::Notices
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

/// The reading tiles' order until the user drags one: `Button::WIDGETS`' own.
pub const ORDER: [u8; 6] = [0, 1, 2, 3, 4, 5];

/// "4,0,1,2,3,5" as an order; `None` unless it names every tile once.
pub fn parse_order(text: &str) -> Option<[u8; 6]> {
    let mut order = ORDER;
    let mut parts = text.split(',');
    for slot in &mut order {
        *slot = parts.next()?.parse().ok().filter(|&index| index < 6)?;
    }
    let every = ORDER.iter().all(|index| order.contains(index));
    (parts.next().is_none() && every).then_some(order)
}

/// Which buttons are on, and the dock's reading direction. Default: Start, Search, quick settings, the hidden-icons chevron, the notifications bell and show-desktop; Task View and Places off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buttons {
    pub shown: [bool; 8],
    pub battery: bool,
    /// The laptop's percent and whether it is plugged in, drawn on that button; `None` without a battery.
    pub charge: Option<(u8, bool)>,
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
    /// The order the reading tiles stand in, as indices into `Button::WIDGETS`; dragged in Settings.
    pub order: [u8; 6],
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
    pub const NONE: Buttons = Buttons::of([false; 8]);
    pub const fn of(shown: [bool; 8]) -> Self {
        Self {
            shown,
            battery: false,
            charge: None,
            settings: false,
            limits: false,
            moon: None,
            volume: false,
            brightness: false,
            widgets: [false; 6],
            order: ORDER,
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
        for index in self.order.into_iter().rev().map(usize::from) {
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
    /// Each tail button and whether a group hairline comes before it: its set (readings, controls, system)
    /// differs from the previous shown button's, never before the first.
    fn tail_gaps(self) -> impl Iterator<Item = (Button, bool)> {
        let mut before = None;
        self.tail().map(move |button| {
            let set = button.set();
            let line = before.is_some_and(|last| last != set);
            before = Some(set);
            (button, line)
        })
    }
    /// Glanceable readings, device controls, then Windows shortcuts.
    fn tail(self) -> impl Iterator<Item = Button> {
        // The moon stays after the calendar wherever that goes.
        let readings = self.order.map(|index| {
            let reading = Button::WIDGETS[usize::from(index)];
            [
                Some(reading),
                (reading == Button::Calendar).then_some(Button::Moon),
            ]
        });
        let controls = [
            Button::Limits,
            Button::Quick,
            Button::Volume,
            Button::Brightness,
            Button::Battery,
            Button::Tray,
            Button::Notices,
            Button::Settings,
            Button::Hide,
            Button::Desktop,
        ];
        readings
            .into_iter()
            .flatten()
            .flatten()
            .chain(controls)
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
        Buttons::of([true, true, false, true, true, false, true, true])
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
            lead * px(BTN_DIPS, dpi) + px(SEP_DIPS - INNER_DIPS, dpi)
        } else {
            0
        }
}
#[inline(never)]
fn tail_px(buttons: Buttons, dpi: u32) -> i32 {
    if !buttons.has_tail() {
        return px(PAD_DIPS, dpi);
    }
    px(SEP_DIPS - INNER_DIPS, dpi)
        + buttons
            .tail_gaps()
            .map(|(button, line)| {
                gap_px(line, dpi)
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

/// A standalone widget strip keeps the dock's trailing pad on both ends, without the slot separator.
pub fn strip_width_px(buttons: Buttons, dpi: u32) -> i32 {
    tail_px(buttons, dpi) - px(SEP_DIPS - INNER_DIPS, dpi) + px(PAD_DIPS, dpi)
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
        Button::Calendar => 68,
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
                .map(|(next, line)| {
                    gap_px(line, dpi)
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

/// The centre of slot or button `hit` for a dock `width_px` wide whose left edge is `dock_x`.
pub fn center_x(dock_x: i32, buttons: Buttons, width_px: i32, hit: Hit, dpi: u32) -> i32 {
    let (left, width) = span(buttons, width_px, dpi, hit);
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
    // The neighbouring button reaches INNER_DIPS into the room, so the hairline is on its cell edge.
    let room = px(SEP_DIPS - INNER_DIPS, dpi);
    [
        (buttons.lead().count() > 0).then(|| at(lead_px(buttons, dpi) - room)),
        buttons
            .has_tail()
            .then(|| at(width_px - tail_px(buttons, dpi) + room)),
    ]
}

/// The pixels between two tail cells: none in a set; the group room less both neighbours' inner reach.
fn gap_px(line: bool, dpi: u32) -> i32 {
    if line {
        px(GROUP_DIPS - 2 * INNER_DIPS, dpi)
    } else {
        0
    }
}

/// Window x of the hairline in each gap between the tail's sets, mirrored like `separators`.
pub fn group_lines(buttons: Buttons, width_px: i32, dpi: u32) -> impl Iterator<Item = i32> {
    buttons
        .tail_gaps()
        .filter(|(_, line)| *line)
        .map(move |(button, _)| {
            let (left, _) = ltr_span(buttons, width_px, dpi, Hit::Button(button));
            let x = left - gap_px(true, dpi) / 2;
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

/// The gap (0 before the first slot) a program dropped at window `x_px` over `slot` is pinned into: the nearer side of
/// the icon, or `None` on its middle, where the app opens the file instead.
pub fn gap_at(buttons: Buttons, x_px: i32, width_px: i32, dpi: u32, slot: usize) -> Option<usize> {
    let (left, cell) = span(buttons, width_px, dpi, Hit::Slot(slot));
    let offset = x_px - left;
    (!folder_drop(offset, cell, dpi))
        .then(|| slot + usize::from((offset > cell / 2) != buttons.rtl))
}

/// Window x of `gap`, the edge its next slot starts at.
pub fn gap_x(buttons: Buttons, width_px: i32, dpi: u32, gap: usize) -> i32 {
    let (left, cell) = span(buttons, width_px, dpi, Hit::Slot(gap));
    if buttons.rtl { left + cell } else { left }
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
    Maximize(WindowKey),
    /// From minimized or from maximized, back to what it was before.
    Restore(WindowKey),
    /// Shell target of a pinned app with no window; `launch` runs it (`perform` only handles window actions).
    Launch(String),
}

/// A folder member's open: its `recent` window (the one its preview lists first), else its first; an idle pin launches.
pub fn open_action(item: &DockItem, recent: Option<WindowKey>) -> Option<Action> {
    recent
        .filter(|key| item.windows.contains(key))
        .or_else(|| item.windows.first().copied())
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

/// Whether a dock click on `item` shows or hides its window list instead of acting: an app in front with several
/// windows. A shortcut key has no dock to anchor a list, so it keeps `action`'s cycling.
pub fn lists_windows(item: &DockItem, foreground: Option<WindowKey>) -> bool {
    item.members.is_empty()
        && item.windows.len() > 1
        && foreground.is_some_and(|key| item.windows.contains(&key))
}

/// The setting for a middle-click on an app.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MiddleClick {
    #[default]
    New,
    Close,
    Nothing,
}
impl MiddleClick {
    pub const ALL: [Self; 3] = [Self::New, Self::Close, Self::Nothing];
    pub fn key(self) -> &'static str {
        ["new", "close", "nothing"][self as usize]
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.key() == key)
    }
    pub fn label(self) -> &'static str {
        ["Open a new window", "Close the window", "Do nothing"][self as usize]
    }
}

/// What one middle-click does.
#[derive(Debug, Eq, PartialEq)]
pub enum Middle {
    Launch(String),
    Close(WindowKey),
    /// Several windows could be meant: their list opens, each with its own close button.
    List,
}

/// A middle-click on `item`. Close never guesses between windows and never launches an app that has none.
pub fn middle_click(item: &DockItem, choice: MiddleClick) -> Option<Middle> {
    match (choice, item.windows.as_slice()) {
        (MiddleClick::New, _) => pins::launch_target(&item.identity).map(Middle::Launch),
        (MiddleClick::Close, [key]) if item.members.is_empty() => Some(Middle::Close(*key)),
        (MiddleClick::Close, [_, _, ..]) if item.members.is_empty() => Some(Middle::List),
        _ => None,
    }
}

/// The one notice for an open whose launches of `names` (dock names, in order) failed; `None` when none failed.
pub fn launch_failure(names: &[String]) -> Option<String> {
    let first = names.first()?;
    let first = if first.is_empty() { "this app" } else { first };
    Some(match names {
        [_] => format!("Couldn't open {first}."),
        [_, second] => format!("Couldn't open {first} and {second}."),
        _ => format!("Couldn't open {first} and {} more.", names.len() - 1),
    })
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
    empty_input() && perform(Action::Activate(key))
}

fn empty_input() -> bool {
    send_events(&[INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    }])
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

/// Starts a not-running pin through the shell on a worker (`launch`), on the user's click only.
pub fn launch(target: &str) {
    crate::launch::open(
        crate::launch::Target::new(target),
        crate::launch::Failure::Say("Windows couldn't open this app."),
    );
}

/// The shell call itself, only for a short-lived worker: it has no message loop, so the call must finish its launch
/// before the thread ends (`SEE_MASK_NOASYNC`). No UI on failure (a missing target would open an error box); false
/// means it did not start. A user who says no to the administrator prompt chose that, so it is no failure.
#[expect(
    clippy::disallowed_methods,
    reason = "the one shell call, made on a worker (`launch`, `removal`)"
)]
pub fn shell(target: &str, parameters: Option<&str>, admin: bool) -> bool {
    let file = HSTRING::from(target);
    let parameters = parameters.map(HSTRING::from);
    let owner = if admin {
        // Windows shows the prompt in front only for the window in front; else it waits in the hidden taskbar.
        // SAFETY: a scalar foreground query.
        unsafe { GetForegroundWindow() }
    } else {
        HWND::default()
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        hwnd: owner,
        lpVerb: if admin { w!("runas") } else { PCWSTR::null() },
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: parameters
            .as_ref()
            .map_or(PCWSTR::null(), |text| PCWSTR(text.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info`, `file` and `parameters` outlive the call; no process handle is requested, so nothing is left to close.
    started(unsafe { ShellExecuteExW(&mut info) })
}

fn started(result: windows::core::Result<()>) -> bool {
    result.map_or_else(
        |error| error.code() == ERROR_CANCELLED.to_hresult(),
        |()| true,
    )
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
    // A middle-click, like a wheel turn, does not count as input that may switch windows.
    empty_input();
    for key in windows.iter().filter(|&&key| valid_target(key)) {
        let window = HWND(key.handle as *mut _);
        // SAFETY: scalar requests to a revalidated foreign HWND.
        unsafe {
            // Active first (a minimized one stays minimized): its question about unsaved work would open behind others.
            let _ = SetForegroundWindow(window);
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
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
    if valid_target(key) {
        order(HWND(key.handle as *mut _), on);
    }
}

/// The order change alone, posted to the window's thread: an app that hangs never holds up the host.
fn order(window: HWND, on: bool) {
    let order = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: a z-order change only (no move, size or activation); a stale handle just fails.
    let _ = unsafe {
        SetWindowPos(
            window,
            Some(order),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        )
    };
}

/// Executes a dock action and describes the recovery when Windows declines it (a launch tells that later).
pub fn action_failure(action: Action) -> Option<&'static str> {
    let (succeeded, message) = match action {
        Action::Launch(target) => {
            launch(&target);
            return None;
        }
        Action::Activate(_) => (perform(action), "Can't switch. Try the Windows taskbar."),
        Action::Minimize(_) => (perform(action), "Windows couldn't minimize this window."),
        Action::Maximize(_) => (perform(action), "Windows couldn't maximize this window."),
        Action::Restore(_) => (perform(action), "Windows couldn't restore this window."),
    };
    (!succeeded).then_some(message)
}

/// Returns false when the target is gone or Windows refused foreground; never forces focus.
pub fn perform(action: Action) -> bool {
    let key = match action {
        Action::Activate(key)
        | Action::Minimize(key)
        | Action::Maximize(key)
        | Action::Restore(key) => key,
        Action::Launch(_) => return false, // It goes through `launch`.
    };
    if !valid_target(key) {
        return false;
    }
    let window = HWND(key.handle as *mut _);
    // SAFETY: revalidated foreign HWND; asynchronous show calls never block on its message procedure.
    unsafe {
        match action {
            Action::Minimize(_) => ShowWindowAsync(window, SW_MINIMIZE).as_bool(),
            Action::Maximize(_) => {
                ShowWindowAsync(window, SW_MAXIMIZE).as_bool()
                    && SetForegroundWindow(window).as_bool()
            }
            Action::Restore(_) => {
                ShowWindowAsync(window, SW_RESTORE).as_bool()
                    && SetForegroundWindow(window).as_bool()
            }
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
mod tests;
