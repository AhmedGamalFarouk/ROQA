//! The notice row: prayer, water, agent, progress, reminder, key and notification pills, and Snooze, with the
//! `refresh_*` passes that produce them. One `impl Desktop` block; the methods are `pub(super)` so the host reaches them.

use super::*;

/// A notification over this many characters stays `NOTIFICATION_READ`, long enough to read.
const NOTIFICATION_LONG: usize = 40;
const NOTIFICATION_READ: Duration = Duration::from_secs(7);

impl Desktop {
    /// A reminder is due: the sound plays unless Reminder sounds is off. The notch expands with the prayer's name; on a monitor a
    /// full-screen app covers it appears over the app (topmost, never activated) and hides again once retracted.
    fn fire_prayer(&mut self, event: prayer_tab::Event, now: Instant) {
        let friday = prayer_tab::friday(prayer_os::local_now().ymd);
        let text = prayer_tab::notice(event, friday);
        // The extras (Friday, Sunnah) are plain, silent notices that queue behind whatever shows.
        if event.kind.quiet() {
            self.fire_quiet(event, text, now);
            return;
        }
        if self.settings.reminder_plays() {
            let sound = prayer_tab::sound_for(
                event,
                &self.settings.iftar_sound,
                &self.settings.prayer_sounds,
                &self.settings.prayer_sound,
            )
            .to_owned();
            self.play_sound(&sound, now);
        }
        // The mascot is quiet for the adhan itself: its notice, or its sound when that is longer.
        self.prayer.quiet_until = (event.lead == 0 && event.kind != prayer_tab::Kind::Suhoor)
            .then(|| (now + PRAYER_NOTICE).max(self.prayer.sound_end.unwrap_or(now)));
        // Pausing is one request at the prayer time (not the heads-up), never undone; nothing happens when
        // nothing plays or the Media tab is off (no session is read then).
        let playing = self
            .pages
            .track(&self.media)
            .is_some_and(|track| track.playing);
        if prayer_tab::pauses_media(self.settings.prayer_pause, event, playing) {
            self.media.command(crate::media::PLAY_PAUSE);
        }
        self.prayer.adhan_until = Some(now + PRAYER_NOTICE);
        // A prayer takes the row from a plain notice or a screenshot pill, which return after it.
        let admitted = self.power.announce_prayer(text, now, PRAYER_NOTICE);
        if admitted {
            self.present_notice();
        }
    }
    /// Expands every notch with `text` for `PRAYER_NOTICE`; on a monitor a full-screen app covers it appears
    /// over the app (topmost, never activated) and hides again once retracted.
    pub(super) fn show_notice(&mut self, text: String, now: Instant) {
        self.show_notice_with(text, now, power::Extra::Peek(power::Mark::Notice));
    }
    /// `show_notice`, with another extra (a mark, or a button) on its row.
    pub(super) fn show_notice_with(&mut self, text: String, now: Instant, extra: power::Extra) {
        if self.power.announce(text, now, PRAYER_NOTICE, extra) {
            self.present_notice();
        }
    }
    /// Shows a hidden notch for a prayer or a plain notice, over a full-screen app too; the overlay stays while the
    /// row shows (`animate`).
    fn reveal_over_apps(&mut self) {
        for surface in &mut self.surfaces {
            if surface.kind() == SurfaceKind::Notch && !surface.visible {
                // Painted before it shows, as when a full-screen app ends.
                let shown = surface.paint_notch(
                    &self.clock,
                    &self.media,
                    &self.audio,
                    &self.timers,
                    &self.power,
                    &self.shelf,
                    &self.pages,
                );
                if shown.is_ok() {
                    surface.set_visible(true);
                    surface.overlay = true;
                }
            }
        }
    }
    /// Said once at start when the settings could not be read (this run keeps no change), a damaged file was set
    /// aside and started fresh, ROQA came back from a crash, or this is a new version. Then the question about
    /// starting with Windows, when it is time for it.
    pub(super) fn startup_notice(&mut self) {
        if let Some(words) = self.preferences.damaged.take() {
            self.show_notice(words.into(), Instant::now());
        }
        if self.store_path.is_none() {
            self.show_notice(
                "Couldn't read settings. Changes won't save.".into(),
                Instant::now(),
            );
        }
        let start = std::env::args().nth(1);
        match start.as_deref() {
            Some(crate::crash::RETURNED) => {
                self.show_offer(crate::crash::NOTICE.into(), power::Offer::Crashed);
            }
            Some(crate::update::UPDATED) => self.show_offer(
                concat!("ROQA was updated\nVersion ", env!("CARGO_PKG_VERSION")).into(),
                power::Offer::Updated,
            ),
            _ => {}
        }
        self.ask_startup(start.is_none());
        // The PC may have crossed a border while ROQA was closed.
        self.check_place_clock(Instant::now());
    }
    /// A command's failure that is not a lost graphics device (that one schedules a rebuild) is logged and the host goes on.
    pub(super) fn recover(&mut self, result: Result<()>, what: &str) {
        if let Err(error) = self.survive(result, ()) {
            eprintln!("{what}: {error}");
        }
    }
    /// Device arrivals, the identities their drives were read with, and drive removals since the last pass.
    pub(super) fn device_wakes(&mut self) {
        let bits = native_window::device_read();
        if bits != 0 {
            self.show_device(bits);
        }
        for volume in crate::system_os::arrived() {
            self.drive_identified(volume);
        }
        for line in crate::device_battery::arrivals() {
            self.show_headphones(line);
        }
        for line in crate::device_battery::lows() {
            self.pill_with(
                Some(line),
                DEVICE_NOTICE,
                power::Extra::Peek(power::Mark::Battery),
            );
        }
        if let Some((folder, first, count)) = crate::downloads::saved() {
            self.show_saved(folder, &first, count);
            self.follow_downloads();
        }
        // A folder that is gone was moved, or is watched again after the next settings change or resume.
        if self
            .downloads
            .take_if(|watch| watch.dead())
            .is_some_and(|watch| {
                crate::places::downloads().is_some_and(|folder| watch.moved(&folder))
            })
        {
            self.downloads = Self::watch_downloads();
        }
        // A removed drive's Eject is stale: its letter may soon name another drive.
        let gone = native_window::removed_read();
        self.arrival_wait.retain(|volume| {
            let lost = drive_gone(volume.letter, gone);
            if lost {
                self.power.forget(power::Extra::Eject(volume.letter));
            }
            !lost
        });
        if let Some(volume) = self
            .arrival
            .take_if(|volume| drive_gone(volume.letter, gone))
            && self.power.eject() == Some(volume.letter)
            && self.power.clear()
        {
            if self.promote_notice(Instant::now()) {
                self.present_notice();
            } else {
                if !self.shelf.shots.showing() {
                    self.close_retired_notice(power::Extra::Eject(volume.letter));
                }
                self.request_notches(Repaint::Full, |_| true);
            }
        }
    }
    /// A drive, camera or speaker connected (`native_window::device_read` bits): a short peek, unlike a prayer alert it
    /// does not show over a full-screen app. A drive's notice waits for its identity, read on a worker.
    fn show_device(&mut self, bits: u32) {
        let drive = bits & native_window::DRIVE_BIT != 0;
        let camera = bits & native_window::CAMERA_BIT != 0;
        if drive
            && native_window::drive_read().is_some_and(crate::system_os::identify_in_background)
        {
            return;
        }
        // A headset's speaker interface comes with its own named line (`show_headphones`).
        if !drive && !camera && crate::device_battery::recent() {
            return;
        }
        let text = if drive {
            "Drive connected."
        } else if camera {
            "Camera connected."
        } else {
            "Speaker connected."
        };
        // The drive's own line, which may carry Eject, still opens the panel; the others peek.
        let mark = match (drive, camera) {
            (true, _) => power::Mark::Drive,
            (_, true) => power::Mark::None,
            _ => power::Mark::Speaker,
        };
        self.pill_with(Some(text.into()), DEVICE_NOTICE, power::Extra::Peek(mark));
    }
    /// A headset or headphones connected (`device_battery.rs`): its name, and its battery when it reported one. The
    /// generic speaker line that may already be showing for the same arrival gives way to it.
    pub(super) fn show_headphones(&mut self, text: String) {
        if self.power.text() == Some("Speaker connected.") {
            self.power.clear_plain();
        }
        if self.power.announce(
            text,
            Instant::now(),
            DEVICE_NOTICE,
            power::Extra::Peek(power::Mark::Speaker),
        ) {
            self.present_notice();
        }
    }
    /// The Downloads folder watch, when the switch is on and Windows knows the folder.
    pub(super) fn watch_downloads() -> Option<crate::downloads::Watch> {
        // SAFETY: a scalar thread id query.
        let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        Some(crate::downloads::Watch::start(
            crate::places::downloads()?,
            host,
        ))
    }
    /// Watches the Downloads folder where it is now, when it moved or its watch ended.
    pub(super) fn follow_downloads(&mut self) {
        if self.settings.download_pill
            && crate::places::downloads().is_some_and(|folder| {
                self.downloads
                    .as_ref()
                    .is_none_or(|watch| watch.moved(&folder))
            })
        {
            self.downloads = Self::watch_downloads();
        }
    }
    /// Files finished downloading: a short pill with a bell, which opens the folder (the file selected, for one) when
    /// clicked (`open_saved`).
    fn show_saved(&mut self, folder: String, first: &str, count: usize) {
        let text = crate::downloads::line(first, count);
        let (path, select) = crate::downloads::opens(folder, first, count);
        crate::downloads::remember(&text, path, select);
        self.pill_with(Some(text), DEVICE_NOTICE, power::Extra::Bell);
    }
    /// A click on the pill `show_saved` made: the folder opens, with the file selected when it was one file.
    pub(super) fn open_saved(&mut self) {
        let Some((path, select)) = self.power.text().and_then(crate::downloads::target) else {
            return;
        };
        Self::open_target(if select {
            launch::Target::reveal_local(&path)
        } else {
            launch::Target::new(path)
        });
    }
    /// An arrived drive's identity came back (`system_os::identify_in_background`): it carries Eject only when it
    /// is one USB volume alone on its device, as in Places, and the click ejects by that identity, never the letter.
    fn drive_identified(&mut self, volume: Option<crate::system_os::Volume>) {
        let (hold, extra) = volume.as_ref().map_or(
            (DEVICE_NOTICE, power::Extra::Peek(power::Mark::Drive)),
            |volume| (DRIVE_NOTICE, power::Extra::Eject(volume.letter)),
        );
        if self
            .power
            .announce(drive_line(volume.as_ref()), Instant::now(), hold, extra)
        {
            self.arrival = volume;
            self.present_notice();
        } else if let Some(volume) = volume
            && self.power.waiting(extra)
        {
            // The prompt waits for the row with the identity it was read with (`promote_notice`).
            self.arrival_wait
                .retain(|queued| queued.letter != volume.letter);
            self.arrival_wait.push(volume);
        }
    }
    /// Reads what coding agents reported since the last time: the latest shows on the pill for the notice's
    /// length. With the switch off they are read and dropped.
    pub(super) fn agent_reports(&mut self) {
        let now = Instant::now();
        for (name, report) in agent::take() {
            match report {
                agent::Report::Percent(percent) => self.show_progress(&name, percent, now),
                // The hook wrote the whole line, who asks included ("Claude in roqa: Bash: git push").
                agent::Report::Ask(id, text) => self.show_ask(id, text, now),
                agent::Report::State(..) if !self.settings.agent_status => {}
                agent::Report::State(state, project) => {
                    if let Some(text) = self.agents.set(&name, project.as_deref(), state, now) {
                        // The small pill of an app's notification, like a reminder: it never expands the notch.
                        self.pill_with(
                            Some(text),
                            PRAYER_NOTICE,
                            power::Extra::Peek(power::Mark::Eyes),
                        );
                    }
                }
            }
        }
    }
    /// Opens something that is not an app on a worker; a failure is said the same way wherever that is.
    pub(super) fn open_target(target: launch::Target) {
        launch::open(target, launch::Failure::Say(launch::COULD_NOT));
    }
    /// A permission question from a hook shows on the notice row with Allow and Deny, a short peek that stays under
    /// a full-screen app (the agent's own prompt is still there). It waits as long as the hook does. When the row is
    /// busy or no notch can show, the hook is told at once (`ipc::pass`) so its agent asks in the terminal.
    fn show_ask(&mut self, id: u32, text: String, now: Instant) {
        // The hook measured at 96 DPI; a notch at another scale may cut the question, and Allow must not show then.
        let whole = self
            .surfaces
            .iter()
            .filter(|s| s.kind() == SurfaceKind::Notch)
            .all(|s| crate::graphics::ask_fits_at(&text, s.dpi, 0.0));
        if !whole
            || !self.power.announce(
                text,
                now,
                Duration::from_secs(agent::ASK_SECS),
                power::Extra::Ask(id),
            )
        {
            crate::ipc::pass(id);
            return;
        }
        self.open_notches();
        if !self
            .surfaces
            .iter()
            .any(|s| s.kind() == SurfaceKind::Notch && s.visible)
        {
            self.power.clear();
            crate::ipc::pass(id);
        }
        self.request_notches(Repaint::Full, |_| true);
    }
    /// A script's progress shows on the notice row with an accent bar; like a device alert it is a short peek
    /// that stays under a full-screen app. Each report renews the hold; "done" shows briefly and hides.
    fn show_progress(&mut self, name: &str, percent: u8, now: Instant) {
        let hold = if percent >= 100 {
            PROGRESS_DONE
        } else {
            PROGRESS_HOLD
        };
        self.power.announce(
            agent::progress_text(name, percent),
            now,
            hold,
            power::Extra::Progress(percent),
        );
        self.present_notice();
    }
    /// Reminders: the wait is the soonest one's time, none with nothing set. A due one is taken only when the row can
    /// show it (it chimes unless reminder sounds are off, and shows with a Snooze button); otherwise it stays in the
    /// list until the row frees, and one that came due while ROQA was off shows at the start.
    #[inline(never)]
    pub(super) fn refresh_reminders(&mut self) -> u32 {
        let wall = timer::wall_now();
        let now = Instant::now();
        if self.pages.reminders.wait_secs(wall) == Some(0)
            && self.power.admits(now, PRAYER_NOTICE, power::Extra::Snooze)
            && let Some(label) = self.pages.reminders.take_due(wall)
        {
            self.pages
                .reminders
                .write_to(&mut self.store, &mut self.pending, now);
            self.refresh_widget_popup(Button::Calendar);
            if self.settings.reminder_plays() {
                chime();
            }
            let copy = if label.is_empty() {
                "Reminder".to_owned()
            } else {
                format!(
                    "{}
Reminder",
                    remind::shown(&label)
                )
            };
            self.show_notice_with(copy, now, power::Extra::Snooze);
            self.last_reminder = label;
        }
        // A zero wait is a reminder the row cannot show yet: the row's own deadline and the click wake the host.
        self.pages
            .reminders
            .wait_secs(wall)
            .filter(|secs| *secs > 0)
            .map_or(INFINITE, |secs| {
                u32::try_from(secs.saturating_mul(1000))
                    .map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1))
            })
    }
    /// What the box was told: sets the reminder and says when it will come.
    pub(super) fn set_reminder(&mut self, delay: u64, label: String) {
        let now = Instant::now();
        let wall = timer::wall_now();
        let text = if self.pages.reminders.add(wall, delay, label) {
            self.pages
                .reminders
                .write_to(&mut self.store, &mut self.pending, now);
            let (hours, minutes) = (delay / 3600, delay % 3600 / 60);
            let local = prayer_os::local_now();
            match (hours, minutes) {
                // A Calendar day ahead: the day, not a count of hours.
                _ if delay > 86_400 => format!(
                    "I'll remind you on {}.",
                    crate::widgets::date_label(
                        (prayer_os::read_at(wall.saturating_add(delay), local.offset_min) as i64
                            + 60 * i64::from(local.offset_min))
                        .div_euclid(86_400),
                        true,
                        local.ymd.0,
                    )
                ),
                (0, 0) => format!("I'll remind you in {delay} sec."),
                (0, minutes) => format!("I'll remind you in {minutes} min."),
                (hours, 0) => format!("I'll remind you in {hours} h."),
                (hours, minutes) => format!("I'll remind you in {hours} h {minutes} min."),
            }
        } else {
            format!("{} reminders are already waiting.", remind::MAX)
        };
        self.pill_with(
            Some(text),
            DEVICE_NOTICE,
            power::Extra::Peek(power::Mark::Clock),
        );
        self.refresh_widget_popup(Button::Calendar);
    }
    /// A keyboard pill (the language, or Caps Lock's state) on the notice row for a moment; it never replaces a question
    /// or another notice that carries a button.
    pub(super) fn key_pill(&mut self, text: Option<String>, mark: power::Mark) {
        self.pill(text, KEY_NOTICE, mark);
    }
    /// A Windows notification's line (`toast.rs`) on the notice row, a short peek like a device alert.
    pub(super) fn notification_peek(&mut self) {
        let hold = |text: &str| {
            if text.chars().count() > NOTIFICATION_LONG {
                NOTIFICATION_READ
            } else {
                DEVICE_NOTICE
            }
        };
        // A script's `roqa.exe notify` line shows the same way, but Windows' panel does not hold it.
        for (text, extra) in [
            (toast::take(), power::Extra::Toast),
            (native_window::notify_take(), power::Extra::Bell),
        ] {
            if let Some(text) = text {
                let hold = hold(&text);
                self.pill_with(Some(text), hold, extra);
            }
        }
    }
    /// On the minute clock: a short pill when the fetched forecast turns wet next hour, once per such hour.
    pub(super) fn rain_soon(&mut self, hour: u8, minute: u8) {
        if !self.pages.tabs.on(Tab::Weather) {
            return;
        }
        let soon = self
            .weather
            .report
            .as_ref()
            .and_then(|report| weather::rain_soon(report, timer::wall_now(), hour, minute));
        if let Some((key, text)) = soon
            && self.rain_told != Some(key)
        {
            self.rain_told = Some(key);
            self.pill(Some(text), DEVICE_NOTICE, power::Mark::Rain);
        }
    }
    /// Ctrl+Alt+M or a click on the mic dot: mutes or unmutes the default recording devices and names them.
    pub(super) fn toggle_mic(&mut self) {
        let text = self.mic.toggle();
        self.key_pill(Some(text), power::Mark::None);
    }
    /// The privacy watch saw the mic go in use or out of it. Going in use starts the stopwatch as a call timer
    /// (unless the user's own is on) and, on a muted mic, says so once; going out stops the call timer.
    pub(super) fn mic_use(&mut self, was: bool, is: bool) {
        let now = Instant::now();
        match crate::mic::edge(was, is) {
            Some(true) => {
                if self.pages.stopwatch.view(now).is_none() {
                    self.pages.stopwatch.start(now);
                    self.pages.call = true;
                }
                if self.mic.muted() {
                    self.pill(
                        Some(self.mic.muted_in_use()),
                        DEVICE_NOTICE,
                        power::Mark::None,
                    );
                }
            }
            Some(false) if std::mem::take(&mut self.pages.call) => self.pages.stopwatch.reset(),
            _ => return,
        }
        self.request_notches(Repaint::Full, |_| true);
    }
    pub(super) fn pill(&mut self, text: Option<String>, hold: Duration, mark: power::Mark) {
        self.pill_with(text, hold, power::Extra::Peek(mark));
    }
    pub(super) fn pill_with(&mut self, text: Option<String>, hold: Duration, extra: power::Extra) {
        let Some(text) = text else {
            return;
        };
        let now = Instant::now();
        if self.power.announce(text, now, hold, extra) {
            self.present_notice();
        }
    }
    pub(super) fn present_notice(&mut self) {
        // The same path for a notice that took the row and one promoted from the queue.
        if matches!(
            self.power.extra(),
            power::Extra::Peek(power::Mark::Prayer | power::Mark::Notice)
        ) {
            self.reveal_over_apps();
        }
        // A new city shows with its page, as the person was on it (`design/ease/1-first-minutes.png`).
        let city = power::Extra::Offer(power::Offer::City);
        if self.power.extra().footer() && self.power.extra() != city {
            self.peek_tucked_notches();
        } else {
            self.open_notches();
        }
        self.refresh_notice_open();
        self.request_notches(Repaint::Full, |_| true);
    }
    /// The Snooze button on a due reminder: the same words again in ten minutes, or, with the list full, the
    /// reminder and its button stay and the row says why.
    pub(super) fn snooze(&mut self) {
        let now = Instant::now();
        self.power.clear();
        if self.pages.reminders.waiting().len() >= remind::MAX {
            self.power.announce(
                format!(
                    "Reminder
{} reminders are already waiting.",
                    remind::MAX
                ),
                now,
                DEVICE_NOTICE,
                power::Extra::Snooze,
            );
        } else {
            let label = std::mem::take(&mut self.last_reminder);
            self.pages
                .reminders
                .add(timer::wall_now(), remind::SNOOZE, label);
            self.pages
                .reminders
                .write_to(&mut self.store, &mut self.pending, now);
            self.power.announce(
                "Snoozed for 10 min.".into(),
                now,
                DEVICE_NOTICE,
                power::Extra::Snoozed,
            );
        }
        self.request_notches(Repaint::Full, |_| true);
    }
    /// The place's prayer parameters now, or none without a place.
    pub(super) fn prayer_params(
        &mut self,
        local: prayer_tab::Local,
    ) -> Option<crate::prayer::Params> {
        let ramadan = self
            .hijri_pair(local.ymd)
            .0
            .is_some_and(|(_, month, _)| month == 9);
        self.weather
            .place
            .as_ref()
            .filter(|_| weather::configured(self.settings.detect, &self.settings.city))
            .map(|place| crate::prayer::Params {
                lat: f64::from(place.lat) / 1e4,
                lon: f64::from(place.lon) / 1e4,
                utc_offset_min: local.offset_min,
                zone: prayer_os::offset_at,
                method: self.settings.prayer_method,
                hanafi: self.settings.asr_hanafi,
                ramadan,
                shift: self.settings.shift6(),
            })
    }
    /// Today's calculated times for the open Settings window's shift rows.
    fn sync_times(&mut self) {
        let local = prayer_os::local_now();
        let times = self
            .prayer_params(local)
            .and_then(|params| crate::prayer::unshifted(&params, local.ymd));
        if let Some(window) = &mut self.settings_window
            && let Err(error) = window.set_times(times)
        {
            eprintln!("Settings: {error}");
        }
    }
    /// Prayer (features P1): builds the page while it shows, then runs the reminders: one pass computes the day's
    /// events (when the date, offset, place, method or heads-up changed) and returns the wait until the next
    /// reminder or a second after midnight. A due reminder expands the notch and starts the sound. Also ends a
    /// finished sound. Off, or without a place, it has no deadline.
    #[inline(never)]
    pub(super) fn refresh_prayer(&mut self) -> u32 {
        let now = Instant::now();
        if self.settings_window.is_some() {
            self.sync_times();
        }
        if self.prayer.sound_end.is_some_and(|end| now >= end) {
            self.prayer.sound_end = None;
            self.prayer.player.stop();
        }
        let sound_wait = self
            .prayer
            .sound_end
            .map_or(INFINITE, |end| milliseconds_until(end, now));
        let pill = self.settings.pill_prayer;
        let tile = self.fitted_dock_widgets()[1] || pill;
        let remind = self.settings.prayer_remind;
        let Some(shown) = prayer_pass(self.page(), self.pages.tabs.on(Tab::Prayer), tile, remind)
        else {
            return sound_wait;
        };
        let local = prayer_os::local_now();
        let method = (self.settings.prayer_method, self.settings.asr_hanafi);
        let shift = self.settings.shift6();
        let ramadan = self.ramadan(local.ymd);
        if let Some(year) = prayer_tab::first_day(ramadan.and_then(|r| r.date), self.store.nudged) {
            self.store.nudged = year;
            self.pending.mark(now);
            self.show_notice(prayer_tab::FIRST_DAY_LINE.into(), now);
        }
        let params = self.prayer_params(local);
        if shown {
            self.track_align();
            let on = self.settings.prayer_track;
            let key = (
                self.clock.clone(),
                self.weather.rev,
                method,
                shift,
                ramadan,
                // The week's tally follows the week start too.
                on.then(|| (self.store.history.rev(), self.settings.widgets.week_sunday)),
            );
            let track = on.then_some((&self.store.history, self.settings.widgets.week_sunday));
            if self.pages.prayer_key.as_ref() != Some(&key) {
                let configured = weather::configured(self.settings.detect, &self.settings.city);
                let (message, action) = super::weather_feed::prayer_message(
                    configured,
                    self.weather.last_fail,
                    self.weather.fetching(),
                );
                self.pages.prayer = prayer_tab::view(
                    params.as_ref(),
                    message,
                    local,
                    prayer_os::hijri(local.ymd).unwrap_or_default(),
                    &prayer_os::time_label,
                    ramadan,
                    track,
                );
                if params.is_none() {
                    self.pages.prayer.action = action;
                }
                self.pages.fast_fx.aim(self.pages.prayer.fast.as_ref());
                self.pages.prayer_key = Some(key);
                self.refresh_log();
                self.request_notches(Repaint::Full, |s| {
                    pill || motion::reveal(s.motion.value(now)) > 0.0
                });
                self.refresh_widget_popup(Button::Prayer);
            }
        }
        let Some(params) = params.filter(|_| remind) else {
            self.prayer.key = None;
            return sound_wait;
        };
        let lead = self.settings.prayer_lead;
        let extras = self.extras(local.ymd);
        let key = (
            prayer_tab::Local { secs: 0, ..local },
            (params.lat * 1e4) as i32,
            (params.lon * 1e4) as i32,
            method,
            lead,
            shift,
            ramadan.map(|r| (r.imsak, r.suhoor)),
            extras,
        );
        if self.prayer.key != Some(key) {
            self.prayer.key = Some(key);
            self.prayer.events = crate::prayer::timeline(&params, local.ymd)
                .map(|line| prayer_tab::schedule(&line, lead, ramadan, &extras))
                .unwrap_or_default();
        }
        let (due, wait) = prayer_tab::step(&self.prayer.events, local, &mut self.prayer.last);
        // Every due event shows in order (a late wake, or a prayer and an extra at one second): each queues.
        for event in due {
            self.fire_prayer(event, now);
        }
        sound_wait.min(wait.saturating_mul(1000))
    }
    /// The Drink button on a water notice: one more glass (the tile's own path: stored, the tile and the mascot
    /// answer), and the same row says so with the glass rising: "Goal reached" holds longer.
    pub(super) fn drink_from_notice(&mut self) {
        // The pill may be stale (reminders off, goal met since): no glass is logged for it.
        if !self.water_live() {
            self.water_sync();
            return;
        }
        self.press_widget(dock_menu::WidgetAction::WaterAdd);
        let (drank, goal) = (self.water_today(), self.settings.water_cfg[0]);
        let (title, hold) = drink_answer(drank, goal);
        let was = self
            .power
            .text()
            .and_then(|text| text.lines().next())
            .unwrap_or_default()
            .to_owned();
        self.power.clear();
        self.pages.widget_readings.start_answer(&was);
        self.pill_with(
            Some(format!("{title}\n{}", water_reading_words(drank, goal))),
            hold,
            power::Extra::Peek(power::Mark::Glass),
        );
    }
    /// The Snooze button on a water notice: the one water deadline moves to ten minutes from now (see
    /// `water::snooze_secs`); the caller then dismisses the row like Later. Silent: only a new reminder chimes.
    pub(super) fn snooze_water(&mut self) {
        let secs = prayer_os::local_now().secs as u32 + 1;
        let wait = water::snooze_secs(secs, &self.settings.water_cfg);
        self.water_due = Some(Instant::now() + Duration::from_secs(wait.into()));
    }
    /// Water reminders (F5): one deadline to the next slot, none while the switch is off. A due slot shows
    /// the progress notice (silent once the goal is met) and the next deadline is computed from the clock.
    #[inline(never)]
    pub(super) fn refresh_water(&mut self) -> u32 {
        self.water_sync();
        if !self.settings.water {
            self.water_due = None;
            return INFINITE;
        }
        let now = Instant::now();
        let cfg = self.settings.water_cfg;
        if self.water_due.is_some_and(|due| now >= due) {
            self.water_due = None;
            // A row that is busy keeps the one reminder waiting; it chimes when it shows (`promote_notice`).
            if self.water_live()
                && self
                    .power
                    .announce(self.water_copy(), now, PRAYER_NOTICE, power::Extra::Water)
            {
                if self.settings.reminder_plays() {
                    chime();
                }
                self.pages.widget_readings.start_ripple((0.6, 1.0)); // the glass wakes with the row
                self.present_notice();
            }
        }
        // One second past the clock, so a wake a hair before the slot cannot fire it twice.
        let due = *self.water_due.get_or_insert_with(|| {
            let secs = prayer_os::local_now().secs as u32 + 1;
            now + Duration::from_secs(water::wait_secs(secs, &cfg).into())
        });
        milliseconds_until(due, now)
    }
    /// Ends a finished power notice and returns the wait until its deadline; with none showing it does
    /// nothing and returns `INFINITE`.
    #[inline(never)]
    pub(super) fn refresh_power(&mut self) -> u32 {
        let now = Instant::now();
        let retiring = self.power.extra();
        let ended = self.power.over(now);
        // The screenshot pill takes a freed row first; the notice that waited for the row shows after it.
        let shot = self.sync_shots(now);
        let promoted = self.promote_notice(now);
        if ended || shot || promoted {
            if self.power.text().is_none() && !self.shelf.shots.showing() {
                self.close_retired_notice(retiring);
            } else if shot || promoted {
                self.present_notice();
            }
            self.request_notches(Repaint::Full, |_| true);
        }
        let shot_due = self.shelf.shots.deadline();
        self.power
            .deadline()
            .into_iter()
            .chain(shot_due)
            .min()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }
    /// The queued notice shows once the row is free: a water reminder that no longer holds is dropped first, and one
    /// that shows chimes and is worded for now; an Eject takes the identity it waited with.
    pub(super) fn promote_notice(&mut self, now: Instant) -> bool {
        if !self.water_live() {
            self.power.forget(power::Extra::Water);
        }
        let promoted = self.power.promote(now);
        if promoted {
            match self.power.extra() {
                power::Extra::Water => {
                    let copy = self.water_copy();
                    self.power.retext(copy);
                    self.pages.widget_readings.start_ripple((0.6, 1.0));
                    if self.settings.reminder_plays() {
                        chime();
                    }
                }
                power::Extra::Eject(letter) => {
                    if let Some(at) = self.arrival_wait.iter().position(|v| v.letter == letter) {
                        self.arrival = Some(self.arrival_wait.remove(at));
                    }
                }
                _ => {}
            }
        }
        promoted
    }
    pub(super) fn close_retired_notice(&mut self, extra: power::Extra) {
        let owners = self.interaction_owners();
        for surface in &mut self.surfaces {
            // An overlay notch hides in the next frame once the row is gone (`animate`).
            surface.live |= surface.overlay;
            if !extra.footer()
                || (!owners.contains(&Some(surface.window.0))
                    && matches!(&surface.role, Role::Notch { linger, .. } if !linger.waiting()))
            {
                surface.close_alert();
            }
        }
    }
    /// Reminders are on and the day's goal is not met.
    fn water_live(&self) -> bool {
        self.settings.water && self.water_today() < self.settings.water_cfg[0] as u8
    }
    fn water_copy(&self) -> String {
        format!(
            "Time for water\n{}",
            water_reading_words(self.water_today(), self.settings.water_cfg[0])
        )
    }
    /// The water pill follows the settings and the count: reworded when the count moved, retired (with the one that
    /// waits) once reminders are off or the goal is met.
    fn water_sync(&mut self) {
        if self.water_live() {
            let copy = self.water_copy();
            if self.power.extra() == power::Extra::Water && self.power.retext(copy) {
                self.request_notches(Repaint::Full, |_| true);
            }
            return;
        }
        self.power.forget(power::Extra::Water);
        if self.power.extra() == power::Extra::Water && self.power.clear() {
            if self.promote_notice(Instant::now()) {
                self.present_notice();
            } else if !self.shelf.shots.showing() {
                self.close_retired_notice(power::Extra::Water);
            }
            self.request_notches(Repaint::Full, |_| true);
        }
    }
    pub(super) fn water_today(&self) -> u8 {
        water::today(
            self.store.water,
            prayer_tab::day_number(prayer_os::local_now().ymd),
        )
    }
    /// Today's glass count, stored.
    pub(super) fn water_set(&mut self, glasses: u8) {
        let day = prayer_tab::day_number(prayer_os::local_now().ymd);
        self.store.water = (day, glasses);
        self.pending.mark(Instant::now());
    }
    /// Today's and tomorrow's Hijri date (with the adjustment), read once per date.
    fn hijri_pair(
        &mut self,
        ymd: (i32, u32, u32),
    ) -> (Option<prayer_tab::Hijri>, Option<prayer_tab::Hijri>) {
        if self.prayer.hijri.is_none_or(|(day, ..)| day != ymd) {
            let read = |ymd| prayer_os::hijri(ymd).and_then(|text| prayer_tab::hijri_fields(&text));
            let tomorrow = crate::widgets::civil(prayer_tab::day_number(ymd) + 1);
            self.prayer.hijri = Some((ymd, read(ymd), read(tomorrow)));
        }
        self.prayer
            .hijri
            .map_or((None, None), |(_, today, tomorrow)| (today, tomorrow))
    }
    /// The Friday and Sunnah extras of the day (Prayer reminders being on is the caller's gate).
    fn extras(&mut self, ymd: (i32, u32, u32)) -> prayer_tab::Extras {
        let (today, tomorrow) = self.hijri_pair(ymd);
        let s = &self.settings;
        // Tomorrow's weekday, Sunday as 0 (1970-01-01 was a Thursday).
        let weekday = (prayer_tab::day_number(ymd) + 5).rem_euclid(7) as usize;
        prayer_tab::Extras {
            friday: prayer_tab::friday(ymd),
            jumuah: s.jumuah,
            kahf: s.kahf,
            tahajjud: s.tahajjud,
            duha: s.duha,
            evening: prayer_tab::evening(weekday, tomorrow, s.sunnah_fast, s.eid),
            morning: prayer_tab::morning(today, s.eid),
            late: prayer_tab::evening(
                (prayer_tab::day_number(ymd) + 4).rem_euclid(7) as usize,
                today,
                s.sunnah_fast,
                s.eid,
            ),
            dhikr: s.dhikr_nudge,
            adhkar: (s.adhkar_morning, s.adhkar_evening),
        }
    }
    /// Ramadan mode today: its settings and ticks, or none while it is off. The Hijri date is read once per date.
    fn ramadan(&mut self, ymd: (i32, u32, u32)) -> Option<prayer_tab::Ramadan> {
        let mode = self.settings.ramadan;
        if mode == prayer_tab::RAMADAN_NEVER {
            return None;
        }
        let fields = self.hijri_pair(ymd).0;
        prayer_tab::ramadan_on(mode, fields.map(|(_, month, _)| month)).then_some(
            prayer_tab::Ramadan {
                imsak: self.settings.imsak,
                suhoor: self.settings.suhoor,
                tick: self.settings.fast_tick,
                ticks: self.store.fasts,
                // Only a day of Ramadan can be ticked.
                date: fields
                    .filter(|&(_, month, _)| month == 9)
                    .map(|(day, _, year)| (day, year)),
            },
        )
    }
    /// The fasting tick chip (notch page or card row): today's Hijri day is ticked or unticked, stored and shown.
    pub(super) fn toggle_fast(&mut self) {
        let ymd = prayer_os::local_now().ymd;
        let Some((day, year)) = self.ramadan(ymd).and_then(|r| r.date) else {
            return;
        };
        self.store.fasts = self.store.fasts.toggled(year, day);
        self.pending.mark(Instant::now());
        self.pages.prayer_key = None;
        self.refresh_prayer();
        self.request_notches(Repaint::Full, |_| true);
    }
    /// Plays the sound chosen for the prayer picked in Settings.
    pub(super) fn play_prayer_sound(&mut self, now: Instant) -> Played {
        let which = self
            .settings_window
            .as_ref()
            .map_or(0, SettingsWindow::sound_for);
        let setting = self.settings.heard_sound(which).to_owned();
        self.play_sound(&setting, now)
    }
    /// The prayer notice's Mute button: ends the playing sound now.
    pub(super) fn mute_prayer_sound(&mut self) {
        self.prayer.quiet_until = None;
        self.prayer.sound_end = None;
        self.prayer.player.stop();
    }
    /// Plays the sound a `setting` names (as `prayer_sound`): that file, else the default, else the Windows chime, so
    /// only silent is ever silent. The stored setting is left as it is.
    fn play_sound(&mut self, setting: &str, now: Instant) -> Played {
        if setting == prayer_tab::SILENT {
            return Played::Silent;
        }
        let found = prayer_os::discover();
        self.prayer.player.stop();
        let played = prayer_tab::to_try(setting, &found)
            .into_iter()
            .find_map(|path| Some((path, self.prayer.player.play(path)?)));
        self.prayer.sound_end = played.map(|(_, length)| now + length);
        match played {
            None => {
                chime();
                Played::Chime
            }
            Some((path, _)) if setting.is_empty() || path == setting => Played::Chosen,
            Some(_) => Played::Default,
        }
    }
}

