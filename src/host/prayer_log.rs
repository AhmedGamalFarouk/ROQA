//! Prayer tracking in the host (`tracking.rs`): one click on a Prayer chip records it, a right-click (or a calendar
//! cell) opens its edit menu, the week's tally opens the calendar, the reminder asks about a prayer not yet recorded
//! before its window ends, and after a sleep a quiet line offers to record what passed. Settings pause, resume,
//! clear, export and restore the record. Every time is read fresh from the clock (never a page built a minute ago),
//! so midnight, a DST change, a time-zone change or a wake never files a prayer on the wrong day.

use super::*;
use crate::tracking::{self, Calendar, CalendarView, Clock, History, State, Zoom};

/// The reminder re-reads the windows at least this often, so a clock, time-zone or DST change shows within a minute.
const RECHECK: Duration = Duration::from_secs(60);
/// Later on a reminder asks again this much later (never after the window's end).
const LATER: Duration = Duration::from_secs(10 * 60);
/// How long a reminder holds the row; it ends by itself (a dismissal) unless answered.
const TRACK_NOTICE: Duration = Duration::from_secs(90);
/// After a sleep, unrecorded prayers this many or more are offered for recording (once a day).
const CATCH_UP_MIN: usize = 1;

/// The calendar, the edit menu's target and the reminder's memory.
#[derive(Default)]
pub(super) struct TrackRun {
    /// The open calendar and what it shows.
    pub log: Option<(Calendar, CalendarView)>,
    /// The prayer the edit menu is about: (day, prayer).
    pub editing: Option<(i64, usize)>,
    /// The prayer the reminder on the row is about.
    showing: Option<(i64, usize)>,
    /// Reminders already given, by (day, prayer); older days are dropped as they pass.
    asked: Vec<(i64, usize)>,
    /// Later: ask about (day, prayer) again then.
    later: Option<((i64, usize), Instant)>,
    /// The next check and the record revision and settings it was made for.
    check: Option<(Instant, u64, (u8, [bool; 5]))>,
    /// The day the after-sleep offer was last made.
    offered: i64,
    /// A file read for Restore, waiting for its answer, and the export or restore worker while it runs.
    restore: Option<(String, History)>,
    job: Option<crate::backup_io::Job>,
    /// The confirmed Clear or Restore that `job` keeps a copy for.
    change: Option<Change>,
    serial: u64,
}

/// A confirmed Clear or Restore waits for its copy: what it does, and the record's revision the copy holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Change {
    restore: bool,
    rev: u64,
}

/// The copy is made (`kept`: `Some`, true when there was a day to keep) or failed: `change` is done, or `history` stays
/// as it is and a restore's question waits again. The words to say.
fn settle(
    history: &mut History,
    restore: &mut Option<(String, History)>,
    change: Change,
    kept: Option<bool>,
    today: i64,
) -> String {
    let Some(kept) = kept else {
        return "Couldn't save a copy.\nNothing was changed.".into();
    };
    if history.rev() != change.rev {
        return "Your history just changed. Try again.".into();
    }
    let done = if change.restore {
        let Some((_, record)) = restore.take() else {
            return "Couldn't use that file. Choose another.".into();
        };
        history.replace(record);
        "Prayer history restored."
    } else {
        history.clear(today);
        "Prayer history cleared."
    };
    if kept {
        format!("{done}\nA copy was kept.")
    } else {
        done.into()
    }
}

/// When a reminder about `slot` comes: `lead` minutes before its end, never before it begins.
fn remind_at(slot: tracking::Slot, lead: u8) -> i32 {
    (slot.end - i32::from(lead) * 60).max(slot.start)
}

/// Later can ask again only when the prayer's window outlasts the wait (`left` seconds of it remain).
fn asks_again(left: i32) -> bool {
    i64::from(left) > LATER.as_secs() as i64
}

/// A reminder about `key` still holds at `now` (seconds into `today`): its prayer is still chosen and unrecorded, and
/// its window is the current one, past the reminder's time and not over. Otherwise it is stale (recorded, turned
/// off, its time moved, or its window ended).
fn reminder_holds(
    key: (i64, usize),
    today: i64,
    windows: &tracking::Windows,
    now: i32,
    (lead, chosen): (u8, [bool; tracking::PRAYERS]),
    recorded: bool,
) -> bool {
    let slot = windows[key.1];
    lead > 0
        && chosen[key.1]
        && !recorded
        && today + slot.day == key.0
        && (remind_at(slot, lead)..slot.end).contains(&now)
}

