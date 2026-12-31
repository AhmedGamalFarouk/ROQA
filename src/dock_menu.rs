//! Dock context menu (features B3): right-click on a slot opens a small owned popup above it with the
//! actions that apply to that slot. It is not `TrackPopupMenu`, which is modal and would stop the host
//! loop. The popup exists only while open, takes the foreground, and ends on a
//! press elsewhere, losing the foreground, its slot changing or a full-screen app; closed, it costs nothing.
use crate::{
    dock::{self, Button, DockItem},
    edge::{ListRow, ROW_H, list_layout, mix_percent, row_rect},
    graphics::{Canvas, Graphics, ListScene, Readings},
    icons::IconPixels,
    layout::Bounds,
    motion::{self, Tween},
    native_window::{self, NativeWindow},
    picker_font::PickerFont,
    pins::{self, Pins},
    routine::{Output, Step},
    theme::Palette,
    window_model::{Identity, WindowKey},
};
pub(crate) mod card;
mod command;
mod folder;
mod gauges;
pub(crate) mod levels;
mod name_box;
mod routine_card;
pub use command::{REFUSED, SLIDER_END, SLIDER_LEFT, SLIDER_LONG};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT},
        Graphics::Gdi::{DeleteObject, HBRUSH},
        UI::Input::KeyboardAndMouse::{
            ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT,
            VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
        },
        UI::WindowsAndMessaging::{
            DestroyWindow, GetCursorPos, MSG, RemovePropW, WM_KEYDOWN, WM_LBUTTONDOWN,
            WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN,
            WM_RBUTTONUP, WindowFromPoint,
        },
    },
    core::{Result, w},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// What the menu is for, over its rows, with a reading at the right: "name" or "name\treading" in `Spec::titles`.
    Title,
    OpenFolder,
    /// A routine's menu and pages (`host/routines.rs`).
    Routine(RoutineRow),
    Group,
    GroupTarget(usize),
    Rename,
    SaveName,
    Dissolve,
    RemoveMember,
    Member(usize),
    MemberMenu(usize),
    Label,
    Battery,
    /// An AI limit window: its used percent, drawn as a capsule bar; its text is in `Spec::titles`.
    Limit(u8),
    /// A tool's name and its one caption ("name", a tab, "caption", in `Spec::titles`) over its limit rows.
    LimitHead,
    /// An AI limit window past its reset: a bare track, no percent; its text is in `Spec::titles`.
    LimitWait,
    /// The Limits popup's Refresh row, and whether a read is running or waiting (it then ignores the pointer).
    Refresh(bool),
    /// The moon popup's hero: the lit share in percent and whether the lit limb is on the right; its three
    /// lines are in `Spec::titles`. It stands `MOON_HERO` DIPs taller than a row.
    Moon(u8, bool),
    /// Clipboard QR's card: the clip's preview on its first line and the module rows (`1` dark) after it, in
    /// `Spec::titles`. One read-only row, `QR_HERO` DIPs taller than a row.
    Qr,
    /// Shelf > Copied's right-click row; the clip itself rides in `Spec::identity`.
    ShowQr,
    /// A read-only two-column row (moon dates, weather hours, Command Center readouts): `Spec::titles` holds
    /// "label\tvalue".
    Pair,
    /// A Calendar row, the weekday header or a week: today's column, the columns ringed as a picked day (bit n
    /// for column n) and the columns under a range's band. Columns count day columns only; a leading week number
    /// rides as an eighth text field (`Spec::titles`). In the two-date modes the band's bit 7 (`TWO_DATES`) is set
    /// and a day field is `click CELL_SEP big CELL_SEP small` (`widgets::dual_cell`).
    CalendarWeek(Option<u8>, u8, u8),
    Widget(WidgetAction),
    /// A row of the dock's Group card: the widget's glyph, name and reading ("name", a tab, "reading" in `Spec::titles`).
    Tile(dock::Button),
    /// A widget card's header: its title and right-hand caption, "title\tcaption" in `Spec::titles`.
    Head,
    /// A card's line of voice (`Spec::titles`).
    Note,
    /// The Weather card's hero: the sky picture; "29°\tPlace\tCondition" in `Spec::titles`.
    Hero(crate::weather::Icon),
    /// The Weather card's forecast band: one "label\ttemp\ticon" line per hour in `Spec::titles`, `icon` an
    /// index into `Icon::ALL`.
    Hours,
    /// The Water card's hero: the live glass, glasses drunk and the daily goal (a pip per glass, a bar past twelve);
    /// the next reminder line is in `Spec::titles`.
    Glass(u8, u8),
    /// The Timer card's ring: elapsed thousandths and whether it is paused; the time is in `Spec::titles`.
    Ring(u16, bool),
    /// The Prayer card's hero: the next prayer's time over how much of the wait has passed, in thousandths;
    /// "time\tcaption\tdate" in `Spec::titles`.
    Wait(u16),
    /// A Prayer card row, 0 passed, 1 next, 2 later; "name\ttime" in `Spec::titles`.
    Slot(u8),
    /// The Calendar card's month bar (its title in `Spec::titles`), and whether it shows a month but today's.
    Month(bool),
    /// A System card meter: its used percent, `None` while there is none; "label\tvalue" in `Spec::titles`.
    Meter(Option<u8>),
    /// A slider row of the volume and brightness popups: its level in percent and whether it is muted; its name
    /// is in `Spec::titles`.
    Level(u8, bool),
    /// A stable brightness monitor slot: true while reading, false when unsupported.
    LevelState(bool),
    /// An output device row of the volume popup (an index into the host's list) and whether it is the default.
    Device(usize, bool),
    NewInstance,
    /// One of the app's own tasks (an index into `Menu::jump`); its name is in `Spec::titles`.
    Task(usize),
    RunAdmin,
    /// Select the app's executable in File Explorer.
    OpenFileLocation,
    Close(WindowKey),
    CloseAll,
    /// Keep the one window above the others, or let it go (which one is offered follows its state).
    OnTop(WindowKey),
    OffTop(WindowKey),
    Minimize(WindowKey),
    Maximize(WindowKey),
    Restore(WindowKey),
    /// To the display on the right, or round to the first (`topology::next_display`).
    MoveOn(WindowKey),
    Pin,
    Unpin,
    /// Hide a running, unpinned app from the dock (Settings lists it to bring back).
    Hide,
    /// Switch a dock button off, as its row in Settings does.
    HideButton(Button),
    RemoveShelf,
    UndoShelf,
    /// Hide the dock, as its shortcut does ("Hide dock" and the shortcut, in `Spec::titles`).
    HideDock,
    /// The app menu (right-click on the notch or the dock outside an app slot).
    Settings,
    Quit,
    /// A row of the quick settings popup; its text is the setting's state (`Spec::titles`).
    Quick(Quick),
    QuickTile(Quick, bool, bool),
    WindowsLink(WindowsLink),
    /// A row of the Places popup (an index into the host's list); its text is in `Spec::titles`.
    Place(usize),
    /// The Eject row under a USB drive's Place row (the same index); its text is in `Spec::titles`.
    Eject(usize),
    /// A row of a folder stack, or a recent file in an app's menu (an index into the host's list of files); its text is
    /// in `Spec::titles`.
    File(usize),
    /// Pin the Downloads folder to the dock (offered in the app menu until it is pinned).
    PinDownloads,
    /// A prayer's edit menu (`tracking::State::EDITS`): record this state (`State as u8`; 0 clears). The prayer
    /// and day it is about are the host's (`TrackRun::editing`).
    PrayerMark(u8),
    /// Open the prayer calendar on that prayer's day.
    PrayerLog,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoutineRow {
    /// In the dock's own menu: makes one.
    New,
    /// The hover card's header: how many steps the routine has.
    Count(u8),
    /// A step on the hover card, "label\tvalue" in `Spec::titles`.
    Shown(Step),
    Run,
    Edit,
    Remove,
    /// A page's title or remark: it does nothing.
    Head,
    /// A step and what it is set to, "label\tvalue" in `Spec::titles`: opens its page.
    Step(Step),
    /// The top of a step's page: back to the steps.
    Back(Step),
    /// A choice on a step's page (`host/routines.rs` knows which) and whether it is the one set.
    Pick(Step, usize, bool),
}
impl RoutineRow {
    fn label(self) -> &'static str {
        match self {
            Self::New => "New routine",
            Self::Run => "Run",
            Self::Edit => "Edit steps",
            Self::Remove => "Remove routine",
            Self::Count(_)
            | Self::Shown(_)
            | Self::Head
            | Self::Step(_)
            | Self::Back(_)
            | Self::Pick(..) => "Routine",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetAction {
    MonthBack,
    MonthNext,
    MonthToday,
    CalendarDates,
    /// A Calendar day of the month that shows (1 to 31) was clicked.
    Day(u8),
    /// The Calendar's Remind me: the reminder box for the picked day.
    RemindDay,
    WaterAdd,
    WaterRemove,
    /// A card without a place: open Settings on the city field.
    SetCity,
    TimerPause,
    TimerExtend,
    TimerResume,
    TimerCancel,
    /// The Prayer card's "Mark as fasted" row (Ramadan mode).
    FastTick,
    /// The Prayer card's week of tracking: opens the prayer calendar.
    PrayerLog,
}

/// What a quick settings row does when pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Airplane,
    Hotspot,
    WifiPage,
    BluetoothPage,
    WifiSettings,
    BluetoothSettings,
    Connect(usize),
    Back,
    /// A network page's row that does nothing when pressed (a Bluetooth device, the connected network); true
    /// for a Wi-Fi network.
    Row(bool),
    WiFi,
    Bluetooth,
    /// The battery line, over the power modes, with the laptop's charge (`power::Raw::charge`); nothing to press.
    Power(Option<(u8, bool)>),
    /// The arrows at the end of the volume, the brightness and the battery rows: each app's sound and where it
    /// plays, each screen's brightness, and the connected devices.
    Sound,
    Screens,
    Devices,
    /// One of the three power modes (`quick::CHOICES`).
    Choice(u8),
    /// The control panel's round button for ROQA's Settings.
    Settings,
    KeepAwake,
    Lock,
    Sleep,
    Theme,
    /// The Theme tile's chevron: the page listing every theme.
    ThemePage,
    /// A row of the theme page: switch to this theme.
    PickTheme(crate::theme::Theme),
    /// The words under the theme page's pictures.
    ThemeNote,
    /// A right-click on a tile: open that tile's Windows settings page (`command::settings`).
    Open(&'static str),
}
/// Fixed, ordinary shell launches from the right-click menus of the dock's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsLink {
    Settings,
    Apps,
    System,
    Network,
    Power,
    Explorer,
    TaskManager,
    /// Not a shell launch: the screen-text picker (`ocr.rs`); its target is empty.
    ScreenText,
    Sound,
    Display,
    Notifications,
    Search,
    Multitasking,
    Storage,
    Taskbar,
}
impl WindowsLink {
    /// The Start button's.
    pub const START: [Self; 8] = [
        Self::Settings,
        Self::Apps,
        Self::System,
        Self::Network,
        Self::Power,
        Self::Explorer,
        Self::TaskManager,
        Self::ScreenText,
    ];
    pub fn details(self) -> (&'static str, &'static str) {
        match self {
            Self::Settings => ("Windows settings", "ms-settings:"),
            Self::Apps => ("Installed apps", "ms-settings:appsfeatures"),
            Self::System => ("System", "ms-settings:about"),
            Self::Network => ("Network settings", "ms-settings:network"),
            Self::Power => ("Power and battery", "ms-settings:powersleep"),
            Self::Explorer => ("File Explorer", "explorer.exe"),
            Self::TaskManager => ("Task Manager", "taskmgr.exe"),
            Self::ScreenText => ("Copy text from screen", ""),
            Self::Sound => ("Volume settings", "ms-settings:sound"),
            Self::Display => ("Brightness settings", "ms-settings:display"),
            Self::Notifications => ("Notification settings", "ms-settings:notifications"),
            Self::Search => ("Search settings", "ms-settings:search-permissions"),
            Self::Multitasking => ("Multitasking settings", "ms-settings:multitasking"),
            Self::Storage => ("Storage settings", "ms-settings:storagesense"),
            Self::Taskbar => ("Taskbar settings", "ms-settings:taskbar"),
        }
    }
}
impl Item {
    pub fn label(self) -> &'static str {
        match self {
            Item::OpenFolder => "Open together",
            Item::Routine(row) => row.label(),
            Item::Group => "Add to folder",
            Item::GroupTarget(_) => "New folder",
            Item::Rename => "Rename",
            Item::SaveName => "Save name",
            Item::Dissolve => "Split folder",
            Item::RemoveMember => "Remove from folder",
            Item::Member(_) | Item::MemberMenu(_) => "App",
            Item::Title
            | Item::Label
            | Item::Battery
            | Item::Limit(_)
            | Item::LimitHead
            | Item::LimitWait
            | Item::Refresh(_)
            | Item::Moon(..)
            | Item::Qr
            | Item::Pair
            | Item::CalendarWeek(..)
            | Item::Widget(_)
            | Item::Tile(_)
            | Item::Head
            | Item::Note
            | Item::Hero(_)
            | Item::Hours
            | Item::Glass(..)
            | Item::Ring(..)
            | Item::Wait(_)
            | Item::Slot(_)
            | Item::Month(_)
            | Item::Meter(_)
            | Item::Level(..)
            | Item::LevelState(_)
            | Item::Device(..) => "",
            Item::Task(_) => "Task",
            Item::RunAdmin => "Run as administrator",
            Item::NewInstance => "New window",
            Item::OpenFileLocation => "Open file location",
            Item::Close(_) => "Close window",
            Item::CloseAll => "Close all windows",
            Item::OnTop(_) => "Keep on top",
            Item::OffTop(_) => "Stop keeping on top",
            Item::Minimize(_) => "Minimize",
            Item::Maximize(_) => "Maximize",
            Item::Restore(_) => "Restore",
            Item::MoveOn(_) => "Move to next display",
            Item::Pin => "Pin to dock",
            Item::Unpin => "Unpin from dock",
            Item::Hide => "Hide from dock",
            Item::HideButton(_) => "Hide this button",
            Item::RemoveShelf => "Remove from Shelf",
            Item::ShowQr => "Show QR code",
            Item::UndoShelf => "Undo removal",
            Item::HideDock => "Hide dock",
            Item::Settings => "Settings",
            Item::Quit => "Quit ROQA",
            Item::Quick(_) | Item::QuickTile(..) => "Setting",
            Item::WindowsLink(link) => link.details().0,
            Item::Place(_) => "Place",
            Item::Eject(_) => "Eject",
            Item::File(_) => "File",
            Item::PinDownloads => "Pin Downloads",
            Item::PrayerMark(state) => crate::tracking::State::from_index(state).action(),
            Item::PrayerLog => "Open prayer calendar",
        }
    }
}

