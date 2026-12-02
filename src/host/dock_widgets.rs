use super::*;
use crate::{weather::Icon, widgets};

/// How long a finished timer's pill shows the mascot's wave before the notch opens over it: the squash, the
/// stretch and the right eye's hop (`eyes::CHEER`), 730 ms.
const WAVE_WAIT: Duration = Duration::from_millis(740);

impl Desktop {
    /// Opens every visible notch `wait` from now (at once for zero); a notch hidden by a full-screen app stays hidden.
    pub(super) fn open_notches_in(&mut self, wait: Duration) {
        self.peek_tucked_notches();
        let at = Instant::now() + wait;
        for surface in &mut self.surfaces {
            if surface.visible
                && let Role::Notch { intent, linger, .. } = &mut surface.role
            {
                linger.clear();
                if wait.is_zero() || surface.motion.target() >= 1.0 {
                    open_notch(intent, &mut surface.motion);
                } else {
                    // The frame loop opens it then; the intent keeps the loop running meanwhile.
                    *intent = Some(at);
                }
                surface.live = true;
            }
        }
    }

    /// A timer finished: every visible notch opens (once, however many finished together) and the system sound
    /// plays if enabled. With the mascot on the Timer page the pill waves first: each finish re-arms the wave,
    /// and the open waits for it. No toast: notification packaging is M6.
    pub(super) fn complete_timer(&mut self) {
        let timer_page = self.pages.tabs.on(Tab::Timer);
        if timer_page {
            // The open it causes shows the finished timer, whatever page was last used.
            self.pages.tabs.choice = Some(Tab::Timer);
        }
        let waves = timer_page
            && self.pages.eyes.as_mut().is_some_and(|eyes| {
                eyes.rearm();
                true
            });
        self.open_notches_in(if waves { WAVE_WAIT } else { Duration::ZERO });
        if self.settings.timer_beeps() {
            chime();
        }
    }

    pub(super) fn refresh_stats(&mut self) -> u32 {
        let answer = widgets::system_answer();
        // Sampled only while somebody looks: the System popup, or the open notch on the Today page.
        let popup = self.widget_popup_is(Button::System);
        let wanted =
            popup || (self.page() == Tab::Widgets && self.surfaces.iter().any(Surface::expanded));
        if wanted && self.pages.system_opened.is_none() {
            self.pages.system = Default::default();
            self.pages.system_opened = Some(Instant::now());
        }
        let Some(opened) = self.pages.system_opened.filter(|_| wanted) else {
            self.pages.system_opened = None;
            return INFINITE;
        };
        if let Some((request, sample)) = answer
            && opened == request
        {
            self.pages.system = sample;
            if popup {
                self.refresh_widget_popup(Button::System);
            }
        }
        let now = Instant::now();
        let counters = self.pages.system.counters;
        if let Some(due) = counters.deadline().filter(|&due| due > now) {
            return milliseconds_until(due, now);
        }
        if widgets::request_system(opened, counters, self.settings.widgets.disk_drive) {
            INFINITE
        } else {
            widgets::STATS_STEP.as_millis() as u32
        }
    }

    /// The Today page's readings: the glasses, the date and the System meters from the last sample. Built only
    /// while that page shows; a change repaints the notch.
    pub(super) fn refresh_today(&mut self) {
        if self.page() != Tab::Widgets {
            return;
        }
        let date = prayer_os::local_now().ymd;
        let weekday = (prayer_tab::day_number(date) + 4).rem_euclid(7) as usize;
        let system = &self.pages.system;
        let percent = |usage: &Option<widgets::Usage>| {
            usage.as_ref().map(|usage| usage.percent.min(100) as u8)
        };
        let today = crate::graphics::Today {
            drank: self.water_today(),
            goal: self.settings.water_cfg[0],
            day: date.2 as u8,
            weekday: prayer_tab::DAYS[weekday],
            month: widgets::MONTHS[date.1 as usize - 1],
            hijri: self.pages.hijri.clone(),
            meters: [
                system.counters.cpu.map(|cpu| cpu.min(100) as u8),
                percent(&system.memory),
                percent(&system.disk),
            ],
        };
        if self.pages.today != today {
            self.pages.today = today;
            self.request_notches(Repaint::Full, |_| true);
        }
    }

    pub(super) fn visible_dock_widgets(&self) -> [bool; 6] {
        if !self.settings.dock {
            return [false; 6];
        }
        let mut shown = self.settings.dock_buttons.widgets;
        let now = Instant::now();
        // The tile stays while its chip shrinks away.
        shown[5] &= timer_chip(&self.pages, &self.timers, now).is_some()
            || self.pages.widget_readings.chip_shown(now);
        let mut remaining = self.settings.widget_limit;
        for show in &mut shown {
            *show &= remaining > 0;
            remaining -= usize::from(*show);
        }
        shown
    }