/// After a sleep: how many prayers owed yesterday and today are unrecorded, and the first of those days with one
/// (where the calendar opens).
fn catch_up(history: &History, clock: &Clock) -> (usize, Option<i64>) {
    let mut first = None;
    let mut open = 0;
    for day in [clock.today - 1, clock.today] {
        let tally = history.tally(day, day, clock);
        let n: usize = tally.iter().map(|t| t.unrecorded as usize).sum();
        if n > 0 {
            first.get_or_insert(day);
            open += n;
        }
    }
    (open, first)
}

/// "Asr ends in 15 min": the reminder's words, with the record's day when it is last night's Isha.
fn reminder_words(prayer: usize, minutes: i32, last_night: bool) -> String {
    let name = tracking::NAMES[prayer];
    let when = if minutes <= 1 {
        "ends in a minute".to_owned()
    } else {
        format!("ends in {minutes} min")
    };
    let night = if last_night { " (last night)" } else { "" };
    format!("{name}{night} {when}\nRecord it when you've prayed.")
}

/// The after-sleep line; its Record button (or a click on the row) opens the calendar.
fn catch_up_words(open: usize) -> String {
    if open == 1 {
        "Welcome back\n1 prayer isn't recorded yet.".to_owned()
    } else {
        format!("Welcome back\n{open} prayers aren't recorded yet.")
    }
}

/// The record rows' summary: how much is kept and since when, and whether tracking is paused.
fn log_text(history: &History, on: bool, today: i64) -> String {
    let this_year = crate::widgets::civil(today).0;
    let kept = match (history.recorded_days(), history.first_day()) {
        (0, _) | (_, None) => "No prayers recorded yet.".to_owned(),
        (1, Some(first)) => format!(
            "1 day recorded, since {}.",
            crate::widgets::date_label(first, false, this_year)
        ),
        (n, Some(first)) => format!(
            "{n} days recorded, since {}.",
            crate::widgets::date_label(first, false, this_year)
        ),
    };
    if on || history.is_empty() {
        kept
    } else {
        format!("{kept} Paused: nothing is counted until tracking is on.")
    }
}

impl Desktop {
    /// The local time, today's day number and the five windows, read fresh.
    pub(super) fn track_now(&mut self) -> (prayer_tab::Local, i64, Option<tracking::Windows>) {
        let local = prayer_os::local_now();
        let today = prayer_tab::day_number(local.ymd);
        let windows = self
            .prayer_params(local)
            .and_then(|params| crate::prayer::timeline(&params, local.ymd))
            .and_then(|line| tracking::slots(&line, local.secs));
        (local, today, windows)
    }
    fn track_clock(&mut self) -> Clock {
        let (local, today, windows) = self.track_now();
        Clock::new(today, windows.as_ref(), local.secs)
    }

    /// A click on the Prayer tab's chip `index` with tracking on: unrecorded, it is recorded on time inside its window
    /// and late after it; recorded, it is cleared. False when nothing changed (off, no times, not begun).
    pub(super) fn track_tap(&mut self, index: usize) -> bool {
        if !self.settings.prayer_track || index >= tracking::PRAYERS {
            return false;
        }
        let (local, today, Some(windows)) = self.track_now() else {
            return false;
        };
        let slot = windows[index];
        let day = today + slot.day;
        let Some(state) = tracking::tap(slot, local.secs, self.store.history.get(day, index))
        else {
            return false;
        };
        self.record_prayer(day, index, state)
    }

    /// Records `state` for `prayer` on `day` once that prayer has begun (nothing is ever filed in the future); the
    /// page, the card and the calendar follow, and a reminder about it retires.
    pub(super) fn record_prayer(&mut self, day: i64, prayer: usize, state: State) -> bool {
        let clock = self.track_clock();
        let history = &mut self.store.history;
        if !history.editable(&clock, day, prayer) || !history.set(day, prayer, state) {
            return false;
        }
        self.pending.mark(Instant::now());
        self.track_changed();
        self.pages.practice.marked(prayer);
        if matches!(state, State::OnTime | State::Late)
            && let Some(eyes) = &mut self.pages.eyes
        {
            eyes.wink(Instant::now());
        }
        true
    }

