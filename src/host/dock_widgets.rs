use super::*;
use crate::{graphics::Under, weather::Icon, widgets};

/// The Hijri text kept for `key` (the day and the adjustment); `read` runs only when the key changes.
fn cached_hijri(
    cache: &mut Option<(crate::prayer::Ymd, i8, String)>,
    key: (crate::prayer::Ymd, i8),
    read: impl FnOnce() -> Option<String>,
) -> String {
    match cache {
        Some((day, adjust, text)) if (*day, *adjust) == key => text.clone(),
        _ => {
            let text = read().unwrap_or_default();
            *cache = Some((key.0, key.1, text.clone()));
            text
        }
    }
}

/// Whether a new song opens the notches by itself.
fn song_opens(first: bool, all_closed: bool, full_screen: bool) -> bool {
    !first && all_closed && !full_screen
}
impl Desktop {
    /// A new song while every notch is closed opens them for `PEEK_TIME`; the first song after start does not,
    /// and no song does over a full-screen app.
    pub(super) fn peek_song(&mut self) {
        let Some(title) = self
            .pages
            .track(&self.media)
            .filter(|track| track.playing)
            .map(|track| track.title.clone())
        else {
            return;
        };
        if self.peek_title.as_ref() == Some(&title) {
            return;
        }
        let first = self.peek_title.replace(title).is_none();
        let now = Instant::now();
        let closed = self
            .surfaces
            .iter()
            .filter(|s| s.kind() == SurfaceKind::Notch)
            .all(|s| s.collapsed(now));
        // The candidate also catches a game the shell has not confirmed, or one with "hide" off.
        let full = !self.fullscreen.is_empty() || native_window::fullscreen_candidate().is_some();
        if !song_opens(first, closed, full) {
            return;
        }
        self.open_notches();
        self.peek = Some(now + motion::PEEK_TIME);
    }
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
    /// plays if enabled. The notch opens at once (owner decision 2026-12-02); each finish still re-arms the
    /// mascot's wave for when the pill shows it. No toast: notification packaging is M6.
    pub(super) fn complete_timer(&mut self) {
        let timer_page = self.pages.tabs.on(Tab::Timer);
        if timer_page {
            // The open it causes shows the finished timer, whatever page was last used.
            self.pages.tabs.choice = Some(Tab::Timer);
        }
        if timer_page && let Some(eyes) = self.pages.eyes.as_mut() {
            eyes.rearm();
        }
        self.hold_timer_done();
        self.open_notches_in(Duration::ZERO);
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
        let mode = self.settings.widgets.cal_dates;
        let hijri = match mode {
            widgets::CalDates::Only => String::new(),
            // The Windows calendar formatter runs once per day (and per adjustment), not on every pass.
            _ => cached_hijri(
                &mut self.pages.practice.today_hijri,
                (date, self.settings.hijri_adjust),
                || prayer_os::hijri(date),
            ),
        };
        let mut today = crate::graphics::Today {
            drank: self.water_today(),
            goal: self.settings.water_cfg[0],
            day: date.2 as u8,
            weekday: weekday as u8,
            month: widgets::MONTHS[date.1 as usize - 1],
            hijri,
            meters: [
                system.counters.cpu.map(|cpu| cpu.min(100) as u8),
                percent(&system.memory),
                percent(&system.disk),
            ],
        };
        if matches!(
            mode,
            widgets::CalDates::Hijri | widgets::CalDates::HijriOnly
        ) && let Some((day, month, _)) = prayer_tab::hijri_fields(&today.hijri)
        {
            today.hijri = if mode == widgets::CalDates::HijriOnly {
                String::new()
            } else {
                format!(
                    "{} {} {}",
                    date.2,
                    &widgets::MONTHS[date.1 as usize - 1][..3],
                    date.0
                )
            };
            (today.day, today.month) = (day as u8, prayer_tab::MONTHS[month as usize - 1]);
        }
        if self.pages.today != today {
            self.pages.today = today;
            self.request_notches(Repaint::Full, |_| true);
        }
    }

    /// Which widget tiles show. Built (with the Timer chip) once per wake or message: `update`, the message loop,
    /// `settings_changed` and a finished timer clear the cache.
    pub(super) fn visible_dock_widgets(&self) -> [bool; 6] {
        self.dock_widget_state().0
    }