/// The `.exe` that Open file location selects: an absolute drive-letter path only, so a packaged app, a relative
/// path and a UNC path never qualify. Whether it is still a local file is checked on activation (`launch`).
pub fn file_location(identity: &Identity) -> Option<String> {
    let path = pins::launch_target(identity)?;
    let bytes = path.as_bytes();
    (bytes.get(1) == Some(&b':')
        && bytes.get(2) == Some(&b'\\')
        && path.to_lowercase().ends_with(".exe"))
    .then_some(path)
}

/// What can be done to one window right now, except Close.
fn window_items(key: WindowKey) -> Vec<Item> {
    let mut list = vec![if dock::is_on_top(key) {
        Item::OffTop(key)
    } else {
        Item::OnTop(key)
    }];
    list.extend(state_items(
        key,
        dock::window_state(key).unwrap_or_default(),
    ));
    list
}

fn state_items(key: WindowKey, state: dock::WindowState) -> Vec<Item> {
    let restore = state.minimized || state.maximized;
    [
        (state.can_minimize && !state.minimized, Item::Minimize(key)),
        (state.can_maximize && !restore, Item::Maximize(key)),
        (restore, Item::Restore(key)),
        (state.can_move, Item::MoveOn(key)),
    ]
    .into_iter()
    .filter_map(|(offered, item)| offered.then_some(item))
    .collect()
}

/// The menu of one window in a preview: its title, what can be done to it, and Close last.
pub fn preview_items(key: WindowKey) -> Vec<Item> {
    let mut list = vec![Item::Title];
    list.extend(window_items(key));
    list.push(Item::Close(key));
    list
}

/// The actions that apply to a dock slot, setup first and Close last so a slip never closes a window: New window
/// when the app can be launched, Keep on top, Pin or Unpin, Add to folder (only with `groupable`, a folder it can
/// join), Remove from folder, Hide, then Close window while it has windows (a pinned app that is not running has none).
pub fn items(item: &DockItem, pins: &Pins, groupable: bool) -> Vec<Item> {
    if !item.members.is_empty() {
        return vec![Item::OpenFolder, Item::Rename, Item::Dissolve];
    }
    if matches!(item.identity, Identity::Routine(_)) {
        return vec![
            Item::Routine(RoutineRow::Run),
            Item::Routine(RoutineRow::Edit),
            Item::Rename,
            Item::Routine(RoutineRow::Remove),
        ];
    }
    let launchable = pins::launch_target(&item.identity).is_some();
    let pin = dock::pinned_as(item, pins);
    let mut list = Vec::with_capacity(4);
    if launchable {
        list.push(Item::NewInstance);
        // Not for a folder member: its menu keeps the folder actions only.
        if file_location(&item.identity).is_some()
            && pin.as_ref().is_none_or(|pin| pins.folder(pin).is_none())
        {
            list.push(Item::OpenFileLocation);
        }
    }
    if let [key] = item.windows.as_slice() {
        list.extend(window_items(*key));
    }
    match &pin {
        Some(_) => list.push(Item::Unpin),
        None if launchable => list.push(Item::Pin),
        None => {}
    }
    if launchable && groupable {
        list.push(Item::Group);
    }
    if pin.as_ref().is_some_and(|pin| pins.folder(pin).is_some()) {
        list.push(Item::RemoveMember);
    }
    if launchable && pin.is_none() {
        list.push(Item::Hide);
    }
    match item.windows.as_slice() {
        [] => {}
        [key] => list.push(Item::Close(*key)),
        _ => list.push(Item::CloseAll),
    }
    list
}

/// A dock button's own menu: its name, the Windows pages behind it, hiding it when Settings has a switch for it
/// (`hides`), hiding the whole dock, and the app menu.
pub fn button_items(button: Button, hides: bool) -> Vec<Item> {
    use WindowsLink as W;
    let pages: &[W] = match button {
        Button::Start => {
            return std::iter::once(Item::Title)
                .chain(W::START.map(Item::WindowsLink))
                .collect();
        }
        Button::Search => &[W::Search],
        Button::TaskView => &[W::Multitasking],
        Button::Quick => &[W::Network, W::Sound, W::Display, W::Power],
        Button::Places => &[W::Storage],
        Button::Tray => &[W::Taskbar],
        Button::Notices => &[W::Notifications],
        _ => &[],
    };
    std::iter::once(Item::Title)
        .chain(pages.iter().copied().map(Item::WindowsLink))
        .chain(hides.then_some(Item::HideButton(button)))
        .chain([Item::HideDock])
        .chain(APP_ITEMS)
        .collect()
}