    /// The record changed: every view of it is rebuilt, a reminder about a prayer now recorded goes, and so does the
    /// after-sleep offer once nothing it counted is left unrecorded.
    fn track_changed(&mut self) {
        self.pages.prayer_key = None;
        self.refresh_prayer();
        self.refresh_log();
        self.sync_prayer_log();
        if let Some((day, prayer)) = self.pages.practice.track.showing
            && self.store.history.get(day, prayer) != State::None
        {
            self.retire_track_notice();
        }
        let clock = self.track_clock();
        if catch_up(&self.store.history, &clock).0 == 0 {
            self.retire_notices(|extra| matches!(extra, power::Extra::Catch(_)));
        }
        self.request_notches(Repaint::Full, |_| true);
        self.animate_notches();
    }

    fn retire_track_notice(&mut self) {
        self.pages.practice.track.showing = None;
        self.retire_notices(|extra| matches!(extra, power::Extra::Track(_)));
    }

    /// Takes the notices `stale` picks off the row and out of the queue: what they ask no longer holds.
    pub(super) fn retire_notices(&mut self, stale: impl Fn(power::Extra) -> bool) {
        self.power.forget_if(&stale);
        let extra = self.power.extra();
        if stale(extra) && self.power.clear() {
            if self.promote_notice(Instant::now()) {
                self.present_notice();
            } else if !self.shelf.shots.showing() {
                self.close_retired_notice(extra);
            }
        }
    }

    /// Right-click on a Prayer chip with tracking on: that prayer's edit menu. False when the pointer is not on a
    /// chip, or the prayer has not begun (nothing is offered for the future).
    pub(super) fn prayer_menu_at(&mut self, notch: usize, lparam: LPARAM) -> bool {
        if !self.settings.prayer_track
            || self.page() != Tab::Prayer
            || self.pages.practice.track.log.is_some()
        {
            return false;
        }
        let surface = &self.surfaces[notch];
        let live = self.pages.track(&self.media).is_some();
        let progress = surface.motion.value(Instant::now());
        let (width, dpi, hwnd) = (surface.bounds.width, surface.dpi, surface.window.0);
        let Some(chip) = layout::dhikr::prayer_chip_at(width, dpi, progress, live, point(lparam))
        else {
            return false;
        };
        let (_, today, Some(windows)) = self.track_now() else {
            return false;
        };
        self.open_prayer_menu(hwnd, lparam, today + windows[chip].day, chip)
    }

    /// The edit menu for `prayer` on `day`: Prayed on time, Prayed late (Qada), Missed, Excused and Clear (the state
    /// it has is left out), then the calendar. Any begun prayer may be corrected or filled in later, on time too.
    pub(super) fn open_prayer_menu(
        &mut self,
        hwnd: HWND,
        lparam: LPARAM,
        day: i64,
        prayer: usize,
    ) -> bool {
        let clock = self.track_clock();
        if !self.store.history.editable(&clock, day, prayer) {
            return false;
        }
        let current = self.store.history.get(day, prayer);
        let mut items: Vec<dock_menu::Item> = State::EDITS
            .into_iter()
            .filter(|&s| s != current)
            .map(|s| dock_menu::Item::PrayerMark(s as u8))
            .collect();
        if self.pages.practice.track.log.is_none() {
            items.push(dock_menu::Item::PrayerLog);
        }
        let this_year = crate::widgets::civil(day).0;
        let title = format!(
            "{}, {}",
            tracking::NAMES[prayer],
            crate::widgets::date_label(day, true, this_year)
        );
        self.pages.practice.track.editing = Some((day, prayer));
        self.open_context_menu(hwnd, lparam, Some((items, title)));
        true
    }

    /// A row of the edit menu was chosen.
    pub(super) fn prayer_menu(&mut self, item: dock_menu::Item) {
        let Some((day, prayer)) = self.pages.practice.track.editing.take() else {
            return;
        };
        match item {
            dock_menu::Item::PrayerMark(state) => {
                self.record_prayer(day, prayer, State::from_index(state));
            }
            dock_menu::Item::PrayerLog => {
                self.open_prayer_log(Zoom::Day, false);
                if let Some(log) = &mut self.pages.practice.track.log {
                    log.0.anchor = day;
                }
                self.refresh_log();
            }
            _ => {}
        }
    }

