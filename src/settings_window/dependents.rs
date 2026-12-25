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
        // The row, whether it does something now, the switch it waits on and what to say. A row that waits on two
        // things says the first that is missing.
        let mut rules = vec![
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
                "Turn on Group readings.",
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
            (
                MASCOT_HOME,
                settings.eyes,
                EYES,
                "Turn on Show Nuqta above.",
            ),
        ];
        let mut wait = |ids: &[usize], live: bool, source: usize, reason: &'static str| {
            rules.extend(ids.iter().map(|&id| (id, live, source, reason)));
        };
        // Imsak and the fasting tick also show on the Prayer tab, so they need the mode but not the reminders.
        wait(
            &[IMSAK, SUHOOR, ISOUND, FASTTICK],
            settings.ramadan != prayer_tab::RAMADAN_NEVER,
            RAMADAN,
            "Ramadan mode is set to Never.",
        );
        wait(
            &[
                PLEAD, PPAUSE, SOUNDFOR, PSOUND, PBROWSE, DHIKRNUDGE, SUHOOR, ISOUND, JUMUAH, KAHF,
                TAHAJJUD, DUHA, SFAST, EID,
            ],
            settings.prayer_remind,
            PRAYER,
            "Turn on Prayer reminders first.",
        );
        let each = [PTREM, PTREM + 1, PTREM + 2, PTREM + 3, PTREM_END];
        let track = "Turn on Prayer tracking above.";
        wait(&[PTLEAD, PTSTREAK], settings.prayer_track, PTRACK, track);
        wait(&each, settings.prayer_track, PTRACK, track);
        wait(
            &each,
            settings.track_lead > 0,
            PTLEAD,
            "Pick a reminder time above.",
        );
        // The goal and the glass size stay on: the dock's Water tile counts with them.
        wait(
            &[WCFG + 2, WCFG + 3, WCFG + 4],
            settings.water,
            WATER,
            "Turn on Water reminders above.",
        );
        wait(
            &[LIMCODEX, LIMAGY, LIMGROUP],
            settings.tabs[crate::tabs::Tab::Limits.index()],
            TAB + 5,
            "Turn on AI limits above.",
        );
        for item in &self.items {
            let mut mine = rules.iter().filter(|rule| rule.0 == item.id).peekable();
            if mine.peek().is_none() {
                continue;
            }
            let off = mine.find(|rule| !rule.1);
            // SAFETY: our own live child controls.
            unsafe {
                let _ = EnableWindow(item.h, off.is_none());
                if let Some(rule) = off
                    && GetFocus() == item.h
                {
                    let _ = SetFocus(Some(self.h(rule.2)));
                }
            }
            let normal = if item.id == MASCOT_HOME && !self.extras.mascot.is_empty() {
                self.extras.mascot
            } else {
                caption(item.id)
            };
            let _ = set_text(item.cap, off.map_or(normal, |rule| rule.3));
            let ink = if off.is_none() {
                Ink::Normal
            } else {
                Ink::Greyed
            };
            draw::set_ink(item.label, ink);
            if let Some((link, _)) = beside_switch(item.id) {
                let shown = off.is_some_and(|rule| rule.2 == LEADS_TO[link - GO]);
                self.extras.links[link - GO_SOUND].set(shown);
                // SAFETY: our own live child; its page's window still says whether it can be seen.
                let _ =
                    unsafe { ShowWindow(self.h(link), if shown { SW_SHOWNA } else { SW_HIDE }) };
            }
        }
    }
}