/// A row that stands before a menu's own actions: its title, or one of the app's jump list.
fn leads(item: Item) -> bool {
    matches!(
        item,
        Item::Title | Item::File(_) | Item::Task(_) | Item::RunAdmin
    )
}

/// The jump list's rows, each with its words.
fn jump_rows(jump: &crate::jump::Jump) -> Vec<(Item, String)> {
    let files = jump.files.iter().enumerate();
    // The app's own "New window" task ("Open new window" in Firefox) would say what the menu already does.
    let own = Item::NewInstance.label().to_lowercase();
    let tasks = (jump.tasks.iter().enumerate())
        .filter(|(_, task)| !task.title.to_lowercase().ends_with(&own));
    let admin = jump.program.is_some().then_some(Item::RunAdmin);
    files
        .map(|(index, (name, _))| (Item::File(index), name.clone()))
        .chain(tasks.map(|(index, task)| (Item::Task(index), task.title.clone())))
        .chain(admin.map(|item| (item, item.label().into())))
        .collect()
}

/// Whether a menu opened for `identity` with `shown` actions still describes `now`, the dock's item in
/// that slot. False once the slot holds another app or its actions changed (its last window closed, a pin
/// changed), which ends the menu. The title and the rows `Menu::add_jump` put above them say nothing about the slot.
pub fn describes(
    identity: &Identity,
    shown: &[Item],
    windows: &[WindowKey],
    now: Option<&DockItem>,
    pins: &Pins,
) -> bool {
    let shown = &shown[shown.iter().take_while(|item| leads(**item)).count()..];
    now.and_then(|tile| {
        if tile.identity == *identity
            && (tile.members.is_empty() || !shown.contains(&Item::RemoveMember))
        {
            Some(tile)
        } else {
            tile.members
                .iter()
                .find(|member| member.identity == *identity)
        }
    })
    .is_some_and(|now| {
        now.identity == *identity
            && (shown.contains(&Item::SaveName)
                || shown.iter().any(|item| {
                    matches!(
                        item,
                        Item::GroupTarget(_)
                            | Item::Routine(RoutineRow::Head | RoutineRow::Back(_))
                    )
                })
                || (now.windows == windows
                    && shown == items(now, pins, shown.contains(&Item::Group))))
    })
}

/// Where the menu window goes (physical pixels): centred over `slot_x`, its bottom edge on the dock's top
/// (the window's transparent margin is the gap), kept inside the work area.
pub fn place(slot_x: i32, dock: Bounds, work: Bounds, size: (i32, i32)) -> Bounds {
    let (width, height) = size;
    Bounds {
        x: (slot_x - width / 2).clamp(work.x, (work.x + work.width - width).max(work.x)),
        y: (dock.y - height).max(work.y),
        width,
        height,
    }
}

/// The app menu's actions, offered where no dock app slot was clicked.
pub const APP_ITEMS: [Item; 2] = [Item::Settings, Item::Quit];
/// A Calendar week row of the two-date modes: its band's bit 7, and the field separator inside a day cell.
pub const TWO_DATES: u8 = 0x80;
pub const CELL_SEP: char = '\u{1f}';

/// Where an app menu opens below the notch: centred on the pointer column, its top on `bottom`, inside the work area.
fn place_below(x: i32, bottom: i32, work: Bounds, size: (i32, i32)) -> Bounds {
    let (width, height) = size;
    Bounds {
        x: (x - width / 2).clamp(work.x, (work.x + work.width - width).max(work.x)),
        y: bottom.min((work.y + work.height - height).max(work.y)),
        width,
        height,
    }
}

/// Clipboard QR's card: owned by the right-clicked notch `dock`, centred on it with its window top on the collapsed
/// pill's bottom (`pill_bottom`, so the panel sits one margin under it), inside that notch's own work area. `text`
/// is the caption line, then the module rows.
pub fn qr_card(
    dock: HWND,
    notch: Bounds,
    pill_bottom: i32,
    work: Bounds,
    dpi: u32,
    text: String,
) -> Spec {
    Spec {
        dock,
        slot: APP,
        identity: Identity::Unavailable(0),
        windows: Vec::new(),
        items: vec![Item::Qr],
        dock_bounds: notch,
        work,
        dpi,
        app: "QR code".into(),
        titles: vec![text],
        icons: Vec::new(),
        x: notch.x + notch.width / 2,
        below: Some(pill_bottom),
        return_to: None,
    }
}

/// What the host does with a message offered to the menu.
pub enum Event {
    /// Not the menu's business.
    Ignored,
    Consumed,
    /// Close it. A press that was on another ROQA window still goes on to that window.
    Dismiss,
    Choose(Item),
    /// A slider row (by index) was dragged or wheeled to this percent.
    Level(usize, u8),
    /// A press on an app row's icon: mute it or unmute it.
    Mute(usize),
}

/// `Spec::slot` of a menu that describes no dock item (the app menu, quick settings, places, a folder stack).
pub const APP: usize = usize::MAX;

/// What to open: the dock slot and what it holds.
pub struct Spec {
    pub dock: HWND,
    pub slot: usize,
    pub identity: Identity,
    pub windows: Vec<WindowKey>,
    pub items: Vec<Item>,
    pub dock_bounds: Bounds,
    pub work: Bounds,
    pub dpi: u32,
    pub app: String,
    /// Row text and icon per item when the labels are not fixed (quick settings, Places, folder rows); empty otherwise.
    pub titles: Vec<String>,
    pub icons: Vec<Option<Arc<IconPixels>>>,
    /// The screen column the menu centres on (a slot's centre, or the pointer), and `Some(bottom)` to open it
    /// below that screen row (the notch) instead of above the dock.
    pub x: i32,
    pub below: Option<i32>,
    /// The window that had the foreground, which gets it back when the menu ends.
    pub return_to: Option<WindowKey>,
}

/// A month change: the rows it replaced, its direction and how far it slid.
struct WeekSlide {
    rows: Vec<(Item, String)>,
    dir: f32,
    tween: Tween,
}
impl WeekSlide {
    fn rest() -> Self {
        Self {
            rows: Vec::new(),
            dir: 0.0,
            tween: Tween::rest(1.0),
        }
    }
    /// A month change: `shown` (the rows on screen now) slide out, the next rows slide in. While a slide runs,
    /// a further change keeps it: it lands on the newest rows, with no snap to the month in between.
    fn start(&mut self, shown: impl FnOnce() -> Vec<(Item, String)>, dir: f32, now: Instant) {
        if self.tween.running(now) {
            return;
        }
        (self.rows, self.dir, self.tween) = (shown(), dir, Tween::rest(0.0));
        self.tween.retarget(1.0, motion::PAGE_TIME, motion::SLIDE);
    }
    /// Back to today: no slide, the rows swap at once.
    fn cancel(&mut self) {
        self.tween = Tween::rest(1.0);
    }
}

pub struct Menu {
    /// While a file is over it: its rows take drops. First, so it ends before the window does.
    taker: Option<crate::shelf_os::Taker>,
    pub targets: Vec<Identity>,
    /// The sound outputs a routine's page lists.
    pub outputs: Vec<Output>,
    /// What `add_jump` added.
    pub jump: crate::jump::Jump,
    canvas: Canvas,
    window: NativeWindow,
    dock: HWND,
    pub slot: usize,
    pub identity: Identity,
    pub windows: Vec<WindowKey>,
    items: Vec<Item>,
    titles: Vec<String>,
    icons: Vec<Option<Arc<IconPixels>>>,
    dpi: u32,
    /// The monitor's DPI; `dpi` is this, or less for a card that must fit the work area.
    native_dpi: u32,
    levels: Option<levels::Origin>,
    /// Pointer position for the app icon hover, independent of row wheel selection.
    icon_hover: Option<usize>,
    selected: Option<usize>,
    /// Where the pointer rested at the last key: Windows repeats a move there, and it must not take the row back.
    keyed: Option<POINT>,
    /// Wheel movement kept toward the Calendar card's next month.
    wheel: i32,
    drawn: Option<Option<usize>>,
    pub return_to: Option<WindowKey>,
    pub bounds: Bounds,
    pub hover_popup: bool,
    pub hover_hit: Option<dock::Hit>,
    /// The widget whose card this is when the Group button (not that tile) is what keeps it open.
    pub grouped: Option<dock::Button>,
    pub close_at: Option<Instant>,
    /// The subject is gone for good (a timer that ended): the card eases out, stays out whatever the pointer does and
    /// takes no press (`end`).
    ended: bool,
    /// The recovery action (Refresh, Set city) a press landed on: its release counts only on the same row, still the
    /// same enabled one (`recovery`).
    armed: Option<(usize, Item)>,
    reveal: Tween,
    /// The Water card's glass: its level and ripple follow the rows (the dock tile's maths), and `wake` is the
    /// one gentle ripple it runs once the reveal has ended.
    water: Readings,
    wake: bool,
    /// The calendar's month slide (see `slide_weeks`).
    weeks: WeekSlide,
    visible_rows: usize,
    offset: usize,
    edit: Option<HWND>,
    /// The slider row the pointer holds, with the capture.
    grab: Option<usize>,
    work: Bounds,
    anchor: (i32, Bounds, Option<i32>),
    palette: Palette,
    edit_brush: Option<HBRUSH>,
    edit_font: Option<PickerFont>,
}
/// The glasses drunk and the goal of a Water card's hero row, when the rows have one.
fn glass_of(items: &[Item]) -> Option<(u8, u8)> {
    items.iter().find_map(|item| match *item {
        Item::Glass(drank, goal) => Some((drank, goal)),
        _ => None,
    })
}
/// A row's text: its window title when it has one, else the action's fixed label.
fn row_label<'a>(items: &'a [Item], titles: &'a [String], index: usize) -> &'a str {
    titles
        .get(index)
        .map_or_else(|| items[index].label(), String::as_str)
}