    /// Opens the calendar at `zoom` on today; from the dock card (`open_panel`) the panel opens too.
    pub(super) fn open_prayer_log(&mut self, zoom: Zoom, open_panel: bool) {
        if !self.settings.prayer_track {
            return;
        }
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        self.pages.practice.reading = None;
        self.pages.practice.track.log = Some((Calendar::new(zoom, today), CalendarView::default()));
        self.refresh_log();
        if open_panel {
            self.move_notches(true);
        }
        self.request_notches(Repaint::Full, |_| true);
        self.animate_notches();
    }

    /// Rebuilds the open calendar's view from the record and the clock.
    pub(super) fn refresh_log(&mut self) {
        if self.pages.practice.track.log.is_none() {
            return;
        }
        let clock = self.track_clock();
        let (sunday, streaks) = (
            self.settings.widgets.week_sunday,
            self.settings.track_streak,
        );
        if let Some((calendar, view)) = &mut self.pages.practice.track.log {
            *view = calendar.view(&self.store.history, &clock, sunday, streaks);
        }
    }

    /// A click on the calendar: Back closes it, a zoom chip or a chevron changes what shows, a cell opens its edit
    /// menu (a month's column opens that day).
    pub(super) fn log_click(
        &mut self,
        notch: usize,
        lparam: LPARAM,
        hit: layout::prayer_log::LogHit,
    ) {
        use layout::prayer_log::LogHit;
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let sunday = self.settings.widgets.week_sunday;
        let Some((calendar, view)) = self.pages.practice.track.log.as_mut() else {
            return;
        };
        match hit {
            LogHit::Back => self.pages.practice.track.log = None,
            LogHit::Zoom(i) => *calendar = calendar.zoomed(Zoom::ALL[i], today, sunday),
            LogHit::Prev | LogHit::Next => {
                calendar.step(hit == LogHit::Next, sunday, today);
            }
            LogHit::Cell(col, prayer) => {
                let Some(day) = view.columns.get(col).map(|c| c.day) else {
                    return;
                };
                if view.zoom == Zoom::Month {
                    *calendar = Calendar::new(Zoom::Day, day);
                } else {
                    let hwnd = self.surfaces[notch].window.0;
                    if !self.open_prayer_menu(hwnd, lparam, day, prayer) {
                        self.show_notice("That prayer hasn't begun yet.".into(), Instant::now());
                    }
                    return;
                }
            }
        }
        self.refresh_log();
        self.request_notches(Repaint::Full, |_| true);
        self.animate_notches();
    }

    /// The reminder's Prayed and Later buttons (Later only when `later` offered it and the window still outlasts the
    /// wait); Dismiss, or a click elsewhere on its row, only dismisses it.
    pub(super) fn track_notice_click(&mut self, part: Option<layout::Part>, later: bool) {
        let Some(key) = self.pages.practice.track.showing.take() else {
            return;
        };
        let (local, today, windows) = self.track_now();
        let slot = windows.map(|w| w[key.1]);
        match part {
            Some(layout::Part::Primary) => {
                // Inside its window it is on time; after (the row held past the end) it is late.
                let late = slot.is_some_and(|s| today + s.day != key.0 || local.secs >= s.end);
                self.record_prayer(key.0, key.1, if late { State::Late } else { State::OnTime });
            }
            Some(layout::Part::Quiet)
                if later
                    && slot.is_some_and(|s| {
                        today + s.day == key.0 && asks_again(s.end - local.secs)
                    }) =>
            {
                self.pages.practice.track.later = Some((key, Instant::now() + LATER));
                self.pages.practice.track.check = None;
            }
            _ => {}
        }
    }

    /// The after-sleep offer was clicked: the calendar opens on `day` (the first with a prayer left to record).
    pub(super) fn open_catch_up(&mut self, day: i64) {
        self.open_prayer_log(Zoom::Day, true);
        if let Some(log) = &mut self.pages.practice.track.log {
            log.0.anchor = day;
        }
        self.refresh_log();
    }

