//! The "Mascot lives" row: Notch or Dock. The host says when it had to go elsewhere, and a drag moves the choice too.
use super::*;

pub(super) const MASCOT_HOME: usize = 363;

impl SettingsWindow {
    /// The list closed on a choice, the current one included: the creature comes to this window's monitor.
    pub(super) fn call_mascot(&mut self) {
        self.extras.action = Some(ExtraAction::MascotHere);
    }

    /// Follows the host: where it lives now, and `away`, why it is elsewhere for the moment (empty at home).
    pub fn set_mascot(&mut self, dock: bool, away: &'static str) {
        if (self.current.mascot_dock, self.extras.mascot) == (dock, away) || self.change.is_some() {
            return;
        }
        self.current.mascot_dock = dock;
        self.extras.mascot = away;
        select(self.h(MASCOT_HOME), Some(usize::from(dock)));
        self.grey_dependents(&self.current);
        // The chosen picture moves with it.
        if let Err(error) = self.layout() {
            eprintln!("Settings: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{window_tests::sample, *};

    #[test]
    fn the_row_calls_it_here_and_follows_a_drag() {
        let mut w = sample(1400, 900);
        let row = |w: &SettingsWindow| chosen_row(w.h(MASCOT_HOME));
        let caption = |w: &SettingsWindow| {
            let item = w.items.iter().find(|i| i.id == MASCOT_HOME);
            text(item.expect("the row").cap, 128)
        };
        assert_eq!(row(&w), Some(0));
        let note = |w: &mut SettingsWindow, code: u32| {
            w.message(&MSG {
                hwnd: w.window,
                message: ACTION,
                wParam: WPARAM(MASCOT_HOME | (code as usize) << 16),
                ..Default::default()
            })
            .unwrap();
        };
        // The home it already has, chosen again.
        note(&mut w, CBN_SELENDOK);
        assert_eq!(w.take_extra(), Some(ExtraAction::MascotHere));
        assert!(w.take_change().is_none());
        select(w.h(MASCOT_HOME), Some(1));
        note(&mut w, CBN_SELCHANGE);
        assert!(w.take_change().expect("applied").mascot_dock);
        w.set_mascot(true, "Away.");
        assert_eq!(caption(&w), "Away.");
        w.set_mascot(false, "");
        assert_eq!(
            (row(&w), caption(&w)),
            (Some(0), "Choosing brings it to this display.".into())
        );
        // Switched off, it says why it does nothing.
        w.current.eyes = false;
        w.grey_dependents(&w.current);
        assert_eq!(caption(&w), "Turn on Show Nuqta above.");
    }
}