    /// The shown tiles and whether they are grouped: by the setting, or on its own once the app icons need
    /// scrolling with the tiles on the dock.
    pub(super) fn dock_widget_state(&self) -> ([bool; 6], bool) {
        if let Some(state) = self.shown_widgets.get() {
            return state;
        }
        let state = if self.settings.dock {
            let mut shown = self.settings.dock_buttons.widgets;
            let now = Instant::now();
            // The tile stays while its chip shrinks away.
            shown[5] &= timer_chip(&self.pages, &self.timers, now).is_some()
                || self.pages.widget_readings.chip_shown(now);
            let limit = self.settings.widget_limit;
            let order = self.settings.dock_buttons.order;
            let grouped = self.settings.dock_group
                || self.slots_overflow(dock_group::limit_widgets(shown, order, limit, false));
            (
                dock_group::limit_widgets(shown, order, limit, grouped),
                grouped,
            )
        } else {
            ([false; 6], false)
        };
        self.shown_widgets.set(Some(state));
        state
    }

    /// The tiles a shown dock really has room for (`fit_widgets`, as laid out): the only demand a tile makes of
    /// Weather and Prayer. One the settings ask for that no shown dock fits, or one on a hidden dock, asks for
    /// nothing. Pure arithmetic over the docks, so it is read where needed.
    pub(super) fn fitted_dock_widgets(&self) -> [bool; 6] {
        let (buttons, style) = (self.dock_buttons(), self.settings.dock_style);
        let mut fitted = [false; 6];
        for dock in self
            .surfaces
            .iter()
            .filter(|dock| dock.kind() == SurfaceKind::Dock && dock.visible)
        {
            if let Some(monitor) = self.monitors.iter().find(|m| m.device == dock.monitor) {
                let room = monitor.dock_room(style).width;
                let fits = buttons.fit_widgets(room, dock.dpi);
                let mut tiles = fits.widgets;
                if fits.group.is_some() {
                    // The group button always fits, and its tiles read as when they were on the dock.
                    tiles[..5].copy_from_slice(&self.visible_dock_widgets()[..5]);
                }
                fitted
                    .iter_mut()
                    .zip(tiles)
                    .for_each(|(on, fit)| *on |= fit);
            }
        }
        fitted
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
        if let Some(button) = self.popup_button()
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
        // Last-known data reads on the tile for six hours; the card keeps it with its age after that.
        let weather = (self.pages.weather.message.is_none()
            && !self.pages.weather.temp.is_empty()
            && self.weather.tile_reads(timer::wall_now()))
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
        let mut day = today.2 as u8;
        if shown[2] && self.settings.widgets.cal_dates == widgets::CalDates::HijriOnly {
            let text = cached_hijri(
                &mut self.pages.practice.today_hijri,
                (today, self.settings.hijri_adjust),
                || prayer_os::hijri(today),
            );
            if let Some((date, ..)) = prayer_tab::hijri_fields(&text) {
                day = date as u8;
            }
        }
        let calendar_day = day;
        let weekday = (prayer_tab::day_number(today) + 4).rem_euclid(7) as u8;
        let goal = self.settings.water_cfg[0];
        let drank = self.water_today();
        let figure = std::array::from_fn(|index| {
            if !shown[index] {
                return String::new();
            }
            match Button::WIDGETS[index] {
                Button::Weather | Button::Water | Button::Timer => text[index].clone(),
                // "5:15" of "5:15 AM": the dots under it say which prayer.
                Button::Prayer if text[index] != "--" => {
                    prayer_tab::split_half(&prayer.at).0.to_owned()
                }
                Button::Prayer => text[index].clone(),
                Button::Calendar => calendar_day.to_string(),
                _ => String::new(),
            }
        });
        let under = std::array::from_fn(|index| {
            let figure: &String = &figure[index];
            if figure.is_empty() || figure == "--" {
                return None;
            }
            match Button::WIDGETS[index] {
                Button::Weather => {
                    let (_, _, at) = self.pages.weather.span()?;
                    Some(Under::Track((at * 1000.0) as u16))
                }
                Button::Prayer => Some(Under::Dots {
                    count: 5,
                    done: 0,
                    now: prayer.chip.map(|chip| chip as u8),
                    water: false,
                }),
                Button::Calendar => Some(Under::Dots {
                    count: 7,
                    done: weekday,
                    now: Some(weekday),
                    water: false,
                }),
                Button::Water if goal <= 10 => Some(Under::Dots {
                    count: goal as u8,
                    done: drank,
                    now: None,
                    water: true,
                }),
                Button::Water => Some(Under::Track(thousandths(u32::from(drank), u32::from(goal)))),
                Button::Timer => chip
                    .as_ref()
                    .map(|view| Under::Track((view.elapsed() * 1000.0) as u16)),
                _ => None,
            }
        });
        let reads = crate::graphics::Readings {
            text,
            figure,
            under,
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
            drank: self.water_today(),
            timer: chip.as_ref().map_or(0, |view| {
                thousandths(view.total.saturating_sub(view.left), view.total)
            }),
            day,
            prayer_soon: has_prayer && prayer.secs < SOON_SECS,
            ..Default::default()
        };
        let repaint = self.pages.widget_readings.replace(reads);
        let moving = self.pages.widget_readings.running(Instant::now());
        if repaint && self.power.extra().mark() == power::Mark::Glass {
            self.request_notches(Repaint::Full, |_| true); // the notice's glass follows the count
        }
        if changed {
            self.relayout_docks()?;
        } else if wider {
            self.retile_docks()?;
        }
        // A moving tile width needs a frame of its own to lay out the next width.
        if repaint {
            self.group_strip
                .iter_mut()
                .for_each(crate::dock_strip::Strip::touch);
            self.refresh_group_card();
        }
        if repaint || moving {
            for dock in self
                .surfaces
                .iter_mut()
                .filter(|surface| surface.kind() == SurfaceKind::Dock)
            {
                dock.live = true;
            }
        }
        if let Some(button) = self.popup_button()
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
        let first = self.dock_first;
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
            dock.dock_buttons = buttons.scrolled(first, bounds.width, dock.dpi, slots);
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

    pub(super) fn widget_popup_is(&self, button: Button) -> bool {
        self.popup_button() == Some(button)
    }

    pub(super) fn show_widget_popup(&mut self, hwnd: HWND, button: Button) {
        if button == Button::Timer
            && timer_chip(&self.pages, &self.timers, Instant::now()).is_none()
        {
            return; // a tile that is leaving opens nothing
        }
        self.pages.month = None;
        self.pages.day = None;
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
        let hit = Hit::Button(button);
        let Some((buttons, own, dpi, work)) = self.dock_at(hwnd).and_then(|dock| {
            let own = (dock.bounds, dock.center_x(hit));
            self.monitors
                .iter()
                .find(|monitor| monitor.device == dock.monitor)
                .map(|monitor| (dock.dock_buttons, own, monitor.dpi, monitor.work))
        }) else {
            return;
        };
        // A grouped tile's card hangs over the open strip, or the Group button.
        let anchor = self.group_anchor(hwnd, button);
        if !buttons.on(button) && anchor.is_none() {
            return;
        }
        let (dock_bounds, x) = anchor.unwrap_or(own);
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            identity: Identity::Unavailable(0),
            windows: Vec::new(),
            items,
            dock_bounds,
            work,
            dpi,
            app: String::new(),
            titles,
            icons: Vec::new(),
            x,
            below: None,
            return_to: None,
        };
        if let Ok(mut popup) = dock_menu::Menu::open_hover(&self.graphics, self.palette, spec) {
            popup.hover_hit = Some(if anchor.is_some() {
                Hit::Button(Button::Group)
            } else {
                hit
            });
            popup.grouped = anchor.map(|_| button);
            self.hover_popup = Some(popup);
        }
    }

