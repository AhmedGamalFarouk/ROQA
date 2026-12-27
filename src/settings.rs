//! Settings (M5 S7): a pure model with defaults and clamping. The store keeps it as `key=value` lines;
//! the host applies a change live through `surface_diff`. No launch-at-login: PLAN forbids startup registration.

use crate::{
    dock::{Button, Buttons, MiddleClick},
    hotkeys,
    layout::{DockStyle, SurfaceKind},
    pomo,
    prayer::Method,
    prayer_tab::{IMSAKS, JUMUAHS, LEADS, SUHOORS},
    shelf,
    tabs::{Flags, Tab},
    theme::Theme,
    timer, water,
    weather::{MAX_CITY, Units},
    widgets::WidgetPreferences,
};

const KINDS: [SurfaceKind; 2] = [SurfaceKind::Notch, SurfaceKind::Dock];
/// Monitors remembered as off, and the longest device name or file path kept.
pub const MAX_OFF: usize = 8;
const MAX_DEVICE: usize = 64;
pub const MAX_PATH: usize = 512;
/// The notch sizes in percent of the designed pill (0 is auto, the designed size; 100 would be the same).
pub const NOTCH_SIZES: [u16; 4] = [0, 115, 130, 150];
/// The dock's sizes in percent of its design; its menus and previews keep their own size.
pub const DOCK_SIZES: [u16; 4] = [85, 100, 120, 140];
/// The fine-tune of each daily prayer, in minutes either way.
pub const MAX_SHIFT: i8 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub dock: bool,
    pub notch: bool,
    /// GDI device names of monitors where ROQA stays off; any monitor not listed is on.
    pub off_monitors: Vec<String>,
    /// Play the system sound when a timer completes.
    pub timer_sound: bool,
    /// File-shelf entries kept, `1..=shelf::MAX`.
    pub shelf_cap: usize,
    /// Opt-in report file the catalog writes; `None` is off.
    /// Colours of both surfaces (`theme.rs`).
    pub theme: Theme,
    /// The last theme other than Light: the Command Center's theme tile returns to it (`clamped` keeps it current).
    pub dark_theme: Theme,
    /// Floating (default) or attached to the bottom edge.
    pub dock_style: DockStyle,
    /// The whole dock's size, one of `DOCK_SIZES` percent.
    pub dock_size: u16,
    /// What a middle-click on a dock app does.
    pub middle_click: MiddleClick,
    /// Keep maximized and snapped windows above the dock.
    pub dock_reserve: bool,
    /// Show notification indicators inferred from window titles.
    pub dock_badges: bool,
    /// Recently closed apps stay faded at the end of the dock (`dock::with_recent`).
    pub dock_recent: bool,
    /// Which taskbar-style buttons the dock shows (`dock::Buttons`).
    pub dock_buttons: Buttons,
    /// The dock lists only windows on the current virtual desktop (pins stay).
    pub desktop_only: bool,
    /// The hover sliders on each monitor's right (volume) and left (brightness) edge (`edge.rs`).
    pub edge_volume: bool,
    pub edge_brightness: bool,
    /// One switch per notch tab (`Tab::ALL` order). A switched-off tab leaves the bar and stops its work.
    pub tabs: Flags,
    pub page_order: crate::tabs::Order,
    pub widgets: WidgetPreferences,
    pub widget_limit: usize,
    /// One dock button opens the Weather, Prayer, Calendar, Water and System tiles together (`dockgroup`).
    pub dock_group: bool,
    /// Temporary: the group opens as a strip of tiles (false) or as a card of rows (true); the owner compares both.
    pub dock_group_card: bool,
    pub dock_group_click: bool,
    /// The mascot eyes in the pill; off removes their state, deadlines and drawing.
    pub eyes: bool,
    /// The mascot lives on the dock; off means on the notch.
    pub mascot_dock: bool,
    /// A coding agent's reports (`roqa.exe agent`) show on the eyes and the pill; off ignores them.
    pub agent_status: bool,
    /// The mic and camera dots (features B5); off closes the registry watch.
    pub privacy: bool,
    /// Remember text copied to the Windows clipboard on the Shelf's Copied list; off skips the read (the listener
    /// stays, screenshots need it). The Copied header's Pause flips it.
    pub clipboard: bool,
    /// Windows notifications peek on the notch row (`toast.rs`); off removes the window hook.
    pub notifications: bool,
    /// Synced lyrics from lrclib.net in the media pill and panel (`lyrics.rs`); off asks and keeps nothing.
    pub lyrics: bool,
    /// The system capsule: CPU, RAM and network beside the clock in the plain pill (`sysbar.rs`).
    pub sysbar: bool,
    /// The next prayer beside the closed notch's clock (`host::closed_pill`).
    pub pill_prayer: bool,
    /// Ask GitHub once per run, 30 s after start, whether a newer signed release exists (`update.rs`).
    pub update_check: bool,
    /// The weather city as typed (empty is none), the opt-in device location (it wins over the city while
    /// it works) and Â°C or Â°F. Nothing is requested until a city is set or detection is on.
    pub city: String,
    pub detect: bool,
    pub units: Units,
    /// Prayer reminders (the notch expands and the sound plays), the calculation method, the optional
    /// heads-up in minutes (one of `LEADS`) and the sound: empty is the default, `SILENT`, or a file path.
    pub prayer_remind: bool,
    pub prayer_method: Method,
    /// Asr by the Hanafi rule (shadow twice the length) instead of the standard one.
    pub asr_hanafi: bool,
    pub prayer_lead: u32,
    /// Days added to the Hijri date everywhere, -2 to 2 (moon sighting differs by country).
    pub hijri_adjust: i8,
    pub prayer_sound: String,
    /// Ramadan mode (0 only in Ramadan, 1 always, 2 never), the Imsak lead and Suhoor reminder in minutes (one of
    /// `IMSAKS` and `SUHOORS`), Iftar's sound (empty is the prayer sound, else as `prayer_sound`) and the fasting tick.
    pub ramadan: u8,
    pub imsak: u32,
    pub suhoor: u32,
    pub iftar_sound: String,
    pub fast_tick: bool,
    /// Friday: the Jumu'ah reminder in minutes before Dhuhr (one of `JUMUAHS`, 0 is off) and the Kahf nudge. Sunnah:
    /// the Tahajjud and Duha reminders, the fasting notices (`prayer_tab::FAST_DAYS` and `FAST_WHITE` bits) and the
    /// Eid and Arafah notices. All wait on Prayer reminders.
    pub jumuah: u32,
    pub kahf: bool,
    pub tahajjud: bool,
    pub duha: bool,
    pub sunnah_fast: u8,
    pub eid: bool,
    /// Dhikr after prayer (a nudge five minutes after each prayer), Prayer tracking, one sound per prayer in
    /// `Prayer::ALL` order without Sunrise (empty is the prayer sound).
    pub dhikr_nudge: bool,
    /// Adhkar: the morning (after Fajr) and evening (after Asr) notices, and how many random dhikr a day (0, 2, 4 or 6).
    pub adhkar_morning: bool,
    pub adhkar_evening: bool,
    pub dhikr_random: u8,
    /// Minutes after Fajr and Asr of the morning and evening adhkar reminders (`dhikr::REMIND_AFTERS`).
    pub adhkar_after: u8,
    pub prayer_track: bool,
    /// Prayer tracking's reminder: minutes before a window ends to ask about an unrecorded prayer (0 off, one of
    /// `tracking::LEADS`), the prayers it asks about (Fajr to Isha), and whether the calendar shows streaks.
    pub track_lead: u8,
    pub track_remind: [bool; 5],
    pub track_streak: bool,
    pub prayer_sounds: [String; 5],
    /// Limits tab: may ROQA run `codex app-server` on Refresh and `agy` for Antigravity (both off until the
    /// user says so), and which Antigravity group shows (0 Gemini, 1 Claude and GPT).
    pub limits_codex: bool,
    pub limits_agy: bool,
    pub limits_group: u8,
    /// Hide the dock and notch over a full-screen app (the F3 prayer alert still shows).
    pub hide_fullscreen: bool,
    /// With `hide_fullscreen`: the notch stays as a slim strip over a full-screen app instead of hiding.
    pub fullscreen_strip: bool,
    /// The dock slides away while a window covers it and returns when the pointer rests at the screen edge.
    pub dock_hide: bool,
    /// The notch slides away while a window covers it and returns when the pointer rests at the top edge.
    pub notch_hide: bool,
    /// How long the pointer rests at the edge before a hidden dock or notch comes back, and how long after it
    /// leaves before it hides again: a row of `dock_tuck::REVEAL` and `dock_tuck::LEAVE` (0 is today's).
    pub reveal_delay: u8,
    pub hide_delay: u8,
    /// Keep the dock's icons at the start of a full-width bar instead of the middle.
    pub dock_left: bool,
    /// Icons near the pointer grow (up to 1.25x); off, only the hovered icon grows a little.
    pub dock_magnify: bool,
    /// Open the notch on a click instead of hovering over it.
    pub open_click: bool,
    /// How long the pointer rests before the notch opens: a row of `motion::open_wait` (1 is today's).
    pub open_wait: u8,
    /// Keep compact notices dismissible before automatic hover opening.
    pub notice_grace: bool,
    /// Correct enabled text against its rendered surface.
    pub text_contrast: bool,
    /// Closed pill size, one of `NOTCH_SIZES` percent.
    pub notch_size: u16,
    /// Quicker animations.
    pub anim_fast: bool,
    /// Master gate over the timer and prayer sounds; their own settings stay as they are.
    pub reminder_sounds: bool,
    /// Pause a playing media session when a prayer reminder fires (never resumed).
    pub prayer_pause: bool,
    /// Today's moon phase as a dock button (on by default).
    pub dock_moon: bool,
    /// Minutes added to Fajr, Dhuhr, Asr, Maghrib and Isha.
    pub prayer_shift: [i8; 5],
    /// Water reminders (off by default) and their goal, glass, hours and interval (`water::Config`).
    pub water: bool,
    pub water_cfg: water::Config,
    /// Pomodoro focus, short and long break minutes and sessions per round (`pomo::Config`).
    pub pomo_cfg: pomo::Config,
    /// Tint progress bars and highlights with Windows accent colour; false (off) by default.
    pub match_accent: bool,
    /// Global shortcuts (`hotkeys.rs`), one switch per group; only the Dock shortcut is on until changed.
    pub hotkeys: [bool; hotkeys::COUNT],
    /// And their keys.
    pub hotkey_keys: [hotkeys::Combo; hotkeys::COUNT],
    /// Start ROQA at sign-in (one Run value, written only when this changes); off by default.
    pub autostart: bool,
    /// Leave ROQA's windows out of screen recordings and shares; off by default.
    pub hide_capture: bool,
    /// The Caps Lock pill; off releases the key (`keys.rs`).
    pub caps_pill: bool,
    /// Hide the Windows taskbar while ROQA runs (`taskbar.rs`); off until the person says so (`host/offers.rs`).
    pub hide_taskbar: bool,
    /// Holding `click_key` lets clicks fall through the dock and notch (`click_key.rs`).
    pub click_through: bool,
    pub click_key: crate::click_key::Key,
    /// A pill when a download finishes (`downloads.rs`); off by default: it watches the Downloads folder.
    pub download_pill: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dock: true,
            notch: true,
            off_monitors: Vec::new(),
            timer_sound: true,
            shelf_cap: shelf::MAX,
            theme: Theme::Classic,
            dark_theme: Theme::Classic,
            dock_style: DockStyle::Floating,
            dock_size: 100,
            middle_click: MiddleClick::New,
            dock_reserve: false,
            dock_badges: false,
            dock_recent: false,
            dock_buttons: Buttons::default(),
            desktop_only: false,
            // Off until a native run proves the 2 px strips leave edge scrollbars alone; a stored value wins.
            edge_volume: false,
            edge_brightness: false,
            tabs: Tab::DEFAULT,
            page_order: crate::tabs::DEFAULT_ORDER,
            widgets: WidgetPreferences::default(),
            widget_limit: 3,
            dock_group: false,
            dock_group_card: false,
            dock_group_click: false,
            eyes: true,
            mascot_dock: false,
            agent_status: false,
            privacy: true,
            clipboard: true,
            notifications: true,
            lyrics: false,
            sysbar: false,
            pill_prayer: false,
            update_check: true,
            city: String::new(),
            detect: false,
            units: Units::Auto,
            prayer_remind: true,
            prayer_method: Method::Egyptian,
            asr_hanafi: false,
            prayer_lead: 0,
            hijri_adjust: 0,
            prayer_sound: String::new(),
            ramadan: 0,
            imsak: 10,
            suhoor: 30,
            iftar_sound: String::new(),
            fast_tick: true,
            jumuah: 45,
            kahf: true,
            tahajjud: false,
            duha: false,
            sunnah_fast: 0,
            eid: true,
            dhikr_nudge: false,
            adhkar_morning: false,
            adhkar_evening: false,
            dhikr_random: 0,
            adhkar_after: crate::dhikr::REMIND_AFTER,
            prayer_track: false,
            track_lead: 15,
            track_remind: [true; 5],
            track_streak: false,
            prayer_sounds: Default::default(),
            limits_codex: false,
            limits_agy: false,
            limits_group: 0,
            hide_fullscreen: true,
            fullscreen_strip: false,
            dock_hide: false,
            notch_hide: false,
            reveal_delay: 0,
            hide_delay: 0,
            dock_left: false,
            dock_magnify: true,
            open_click: false,
            open_wait: 1,
            notice_grace: true,
            text_contrast: true,
            notch_size: 0,
            anim_fast: false,
            reminder_sounds: true,
            prayer_pause: false,
            dock_moon: true,
            prayer_shift: [0; 5],
            water: false,
            water_cfg: water::DEFAULT,
            pomo_cfg: pomo::DEFAULT,
            match_accent: false,
            hotkeys: [false, false, true, false, false, false],
            hotkey_keys: hotkeys::DEFAULTS,
            autostart: false,
            hide_capture: false,
            caps_pill: true,
            hide_taskbar: false,
            click_through: true,
            click_key: crate::click_key::Key::Alt,
            download_pill: false,
        }
    }
}