/// Whether the pointer or the arrow keys can light a row: the others only say something.
fn selectable(item: Item) -> bool {
    !card::inert(item)
        && !command::inert(item)
        && !matches!(
            item,
            Item::Title
                | Item::Label
                | Item::Routine(RoutineRow::Head | RoutineRow::Count(_) | RoutineRow::Shown(_))
                | Item::LevelState(_)
                | Item::Battery
                | Item::Limit(_)
                | Item::LimitHead
                | Item::LimitWait
                | Item::Refresh(true)
                | Item::Moon(..)
                | Item::Qr
                | Item::Pair
                | Item::CalendarWeek(..)
                | Item::Month(_)
        )
}

/// The row an arrow key lights from `at`: the next (`down`) or previous one that can be, around the ends. From
/// nothing lit it is the first or the last.
fn next_row(items: &[Item], at: Option<usize>, down: bool) -> Option<usize> {
    let count = items.len();
    (1..=count)
        .map(|step| match (at, down) {
            (Some(at), true) => (at + step) % count,
            (Some(at), false) => (at + count - step) % count,
            (None, true) => step - 1,
            (None, false) => count - step,
        })
        .find(|&row| selectable(items[row]))
}

/// What a press at window column `x` on the Calendar card's month bar does: the arrow capsules at its ends step a
/// month, the `Today` capsule (while another month shows) and the title go back to this one. The bar is `rect`.
fn month_click(rect: Bounds, x: i32, browsing: bool, dpi: u32) -> Option<WidgetAction> {
    let arrow = dock::px(card::ARROW, dpi);
    if x < rect.x + arrow {
        Some(WidgetAction::MonthBack)
    } else if x >= rect.x + rect.width - arrow {
        Some(WidgetAction::MonthNext)
    } else {
        browsing.then_some(WidgetAction::MonthToday)
    }
}

/// The Calendar day under window column `x` of a week row `rect` whose text is `text`: a leading week-number
/// column (24 DIPs, present when the text has 8 fields) and a blank cell or the weekday header give nothing.
fn day_click(rect: Bounds, x: i32, text: &str, dpi: u32) -> Option<WidgetAction> {
    let mut fields: Vec<&str> = text.split('\t').collect();
    let mut left = rect.x;
    if fields.len() == 8 {
        fields.remove(0);
        left += dock::px(24, dpi);
    }
    let width = rect.x + rect.width - left;
    let column = usize::try_from(x - left).ok()? * 7 / usize::try_from(width.max(1)).ok()?;
    fields
        .get(column)?
        .split(CELL_SEP)
        .next()?
        .parse()
        .ok()
        .map(WidgetAction::Day)
}

fn point(lparam: windows::Win32::Foundation::LPARAM) -> (i32, i32) {
    (
        i32::from((lparam.0 & 0xffff) as u16 as i16),
        i32::from((lparam.0 >> 16) as u16 as i16),
    )
}

/// DIPs the moon hero (92 high, then its divider and gap, 6) stands over one row.
const MOON_HERO: i32 = 98 - ROW_H;
/// DIPs the QR card's one row (238 paper tile, 6 gap, 34 caption) stands over one row.
const QR_HERO: i32 = 278 - ROW_H;
/// A menu's title is a little shorter than a row, in DIPs.
const TITLE_H: i32 = 32;
/// The extra height of a list that opens with a title, the moon hero or the QR card.
fn hero(items: &[Item], dpi: u32) -> i32 {
    match items.first() {
        Some(Item::Title) => dock::px(TITLE_H, dpi) - dock::px(ROW_H, dpi),
        Some(Item::Moon(..)) => dock::px(MOON_HERO, dpi),
        Some(Item::Qr) => dock::px(QR_HERO, dpi),
        _ => 0,
    }
}

/// What a popup over a dock really has: the work area down to the dock's top edge (`place` puts its bottom there), so
/// a card shrinks to the space above the dock and never overlaps it. A popup below a notch keeps the work area.
fn room(work: Bounds, dock: Bounds, below: Option<i32>) -> Bounds {
    match dock.y - work.y {
        above if below.is_none() && above > 0 => Bounds {
            height: above.min(work.height),
            ..work
        },
        _ => work,
    }
}

/// A card never scrolls, so one taller or wider than its `room` (a six-week month at 200% on a short screen, any
/// card at 200% on a narrow portrait one) shrinks to fit it. The menu works at this DPI throughout: window, drawing
/// and hit tests all follow `Menu::dpi`.
fn fit_dpi(dpi: u32, work: Bounds, items: &[Item]) -> u32 {
    let mut fit = dpi;
    let card = card::is_card(items);
    // Limits and the moon list show every row (the hero list never scrolls); a card has no rows to hide at all.
    let whole = !card
        && (matches!(items.last(), Some(Item::Refresh(_)))
            || matches!(items.first(), Some(Item::Moon(..))));
    while fit > 48 && (card || whole) && {
        let ((width, height), _) = popup_layout(fit, items.len(), items);
        width > work.width
            || height > work.height
            || (whole && visible_rows(fit, work, items) < items.len())
    } {
        fit -= 1;
    }
    fit
}

fn visible_rows(dpi: u32, work: Bounds, items: &[Item]) -> usize {
    if card::is_card(items) || folder::is(items) || gauges::is(items) || routine_card::is(items) {
        return items.len(); // cards, folders, the drives and devices never scroll
    }
    if command::is(items) {
        let page = command::page(items);
        let room = work.height - dock::px(48, dpi);
        return (1..=items.len())
            .rev()
            .find(|&rows| command::height(dpi, &items[..rows], page) <= room)
            .unwrap_or(1);
    }
    items
        .len()
        .min(((work.height - dock::px(48, dpi)) / dock::px(ROW_H, dpi)).max(1) as usize)
}

fn popup_layout(dpi: u32, visible: usize, items: &[Item]) -> ((i32, i32), Bounds) {
    if card::is_card(items) {
        let (size, panel, _) = card::layout(dpi, items);
        return (size, panel);
    }
    let (mut size, mut panel) = list_layout(dpi, visible);
    if folder::is(items) {
        return folder::layout(dpi, panel.x, items);
    }
    if gauges::is(items) {
        return gauges::layout(dpi, panel.x, items);
    }
    if routine_card::is(items) {
        return routine_card::layout(dpi, panel.x, items);
    }
    if command::is(items) {
        let width = dock::px(command::WIDTH, dpi);
        let height = command::height(dpi, &items[..visible], command::page(items));
        size.0 += width - panel.width;
        size.1 += height - panel.height;
        (panel.width, panel.height) = (width, height);
        return (size, panel);
    }
    let extra = hero(items, dpi) + drops(dpi, items, visible).last().copied().unwrap_or(0);
    size.1 += extra;
    panel.height += extra;
    (size, panel)
}

fn popup_row(dpi: u32, panel: Bounds, index: usize, hero: i32) -> Bounds {
    let mut row = row_rect(dpi, panel, index);
    if index == 0 {
        row.height += hero;
    } else {
        row.y += hero;
    }
    row
}

/// DIPs between two groups of an action menu, and of the heading over its recent files.
const GROUP_GAP: i32 = 8;
const HEADING_H: i32 = 26;
/// How far a menu's title stands in from a row's ends, in DIPs: its name starts over the icons.
const TITLE_INSET: i32 = 12;

/// An action menu's row: its group and its icon. `None` for the rows of every other list.
fn mark(item: Item, app_menu: bool) -> Option<(u8, Option<crate::graphics::Glyph>)> {
    use crate::graphics::Glyph;
    use WindowsLink as W;
    let (group, glyph) = match item {
        Item::File(_) if app_menu => (0, Glyph::File),
        Item::Task(_) => (1, Glyph::Add),
        Item::NewInstance => (1, Glyph::Add),
        Item::RunAdmin => (1, Glyph::Shield),
        Item::OpenFileLocation | Item::OpenFolder => (1, Glyph::Folder),
        Item::Rename | Item::SaveName => (1, Glyph::Pencil),
        Item::Routine(RoutineRow::Run) => (1, Glyph::Play),
        Item::Routine(RoutineRow::Edit) => (1, Glyph::Pencil),
        Item::OnTop(_) | Item::OffTop(_) => (2, Glyph::Pin),
        Item::Minimize(_) => (2, Glyph::Minimize),
        Item::Maximize(_) | Item::Restore(_) => (2, Glyph::Maximize),
        Item::MoveOn(_) => (2, Glyph::Display),
        Item::Pin => (3, Glyph::Pin),
        Item::Unpin | Item::RemoveMember => (3, Glyph::Minus),
        Item::Hide => (3, Glyph::Hide),
        Item::HideButton(_) => (0, Glyph::Hide),
        Item::Group | Item::Dissolve => (3, Glyph::Apps),
        Item::Routine(RoutineRow::Remove) => (3, Glyph::Close),
        Item::Close(_) | Item::CloseAll => (4, Glyph::Close),
        Item::PinDownloads => (0, Glyph::Download),
        Item::Routine(RoutineRow::New) => (0, Glyph::Add),
        Item::HideDock => (1, Glyph::Hide),
        Item::Settings => (1, Glyph::Gear),
        Item::Quit => (1, Glyph::Power),
        Item::WindowsLink(W::Settings) => (0, Glyph::Gear),
        Item::WindowsLink(W::Apps) => (0, Glyph::Apps),
        Item::WindowsLink(W::System) => (0, Glyph::Info),
        Item::WindowsLink(W::Network) => (0, Glyph::WiFi),
        Item::WindowsLink(W::Power) => (0, Glyph::Battery),
        Item::WindowsLink(W::Explorer) => (1, Glyph::Folder),
        Item::WindowsLink(W::TaskManager) => (1, Glyph::Gauge),
        Item::WindowsLink(W::ScreenText) => (1, Glyph::Text),
        Item::WindowsLink(W::Sound) => (0, Glyph::Speaker),
        Item::WindowsLink(W::Display) => (0, Glyph::Sun),
        Item::WindowsLink(W::Notifications) => (0, Glyph::Bell),
        Item::WindowsLink(W::Search) => (0, Glyph::Search),
        Item::WindowsLink(W::Multitasking) => (0, Glyph::TaskView),
        Item::WindowsLink(W::Storage) => (0, Glyph::Drive),
        Item::WindowsLink(W::Taskbar) => (0, Glyph::Dock),
        // The name being typed, over Save name; a title is over every group.
        Item::Label | Item::Title => return Some((2, None)),
        _ => return None,
    };
    Some((group, Some(glyph)))
}

