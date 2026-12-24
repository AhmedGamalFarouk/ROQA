//! The update notice's host half (`update.rs`): the daily check's deadline, the notice on the row (queued through
//! normal admission, never forced over another or over full screen) and the About row that mirrors it.

use super::*;
use crate::power::{Extra, Step};
use std::mem::discriminant;

/// An offer or a verified file waits this long on the row; About keeps it after.
const OFFER_HOLD: Duration = Duration::from_secs(60);
const GETTING_HOLD: Duration = Duration::from_secs(120);
const FAILED_HOLD: Duration = Duration::from_secs(8);

impl Desktop {
    /// The wait until the check; `INFINITE` while none is due.
    pub(super) fn refresh_update(&mut self) -> u32 {
        let now = Instant::now();
        let switched = self.pages.update.switch(self.settings.update_check, now);
        let changed = self.pages.update.tick(now) || switched;
        // The download's progress arrives as wakes, read from the worker's counter.
        if changed || matches!(self.pages.update.stage, crate::update::Stage::Getting(_)) {
            self.sync_update(now);
        }
        if let Some(window) = &mut self.settings_window {
            let _ = window.set_update(self.pages.update.about());
        }
        self.pages
            .update
            .due()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }

    /// Update, Cancel, Restart, Try again or Check now, from the notice or About.
    pub(super) fn update_click(&mut self) {
        match self.pages.update.stage {
            crate::update::Stage::Current | crate::update::Stage::CheckFailed => {
                // `refresh_update` starts it on this same pass.
                self.pages.update.check_again(Instant::now());
            }
            crate::update::Stage::Offer(..) | crate::update::Stage::Failed(..) => {
                self.pages.update.start();
            }
            crate::update::Stage::Getting(_) => {
                self.pages.update.cancel();
            }
            crate::update::Stage::Ready(..) => {
                // The new ROQA reads the file this one leaves: no restart over a change that did not reach it.
                if self.save_now().is_err() {
                    if matches!(self.power.extra(), Extra::Update(_)) {
                        self.power.clear();
                    }
                    self.show_notice(settings_bridge::UNSAVED.into(), Instant::now());
                } else if self.pages.update.restart() {
                    // SAFETY: a scalar quit request to this thread's own message loop; `main` starts the new ROQA.
                    unsafe { PostQuitMessage(0) };
                }
            }
            _ => {}
        }
        self.sync_update(Instant::now());
    }

    /// The row follows the stage: a showing update notice moves to the new step; a new step is announced once
    /// (Later is not undone by the same step), and an offer that no longer holds stops waiting in the queue.
    fn sync_update(&mut self, now: Instant) {
        let notice = self.pages.update.notice();
        let showing = matches!(self.power.extra(), Extra::Update(_));
        let Some((step, text)) = notice else {
            self.power.forget_updates();
            if showing && self.power.clear() {
                if self.promote_notice(now) {
                    self.present_notice();
                } else {
                    self.close_retired_notice(Extra::Update(Step::Failed));
                    self.request_notches(Repaint::Full, |_| true);
                }
            }
            return;
        };
        let hold = match step {
            Step::Offer | Step::OpenRelease | Step::Ready => OFFER_HOLD,
            Step::Getting(_) | Step::Checking => GETTING_HOLD,
            Step::Failed => FAILED_HOLD,
        };
        let same = self
            .pages
            .update
            .announced
            .is_some_and(|shown| discriminant(&shown) == discriminant(&step));
        if showing {
            if self.power.extra() != Extra::Update(step) || self.power.text() != Some(text.as_str())
            {
                self.power.restep(step, text, now, hold);
                self.request_notches(Repaint::Full, |_| true);
            }
        } else if self.power.restep_waiting(step, &text, hold) {
            // Preserve the first queued update's position while its state changes.
        } else if !same && self.power.announce(text, now, hold, Extra::Update(step)) {
            self.present_notice();
        }
        self.pages.update.announced = Some(step);
    }
}
