use super::*;
use crate::{
    dock_menu::{Quick, REFUSED, levels::Origin},
    quick::networks::{self, Page},
};

#[derive(Default)]
pub(super) struct Center {
    page: Option<Page>,
    wifi: Option<Vec<networks::Row>>,
    rows: Option<Vec<networks::Row>>,
    /// The last connect attempt on the Wi-Fi page did not join.
    refused: bool,
    /// The theme page is open instead of the main body.
    themes: bool,
}

/// Keep awake from the Command Center: a tap cycles Off, for 1 hour, until I stop, Off. Not stored: Windows
/// drops the request when ROQA quits; lock does not end it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Awake {
    #[default]
    Off,
    /// Until this instant, which the user's clock reads as these local seconds of the day.
    Until(Instant, i32),
    Always,
}

const AWAKE_HOUR: Duration = Duration::from_secs(3600);
/// How long a popup that a press just changed stays without the pointer on it.
const COME_DOWN: Duration = Duration::from_millis(1500);

impl Awake {
    fn next(self, now: Instant, secs: i32) -> Self {
        match self {
            Self::Off => Self::Until(now + AWAKE_HOUR, secs + 3600),
            Self::Until(..) => Self::Always,
            Self::Always => Self::Off,
        }
    }
    pub(super) fn on(self) -> bool {
        self != Self::Off
    }
    /// The one deadline: the hour's end, none in the other states.
    fn due(self) -> Option<Instant> {
        match self {
            Self::Until(end, _) => Some(end),
            _ => None,
        }
    }
    /// The hour has run out: the request is released and the tile reads Off.
    fn ended(self, now: Instant) -> bool {
        self.due().is_some_and(|end| now >= end)
    }
    /// The tile's state line: the end time, never a countdown, so it does not redraw while shown.
    fn state(self) -> String {
        match self {
            Self::Off => "Off".into(),
            Self::Until(_, secs) => format!("Until {}", crate::prayer_os::clock_label(secs)),
            Self::Always => "Until I stop".into(),
        }
    }
}

/// One network page: its header, a note, the rows (saved networks connect), then the settings link.
/// A network page: its header with the radio's switch (when Windows says how the radio stands), the rows found, and
/// the way to Windows' own page.
fn page_rows(
    page: Page,
    radio: Option<bool>,
    found: Option<&[networks::Row]>,
    refused: bool,
) -> Vec<(Item, String)> {
    let wifi = page == Page::WiFi;
    let note = |text: &str| (Item::Label, text.to_owned());
    let (name, action) = if wifi {
        ("Wi-Fi", Quick::WiFi)
    } else {
        ("Bluetooth", Quick::Bluetooth)
    };
    let mut rows = vec![(Item::Quick(Quick::Back), name.to_owned())];
    if let Some(on) = radio {
        rows.push((Item::QuickTile(action, on, false), name.to_owned()));
    }
    if refused {
        rows.push(note(REFUSED));
    }
    match found {
        None => {
            rows.extend([note(""), note(""), note("")]);
            rows.push(note(if wifi {
                "Reading networks"
            } else {
                "Reading devices"
            }));
        }
        Some([]) => rows.push(note(if wifi {
            "No saved networks nearby"
        } else {
            "No paired devices reported"
        })),
        Some(found) => rows.extend(found.iter().enumerate().map(|(index, row)| {
            let item = if row.can_connect() {
                Item::QuickTile(Quick::Connect(index), false, false)
            } else {
                Item::QuickTile(Quick::Row(wifi), row.connected, false)
            };
            (item, format!("{}	{}", row.name, row.detail))
        })),
    }
    rows.push(if wifi {
        (Item::Quick(Quick::WifiSettings), "Network settings".into())
    } else {
        (Item::Quick(Quick::BluetoothSettings), "Add a device".into())
    });
    rows
}

/// The theme page: every theme's picture, the current one awake. A tap switches at once.
fn theme_rows(current: crate::theme::Theme) -> Vec<(Item, String)> {
    let mut rows = vec![(Item::Quick(Quick::Back), "Theme".to_owned())];
    rows.extend(crate::theme::Theme::ALL.map(|theme| {
        (
            Item::QuickTile(Quick::PickTheme(theme), theme == current, false),
            theme.label().to_owned(),
        )
    }));
    rows.push((Item::Quick(Quick::ThemeNote), String::new()));
    rows
}