/// An app's recent files get a heading, under the app's name.
fn headed(items: &[Item]) -> bool {
    matches!(items, [Item::Title, Item::File(_), ..])
}

/// How far down each row of an action menu moves for its heading and group gaps, in pixels. All zero for other
/// lists, and for a menu that has to scroll.
fn drops(dpi: u32, items: &[Item], visible: usize) -> Vec<i32> {
    let app_menu = items.contains(&Item::NewInstance);
    let marks: Option<Vec<_>> = items.iter().map(|&item| mark(item, app_menu)).collect();
    let Some(marks) = marks.filter(|marks| marks.len() == visible) else {
        return vec![0; visible];
    };
    let mut drop = 0;
    let mut last = None;
    items
        .iter()
        .zip(marks)
        .map(|(&item, (group, _))| {
            if last.is_some_and(|last| last != group) {
                drop += GROUP_GAP;
            }
            let row = dock::px(drop, dpi);
            // The first group stands right under the title, or under its own heading.
            last = (item != Item::Title).then_some(group);
            if item == Item::Title && headed(items) {
                drop += HEADING_H;
            }
            row
        })
        .collect()
}

/// A drive's or a device's row: its name, what stands at the right, and how much of its line is done.
fn gauge(item: Item, title: &str) -> (&str, &str, Option<u8>) {
    match item {
        // "Windows (C:)\t312 GB free\t63"; the bin has no line.
        Item::Place(_) => {
            let mut parts = title.split('\t');
            let name = parts.next().unwrap_or_default();
            let right = parts.next().unwrap_or_default();
            (name, right, parts.next().and_then(|used| used.parse().ok()))
        }
        // "Mouse  ·  82%"
        _ => title
            .split_once("  \u{b7}  ")
            .map_or((title, "", None), |(name, right)| {
                let percent = right.split_once('%').and_then(|(n, _)| n.parse().ok());
                (name, right, percent)
            }),
    }
}

/// The icon of a drive's, a button's or a device's row.
fn gauge_glyph(item: Item, name: &str, part: Option<u8>) -> crate::graphics::Glyph {
    use crate::graphics::Glyph;
    match item {
        Item::Eject(_) => Glyph::Eject,
        Item::Place(_) if part.is_none() => Glyph::Trash,
        Item::Place(_) => Glyph::Drive,
        _ => {
            let name = name.to_lowercase();
            let named = |words: &[&str]| words.iter().any(|word| name.contains(word));
            if named(&["this laptop"]) {
                Glyph::Battery
            } else if named(&["mouse"]) {
                Glyph::Mouse
            } else if named(&["keyboard", "keys"]) {
                Glyph::Keys
            } else if named(&["head", "ear", "buds"]) {
                Glyph::Headphones
            } else {
                Glyph::Bluetooth
            }
        }
    }
}

/// What a popup shows, apart from its window.
struct Shown<'a> {
    items: &'a [Item],
    titles: &'a [String],
    icons: &'a [Option<Arc<IconPixels>>],
    offset: usize,
    visible: usize,
    dpi: u32,
    panel: Bounds,
    cards: Option<&'a [Bounds]>,
    flow: Option<&'a [Bounds]>,
}

/// Each shown row as the painter takes it.
fn list_rows<'a>(shown: &Shown<'a>) -> Vec<ListRow<'a>> {
    let Shown {
        items,
        titles,
        icons,
        offset,
        visible,
        dpi,
        panel,
        cards,
        flow,
    } = *shown;
    let command = command::is(items);
    let grid = folder::is(items);
    let gauged = gauges::is(items);
    let routine = routine_card::is(items);
    let hero = hero(items, dpi);
    let drops = drops(dpi, items, visible);
    let app_menu = items.contains(&Item::NewInstance);
    let mut rows: Vec<ListRow<'a>> = items
        .iter()
        .enumerate()
        .skip(offset)
        .take(visible)
        .map(|(index, &item)| {
            let title = row_label(items, titles, index);
            let split = || titles.get(index)?.split_once('\t').map(|(_, value)| value);
            let gauge = gauged.then(|| gauge(item, title));
            ListRow {
                name: match (item, title) {
                    _ if gauge.is_some() => gauge.map_or("", |(name, ..)| name),
                    (Item::Pair, text) if cards.is_none() => {
                        text.split_once('\t').map_or(text, |(label, _)| label)
                    }
                    (Item::Routine(RoutineRow::Step(_)) | Item::Title | Item::HideDock, text) => {
                        text.split_once('\t').map_or(text, |(label, _)| label)
                    }
                    (_, text) => text,
                },
                card: cards.is_some().then_some(item),
                quick: match item {
                    Item::QuickTile(action, on, details) => Some((action, on, details)),
                    Item::Quick(action) if command => Some((action, false, false)),
                    _ => None,
                },
                command,
                calendar: match item {
                    Item::CalendarWeek(today, ..) => Some(today),
                    _ => None,
                },
                current: matches!(
                    item,
                    Item::Device(_, true) | Item::Routine(RoutineRow::Pick(_, _, true))
                ),
                detail: matches!(
                    item,
                    Item::Routine(RoutineRow::Step(_)) | Item::Title | Item::HideDock
                )
                .then(split)
                .flatten(),
                icon: icons.get(index).and_then(|icon| icon.as_deref()),
                room: matches!(item, Item::File(_)),
                level: match item {
                    Item::Level(pct, muted) => Some((pct, muted)),
                    _ => None,
                },
                bar: match item {
                    Item::Limit(pct) => Some(pct),
                    _ => None,
                },
                limit: match item {
                    Item::LimitHead | Item::LimitWait | Item::Refresh(_) => Some(item),
                    _ => None,
                },
                moon: match item {
                    Item::Moon(pct, right) => Some((f32::from(pct) / 100.0, right)),
                    _ => None,
                },
                qr: item == Item::Qr,
                value: (item == Item::Pair && cards.is_none())
                    .then(split)
                    .flatten(),
                glyph: match gauge {
                    Some((name, _, part)) => Some(gauge_glyph(item, name, part)),
                    None => mark(item, app_menu).and_then(|(_, glyph)| glyph),
                },
                gauge: gauge
                    .filter(|_| !matches!(item, Item::Eject(_)))
                    .map(|(_, right, part)| (right, part)),
                routine: match item {
                    Item::Routine(part) if routine => Some(part),
                    _ => None,
                },
                grid: grid || matches!(item, Item::Eject(_) | Item::Title),
                heading: grid && index == 0 || item == Item::Title,
                rect: match (cards, flow) {
                    (Some(rects), _) => rects[index],
                    (_, Some(rects)) => rects[index - offset],
                    _ => {
                        let mut row = popup_row(dpi, panel, index - offset, hero);
                        row.y += drops[index - offset];
                        if item == Item::Title {
                            row.x += dock::px(TITLE_INSET, dpi);
                            row.width -= 2 * dock::px(TITLE_INSET, dpi);
                        }
                        row
                    }
                },
            }
        })
        .collect();
    // Last, so the hovered row's number stays its item's.
    if gauged {
        let mut rect = panel;
        rect.x += dock::px(24, dpi);
        rect.y += dock::px(12, dpi);
        (rect.width, rect.height) = (dock::px(200, dpi), dock::px(32, dpi));
        rows.push(ListRow {
            name: gauges::title(items),
            grid: true,
            heading: true,
            ..ListRow::plain(rect)
        });
    }
    if headed(items) && drops.get(1).is_some_and(|&drop| drop > 0) {
        let mut rect = popup_row(dpi, panel, 1, hero);
        rect.height = dock::px(HEADING_H, dpi);
        rows.push(ListRow {
            name: "Recent",
            heading: true,
            ..ListRow::plain(rect)
        });
    }
    rows
}