    /// Prayer tracking's reminder: `lead` minutes before each chosen prayer's window ends, one line about a prayer
    /// not yet recorded (never one recorded, excused or already asked about); Later asks again once. Returns the
    /// wait to the next check. Off, without a place or with tracking off, it costs nothing.
    #[inline(never)]
    pub(super) fn refresh_track_remind(&mut self) -> u32 {
        let lead = self.settings.track_lead;
        if !self.settings.prayer_track || lead == 0 || !self.settings.track_remind.contains(&true) {
            self.pages.practice.track.check = None;
            if self.pages.practice.track.showing.is_some() {
                self.retire_track_notice();
            }
            return INFINITE;
        }
        let now = Instant::now();
        let facts = (lead, self.settings.track_remind);
        let rev = self.store.history.rev();
        if let Some((at, seen, made)) = self.pages.practice.track.check
            && now < at
            && seen == rev
            && made == facts
        {
            return milliseconds_until(at, now);
        }
        let (local, today, windows) = self.track_now();
        // The reminder on the row goes once it no longer holds (recorded, turned off, its time moved or over).
        if let Some(key) = self.pages.practice.track.showing {
            let recorded = self.store.history.get(key.0, key.1) != State::None;
            if !windows
                .as_ref()
                .is_some_and(|w| reminder_holds(key, today, w, local.secs, facts, recorded))
            {
                self.retire_track_notice();
            }
        }
        let Some(windows) = windows else {
            self.pages.practice.track.check = Some((now + RECHECK, rev, facts));
            return milliseconds_until(now + RECHECK, now);
        };
        let showing = self.pages.practice.track.showing;
        let run = &mut self.pages.practice.track;
        run.asked.retain(|&(day, _)| day >= today - 1);
        let mut wait = RECHECK.as_secs() as i32;
        let mut due = None;
        for (prayer, slot) in windows.iter().enumerate() {
            let key = (today + slot.day, prayer);
            let recorded = self.store.history.get(key.0, prayer) != State::None;
            if !self.settings.track_remind[prayer] || recorded || local.secs >= slot.end {
                continue;
            }
            if showing == Some(key) {
                wait = wait.min(slot.end - local.secs); // it goes when its window ends
            }
            let at = remind_at(*slot, lead);
            let later = run.later.filter(|(k, _)| *k == key).map(|(_, when)| when);
            let ready = match later {
                Some(when) => now >= when,
                None => local.secs >= at && !run.asked.contains(&key),
            };
            if ready && due.is_none() {
                due = Some((key, slot.end - local.secs, slot.day < 0));
            } else if later.is_none() && local.secs < at {
                wait = wait.min(at - local.secs);
            } else if let Some(when) = later.filter(|&when| now < when) {
                wait = wait.min(when.saturating_duration_since(now).as_secs() as i32 + 1);
            }
        }
        if let Some((key, left, last_night)) = due {
            // A newer reminder supersedes one still showing or waiting: never two, never Prayed on the wrong one.
            if showing.is_some() {
                self.retire_track_notice();
            }
            let run = &mut self.pages.practice.track;
            run.asked.push(key);
            if run.later.is_some_and(|(k, _)| k == key) {
                run.later = None;
            }
            run.showing = Some(key);
            let text = reminder_words(key.1, (left + 59) / 60, last_night);
            let extra = power::Extra::Track(asks_again(left));
            if self.power.announce(text, now, TRACK_NOTICE, extra) {
                if self.settings.reminder_plays() {
                    chime();
                }
                self.present_notice();
            }
        }
        let at = now + Duration::from_secs(wait.max(1) as u64);
        self.pages.practice.track.check = Some((at, self.store.history.rev(), facts));
        milliseconds_until(at, now)
    }

    /// The screen came back (an unlock, the display on, a resume): when prayers of today or last night passed with
    /// nothing recorded, one quiet line offers the calendar's day, once a day. Never says missed.
    pub(super) fn track_woke(&mut self) {
        if !self.settings.prayer_track {
            return;
        }
        let clock = self.track_clock();
        if self.pages.practice.track.offered == clock.today {
            return;
        }
        let (open, first) = catch_up(&self.store.history, &clock);
        if let (true, Some(first)) = (open >= CATCH_UP_MIN, first) {
            self.pages.practice.track.offered = clock.today;
            self.retire_notices(|extra| matches!(extra, power::Extra::Catch(_)));
            self.show_notice_with(
                catch_up_words(open),
                Instant::now(),
                power::Extra::Catch(first),
            );
        }
    }

    /// Tracking was switched on or off in Settings: off pauses (nothing recorded is touched), on resumes today.
    pub(super) fn track_switched(&mut self, on: bool) {
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let changed = if on {
            self.store.history.start(today)
        } else {
            self.pages.practice.track.log = None;
            self.retire_track_notice();
            self.retire_notices(|extra| matches!(extra, power::Extra::Catch(_)));
            self.store.history.stop(today)
        };
        if changed {
            self.pending.mark(Instant::now());
        }
        self.sync_prayer_log();
    }

