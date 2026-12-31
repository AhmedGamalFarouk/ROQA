//! The host owns import review and Undo across the Settings window's lifetime.
use super::*;
use crate::{
    backup::{self, PinConfig, Preview, Undo},
    backup_io::{Done, Job, Task},
    removal::{self, Step},
    settings_window::{BackupView, ExtraAction},
};

/// The hello's lines (`cook/design/first-use.md`).
const OPEN: &str = "Hover to open me.";
/// Line 1 for those who open the notch by clicking.
const CLICK_TO_OPEN: &str = "Click me to open.";
const DROP: &str = "Drop a file on the notch.";
const TIMER: &str = "Try a timer. Click me.";
const DRAG: &str = "Drag it from Shelf into another app.";
const MENU: &str = "Right-click for Settings or Quit.";
/// Where the hello is: the line last shown (`Wait` before the first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Line {
    #[default]
    Wait,
    Open,
    Drop,
    Timer,
    Drag,
    Menu,
}
/// The hello in progress: the line last shown, and what happened since it showed: the user opened the notch, a new
/// file landed on the Shelf (an accepted addition, never an entry from before), or a click on its row (not Skip).
#[derive(Clone, Copy, Default)]
struct Greeting {
    line: Line,
    opened: bool,
    kept: bool,
    clicked: bool,
}
/// What the hello waits on now.
struct Seen {
    /// Settings is closed, the first run is marked and the question about the taskbar is over.
    ready: bool,
    open: bool,
    /// The Shelf tab is on and has room for a file without pushing out an older one.
    shelf: bool,
    timer_tab: bool,
    running: bool,
}
/// The hello's next line after `g.line`, or `None` while it waits. A new file goes to the drag line (only while the
/// notch is open, which shows it; closed, the hello moves to the menu cue). A click finishes only its own line and is
/// never a file. A declined or absent file lesson offers the timer while its tab is on and idle. The timer hint and
/// the menu cue wait for the notch to close.
fn greeting_line(g: &Greeting, s: &Seen) -> Option<Line> {
    let offer = if s.timer_tab && !s.running {
        Line::Timer
    } else {
        Line::Menu
    };
    let next = match g.line {
        // "Hover to open me" is for a closed notch.
        Line::Wait => (s.ready && !s.open).then_some(Line::Open),
        Line::Open | Line::Drop if g.kept => Some(Line::Drag),
        Line::Open => (g.clicked || g.opened).then_some(if s.shelf { Line::Drop } else { offer }),
        Line::Drop => (g.clicked || (g.opened && !s.open)).then_some(offer),
        // A row click opened the Timer page: a start or the notch closing ends it.
        Line::Timer => (s.running || g.opened).then_some(Line::Menu),
        Line::Drag => (g.clicked || !s.open).then_some(Line::Menu),
        Line::Menu => None,
    };
    match next {
        Some(Line::Drag) if !s.open => Some(Line::Menu),
        Some(Line::Menu) if s.open => None,
        next => next,
    }
}
pub(super) const FIRST_GUIDE: u32 = WM_APP + 112;
pub(super) fn post_first_guide() {
    // SAFETY: scalar identity of the host, which already has a message queue.
    let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    if !native_window::post_wake(host, FIRST_GUIDE) {
        eprintln!("First steps wake failed; replay remains available");
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Export,
    Read,
    Refresh,
    Apply,
    Undo,
}
pub(super) struct Preferences {
    pub first_run: bool,
    /// What `startup_notice` says about a damaged file.
    pub damaged: Option<&'static str>,
    /// The first-run hello, or a replay asked for in About (`refresh_greeting`).
    greeting: Option<Greeting>,
    epoch: u64,
    dirty: bool,
    serial: u64,
    job: Option<Job>,
    purpose: Purpose,
    preview: Option<Preview>,
    undo: Option<Undo>,
    result: String,
    export_status: String,
    undo_target: Option<(Settings, PinConfig, Vec<String>)>,
    /// The problem report's Save dialog, while it is open.
    report: Option<Job>,
    /// Remove ROQA while its worker runs: the steps, and the store path held back so nothing saves meanwhile.
    /// `true`: the settings go too.
    removal: Option<(removal::Job, Vec<Step>, bool, Option<std::path::PathBuf>)>,
}
impl Preferences {
    pub fn new(first_run: bool, damaged: Option<&'static str>) -> Self {
        Self {
            first_run,
            damaged,
            greeting: first_run.then(Greeting::default),
            epoch: 0,
            dirty: true,
            serial: 0,
            job: None,
            purpose: Purpose::Read,
            preview: None,
            undo: None,
            result: String::new(),
            export_status: String::new(),
            undo_target: None,
            report: None,
            removal: None,
        }
    }
    pub fn owner_opened(&mut self) {
        self.preview = None;
        if self.purpose != Purpose::Export {
            self.job = None;
            self.undo_target = None;
        }
        self.dirty = true;
    }
    pub fn changed(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.dirty = true;
    }
    fn reviewed(&self, facts: &backup::Facts) -> bool {
        self.preview
            .as_ref()
            .is_some_and(|p| p.doc.source.is_some() && p.epoch == self.epoch && &p.facts == facts)
    }
    fn stage_import(&mut self, before: &Settings, pins: PinConfig) -> bool {
        if self.undo.is_some() {
            return false;
        }
        self.undo = Some(Undo {
            before: before.clone(),
            applied: before.clone(),
            pins_before: pins.clone(),
            pins_applied: pins,
        });
        true
    }
    pub fn shelf_changed(&mut self, count: usize) {
        if let Some(p) = &self.preview
            && let Some(cap) = p
                .doc
                .settings
                .get("shelfcap")
                .and_then(|v| v.parse::<usize>().ok())
            && (cap < count) != (cap < p.shelf_count)
        {
            self.changed();
        }
    }
}
fn add_shelf_batch(shelf: &mut Shelf, paths: &[String], kept: &mut bool) -> usize {
    let added = shelf.add_all(paths);
    *kept |= added > 0;
    added
}

impl Desktop {
    pub(super) fn add_shelf_files(&mut self, paths: &[String]) {
        self.shelf.copied = false; // dropped files show on the Files list
        let mut accepted = false;
        let before = self.shelf.shelf.entries().len();
        let mut displaced = 0;
        self.change_shelf(|shelf| {
            let added = add_shelf_batch(shelf, paths, &mut accepted);
            displaced = before + added - shelf.entries().len();
            !paths.is_empty() // a file already here comes to the front
        });
        if accepted && let Some(greeting) = &mut self.preferences.greeting {
            greeting.kept = true;
        }
        if displaced > 0 {
            self.show_notice(
                format!("Shelf full. Removed {displaced} older."),
                Instant::now(),
            );
        }
    }

    pub(super) fn start_file_picker(&mut self) {
        if let Some(paths) = self.file_picker.start() {
            self.add_shelf_files(&paths);
        }
    }
    /// A new install: the guide is marked seen at once and the notch says hello (Settings stays closed), after asking
    /// whether to hide the Windows taskbar (until then, and with no answer, it stays).
    pub(super) fn start_first_guide(&mut self) {
        if self.preferences.first_run {
            self.mark_guide_seen();
            self.show_offer(offers::TASKBAR.into(), power::Offer::Taskbar);
            self.refresh_greeting();
        }
    }
    /// A click on a hello row once it retired: Skip ends the whole hello (and drops its waiting lines, never another
    /// notice); the row finishes only its own line, and the timer hint opens the Timer page.
    pub(super) fn hello_clicked(&mut self, skip: bool) {
        let Some(g) = &mut self.preferences.greeting else {
            return;
        };
        if skip {
            self.preferences.greeting = None;
            self.power.forget(power::Extra::Hello(true));
            self.power.forget(power::Extra::Hello(false));
            return;
        }
        g.clicked = true;
        if g.line == Line::Timer && self.pages.tabs.on(Tab::Timer) {
            self.select_tab(Tab::Timer);
            self.move_notches(true);
        }
        self.refresh_greeting();
    }
    /// A right-click on the notch opens the app menu: the menu cue it names retires.
    pub(super) fn retire_menu_cue(&mut self) {
        if self.power.text() == Some(MENU) && self.power.clear_plain() {
            self.close_retired_notice(power::Extra::Hello(false));
            self.request_notches(Repaint::Full, |_| true);
        }
    }
    /// The first-run hello (`cook/design/first-use.md`): each line shows once the user has done, declined or skipped
    /// what the one before offered. It waits for Settings to close and for a full-screen app to end.
    pub(super) fn refresh_greeting(&mut self) {
        if self.preferences.greeting.is_none() {
            return;
        }
        let open = self.surfaces.iter().any(Surface::expanded);
        let user_open = open && self.power.text().is_none();
        let seen = Seen {
            ready: self.settings_window.is_none()
                && !self.preferences.first_run
                && !self.power.holds(offers::TASKBAR),
            open,
            shelf: self.pages.tabs.on(Tab::Shelf)
                && self.shelf.shelf.entries().len() < self.settings.shelf_cap,
            timer_tab: self.pages.tabs.on(Tab::Timer),
            running: self.timers.running(),
        };
        let Some(g) = &mut self.preferences.greeting else {
            return;
        };
        g.opened |= user_open;
        let Some(line) = greeting_line(g, &seen) else {
            return;
        };
        if !self.fullscreen.is_empty() {
            return;
        }
        let now = Instant::now();
        let text = match line {
            Line::Open if self.settings.open_click => CLICK_TO_OPEN,
            Line::Open => OPEN,
            Line::Drop => DROP,
            Line::Timer => TIMER,
            Line::Drag => DRAG,
            Line::Wait | Line::Menu => MENU,
        };
        self.preferences.greeting = (line != Line::Menu).then_some(Greeting {
            line,
            ..Greeting::default()
        });
        // The line the state calls for now replaces any older hello line, shown or waiting; other notices stay.
        self.power.forget(power::Extra::Hello(true));
        self.power.forget(power::Extra::Hello(false));
        if matches!(self.power.extra(), power::Extra::Hello(_)) {
            self.power.clear();
        }
        self.show_notice_with(text.into(), now, power::Extra::Hello(line != Line::Menu));
        if line == Line::Open
            && let Some(eyes) = &mut self.pages.eyes
        {
            eyes.poke(now);
        }
    }
    pub(super) fn mark_guide_seen(&mut self) {
        self.preferences.first_run = false;
        if !self.store.guide_seen {
            self.store.guide_seen = true;
            self.pending.mark(Instant::now());
        }
    }
    pub(super) fn import_saved(&mut self, ok: bool) {
        if self.preferences.undo.is_none() {
            return;
        }
        let details = self
            .preferences
            .result
            .split_once('\n')
            .map(|(_, rows)| rows.to_owned());
        let status = if !ok {
            Some("Imported. Changes aren't saved yet.")
        } else if self
            .preferences
            .result
            .starts_with("Imported. Changes aren't saved yet.")
        {
            Some(if details.is_some() {
                "Imported. Some choices couldn't apply."
            } else {
                "Settings and pins imported."
            })
        } else {
            None
        };
        if let Some(status) = status {
            self.preferences.result =
                details.map_or_else(|| status.to_owned(), |rows| format!("{status}\n{rows}"));
        }
        self.preferences.dirty = true;
        if let Some(status) = status
            && let Some(window) = &self.settings_window
            && let Err(error) = window.say(status)
        {
            eprintln!("Import save status: {error}");
        }
        if let Err(error) = self.sync_preferences(false) {
            eprintln!("Import save view: {error}");
        }
    }
    pub(super) fn sync_preferences(&mut self, focus: bool) -> Result<()> {
        if self.settings_window.is_none() || (!self.preferences.dirty && !focus) {
            return Ok(());
        }
        self.preferences.dirty = false;
        let p = &self.preferences;
        let mut view = BackupView {
            undo: p.undo.is_some(),
            busy: p.job.is_some(),
            saving: p.job.is_some() && p.purpose == Purpose::Export,
            applying: p.job.is_some() && p.purpose == Purpose::Apply,
            ..Default::default()
        };
        if let Some(preview) = &p.preview {
            view.preview = true;
            view.changed = preview.changed();
            view.stale = preview.epoch != p.epoch;
            view.text = preview.details();
            view.caption = if view.stale {
                "Refresh to see what changes.".into()
            } else {
                preview.change_line()
            };
            if view.stale {
                view.text
                    .push_str("\nSettings changed. Review the backup again.");
            }
        } else if p.undo.is_some() {
            view.text = format!(
                "Backup imported\nUndo lasts until ROQA quits.\nLater edits stay.\n{}\nUndo or keep this import first.",
                p.result
            );
        } else {
            view.text = format!(
                "{}{}{}",
                p.result,
                if p.result.is_empty() || p.export_status.is_empty() {
                    ""
                } else {
                    "\n"
                },
                p.export_status
            );
        }
        if p.job.is_some() && p.purpose == Purpose::Read {
            view.text = "Reading the backup.".into();
        }
        if let Some(window) = &mut self.settings_window {
            window.set_backup(view, focus)?;
        }
        Ok(())
    }
    fn backup_job(&mut self, purpose: Purpose, task: Task) -> Result<()> {
        if self.preferences.job.is_some() {
            return Ok(());
        }
        self.preferences.dirty = true;
        let Some(window) = &self.settings_window else {
            return Ok(());
        };
        self.preferences.serial = self.preferences.serial.wrapping_add(1);
        match Job::start(
            self.preferences.serial,
            window.owner_id(),
            window.owner_hwnd(),
            task,
        ) {
            Ok(job) => {
                self.preferences.job = Some(job);
                self.preferences.purpose = purpose;
            }
            Err(error) => {
                eprintln!("Backup worker: {error}");
                let status = if purpose == Purpose::Export {
                    "Couldn't save. Choose another location."
                } else {
                    "Couldn't read this backup. Choose another."
                };
                window.say(status)?;
                if purpose == Purpose::Export {
                    self.preferences.export_status = status.into();
                } else {
                    self.preferences.result = status.into();
                }
            }
        }
        self.sync_preferences(false)
    }
    pub(super) fn preference_action(
        &mut self,
        action: ExtraAction,
        catalog: &Catalog,
    ) -> Result<()> {
        self.preferences.dirty = true;
        match action {
            ExtraAction::DismissResult if self.preferences.undo.is_none() => {
                self.preferences.result.clear();
                self.sync_preferences(false)?;
            }
            ExtraAction::MascotHere => self.call_mascot(),
            ExtraAction::Hello => self.preferences.greeting = Some(Greeting::default()),
            ExtraAction::City => self.open_ask(crate::ask_box::Ask::City),
            ExtraAction::Licences => crate::launch::open_notices(),
            ExtraAction::News => offers::open_page(crate::update::notes()),
            ExtraAction::Problem => offers::open_page(crate::problem::page()),
            ExtraAction::Report => self.save_report(catalog.report(false)),
            ExtraAction::Update => self.update_click(),
            ExtraAction::Remove if self.preferences.removal.is_none() => self.start_removal()?,
            ExtraAction::QuitAnyway => {
                let removed = |window: &SettingsWindow| window.removed();
                if self.settings_window.as_ref().is_some_and(removed)
                    && let Ok(exe) = std::env::current_exe()
                {
                    removal::show_exe(&exe);
                }
                // SAFETY: a scalar quit request to this thread's own message loop; quitting drops the taskbar guard.
                unsafe { PostQuitMessage(0) }
            }
            ExtraAction::Export if self.preferences.preview.is_none() => self.backup_job(
                Purpose::Export,
                Task::Export(Box::new((self.settings.clone(), self.pins.clone()))),
            )?,
            ExtraAction::Import
                if self.preferences.undo.is_none() && self.preferences.preview.is_none() =>
            {
                self.backup_job(Purpose::Read, Task::Import)?
            }
            ExtraAction::Cancel if self.preferences.job.is_none() => {
                self.preferences.preview = None;
                self.preferences.result.clear();
                self.sync_preferences(true)?;
            }
            ExtraAction::Keep if self.preferences.job.is_none() => {
                self.preferences.undo = None;
                self.preferences.result.clear();
                self.sync_preferences(true)?;
            }
            ExtraAction::Refresh | ExtraAction::Apply => {
                if let Some(preview) = &self.preferences.preview {
                    if action == ExtraAction::Apply
                        && (preview.epoch != self.preferences.epoch || !preview.changed())
                    {
                        return self.sync_preferences(false);
                    }
                    let doc = preview.doc.clone();
                    self.backup_job(
                        if action == ExtraAction::Apply {
                            Purpose::Apply
                        } else {
                            Purpose::Refresh
                        },
                        Task::Validate(doc),
                    )?;
                }
            }
            ExtraAction::Undo if self.preferences.job.is_none() => {
                if let Some(undo) = &self.preferences.undo {
                    let target = undo.restore(
                        &self.settings,
                        &PinConfig::from_pins(&self.pins),
                        self.shelf.shelf.entries().len(),
                    );
                    let doc = backup::Document::sound(target.0.prayer_sound.clone());
                    self.preferences.undo_target = Some(target);
                    self.backup_job(Purpose::Undo, Task::Validate(doc))?;
                }
            }
            ExtraAction::PrayerExport
            | ExtraAction::PrayerImport
            | ExtraAction::PrayerKeep
            | ExtraAction::PrayerRestore
            | ExtraAction::PrayerClear => self.prayer_log_action(action),
            _ => {}
        }
        Ok(())
    }
    /// About's "Save report": one report, as things are now, where the person picks.
    fn save_report(&mut self, text: String) {
        let Some(window) = &self.settings_window else {
            return;
        };
        if self.preferences.report.is_none() {
            let (id, hwnd) = (window.owner_id(), window.owner_hwnd());
            match Job::start(0, id, hwnd, Task::Report(text)) {
                Ok(job) => self.preferences.report = Some(job),
                Err(error) => {
                    eprintln!("Report worker: {error}");
                    self.say_in_settings("Couldn't save the report.");
                }
            }
        }
    }
    fn poll_report(&mut self) {
        let Some(done) = self.preferences.report.as_ref().and_then(Job::take) else {
            return;
        };
        self.preferences.report = None;
        match done {
            Ok(Some(_)) => self.say_in_settings("Report saved."),
            Ok(None) => {}
            Err(_) => self.say_in_settings("Couldn't save. Choose another location."),
        }
    }
    /// Remove ROQA (`cook/design/remove-roqa.md`): the steps Settings asked for run on one short worker.
    fn start_removal(&mut self) -> Result<()> {
        let Some((steps, delete)) = self
            .settings_window
            .as_ref()
            .and_then(SettingsWindow::remove_request)
        else {
            return Ok(());
        };
        let trusted = self.record_trusted();
        if delete {
            self.mute_prayer_sound(); // a playing takbeer holds its file in the folder
        }
        // Deleting settings: no save may write the folder back, from now through quit.
        let held = if delete { self.store_path.take() } else { None };
        let at = removal::Places {
            home: crate::agent_hooks::home(),
            exe: std::env::current_exe().unwrap_or_default(),
            store: store::default_path().and_then(|p| p.parent().map(Into::into)),
            delete,
            stamp: crate::prayer_os::stamp(),
            startup_off: || crate::system_os::set_autostart(false),
            history: self.store.history.clone(),
            trusted,
            keep_in: None,
        };
        match removal::Job::start(steps.clone(), at) {
            Ok(job) => self.preferences.removal = Some((job, steps, delete, held)),
            Err(error) => {
                eprintln!("Removal worker: {error}");
                self.save_again(held);
                if let Some(window) = &mut self.settings_window {
                    window.set_remove_done(removal::Outcome::failed(&steps), delete)?;
                }
            }
        }
        Ok(())
    }
    /// The removal gave the store back: what waited, and a prayer record a half-done delete took, are saved again.
    fn save_again(&mut self, held: Option<std::path::PathBuf>) {
        if held.is_some() {
            self.store_path = held;
            self.pending.mark(Instant::now());
        }
    }
    /// ROQA quits while the removal runs, which may leave the settings: they get the last changes. A folder it deleted
    /// stays gone (`store::delete_folder`).
    pub(super) fn quit_removal(&mut self) {
        if let Some((.., held)) = self.preferences.removal.take() {
            self.save_again(held);
        }
    }
    /// The worker finished. What it undid is kept in the settings (a kept store must not put startup or the hidden
    /// taskbar back on the next start), the taskbar comes back here, and ROQA quits when every step finished, unless a
    /// copy of the prayer record was kept: then Settings says where, and its button quits.
    fn finish_removal(&mut self) -> Result<()> {
        let Some(outcome) = self
            .preferences
            .removal
            .as_ref()
            .and_then(|(job, steps, ..)| job.take(steps))
        else {
            return Ok(());
        };
        let Some((_, _, delete, held)) = self.preferences.removal.take() else {
            return Ok(());
        };
        let ok = |step| outcome.done.contains(&(step, true));
        if outcome.done.contains(&(Step::Settings, false)) {
            self.save_again(held);
        }
        let mut next = self.settings.clone();
        next.autostart &= !ok(Step::Startup);
        next.hide_taskbar &= !ok(Step::Taskbar);
        let (autostart, hide) = (next.autostart, next.hide_taskbar);
        let applied = self.apply_settings(next); // the results show first, whatever this says
        if let Some(window) = &mut self.settings_window {
            window.set_autostart(autostart);
            window.set_hide_taskbar(hide);
        }
        let told = |window: &SettingsWindow| window.remove_kept_copy();
        if outcome.finished() && !self.settings_window.as_ref().is_some_and(told) {
            // SAFETY: a scalar quit request to this thread's own message loop.
            unsafe { PostQuitMessage(0) };
            return Ok(());
        }
        // Settings may have been closed meanwhile: it opens again to say what happened.
        self.open_settings()?;
        if let Some(window) = &mut self.settings_window {
            window.set_remove_done(outcome, delete)?;
        }
        applied
    }
    pub(super) fn poll_preferences(&mut self) -> Result<()> {
        self.finish_removal()?;
        self.poll_prayer_log();
        self.poll_report();
        // Owner identity survives HWND reuse. Closing Settings cancels a reader and discards only its preview.
        let owner = self
            .settings_window
            .as_ref()
            .filter(|w| !w.closed())
            .map(SettingsWindow::owner_id);
        if let Some(job) = &self.preferences.job
            && owner != Some(job.owner)
            && self.preferences.purpose != Purpose::Export
        {
            self.preferences.job = None;
            self.preferences.undo_target = None;
            self.preferences.dirty = true;
        }
        if owner.is_none() && self.preferences.preview.take().is_some() {
            self.preferences.dirty = true;
        }
        let done = self.preferences.job.as_ref().and_then(Job::take);
        if let Some(done) = done {
            self.preferences.dirty = true;
            let Some(job) = self.preferences.job.take() else {
                return Ok(());
            };
            if !job.accepts(
                self.preferences.serial,
                owner,
                self.preferences.purpose == Purpose::Export,
            ) {
                return Ok(());
            }
            let purpose = self.preferences.purpose;
            match done {
                Err(error) => {
                    let text = if purpose == Purpose::Export {
                        "Couldn't save. Choose another location."
                    } else {
                        error.message()
                    };
                    if purpose == Purpose::Export {
                        self.preferences.export_status = text.into();
                    } else {
                        self.preferences.result = text.into();
                    }
                    if let Some(w) = &self.settings_window {
                        w.say(text)?;
                    }
                    self.sync_preferences(owner == Some(job.owner))?;
                }
                Ok(None) => self.sync_preferences(owner == Some(job.owner))?,
                Ok(Some(Done::Saved(left))) => {
                    let text = match backup::left_out(&left) {
                        Some(left) => format!("Backup saved.\n{left}"),
                        None => "Backup saved.".into(),
                    };
                    if owner == Some(job.owner)
                        && let Some(w) = &self.settings_window
                    {
                        w.say(&text)?;
                    }
                    self.preferences.export_status = text;
                    self.sync_preferences(false)?;
                }
                Ok(Some(Done::Read { path, doc, facts })) => {
                    self.preferences.preview = Some(Preview {
                        path,
                        doc,
                        facts,
                        settings: self.settings.clone(),
                        pins: PinConfig::from_pins(&self.pins),
                        epoch: self.preferences.epoch,
                        shelf_count: self.shelf.shelf.entries().len(),
                    });
                    self.sync_preferences(true)?;
                }
                Ok(Some(Done::Validated(facts))) if purpose == Purpose::Undo => {
                    self.finish_undo(facts)?
                }
                Ok(Some(Done::Validated(facts))) => {
                    if purpose == Purpose::Refresh {
                        if let Some(p) = &mut self.preferences.preview {
                            p.settings = self.settings.clone();
                            p.pins = PinConfig::from_pins(&self.pins);
                            p.epoch = self.preferences.epoch;
                            p.shelf_count = self.shelf.shelf.entries().len();
                            p.facts = facts;
                        }
                        self.sync_preferences(true)?;
                    } else if purpose == Purpose::Apply {
                        let valid = self.preferences.reviewed(&facts);
                        if valid {
                            self.finish_import()?;
                        } else {
                            self.preferences.changed();
                            self.sync_preferences(true)?;
                        }
                    }
                }
                // The prayer record's own worker answers in `poll_prayer_log`.
                Ok(Some(Done::Prayers(..) | Done::Kept(_))) => {}
            }
        }
        self.sync_preferences(false)
    }
    fn finish_import(&mut self) -> Result<()> {
        if self.preferences.undo.is_some() {
            return Ok(());
        }
        let Some(preview) = self.preferences.preview.take() else {
            return Ok(());
        };
        let (settings, pins, _) = preview.proposed();
        let before = self.settings.clone();
        if !self
            .preferences
            .stage_import(&before, PinConfig::from_pins(&self.pins))
        {
            self.preferences.preview = Some(preview);
            return Ok(());
        }
        // Hold the before image before any fallible live operation. Even device loss leaves Undo available.
        let result = self.apply_settings(settings.clone());
        self.replace_backup_pins(&pins);
        let actual = backup::values(&self.settings);
        let mut refused: Vec<String> = backup::values(&settings)
            .into_iter()
            .filter(|(k, v)| actual.get(k) != Some(v))
            .map(|(k, _)| backup::setting_name(&k))
            .collect();
        let result = result.and(self.restore_refused_hotkeys(&settings, &before, &mut refused));
        if let Some(undo) = &mut self.preferences.undo {
            undo.applied = self.settings.clone();
            undo.pins_applied = PinConfig::from_pins(&self.pins);
        }
        if result.is_err() {
            refused.push("Display changes need another try.".into());
        }
        let status = if result.is_err() {
            "Imported. Some choices couldn't apply."
        } else if self.store_path.is_none() {
            "Imported. Changes aren't saved yet."
        } else if refused.is_empty() {
            "Settings and pins imported."
        } else {
            "Imported. Some choices couldn't apply."
        };
        self.preferences.result = if refused.is_empty() {
            status.into()
        } else {
            format!("{status}\n{}", refused.join("\n"))
        };
        if let Some(w) = &mut self.settings_window {
            w.set_current(&self.settings)?;
            w.say(status)?;
        }
        self.sync_preferences(true)?;
        if let Err(error) = result {
            eprintln!("Import live apply: {error}");
            if self.graphics.lost(&error) {
                self.lose_graphics();
            } else {
                self.request_topology();
            }
        }
        Ok(())
    }
    fn restore_refused_hotkeys(
        &mut self,
        proposed: &Settings,
        before: &Settings,
        refused: &mut Vec<String>,
    ) -> Result<()> {
        let mut actual = self.settings.clone();
        for (i, clash) in self.hotkeys.conflicts().into_iter().enumerate() {
            let keys = |settings: &Settings| (settings.hotkeys[i], settings.hotkey_keys[i]);
            if clash && keys(proposed) != keys(before) {
                (actual.hotkeys[i], actual.hotkey_keys[i]) = keys(before);
                let key = format!("hk{}", hotkeys::KEYS[i]);
                refused.push(format!("Shortcut taken: {}.", backup::setting_name(&key)));
            }
        }
        self.apply_settings(actual)
    }
    fn replace_backup_pins(&mut self, pins: &PinConfig) {
        let pins = pins.to_pins();
        self.change_pins(|current| {
            if current == &pins {
                false
            } else {
                *current = pins;
                true
            }
        });
    }
    fn finish_undo(&mut self, facts: backup::Facts) -> Result<()> {
        let Some(undo) = &self.preferences.undo else {
            return Ok(());
        };
        // Recompute at activation/completion from the host, never from a window's old clone.
        let (mut next, pins, mut kept) = undo.restore(
            &self.settings,
            &PinConfig::from_pins(&self.pins),
            self.shelf.shelf.entries().len(),
        );
        let checked = self.preferences.undo_target.take();
        if next.prayer_sound != self.settings.prayer_sound
            && (checked
                .as_ref()
                .is_none_or(|target| target.0.prayer_sound != next.prayer_sound)
                || !facts.sound_ok)
        {
            kept.push("Prayer sound".into());
            next.prayer_sound = self.settings.prayer_sound.clone();
        }
        let before = self.settings.clone();
        let result = self.apply_settings(next.clone());
        let result = result.and(self.restore_refused_hotkeys(&next, &before, &mut kept));
        self.replace_backup_pins(&pins);
        if result.is_err() {
            self.preferences.result = "Couldn't finish Undo. Try again.".into();
            return self.sync_preferences(true);
        }
        self.preferences.undo = None;
        let status = if kept.is_empty() {
            "Import undone."
        } else {
            "Import undone. Later edits kept."
        };
        self.preferences.result = format!("{status}\n{}", kept.join("\n"));
        if let Some(w) = &mut self.settings_window {
            w.set_current(&self.settings)?;
            w.say(status)?;
        }
        self.sync_preferences(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_only_shelf_batch_does_not_complete_the_lesson() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\old.txt"]);
        let mut kept = false;
        add_shelf_batch(&mut shelf, &[r"C:\OLD.txt".into()], &mut kept);
        assert!(!kept);
    }

    #[test]
    fn rejected_shelf_batch_does_not_complete_the_lesson() {
        let mut kept = false;
        add_shelf_batch(&mut Shelf::default(), &["relative.txt".into()], &mut kept);
        assert!(!kept);
    }

    #[test]
    fn mixed_shelf_batch_keeps_success_after_a_later_rejection() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\old.txt"]);
        let mut kept = false;
        let paths = [
            "relative.txt".into(),
            r"C:\old.txt".into(),
            r"C:\new.txt".into(),
        ];
        assert_eq!(add_shelf_batch(&mut shelf, &paths, &mut kept), 1);
        assert!(kept);
        add_shelf_batch(&mut shelf, &["".into()], &mut kept);
        assert!(kept);
    }

    #[test]
    fn shelf_replacement_at_capacity_completes_the_lesson() {
        let mut shelf = Shelf::default();
        shelf.set_cap(1);
        shelf.add_all(&[r"C:\old.txt"]);
        let mut kept = false;
        add_shelf_batch(&mut shelf, &[r"C:\new.txt".into()], &mut kept);
        assert!(kept);
        assert_eq!(shelf.entries().len(), 1);
    }

    #[test]
    fn picker_and_drop_share_the_same_shelf_acceptance_rule() {
        let picked = [String::from(r"C:\one.txt")];
        let dropped = [String::from(r"C:\one.txt"), "relative.txt".into()];
        for paths in [picked.as_slice(), dropped.as_slice()] {
            let mut shelf = Shelf::default();
            let mut kept = false;
            add_shelf_batch(&mut shelf, paths, &mut kept);
            assert!(kept);
            let mut replay = false;
            add_shelf_batch(&mut shelf, paths, &mut replay);
            assert!(!replay);
        }
    }

    fn seen(open: bool) -> Seen {
        Seen {
            ready: true,
            open,
            shelf: true,
            timer_tab: true,
            running: false,
        }
    }
    fn at(line: Line) -> Greeting {
        Greeting {
            line,
            ..Greeting::default()
        }
    }

    #[test]
    fn the_hello_waits_for_settings_then_opens_and_invites_a_file() {
        let closed = Seen {
            ready: false,
            ..seen(false)
        };
        assert_eq!(greeting_line(&at(Line::Wait), &closed), None);
        assert_eq!(greeting_line(&at(Line::Wait), &seen(true)), None);
        assert_eq!(
            greeting_line(&at(Line::Wait), &seen(false)),
            Some(Line::Open)
        );
        // A notice opening the notch is not the user opening it.
        assert_eq!(greeting_line(&at(Line::Open), &seen(true)), None);
        let opened = Greeting {
            opened: true,
            ..at(Line::Open)
        };
        assert_eq!(greeting_line(&opened, &seen(true)), Some(Line::Drop));
        let clicked = Greeting {
            clicked: true,
            ..at(Line::Open)
        };
        assert_eq!(greeting_line(&clicked, &seen(false)), Some(Line::Drop));
        // Waiting on a file: open, or closed without having been opened again.
        assert_eq!(greeting_line(&at(Line::Drop), &seen(true)), None);
        assert_eq!(greeting_line(&at(Line::Drop), &seen(false)), None);
    }

    #[test]
    fn only_a_new_file_reaches_the_drag_line_and_a_click_never_does() {
        let kept = Greeting {
            kept: true,
            ..at(Line::Drop)
        };
        assert_eq!(greeting_line(&kept, &seen(true)), Some(Line::Drag));
        // A click declines the file lesson: the timer hint (on the closed notch), never retrieval copy.
        let clicked = Greeting {
            clicked: true,
            ..at(Line::Drop)
        };
        assert_eq!(greeting_line(&clicked, &seen(false)), Some(Line::Timer));
        assert_eq!(greeting_line(&clicked, &seen(true)), Some(Line::Timer));
        // One more open and close with no new file declines it too.
        let opened = Greeting {
            opened: true,
            ..at(Line::Drop)
        };
        assert_eq!(greeting_line(&opened, &seen(false)), Some(Line::Timer));
        // A click on line 1 is not a file either.
        let clicked = Greeting {
            clicked: true,
            ..at(Line::Open)
        };
        assert_ne!(greeting_line(&clicked, &seen(true)), Some(Line::Drag));
    }

    #[test]
    fn an_early_drop_skips_the_invitation_and_a_closed_notch_skips_the_drag_line() {
        let early = Greeting {
            kept: true,
            ..at(Line::Open)
        };
        assert_eq!(greeting_line(&early, &seen(true)), Some(Line::Drag));
        // Line 3 never shows on the closed notch: closed, the hello moves to the menu cue.
        assert_eq!(greeting_line(&early, &seen(false)), Some(Line::Menu));
        let kept = Greeting {
            kept: true,
            ..at(Line::Drop)
        };
        assert_eq!(greeting_line(&kept, &seen(false)), Some(Line::Menu));
        // Closing before a drag moves on to the last line; a click does too, once the notch closes.
        assert_eq!(greeting_line(&at(Line::Drag), &seen(true)), None);
        assert_eq!(
            greeting_line(&at(Line::Drag), &seen(false)),
            Some(Line::Menu)
        );
        let clicked = Greeting {
            clicked: true,
            ..at(Line::Drag)
        };
        assert_eq!(greeting_line(&clicked, &seen(true)), None);
        assert_eq!(greeting_line(&clicked, &seen(false)), Some(Line::Menu));
        assert_eq!(greeting_line(&at(Line::Menu), &seen(false)), None);
    }

    #[test]
    fn shelf_off_or_full_leaves_out_the_file_lesson() {
        let opened = Greeting {
            opened: true,
            ..at(Line::Open)
        };
        let no_shelf = Seen {
            shelf: false,
            ..seen(false)
        };
        assert_eq!(greeting_line(&opened, &no_shelf), Some(Line::Timer));
        let nothing = Seen {
            timer_tab: false,
            ..no_shelf
        };
        assert_eq!(greeting_line(&opened, &nothing), Some(Line::Menu));
        // The menu cue is a closed-notch line: it waits while the notch is open.
        let open = Seen {
            open: true,
            ..nothing
        };
        assert_eq!(greeting_line(&opened, &open), None);
    }

    #[test]
    fn the_timer_hint_is_left_out_while_a_timer_runs_and_waits_for_a_start_or_close() {
        let clicked = Greeting {
            clicked: true,
            ..at(Line::Drop)
        };
        let busy = Seen {
            running: true,
            ..seen(false)
        };
        assert_eq!(greeting_line(&clicked, &busy), Some(Line::Menu));
        let off = Seen {
            timer_tab: false,
            ..seen(false)
        };
        assert_eq!(greeting_line(&clicked, &off), Some(Line::Menu));
        // The row click itself opens the Timer page; it does not end the hint.
        let hint = Greeting {
            clicked: true,
            ..at(Line::Timer)
        };
        assert_eq!(greeting_line(&hint, &seen(true)), None);
        let opened = Greeting {
            opened: true,
            ..hint
        };
        assert_eq!(greeting_line(&opened, &seen(true)), None);
        assert_eq!(greeting_line(&opened, &seen(false)), Some(Line::Menu));
        // A start counts, and line 4 waits until the notch closes.
        let started = Seen {
            running: true,
            ..seen(true)
        };
        assert_eq!(greeting_line(&at(Line::Timer), &started), None);
        let started = Seen {
            open: false,
            ..started
        };
        assert_eq!(greeting_line(&at(Line::Timer), &started), Some(Line::Menu));
    }

    #[test]
    fn a_replay_starts_over_and_counts_no_file_from_before() {
        let mut state = Preferences::new(false, None);
        assert!(state.greeting.is_none());
        state.greeting = Some(Greeting::default());
        let g = state.greeting.unwrap();
        assert!(g.line == Line::Wait && !g.kept);
        let opened = Greeting {
            opened: true,
            ..at(Line::Open)
        };
        assert_eq!(greeting_line(&opened, &seen(true)), Some(Line::Drop));
    }

    #[test]
    fn hello_copy_stays_brief() {
        for line in [OPEN, CLICK_TO_OPEN, DROP, TIMER, DRAG, MENU] {
            assert!(
                line.split(' ').count() <= 7 && line.ends_with('.'),
                "{line}"
            );
            assert!(!line.contains('!') && !line.contains('\u{2014}'), "{line}");
        }
    }

    #[test]
    fn skip_drops_only_the_hellos_waiting_lines() {
        let now = Instant::now();
        let mut power = Power::default();
        let hold = Duration::from_secs(8);
        assert!(power.announce(
            "Asr".into(),
            now,
            hold,
            power::Extra::Peek(power::Mark::Prayer)
        ));
        power.announce(DROP.into(), now, hold, power::Extra::Hello(true));
        power.announce(
            "Saved.".into(),
            now,
            hold,
            power::Extra::Peek(power::Mark::Notice),
        );
        assert!(power.waiting(power::Extra::Hello(true)));
        power.forget(power::Extra::Hello(true));
        power.forget(power::Extra::Hello(false));
        assert!(!power.waiting(power::Extra::Hello(true)));
        assert!(power.waiting(power::Extra::Peek(power::Mark::Notice)));
        assert_eq!(power.text(), Some("Asr"));
    }

    fn preview() -> Preview {
        Preview {
            path: r"C:\reviewed.roqa-backup".into(),
            doc: backup::parse(b"roqa-backup=1\n[settings]\neyes=0\nshelfcap=2\nend\n").unwrap(),
            facts: backup::Facts {
                sound_ok: true,
                missing: vec![],
            },
            settings: Settings::default(),
            pins: PinConfig::from_pins(&Pins::default()),
            epoch: 0,
            shelf_count: 1,
        }
    }
    #[test]
    fn settings_and_pin_events_and_changed_validation_facts_invalidate_review() {
        let mut state = Preferences::new(false, None);
        state.preview = Some(preview());
        let facts = state.preview.as_ref().unwrap().facts.clone();
        assert!(state.reviewed(&facts));
        state.changed();
        assert!(!state.reviewed(&facts));
        state.preview.as_mut().unwrap().epoch = state.epoch;
        assert!(state.reviewed(&facts));
        assert!(!state.reviewed(&backup::Facts {
            sound_ok: false,
            missing: vec![]
        }));
        // Refresh uses this immutable parsed document, not another read of a replaceable source path.
        assert_eq!(state.preview.as_ref().unwrap().doc.settings["eyes"], "0");
    }
    #[test]
    fn shelf_events_only_invalidate_a_changed_capacity_adjustment() {
        let mut state = Preferences::new(false, None);
        state.preview = Some(preview());
        state.shelf_changed(2);
        assert_eq!(state.epoch, 0);
        state.shelf_changed(3);
        assert_eq!(state.epoch, 1);
    }
    #[test]
    fn a_second_import_cannot_replace_undo_and_window_closure_cannot_release_it() {
        let mut state = Preferences::new(false, None);
        let before = Settings {
            city: "First".into(),
            ..Default::default()
        };
        let pins = PinConfig::from_pins(&Pins::default());
        assert!(state.stage_import(&before, pins.clone()));
        state.owner_opened(); // A new Settings owner drops un-applied data only.
        state.changed();
        assert!(!state.stage_import(&Settings::default(), pins.clone()));
        assert_eq!(state.undo.as_ref().unwrap().before, before);
        let current = Settings {
            city: "Later".into(),
            ..Default::default()
        };
        let (next, _, _) = state.undo.as_ref().unwrap().restore(&current, &pins, 0);
        assert_eq!(next.city, "Later");
    }
}
