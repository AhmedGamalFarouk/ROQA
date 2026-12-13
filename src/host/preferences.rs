//! The host owns import review and Undo across the Settings window's lifetime.
use super::*;
use crate::{
    backup::{self, PinConfig, Preview, Undo},
    backup_io::{Done, Job, Task},
    settings_window::{BackupView, ExtraAction},
};

const GREETING: [&str; 4] = [
    "Hover to open me.",
    "Pick a tab to switch.",
    "Drop a file to keep it.",
    "Right-click for more.",
];
/// Line 1 for those who open the notch by clicking.
const CLICK_TO_OPEN: &str = "Click me to open.";
/// Whether `text` is a line of the hello (a click on it moves the hello on).
pub(super) fn is_hello(text: &str) -> bool {
    text == CLICK_TO_OPEN || GREETING.contains(&text)
}
/// The hello in progress: the line last shown (0 before the first), the tab then, whether the user has opened the
/// notch since, whether a file landed on the Shelf since, and whether a click closed the line.
#[derive(Clone, Copy, Default)]
struct Greeting {
    line: u8,
    tab: Tab,
    opened: bool,
    kept: bool,
    clicked: bool,
}
/// What the hello waits on now.
struct Seen {
    /// Settings is closed and the first run is marked.
    ready: bool,
    /// The notch is open by the user (not by a notice).
    user_open: bool,
    open: bool,
    picked: bool,
    shelf: bool,
}
/// The hello's next line (1 to 4) after `g.line`, or `None` while it waits: Settings closing, the notch opened by the
/// user, a tab picked or the notch closing, a file kept on the Shelf (skipped while its tab is off) or the notch
/// opened and closed again. A click on a line moves on too.
fn greeting_line(g: &Greeting, s: &Seen) -> Option<u8> {
    let done = match g.line {
        0 => s.ready,
        1 => g.clicked || s.user_open,
        2 => g.clicked || s.picked || !s.open,
        3 => g.clicked || g.kept || (g.opened && !s.open),
        _ => return None,
    };
    done.then_some(if g.line == 2 && !s.shelf {
        4
    } else {
        g.line + 1
    })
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
}
impl Preferences {
    pub fn new(first_run: bool) -> Self {
        Self {
            first_run,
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
            added > 0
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
    /// A new install: the guide is marked seen at once and the notch says hello (Settings stays closed).
    pub(super) fn start_first_guide(&mut self) {
        if self.preferences.first_run {
            self.mark_guide_seen();
            self.refresh_greeting();
        }
    }
    /// A click closed a line of the hello: it moves on.
    pub(super) fn greeting_clicked(&mut self) {
        if let Some(g) = &mut self.preferences.greeting {
            g.clicked = true;
        }
        self.refresh_greeting();
    }
    /// The first-run hello (`cook/design/first-run-greeting.md`): each notice line shows once the user has done what the
    /// one before taught. It waits for Settings to close and for a full-screen app to end.
    pub(super) fn refresh_greeting(&mut self) {
        if self.preferences.greeting.is_none() {
            return;
        }
        let open = self.surfaces.iter().any(Surface::expanded);
        let page = self.page();
        let user_open = open && self.power.text().is_none();
        let Some(g) = &mut self.preferences.greeting else {
            return;
        };
        g.opened |= user_open;
        let seen = Seen {
            ready: self.settings_window.is_none() && !self.preferences.first_run,
            user_open,
            open,
            picked: page != g.tab,
            shelf: self.pages.tabs.on(Tab::Shelf),
        };
        let Some(line) = greeting_line(g, &seen) else {
            return;
        };
        if !self.fullscreen.is_empty() {
            return;
        }
        let now = Instant::now();
        let text = if line == 1 && self.settings.open_click {
            CLICK_TO_OPEN
        } else {
            GREETING[usize::from(line) - 1]
        };
        self.show_notice(text.into(), now);
        self.preferences.greeting = (usize::from(line) < GREETING.len()).then_some(Greeting {
            line,
            tab: page,
            ..Greeting::default()
        });
        if line == 1 && self.pages.eyes.as_mut().is_some_and(|eyes| eyes.poke(now)) {
            self.request_notches(Repaint::Full, |_| true);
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
        catalog: &mut Catalog,
    ) -> Result<()> {
        self.preferences.dirty = true;
        match action {
            ExtraAction::DismissResult if self.preferences.undo.is_none() => {
                self.preferences.result.clear();
                self.sync_preferences(false)?;
            }
            ExtraAction::Hello => self.preferences.greeting = Some(Greeting::default()),
            ExtraAction::Update => self.update_click(),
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
            _ => {}
        }
        // Apply always completes through the same host pass as its validated worker result.
        let _ = catalog;
        Ok(())
    }
    pub(super) fn poll_preferences(&mut self, catalog: &mut Catalog) -> Result<()> {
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
                Ok(Some(Done::Saved)) => {
                    self.preferences.export_status = "Backup saved.".into();
                    if owner == Some(job.owner)
                        && let Some(w) = &self.settings_window
                    {
                        w.say("Backup saved.")?;
                    }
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
                    self.finish_undo(facts, catalog)?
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
                            self.finish_import(catalog)?;
                        } else {
                            self.preferences.changed();
                            self.sync_preferences(true)?;
                        }
                    }
                }
            }
        }
        self.sync_preferences(false)
    }
    fn finish_import(&mut self, catalog: &mut Catalog) -> Result<()> {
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
        let result = self.apply_settings(settings.clone(), catalog);
        self.replace_backup_pins(&pins);
        let actual = backup::values(&self.settings);
        let mut refused: Vec<String> = backup::values(&settings)
            .into_iter()
            .filter(|(k, v)| actual.get(k) != Some(v))
            .map(|(k, _)| backup::setting_name(&k))
            .collect();
        let result =
            result.and(self.restore_refused_hotkeys(&settings, &before, &mut refused, catalog));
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
        catalog: &mut Catalog,
    ) -> Result<()> {
        let mut actual = self.settings.clone();
        for (i, clash) in self.hotkeys.conflicts().into_iter().enumerate() {
            if clash && proposed.hotkeys[i] != before.hotkeys[i] {
                actual.hotkeys[i] = before.hotkeys[i];
                refused.push(format!("{} shortcut is taken.", hotkeys::KEYS[i]));
            }
        }
        self.apply_settings(actual, catalog)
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
    fn finish_undo(&mut self, facts: backup::Facts, catalog: &mut Catalog) -> Result<()> {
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
        let result = self.apply_settings(next.clone(), catalog);
        let result = result.and(self.restore_refused_hotkeys(&next, &before, &mut kept, catalog));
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

    #[test]
    fn the_hello_goes_in_order_and_waits_for_what_the_user_does() {
        let at = |line: u8| Greeting {
            line,
            ..Greeting::default()
        };
        let seen = |ready, user_open, open, picked, shelf| Seen {
            ready,
            user_open,
            open,
            picked,
            shelf,
        };
        assert_eq!(
            greeting_line(&at(0), &seen(false, false, false, false, true)),
            None
        );
        assert_eq!(
            greeting_line(&at(0), &seen(true, false, false, false, true)),
            Some(1)
        );
        // A notice opening the notch is not the user opening it.
        assert_eq!(
            greeting_line(&at(1), &seen(true, false, true, false, true)),
            None
        );
        assert_eq!(
            greeting_line(&at(1), &seen(true, true, true, false, true)),
            Some(2)
        );
        assert_eq!(
            greeting_line(&at(2), &seen(true, true, true, false, true)),
            None
        );
        assert_eq!(
            greeting_line(&at(2), &seen(true, true, true, true, true)),
            Some(3)
        );
        assert_eq!(
            greeting_line(&at(2), &seen(true, false, false, false, true)),
            Some(3)
        );
        // No Shelf tab: the drop line is skipped, never waited on.
        assert_eq!(
            greeting_line(&at(2), &seen(true, true, true, true, false)),
            Some(4)
        );
        let open = seen(true, true, true, false, true);
        assert_eq!(greeting_line(&at(3), &open), None);
        let kept = Greeting {
            kept: true,
            ..at(3)
        };
        assert_eq!(greeting_line(&kept, &open), Some(4));
        let opened = Greeting {
            opened: true,
            ..at(3)
        };
        assert_eq!(
            greeting_line(&opened, &seen(true, false, false, false, true)),
            Some(4)
        );
        // A click on a line moves on; the last line has shown once and ends the hello.
        let clicked = Greeting {
            clicked: true,
            ..at(1)
        };
        assert_eq!(
            greeting_line(&clicked, &seen(true, false, false, false, true)),
            Some(2)
        );
        assert_eq!(greeting_line(&at(4), &open), None);
        assert!(is_hello("Drop a file to keep it.") && is_hello(CLICK_TO_OPEN) && !is_hello("Asr"));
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
        let mut state = Preferences::new(false);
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
        let mut state = Preferences::new(false);
        state.preview = Some(preview());
        state.shelf_changed(2);
        assert_eq!(state.epoch, 0);
        state.shelf_changed(3);
        assert_eq!(state.epoch, 1);
    }
    #[test]
    fn a_second_import_cannot_replace_undo_and_window_closure_cannot_release_it() {
        let mut state = Preferences::new(false);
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
