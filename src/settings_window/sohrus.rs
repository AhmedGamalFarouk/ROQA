//! Page order, inline backups and the update and reset rows. Host data never lives in a draft Settings clone.
use super::*;
use crate::removal::{self, Step};
use crate::tabs::{Tab, Visible};

pub(super) const PAGE_SUMMARY: usize = 0x210;
pub(super) const PAGE_PICK: usize = 0x211;
pub(super) const PAGE_EARLIER: usize = 0x212;
pub(super) const PAGE_LATER: usize = 0x213;
pub(super) const BACKUP_TEXT: usize = 0x220;
pub(super) const BACKUP_EXPORT: usize = 0x221;
pub(super) const BACKUP_IMPORT: usize = 0x222;
pub(super) const BACKUP_CANCEL: usize = 0x223;
pub(super) const BACKUP_APPLY: usize = 0x224;
pub(super) const BACKUP_REFRESH: usize = 0x225;
pub(super) const BACKUP_UNDO: usize = 0x226;
pub(super) const BACKUP_KEEP: usize = 0x227;
pub(super) const RESET_KEEP: usize = 0x228;
pub(super) const RESET_YES: usize = 0x229;
pub(super) const REMOVE: usize = 0x22a;
pub(super) const REMOVE_TEXT: usize = 0x22b;
pub(super) const REMOVE_DATA: usize = 0x22c;
pub(super) const REMOVE_KEEP: usize = 0x22d;
pub(super) const REMOVE_YES: usize = 0x22e;
pub(super) const UPD_TEXT: usize = 0x240;
pub(super) const UPD_BTN: usize = 0x241;
pub(super) const GUIDE_SHOW: usize = 0x231;
pub(super) const LICENCES: usize = 0x232;
/// The Prayer tracking card's record rows: what is kept, Export, Restore (and its in-place question), Clear (and its).
pub(super) const PLOG_TEXT: usize = 0x250;
pub(super) const PLOG_EXPORT: usize = 0x251;
pub(super) const PLOG_IMPORT: usize = 0x252;
pub(super) const PLOG_KEEP: usize = 0x253;
pub(super) const PLOG_RESTORE: usize = 0x254;
pub(super) const PLOG_CLEAR: usize = 0x255;
pub(super) const PLOG_CLEAR_KEEP: usize = 0x256;
pub(super) const PLOG_CLEAR_YES: usize = 0x257;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtraAction {
    Export,
    Import,
    Cancel,
    Apply,
    Refresh,
    Undo,
    Keep,
    DismissResult,
    /// The mascot comes to the monitor this window is on.
    MascotHere,
    /// Replay the hello: it plays on the notch once Settings closes.
    Hello,
    /// Asks for the city in the small box.
    City,
    /// Opens the open-source notices.
    Licences,
    /// Saves one problem report where the person picks.
    Report,
    /// The About update row's button: Update, Cancel, Restart or Open release page.
    Update,
    /// Remove ROQA's pending steps (`remove_request`).
    Remove,
    /// The removal is over and the person quits: some steps failed, or its results were read.
    QuitAnyway,
    /// The prayer record: save a copy, choose a file to restore, answer its question, and the confirmed Clear.
    PrayerExport,
    PrayerImport,
    PrayerKeep,
    PrayerRestore,
    PrayerClear,
}
/// The prayer record rows as the host describes them: what is kept, and a restore's question while one waits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogView {
    pub text: String,
    pub question: Option<String>,
    pub busy: bool,
    /// Removing ROQA's folder would lose prayer history (`kept::any`).
    pub history: bool,
    /// This month's five marks a day; empty without a record.
    pub month: Vec<[crate::tracking::Mark; crate::tracking::PRAYERS]>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupView {
    pub text: String,
    pub preview: bool,
    pub changed: bool,
    pub stale: bool,
    pub undo: bool,
    pub busy: bool,
    pub saving: bool,
    pub applying: bool,
    /// What Import changes, in one line (the Import row's caption).
    pub caption: String,
}
#[derive(Default)]
pub(super) struct Extras {
    pub owner: u64,
    pub selected: Option<Tab>,
    pub action: Option<ExtraAction>,
    pub backup: BackupView,
    /// The Reset row asks before it resets: Keep and Reset replace its button.
    pub reset: bool,
    /// The About update row: its words and its button (empty hides each).
    pub update: (String, &'static str),
    /// The Remove ROQA review, open in place of its button (`cook/design/remove-roqa.md`).
    pub remove: Option<Remove>,
    /// The prayer record rows, and whether Clear asks its question in place.
    pub log: LogView,
    pub clearing: bool,
    /// Today's calculated prayer times (`prayer::unshifted`), for the shift rows; none without a place.
    pub times: Option<[i32; 5]>,
    /// The country of the place in use, after its region (`cities::Place::area`); empty when not known.
    pub area: String,
    /// Why the mascot is not where it lives; empty at home.
    pub mascot: &'static str,
}
/// The removal steps and what happened to each (`None` until it ran), the delete switch, and whether it runs now.
#[derive(Default)]
pub(super) struct Remove {
    pub steps: Vec<(Step, Option<bool>)>,
    pub delete: bool,
    pub working: bool,
    /// The copies of the prayer record made so far, and whether the last try could not make one.
    pub copies: Vec<std::path::PathBuf>,
    pub uncopied: bool,
}
impl Remove {
    fn failed(&self) -> bool {
        self.steps.iter().any(|s| s.1 == Some(false))
    }
    /// Everything is removed and a copy was kept: the results stay until ROQA quits.
    fn finished(&self) -> bool {
        self.steps.iter().all(|s| s.1 == Some(true))
    }
}
static OWNER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
impl Extras {
    pub fn new() -> Self {
        Self {
            owner: OWNER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            ..Default::default()
        }
    }
    pub fn visible(&self, id: usize) -> bool {
        let b = &self.backup;
        match id {
            BACKUP_EXPORT => !b.preview,
            BACKUP_IMPORT => !b.preview && !b.undo,
            BACKUP_CANCEL => b.preview,
            BACKUP_APPLY => b.preview && b.changed && !b.stale,
            BACKUP_REFRESH => b.preview && b.stale,
            BACKUP_UNDO | BACKUP_KEEP => b.undo,
            UPD_TEXT => !self.update.0.is_empty() && self.update.1.is_empty(),
            UPD_BTN => !self.update.1.is_empty(),
            RESET => !self.reset,
            RESET_KEEP | RESET_YES => self.reset,
            REMOVE => self.remove.is_none(),
            REMOVE_TEXT => self.remove.is_some(),
            REMOVE_DATA => self
                .remove
                .as_ref()
                .is_some_and(|r| !r.working && !r.failed() && !r.finished()),
            REMOVE_KEEP => self.remove.as_ref().is_some_and(|r| !r.working),
            REMOVE_YES => self.remove_open(),
            PLOG_IMPORT => self.log.question.is_none(),
            PLOG_KEEP | PLOG_RESTORE => self.log.question.is_some(),
            PLOG_CLEAR => !self.clearing,
            PLOG_CLEAR_KEEP | PLOG_CLEAR_YES => self.clearing,
            _ => true,
        }
    }
    /// The Remove ROQA review waits for an answer: not while it runs, nor once everything is removed.
    pub fn remove_open(&self) -> bool {
        self.remove
            .as_ref()
            .is_some_and(|r| !r.working && !r.finished())
    }
    /// Leaving the page answers Keep to an open Reset or Remove question (never to a removal that runs or is done).
    pub fn leave(&mut self) -> bool {
        std::mem::take(&mut self.reset)
            | std::mem::take(&mut self.clearing)
            | self
                .remove
                .take_if(|r| !r.working && !r.finished())
                .is_some()
    }
}
impl SettingsWindow {
    pub fn owner_id(&self) -> u64 {
        self.extras.owner
    }
    pub fn owner_hwnd(&self) -> HWND {
        self.window
    }
    pub fn take_extra(&mut self) -> Option<ExtraAction> {
        self.extras.action.take()
    }
    pub fn set_current(&mut self, settings: &Settings) -> Result<()> {
        let restyle = self.current.theme != settings.theme
            || self.current.match_accent != settings.match_accent
            || self.current.text_contrast != settings.text_contrast;
        self.current = settings.clone();
        // Imported paths were validated by the worker. Do not repeat a disk probe on the UI thread.
        let known = self.sounds.len();
        let own = settings.prayer_sounds.iter().map(String::as_str);
        muslim::keep_paths(
            &mut self.sounds,
            [settings.prayer_sound.as_str(), &settings.iftar_sound]
                .into_iter()
                .chain(own),
        );
        for path in &self.sounds[known..] {
            for list in [PSOUND, ISOUND] {
                add_row(self.h(list), &prayer_tab::label(path));
            }
        }
        self.show(settings);
        self.refresh_page_order()?;
        if restyle {
            self.relayout()
        } else {
            self.layout()
        }
    }
    fn note(&self, id: usize, words: &str) -> Result<()> {
        if let Some(item) = self.items.iter().find(|i| i.id == id) {
            set_text(item.label, words)?;
        }
        Ok(())
    }
    pub fn set_backup(&mut self, view: BackupView, focus: bool) -> Result<()> {
        if view == self.extras.backup && !focus {
            return Ok(());
        }
        self.extras.backup = view;
        let b = &self.extras.backup;
        self.note(
            BACKUP_TEXT,
            if b.text.is_empty() {
                "Settings and pins, in one file."
            } else {
                b.text
                    .strip_prefix("Review backup\n")
                    .or_else(|| b.text.strip_prefix("Backup imported\n"))
                    .unwrap_or(&b.text)
            },
        )?;
        set_text(
            self.h(BACKUP_EXPORT),
            if b.saving { "Saving..." } else { "Export file" },
        )?;
        set_text(
            self.h(BACKUP_IMPORT),
            if b.busy {
                "Reading..."
            } else {
                "Choose backup"
            },
        )?;
        set_text(
            self.h(BACKUP_APPLY),
            if b.applying {
                "Importing..."
            } else {
                "Import backup"
            },
        )?;
        if let Some(item) = self.items.iter().find(|i| i.id == BACKUP_APPLY) {
            set_text(item.label, &b.caption)?;
            draw::set_ink(item.label, Ink::Reason);
        }
        for id in [
            BACKUP_EXPORT,
            BACKUP_IMPORT,
            BACKUP_CANCEL,
            BACKUP_APPLY,
            BACKUP_REFRESH,
            BACKUP_UNDO,
            BACKUP_KEEP,
        ] {
            // SAFETY: owned live child controls.
            let _ = unsafe { EnableWindow(self.h(id), !b.busy) };
        }
        let focus_id = if b.preview {
            BACKUP_CANCEL
        } else if b.undo {
            BACKUP_UNDO
        } else {
            BACKUP_IMPORT
        };
        self.refresh_extra_visibility();
        self.layout()?;
        if focus {
            self.focus_extra(focus_id)?;
            if self.extras.backup.preview {
                self.reveal_extra_top(BACKUP_TEXT)?;
            }
        }
        Ok(())
    }
    /// The prayer record rows follow the host: what is kept, and a restore's question (which takes focus).
    pub fn set_prayer_log(&mut self, view: LogView) -> Result<()> {
        if view == self.extras.log {
            return Ok(());
        }
        let asks = view.question.is_some() && self.extras.log.question.is_none();
        let drawn = view.month != self.extras.log.month;
        self.note(PLOG_TEXT, &view.text)?;
        if let Some(item) = self.items.iter().find(|i| i.id == PLOG_KEEP) {
            set_text(item.label, view.question.as_deref().unwrap_or_default())?;
        }
        set_text(
            self.h(PLOG_EXPORT),
            if view.busy {
                "Working..."
            } else {
                "Export history"
            },
        )?;
        for id in PLOG_EXPORT..=PLOG_CLEAR_YES {
            // SAFETY: owned live child controls.
            let _ = unsafe { EnableWindow(self.h(id), !view.busy) };
        }
        self.extras.log = view;
        self.show_remove()?;
        if drawn {
            self.layout()?;
        }
        if asks {
            self.focus_extra(PLOG_KEEP)?;
        }
        Ok(())
    }
    /// The Clear history row's in-place question; either answer puts its button back and focuses it.
    pub(super) fn confirm_clear(&mut self, on: bool) -> Result<()> {
        self.extras.clearing = on;
        self.refresh_extra_visibility();
        self.layout()?;
        self.focus_extra(if on { PLOG_CLEAR_KEEP } else { PLOG_CLEAR })
    }
    /// The About update row follows `update.rs` (`Updater::about`).
    pub fn set_update(&mut self, view: (String, &'static str)) -> Result<()> {
        if view == self.extras.update {
            return Ok(());
        }
        self.note(UPD_TEXT, &view.0)?;
        if let Some(item) = self.items.iter().find(|item| item.id == UPD_BTN) {
            set_text(item.label, &view.0)?;
        }
        set_text(self.h(UPD_BTN), view.1)?;
        self.extras.update = view;
        self.refresh_extra_visibility();
        self.layout()
    }
    pub(super) fn refresh_extra_visibility(&self) {
        for item in &self.items {
            let show = self.extras.visible(item.id);
            for h in [item.h, item.label, item.cap]
                .into_iter()
                .filter(|h| !h.0.is_null())
            {
                // Import's caption says what it would change even while Import itself is hidden.
                let show = show
                    || (item.id == BACKUP_APPLY && h == item.label && self.extras.backup.preview);
                // SAFETY: our live controls, parent pages still govern page visibility.
                unsafe {
                    let _ = ShowWindow(h, if show { SW_SHOWNA } else { SW_HIDE });
                }
            }
        }
    }
    /// The Reset row's in-place question; either answer puts its button back and focuses it.
    pub(super) fn confirm_reset(&mut self, on: bool) -> Result<()> {
        self.extras.reset = on;
        self.refresh_extra_visibility();
        self.layout()?;
        self.focus_extra(if on { RESET_KEEP } else { RESET })
    }
    /// The Remove ROQA row's in-place review; closing it puts its button back and focuses it.
    pub(super) fn confirm_remove(&mut self, on: bool) -> Result<()> {
        self.extras.remove = on.then(|| Remove {
            steps: removal::here(self.current.autostart, self.current.hide_taskbar)
                .into_iter()
                .map(|step| (step, None))
                .collect(),
            ..Remove::default()
        });
        set_checked(self.h(REMOVE_DATA), false);
        self.show_remove()?;
        self.focus_extra(if on { REMOVE_KEEP } else { REMOVE })?;
        if on {
            self.reveal_extra_top(REMOVE_TEXT)?;
        }
        Ok(())
    }
    /// The review, or the results once a run left steps unfinished, and the question row that goes with it.
    fn show_remove(&mut self) -> Result<()> {
        if let Some(r) = &self.extras.remove {
            let (failed, finished) = (r.failed(), r.finished());
            let history = self.extras.log.history;
            set_text(
                self.h(REMOVE_DATA),
                if history {
                    "Also delete settings, pins and prayer history"
                } else {
                    "Also delete my settings and pins"
                },
            )?;
            if let Some(item) = self.items.iter().find(|i| i.id == REMOVE_DATA) {
                set_text(
                    item.cap,
                    if history {
                        "A copy of prayers is kept first."
                    } else {
                        "Off keeps them for next time."
                    },
                )?;
            }
            let lines = if failed || finished {
                let done: Vec<_> = r
                    .steps
                    .iter()
                    .map(|&(s, ok)| (s, ok == Some(true)))
                    .collect();
                removal::results(&done, r.delete, (!r.uncopied).then_some(&r.copies))
            } else {
                let steps: Vec<_> = r.steps.iter().map(|s| s.0).collect();
                removal::review(&steps, r.delete, history)
            };
            self.note(REMOVE_TEXT, &lines)?;
            if let Some(item) = self.items.iter().find(|i| i.id == REMOVE_KEEP) {
                set_text(
                    item.label,
                    if finished {
                        "Then delete roqa.exe yourself."
                    } else if failed {
                        "Some steps didn't finish."
                    } else {
                        "Remove ROQA from this PC?"
                    },
                )?;
            }
            set_text(
                self.h(REMOVE_KEEP),
                if finished {
                    "Quit ROQA"
                } else if failed {
                    "Try again"
                } else {
                    "Keep"
                },
            )?;
            set_text(
                self.h(REMOVE_YES),
                if failed { "Quit anyway" } else { "Remove" },
            )?;
        }
        self.refresh_extra_visibility();
        self.layout()
    }
    /// The steps still to run and whether settings go too, once Remove or Try again was pressed.
    pub fn remove_request(&self) -> Option<(Vec<Step>, bool)> {
        let r = self.extras.remove.as_ref().filter(|r| r.working)?;
        let todo = r.steps.iter().filter(|s| s.1 != Some(true)).map(|s| s.0);
        Some((todo.collect(), r.delete))
    }
    /// Everything is removed and the results, with where the copy is, show until ROQA quits.
    pub fn removed(&self) -> bool {
        self.extras.remove.as_ref().is_some_and(Remove::finished)
    }
    /// An earlier try kept a copy, so the results stay to say where even when this one finishes the rest.
    pub fn remove_kept_copy(&self) -> bool {
        let r = self.extras.remove.as_ref();
        r.is_some_and(|r| !r.copies.is_empty())
    }
    /// A run is over and ROQA still runs: the review turns into its results, also in a Settings opened again since,
    /// and Try again or Quit takes focus.
    pub fn set_remove_done(&mut self, outcome: removal::Outcome, delete: bool) -> Result<()> {
        let removal::Outcome { done, copies } = outcome;
        // A review opened in a Settings opened again since says nothing about this run.
        if !self.extras.remove.as_ref().is_some_and(|r| r.working) {
            self.extras.remove = Some(Remove {
                steps: done.iter().map(|&(step, _)| (step, None)).collect(),
                delete,
                ..Remove::default()
            });
        }
        let r = self.extras.remove.get_or_insert_default();
        for (step, ok) in &mut r.steps {
            if let Some(&(_, now)) = done.iter().find(|d| d.0 == *step) {
                *ok = Some(now);
            }
        }
        r.uncopied = copies.is_none();
        for path in copies.unwrap_or_default() {
            if !r.copies.contains(&path) {
                r.copies.push(path);
            }
        }
        r.working = false;
        self.say("")?;
        self.show_remove()?;
        self.focus_extra(REMOVE_KEEP)
    }
    fn focus_extra(&mut self, id: usize) -> Result<()> {
        let page = self
            .items
            .iter()
            .find(|i| i.id == id)
            .map_or(0, |i| usize::from(i.page));
        if self.page != page || self.search.is_open() {
            self.show_page(page)?;
        }
        // SAFETY: an explicit action, focus stays inside this live Settings dialog.
        unsafe {
            let _ = SetFocus(Some(self.h(id)));
        }
        self.reveal_focus()
    }
    fn reveal_extra_top(&mut self, id: usize) -> Result<()> {
        if let Some(item) = self.items.iter().find(|i| i.id == id) {
            let inset = self
                .font
                .as_ref()
                .map_or(44, |f| (44.0 * f.scale).round() as i32);
            self.jump(item.row.get().0 - inset)?;
        }
        Ok(())
    }
    pub(super) fn refresh_page_order(&mut self) -> Result<()> {
        let visible = Visible::ordered(self.current.tabs, self.current.page_order);
        let tabs = visible.as_slice();
        if !self.extras.selected.is_some_and(|t| visible.contains(t)) {
            self.extras.selected = tabs.first().copied();
        }
        self.note(
            PAGE_SUMMARY,
            if tabs.is_empty() {
                "No tabs on."
            } else {
                "Drag a tab, or use the buttons."
            },
        )?;
        let h = self.h(PAGE_PICK);
        // SAFETY: our own combo, strings are synchronously copied.
        unsafe {
            SendMessageW(h, CB_RESETCONTENT, None, None);
        }
        for (i, t) in tabs.iter().enumerate() {
            add_row(h, &format!("{} ({} of {})", t.name(), i + 1, tabs.len()));
        }
        if tabs.is_empty() {
            add_row(h, "No tabs on.");
        }
        let at = self.extras.selected.and_then(|t| visible.position(t));
        select(h, Some(at.unwrap_or(0)));
        for (id, enabled) in [
            (PAGE_PICK, !tabs.is_empty()),
            (PAGE_EARLIER, at.is_some_and(|i| i > 0)),
            (PAGE_LATER, at.is_some_and(|i| i + 1 < tabs.len())),
        ] {
            // SAFETY: live owned controls.
            unsafe {
                let _ = EnableWindow(self.h(id), enabled);
            }
        }
        Ok(())
    }
    pub(super) fn extra_click(&mut self, id: usize) -> Result<bool> {
        match id {
            PAGE_PICK => {
                self.extras.selected = chosen_row(self.h(id)).and_then(|i| {
                    Visible::ordered(self.current.tabs, self.current.page_order)
                        .as_slice()
                        .get(i)
                        .copied()
                });
                self.refresh_page_order()?;
            }
            PAGE_EARLIER | PAGE_LATER => {
                if let Some(tab) = self.extras.selected {
                    self.commit()?;
                    if crate::tabs::move_page(
                        &mut self.current.page_order,
                        self.current.tabs,
                        tab,
                        id == PAGE_LATER,
                    ) {
                        self.change = Some(self.current.clone());
                        self.refresh_page_order()?;
                        self.layout()?;
                        let v = Visible::ordered(self.current.tabs, self.current.page_order);
                        self.say(&format!(
                            "{} moved to {} of {}.",
                            tab.name(),
                            v.position(tab).unwrap_or(0) + 1,
                            v.as_slice().len()
                        ))?;
                        // SAFETY: scalar query of the move button, then owned focus.
                        if !unsafe {
                            windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(self.h(id))
                        }
                        .as_bool()
                        {
                            self.focus_extra(PAGE_PICK)?;
                        }
                    }
                }
            }
            CITY | PLOC => self.extras.action = Some(ExtraAction::City),
            GUIDE_SHOW => {
                self.extras.action = Some(ExtraAction::Hello);
                self.say("The hello plays when Settings closes.")?;
            }
            LICENCES => self.extras.action = Some(ExtraAction::Licences),
            DIAGNOSTICS => self.extras.action = Some(ExtraAction::Report),
            UPD_BTN => self.extras.action = Some(ExtraAction::Update),
            PLOG_EXPORT..=PLOG_CLEAR_YES if self.extras.log.busy => {}
            PLOG_EXPORT | PLOG_IMPORT | PLOG_KEEP | PLOG_RESTORE => {
                self.extras.action = Some(match id {
                    PLOG_EXPORT => ExtraAction::PrayerExport,
                    PLOG_IMPORT => ExtraAction::PrayerImport,
                    PLOG_KEEP => ExtraAction::PrayerKeep,
                    _ => ExtraAction::PrayerRestore,
                });
            }
            PLOG_CLEAR => self.confirm_clear(true)?,
            PLOG_CLEAR_KEEP => self.confirm_clear(false)?,
            PLOG_CLEAR_YES => {
                self.extras.action = Some(ExtraAction::PrayerClear);
                self.confirm_clear(false)?;
            }
            REMOVE => self.confirm_remove(true)?,
            REMOVE_DATA => {
                let on = checked(self.h(REMOVE_DATA));
                if let Some(r) = &mut self.extras.remove {
                    r.delete = on;
                }
                self.show_remove()?;
            }
            REMOVE_KEEP | REMOVE_YES => {
                let Some(r) = self.extras.remove.as_mut().filter(|r| !r.working) else {
                    return Ok(true);
                };
                if r.finished() {
                    self.extras.action = Some(ExtraAction::QuitAnyway);
                    return Ok(true);
                }
                match (id == REMOVE_YES, r.failed()) {
                    (false, false) => self.confirm_remove(false)?,
                    (true, true) => self.extras.action = Some(ExtraAction::QuitAnyway),
                    _ => {
                        r.working = true;
                        self.extras.action = Some(ExtraAction::Remove);
                        self.say("Removing ROQA.")?;
                        self.show_remove()?;
                    }
                }
            }
            BACKUP_EXPORT | BACKUP_IMPORT | BACKUP_CANCEL | BACKUP_APPLY | BACKUP_REFRESH
            | BACKUP_UNDO | BACKUP_KEEP => {
                if self.extras.backup.busy {
                    return Ok(true);
                }
                self.commit()?;
                self.extras.action = Some(match id {
                    BACKUP_EXPORT => ExtraAction::Export,
                    BACKUP_IMPORT => ExtraAction::Import,
                    BACKUP_CANCEL => ExtraAction::Cancel,
                    BACKUP_APPLY => ExtraAction::Apply,
                    BACKUP_REFRESH => ExtraAction::Refresh,
                    BACKUP_UNDO => ExtraAction::Undo,
                    _ => ExtraAction::Keep,
                });
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