impl Desktop {
    pub(super) fn show_command_center(&mut self, hwnd: HWND) {
        self.dismiss_preview();
        self.center = Center::default();
        self.audio.start();
        self.audio.refresh();
        quick::refresh(None);
        self.prepare_command_brightness(hwnd);
        if quick::radio_on(quick::Kind::WiFi) == Some(true) {
            networks::request(Page::WiFi, None);
        }
        let (items, titles) = self.command_rows();
        self.show_owned_dock_popup(hwnd, Button::Quick, items, titles);
    }

    /// The Command center shows, not a popup one of its arrows opened over the same button.
    pub(super) fn command_open(&self) -> bool {
        self.hover_popup.as_ref().is_some_and(|popup| {
            popup.hover_hit == Some(Hit::Button(Button::Quick)) && popup.is_command()
        })
    }

    /// An arrow of the Command center: what it opens takes its place over the same button.
    fn open_arrow(&mut self, action: Quick) {
        let Some(dock) = self.hover_popup.as_ref().map(dock_menu::Menu::dock) else {
            return;
        };
        match action {
            Quick::Sound => self.show_levels_popup(dock, Origin::Volume),
            Quick::Screens => self.show_levels_popup(dock, Origin::Brightness),
            _ => {
                let titles = menus::battery_rows();
                if !titles.is_empty() {
                    let items = vec![Item::Battery; titles.len()];
                    self.show_owned_dock_popup(dock, Button::Quick, items, titles);
                }
            }
        }
    }

    fn command_rows(&self) -> (Vec<Item>, Vec<String>) {
        let mut rows = Vec::new();
        if self.center.themes {
            return theme_rows(self.settings.theme).into_iter().unzip();
        }
        if let Some(page) = self.center.page {
            let radio = quick::radio_on(if page == Page::WiFi {
                quick::Kind::WiFi
            } else {
                quick::Kind::Bluetooth
            });
            return page_rows(
                page,
                radio,
                self.center.rows.as_deref(),
                self.center.refused,
            )
            .into_iter()
            .unzip();
        }
        let mut tile = |action, name, state: &str, selected, detail| {
            rows.push((
                Item::QuickTile(action, selected, detail),
                format!("{name}\t{state}"),
            ));
        };
        let wifi_display = self
            .center
            .wifi
            .as_ref()
            .and_then(|rows| rows.iter().find(|row| row.connected))
            .map(|row| row.name.as_str());
        if let Some(on) = quick::radio_on(quick::Kind::WiFi) {
            tile(
                Quick::WiFi,
                "Wi-Fi",
                if on {
                    wifi_display.unwrap_or("On")
                } else {
                    "Off"
                },
                on,
                on,
            );
        }
        if let Some(on) = quick::radio_on(quick::Kind::Bluetooth) {
            tile(
                Quick::Bluetooth,
                "Bluetooth",
                if on { "On" } else { "Off" },
                on,
                on,
            );
        }
        let airplane = quick::radio_on(quick::Kind::Airplane);
        tile(
            Quick::Airplane,
            "Airplane",
            match airplane {
                Some(true) => "On",
                Some(false) => "Off",
                None => "Open settings",
            },
            airplane == Some(true),
            false,
        );
        tile(Quick::Hotspot, "Hotspot", "Open settings", false, false);
        tile(
            Quick::KeepAwake,
            "Keep awake",
            &self.keep_awake.state(),
            self.keep_awake.on(),
            false,
        );
        let theme = self.settings.theme;
        tile(
            Quick::Theme,
            "Theme",
            theme.label(),
            theme == crate::theme::Theme::Light,
            true,
        );
        let arrow = |action| (Item::Quick(action), String::new());
        if let Some(level) = self.audio.level() {
            rows.push((Item::Level(level.percent, level.muted), "Volume".into()));
            rows.push(arrow(Quick::Sound));
        } else {
            rows.push((Item::Label, "No sound device".into()));
        }
        rows.push(self.command_brightness());
        if self.monitors.len() > 1 {
            rows.push(arrow(Quick::Screens));
        }
        let battery = power::Raw::read();
        let devices = !crate::device_battery::listed().is_empty();
        if let Some(row) = power_row(battery, devices) {
            rows.push(row);
        }
        if devices {
            rows.push(arrow(Quick::Devices));
        }
        if let Some(now) = quick::mode() {
            for (index, (name, mode)) in (0..).zip(quick::CHOICES) {
                // "Better performance" is the older slider's step: it shows as Fast.
                let on =
                    mode == now || (mode == quick::Mode::Best && now == quick::Mode::Performance);
                rows.push((
                    Item::QuickTile(Quick::Choice(index), on, false),
                    name.into(),
                ));
            }
        }
        rows.push((Item::Quick(Quick::Lock), "Lock".into()));
        rows.push((Item::Quick(Quick::Sleep), "Sleep".into()));
        rows.push((Item::Quick(Quick::Settings), "Settings".into()));
        rows.into_iter().unzip()
    }