    pub(super) fn refresh_widget_readings(&mut self) -> Result<()> {
        let shown = self.visible_dock_widgets();
        let buttons = self.dock_buttons();
        // Which tiles fit changed (a full relayout), or only the Timer tile's width moved (`retile_docks`).
        let (mut changed, mut wider) = (false, false);
        for dock in self
            .surfaces
            .iter()
            .filter(|dock| dock.kind() == SurfaceKind::Dock)
        {
            if let Some(monitor) = self
                .monitors
                .iter()
                .find(|monitor| monitor.device == dock.monitor)
            {
                let room = monitor.dock_room(self.settings.dock_style).width;
                let fitted = buttons.fit_widgets(room, dock.dpi);
                changed |= dock.dock_buttons.widgets != fitted.widgets;
                wider |= dock.dock_buttons.timer_dips != fitted.timer_dips;
            }
        }
        if let Some(Hit::Button(button)) =
            self.hover_popup.as_ref().and_then(|popup| popup.hover_hit)
            && let Some(index) = button.widget()
            && !shown[index]
        {
            self.hover_popup = None;
        }
        if !changed && !wider && !shown.contains(&true) {
            return Ok(());
        }
        let chip = timer_chip(&self.pages, &self.timers, Instant::now());
        let (prayer, today) = (&self.pages.prayer, prayer_os::local_now().ymd);
        let has_prayer = self.prayer_live() && prayer.message.is_none() && !prayer.rows.is_empty();
        let weather = (self.pages.weather.message.is_none() && !self.pages.weather.temp.is_empty())
            .then_some((
                self.pages.weather.icon,
                is_night(has_prayer.then_some(prayer.sun), self.pages.weather.night),
            ));
        let text = std::array::from_fn(|index| {
            let button = Button::WIDGETS[index];
            if !shown[index] {
                return String::new();
            }
            match button {
                Button::Weather if weather.is_none() => "--".to_owned(),
                Button::Weather => self.pages.weather.temp.clone(),
                Button::Prayer if prayer.message.is_some() || prayer.next.is_empty() => {
                    "--".to_owned()
                }
                Button::Prayer => prayer_text(&prayer.next, prayer.secs, &prayer.at),
                Button::Calendar => {
                    let weekday = (prayer_tab::day_number(today) + 4).rem_euclid(7) as usize;
                    prayer_tab::DAYS[weekday].to_owned()
                }
                Button::Water => water_reading(self.water_today(), self.settings.water_cfg[0]),
                // A leaving chip keeps its last reading while the tile shrinks.
                Button::Timer => chip.as_ref().map_or_else(
                    || self.pages.widget_readings.text[index].clone(),
                    |view| timer::clock(view.left),
                ),
                _ => String::new(),
            }
        });
        let reads = crate::graphics::Readings {
            text,
            timer_paused: chip.as_ref().is_some_and(|view| view.paused),
            timer_on: shown[5] && chip.is_some(),
            timer_long: chip
                .as_ref()
                .map_or(self.pages.widget_readings.timer_long, |view| {
                    view.left >= 3600
                }),
            weather,
            water: thousandths(
                u32::from(self.water_today()),
                u32::from(self.settings.water_cfg[0]),
            ),
            timer: chip.as_ref().map_or(0, |view| {
                thousandths(view.total.saturating_sub(view.left), view.total)
            }),
            day: today.2 as u8,
            prayer_soon: has_prayer && prayer.secs < SOON_SECS,
            ..Default::default()
        };
        let repaint = self.pages.widget_readings.replace(reads);
        let moving = self.pages.widget_readings.running(Instant::now());
        if changed {
            self.relayout_docks()?;
        } else if wider {
            self.retile_docks()?;
        }
        // A moving tile width needs a frame of its own to lay out the next width.
        if repaint || moving {
            for dock in self
                .surfaces
                .iter_mut()
                .filter(|surface| surface.kind() == SurfaceKind::Dock)
            {
                dock.live = true;
            }
        }
        if let Some(Hit::Button(button)) =
            self.hover_popup.as_ref().and_then(|popup| popup.hover_hit)
            && let Some(index) = button.widget()
            && shown[index]
            && (repaint || button == Button::Timer)
        {
            self.refresh_widget_popup(button);
        }
        Ok(())
    }