    /// The record's open period follows the setting (a first start, a recovered or a restored record): on opens one
    /// today, off closes one the record still holds open, so a paused record never counts new days.
    pub(super) fn track_align(&mut self) {
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        if self.store.history.follow(self.settings.prayer_track, today) {
            self.pending.mark(Instant::now());
        }
    }

    /// Settings opened: the rows show the record, and a restore's question the last window left open is gone.
    pub(super) fn show_prayer_log(&mut self) {
        if self.pages.practice.track.change.is_none() {
            self.pages.practice.track.restore = None;
        }
        self.sync_prayer_log();
    }

    /// This run read the record's file and saves over it.
    pub(super) fn record_trusted(&self) -> bool {
        self.store_path.is_some() && !self.store.history_hold
    }

    /// The Settings record rows follow the record.
    pub(super) fn sync_prayer_log(&mut self) {
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let mut text = log_text(&self.store.history, self.settings.prayer_track, today);
        if self.store.history_hold {
            text = "The record file couldn't be read. Changes won't be saved this run.".into();
        }
        if self.settings_window.is_none() {
            return;
        }
        let month = if self.settings.prayer_track || !self.store.history.is_empty() {
            let clock = self.track_clock();
            let sunday = self.settings.widgets.week_sunday;
            let calendar = tracking::Calendar::new(tracking::Zoom::Month, today);
            let view = calendar.view(&self.store.history, &clock, sunday, false);
            view.columns.iter().map(|day| day.marks).collect()
        } else {
            Vec::new()
        };
        let run = &self.pages.practice.track;
        let folder = crate::store::default_path().and_then(|path| Some(path.parent()?.to_owned()));
        let trusted = self.record_trusted();
        let view = crate::settings_window::LogView {
            history: folder.is_some_and(|folder| {
                crate::store::kept::any(&folder, &self.store.history, trusted)
            }),
            month,
            text,
            question: run.restore.as_ref().map(|(name, history)| {
                format!(
                    "Replace this PC's record with {} days from {name}?",
                    history.recorded_days()
                )
            }),
            busy: run.job.is_some(),
        };
        if let Some(window) = &mut self.settings_window
            && let Err(error) = window.set_prayer_log(view)
        {
            eprintln!("Settings: {error}");
        }
    }

    /// The Settings record buttons. Export and Restore run the file dialog on a worker; Restore asks first; Clear (asked
    /// in place) and the confirmed Restore keep a copy of the record on that worker before they change it.
    pub(super) fn prayer_log_action(&mut self, action: crate::settings_window::ExtraAction) {
        use crate::settings_window::ExtraAction;
        if self.pages.practice.track.job.is_none() {
            match action {
                ExtraAction::PrayerExport | ExtraAction::PrayerImport => {
                    let Some(window) = &self.settings_window else {
                        return;
                    };
                    let (owner, hwnd) = (window.owner_id(), window.owner_hwnd());
                    let task = if action == ExtraAction::PrayerExport {
                        crate::backup_io::Task::PrayerExport(self.store.history.text())
                    } else {
                        crate::backup_io::Task::PrayerImport
                    };
                    self.prayer_log_job(owner, hwnd, task);
                }
                ExtraAction::PrayerKeep => self.pages.practice.track.restore = None,
                ExtraAction::PrayerRestore if self.pages.practice.track.restore.is_some() => {
                    self.change_record(true)
                }
                ExtraAction::PrayerClear => self.change_record(false),
                _ => {}
            }
        }
        self.sync_prayer_log();
    }

    fn prayer_log_job(&mut self, owner: u64, hwnd: HWND, task: crate::backup_io::Task) -> bool {
        let run = &mut self.pages.practice.track;
        run.serial += 1;
        match crate::backup_io::Job::start(run.serial, owner, hwnd, task) {
            Ok(job) => run.job = Some(job),
            Err(error) => eprintln!("Prayer history: {error}"),
        }
        run.job.is_some()
    }