    pub(super) fn refresh_quick_menu(&mut self) {
        if !self.command_open() {
            return;
        }
        let (items, titles) = self.command_rows();
        if let Some(popup) = &mut self.hover_popup
            && !popup.held()
        {
            let _ = popup.update_rows(items, titles);
        }
    }

    pub(super) fn network_answers(&mut self) {
        let Some((page, rows, refused)) = networks::answer() else {
            return;
        };
        if !self.command_open() {
            return;
        }
        if page == Page::WiFi {
            self.center.wifi = Some(rows.clone());
        }
        if self.center.page.is_none() {
            self.refresh_quick_menu();
        }
        if self.center.page == Some(page) {
            self.center.rows = Some(rows);
            self.center.refused = refused;
            self.refresh_quick_menu();
        } else if let Some(current) = self.center.page
            && self.center.rows.is_none()
        {
            networks::request(current, None);
        }
    }

    pub(super) fn press_command(&mut self, action: Quick) {
        let busy = |desktop: &mut Self| {
            desktop.show_notice("Still busy. Try again.".into(), Instant::now())
        };
        let launch = |desktop: &mut Self, target: &str| {
            desktop.hover_popup = None;
            desktop.run_dock_action(dock::Action::Launch(target.into()));
        };
        match action {
            Quick::Row(_) => return,
            Quick::WiFi | Quick::Bluetooth | Quick::Airplane => {
                let kind = match action {
                    Quick::WiFi => quick::Kind::WiFi,
                    Quick::Bluetooth => quick::Kind::Bluetooth,
                    _ => quick::Kind::Airplane,
                };
                if kind == quick::Kind::Airplane && quick::radio_on(kind).is_none() {
                    return launch(self, "ms-settings:network-airplanemode");
                }
                if !quick::refresh(Some(kind)) {
                    busy(self);
                }
            }
            Quick::Hotspot => return launch(self, "ms-settings:network-mobilehotspot"),
            Quick::Open(uri) => return launch(self, uri),
            Quick::WifiSettings => return launch(self, "ms-availablenetworks:"),
            Quick::BluetoothSettings => return launch(self, "ms-settings:bluetooth"),
            Quick::WifiPage | Quick::BluetoothPage => {
                let page = if action == Quick::WifiPage {
                    Page::WiFi
                } else {
                    Page::Bluetooth
                };
                self.center.page = Some(page);
                self.center.rows = None;
                self.center.refused = false;
                // Refused only while another job runs; its answer re-requests this page.
                networks::request(page, None);
            }
            Quick::Connect(index) => {
                if let Some(row) = self
                    .center
                    .rows
                    .as_ref()
                    .and_then(|rows| rows.get(index))
                    .filter(|row| row.can_connect())
                    && !networks::request(Page::WiFi, Some(row))
                {
                    busy(self);
                }
            }
            Quick::Back => {
                self.center.themes = false;
                self.center.page = None;
                self.center.rows = None;
                self.center.refused = false;
            }
            Quick::Power(_) | Quick::ThemeNote => {}
            Quick::Sound | Quick::Screens | Quick::Devices => self.open_arrow(action),
            Quick::Choice(index) => {
                if let Some(&(_, mode)) = quick::CHOICES.get(usize::from(index)) {
                    quick::set_mode(mode);
                }
            }
            Quick::Settings => {
                self.hover_popup = None;
                if let Err(error) = self.open_settings() {
                    eprintln!("Settings: {error}");
                }
                return;
            }
            Quick::KeepAwake => {
                self.set_awake(
                    self.keep_awake
                        .next(Instant::now(), crate::prayer_os::local_now().secs),
                );
            }
            Quick::Theme => {
                // A tap flips Light and the last dark theme (`dark_theme`, stored); the chevron lists them all.
                let theme = if self.settings.theme == crate::theme::Theme::Light {
                    self.settings.dark_theme
                } else {
                    crate::theme::Theme::Light
                };
                return self.use_theme(theme);
            }
            Quick::ThemePage => self.center.themes = true,
            Quick::PickTheme(theme) => return self.use_theme(theme),
            Quick::Lock | Quick::Sleep => {
                self.hover_popup = None;
                if action == Quick::Lock {
                    crate::system_os::lock();
                } else if !crate::system_os::sleep() {
                    self.show_notice("Windows refused to sleep.".into(), Instant::now());
                }
                return;
            }
        }
        self.refresh_quick_menu();
        // What opened may be shorter than the pointer is high: it waits for the pointer to come down to it.
        if let Some(popup) = &mut self.hover_popup {
            popup.close_at = Some(Instant::now() + COME_DOWN);
        }
    }
}