fn flag(value: &str) -> Option<bool> {
    match value {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

impl Settings {
    /// Defaults for Reset: display choices, the hidden taskbar and Start with Windows stay.
    pub fn reset(&self) -> Self {
        let mut keep = Self::default();
        keep.off_monitors.clone_from(&self.off_monitors);
        (keep.hide_taskbar, keep.autostart) = (self.hide_taskbar, self.autostart);
        keep
    }
    /// Forces every field into range: at least one surface kind stays on, the shelf cap stays within its
    /// ceiling, and names and paths are bounded, single-line and free of the quotes a pasted path carries.
    pub fn clamped(mut self) -> Self {
        if !self.dock && !self.notch {
            self.notch = true;
        }
        self.off_monitors.retain(|d| {
            !d.is_empty() && d.chars().count() <= MAX_DEVICE && !d.contains(char::is_control)
        });
        self.off_monitors.sort();
        self.off_monitors.dedup();
        self.off_monitors.truncate(MAX_OFF);
        self.page_order = crate::tabs::normalize_order(&crate::tabs::order_line(self.page_order));
        self.shelf_cap = self.shelf_cap.clamp(1, shelf::MAX);
        if self.theme != Theme::Light {
            self.dark_theme = self.theme;
        } else if self.dark_theme == Theme::Light {
            self.dark_theme = Theme::Classic;
        }
        self.city = self
            .city
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_CITY)
            .collect::<String>()
            .trim()
            .to_owned();
        if !LEADS.contains(&self.prayer_lead) {
            self.prayer_lead = 0;
        }
        self.ramadan = self.ramadan.min(2);
        self.hijri_adjust = self.hijri_adjust.clamp(-2, 2);
        if !IMSAKS.contains(&self.imsak) {
            self.imsak = 10;
        }
        if !SUHOORS.contains(&self.suhoor) {
            self.suhoor = 30;
        }
        if !JUMUAHS.contains(&self.jumuah) {
            self.jumuah = 45;
        }
        self.sunnah_fast = self.sunnah_fast.min(3);
        if !crate::dhikr::RANDOMS.contains(&self.dhikr_random) {
            self.dhikr_random = 0;
        }
        if !crate::dhikr::REMIND_AFTERS.contains(&self.adhkar_after) {
            self.adhkar_after = crate::dhikr::REMIND_AFTER;
        }
        if !crate::tracking::LEADS.contains(&self.track_lead) {
            self.track_lead = 15;
        }
        self.limits_group = self.limits_group.min(1);
        self.reveal_delay = self.reveal_delay.min(crate::dock_tuck::DELAYS as u8 - 1);
        self.hide_delay = self.hide_delay.min(crate::dock_tuck::DELAYS as u8 - 1);
        self.open_wait = self.open_wait.min(3);
        if !NOTCH_SIZES.contains(&self.notch_size) {
            self.notch_size = 0;
        }
        if !DOCK_SIZES.contains(&self.dock_size) {
            self.dock_size = 100;
        }
        water::clamp(&mut self.water_cfg);
        pomo::clamp(&mut self.pomo_cfg);
        for minutes in &mut self.prayer_shift {
            *minutes = (*minutes).clamp(-MAX_SHIFT, MAX_SHIFT);
        }
        self.prayer_sound = self.prayer_sound.trim().trim_matches('"').trim().to_owned();
        if self.prayer_sound.chars().count() > MAX_PATH
            || self.prayer_sound.contains(char::is_control)
        {
            self.prayer_sound.clear();
        }
        for sound in &mut self.prayer_sounds {
            *sound = sound.trim().trim_matches('"').trim().to_owned();
            if sound.chars().count() > MAX_PATH || sound.contains(char::is_control) {
                sound.clear();
            }
        }
        self.iftar_sound = self.iftar_sound.trim().trim_matches('"').trim().to_owned();
        if self.iftar_sound.chars().count() > MAX_PATH
            || self.iftar_sound.contains(char::is_control)
        {
            self.iftar_sound.clear();
        }
        self
    }

    pub fn keep_active_monitor(mut self, devices: &[String], previous: &Self) -> Self {
        if devices
            .iter()
            .all(|device| self.off_monitors.contains(device))
            && let Some(active) = devices
                .iter()
                .find(|device| !previous.off_monitors.contains(device))
        {
            self.off_monitors.retain(|device| device != active);
        }
        self
    }

    /// The shift as `prayer::Params` wants it: by `Prayer as usize`, Sunrise (index 1) unshifted.
    pub fn shift6(&self) -> [i8; 6] {
        let [fajr, dhuhr, asr, maghrib, isha] = self.prayer_shift;
        [fajr, 0, dhuhr, asr, maghrib, isha]
    }

    /// The real reminders' sound gates. "Reminder sounds" off silences both; the Settings Test button is an
    /// explicit action and does not ask (its caption says so).
    pub fn reminder_plays(&self) -> bool {
        self.reminder_sounds
    }
    /// The sound setting of the prayer `which` picked in "Sound for" (0 is the shared one, 1 to 5 Fajr to Isha).
    pub fn sound_of(&self, which: u8) -> &str {
        match usize::from(which.min(5)) {
            0 => &self.prayer_sound,
            n => &self.prayer_sounds[n - 1],
        }
    }
    pub fn sound_of_mut(&mut self, which: u8) -> &mut String {
        match usize::from(which.min(5)) {
            0 => &mut self.prayer_sound,
            n => &mut self.prayer_sounds[n - 1],
        }
    }
    /// What Test plays for `which`: its own sound, or the shared one while it has none.
    pub fn heard_sound(&self, which: u8) -> &str {
        match self.sound_of(which) {
            "" => &self.prayer_sound,
            own => own,
        }
    }
    pub fn timer_beeps(&self) -> bool {
        self.timer_sound && self.reminder_sounds
    }

    /// Resolve contrast once before a themed surface is created.
    pub fn palette(&self, accent: Option<crate::theme::Rgb>) -> crate::theme::Palette {
        crate::theme::system_palette(self.theme, accent, self.text_contrast)
    }
    /// Push the host-independent animation, input and pill settings.
    pub fn apply_globals(&self) {
        crate::motion::configure(self.anim_fast, self.open_click, self.open_wait);
        crate::layout::set_pill_percent(self.notch_size);
        crate::power::set_low_at(self.widgets.low_at);
        crate::native_window::hide_from_capture(self.hide_capture);
        crate::keys::want_caps(self.caps_pill);
        crate::click_key::choose(self.click_key);
        crate::prayer_os::set_hijri_adjust(self.hijri_adjust);
    }

    pub fn kind_on(&self, kind: SurfaceKind) -> bool {
        match kind {
            SurfaceKind::Notch => self.notch,
            SurfaceKind::Dock => self.dock,
        }
    }

    /// The switch that shows a dock button. `None` for one without its own: it is always there, or, as AI limits, comes
    /// with a tab of the notch.
    pub fn button_switch(&mut self, button: Button) -> Option<&mut bool> {
        if let Some(index) = button.widget() {
            return Some(&mut self.dock_buttons.widgets[index]);
        }
        match button {
            Button::Volume => Some(&mut self.edge_volume),
            Button::Brightness => Some(&mut self.edge_brightness),
            Button::Moon => Some(&mut self.dock_moon),
            _ => self.dock_buttons.shown.get_mut(button.index()),
        }
    }

    /// Whether the dock shows other buttons than with `old`, or stands otherwise, so that it is laid out again.
    pub fn moves_dock(&self, old: &Self) -> bool {
        let limits = Tab::Limits.index();
        old.dock_style != self.dock_style
            || old.dock_buttons != self.dock_buttons
            || old.dock_left != self.dock_left
            || old.tabs[limits] != self.tabs[limits]
            || old.dock_moon != self.dock_moon
            || old.edge_volume != self.edge_volume
            || old.edge_brightness != self.edge_brightness
            || old.widget_limit != self.widget_limit
            || old.dock_group != self.dock_group
            || old.dock_group_card != self.dock_group_card
    }

    /// The shortcuts to register: the keys of each group that is on.
    pub fn shortcuts(&self) -> [Option<hotkeys::Combo>; hotkeys::COUNT] {
        std::array::from_fn(|group| self.hotkeys[group].then_some(self.hotkey_keys[group]))
    }

    pub fn wants(&self, kind: SurfaceKind, device: &str) -> bool {
        self.kind_on(kind) && !self.off_monitors.iter().any(|d| d == device)
    }

    /// Store line: true when `key` is a settings key with a usable value (anything else is left to the caller).
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        match key {
            "pageorder" => {
                self.page_order = crate::tabs::normalize_order(value);
                true
            }
            "dock" => flag(value).map(|v| self.dock = v).is_some(),
            "notch" => flag(value).map(|v| self.notch = v).is_some(),
            "dockbadge" => flag(value).map(|v| self.dock_badges = v).is_some(),
            "dockrecent" => flag(value).map(|v| self.dock_recent = v).is_some(),
            "matchaccent" => flag(value).map(|v| self.match_accent = v).is_some(),
            "sound" => flag(value).map(|v| self.timer_sound = v).is_some(),
            "desktop" => flag(value).map(|v| self.desktop_only = v).is_some(),
            "edgevol" => flag(value).map(|v| self.edge_volume = v).is_some(),
            "edgebri" => flag(value).map(|v| self.edge_brightness = v).is_some(),
            "eyes" => flag(value).map(|v| self.eyes = v).is_some(),
            "mascotdock" => flag(value).map(|v| self.mascot_dock = v).is_some(),
            "agents" => flag(value).map(|v| self.agent_status = v).is_some(),
            "privacy" => flag(value).map(|v| self.privacy = v).is_some(),
            "clipcopy" => flag(value).map(|v| self.clipboard = v).is_some(),
            "notifs" => flag(value).map(|v| self.notifications = v).is_some(),
            "lyrics" => flag(value).map(|v| self.lyrics = v).is_some(),
            "sysbar" => flag(value).map(|v| self.sysbar = v).is_some(),
            "pillpray" => flag(value).map(|v| self.pill_prayer = v).is_some(),
            "updchk" => flag(value).map(|v| self.update_check = v).is_some(),
            "detect" => flag(value).map(|v| self.detect = v).is_some(),
            "premind" => flag(value).map(|v| self.prayer_remind = v).is_some(),
            "hanafi" => flag(value).map(|v| self.asr_hanafi = v).is_some(),
            "pmethod" => Method::from_key(value)
                .map(|v| self.prayer_method = v)
                .is_some(),
            "limcodex" => flag(value).map(|v| self.limits_codex = v).is_some(),
            "limagy" => flag(value).map(|v| self.limits_agy = v).is_some(),
            // New keys: the old "dockhide" (off by default then) is ignored so everyone starts on.
            "dockauto" => flag(value).map(|v| self.dock_hide = v).is_some(),
            "notchauto" => flag(value).map(|v| self.notch_hide = v).is_some(),
            "revealdelay" => value.parse().map(|v| self.reveal_delay = v).is_ok(),
            "hidedelay" => value.parse().map(|v| self.hide_delay = v).is_ok(),
            "noticegrace" => flag(value).map(|v| self.notice_grace = v).is_some(),
            "textcontrast" => flag(value).map(|v| self.text_contrast = v).is_some(),
            "openwait" => value.parse().map(|v| self.open_wait = v).is_ok(),
            "dockleft" => flag(value).map(|v| self.dock_left = v).is_some(),
            "dockmag" => flag(value).map(|v| self.dock_magnify = v).is_some(),
            "dockreserve" => flag(value).map(|v| self.dock_reserve = v).is_some(),
            "fshide" => flag(value).map(|v| self.hide_fullscreen = v).is_some(),
            "fsstrip" => flag(value).map(|v| self.fullscreen_strip = v).is_some(),
            "autostart" => flag(value).map(|v| self.autostart = v).is_some(),
            "hidecapture" => flag(value).map(|v| self.hide_capture = v).is_some(),
            "capspill" => flag(value).map(|v| self.caps_pill = v).is_some(),
            "hidetaskbar" => flag(value).map(|v| self.hide_taskbar = v).is_some(),
            "clickthru" => flag(value).map(|v| self.click_through = v).is_some(),
            "dlpill" => flag(value).map(|v| self.download_pill = v).is_some(),
            "clickkey" => crate::click_key::Key::from_key(value)
                .map(|v| self.click_key = v)
                .is_some(),
            "rsounds" => flag(value).map(|v| self.reminder_sounds = v).is_some(),
            "ppause" => flag(value).map(|v| self.prayer_pause = v).is_some(),
            "dockmoon" => flag(value).map(|v| self.dock_moon = v).is_some(),
            "notchopen" => matches!(value, "hover" | "click")
                .then(|| self.open_click = value == "click")
                .is_some(),
            "animspeed" => matches!(value, "normal" | "fast")
                .then(|| self.anim_fast = value == "fast")
                .is_some(),
            "notchsize" => value.parse().map(|v| self.notch_size = v).is_ok(),
            "pshift" => {
                // Every entry must parse: one bad number rejects the whole line.
                let minutes: Result<Vec<i8>, _> = value.split(',').map(str::parse).collect();
                minutes
                    .ok()
                    .and_then(|v| <[i8; 5]>::try_from(v).ok())
                    .map(|v| self.prayer_shift = v)
                    .is_some()
            }
            "water" => flag(value).map(|v| self.water = v).is_some(),
            "wcfg" => {
                let v: Result<Vec<u16>, _> = value.split(',').map(str::parse).collect();
                v.ok()
                    .and_then(|v| water::Config::try_from(v).ok())
                    .map(|v| self.water_cfg = v)
                    .is_some()
            }
            "pcfg" => {
                let v: Result<Vec<u16>, _> = value.split(',').map(str::parse).collect();
                v.ok()
                    .and_then(|v| pomo::Config::try_from(v).ok())
                    .map(|v| self.pomo_cfg = v)
                    .is_some()
            }
            "limgroup" => value.parse().map(|v| self.limits_group = v).is_ok(),
            "plead" => value.parse().map(|v| self.prayer_lead = v).is_ok(),
            "hijriadj" => value.parse().map(|v| self.hijri_adjust = v).is_ok(),
            "caldate" => crate::widgets::CalDates::from_key(value)
                .map(|v| self.widgets.cal_dates = v)
                .is_some(),
            "psound" if !value.is_empty() => {
                self.prayer_sound = value.to_owned();
                true
            }
            "ramadan" => value.parse().map(|v| self.ramadan = v).is_ok(),
            "imsak" => value.parse().map(|v| self.imsak = v).is_ok(),
            "suhoor" => value.parse().map(|v| self.suhoor = v).is_ok(),
            "fasttick" => flag(value).map(|v| self.fast_tick = v).is_some(),
            "jumuah" => value.parse().map(|v| self.jumuah = v).is_ok(),
            "kahf" => flag(value).map(|v| self.kahf = v).is_some(),
            "tahajjud" => flag(value).map(|v| self.tahajjud = v).is_some(),
            "duha" => flag(value).map(|v| self.duha = v).is_some(),
            "sfast" => value.parse().map(|v| self.sunnah_fast = v).is_ok(),
            "eid" => flag(value).map(|v| self.eid = v).is_some(),
            "dhikrnudge" => flag(value).map(|v| self.dhikr_nudge = v).is_some(),
            "adhkarm" => flag(value).map(|v| self.adhkar_morning = v).is_some(),
            "adhkare" => flag(value).map(|v| self.adhkar_evening = v).is_some(),
            "dhikrrand" => value.parse().map(|v| self.dhikr_random = v).is_ok(),
            "adhkarat" => value.parse().map(|v| self.adhkar_after = v).is_ok(),
            "ptrack" => flag(value).map(|v| self.prayer_track = v).is_some(),
            "ptlead" => value.parse().map(|v| self.track_lead = v).is_ok(),
            "ptstreak" => flag(value).map(|v| self.track_streak = v).is_some(),
            "ptremind" if value.len() == 5 && value.bytes().all(|b| matches!(b, b'0' | b'1')) => {
                for (on, b) in self.track_remind.iter_mut().zip(value.bytes()) {
                    *on = b == b'1';
                }
                true
            }
            "psound1" | "psound2" | "psound3" | "psound4" | "psound5" if !value.is_empty() => {
                self.prayer_sounds[usize::from(key.as_bytes()[6] - b'1')] = value.to_owned();
                true
            }
            "isound" if !value.is_empty() => {
                self.iftar_sound = value.to_owned();
                true
            }
            "units" => Units::from_key(value).map(|v| self.units = v).is_some(),
            "dockwidgetlimit" => value
                .parse()
                .ok()
                .filter(|limit| (1..=6).contains(limit))
                .map(|limit| self.widget_limit = limit)
                .is_some(),
            "dockgroup" => flag(value).map(|v| self.dock_group = v).is_some(),
            "dockgroupopen" => matches!(value, "hover" | "click")
                .then(|| self.dock_group_click = value == "click")
                .is_some(),
            "dockgroupstyle" => matches!(value, "strip" | "card")
                .then(|| self.dock_group_card = value == "card")
                .is_some(),
            "dockwidgets" => {
                let Ok(mask) = value.parse::<u8>() else {
                    return false;
                };
                if mask >= 64 {
                    return false;
                }
                self.dock_buttons.widgets = std::array::from_fn(|index| mask & (1 << index) != 0);
                true
            }
            "dockorder" => crate::dock::parse_order(value)
                .map(|order| self.dock_buttons.order = order)
                .is_some(),
            "netbits" => flag(value).map(|v| self.widgets.net_bits = v).is_some(),
            "weeksun" => flag(value).map(|v| self.widgets.week_sunday = v).is_some(),
            "weeknum" => flag(value).map(|v| self.widgets.week_numbers = v).is_some(),
            "pilllow" => flag(value).map(|v| self.widgets.pill_low = v).is_some(),
            "lowat" => value
                .parse()
                .ok()
                .filter(|v| *v <= 50)
                .map(|v| self.widgets.low_at = v)
                .is_some(),
            "diskdrive" => match value.as_bytes() {
                [letter @ b'A'..=b'Z'] => {
                    self.widgets.disk_drive = Some(*letter);
                    true
                }
                _ => false,
            },
            "city" if !value.is_empty() => {
                self.city = value.to_owned();
                true
            }
            _ if key.starts_with("tab") => key
                .strip_prefix("tab")
                .and_then(Tab::from_key)
                .zip(flag(value))
                .map(|(tab, on)| self.tabs[tab.index()] = on)
                .is_some(),
            _ if key.starts_with("hk") => {
                let group = |name: &str| hotkeys::KEYS.iter().position(|known| *known == name);
                match key[2..].strip_suffix("keys") {
                    Some(name) => group(name)
                        .and_then(|group| Some((group, hotkeys::Combo::parse(group, value)?)))
                        .map(|(group, keys)| self.hotkey_keys[group] = keys)
                        .is_some(),
                    None => group(&key[2..])
                        .zip(flag(value))
                        .map(|(group, on)| self.hotkeys[group] = on)
                        .is_some(),
                }
            }
            "shelfcap" => value.parse().map(|v| self.shelf_cap = v).is_ok(),
            "theme" => Theme::from_key(value).map(|v| self.theme = v).is_some(),
            "darktheme" => Theme::from_key(value)
                .map(|v| self.dark_theme = v)
                .is_some(),
            _ if Button::ALL.iter().any(|b| b.key() == key) => Button::ALL
                .iter()
                .find(|b| b.key() == key)
                .zip(flag(value))
                .map(|(button, on)| self.dock_buttons.shown[button.index()] = on)
                .is_some(),
            "dockstyle" => DockStyle::from_key(value)
                .map(|v| self.dock_style = v)
                .is_some(),
            "middleclick" => MiddleClick::from_key(value)
                .map(|v| self.middle_click = v)
                .is_some(),
            "docksize" => value.parse().map(|v| self.dock_size = v).is_ok(),
            "off" if !value.is_empty() => {
                self.off_monitors.push(value.to_owned());
                true
            }
            _ => false,
        }
    }

    /// Appends the lines `set` reads. Values that cannot be one line are dropped (`clamped` removes them too).
    pub fn write_lines(&self, out: &mut String) {
        out.push_str(&format!(
            "pageorder={}\n",
            crate::tabs::order_line(self.page_order)
        ));
        let mask = self
            .dock_buttons
            .widgets
            .iter()
            .enumerate()
            .fold(0u8, |mask, (index, shown)| {
                mask | (u8::from(*shown) << index)
            });
        let order = self.dock_buttons.order.map(|index| index.to_string());
        out.push_str(&format!("dockorder={}\n", order.join(",")));
        out.push_str(&format!(
            "dockwidgets={mask}\ndockwidgetlimit={}\ndockgroup={}\ndockgroupstyle={}\ndockgroupopen={}\n",
            self.widget_limit,
            u8::from(self.dock_group),
            if self.dock_group_card { "card" } else { "strip" },
            if self.dock_group_click { "click" } else { "hover" }
        ));
        out.push_str(&format!(
            "noticegrace={}\ntextcontrast={}\n",
            u8::from(self.notice_grace),
            u8::from(self.text_contrast)
        ));
        let w = &self.widgets;
        out.push_str(&format!(
            "netbits={}\nweeksun={}\nweeknum={}\npilllow={}\nlowat={}\ncaldate={}\n",
            u8::from(w.net_bits),
            u8::from(w.week_sunday),
            u8::from(w.week_numbers),
            u8::from(w.pill_low),
            w.low_at,
            w.cal_dates.key()
        ));
        if let Some(letter) = w.disk_drive {
            out.push_str(&format!("diskdrive={}\n", letter as char));
        }
        out.push_str(&format!(
            "matchaccent={}\nautostart={}\nhidecapture={}\ncapspill={}\nhidetaskbar={}\n",
            u8::from(self.match_accent),
            u8::from(self.autostart),
            u8::from(self.hide_capture),
            u8::from(self.caps_pill),
            u8::from(self.hide_taskbar)
        ));
        out.push_str(&format!(
            "clickthru={}\nclickkey={}\ndlpill={}\n",
            u8::from(self.click_through),
            self.click_key.label().to_lowercase(),
            u8::from(self.download_pill)
        ));
        out.push_str(&format!(
            "dockbadge={}\nclipcopy={}\nnotifs={}\nlyrics={}\nsysbar={}\npillpray={}\nupdchk={}\n",
            u8::from(self.dock_badges),
            u8::from(self.clipboard),
            u8::from(self.notifications),
            u8::from(self.lyrics),
            u8::from(self.sysbar),
            u8::from(self.pill_prayer),
            u8::from(self.update_check)
        ));
        let one_line = |v: &&String| !v.contains(['\n', '\r']);
        out.push_str(&format!(
            "dock={}\nnotch={}\nsound={}\nshelfcap={}\ntheme={}\ndarktheme={}\ndesktop={}\nedgevol={}\nedgebri={}\n",
            u8::from(self.dock),
            u8::from(self.notch),
            u8::from(self.timer_sound),
            self.shelf_cap,
            self.theme.key(),
            self.dark_theme.key(),
            u8::from(self.desktop_only),
            u8::from(self.edge_volume),
            u8::from(self.edge_brightness)
        ));
        out.push_str(&format!(
            "eyes={}\nmascotdock={}\nagents={}\nprivacy={}\ndetect={}\nunits={}\ndockstyle={}\ndocksize={}\nmiddleclick={}\ndockreserve={}\n",
            u8::from(self.eyes),
            u8::from(self.mascot_dock),
            u8::from(self.agent_status),
            u8::from(self.privacy),
            u8::from(self.detect),
            self.units.key(),
            self.dock_style.key(),
            self.dock_size,
            self.middle_click.key(),
            u8::from(self.dock_reserve)
        ));
        out.push_str(&format!(
            "premind={}
pmethod={}
hanafi={}
plead={}
hijriadj={}
",
            u8::from(self.prayer_remind),
            self.prayer_method.key(),
            u8::from(self.asr_hanafi),
            self.prayer_lead,
            self.hijri_adjust
        ));
        out.push_str(&format!(
            "ramadan={}\nimsak={}\nsuhoor={}\nfasttick={}\n",
            self.ramadan,
            self.imsak,
            self.suhoor,
            u8::from(self.fast_tick)
        ));
        out.push_str(&format!(
            "jumuah={}
kahf={}
tahajjud={}
duha={}
sfast={}
eid={}
",
            self.jumuah,
            u8::from(self.kahf),
            u8::from(self.tahajjud),
            u8::from(self.duha),
            self.sunnah_fast,
            u8::from(self.eid)
        ));
        out.push_str(&format!(
            "dhikrnudge={}
ptrack={}
ptlead={}
ptremind={}
ptstreak={}
adhkarm={}
adhkare={}
dhikrrand={}
adhkarat={}
",
            u8::from(self.dhikr_nudge),
            u8::from(self.prayer_track),
            self.track_lead,
            self.track_remind
                .iter()
                .map(|&on| if on { '1' } else { '0' })
                .collect::<String>(),
            u8::from(self.track_streak),
            u8::from(self.adhkar_morning),
            u8::from(self.adhkar_evening),
            self.dhikr_random,
            self.adhkar_after
        ));
        for (n, sound) in self.prayer_sounds.iter().enumerate() {
            if !sound.is_empty() && one_line(&sound) {
                out.push_str(&format!(
                    "psound{}={sound}
",
                    n + 1
                ));
            }
        }
        out.push_str(&format!(
            "limcodex={}
limagy={}
limgroup={}
",
            u8::from(self.limits_codex),
            u8::from(self.limits_agy),
            self.limits_group
        ));
        let [a, b, c, d, e] = self.prayer_shift;
        out.push_str(&format!(
            "dockauto={}
notchauto={}
dockleft={}
dockmag={}
dockrecent={}
",
            u8::from(self.dock_hide),
            u8::from(self.notch_hide),
            u8::from(self.dock_left),
            u8::from(self.dock_magnify),
            u8::from(self.dock_recent)
        ));
        out.push_str(&format!(
            "revealdelay={}
hidedelay={}
openwait={}
",
            self.reveal_delay, self.hide_delay, self.open_wait
        ));
        out.push_str(&format!(
            "fshide={}
fsstrip={}
rsounds={}
ppause={}
dockmoon={}
notchopen={}
animspeed={}
notchsize={}
pshift={a},{b},{c},{d},{e}
water={}
wcfg={},{},{},{},{}
pcfg={},{},{},{}
",
            u8::from(self.hide_fullscreen),
            u8::from(self.fullscreen_strip),
            u8::from(self.reminder_sounds),
            u8::from(self.prayer_pause),
            u8::from(self.dock_moon),
            ["hover", "click"][usize::from(self.open_click)],
            ["normal", "fast"][usize::from(self.anim_fast)],
            self.notch_size,
            u8::from(self.water),
            self.water_cfg[0],
            self.water_cfg[1],
            self.water_cfg[2],
            self.water_cfg[3],
            self.water_cfg[4],
            self.pomo_cfg[0],
            self.pomo_cfg[1],
            self.pomo_cfg[2],
            self.pomo_cfg[3],
        ));
        if !self.prayer_sound.is_empty() && one_line(&&self.prayer_sound) {
            out.push_str(&format!(
                "psound={}
",
                self.prayer_sound
            ));
        }
        if !self.iftar_sound.is_empty() && one_line(&&self.iftar_sound) {
            out.push_str(&format!("isound={}\n", self.iftar_sound));
        }
        if !self.city.is_empty() && one_line(&&self.city) {
            out.push_str(&format!("city={}\n", self.city));
        }
        for button in Button::ALL {
            out.push_str(&format!(
                "{}={}\n",
                button.key(),
                u8::from(self.dock_buttons.on(button))
            ));
        }
        for tab in Tab::ALL {
            out.push_str(&format!(
                "tab{}={}\n",
                tab.key(),
                u8::from(self.tabs[tab.index()])
            ));
        }
        for (group, name) in hotkeys::KEYS.iter().enumerate() {
            let (on, keys) = (u8::from(self.hotkeys[group]), self.hotkey_keys[group]);
            out.push_str(&format!("hk{name}={on}\nhk{name}keys={keys}\n"));
        }
        for device in self.off_monitors.iter().filter(one_line) {
            out.push_str(&format!("off={device}\n"));
        }
    }
}