    /// Only the Timer tile's width moved: lay the docks out again without rebuilding the icons or the hover, and
    /// touch the window and its surface only when the dock's own size changes (an attached dock never does).
    /// A dock that did not resize paints in the frame loop; one that did paints here, once.
    fn retile_docks(&mut self) -> Result<()> {
        let (style, buttons, slots) = (
            self.settings.dock_style,
            self.dock_buttons(),
            self.dock_slots(),
        );
        let mut icons = None;
        for at in 0..self.surfaces.len() {
            let dock = &self.surfaces[at];
            let Some(monitor) = self.monitors.iter().find(|m| m.device == dock.monitor) else {
                continue;
            };
            if dock.kind() != SurfaceKind::Dock {
                continue;
            }
            let room = monitor.dock_room(style);
            let buttons = buttons.fit_widgets(room.width, dock.dpi);
            let bounds = placement_styled(room, dock.dpi, SurfaceKind::Dock, slots, style, buttons);
            let resized = bounds != dock.bounds;
            if resized && icons.is_none() {
                icons = Some(
                    self.animation_icons
                        .take()
                        .unwrap_or_else(|| self.dock_icons()),
                );
            }
            let dock = &mut self.surfaces[at];
            dock.dock_buttons = buttons;
            let Some(icons) = icons.as_ref().filter(|_| resized) else {
                dock.live = true;
                continue;
            };
            dock.bounds = bounds;
            dock.window.resize(bounds)?;
            dock.canvas.resize(bounds)?;
            dock.paint_dock(
                &self.dock_items,
                icons,
                self.drag.as_ref(),
                &self.pages.widget_readings,
            )?;
        }
        if icons.is_some() {
            self.animation_icons = icons;
        }
        Ok(())
    }

    /// The Timer chip's seconds change on screen: its popup is open, or a dock that is shown (not tucked, away or
    /// under a full-screen app) has room for it. A paused chip adds nothing: `next_wake` ticks only running ones.
    pub(super) fn dock_timer_ticks(&self) -> bool {
        self.widget_popup_is(Button::Timer)
            || self.surfaces.iter().any(|dock| {
                dock.kind() == SurfaceKind::Dock && dock.visible && dock.dock_buttons.widgets[5]
            })
    }

    fn widget_popup_is(&self, button: Button) -> bool {
        self.hover_popup
            .as_ref()
            .is_some_and(|popup| popup.hover_hit == Some(Hit::Button(button)))
    }

    pub(super) fn show_widget_popup(&mut self, hwnd: HWND, button: Button) {
        self.pages.month = None;
        if button == Button::System {
            self.pages.system = Default::default();
            self.pages.system_opened = Some(Instant::now());
        }
        let (items, titles) = self.widget_rows(button);
        self.show_owned_dock_popup(hwnd, button, items, titles);
    }