    /// The countdown the Timer card shows (always the soonest, or the paused one when none runs) finished, was
    /// cancelled or was skipped: the card ends for good and its controls go inert, even when a queued countdown or
    /// the next Pomodoro phase takes its place. Callers only name an ending of that displayed countdown.
    pub(super) fn end_timer_card(&mut self) {
        if self.widget_popup_is(Button::Timer)
            && let Some(popup) = &mut self.hover_popup
        {
            popup.end();
        }
    }

    pub(super) fn refresh_widget_popup(&mut self, button: Button) {
        if !self.widget_popup_is(button) {
            return;
        }
        let (items, titles) = self.widget_rows(button);
        let Some(popup) = &mut self.hover_popup else {
            return;
        };
        if popup.ended() {
            return; // already easing out for good; a later timer opens a card of its own
        }
        if items.is_empty() {
            // Its subject is gone (a timer cancelled or finished): the card eases closed for good, never a bare
            // row, and the pointer resting on its tile does not bring it back (`refresh_hover_popup`).
            popup.end();
        } else {
            let _ = popup.update_rows(items, titles);
        }
    }

    /// The Water card's "Next at 3:30 pm": the one water deadline in local time, only while reminders are on and
    /// the goal is not met; blank otherwise.
    fn water_next(&self, done: bool) -> String {
        let due = self.water_due.filter(|_| self.settings.water && !done);
        due.map_or_else(String::new, |due| {
            let wait = due.saturating_duration_since(Instant::now()).as_secs() as i32;
            format!(
                "Next at {}",
                prayer_os::clock_label(prayer_os::local_now().secs + wait)
            )
        })
    }