impl Desktop {
    /// Applies `theme` as the settings window would; the rebuilt surfaces close this popup.
    pub(super) fn use_theme(&mut self, theme: crate::theme::Theme) {
        let next = Settings {
            theme,
            ..self.settings.clone()
        };
        if let Err(error) = self.apply_settings(next) {
            eprintln!("Theme: {error}");
        }
        if let Some(window) = &mut self.settings_window {
            let _ = window.set_theme(self.settings.theme);
        }
    }
    pub(super) fn set_awake(&mut self, awake: Awake) {
        self.keep_awake = awake;
        crate::system_os::keep_awake(awake.on());
        if self.pages.dots.set_awake(awake.on(), Instant::now()) {
            self.request_notches(Repaint::Full, |_| true);
        }
    }
    /// Ends the hour at its deadline and releases the keep-awake request; the wait until then, else `INFINITE`.
    pub(super) fn refresh_awake(&mut self) -> u32 {
        let now = Instant::now();
        if self.keep_awake.ended(now) {
            self.set_awake(Awake::Off);
            self.refresh_quick_menu();
            self.power.queue_awake_end(DEVICE_NOTICE);
            if self.promote_notice(now) {
                self.present_notice();
            }
        }
        self.keep_awake
            .due()
            .map_or(INFINITE, |end| milliseconds_until(end, now))
    }
}

/// The battery row: the laptop's own charge, or a name for the `devices` behind its arrow; `None` with neither.
fn power_row(battery: Option<power::Raw>, devices: bool) -> Option<(Item, String)> {
    let line = battery.and_then(battery_line);
    let line = line.or_else(|| devices.then(|| "Batteries".into()))?;
    let charge = battery.and_then(power::Raw::charge);
    Some((Item::Quick(Quick::Power(charge)), line))
}

/// "82%, about 4 hours"; `None` without a battery.
fn battery_line(battery: power::Raw) -> Option<String> {
    let summary = battery.summary()?;
    let Some(secs) = battery.left.filter(|_| battery.ac == 0) else {
        return Some(summary);
    };
    let (percent, mins) = (battery.percent, secs.div_ceil(60));
    Some(match (mins + 30) / 60 {
        _ if mins < 90 => format!("{percent}%, about {mins} min"),
        hours => format!("{percent}%, about {hours} hours"),
    })
}

