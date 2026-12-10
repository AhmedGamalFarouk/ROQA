//! Page order, inline backups and the update and reset rows. Host data never lives in a draft Settings clone.
use super::*;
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
pub(super) const UPD_TEXT: usize = 0x240;
pub(super) const UPD_BTN: usize = 0x241;
pub(super) const GUIDE_SHOW: usize = 0x231;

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
    /// Replay the hello: it plays on the notch once Settings closes.
    Hello,
    /// The About update row's button: Update, Cancel, Restart or Open release page.
    Update,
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
            _ => true,
        }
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
            || self.current.match_accent != settings.match_accent;
        self.current = settings.clone();
        // Imported paths were validated by the worker. Do not repeat a disk probe on the UI thread.
        let known = self.sounds.len();
        let own = settings.prayer_sounds.iter().map(String::as_str);
        muslim::keep_paths(
            &mut self.sounds,
            std::iter::once(settings.prayer_sound.as_str()).chain(own),
        );
        for path in &self.sounds[known..] {
            add_row(self.h(PSOUND), prayer_tab::label(path));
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
            &if tabs.is_empty() {
                "No tabs on.".into()
            } else {
                tabs.iter()
                    .map(|t| t.name())
                    .collect::<Vec<_>>()
                    .join(" · ")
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
            GUIDE_SHOW => {
                self.extras.action = Some(ExtraAction::Hello);
                self.say("The hello plays when Settings closes.")?;
            }
            UPD_BTN => self.extras.action = Some(ExtraAction::Update),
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