/// What playing a prayer sound came to.
pub(super) enum Played {
    Silent,
    Chosen,
    /// The chosen file is gone or would not play.
    Default,
    /// No file would play.
    Chime,
}

/// Whether drive `letter` is among the removed drives in `mask` (bit 0 is A).
fn drive_gone(letter: char, mask: u32) -> bool {
    (letter as u32)
        .checked_sub('A' as u32)
        .is_some_and(|bit| bit < 26 && mask & 1 << bit != 0)
}

/// The arrival line: it names the drive when its letter is known.
fn drive_line(volume: Option<&crate::system_os::Volume>) -> String {
    match volume
        .map(|volume| volume.letter)
        .filter(char::is_ascii_uppercase)
    {
        Some(letter) => format!("Drive {letter}: connected."),
        None => "Drive connected.".into(),
    }
}

/// "3 of 8 glasses": the water notice's reading (the amount in ml lives on the card).
fn water_reading_words(drank: u8, goal: u16) -> String {
    format!("{drank} of {goal} glasses")
}

/// The line after Drink and how long it holds from the click: "One more glass" for 1.8 s, "Goal reached" for 2.4 s.
fn drink_answer(drank: u8, goal: u16) -> (&'static str, Duration) {
    if u16::from(drank) >= goal {
        ("Goal reached", Duration::from_millis(2400))
    } else {
        ("One more glass", Duration::from_millis(1800))
    }
}