    /// A confirmed Restore or Clear: a copy of the record first, on the worker, then the change (`finish_change`). It
    /// is refused when the record's file is held or nothing is saved this run.
    fn change_record(&mut self, restore: bool) {
        let (Some(path), false) = (self.store_path.clone(), self.store.history_hold) else {
            self.say_in_settings(
                "The prayer history can't be changed this run, so nothing was changed.",
            );
            return;
        };
        let history = &self.store.history;
        self.pages.practice.track.change = Some(Change {
            restore,
            rev: history.rev(),
        });
        if history.recorded_days() == 0 {
            self.finish_change(Some(false));
            return;
        }
        let task = crate::backup_io::Task::PrayerKeep(path, history.clone(), prayer_os::stamp());
        if self.prayer_log_job(0, HWND::default(), task) {
            self.say_in_settings("Saving a copy first...");
        } else {
            self.finish_change(None);
        }
    }

    fn finish_change(&mut self, kept: Option<bool>) {
        let Some(change) = self.pages.practice.track.change.take() else {
            return;
        };
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let before = self.store.history.rev();
        let restore = &mut self.pages.practice.track.restore;
        let words = settle(&mut self.store.history, restore, change, kept, today);
        if self.store.history.rev() != before {
            self.track_align();
            self.pending.mark(Instant::now());
            self.track_changed();
        }
        self.say_in_settings(&words);
    }

    pub(super) fn say_in_settings(&self, words: &str) {
        if let Some(window) = &self.settings_window {
            let _ = window.say(words);
        }
    }