    pub(super) fn show_owned_dock_popup(
        &mut self,
        hwnd: HWND,
        button: Button,
        items: Vec<Item>,
        titles: Vec<String>,
    ) {
        let Some((buttons, bounds, dpi, work)) = self.dock_at(hwnd).and_then(|dock| {
            self.monitors
                .iter()
                .find(|monitor| monitor.device == dock.monitor)
                .map(|monitor| (dock.dock_buttons, dock.bounds, dock.dpi, monitor.work))
        }) else {
            return;
        };
        if !buttons.on(button) {
            return;
        }
        let hit = Hit::Button(button);
        let (left, width) = dock::span(buttons, bounds.width, dpi, hit);
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            identity: Identity::Unavailable(0),
            windows: Vec::new(),
            items,
            dock_bounds: bounds,
            work,
            dpi,
            app: String::new(),
            titles,
            icons: Vec::new(),
            x: bounds.x + left + width / 2,
            below: None,
            return_to: None,
        };
        if let Ok(mut popup) = dock_menu::Menu::open_hover(&self.graphics, self.palette, spec) {
            popup.hover_hit = Some(hit);
            self.hover_popup = Some(popup);
        }
    }

    fn refresh_widget_popup(&mut self, button: Button) {
        if !self.widget_popup_is(button) {
            return;
        }
        let (items, titles) = self.widget_rows(button);
        if let Some(popup) = &mut self.hover_popup {
            let _ = popup.update_rows(items, titles);
        }
    }

    fn widget_rows(&self, button: Button) -> (Vec<Item>, Vec<String>) {
        let mut rows = Vec::new();
        match button {
            Button::Weather => {
                let weather = &self.pages.weather;
                if let Some(message) = weather.message {
                    rows.push((Item::Head, "Weather\t".into()));
                    rows.push((Item::Note, message.to_owned()));
                } else {
                    rows.push((
                        Item::Hero(weather.icon),
                        format!("{}\t{}\t{}", weather.temp, weather.title, weather.cond),
                    ));
                    let local = prayer_os::local_now();
                    let line = self.weather.report.as_ref().and_then(|report| {
                        weather_line(
                            crate::weather::rain_soon(
                                report,
                                (local.secs / 3600) as u8,
                                (local.secs / 60 % 60) as u8,
                            ),
                            weather.icon,
                            (i32::from(report.tenths) + 5).div_euclid(10),
                        )
                    });
                    rows.extend(line.map(|line| (Item::Note, line)));
                    let hours = weather
                        .hours
                        .iter()
                        .take(4)
                        .map(|hour| {
                            let picture = Icon::ALL.iter().position(|&icon| icon == hour.icon);
                            format!("{}\t{}\t{}", hour.label, hour.temp, picture.unwrap_or(0))
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !hours.is_empty() {
                        rows.push((Item::Hours, hours));
                    }
                }
            }
            Button::Prayer => {
                let prayer = &self.pages.prayer;
                if let Some(message) = prayer.message {
                    rows.push((Item::Head, "Prayer\t".into()));
                    rows.push((Item::Note, message.to_owned()));
                } else {
                    let head = if prayer.secs < 60 {
                        format!("{} is now.", prayer.next)
                    } else {
                        format!("{} {}", prayer.next, prayer.left)
                    };
                    rows.push((Item::Head, format!("{head}\t{}", prayer.hijri)));
                    rows.push((Item::Sun((prayer.sun * 1000.0) as u16), String::new()));
                    let current = prayer.rows.iter().position(|row| row.current).unwrap_or(4);
                    rows.extend(
                        prayer
                            .rows
                            .iter()
                            .take(5)
                            .zip(slot_states(current, prayer.sun))
                            .map(|(row, state)| {
                                (Item::Slot(state), format!("{}\t{}", row.name, row.time))
                            }),
                    );
                }
            }
            Button::Calendar => {
                let today = prayer_os::local_now().ymd;
                let (year, month) = self.pages.month.unwrap_or((today.0 as u16, today.1 as u16));
                let sunday = self.settings.widgets.week_sunday;
                rows.push((
                    Item::Month((i32::from(year), u32::from(month)) != (today.0, today.1)),
                    format!("{} {year}", widgets::MONTHS[usize::from(month - 1)]),
                ));
                rows.push((
                    Item::CalendarWeek(None),
                    if sunday {
                        "Su\tMo\tTu\tWe\tTh\tFr\tSa"
                    } else {
                        "Mo\tTu\tWe\tTh\tFr\tSa\tSu"
                    }
                    .to_owned(),
                ));
                for week in widgets::month_grid(year, month, sunday).chunks_exact(7) {
                    let current = if (i32::from(year), u32::from(month)) == (today.0, today.1) {
                        week.iter()
                            .position(|&(day, inside)| inside && u32::from(day) == today.2)
                            .map(|index| index as u8)
                    } else {
                        None
                    };
                    rows.push((
                        Item::CalendarWeek(current),
                        week.iter()
                            .map(|(day, inside)| {
                                if *inside {
                                    day.to_string()
                                } else {
                                    String::new()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\t"),
                    ));
                }
            }
            Button::Water => {
                let (drank, goal) = (self.water_today(), self.settings.water_cfg[0]);
                let done = u16::from(drank) >= goal;
                let caption = if done {
                    "Goal reached.".to_owned()
                } else {
                    format!("{drank} of {goal}")
                };
                rows.push((Item::Head, format!("Water\t{caption}")));
                rows.push((Item::Pips(drank, goal.min(255) as u8), String::new()));
                rows.push((Item::Note, water_line(drank, goal).to_owned()));
                rows.push((
                    Item::Widget(dock_menu::WidgetAction::WaterAdd),
                    if done { "One more" } else { "Add a glass" }.into(),
                ));
                if drank > 0 {
                    rows.push((
                        Item::Widget(dock_menu::WidgetAction::WaterRemove),
                        "Remove one".into(),
                    ));
                }
            }
            Button::Timer => {
                if let Some(view) = timer_chip(&self.pages, &self.timers, Instant::now()) {
                    rows.extend(timer_rows(&view));
                }
            }
            Button::System => {
                let system = &self.pages.system;
                let stats = system.counters;
                let bits = self.settings.widgets.net_bits;
                // Until the second sample the rates are missing; after it a missing source is unavailable.
                let missing = if stats.cpu.is_none() {
                    "Measuring."
                } else {
                    "Unavailable"
                };
                let meter = |name: &str, usage: Option<&widgets::Usage>| match usage {
                    Some(usage) => (
                        Item::Meter(Some(usage.percent.min(100) as u8)),
                        format!("{name}\t{}% · {}", usage.percent, usage.detail),
                    ),
                    None => (Item::Meter(None), format!("{name}\t{missing}")),
                };
                rows.push((Item::Head, format!("System\t{}", system_caption(stats.cpu))));
                rows.push(match stats.cpu {
                    Some(percent) => (
                        Item::Meter(Some(percent.min(100) as u8)),
                        format!("Processor\t{percent}%"),
                    ),
                    None => (Item::Meter(None), "Processor\tMeasuring.".into()),
                });
                rows.push(meter("Memory", system.memory.as_ref()));
                rows.push(meter("Disk", system.disk.as_ref()));
                rows.push((
                    Item::Pair,
                    format!(
                        "Network\t{}",
                        stats.net.map_or_else(
                            || missing.to_owned(),
                            |(down, up)| format!(
                                "Down {}, up {}",
                                widgets::speed(down, bits),
                                widgets::speed(up, bits)
                            )
                        )
                    ),
                ));
            }
            _ => {}
        }
        if rows.is_empty() {
            rows.push((Item::Label, "Not available".into()));
        }
        rows.into_iter().unzip()
    }

    /// The cached Prayer page is rebuilt only while something shows it (`refresh_prayer`), so it is read only then:
    /// otherwise it is frozen at the last look.
    fn prayer_live(&self) -> bool {
        matches!(self.page(), Tab::Prayer | Tab::Media) || self.visible_dock_widgets()[1]
    }

    /// What the widgets tell the mascot: the next prayer is under 15 minutes away (the adhan mood, whatever page
    /// shows: open pages hide the eyes), a glass just met the day's goal (happy once, until `water_peek`), and rain
    /// is in the report (only while a weather surface is on). None of them opens the notch.
    pub(super) fn widget_moods(&self, now: Instant) -> (bool, bool, bool) {
        let prayer = &self.pages.prayer;
        let near = self.prayer_live()
            && prayer.message.is_none()
            && !prayer.next.is_empty()
            && prayer.secs < SOON_SECS;
        let weather = self.pages.tabs.on(Tab::Weather) || self.visible_dock_widgets()[0];
        let rain = weather
            && self
                .weather
                .report
                .as_ref()
                .is_some_and(|report| is_rain(report.code));
        (
            near,
            self.pages.water_peek.is_some_and(|end| now < end),
            rain,
        )
    }

    /// The pointer came up on the dock: a pressed tile springs back, and the dock paints the frames for it.
    pub(super) fn release_widget_press(&mut self) {
        self.pages.widget_readings.release();
        for dock in &mut self.surfaces {
            dock.live |= dock.kind() == SurfaceKind::Dock;
        }
    }

    pub(super) fn press_widget(&mut self, action: dock_menu::WidgetAction) {
        use dock_menu::WidgetAction::*;
        let button = match action {
            WaterAdd | WaterRemove => {
                if action == WaterAdd {
                    self.water_drink();
                    let now = Instant::now();
                    let resting = self.surfaces.iter().any(|surface| {
                        surface.kind() == SurfaceKind::Notch
                            && surface.visible
                            && surface.collapsed(now)
                    });
                    if peek_wanted(self.water_today(), self.settings.water_cfg[0], resting) {
                        self.pages.water_peek = Some(now + motion::PEEK_TIME);
                    }
                } else {
                    self.store.water.1 = self.water_today().saturating_sub(1);
                    self.pending.mark(Instant::now());
                }
                self.sync_water();
                Button::Water
            }
            MonthToday => {
                self.pages.month = None;
                if let Some(popup) = &mut self.hover_popup {
                    popup.cancel_weeks();
                }
                Button::Calendar
            }
            MonthBack | MonthNext => {
                let today = prayer_os::local_now().ymd;
                let (year, month) = self.pages.month.unwrap_or((today.0 as u16, today.1 as u16));
                let next = (i32::from(year) * 12 + i32::from(month) - 1
                    + if action == MonthBack { -1 } else { 1 })
                .clamp(1601 * 12, 10_000 * 12 - 1);
                self.pages.month = Some(((next / 12) as u16, (next % 12 + 1) as u16));
                if self.widget_popup_is(Button::Calendar)
                    && let Some(popup) = &mut self.hover_popup
                {
                    popup.slide_weeks(if action == MonthBack { -1.0 } else { 1.0 });
                }
                Button::Calendar
            }
            TimerPause | TimerResume | TimerCancel | TimerExtend => {
                let now = Instant::now();
                if let Some(control) = match action {
                    TimerPause => Some(timer::Ctl::Pause),
                    TimerResume => Some(timer::Ctl::Resume),
                    TimerCancel => Some(timer::Ctl::Cancel),
                    _ => None,
                } {
                    self.timer_press(control, now);
                } else if self.timers.extend_soonest(now, timer::wall_now(), 300) {
                    self.timers
                        .write_to(&mut self.store, &mut self.pending, now);
                    self.request_notches(Repaint::Full, |_| true);
                }
                Button::Timer
            }
        };
        self.refresh_widget_popup(button);
    }
}

/// The Prayer tile turns Lamp, and the Prayer page's eyes turn to the adhan, this close to the next prayer.
pub(super) const SOON_SECS: u32 = 15 * 60;

/// The Prayer tile's reading: `Asr 12m` inside the hour, `Fajr 5:01` beyond it (never a long wait that clips).
fn prayer_text(name: &str, secs: u32, at: &str) -> String {
    if secs < 3600 {
        format!("{name} {}m", secs.div_ceil(60).max(1))
    } else {
        format!("{name} {at}")
    }
}

/// The goal-met peek is for eyes that show: a glass that meets the day's goal while a notch rests, not an open page.
fn peek_wanted(drank: u8, goal: u16, resting: bool) -> bool {
    resting && u16::from(drank) == goal
}

/// `part` of `whole` in thousandths, 1000 at most; 0 when there is no whole.
fn thousandths(part: impl Into<u64>, whole: impl Into<u64>) -> u16 {
    let whole = whole.into();
    if whole == 0 {
        return 0;
    }
    (part.into() * 1000 / whole).min(1000) as u16
}

/// After Maghrib until Fajr when the Prayer page has a sun (0 at Fajr to 1 at Isha: past the third stop, or not up
/// yet); else the weather's own word for it, so the moon needs no Prayer page.
fn is_night(sun: Option<f32>, weather: bool) -> bool {
    sun.map_or(weather, |sun| sun >= 0.75 || sun <= 0.0)
}

/// The Water tile's reading: the count stops at 99, so "99/30" is the widest, as wide as "30/30".
fn water_reading(drank: u8, goal: u16) -> String {
    format!("{}/{goal}", drank.min(99))
}

/// Whether the weather code is drizzle, rain or a storm (the mascot droops).
fn is_rain(code: u8) -> bool {
    matches!(
        Icon::from_wmo(code),
        Icon::Drizzle | Icon::Rain | Icon::Storm
    )
}

/// The Water card's line of voice, by how far along the day's glasses are.
fn water_line(drank: u8, goal: u16) -> &'static str {
    let drank = u16::from(drank);
    if drank >= goal {
        "Goal reached. Nice work today."
    } else if drank == 0 {
        "Start with a fresh glass."
    } else if drank + 1 == goal {
        "One more glass for today."
    } else if drank * 2 < goal {
        "Off to a calm start."
    } else {
        "Past halfway. Keep going."
    }
}

/// The Weather card's line, first match: rain coming within the hour (the minutes are known), rain in the picture,
/// heat at 35 degrees or more, cold at 10 or less; nothing otherwise. `celsius` is whole degrees Celsius.
fn weather_line(rain_soon: Option<String>, icon: Icon, celsius: i32) -> Option<String> {
    if let Some(soon) = rain_soon {
        return Some(format!("{soon}. Pack a coat."));
    }
    match icon {
        Icon::Drizzle | Icon::Rain | Icon::Storm => Some("Rain soon. Take an umbrella.".into()),
        _ if celsius >= 35 => Some("Hot out. Drink some water.".into()),
        _ if celsius <= 10 => Some("Cold out. Wear a layer.".into()),
        _ => None,
    }
}

/// The System card's caption by processor load; `Measuring.` until the first rate exists.
fn system_caption(cpu: Option<u32>) -> &'static str {
    match cpu {
        None => "Measuring.",
        Some(0..30) => "All calm",
        Some(30..80) => "Busy",
        Some(_) => "Working hard",
    }
}

/// How each of the five prayer rows reads: 0 passed, 1 next, 2 later. `current` is the latest prayer that began
/// (before Fajr it is still last night's Isha) and `sun` the day line's place, 0 before Fajr and 1 after Isha.
fn slot_states(current: usize, sun: f32) -> [u8; 5] {
    let next = (current + 1) % 5;
    std::array::from_fn(|index| match index {
        _ if index == next => 1,
        _ if next == 0 && sun < 1.0 => 2,
        _ if next == 0 || index < next => 0,
        _ => 2,
    })
}

/// The countdown the dock's Timer chip shows: a running one first, else a paused one (`Pages::timer_view`);
/// never the stopwatch or a finished timer, whose alert is the notch's.
fn timer_chip(pages: &Pages, timers: &Timers, now: Instant) -> Option<timer::View> {
    pages
        .timer_view(timers, now)
        .filter(|view| !view.watch && !view.done)
}

/// The chip popup's card: the mode (or `Paused`) over the ring with the time in it, then running `Pause` and
/// `Add 5 min` or paused `Resume` and `Cancel`, in the same kinds, so the open popup updates in place (`update_rows`).
fn timer_rows(view: &timer::View) -> [(Item, String); 4] {
    use dock_menu::WidgetAction::{TimerCancel, TimerExtend, TimerPause, TimerResume};
    let ring = thousandths(view.total.saturating_sub(view.left), view.total);
    let (caption, (second, third)) = if view.paused {
        ("Paused", ((TimerResume, "Resume"), (TimerCancel, "Cancel")))
    } else {
        (
            view.label.as_str(),
            ((TimerPause, "Pause"), (TimerExtend, "Add 5 min")),
        )
    };
    [
        (Item::Head, format!("Timer\t{caption}")),
        (Item::Ring(ring, view.paused), timer::clock(view.left)),
        (Item::Widget(second.0), second.1.into()),
        (Item::Widget(third.0), third.1.into()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prayer_tile_counts_minutes_inside_the_hour_and_names_the_time_beyond_it() {
        assert_eq!(prayer_text("Asr", 12 * 60, "15:31"), "Asr 12m");
        assert_eq!(prayer_text("Asr", 12 * 60 - 30, "15:31"), "Asr 12m");
        assert_eq!(prayer_text("Isha", 5, "19:40"), "Isha 1m");
        assert_eq!(prayer_text("Fajr", 3600, "5:01"), "Fajr 5:01");
        assert_eq!(prayer_text("Fajr", 9 * 3600, "5:01"), "Fajr 5:01");
    }

    #[test]
    fn the_water_tile_stops_counting_at_99() {
        assert_eq!(water_reading(7, 30), "7/30");
        assert_eq!(water_reading(100, 30), "99/30");
        assert_eq!(water_reading(255, 8), "99/8");
    }

    #[test]
    fn only_wet_weather_codes_droop_the_mascot() {
        assert!(is_rain(51) && is_rain(63) && is_rain(95));
        assert!(!is_rain(0) && !is_rain(3) && !is_rain(71));
    }

    #[test]
    fn the_glass_and_ring_fill_in_thousandths_and_never_overflow() {
        assert_eq!(thousandths(3u32, 8u32), 375);
        assert_eq!(thousandths(9u32, 8u32), 1000);
        assert_eq!(thousandths(0u32, 0u32), 0);
        assert_eq!(thousandths(450u64, 1500u64), 300);
    }

    #[test]
    fn the_water_card_talks_by_progress_in_seven_words_or_fewer() {
        let line = |drank| water_line(drank, 8);
        assert_eq!(line(0), "Start with a fresh glass.");
        assert_eq!(line(1), "Off to a calm start.");
        assert_eq!(line(3), "Off to a calm start.");
        assert_eq!(line(4), "Past halfway. Keep going.");
        assert_eq!(line(6), "Past halfway. Keep going.");
        assert_eq!(line(7), "One more glass for today.");
        assert_eq!(line(8), "Goal reached. Nice work today.");
        assert_eq!(line(11), "Goal reached. Nice work today.");
        // A goal of one has no calm start and no halfway.
        assert_eq!(water_line(0, 1), "Start with a fresh glass.");
        assert_eq!(water_line(1, 1), "Goal reached. Nice work today.");
        for drank in 0..=9 {
            assert!(water_line(drank, 8).split_whitespace().count() <= 7);
        }
    }

    #[test]
    fn the_weather_card_speaks_once_by_the_first_rule_that_matches() {
        let rain = || Some("Rain in 40 min".to_owned());
        assert_eq!(
            weather_line(rain(), Icon::Clear, 40).as_deref(),
            Some("Rain in 40 min. Pack a coat.")
        );
        assert_eq!(
            weather_line(None, Icon::Storm, 20).as_deref(),
            Some("Rain soon. Take an umbrella.")
        );
        assert_eq!(
            weather_line(None, Icon::Clear, 35).as_deref(),
            Some("Hot out. Drink some water.")
        );
        assert_eq!(
            weather_line(None, Icon::Cloud, 10).as_deref(),
            Some("Cold out. Wear a layer.")
        );
        assert_eq!(weather_line(None, Icon::PartlyCloudy, 29), None);
        assert_eq!(weather_line(None, Icon::Fog, 11), None);
        for line in [
            "Rain in 40 min. Pack a coat.",
            "Rain soon. Take an umbrella.",
            "Hot out. Drink some water.",
            "Cold out. Wear a layer.",
        ] {
            assert!(line.split_whitespace().count() <= 7 && !line.contains('!'));
        }
    }

    #[test]
    fn the_system_caption_follows_the_load() {
        assert_eq!(system_caption(None), "Measuring.");
        assert_eq!(system_caption(Some(0)), "All calm");
        assert_eq!(system_caption(Some(29)), "All calm");
        assert_eq!(system_caption(Some(30)), "Busy");
        assert_eq!(system_caption(Some(79)), "Busy");
        assert_eq!(system_caption(Some(80)), "Working hard");
        assert_eq!(system_caption(Some(100)), "Working hard");
    }

    #[test]
    fn the_prayer_rows_mark_passed_next_and_later() {
        // After Dhuhr (index 1): Fajr and Dhuhr passed, Asr next, the rest later.
        assert_eq!(slot_states(1, 0.4), [0, 0, 1, 2, 2]);
        // After Isha the day is over: everything passed, tomorrow's Fajr next.
        assert_eq!(slot_states(4, 1.0), [1, 0, 0, 0, 0]);
        // Before Fajr nothing has passed yet.
        assert_eq!(slot_states(4, 0.0), [1, 2, 2, 2, 2]);
        assert_eq!(slot_states(0, 0.1), [0, 1, 2, 2, 2]);
    }

    #[test]
    fn the_water_peek_needs_the_goal_met_and_a_resting_notch() {
        assert!(peek_wanted(8, 8, true));
        assert!(!peek_wanted(8, 8, false)); // no notch, or Today open
        assert!(!peek_wanted(7, 8, true));
    }

    #[test]
    fn the_moon_shows_from_maghrib_until_fajr() {
        assert!(!is_night(Some(0.5), true)); // between Dhuhr and Asr
        assert!(!is_night(Some(0.74), true));
        assert!(is_night(Some(0.75), false)); // Maghrib
        assert!(is_night(Some(1.0), false)); // after Isha
        assert!(is_night(Some(0.0), false)); // before Fajr
        // With Prayer off, the weather's report decides.
        assert!(is_night(None, true) && !is_night(None, false));
    }

    #[test]
    fn the_timer_chip_ticks_while_running_and_stays_paused_with_resume_and_cancel() {
        use dock_menu::WidgetAction::{TimerCancel, TimerExtend, TimerPause, TimerResume};
        let now = Instant::now();
        let mut pages = Pages::new(&Settings::default(), Tab::Timer);
        let mut timers = Timers::default();
        assert!(
            timer_chip(&pages, &timers, now).is_none(),
            "nothing to show"
        );
        pages.stopwatch.start(now);
        assert!(
            timer_chip(&pages, &timers, now).is_none(),
            "the stopwatch alone"
        );
        pages.stopwatch.reset();
        // A held plain timer keeps its chip, dimmed, with Resume and Cancel; it asks for no wake.
        pages.held = Some((754, 1500));
        let held = timer_chip(&pages, &timers, now).expect("paused chip");
        assert!(held.paused && timer::clock(held.left) == "12:34");
        let rows = timer_rows(&held);
        assert_eq!(rows[0].1, "Timer\tPaused");
        assert_eq!(
            (rows[1].0, rows[1].1.as_str()),
            (Item::Ring(497, true), "12:34")
        );
        assert_eq!(
            (rows[2].0, rows[3].0),
            (Item::Widget(TimerResume), Item::Widget(TimerCancel))
        );
        assert_eq!(timers.next_wake(true, now), None);
        // A running countdown wins over the held one and ticks on the next second boundary.
        assert!(timers.start(3723, timer::wall_now(), now));
        let running = timer_chip(&pages, &timers, now).expect("running chip");
        assert!(!running.paused && timer::clock(running.left) == "1:02:03");
        let rows = timer_rows(&running);
        assert_eq!(
            (rows[1].0, rows[2].0, rows[3].0),
            (
                Item::Ring(0, false),
                Item::Widget(TimerPause),
                Item::Widget(TimerExtend)
            )
        );
        assert_eq!(
            timers.next_wake(true, now),
            Some(now + Duration::from_secs(1))
        );
        assert_eq!(timer::clock(59), "0:59");
        assert_eq!(timer::clock(25 * 60), "25:00");
    }
}