impl Menu {
    /// Creates, paints and shows the popup (not yet the foreground: the host asks for that).
    pub fn open(graphics: &Graphics, palette: Palette, spec: Spec) -> Result<Self> {
        crate::places::invalidate(); // a folder stack still being read is not wanted any more
        Self::create(graphics, palette, spec, false, None)
    }
    pub fn open_hover(graphics: &Graphics, palette: Palette, spec: Spec) -> Result<Self> {
        Self::create(graphics, palette, spec, true, None)
    }
    pub(crate) fn open_levels(
        graphics: &Graphics,
        palette: Palette,
        spec: Spec,
        origin: levels::Origin,
    ) -> Result<Self> {
        Self::create(graphics, palette, spec, true, Some(origin))
    }
    fn create(
        graphics: &Graphics,
        palette: Palette,
        spec: Spec,
        hover: bool,
        levels: Option<levels::Origin>,
    ) -> Result<Self> {
        let room = room(spec.work, spec.dock_bounds, spec.below);
        let layout = levels.map(|origin| {
            let titled = levels::titled(origin, &spec.items);
            levels::layout(spec.dpi, room, &spec.items, 0, titled)
        });
        let dpi = layout
            .as_ref()
            .map_or_else(|| fit_dpi(spec.dpi, room, &spec.items), |l| l.dpi);
        let visible_rows = layout
            .as_ref()
            .map_or_else(|| visible_rows(dpi, room, &spec.items), |l| l.rows.len());
        let (mut size, _) = popup_layout(dpi, visible_rows, &spec.items);
        if let Some(layout) = &layout {
            size = layout.size();
        }
        if hover && spec.items == [Item::Label] && !spec.app.is_empty() {
            size.0 = crate::graphics::dock_label_width(&spec.app, dpi)? + dock::px(6, dpi);
        }
        let slot_x = spec.x;
        let mut bounds = match spec.below {
            Some(bottom) => place_below(slot_x, bottom, spec.work, size),
            None => place(slot_x, spec.dock_bounds, spec.work, size),
        };
        if hover && spec.below.is_none() && spec.items == [Item::Label] && !spec.app.is_empty() {
            // The hover label sits close over its icon, not a whole menu gap above the bar.
            bounds.y += dock::px(6, dpi);
        }
        let window = NativeWindow::create_menu(bounds, &format!("{} menu", spec.app))?;
        let surface = Bounds {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        };
        let canvas = Canvas::create(graphics, window.0, surface, palette)?;
        let glass = glass_of(&spec.items);
        let mut menu = Self {
            taker: None,
            targets: Vec::new(),
            outputs: Vec::new(),
            jump: crate::jump::Jump::default(),
            canvas,
            window,
            dock: spec.dock,
            slot: spec.slot,
            identity: spec.identity,
            windows: spec.windows,
            items: spec.items,
            titles: spec.titles,
            icons: spec.icons,
            dpi,
            native_dpi: spec.dpi,
            levels,
            icon_hover: None,
            selected: None,
            keyed: None,
            wheel: 0,
            drawn: None,
            return_to: spec.return_to,
            bounds,
            hover_popup: false,
            hover_hit: None,
            grouped: None,
            close_at: None,
            ended: false,
            armed: None,
            reveal: Tween::rest(1.0),
            water: glass.map_or_else(Readings::default, |(drank, goal)| {
                Readings::resting(drank, goal)
            }),
            wake: glass.is_some(),
            weeks: WeekSlide::rest(),
            visible_rows,
            offset: 0,
            edit: None,
            grab: None,
            work: spec.work,
            anchor: (spec.x, spec.dock_bounds, spec.below),
            palette,
            edit_brush: None,
            edit_font: None,
        };
        if hover {
            menu.hover();
        }
        menu.paint()?;
        menu.window.show();
        Ok(menu)
    }
    pub fn hwnd(&self) -> HWND {
        self.window.0
    }
    pub fn dock(&self) -> HWND {
        self.dock
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    /// Its rows take a file drag's drops from now on.
    pub fn take_files(&mut self, drops: &crate::shelf_os::Drops) {
        self.taker = crate::shelf_os::Taker::new(self.window.0, drops);
    }
    /// The row of a group's or the drives' popup at a screen point: a file drag sends no mouse messages.
    pub fn item_at(&self, at: POINT) -> Option<Item> {
        self.row_at(at).map(|row| self.items[row])
    }
    fn row_at(&self, at: POINT) -> Option<usize> {
        let (_, panel) = popup_layout(self.dpi, self.visible_rows, &self.items);
        let (x, y) = (at.x - self.bounds.x, at.y - self.bounds.y);
        self.flow(panel)?.iter().position(|row| {
            (row.x..row.x + row.width).contains(&x) && (row.y..row.y + row.height).contains(&y)
        })
    }
    /// Lights up the row a file drag would drop on.
    pub fn drag(&mut self, at: Option<POINT>) {
        self.selected = at.and_then(|at| self.row_at(at));
    }
    /// The Command center or one of its pages, not what an arrow in it opened.
    pub fn is_command(&self) -> bool {
        command::is(&self.items)
    }
    /// Which slider popup this is, if it is one.
    pub(crate) fn origin(&self) -> Option<levels::Origin> {
        self.levels
    }
    /// A slider is being dragged: the host leaves the rows alone until it ends.
    pub fn held(&self) -> bool {
        self.grab.is_some()
    }
    pub fn hover(&mut self) {
        self.hover_popup = true;
        self.reveal = Tween::rest(0.0);
        self.reveal.retarget(
            1.0,
            if motion::calm() {
                Duration::ZERO
            } else {
                motion::POP_TIME
            },
            motion::POP,
        );
        self.drawn = None;
    }
    /// The listed files' icons that arrived after the menu opened: repaints at once.
    pub fn set_icons(&mut self, icons: Vec<Option<Arc<IconPixels>>>) -> Result<()> {
        self.icons = file_icons(&self.items, icons);
        self.drawn = None;
        self.paint()
    }
    /// Puts the app's recent files, tasks and Run as administrator above its own actions, under its name. The menu
    /// stands on the dock and grows upward, so no row under the pointer moves. A menu that shows something else by now
    /// stays as it is.
    pub fn add_jump(
        &mut self,
        jump: crate::jump::Jump,
        icons: Vec<Option<Arc<IconPixels>>>,
    ) -> Result<()> {
        let (rows, words): (Vec<_>, Vec<_>) = jump_rows(&jump).into_iter().unzip();
        let [Item::Title, actions @ ..] = &self.items[..] else {
            return Ok(());
        };
        if rows.is_empty() || actions.first() != Some(&Item::NewInstance) {
            return Ok(());
        }
        let added = rows.len();
        let items = [&[Item::Title], &rows[..], actions].concat();
        let titles = self.titles.iter().take(1).cloned().chain(words).collect();
        let icons = file_icons(&items, icons);
        let (selected, armed) = (self.selected, self.armed);
        self.jump = jump;
        self.relist(items, titles, icons)?;
        self.armed = armed.map(|(index, item)| (index + added, item));
        self.selected = selected.map(|index| index + added);
        self.drawn = None;
        self.paint()
    }
    pub fn relist(
        &mut self,
        items: Vec<Item>,
        titles: Vec<String>,
        icons: Vec<Option<Arc<IconPixels>>>,
    ) -> Result<()> {
        if let Some(edit) = self.edit.take() {
            // SAFETY: this window's own child, taken so nothing uses it again.
            let _ = unsafe { DestroyWindow(edit) };
        }
        self.items = items;
        self.titles = titles;
        self.icons = icons;
        self.armed = None;
        self.follow_glass();
        let (x, dock, below) = self.anchor;
        let room = room(self.work, dock, below);
        if self.levels.is_some() {
            self.offset = self.offset.min(self.items.len().saturating_sub(1));
            self.refit_levels()?;
            self.selected = None;
            self.icon_hover = None;
            self.drawn = None;
            return self.paint();
        }
        self.dpi = fit_dpi(self.native_dpi, room, &self.items);
        self.visible_rows = visible_rows(self.dpi, room, &self.items);
        let (size, _) = popup_layout(self.dpi, self.visible_rows, &self.items);
        let bounds = match below {
            Some(bottom) => place_below(x, bottom, self.work, size),
            None => place(x, dock, self.work, size),
        };
        if self.bounds != bounds {
            self.bounds = bounds;
            self.window.resize(bounds)?;
            self.canvas.resize(bounds)?;
        }
        self.offset = if matches!(self.items.last(), Some(Item::Refresh(_))) {
            self.offset
                .min(self.items.len().saturating_sub(self.visible_rows))
        } else {
            0
        };
        self.selected = None;
        self.drawn = None;
        self.paint()
    }
    pub fn running(&self, now: Instant) -> bool {
        self.reveal.running(now)
            || self.weeks.tween.running(now)
            || self.wake
            || self.water.water_running(now)
    }
    /// The rows' glass moved: the level eases to it and the ripple runs (a woken glass has no ripple left to wait for).
    fn follow_glass(&mut self) {
        if let Some((drank, goal)) = glass_of(&self.items)
            && self.water.replace(Readings::glass(drank, goal))
        {
            self.wake = false;
        }
    }
    /// The calendar moves a month (`dir` +1 next, -1 back): the rows shown now slide out while the next rows
    /// (`update_rows`) slide in, 8 DIPs and a cross-fade (the slide curve).
    pub fn slide_weeks(&mut self, dir: f32) {
        let shown = || {
            (0..self.items.len())
                .map(|row| {
                    (
                        self.items[row],
                        row_label(&self.items, &self.titles, row).to_owned(),
                    )
                })
                .collect()
        };
        self.weeks.start(shown, dir, Instant::now());
        self.drawn = None;
    }
    /// Today ends a running month slide: its rows swap at once.
    pub fn cancel_weeks(&mut self) {
        self.weeks.cancel();
        self.drawn = None;
    }
    pub fn closing(&self) -> bool {
        self.reveal.target() == 0.0
    }
    /// Its subject is gone (a timer cancelled or finished): the card eases closed and never reopens, and its
    /// outgoing controls take no press. A later card for something new is another popup.
    pub fn end(&mut self) {
        self.ended = true;
        self.selected = None;
        self.armed = None;
        self.close_at = None;
        if !self.closing() {
            self.set_open(false);
        }
    }
    pub fn ended(&self) -> bool {
        self.ended
    }
    pub fn set_open(&mut self, open: bool) {
        let (target, duration, curve) = if open {
            (1.0, motion::POP_TIME, motion::POP)
        } else {
            (0.0, motion::HOVER_OUT_TIME, motion::SETTLE)
        };
        self.reveal.retarget(
            target,
            if motion::calm() {
                Duration::ZERO
            } else {
                duration
            },
            curve,
        );
        self.drawn = None;
    }
    pub fn under_pointer(&self) -> bool {
        let mut point = POINT::default();
        // SAFETY: only scalar cursor coordinates and HWND identity are read.
        unsafe {
            self.grab.is_some()
                || GetCursorPos(&mut point).is_ok() && WindowFromPoint(point) == self.window.0
        }
    }
    /// Repaints only when the highlighted row changed.
    pub fn update_rows(&mut self, items: Vec<Item>, titles: Vec<String>) -> Result<()> {
        if self.items == items && self.titles == titles {
            return Ok(());
        }
        if self.items.len() == items.len()
            && self
                .items
                .iter()
                .zip(&items)
                .all(|(old, new)| match (old, new) {
                    (Item::CalendarWeek(_, _, old), Item::CalendarWeek(_, _, new)) => {
                        (old ^ new) & TWO_DATES == 0
                    }
                    _ => std::mem::discriminant(old) == std::mem::discriminant(new),
                })
        {
            if !self.held() {
                self.armed = self
                    .armed
                    .filter(|&(row, item)| items.get(row) == Some(&item));
                self.items = items;
                self.titles = titles;
                self.follow_glass();
                self.drawn = None;
            }
            return Ok(());
        }
        self.relist(items, titles, Vec::new())
    }

    /// The Command Center's rows on `panel`, from the first one shown.
    fn levels_layout(&self) -> Option<levels::Layout> {
        self.levels.map(|origin| {
            levels::layout(
                self.native_dpi,
                room(self.work, self.anchor.1, self.anchor.2),
                &self.items,
                self.offset,
                levels::titled(origin, &self.items),
            )
        })
    }
    fn refit_levels(&mut self) -> Result<()> {
        let Some(layout) = self.levels_layout() else {
            return Ok(());
        };
        self.dpi = layout.dpi;
        self.visible_rows = layout.rows.len();
        let bounds = place(self.anchor.0, self.anchor.1, self.work, layout.size());
        if self.bounds != bounds {
            self.bounds = bounds;
            self.window.resize(bounds)?;
            self.canvas.resize(bounds)?;
        }
        Ok(())
    }
    fn flow(&self, panel: Bounds) -> Option<Vec<Bounds>> {
        if gauges::is(&self.items) {
            return Some(gauges::rects(self.dpi, panel, &self.items));
        }
        if routine_card::is(&self.items) {
            return Some(routine_card::rects(self.dpi, panel, &self.items));
        }
        if folder::is(&self.items) {
            return Some(folder::rects(self.dpi, panel, &self.items));
        }
        command::is(&self.items).then(|| {
            let shown = &self.items[self.offset..self.offset + self.visible_rows];
            command::rects(self.dpi, panel, shown, command::page(&self.items))
        })
    }

    pub fn paint(&mut self) -> Result<()> {
        let now = Instant::now();
        if self.wake && !self.reveal.running(now) {
            self.wake = false;
            self.water.start_ripple((0.6, 1.0));
        }
        if let Some(name) = self.typed_name()
            && self.titles.first() != Some(&name)
        {
            self.titles = vec![name];
            self.drawn = None;
        }
        if self.drawn == Some(self.selected) && !self.running(now) && !self.canvas.glass_ready() {
            return Ok(());
        }
        if let (Some(origin), Some(layout)) = (self.levels, self.levels_layout()) {
            self.canvas.paint_levels(&crate::graphics::levels::Scene {
                layout: &layout,
                origin,
                items: &self.items,
                titles: &self.titles,
                icons: &self.icons,
                offset: self.offset,
                selected: self.selected,
                icon_hover: self.icon_hover,
                reveal: self.reveal.value(now),
            })?;
            self.drawn = if self.running(now) {
                None
            } else {
                Some(self.selected)
            };
            return Ok(());
        }
        let (_, mut panel) = popup_layout(self.dpi, self.visible_rows, &self.items);
        panel.width = self.bounds.width - 2 * panel.x;
        let cards = card::is_card(&self.items).then(|| card::layout(self.dpi, &self.items).2);
        let flow = self.flow(panel);
        // A folder's grid keeps the control panel's rounder corners.
        let command = flow.is_some();
        let rows = list_rows(&Shown {
            items: &self.items,
            titles: &self.titles,
            icons: &self.icons,
            offset: self.offset,
            visible: self.visible_rows,
            dpi: self.dpi,
            panel,
            cards: cards.as_deref(),
            flow: flow.as_deref(),
        });
        self.canvas.paint_list(&ListScene {
            card: cards.is_some(),
            command,
            reveal: self.reveal.value(now),
            dpi: self.dpi,
            panel,
            rows: &rows,
            hover: self.selected.map(|selected| selected - self.offset),
            water: (self.water.level_now(now), self.water.wave(now)),
            weeks: self.weeks.tween.running(now).then(|| {
                (
                    self.weeks.tween.value(now).clamp(0.0, 1.0),
                    self.weeks.dir,
                    &self.weeks.rows[..],
                )
            }),
        })?;
        self.drawn = if self.running(now) {
            None
        } else {
            Some(self.selected)
        };
        Ok(())
    }
    /// One message: mouse input for the menu's window, losing the foreground, and a button press on any
    /// other ROQA window.
    pub fn message(&mut self, message: &MSG) -> Event {
        let key = (message.message == WM_KEYDOWN).then_some(VIRTUAL_KEY(message.wParam.0 as u16));
        if self.edit == Some(message.hwnd) {
            return match key {
                Some(VK_RETURN) => Event::Choose(Item::SaveName),
                Some(VK_ESCAPE) => Event::Dismiss,
                _ => Event::Ignored,
            };
        }
        if message.hwnd != self.window.0 {
            let press = matches!(
                message.message,
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
            );
            return if press {
                Event::Dismiss
            } else {
                Event::Ignored
            };
        }
        if self.ended {
            return Event::Consumed; // only a picture while it eases out
        }
        if let Some(key) = key.filter(|_| !self.hover_popup) {
            self.keyed = Some(message.pt);
            return self.key(key);
        }
        let (_, mut panel) = popup_layout(self.dpi, self.visible_rows, &self.items);
        panel.width = self.bounds.width - 2 * panel.x;
        let extra = hero(&self.items, self.dpi);
        let cards = card::is_card(&self.items).then(|| card::layout(self.dpi, &self.items).2);
        let flow = self.flow(panel);
        let levels = self.levels_layout();
        let drops = drops(self.dpi, &self.items, self.visible_rows);
        let rect_of = |index: usize| {
            if let Some(layout) = &levels {
                return layout.rows[index];
            }
            match (&cards, &flow) {
                (Some(rects), _) | (_, Some(rects)) => rects[index],
                _ => {
                    let mut row = popup_row(self.dpi, panel, index, extra);
                    row.y += drops[index];
                    row
                }
            }
        };
        let at = |message: &MSG| {
            let (x, y) = point(message.lParam);
            (0..self.visible_rows)
                .find(|&index| {
                    let row = rect_of(index);
                    (row.x..row.x + row.width).contains(&x)
                        && (row.y..row.y + row.height).contains(&y)
                })
                .map(|index| index + self.offset)
        };
        let is_level =
            |row: Option<usize>| row.is_some_and(|row| matches!(self.items[row], Item::Level(..)));
        let head = levels.as_ref().and_then(|layout| layout.mute);
        let on_head =
            |message: &MSG| head.is_some_and(|head| levels::contains(head, point(message.lParam)));
        let level = |menu: &mut Self, row: usize, x: i32, rect: Bounds| {
            let rect = if menu.levels.is_some() {
                levels::rail(rect, menu.dpi)
            } else if command::is(&menu.items) {
                command::rail(rect, menu.dpi)
            } else {
                rect
            };
            let pct = mix_percent(x, rect);
            menu.items[row] = Item::Level(pct, false);
            menu.drawn = None;
            Event::Level(row, pct)
        };
        match message.message {
            WM_MOUSEMOVE if self.grab.is_some() => {
                if let Some(row) = self.grab.filter(|_| message.wParam.0 & 1 != 0) {
                    let rect = rect_of(row - self.offset);
                    return level(self, row, point(message.lParam).0, rect);
                }
                self.grab = None;
                // SAFETY: releases this thread's own capture; harmless if it is already gone.
                let _ = unsafe { ReleaseCapture() };
            }
            WM_LBUTTONDOWN if on_head(message) => return Event::Mute(0),
            WM_MOUSEMOVE if on_head(message) => {
                self.selected = None;
                if self.icon_hover != Some(levels::HEAD) {
                    self.icon_hover = Some(levels::HEAD);
                    self.drawn = None;
                }
            }
            WM_LBUTTONDOWN if is_level(at(message)) => {
                let row = at(message).unwrap_or_default();
                let rect = rect_of(row - self.offset);
                let x = point(message.lParam).0;
                // An app's icon mutes it, and so does the Command Center's volume disc; the rest of the row is
                // its slider.
                if self.levels.is_some_and(|origin| {
                    levels::target(
                        origin,
                        row,
                        self.items[row],
                        rect,
                        self.dpi,
                        point(message.lParam),
                    ) == levels::Target::Mute
                }) || (self.levels.is_none()
                    && self.icons.get(row).is_some_and(Option::is_some)
                    && x < dock::px(crate::edge::MIX_ICON, self.dpi))
                    || (flow.is_some()
                        && row_label(&self.items, &self.titles, row) == "Volume"
                        && x < rect.x + dock::px(36, self.dpi))
                {
                    return Event::Mute(row);
                }
                self.grab = Some(row);
                // SAFETY: captures the pointer for this thread's own live window.
                unsafe { SetCapture(self.window.0) };
                return level(self, row, x, rect);
            }
            WM_LBUTTONUP if self.grab.take().is_some() => {
                // SAFETY: releases this thread's own capture.
                let _ = unsafe { ReleaseCapture() };
            }
            WM_MOUSEWHEEL if self.levels.is_some() && self.grab.is_some() => {
                return Event::Consumed;
            }
            WM_MOUSEWHEEL if is_level(self.selected) => {
                let up = (message.wParam.0 >> 16) as u16 as i16 > 0;
                let step = if message.wParam.0 & 4 != 0 { 1 } else { 3 };
                return self.nudge(if up { step } else { -step });
            }
            WM_MOUSEMOVE if self.keyed == Some(message.pt) => {}
            WM_MOUSEMOVE => {
                self.keyed = None;
                let icon_hover = at(message).filter(|&row| {
                    self.levels.is_some_and(|origin| {
                        levels::mute(
                            origin,
                            row,
                            self.items[row],
                            rect_of(row - self.offset),
                            self.dpi,
                            point(message.lParam),
                        )
                    })
                });
                if self.icon_hover != icon_hover {
                    self.icon_hover = icon_hover;
                    self.drawn = None;
                }
                self.selected = at(message).filter(|&row| selectable(self.items[row]));
                if self.hover_popup {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{
                        TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
                    };
                    // SAFETY: registers a single leave notification for this live popup.
                    let _ = unsafe {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: self.window.0,
                            dwHoverTime: 0,
                        })
                    };
                }
            }
            windows::Win32::UI::Controls::WM_MOUSELEAVE => {
                self.selected = None;
                self.icon_hover = None;
                self.armed = None;
            }
            native_window::PRESS_LOST | native_window::DEACTIVATED if self.hover_popup => {
                if self.levels.is_some() && self.grab.take().is_some() {
                    // SAFETY: releases only this menu's capture when its press is cancelled.
                    let _ = unsafe { ReleaseCapture() };
                }
                self.armed = None;
            }
            WM_LBUTTONDOWN => {
                self.armed = at(message)
                    .map(|row| (row, self.items[row]))
                    .filter(|&(_, item)| recovery(item));
            }
            WM_LBUTTONUP if self.levels.is_some() => {
                return at(message).map_or(Event::Consumed, |row| {
                    let target = self.levels.map(|origin| {
                        levels::target(
                            origin,
                            row,
                            self.items[row],
                            rect_of(row - self.offset),
                            self.dpi,
                            point(message.lParam),
                        )
                    });
                    if matches!(target, Some(levels::Target::Device(_))) {
                        Event::Choose(self.items[row])
                    } else {
                        Event::Consumed
                    }
                });
            }
            WM_LBUTTONUP => {
                let armed = self.armed.take();
                return at(message).map_or(Event::Consumed, |row| {
                    if recovery(self.items[row]) && armed != Some((row, self.items[row])) {
                        return Event::Consumed; // released on a recovery action it was not pressed on
                    }
                    if let Item::QuickTile(action, _, details) = self.items[row] {
                        if command::inert(self.items[row]) {
                            return Event::Consumed;
                        }
                        let rect = rect_of(row - self.offset);
                        let action = if details
                            && point(message.lParam).0
                                >= rect.x + rect.width - dock::px(32, self.dpi)
                        {
                            match action {
                                Quick::WiFi => Quick::WifiPage,
                                Quick::Bluetooth => Quick::BluetoothPage,
                                Quick::Theme => Quick::ThemePage,
                                _ => action,
                            }
                        } else {
                            action
                        };
                        return Event::Choose(Item::Quick(action));
                    }
                    if let (Item::Month(browsing), Some(rects)) = (self.items[row], &cards) {
                        return month_click(
                            rects[row],
                            point(message.lParam).0,
                            browsing,
                            self.dpi,
                        )
                        .map_or(Event::Consumed, |action| {
                            Event::Choose(Item::Widget(action))
                        });
                    }
                    if let (Item::CalendarWeek(..), Some(rects)) = (self.items[row], &cards) {
                        return day_click(
                            rects[row],
                            point(message.lParam).0,
                            row_label(&self.items, &self.titles, row),
                            self.dpi,
                        )
                        .map_or(Event::Consumed, |action| {
                            Event::Choose(Item::Widget(action))
                        });
                    }
                    if card::inert(self.items[row])
                        || matches!(
                            self.items[row],
                            Item::Title
                                | Item::Battery
                                | Item::Limit(_)
                                | Item::LimitHead
                                | Item::LimitWait
                                | Item::Refresh(true)
                                | Item::Moon(..)
                                | Item::Qr
                                | Item::Pair
                                | Item::CalendarWeek(..)
                                | Item::Level(..)
                        )
                    {
                        Event::Consumed
                    } else {
                        Event::Choose(self.items[row])
                    }
                });
            }
            WM_RBUTTONUP if self.hover_popup && command::is(&self.items) => {
                return at(message).map_or(Event::Consumed, |row| {
                    command::settings(self.items[row], row_label(&self.items, &self.titles, row))
                        .map_or(Event::Consumed, |uri| {
                            Event::Choose(Item::Quick(Quick::Open(uri)))
                        })
                });
            }
            WM_RBUTTONUP if self.hover_popup => {
                return at(message).map_or(Event::Consumed, |row| match self.items[row] {
                    Item::Member(index) => Event::Choose(Item::MemberMenu(index)),
                    _ => Event::Consumed,
                });
            }
            WM_MOUSEWHEEL if self.levels.is_some() => {
                let delta = (message.wParam.0 >> 16) as u16 as i16;
                self.offset =
                    levels::scroll(self.offset, self.visible_rows, self.items.len(), delta > 0);
                let _ = self.refit_levels();
                self.selected = None;
                self.icon_hover = None;
                self.drawn = None;
            }
            WM_MOUSEWHEEL if self.items.iter().any(|item| matches!(item, Item::Month(_))) => {
                let delta = i32::from((message.wParam.0 >> 16) as u16 as i16);
                let (steps, rest) = crate::edge::wheel_steps(self.wheel, delta);
                self.wheel = rest;
                return match steps {
                    0 => Event::Consumed,
                    1.. => Event::Choose(Item::Widget(WidgetAction::MonthBack)),
                    _ => Event::Choose(Item::Widget(WidgetAction::MonthNext)),
                };
            }
            WM_MOUSEWHEEL => {
                let delta = (message.wParam.0 >> 16) as u16 as i16;
                self.offset = if delta > 0 {
                    self.offset.saturating_sub(3)
                } else {
                    (self.offset + 3).min(self.items.len() - self.visible_rows)
                };
                self.selected = None;
                self.drawn = None;
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP => {}
            native_window::DEACTIVATED if !self.hover_popup => return Event::Dismiss,
            _ => return Event::Ignored,
        }
        Event::Consumed
    }
    /// A key for a menu that holds the foreground: the arrows, Home and End light a row, Left and Right move a
    /// slider, Enter or Space does what a click on the row would, and Esc closes.
    fn key(&mut self, key: VIRTUAL_KEY) -> Event {
        let row = match key {
            VK_ESCAPE => return Event::Dismiss,
            VK_RETURN | VK_SPACE => {
                return match self.selected.map(|row| self.items[row]) {
                    None | Some(Item::Level(..)) => Event::Consumed,
                    Some(item) => Event::Choose(item),
                };
            }
            VK_LEFT => return self.nudge(-3),
            VK_RIGHT => return self.nudge(3),
            VK_DOWN => next_row(&self.items, self.selected, true),
            VK_UP => next_row(&self.items, self.selected, false),
            VK_HOME => next_row(&self.items, None, true),
            VK_END => next_row(&self.items, None, false),
            _ => return Event::Ignored,
        };
        if let Some(row) = row {
            self.selected = Some(row);
            let lowest = (row + 1).saturating_sub(self.visible_rows.max(1));
            self.offset = self.offset.clamp(lowest, row);
            self.drawn = None;
        }
        Event::Consumed
    }
    /// Moves the lit slider row by `by` percent.
    fn nudge(&mut self, by: i32) -> Event {
        let Some((row, Item::Level(pct, muted))) = self.selected.map(|row| (row, self.items[row]))
        else {
            return Event::Consumed;
        };
        let pct = (i32::from(pct) + by).clamp(0, 100) as u8;
        self.items[row] = Item::Level(pct, muted && pct == 0);
        self.drawn = None;
        Event::Level(row, pct)
    }
}

/// An icon for each row of `items`, from one for each of its files: a title over them has none.
fn file_icons(
    items: &[Item],
    mut icons: Vec<Option<Arc<IconPixels>>>,
) -> Vec<Option<Arc<IconPixels>>> {
    if items.first() == Some(&Item::Title) {
        icons.insert(0, None);
    }
    icons
}

/// Refresh and Set city: the actions that start something outside the card, so one click is a press and a release
/// on the same enabled button, never a release alone.
fn recovery(item: Item) -> bool {
    matches!(
        item,
        Item::Refresh(false) | Item::Widget(WidgetAction::SetCity)
    )
}

impl Drop for Menu {
    fn drop(&mut self) {
        if let Some(brush) = self.edit_brush.take() {
            // SAFETY: these properties and this brush belong to this still-live parent window.
            unsafe {
                let _ = RemovePropW(self.window.0, w!("ROQA.EditBrush"));
                let _ = RemovePropW(self.window.0, w!("ROQA.EditInk"));
                let _ = RemovePropW(self.window.0, w!("ROQA.EditFill"));
                let _ = DeleteObject(brush.into());
            }
        }
    }
}

#[cfg(test)]
mod tests;