/// What a prayer pass is for: `None` does nothing, else whether the page's view is built too. `tile` is any place outside
/// the pages that shows the next prayer: the dock's button or the closed notch.
fn prayer_pass(page: Tab, tab_on: bool, tile: bool, remind: bool) -> Option<bool> {
    // The Dhikr page's Morning or Evening entry follows the prayers, so it reads the page's view too.
    let dhikr = page == Tab::Dhikr;
    // Now says the next prayer too, and a closed notch waits on Now or, while a song plays, on Media.
    let shown = tile || dhikr || (tab_on && matches!(page, Tab::Prayer | Tab::Now | Tab::Media));
    (shown || remind).then_some(shown)
}

#[cfg(test)]
mod tests {
    use super::{drink_answer, drive_gone, drive_line, water_reading_words};
    use crate::system_os::Volume;
    use std::time::Duration;

    #[test]
    fn prayer_reminders_run_with_the_prayer_tab_and_button_off() {
        use super::{Tab, prayer_pass};
        assert_eq!(prayer_pass(Tab::Now, false, false, true), Some(false));
        assert_eq!(prayer_pass(Tab::Now, false, false, false), None);
        assert_eq!(prayer_pass(Tab::Now, true, false, false), Some(true));
        assert_eq!(prayer_pass(Tab::Media, true, false, false), Some(true));
        assert_eq!(prayer_pass(Tab::Timer, true, false, false), None);
        assert_eq!(prayer_pass(Tab::Dhikr, false, false, false), Some(true));
    }
    #[test]
    fn the_water_notice_words_and_holds_follow_the_goal() {
        assert_eq!(water_reading_words(3, 8), "3 of 8 glasses");
        assert_eq!(
            drink_answer(4, 8),
            ("One more glass", Duration::from_millis(1800))
        );
        assert_eq!(
            drink_answer(8, 8),
            ("Goal reached", Duration::from_millis(2400))
        );
    }

    #[test]
    fn the_arrival_line_names_a_known_drive_only() {
        assert_eq!(
            drive_line(Some(&Volume::for_test('E'))),
            "Drive E: connected."
        );
        assert_eq!(drive_line(Some(&Volume::for_test('?'))), "Drive connected.");
        assert_eq!(drive_line(None), "Drive connected.");
    }

    #[test]
    fn only_the_removed_letter_takes_the_arrival_eject_away() {
        assert!(drive_gone('E', 1 << 4));
        assert!(!drive_gone('E', 1 << 5) && !drive_gone('E', 0));
        assert!(!drive_gone('?', u32::MAX), "not a drive letter");
    }
}