    /// The worker finished: a saved copy is said, a read record waits for its question, a kept copy lets its change go on.
    pub(super) fn poll_prayer_log(&mut self) {
        let Some(done) = self
            .pages
            .practice
            .track
            .job
            .as_ref()
            .and_then(crate::backup_io::Job::take)
        else {
            return;
        };
        self.pages.practice.track.job = None;
        if self.pages.practice.track.change.is_some() {
            self.finish_change(match done {
                Ok(Some(crate::backup_io::Done::Kept(kept))) => Some(kept),
                _ => None,
            });
            self.sync_prayer_log();
            return;
        }
        let words = match done {
            Ok(Some(crate::backup_io::Done::Saved(_))) => Some("Prayer history saved.".to_owned()),
            Ok(Some(crate::backup_io::Done::Prayers(name, history))) => {
                self.pages.practice.track.restore = Some((name, history));
                None
            }
            Ok(_) => None,
            Err(error) => Some(
                match error {
                    crate::backup::Error::Newer => "This file needs a newer ROQA.",
                    crate::backup::Error::TooLarge => "This file is too large.",
                    crate::backup::Error::Io => "Couldn't use that file. Choose another.",
                    crate::backup::Error::Invalid => "That isn't a ROQA prayer history file.",
                }
                .to_owned(),
            ),
        };
        if let Some(words) = words {
            self.say_in_settings(&words);
        }
        self.sync_prayer_log();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracking::Slot;

    /// Fajr 5:00-6:00, Dhuhr 12:00-16:00, Asr 16:00-19:00, Maghrib 19:00-21:00, Isha 21:00-5:00.
    fn windows() -> tracking::Windows {
        let slot = |start: i32, end: i32| Slot {
            day: 0,
            start: start * 3600,
            end: end * 3600,
        };
        [
            slot(5, 6),
            slot(12, 16),
            slot(16, 19),
            slot(19, 21),
            slot(21, 29),
        ]
    }

    #[test]
    fn a_reminder_goes_once_recorded_turned_off_moved_or_over() {
        let (today, w, on) = (100, windows(), (15, [true; 5]));
        let asr = (today, 2);
        let at = 19 * 3600 - 15 * 60;
        assert!(reminder_holds(asr, today, &w, at, on, false));
        assert!(reminder_holds(asr, today, &w, 19 * 3600 - 1, on, false));
        assert!(!reminder_holds(asr, today, &w, at, on, true), "recorded");
        assert!(
            !reminder_holds(
                asr,
                today,
                &w,
                at,
                (15, [true, true, false, true, true]),
                false
            ),
            "Asr off"
        );
        assert!(
            !reminder_holds(asr, today, &w, at, (0, [true; 5]), false),
            "reminders off"
        );
        assert!(
            !reminder_holds(asr, today, &w, 19 * 3600, on, false),
            "window over"
        );
        assert!(
            !reminder_holds(asr, today, &w, at, (5, [true; 5]), false),
            "its time moved later"
        );
        let mut moved = w;
        moved[2].end += 3600; // a new place or method: Asr now ends an hour later
        assert!(!reminder_holds(asr, today, &moved, at, on, false));
        assert!(
            !reminder_holds((today - 1, 2), today, &w, at, on, false),
            "yesterday's"
        );
    }

    #[test]
    fn later_is_offered_only_while_the_window_outlasts_the_wait() {
        let wait = LATER.as_secs() as i32;
        assert!(asks_again(wait + 1) && !asks_again(wait) && !asks_again(60));
        assert_eq!(
            remind_at(windows()[0], 90),
            5 * 3600,
            "never before the window begins"
        );
    }

    #[test]
    fn the_after_sleep_offer_counts_yesterday_and_opens_its_first_open_day() {
        let today = 100;
        let mut h = History::default();
        h.start(today - 3);
        // Midday: yesterday is owed whole, today Fajr has ended and Dhuhr has begun.
        let clock = Clock {
            today,
            begun: [true, true, false, false, false],
            ended: [true, false, false, false, false],
            ..Clock::default()
        };
        assert_eq!(catch_up(&h, &clock), (6, Some(today - 1)));
        for prayer in 0..5 {
            h.set(today - 1, prayer, State::OnTime);
        }
        assert_eq!(
            catch_up(&h, &clock),
            (1, Some(today)),
            "only today's Fajr is left"
        );
        h.set(today, 0, State::Late);
        assert_eq!(
            catch_up(&h, &clock),
            (0, None),
            "nothing left: the offer goes"
        );
        assert_eq!(
            catch_up_words(1),
            "Welcome back\n1 prayer isn't recorded yet."
        );
        assert!(!catch_up_words(3).contains("Right-click"));
    }

    #[test]
    fn a_record_changes_only_after_its_copy_landed_and_while_nothing_else_changed() {
        let today = 100;
        let recorded = |days: i64| {
            let mut h = History::default();
            h.start(today - 50);
            for day in 0..days {
                h.set(today - 50 + day, 0, State::OnTime);
            }
            h
        };
        let mut history = recorded(9);
        let file = || Some(("old.roqa-prayers".to_owned(), recorded(3)));
        for restore in [false, true] {
            let mut waiting = file().filter(|_| restore);
            let change = Change {
                restore,
                rev: history.rev(),
            };
            let words = settle(&mut history, &mut waiting, change, None, today);
            assert_eq!(words, "Couldn't save a copy.\nNothing was changed.");
            assert_eq!(history, recorded(9), "a failed copy changes nothing");
            assert_eq!(waiting.is_some(), restore, "the question waits again");
            // A mark made while the copy was written is in neither the copy nor the new record.
            let stale = Change {
                rev: change.rev - 1,
                ..change
            };
            let words = settle(&mut history, &mut waiting, stale, Some(true), today);
            assert_eq!(words, "Your history just changed. Try again.");
            assert_eq!(history, recorded(9));
            assert_eq!(waiting.is_some(), restore);
        }
        let change = Change {
            restore: true,
            rev: history.rev(),
        };
        let words = settle(&mut history, &mut file(), change, Some(true), today);
        assert_eq!(words, "Prayer history restored.\nA copy was kept.");
        assert_eq!(history, recorded(3));
        let change = Change {
            restore: false,
            rev: history.rev(),
        };
        let words = settle(&mut history, &mut None, change, Some(true), today);
        assert_eq!(words, "Prayer history cleared.\nA copy was kept.");
        assert_eq!(history.recorded_days(), 0);
        let change = Change {
            restore: false,
            rev: history.rev(),
        };
        let words = settle(&mut history, &mut None, change, Some(false), today);
        assert_eq!(
            words, "Prayer history cleared.",
            "there was nothing to copy"
        );
    }

    #[test]
    fn the_reminder_and_record_rows_speak_plainly() {
        assert_eq!(
            reminder_words(2, 15, false),
            "Asr ends in 15 min\nRecord it when you've prayed."
        );
        assert_eq!(
            reminder_words(4, 1, true),
            "Isha (last night) ends in a minute\nRecord it when you've prayed."
        );
        let today = crate::prayer_tab::day_number((2026, 12, 20));
        let mut h = History::default();
        assert_eq!(log_text(&h, true, today), "No prayers recorded yet.");
        h.start(today - 5);
        h.set(today - 5, 0, State::OnTime);
        h.set(today - 1, 1, State::Missed);
        assert_eq!(log_text(&h, true, today), "2 days recorded, since 15 Dec.");
        assert!(
            log_text(&h, false, today)
                .ends_with("Paused: nothing is counted until tracking is on.")
        );
    }
}
