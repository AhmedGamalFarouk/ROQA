//! Rows that depend on another switch: greyed, with a reason in place of their caption, while it is off.

use super::*;

impl SettingsWindow {
    /// A row that does nothing now is greyed and its caption says why; its stored value stays. Focus on it goes
    /// to the switch that greyed it.
    pub(super) fn grey_dependents(&self, settings: &Settings) {
        let hover = "Only when opening by hover.";
        let sound =
            prayer_tab::resolve(settings.heard_sound(self.picked.which.get()), &self.sounds)
                .is_some();
        for (id, live, source, reason) in [
            (
                CLICK_KEY,
                settings.click_through,
                CLICK_THRU,
                "Turn on Click through above.",
            ),
            (
                GROUP_STYLE,
                settings.dock_group,
                DOCK_GROUP,
                "Turn on Group widgets.",
            ),
            (NWAIT, !settings.open_click, NOPEN, hover),
            (NGRACE, !settings.open_click, NOPEN, hover),
            (
                SOUND,
                settings.reminder_sounds,
                RSOUNDS,
                "Reminder sounds are off in General.",
            ),
            (
                PPAUSE,
                settings.tabs[0],
                TAB,
                "Turn on the Media tab first.",
            ),
            (PTEST, sound, PSOUND, "Choose a sound to test."),
            (MASCOT_HOME, settings.eyes, EYES, "Turn on Mascot above."),
        ] {
            let Some(item) = self.items.iter().find(|i| i.id == id) else {
                continue;
            };
            // SAFETY: our own live child controls.
            unsafe {
                let _ = EnableWindow(item.h, live);
                if !live && GetFocus() == item.h {
                    let _ = SetFocus(Some(self.h(source)));
                }
            }
            let normal = PAGES
                .iter()
                .flat_map(|p| p.cards)
                .flat_map(|c| c.rows)
                .find(|r| r.id == id)
                .map_or("", |r| r.caption);
            let normal = if id == MASCOT_HOME && !self.extras.mascot.is_empty() {
                self.extras.mascot
            } else {
                normal
            };
            let words = if live { normal } else { reason };
            // A button row's caption is its label; other rows grey their label and keep a caption line.
            if item.kind == Kind::Btn {
                let _ = set_text(item.label, words);
                draw::set_ink(item.label, if live { Ink::Normal } else { Ink::Reason });
            } else {
                let _ = set_text(item.cap, words);
                draw::set_ink(item.label, if live { Ink::Normal } else { Ink::Greyed });
            }
        }
    }
}