pub type SurfaceId = (SurfaceKind, String);

/// The surfaces a change must create and destroy on the connected `devices`: those whose wanted state
/// differs between the settings. Surfaces the change does not touch (even a runtime-hidden one) stay as they are.
pub fn surface_diff(
    old: &Settings,
    new: &Settings,
    devices: &[String],
) -> (Vec<SurfaceId>, Vec<SurfaceId>) {
    let (mut create, mut destroy) = (Vec::new(), Vec::new());
    for kind in KINDS {
        for device in devices {
            match (old.wants(kind, device), new.wants(kind, device)) {
                (false, true) => create.push((kind, device.clone())),
                (true, false) => destroy.push((kind, device.clone())),
                _ => {}
            }
        }
    }
    (create, destroy)
}

/// Timer length as typed: `m`, `m:ss` or `h:mm:ss`. `None` when malformed or outside `1..=timer::MAX_SECONDS`.
pub fn parse_timer(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    let number = |part: &str, below: u64| {
        let ok = !part.is_empty() && part.len() <= 6 && part.bytes().all(|b| b.is_ascii_digit());
        ok.then(|| part.parse::<u64>().ok())
            .flatten()
            .filter(|&n| n < below)
    };
    let seconds = match parts[..] {
        [m] => number(m, u64::MAX)? * 60,
        [m, s] => number(m, u64::MAX)? * 60 + number(s, 60)?,
        [h, m, s] => number(h, u64::MAX)? * 3600 + number(m, 60)? * 60 + number(s, 60)?,
        _ => return None,
    };
    (1..=timer::MAX_SECONDS)
        .contains(&seconds)
        .then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_protection_and_text_contrast_default_on_and_round_trip_off() {
        let mut settings = Settings::default();
        assert!(settings.notice_grace && settings.text_contrast);
        assert!(settings.set("noticegrace", "0"));
        assert!(settings.set("textcontrast", "0"));
        assert!(!settings.set("noticegrace", "invalid"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        let mut restored = Settings::default();
        for line in lines.lines() {
            if let Some((key, value)) = line.split_once('=') {
                restored.set(key, value);
            }
        }
        assert!(!restored.notice_grace && !restored.text_contrast);
    }

    #[test]
    fn week_numbers_default_off_and_round_trip_on() {
        let mut settings = Settings::default();
        assert!(!settings.widgets.week_numbers);
        assert!(settings.set("weeknum", "1"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        assert!(lines.contains("weeknum=1\n"));
        let mut restored = Settings::default();
        for line in lines.lines() {
            if let Some((key, value)) = line.split_once('=') {
                restored.set(key, value);
            }
        }
        assert!(restored.widgets.week_numbers);
    }

    #[test]
    fn the_friday_and_sunnah_settings_default_round_trip_and_clamp() {
        let mut settings = Settings::default();
        assert_eq!(
            (
                settings.jumuah,
                settings.kahf,
                settings.eid,
                settings.sunnah_fast
            ),
            (45, true, true, 0)
        );
        assert!(!settings.tahajjud && !settings.duha);
        assert!(
            settings.set("jumuah", "60")
                && settings.set("sfast", "2")
                && settings.set("tahajjud", "1")
        );
        assert!(!settings.set("jumuah", "soon") && !settings.set("kahf", "maybe"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        assert!(
            lines.contains(
                "jumuah=60
"
            ) && lines.contains(
                "sfast=2
"
            ) && lines.contains(
                "tahajjud=1
"
            )
        );
        let mut restored = Settings::default();
        for line in lines.lines() {
            if let Some((key, value)) = line.split_once('=') {
                restored.set(key, value);
            }
        }
        assert_eq!(
            (restored.jumuah, restored.sunnah_fast, restored.tahajjud),
            (60, 2, true)
        );
        restored.set("jumuah", "7");
        restored.set("sfast", "9");
        let restored = restored.clamped();
        assert_eq!((restored.jumuah, restored.sunnah_fast), (45, 3));
    }

    #[test]
    fn calendar_dates_and_the_hijri_adjustment_round_trip_and_clamp() {
        use crate::widgets::CalDates;
        let mut settings = Settings::default();
        assert_eq!(
            (settings.widgets.cal_dates, settings.hijri_adjust),
            (CalDates::Gregorian, 0)
        );
        assert!(settings.set("caldate", "h") && settings.set("hijriadj", "-2"));
        assert!(!settings.set("caldate", "x") && !settings.set("hijriadj", "many"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        assert!(lines.contains("caldate=h\n") && lines.contains("hijriadj=-2\n"));
        let mut restored = Settings::default();
        for (key, value) in lines.lines().filter_map(|l| l.split_once('=')) {
            restored.set(key, value);
        }
        assert_eq!(
            (restored.widgets.cal_dates, restored.hijri_adjust),
            (CalDates::Hijri, -2)
        );
        // A hand-edited store line past the range is clamped on load.
        restored.set("hijriadj", "9");
        assert_eq!(restored.clamped().hijri_adjust, 2);
        // Every new method round-trips through its key.
        for method in crate::prayer::Method::ALL {
            let mut s = Settings::default();
            assert!(s.set("pmethod", method.key()) && s.prayer_method == method);
        }
    }

    #[test]
    fn dock_widgets_round_trip_and_ignore_retired_slots() {
        let mut settings = Settings::default();
        assert!(settings.set("dockwidgets", "21") && settings.set("dockwidgetlimit", "4"));
        assert!(settings.set("dockorder", "3,0,1,2,4,5") && !settings.set("dockorder", "3,3"));
        assert!(!settings.set("dockwidgets", "64") && !settings.set("dockwidgetlimit", "0"));
        assert!(!settings.set("widgetleft", "battery"));
        assert!(settings.set("diskdrive", "D"));
        assert!(settings.set("netbits", "1") && settings.set("lowat", "30"));
        assert!(!settings.set("diskdrive", "dd") && !settings.set("lowat", "99"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        let mut restored = Settings::default();
        for line in lines.lines() {
            if let Some((key, value)) = line.split_once('=') {
                restored.set(key, value);
            }
        }
        assert_eq!(restored.widgets, settings.widgets);
        assert_eq!(
            restored.dock_buttons.widgets,
            [true, false, true, false, true, false]
        );
        assert_eq!(restored.widget_limit, 4);
        assert_eq!(restored.dock_buttons.order, [3, 0, 1, 2, 4, 5]);
    }

    #[test]
    fn the_dock_group_is_off_by_default_and_round_trips() {
        let mut settings = Settings::default();
        assert!(!settings.dock_group && !settings.dock_group_card);
        assert!(!settings.dock_group_click);
        assert!(!settings.set("dockgroupopen", "bad") && !settings.dock_group_click);
        assert!(settings.set("dockgroupopen", "click"));
        assert!(settings.set("dockgroup", "1") && settings.set("dockgroupstyle", "card"));
        assert!(!settings.set("dockgroup", "2") && !settings.set("dockgroupstyle", "bar"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        assert!(lines.contains("dockgroup=1\ndockgroupstyle=card\n"));
        let mut restored = Settings::default();
        for (key, value) in lines.lines().filter_map(|line| line.split_once('=')) {
            restored.set(key, value);
        }
        assert!(restored.dock_group && restored.dock_group_card);
        assert!(restored.dock_group_click);
        assert!(restored.set("dockgroupopen", "hover") && !restored.dock_group_click);
        let mut bad = Settings::default();
        assert!(!bad.set("dockgroup", "x") && !bad.dock_group);
    }

    #[test]
    fn only_the_dock_shortcut_starts_on_and_the_switches_round_trip() {
        let mut settings = Settings::default();
        // Ctrl+Alt+D brings a hidden dock back. The others wait to be asked for: another app may use them.
        assert_eq!(settings.hotkeys, [false, false, true, false, false, false]);
        assert!(settings.set("hkapps", "1") && settings.set("hkmic", "1"));
        assert!(!settings.set("hkfuture", "1") && !settings.set("hknotch", "2"));
        assert_eq!(settings.hotkeys, [false, true, true, false, true, false]);
        assert!(settings.set("hkmickeys", "Ctrl+Shift+F9"));
        assert!(
            !settings.set("hkmickeys", "Ctrl+M") && !settings.set("hkfuturekeys", "Ctrl+Alt+M")
        );
        assert_eq!(
            settings.shortcuts()[4]
                .map(|keys| keys.to_string())
                .as_deref(),
            Some("Ctrl+Shift+F9")
        );
        let mut text = String::new();
        settings.write_lines(&mut text);
        assert!(text.lines().any(|l| l == "hkapps=1") && text.lines().any(|l| l == "hknotch=0"));
        let mut back = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            back.set(key, value);
        }
        assert_eq!(back.hotkeys, settings.hotkeys);
        assert_eq!(back.hotkey_keys, settings.hotkey_keys);
    }

    #[test]
    fn removed_shortcut_keys_are_ignored() {
        let mut settings = Settings::default();
        assert!(!settings.set("hkpicker", "1"));
        assert!(!settings.set("hkcombo", "ctrl_space"));
        assert!(settings.set("matchaccent", "1"));
        assert!(settings.match_accent);
    }

    #[test]
    fn dock_badge_setting_round_trip() {
        let mut settings = Settings::default();
        assert!(!settings.dock_badges);
        assert!(settings.set("dockbadge", "1"));
        assert!(settings.dock_badges);
        assert!(!settings.set("dockbadge", "bad"));
        let mut lines = String::new();
        settings.write_lines(&mut lines);
        assert!(lines.lines().any(|line| line == "dockbadge=1"));
        assert!(settings.set("dockbadge", "0"));
        assert!(!settings.dock_badges);
    }

    #[test]
    fn match_accent_setting_round_trip() {
        let mut settings = Settings::default();
        assert!(!settings.match_accent);
        assert!(settings.set("matchaccent", "1"));
        assert!(settings.match_accent);

        let mut lines = String::new();
        settings.write_lines(&mut lines);
        let mut restored = Settings::default();
        for line in lines.lines() {
            if let Some((key, value)) = line.split_once('=') {
                restored.set(key, value);
            }
        }
        assert_eq!(restored.match_accent, settings.match_accent);
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn defaults_are_the_pre_settings_behaviour_and_already_clamped() {
        let defaults = Settings::default();
        assert!(defaults.dock && defaults.notch && defaults.timer_sound && !defaults.desktop_only);
        assert!(!defaults.edge_volume && !defaults.edge_brightness);
        assert_eq!(defaults.shelf_cap, shelf::MAX);
        assert_eq!(defaults.clone().clamped(), defaults);
    }

    #[test]
    fn clamping_bounds_every_field() {
        let wild = Settings {
            dock: false,
            notch: false,
            off_monitors: names(&["b", "", "a", "b", "x\ny", &"d".repeat(MAX_DEVICE + 1)]),
            timer_sound: false,
            shelf_cap: 999,
            theme: Theme::Frosted,
            dock_style: DockStyle::Attached,
            dock_buttons: Buttons::of([false, true, true, true, true, false, true, false]),
            desktop_only: true,
            edge_volume: false,
            edge_brightness: false,
            tabs: Tab::DEFAULT,
            eyes: true,
            privacy: false,
            city: "  Ca\niro \u{7}".into(),
            detect: true,
            units: Units::Fahrenheit,
            prayer_remind: true,
            prayer_method: Method::Isna,
            prayer_lead: 7,
            prayer_sound: r#"  "C:\a\takbeer.mp3"  "#.into(),
            limits_codex: true,
            limits_agy: true,
            limits_group: 9,
            notch_size: 120,
            dock_size: 1000,
            prayer_shift: [-99, 0, 99, 5, -5],
            water_cfg: [0, 5, 30, 0, 1],
            pomo_cfg: [0, 99, 0, 99],
            ..Settings::default()
        }
        .clamped();
        assert_eq!(
            (wild.notch_size, wild.prayer_shift),
            (0, [-30, 0, 30, 5, -5])
        );
        assert_eq!(wild.dock_size, 100);
        assert_eq!(wild.water_cfg, [1, 50, 23, 24, 10]);
        assert_eq!(wild.pomo_cfg, [1, 60, 1, 12]);
        assert_eq!(
            (
                wild.prayer_lead,
                wild.prayer_method,
                wild.prayer_sound.as_str()
            ),
            (0, Method::Isna, r"C:\a\takbeer.mp3")
        );
        assert_eq!(wild.limits_group, 1);
        assert!(!wild.dock && wild.notch, "one surface kind always stays on");
        assert_eq!(wild.off_monitors, ["a", "b"]);
        assert_eq!(wild.shelf_cap, shelf::MAX);
        assert_eq!(wild.theme, Theme::Frosted);
        assert_eq!(
            wild.dark_theme,
            Theme::Frosted,
            "a dark theme is remembered"
        );
        let light = Settings {
            theme: Theme::Light,
            dark_theme: Theme::Light,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(
            light.dark_theme,
            Theme::Classic,
            "Light is never the dark one"
        );
        assert!(wild.desktop_only && !wild.edge_volume && !wild.edge_brightness);
        assert_eq!(
            (wild.city.as_str(), wild.detect, wild.units),
            ("Cairo", true, Units::Fahrenheit)
        );
        let long = Settings {
            city: "c".repeat(MAX_CITY + 9),
            ..Settings::default()
        };
        assert_eq!(long.clamped().city.chars().count(), MAX_CITY);
        let low = Settings {
            shelf_cap: 0,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(low.shelf_cap, 1);
        let many: Vec<String> = (0..20).map(|n| format!("m{n:02}")).collect();
        let s = Settings {
            off_monitors: many,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(s.off_monitors.len(), MAX_OFF);
    }

    #[test]
    fn the_new_settings_default_to_todays_behaviour_and_round_trip() {
        let d = Settings::default();
        assert!(d.hide_fullscreen && d.reminder_sounds && !d.open_click && !d.anim_fast);
        assert!(!d.dock_hide && !d.notch_hide);
        assert!(d.caps_pill, "on from the start");
        assert!(!d.hide_taskbar, "only a yes hides the taskbar");
        assert!(d.click_through && d.click_key == crate::click_key::Key::Alt);
        assert!(!d.download_pill, "the folder watch is opt-in");
        assert_eq!((d.reveal_delay, d.hide_delay), (0, 0));
        let mut delays = Settings::default();
        assert!(delays.set("revealdelay", "2") && delays.set("hidedelay", "9"));
        let delays = delays.clamped();
        assert_eq!((delays.reveal_delay, delays.hide_delay), (2, 2));
        assert_eq!(d.open_wait, 1, "Short is today's hover wait");
        assert!(d.dock_magnify, "magnify starts on");
        assert!(!d.dock_recent, "recently closed apps start hidden");
        assert!(!d.fullscreen_strip, "Hide stays the full-screen default");
        let mut wait = Settings::default();
        assert!(wait.set("openwait", "9"));
        assert_eq!(wait.clamped().open_wait, 3);
        assert!(!d.prayer_pause && d.notch_size == 0 && d.prayer_shift == [0; 5]);
        assert!(
            !d.water && d.water_cfg == water::DEFAULT,
            "water is off until switched on"
        );
        assert_eq!(d.shift6(), [0; 6]);
        // An old store holds none of the new keys: loading it leaves every default.
        let mut old = Settings::default();
        for (key, value) in [
            ("dock", "1"),
            ("theme", "glass"),
            ("sound", "0"),
            ("pmethod", "mwl"),
        ] {
            assert!(old.set(key, value), "{key}");
        }
        assert_eq!(
            (old.hide_fullscreen, old.notch_size, old.prayer_shift),
            (true, 0, [0; 5])
        );
        let custom = Settings {
            hide_fullscreen: false,
            open_click: true,
            notch_size: 130,
            anim_fast: true,
            reminder_sounds: false,
            prayer_pause: true,
            dock_moon: false,
            prayer_shift: [-5, 0, 7, 30, -30],
            water: true,
            water_cfg: [6, 300, 8, 20, 45],
            pomo_cfg: [50, 10, 30, 3],
            autostart: true,
            hide_capture: true,
            caps_pill: false,
            hide_taskbar: true,
            click_through: false,
            click_key: crate::click_key::Key::Shift,
            download_pill: true,
            ..Settings::default()
        };
        let mut text = String::new();
        custom.write_lines(&mut text);
        for line in [
            "autostart=1",
            "hidecapture=1",
            "capspill=0",
            "hidetaskbar=1",
            "clickthru=0",
            "clickkey=shift",
            "dlpill=1",
            "fshide=0",
            "notchopen=click",
            "notchsize=130",
            "animspeed=fast",
            "rsounds=0",
            "ppause=1",
            "dockmoon=0",
            "pshift=-5,0,7,30,-30",
            "water=1",
            "wcfg=6,300,8,20,45",
            "pcfg=50,10,30,3",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        let mut read = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            assert!(read.set(key, value), "{line}");
        }
        assert_eq!(read.clone().clamped(), custom);
        assert_eq!(custom.shift6(), [-5, 0, 0, 7, 30, -30]);
        // Bad values are ignored, leaving the stored default.
        for (key, value) in [
            ("notchopen", "x"),
            ("animspeed", ""),
            ("pshift", "1,2,3"),
            ("pshift", "1,x,3,4,5"),
            ("pshift", "1,2,3,4,5,6"),
            ("pshift", "a,b,c,d,e"),
            ("wcfg", "1,2,3"),
            ("pcfg", "1,2,3"),
            ("wcfg", "1,2,3,4,x"),
            ("water", "yes"),
            ("notchsize", "big"),
            ("fshide", "2"),
        ] {
            assert!(!read.clone().set(key, value), "{key}={value}");
        }
    }

    #[test]
    fn a_dock_button_is_hidden_by_its_own_switch_alone() {
        let every = Button::ALL
            .into_iter()
            .chain(Button::EXTRA)
            .chain(Button::WIDGETS);
        let mut without = Vec::new();
        let mut hidden: Vec<Settings> = Vec::new();
        for button in every {
            let mut settings = Settings::default();
            let Some(shown) = settings.button_switch(button) else {
                without.push(button);
                continue;
            };
            *shown = !*shown;
            assert!(settings != Settings::default() && !hidden.contains(&settings));
            assert!(settings.moves_dock(&Settings::default()), "{button:?}");
            hidden.push(settings);
        }
        assert_eq!(hidden.len(), 17);
        assert_eq!(
            without,
            [
                Button::Battery,
                Button::Limits,
                Button::Settings,
                Button::Hide,
                Button::Group
            ]
        );
    }

    #[test]
    fn the_master_switch_silences_the_real_prayer_and_timer_sounds_only() {
        let on = Settings::default();
        assert!(on.reminder_plays() && on.timer_beeps());
        let off = Settings {
            reminder_sounds: false,
            ..Settings::default()
        };
        // The sound choices stay as they were; only the gate closes.
        assert!(!off.reminder_plays() && !off.timer_beeps() && off.timer_sound);
        let quiet_timer = Settings {
            timer_sound: false,
            ..Settings::default()
        };
        assert!(quiet_timer.reminder_plays() && !quiet_timer.timer_beeps());
    }

    #[test]
    fn taskbar_pause_survives_an_unrelated_settings_save() {
        let devices = names(&["projector"]);
        let previous = Settings {
            off_monitors: devices.clone(),
            hide_taskbar: true,
            ..Settings::default()
        };
        let mut next = previous.clone();
        next.dock_badges = !previous.dock_badges;
        let saved = next.clamped().keep_active_monitor(&devices, &previous);
        let mut lines = String::new();
        saved.write_lines(&mut lines);
        assert!(lines.lines().any(|line| line == "off=projector"));
        assert!(lines.lines().any(|line| line == "hidetaskbar=1"));
    }

    #[test]
    fn the_last_monitor_cannot_be_switched_off() {
        let devices = names(&["\\\\.\\DISPLAY1", "\\\\.\\DISPLAY2"]);
        let one = Settings {
            off_monitors: names(&["\\\\.\\DISPLAY2"]),
            ..Settings::default()
        };
        assert_eq!(one.clone().keep_active_monitor(&devices, &one), one);
        let all = Settings {
            off_monitors: devices.clone(),
            ..Settings::default()
        };
        assert_eq!(
            all.keep_active_monitor(&devices, &one).off_monitors,
            [devices[1].clone()]
        );
        // A name that is not connected does not count, and no monitors means nothing to keep.
        let gone = Settings {
            off_monitors: names(&["\\\\.\\DISPLAY9"]),
            ..Settings::default()
        };
        assert_eq!(gone.clone().keep_active_monitor(&devices, &one), gone);
        assert_eq!(gone.clone().keep_active_monitor(&[], &one), gone);
    }

    #[test]
    fn the_dock_shows_on_every_monitor_the_owner_did_not_switch_off() {
        let (primary, second) = ("\\\\.\\DISPLAY1", "\\\\.\\DISPLAY2");
        // A store with no off lines (the owner's default): the primary monitor and every other one.
        let all = Settings::default();
        assert!(all.wants(SurfaceKind::Dock, primary) && all.wants(SurfaceKind::Dock, second));
        // An off line removes only that monitor.
        let mut main_only = Settings::default();
        assert!(main_only.set("off", second));
        assert!(main_only.wants(SurfaceKind::Dock, primary));
        assert!(!main_only.wants(SurfaceKind::Dock, second));
    }

    #[test]
    fn a_change_maps_to_the_surfaces_to_create_and_destroy() {
        let devices = names(&["D1", "D2"]);
        let base = Settings::default();
        let id = |kind, d: &str| (kind, d.to_owned());
        assert_eq!(surface_diff(&base, &base, &devices), (vec![], vec![]));
        let no_dock = Settings {
            dock: false,
            ..base.clone()
        };
        assert_eq!(
            surface_diff(&base, &no_dock, &devices),
            (
                vec![],
                vec![id(SurfaceKind::Dock, "D1"), id(SurfaceKind::Dock, "D2")]
            )
        );
        assert_eq!(
            surface_diff(&no_dock, &base, &devices),
            (
                vec![id(SurfaceKind::Dock, "D1"), id(SurfaceKind::Dock, "D2")],
                vec![]
            )
        );
        let off2 = Settings {
            off_monitors: names(&["D2"]),
            ..base.clone()
        };
        assert_eq!(
            surface_diff(&base, &off2, &devices),
            (
                vec![],
                vec![id(SurfaceKind::Notch, "D2"), id(SurfaceKind::Dock, "D2")]
            )
        );
        // A kind and a monitor change together; a disabled monitor never gets a created surface.
        let both = Settings {
            notch: false,
            dock: true,
            off_monitors: names(&["D1"]),
            ..base.clone()
        };
        assert_eq!(
            surface_diff(&no_dock, &both, &devices),
            (
                vec![id(SurfaceKind::Dock, "D2")],
                vec![id(SurfaceKind::Notch, "D1"), id(SurfaceKind::Notch, "D2")]
            )
        );
        // Sound, shelf and theme changes create or destroy no surface (a theme rebuilds them in the host).
        let quiet = Settings {
            timer_sound: false,
            shelf_cap: 3,
            theme: Theme::Light,
            ..base.clone()
        };
        assert_eq!(surface_diff(&base, &quiet, &devices), (vec![], vec![]));
        // A disconnected monitor is not in `devices`, so it is never touched.
        assert_eq!(surface_diff(&base, &no_dock, &[]), (vec![], vec![]));
    }

    #[test]
    fn reset_returns_the_defaults_and_the_surfaces_they_imply() {
        let devices = names(&["D1", "D2"]);
        let custom = Settings {
            dock: false,
            off_monitors: names(&["D2"]),
            timer_sound: false,
            shelf_cap: 4,
            theme: Theme::Frosted,
            ..Settings::default()
        };
        let reset = Settings::default();
        assert_ne!(custom, reset);
        assert_eq!(reset.clone().clamped(), reset);
        let (create, destroy) = surface_diff(&custom, &reset, &devices);
        assert_eq!(destroy, vec![]);
        assert_eq!(
            reset.theme,
            Theme::Classic,
            "reset brings the black theme back"
        );
        // Dock on both monitors and the notch on the re-enabled one come back.
        assert_eq!(create.len(), 3);
    }

    #[test]
    fn store_lines_round_trip_and_ignore_what_is_not_a_setting() {
        let custom = Settings {
            dock: false,
            off_monitors: names(&["\\\\.\\DISPLAY2"]),
            timer_sound: false,
            shelf_cap: 5,
            theme: Theme::Light,
            dark_theme: Theme::Midnight,
            dock_style: DockStyle::Attached,
            dock_buttons: Buttons::of([false, true, true, true, true, false, true, false]),
            desktop_only: true,
            edge_volume: true,
            tabs: [false, true, false, true, false, true, true, false],
            limits_codex: true,
            limits_agy: true,
            limits_group: 1,
            eyes: false,
            mascot_dock: true,
            agent_status: true,
            notifications: false,
            city: "Washington, D.C.".into(),
            detect: true,
            units: Units::Celsius,
            prayer_remind: false,
            prayer_method: Method::Mwl,
            prayer_lead: 10,
            prayer_sound: "D:\\a b\\x.mp3".into(),
            ..Settings::default()
        };
        let mut text = String::new();
        custom.write_lines(&mut text);
        let mut read = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            assert!(read.set(key, value), "{line}");
        }
        assert_eq!(read.clamped(), custom);
        let mut s = Settings::default();
        for (key, value) in [
            ("dock", "yes"),
            ("shelfcap", "x"),
            ("theme", "dark"),
            ("theme", ""),
            ("diag", "C:\\old.json"),
            ("off", ""),
            ("pin", "a"),
            ("future", "1"),
            ("detect", "2"),
            ("units", "k"),
            ("city", ""),
        ] {
            assert!(!s.set(key, value), "{key}={value}");
        }
        assert_eq!(s, Settings::default());
        // An out-of-range stored value is accepted by `set` and brought into range by `clamped`.
        assert!(s.set("shelfcap", "9999"));
        assert_eq!(s.clamped().shelf_cap, shelf::MAX);
    }

    /// Every field with a value that is not its default and survives `clamped`. No `..Settings::default()`: a new
    /// field is a compile error here, so it cannot join the struct without joining the round trip below.
    fn every_field_changed() -> Settings {
        Settings {
            dock: false,
            notch: true,
            off_monitors: names(&["\\\\.\\DISPLAY3"]),
            timer_sound: false,
            shelf_cap: 3,
            theme: Theme::Light,
            dark_theme: Theme::Liquid,
            dock_style: DockStyle::Attached,
            dock_size: 140,
            middle_click: MiddleClick::Close,
            dock_badges: true,
            dock_recent: true,
            dock_buttons: Buttons::of([false, false, true, false, false, true, false, true]),
            desktop_only: true,
            edge_volume: true,
            edge_brightness: true,
            tabs: [false, true, false, true, false, true, true, false],
            page_order: [
                Tab::Shelf,
                Tab::Timer,
                Tab::Prayer,
                Tab::Weather,
                Tab::Media,
                Tab::Widgets,
                Tab::Dhikr,
            ],
            widget_limit: 5,
            dock_group: true,
            dock_group_card: true,
            dock_group_click: true,
            widgets: WidgetPreferences {
                net_bits: true,
                disk_drive: Some(b'D'),
                low_at: 35,
                week_sunday: true,
                week_numbers: true,
                pill_low: false,
                cal_dates: crate::widgets::CalDates::Only,
            },
            eyes: false,
            mascot_dock: true,
            agent_status: true,
            privacy: false,
            clipboard: false,
            notifications: false,
            lyrics: true,
            sysbar: true,
            pill_prayer: true,
            update_check: false,
            city: "Cairo".into(),
            detect: true,
            units: Units::Fahrenheit,
            prayer_remind: false,
            prayer_method: Method::Mwl,
            asr_hanafi: true,
            prayer_lead: 10,
            hijri_adjust: -1,
            prayer_sound: "D:\\a\\x.mp3".into(),
            ramadan: 2,
            imsak: 15,
            suhoor: 45,
            iftar_sound: r"D:\a\iftar.mp3".into(),
            fast_tick: false,
            jumuah: 90,
            kahf: false,
            tahajjud: true,
            duha: true,
            sunnah_fast: 3,
            eid: false,
            dhikr_nudge: true,
            adhkar_morning: true,
            adhkar_evening: true,
            dhikr_random: 4,
            adhkar_after: 30,
            prayer_track: true,
            track_lead: 30,
            track_remind: [true, false, true, true, false],
            track_streak: true,
            prayer_sounds: [
                "".into(),
                r"D:\snd\dhuhr.mp3".into(),
                "".into(),
                "-".into(),
                "".into(),
            ],
            limits_codex: true,
            limits_agy: true,
            limits_group: 1,
            hide_fullscreen: false,
            fullscreen_strip: true,
            dock_hide: true,
            notch_hide: true,
            reveal_delay: 2,
            hide_delay: 1,
            dock_left: true,
            dock_magnify: false,
            dock_reserve: true,
            open_click: true,
            open_wait: 3,
            notice_grace: false,
            text_contrast: false,
            notch_size: 130,
            anim_fast: true,
            reminder_sounds: false,
            prayer_pause: true,
            dock_moon: false,
            prayer_shift: [1, -2, 3, -4, 5],
            water: true,
            water_cfg: [6, 300, 8, 20, 45],
            pomo_cfg: [50, 10, 30, 3],
            match_accent: true,
            hotkeys: [true, false, true, true, true, true],
            hotkey_keys: {
                let mut keys = hotkeys::DEFAULTS;
                keys.swap(0, 2);
                keys
            },
            autostart: true,
            hide_capture: true,
            caps_pill: false,
            hide_taskbar: true,
            click_through: false,
            click_key: crate::click_key::Key::Ctrl,
            download_pill: true,
        }
    }

    /// The top-level fields of a pretty `Debug` print, each with the lines of its value.
    fn debug_fields(settings: &Settings) -> Vec<(String, String)> {
        let mut fields: Vec<(String, String)> = Vec::new();
        for line in format!("{settings:#?}").lines().skip(1) {
            let top = line.starts_with("    ") && !line.starts_with("     ");
            match (top, line.split_once(':')) {
                (true, Some((name, _))) => fields.push((name.trim().to_owned(), line.to_owned())),
                _ => {
                    if let Some(last) = fields.last_mut() {
                        last.1.push_str(line);
                    }
                }
            }
        }
        fields
    }

    #[test]
    fn every_field_survives_the_store_and_the_test_really_changed_every_field() {
        let (custom, defaults) = (every_field_changed(), Settings::default());
        // Each field differs from its default, so a line missing from `write_lines` shows up below.
        for ((name, now), (_, before)) in debug_fields(&custom).iter().zip(debug_fields(&defaults))
        {
            // Both surfaces cannot be off (`clamped` turns one back on), so `notch` stays at its default.
            if name != "notch" {
                assert_ne!(now, &before, "{name} is still its default in the test");
            }
        }
        let mut text = String::new();
        custom.write_lines(&mut text);
        let mut read = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            assert!(read.set(key, value), "{line}");
        }
        assert_eq!(read.clamped(), custom);
    }

    #[test]
    fn weather_defaults_ask_for_nothing_and_an_empty_city_is_not_written() {
        let defaults = Settings::default();
        assert!(defaults.city.is_empty() && !defaults.detect && defaults.units == Units::Auto);
        assert!(!crate::weather::configured(defaults.detect, &defaults.city));
        let mut text = String::new();
        defaults.write_lines(&mut text);
        assert!(text.contains("detect=0\n") && text.contains("units=auto\n"));
        assert!(!text.contains("city="));
    }

    #[test]
    fn edge_sliders_default_off_but_a_stored_choice_is_kept() {
        let mut stored = Settings::default();
        // An older store without the keys gets the new default; explicit values survive either way.
        assert!(!stored.edge_volume && !stored.edge_brightness);
        assert!(stored.set("edgevol", "1") && stored.set("edgebri", "0"));
        assert!(stored.edge_volume && !stored.edge_brightness);
        let mut text = String::new();
        stored.write_lines(&mut text);
        assert!(text.contains("edgevol=1\n") && text.contains("edgebri=0\n"));
    }

    #[test]
    fn tabs_and_eyes_default_on_round_trip_and_ignore_unknown_tabs() {
        let defaults = Settings::default();
        // Limits is the one tab that starts off; permission to run other tools starts off too.
        assert!(
            defaults.tabs[..5].iter().all(|&on| on)
                && !defaults.tabs[Tab::Limits.index()]
                && defaults.eyes
        );
        assert!(!defaults.limits_codex && !defaults.limits_agy);
        // Each switch is its own line, so one tab can be off without touching the others.
        let mut off = Settings::default();
        assert!(off.set("tabtimer", "0") && off.set("tabweather", "0"));
        assert_eq!(
            off.tabs,
            [true, false, true, false, true, false, true, false]
        );
        let mut text = String::new();
        off.write_lines(&mut text);
        for line in [
            "tabmedia=1",
            "tabweather=0",
            "tabprayer=1",
            "tabtimer=0",
            "tabshelf=1",
            "tablimits=0",
            "tabwidgets=1",
            "eyes=1",
            "agents=0",
            "privacy=1",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        let mut read = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            assert!(read.set(key, value), "{line}");
        }
        assert_eq!(read, off);
        for (key, value) in [("tabfuture", "0"), ("tabmedia", "2"), ("eyes", "x")] {
            assert!(!read.set(key, value), "{key}={value}");
        }
        assert_eq!(read, off);
    }

    #[test]
    fn the_adhkar_settings_default_off_round_trip_and_clamp_the_random_count() {
        let mut s = Settings::default();
        assert!(!s.adhkar_morning && !s.adhkar_evening && s.dhikr_random == 0);
        assert!(s.set("adhkarm", "1") && s.set("adhkare", "1") && s.set("dhikrrand", "6"));
        assert!(!s.set("adhkarm", "yes") && !s.set("dhikrrand", "lots"));
        let mut text = String::new();
        s.write_lines(&mut text);
        let mut back = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            back.set(key, value);
        }
        assert_eq!(back, s);
        assert!(back.adhkar_morning && back.adhkar_evening && back.dhikr_random == 6);
        // Only Off, 2, 4 or 6 a day exist: anything else is Off.
        for odd in ["1", "3", "5", "7", "200"] {
            back.set("dhikrrand", odd);
            assert_eq!(back.clone().clamped().dhikr_random, 0, "{odd}");
        }
        back.set("dhikrrand", "4");
        assert_eq!(back.clone().clamped().dhikr_random, 4);
        // The reminder minutes: 20 by default, one of the offered choices, anything else back to 20.
        assert_eq!(Settings::default().adhkar_after, 20);
        assert!(back.set("adhkarat", "45") && !back.set("adhkarat", "soon"));
        assert_eq!(back.clone().clamped().adhkar_after, 45);
        back.set("adhkarat", "7");
        assert_eq!(back.clamped().adhkar_after, 20);
    }

    #[test]
    fn the_practice_settings_default_off_round_trip_and_pick_a_prayer_sound() {
        let mut s = Settings::default();
        assert!(!s.dhikr_nudge && !s.prayer_track && !s.tabs[Tab::Dhikr.index()]);
        assert_eq!(
            (s.track_lead, s.track_remind, s.track_streak),
            (15, [true; 5], false)
        );
        assert!(s.set("ptlead", "20") && s.set("ptremind", "10101") && s.set("ptstreak", "1"));
        assert!(!s.set("ptremind", "1010") && !s.set("ptremind", "10102"));
        assert_eq!(s.clone().clamped().track_lead, 20);
        let mut odd = s.clone();
        odd.track_lead = 7;
        assert_eq!(
            odd.clamped().track_lead,
            15,
            "an unlisted lead falls back to 15"
        );
        assert!(s.prayer_sounds.iter().all(String::is_empty));
        assert!(s.set("dhikrnudge", "1") && s.set("ptrack", "1") && s.set("tabdhikr", "1"));
        assert!(s.set("psound2", r"C:\snd\dhuhr.mp3") && s.set("psound5", "-"));
        assert!(!s.set("psound3", "") && !s.set("psound6", "x") && !s.set("ptrack", "yes"));
        let mut text = String::new();
        s.write_lines(&mut text);
        assert!(
            !text.contains("soundfor"),
            "the picked prayer is never stored"
        );
        let mut back = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            back.set(key, value);
        }
        assert_eq!(back, s);
        assert!(back.dhikr_nudge && back.prayer_track && back.tabs[Tab::Dhikr.index()]);
        // The list's pick selects which setting Browse and the row edit, and what Test plays.
        assert_eq!(
            (back.sound_of(0), back.sound_of(2)),
            ("", r"C:\snd\dhuhr.mp3")
        );
        *back.sound_of_mut(2) = "x.mp3".into();
        assert_eq!(back.prayer_sounds[1], "x.mp3");
        back.prayer_sound = "all.mp3".into();
        assert_eq!(
            back.heard_sound(3),
            "all.mp3",
            "no own sound: the shared one plays"
        );
        assert_eq!(back.heard_sound(2), "x.mp3");
        assert_eq!(back.heard_sound(9), "-", "past Isha is Isha, here silent");
    }

    #[test]
    fn dock_buttons_default_round_trip_and_ignore_bad_values() {
        let defaults = Settings::default();
        assert_eq!(
            defaults.dock_buttons.shown,
            [true, true, false, true, true, false, true, true]
        );
        let mut off = Settings::default();
        assert!(off.set("dbstart", "0") && off.set("dbtask", "1"));
        assert_eq!(
            off.dock_buttons.shown,
            [false, true, true, true, true, false, true, true]
        );
        let mut text = String::new();
        off.write_lines(&mut text);
        let mut read = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap();
            assert!(read.set(key, value), "{line}");
        }
        assert_eq!(read, off);
        assert!(!read.set("dbsearch", "x") && !read.set("dbfuture", "1"));
        assert_eq!(read, off);
    }

    #[test]
    fn timer_lengths_parse_as_minutes_or_clock_times() {
        for (text, seconds) in [
            ("5", 300),
            (" 25 ", 1500),
            ("1:30", 90),
            ("0:01", 1),
            ("90:00", 5400),
            ("1:02:03", 3723),
            ("24:00:00", 86_400),
            ("1440", 86_400),
        ] {
            assert_eq!(parse_timer(text), Some(seconds), "{text:?}");
        }
        for bad in [
            "", " ", "0", "0:00", "abc", "-1", "1.5", "1:60", "1:2:60", "1:60:00", "1:2:3:4",
            ":30", "5:", "1441", "24:00:01", "99999999", "Ù£", "+5",
        ] {
            assert_eq!(parse_timer(bad), None, "{bad:?}");
        }
    }
}