/// The laptop's line in the Batteries popup, its percent first; `None` without a battery.
pub(super) fn laptop_row(battery: power::Raw) -> Option<String> {
    let (percent, plugged) = battery.charge()?;
    let words = if plugged {
        format!("{percent}%, plugged in")
    } else if battery.left.is_some() {
        battery_line(battery)?
    } else {
        format!("{percent}%")
    };
    Some(format!("This laptop  \u{b7}  {words}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_laptop_row_leads_with_its_percent() {
        let row = |ac, flag, left| {
            let percent = 62;
            super::laptop_row(crate::power::Raw {
                ac,
                flag,
                percent,
                left,
            })
        };
        assert_eq!(
            row(0, 1, Some(3 * 3600)).as_deref(),
            Some("This laptop  \u{b7}  62%, about 3 hours")
        );
        assert_eq!(
            row(1, 1, None).as_deref(),
            Some("This laptop  \u{b7}  62%, plugged in")
        );
        assert_eq!(row(1, 128, None), None, "no battery, no row");
    }
    #[test]
    fn the_battery_line_says_how_long_in_hours_once_it_is_long() {
        let battery = |ac, left| power::Raw {
            ac,
            flag: 1,
            percent: 82,
            left,
        };
        assert_eq!(
            battery_line(battery(0, Some(4 * 3600 + 600))).as_deref(),
            Some("82%, about 4 hours")
        );
        assert_eq!(
            battery_line(battery(0, Some(3000))).as_deref(),
            Some("82%, about 50 min")
        );
        assert_eq!(
            battery_line(battery(1, None)).as_deref(),
            Some("Charging 82%")
        );
    }

    use super::*;

    #[test]
    fn the_battery_row_is_there_for_a_battery_or_for_devices() {
        let laptop = power::Raw {
            ac: 1,
            flag: 1,
            percent: 82,
            left: None,
        };
        let charge = Item::Quick(Quick::Power(Some((82, true))));
        for devices in [false, true] {
            assert_eq!(
                power_row(Some(laptop), devices),
                Some((charge, "Charging 82%".into()))
            );
        }
        let none = Item::Quick(Quick::Power(None));
        assert_eq!(power_row(None, true), Some((none, "Batteries".into())));
        assert_eq!(power_row(None, false), None);
    }

    #[test]
    fn keep_awake_cycles_hour_until_stop_off() {
        let now = Instant::now();
        let hour = Awake::Off.next(now, 14 * 3600 + 40 * 60);
        assert_eq!(hour, Awake::Until(now + AWAKE_HOUR, 15 * 3600 + 40 * 60));
        assert!(hour.on());
        assert_eq!(hour.due(), Some(now + AWAKE_HOUR));
        assert!(hour.state().starts_with("Until "));
        assert!(!hour.ended(now + AWAKE_HOUR - Duration::from_millis(1)));
        assert!(hour.ended(now + AWAKE_HOUR));
        let stop = hour.next(now, 0);
        assert_eq!((stop, stop.due()), (Awake::Always, None));
        assert_eq!(stop.state(), "Until I stop");
        let off = stop.next(now, 0);
        assert_eq!((off, off.on(), off.due()), (Awake::Off, false, None));
        assert_eq!(off.state(), "Off");
    }

    fn row(name: &str, saved: bool) -> networks::Row {
        networks::Row {
            name: name.into(),
            detail: if saved { "Saved" } else { "Connected" }.into(),
            connected: !saved,
            profile: saved.then(|| (windows::core::GUID::zeroed(), name.into())),
        }
    }

    #[test]
    fn theme_page_lists_every_theme_and_marks_the_current_one() {
        use crate::theme::Theme;
        let rows = theme_rows(Theme::Frosted);
        assert_eq!(rows[0], (Item::Quick(Quick::Back), "Theme".into()));
        let picks: Vec<_> = rows[1..8].iter().map(|(item, _)| *item).collect();
        assert_eq!(
            picks,
            Theme::ALL
                .map(|theme| Item::QuickTile(
                    Quick::PickTheme(theme),
                    theme == Theme::Frosted,
                    false
                ))
                .to_vec()
        );
        assert!(
            rows[1..8]
                .iter()
                .zip(Theme::ALL)
                .all(|((_, text), theme)| text == theme.label())
        );
        assert_eq!(rows[8].0, Item::Quick(Quick::ThemeNote));
    }
    #[test]
    fn network_page_reads_connects_and_reports_a_refusal() {
        let reading = page_rows(Page::WiFi, None, None, false);
        assert_eq!(reading[0], (Item::Quick(Quick::Back), "Wi-Fi".into()));
        assert_eq!(reading[4], (Item::Label, "Reading networks".into()));
        assert_eq!(
            page_rows(Page::Bluetooth, None, None, false)[4].1,
            "Reading devices"
        );
        let found = [row("Home", false), row("Cafe", true)];
        let rows = page_rows(Page::WiFi, None, Some(&found), true);
        assert_eq!(rows[1], (Item::Label, REFUSED.into()));
        assert_eq!(
            rows[2],
            (
                Item::QuickTile(Quick::Row(true), true, false),
                "Home	Connected".into()
            )
        );
        assert_eq!(
            rows[3],
            (
                Item::QuickTile(Quick::Connect(1), false, false),
                "Cafe	Saved".into()
            )
        );
        assert_eq!(
            rows.last(),
            Some(&(Item::Quick(Quick::WifiSettings), "Network settings".into()))
        );
    }
}