    fn calendar_month(&self, today: i64) -> widgets::CalendarMonth {
        widgets::CalendarMonth::at(
            self.pages.month.unwrap_or(today),
            self.settings.widgets.cal_dates,
        )
    }

    fn widget_rows(&self, button: Button) -> (Vec<Item>, Vec<String>) {
        let mut rows = Vec::new();
        match button {
            Button::Weather => {
                let label: &dyn Fn(u8) -> String = &weather_os::hour_label;
                rows = super::weather_feed::weather_card(
                    &self.weather,
                    &self.pages.weather,
                    (timer::wall_now(), Instant::now()),
                    prayer_os::local_now(),
                    self.settings.units.fahrenheit(&self.region),
                    label,
                );
            }
            Button::Prayer => rows = super::weather_feed::prayer_card(&self.pages.prayer),
            Button::Calendar => {
                let local = prayer_os::local_now();
                let today = local.ymd;
                let today_number = prayer_tab::day_number(today);
                let shown = self.calendar_month(today_number);
                let sunday = self.settings.widgets.week_sunday;
                let numbers = self.settings.widgets.week_numbers;
                let selection = self.pages.day;
                let mode = shown.mode;
                let two = if matches!(
                    mode,
                    widgets::CalDates::Gregorian | widgets::CalDates::Hijri
                ) {
                    dock_menu::TWO_DATES
                } else {
                    0
                };
                rows.push((
                    Item::Month(!shown.contains(today_number) || selection.is_some()),
                    shown.title(),
                ));
                rows.push((
                    Item::CalendarWeek(None, 0, two),
                    format!(
                        "{}{}",
                        if numbers { "\t" } else { "" },
                        if sunday {
                            "Su\tMo\tTu\tWe\tTh\tFr\tSa"
                        } else {
                            "Mo\tTu\tWe\tTh\tFr\tSa\tSu"
                        }
                    ),
                ));
                let grid = shown.grid(sunday);
                let lead = grid.iter().position(|&(_, inside)| inside).unwrap_or(0) as i64;
                let first = shown.first - lead;
                for (index, week) in grid.chunks_exact(7).enumerate() {
                    let start = first + 7 * index as i64;
                    let current = u8::try_from(today_number - start)
                        .ok()
                        .filter(|&index| index < 7 && week[index as usize].1);
                    let (ends, band) = week_masks(selection, start, week);
                    let mut text = week
                        .iter()
                        .enumerate()
                        .map(|(column, &(day, inside))| {
                            if two != 0 {
                                widgets::dual_cell(
                                    mode,
                                    (day, inside),
                                    widgets::hijri_of(start + column as i64),
                                )
                            } else if inside {
                                day.to_string()
                            } else {
                                String::new()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\t");
                    if numbers {
                        // The row's Thursday: column 3 from Monday, 4 from Sunday.
                        let thursday = start + if sunday { 4 } else { 3 };
                        text.insert_str(0, &format!("{}\t", widgets::iso_week(thursday)));
                    }
                    rows.push((Item::CalendarWeek(current, ends, band | two), text));
                }
                if let Some(selection) = selection {
                    let start = rows.len();
                    let mut waiting = self.pages.reminders.waiting().to_vec();
                    for (expiry, _) in &mut waiting {
                        *expiry = prayer_os::read_at(*expiry, local.offset_min);
                    }
                    rows.extend(day_rows(
                        selection,
                        (today_number, today.0),
                        &waiting,
                        local.offset_min,
                        &|secs| prayer_os::time_label(secs),
                    ));
                    // The picked day's forecast sits under its head: it is about the whole day.
                    rows.splice(start + 1..start + 1, self.calendar_forecast(selection));
                    if mode != widgets::CalDates::Only
                        && let (Some(caption), Some((_, head))) = (
                            widgets::hijri_range(selection.0, selection.1),
                            rows.get_mut(start),
                        )
                    {
                        let split = head.find('\t').unwrap_or(head.len());
                        if mode == widgets::CalDates::HijriOnly {
                            head.replace_range(..split, &caption);
                        } else {
                            head.truncate(split);
                            head.push('\t');
                            head.push_str(&caption);
                        }
                    }
                }
                rows.push((
                    Item::Widget(dock_menu::WidgetAction::CalendarDates),
                    mode.switch_label().to_owned(),
                ));
            }
            Button::Water => {
                let (drank, goal) = (self.water_today(), self.settings.water_cfg[0]);
                let done = u16::from(drank) >= goal;
                rows.push((
                    Item::Head,
                    format!("Water\t{} ml", self.settings.water_cfg[1]),
                ));
                rows.push((
                    Item::Glass(drank, goal.min(255) as u8),
                    self.water_next(done),
                ));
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
                rows.extend(
                    timer_chip(&self.pages, &self.timers, Instant::now())
                        .iter()
                        .flat_map(timer_rows),
                );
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
        rows.into_iter().unzip()
    }

    /// The cached Prayer page is rebuilt only while something shows it (`refresh_prayer`), so it is read only then:
    /// otherwise it is frozen at the last look.
    fn prayer_live(&self) -> bool {
        matches!(self.page(), Tab::Prayer | Tab::Media) || self.fitted_dock_widgets()[1]
    }

    /// The next prayer is under 15 minutes away, whatever page shows: the mascot looks up. It never opens the notch.
    pub(super) fn prayer_near(&self) -> bool {
        let prayer = &self.pages.prayer;
        self.prayer_live()
            && prayer.message.is_none()
            && !prayer.next.is_empty()
            && prayer.secs < SOON_SECS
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
            SetCity => return self.open_ask(crate::ask_box::Ask::City),
            PrayerLog => return self.open_prayer_log(crate::tracking::Zoom::Week, true),
            FastTick => {
                self.toggle_fast();
                Button::Prayer
            }
            WaterAdd | WaterRemove | WaterSet(_) => {
                let before = self.water_today();
                self.water_set(match action {
                    WaterSet(glasses) => glasses,
                    WaterRemove => before.saturating_sub(1),
                    _ => before.saturating_add(1),
                });
                if self.water_today() > before {
                    let now = Instant::now();
                    let resting = self.surfaces.iter().any(|surface| {
                        surface.kind() == SurfaceKind::Notch
                            && surface.visible
                            && surface.collapsed(now)
                    });
                    if peek_wanted(self.water_today(), self.settings.water_cfg[0], resting)
                        && let Some(eyes) = &mut self.pages.eyes
                    {
                        eyes.wink(now);
                    }
                }
                Button::Water
            }
            CalendarDates => {
                let today = prayer_tab::day_number(prayer_os::local_now().ymd);
                let shown = self.calendar_month(today);
                if let Some((day, _)) = self.pages.day
                    && shown.contains(day)
                {
                    self.pages.month = Some(day);
                }
                let mode = self.settings.widgets.cal_dates.next();
                self.preferences.changed();
                self.settings.widgets.cal_dates = mode;
                self.store.settings.widgets.cal_dates = mode;
                self.pending.mark(Instant::now());
                if let Some(window) = &mut self.settings_window {
                    window.set_calendar_dates(mode);
                }
                if let Some(popup) = &mut self.hover_popup {
                    popup.cancel_weeks();
                }
                Button::Calendar
            }
            Day(date) => {
                let today = prayer_tab::day_number(prayer_os::local_now().ymd);
                let shown = self.calendar_month(today);
                let clicked = shown.first + i64::from(date) - 1;
                self.pages.day = pick_day(self.pages.day, clicked);
                Button::Calendar
            }
            RemindDay => {
                let today = prayer_tab::day_number(prayer_os::local_now().ymd);
                let Some((day, None)) = self.pages.day else {
                    return;
                };
                if day < today {
                    return; // a past day offers no button
                }
                return self.open_ask(crate::ask_box::Ask::Remind(Some(day)));
            }
            MonthToday => {
                self.pages.month = None;
                self.pages.day = None;
                if let Some(popup) = &mut self.hover_popup {
                    popup.cancel_weeks();
                }
                Button::Calendar
            }
            MonthBack | MonthNext => {
                let today = prayer_tab::day_number(prayer_os::local_now().ymd);
                let shown = self.calendar_month(today);
                let next = if action == MonthBack {
                    shown.first - 1
                } else {
                    shown.first + i64::from(shown.days)
                };
                if !(1601..=9999).contains(&widgets::civil(next).0) {
                    return;
                }
                self.pages.month = Some(next);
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
                    self.write_timers(now);
                    self.request_notches(Repaint::Full, |_| true);
                }
                Button::Timer
            }
        };
        self.refresh_widget_popup(button);
    }
}

/// The Calendar's click rules: a first click picks a day, the same day again clears it, another day makes a
/// range (earlier day first), and a click on a range starts over on that day.
fn pick_day(selection: Option<(i64, Option<i64>)>, clicked: i64) -> Option<(i64, Option<i64>)> {
    match selection {
        Some((day, None)) if day == clicked => None,
        Some((day, None)) => Some((day.min(clicked), Some(day.max(clicked)))),
        _ => Some((clicked, None)),
    }
}

/// A Calendar week row's rings and band (bit n for day column n) for `selection`; `start` is the day number of
/// the row's first cell. Only this month's cells get bits; the band covers a range's days, both ends included.
fn week_masks(selection: Option<(i64, Option<i64>)>, start: i64, week: &[(u16, bool)]) -> (u8, u8) {
    let Some((low, high)) = selection else {
        return (0, 0);
    };
    let mut marks = (0, 0);
    for (column, _) in week.iter().enumerate().filter(|(_, cell)| cell.1) {
        let day = start + column as i64;
        if day == low || Some(day) == high {
            marks.0 |= 1 << column;
        }
        if high.is_some_and(|high| (low..=high).contains(&day)) {
            marks.1 |= 1 << column;
        }
    }
    marks
}

/// The Calendar's lines under the grid for `selection`: how far the day is, or the days a range spans, and for a
/// day from today on its waiting reminders and the Remind me button. `today` is its day number and year;
/// `offset_min` the UTC offset that puts a reminder (`prayer_os::read_at`) on its local day; `clock` writes a time of day.
fn day_rows(
    selection: (i64, Option<i64>),
    (today, year): (i64, i32),
    waiting: &[(u64, String)],
    offset_min: i32,
    clock: &dyn Fn(i32) -> String,
) -> Vec<(Item, String)> {
    let (day, end) = selection;
    if let Some(end) = end {
        let between = end - day;
        return vec![(
            Item::Head,
            format!(
                "{} to {}\t{between} day{}",
                widgets::date_label(day, false, widgets::civil(end).0),
                widgets::date_label(end, false, year),
                if between == 1 { "" } else { "s" }
            ),
        )];
    }
    let ahead = day - today;
    let caption = match ahead {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        -1 => "Yesterday".to_owned(),
        ahead if ahead > 0 => format!("In {ahead} days"),
        ago => format!("{} days ago", -ago),
    };
    let mut rows = vec![(
        Item::Head,
        format!("{}\t{caption}", widgets::date_label(day, true, year)),
    )];
    if ahead < 0 {
        return rows;
    }
    let local = |expiry: u64| expiry as i64 + 60 * i64::from(offset_min);
    let on_day: Vec<_> = waiting
        .iter()
        .filter(|(expiry, _)| local(*expiry).div_euclid(86_400) == day)
        .take(remind::MAX)
        .collect();
    rows.extend(on_day.iter().map(|(expiry, label)| {
        (
            Item::Pair,
            format!(
                "{}\t{}",
                remind::shown(label),
                clock(local(*expiry).rem_euclid(86_400) as i32)
            ),
        )
    }));
    if on_day.is_empty() {
        rows.push((Item::Note, "No reminders yet".to_owned()));
    }
    if waiting.len() >= remind::MAX {
        rows.push((Item::Note, "Reminders are full".to_owned()));
    } else {
        rows.push((
            Item::Widget(dock_menu::WidgetAction::RemindDay),
            "Remind me".to_owned(),
        ));
    }
    rows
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

/// The wink for the day's goal is for eyes that show: a glass that meets the day's goal while a notch rests, not an open page.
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
/// rain from a later hour the card shows (`weather::rain_from`), heat at 35 degrees or more, cold at 10 or less;
/// nothing otherwise. `celsius` is whole degrees Celsius.
pub(super) fn weather_line(
    rain_soon: Option<String>,
    rain_from: Option<String>,
    icon: Icon,
    celsius: i32,
) -> Option<String> {
    if let Some(soon) = rain_soon {
        return Some(format!("{soon}. Pack a coat."));
    }
    match (icon, rain_from) {
        (Icon::Drizzle | Icon::Rain | Icon::Storm, _) => {
            Some("Rain soon. Take an umbrella.".into())
        }
        (_, Some(from)) => Some(format!("{from}. Take an umbrella.")),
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
pub(super) fn slot_states(current: usize, sun: f32) -> [u8; 5] {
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
    use prayer_tab::day_number;

    #[test]
    fn the_today_hijri_is_read_once_per_day_and_adjustment() {
        let mut cache = None;
        let mut reads = 0;
        let mut ask = |key, text: &str| {
            cached_hijri(&mut cache, key, || {
                reads += 1;
                Some(text.to_owned())
            })
        };
        let day = (2026, 12, 10);
        assert_eq!(ask((day, 0), "a"), "a");
        assert_eq!(ask((day, 0), "b"), "a", "same key: no second read");
        assert_eq!(ask((day, 1), "c"), "c", "a new adjustment reads again");
        assert_eq!(ask(((2026, 12, 11), 1), "d"), "d", "a new day reads again");
        assert_eq!(reads, 3);
    }

    #[test]
    fn calendar_clicks_pick_a_day_clear_it_or_make_a_range() {
        assert_eq!(pick_day(None, 10), Some((10, None)));
        assert_eq!(
            pick_day(Some((10, None)), 10),
            None,
            "the same day clears it"
        );
        assert_eq!(pick_day(Some((10, None)), 16), Some((10, Some(16))));
        assert_eq!(
            pick_day(Some((16, None)), 10),
            Some((10, Some(16))),
            "either order"
        );
        assert_eq!(
            pick_day(Some((10, Some(16))), 12),
            Some((12, None)),
            "a third click restarts"
        );
    }

    #[test]
    fn a_range_marks_only_this_months_cells_across_weeks() {
        // December 2026 from Monday: the first row is 30 Nov (blank) then 1 to 6 Dec.
        let grid = widgets::month_grid(2026, 12, false);
        let first = day_number((2026, 12, 1)) - 1;
        let range = Some((day_number((2026, 11, 28)), Some(day_number((2026, 12, 3)))));
        // 30 Nov is blank: no bits; 1 to 3 Dec are banded and 3 Dec is ringed (28 Nov is in another month).
        assert_eq!(week_masks(range, first, &grid[..7]), (0b1000, 0b1110));
        let range = Some((day_number((2026, 12, 3)), Some(day_number((2026, 12, 9)))));
        assert_eq!(week_masks(range, first, &grid[..7]), (0b1000, 0b111_1000));
        assert_eq!(week_masks(range, first + 7, &grid[7..14]), (0b100, 0b111));
        // 31 Dec to 2 Jan: the row's January cells are blank.
        let range = Some((day_number((2026, 12, 31)), Some(day_number((2027, 1, 2)))));
        assert_eq!(
            week_masks(range, first + 28, &grid[28..35]),
            (0b1000, 0b1000)
        );
        // Today alone: a ring, no band.
        let today = Some((day_number((2026, 12, 6)), None));
        assert_eq!(week_masks(today, first, &grid[..7]), (0b100_0000, 0));
        assert_eq!(week_masks(None, first, &grid[..7]), (0, 0));
    }

    #[test]
    fn the_summary_line_says_how_far_or_how_long() {
        let today = day_number((2026, 12, 6));
        let head = |selection| {
            day_rows(selection, (today, 2026), &[], 0, &|_| String::new())[0]
                .1
                .clone()
        };
        assert_eq!(head((today, None)), "Sun 6 Dec\tToday");
        assert_eq!(head((today + 1, None)), "Mon 7 Dec\tTomorrow");
        assert_eq!(head((today - 1, None)), "Sat 5 Dec\tYesterday");
        assert_eq!(head((today + 12, None)), "Fri 18 Dec\tIn 12 days");
        assert_eq!(head((today - 8, None)), "Sat 28 Nov\t8 days ago");
        assert_eq!(
            head((today - 3, Some(today + 10))),
            "3 Dec to 16 Dec\t13 days"
        );
        assert_eq!(head((today, Some(today + 1))), "6 Dec to 7 Dec\t1 day");
        // A past day and a range say only that; a day ahead lists its reminders and the button.
        assert_eq!(
            day_rows((today - 1, None), (today, 2026), &[], 0, &|_| String::new()).len(),
            1
        );
        assert_eq!(
            day_rows((today, Some(today + 2)), (today, 2026), &[], 0, &|_| {
                String::new()
            })
            .len(),
            1
        );
        let empty: Vec<Item> = day_rows((today, None), (today, 2026), &[], 0, &|_| String::new())
            .into_iter()
            .map(|row| row.0)
            .collect();
        assert_eq!(
            empty,
            [
                Item::Head,
                Item::Note,
                Item::Widget(dock_menu::WidgetAction::RemindDay)
            ]
        );
    }

    #[test]
    fn a_reminder_sits_on_its_local_day() {
        let day = day_number((2026, 12, 18));
        let midnight = (day * 86_400) as u64 - 2 * 3600; // 18 Dec 00:00 at UTC+2, in UTC
        let waiting = [
            (midnight - 60, "late".to_owned()),     // 17 Dec 23:59
            (midnight + 60, "early".to_owned()),    // 18 Dec 00:01
            (midnight + 86_340, "last".to_owned()), // 18 Dec 23:59
            (midnight + 86_460, "next".to_owned()), // 19 Dec 00:01
        ];
        let clock = |secs: i32| format!("{}:{:02}", secs / 3600, secs / 60 % 60);
        let rows = day_rows((day, None), (day - 12, 2026), &waiting, 120, &clock);
        let lines: Vec<&str> = rows.iter().map(|row| row.1.as_str()).collect();
        assert_eq!(lines[1..3], ["Early\t0:01", "Last\t23:59"]);
        assert_eq!(
            rows.last().unwrap().0,
            Item::Widget(dock_menu::WidgetAction::RemindDay)
        );
        let full = vec![(midnight - 60, String::new()); remind::MAX];
        let rows = day_rows((day, None), (day - 12, 2026), &full, 120, &clock);
        let notes: Vec<&str> = rows[1..].iter().map(|row| row.1.as_str()).collect();
        assert_eq!(notes, ["No reminders yet", "Reminders are full"]);
    }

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
        let from = || Some("Rain from 4 pm".to_owned());
        assert_eq!(
            weather_line(rain(), from(), Icon::Clear, 40).as_deref(),
            Some("Rain in 40 min. Pack a coat.")
        );
        assert_eq!(
            weather_line(None, from(), Icon::Storm, 20).as_deref(),
            Some("Rain soon. Take an umbrella.")
        );
        assert_eq!(
            weather_line(None, from(), Icon::Clear, 35).as_deref(),
            Some("Rain from 4 pm. Take an umbrella.")
        );
        assert_eq!(
            weather_line(None, None, Icon::Clear, 35).as_deref(),
            Some("Hot out. Drink some water.")
        );
        assert_eq!(
            weather_line(None, None, Icon::Cloud, 10).as_deref(),
            Some("Cold out. Wear a layer.")
        );
        assert_eq!(weather_line(None, None, Icon::PartlyCloudy, 29), None);
        assert_eq!(weather_line(None, None, Icon::Fog, 11), None);
        for line in [
            "Rain in 40 min. Pack a coat.",
            "Rain soon. Take an umbrella.",
            "Rain from 12 pm. Take an umbrella.",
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

#[cfg(test)]
mod song_tests {
    use super::song_opens;

    #[test]
    fn a_new_song_never_opens_over_a_full_screen_app() {
        assert!(song_opens(false, true, false));
        assert!(!song_opens(false, true, true));
        assert!(!song_opens(true, true, false) && !song_opens(false, false, false));
    }
}
