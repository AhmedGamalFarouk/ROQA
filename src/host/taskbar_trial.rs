//! The Windows taskbar's way back (`cook/design/desktop-safety.md`): every request to hide it from Settings is a
//! 15 second "Keep this desktop?" trial in the Settings footer, a plain second launch offers the way back there,
//! and the switch's caption says what holds. One host deadline, ticking once a second only during a trial;
//! a pending hide is never saved. Hide on the first run's question (`offers.rs`) needs no trial.

use super::*;
use crate::settings_window::{Bar, Foot, FootAction};
use std::borrow::Cow;

const TRIAL: Duration = Duration::from_secs(15);
/// How long Windows gets to show the taskbar again before ROQA says it did not.
const CHECK: Duration = Duration::from_millis(1500);

pub(super) struct Trial {
    due: Instant,
    /// The display Settings was on when the switch was flipped.
    pub origin: String,
}

impl Trial {
    /// Whole seconds left, rounded up: 15 at the start, 1 in the last second.
    fn seconds_left(&self, now: Instant) -> u64 {
        self.due
            .saturating_duration_since(now)
            .as_millis()
            .div_ceil(1000) as u64
    }
    /// Keep counts only before the deadline: a Keep at 0 seconds is a timeout.
    fn keeps(&self, now: Instant) -> bool {
        now < self.due
    }
    /// When the shown number changes next.
    fn tick(&self, now: Instant) -> Instant {
        self.due - Duration::from_secs(self.seconds_left(now).saturating_sub(1))
    }
}

#[derive(Default)]
pub(super) struct Safety {
    pub trial: Option<Trial>,
    /// The change being applied is a Hide on the notice row.
    agreed: bool,
    /// The crash watcher would not start, so Windows was left alone.
    pub failed: bool,
    /// When to look whether Windows really showed the taskbar after "Show taskbar".
    check: Option<Instant>,
    /// "Show taskbar" saved the switch off: a failed write says so.
    saving: bool,
}

/// What the store writes: a pending trial's hide is never saved, so a crash or quit mid-trial starts off.
pub(super) fn saved(store: &store::Store, trial: bool) -> Cow<'_, store::Store> {
    if trial && store.settings.hide_taskbar {
        let mut copy = store.clone();
        copy.settings.hide_taskbar = false;
        Cow::Owned(copy)
    } else {
        Cow::Borrowed(store)
    }
}

impl Desktop {
    /// Hides the taskbar for a person who chose Hide on the notice row, without a trial. The same guard brings it back
    /// on a quit or a crash.
    pub(super) fn hide_taskbar_agreed(&mut self) {
        self.safety.agreed = true;
        let hidden = self.change_settings(|settings| settings.hide_taskbar = true);
        self.safety.agreed = false;
        self.recover(hidden, "Hide taskbar");
        if !self.settings.hide_taskbar {
            self.show_notice("Couldn't hide the taskbar.".into(), Instant::now());
        }
    }

    /// The switch in Settings answered the first run's question: it goes.
    fn retire_taskbar_question(&mut self) {
        let question = power::Extra::Offer(power::Offer::Taskbar);
        self.power.forget(question);
        if self.power.extra() == question && self.power.clear() {
            self.close_retired_notice(question);
            self.request_notches(Repaint::Full, |_| true);
        }
    }

    /// After a settings change: a new request to hide starts a trial (only with Settings showing), turning the
    /// switch off ends one, and a watcher that will not start puts the switch back.
    pub(super) fn taskbar_changed(&mut self, old: &Settings) {
        if old.hide_taskbar != self.settings.hide_taskbar {
            self.retire_taskbar_question();
        }
        match (old.hide_taskbar, self.settings.hide_taskbar) {
            (true, false) => {
                self.safety.failed = false;
                if self.safety.trial.is_some() {
                    self.end_trial(Some("Settings changed. Taskbar is back."));
                }
            }
            (false, true) if self.safety.agreed => self.safety.failed = false,
            (false, true) => {
                self.safety.failed = false;
                match self
                    .settings_window
                    .as_ref()
                    .and_then(|window| window.shown_on(&self.monitors))
                {
                    Some(origin) => {
                        self.safety.trial = Some(Trial {
                            due: Instant::now() + TRIAL,
                            origin,
                        })
                    }
                    None => self.end_trial(Some("Couldn't show Settings. Taskbar stays.")),
                }
            }
            _ => {}
        }
        self.sync_taskbar();
        if self.safety.trial.is_some() || self.safety.agreed {
            if self.taskbar.is_none() {
                // The watcher would not start: nothing was hidden, the caption says why.
                self.end_trial(None);
                self.push_taskbar_state();
                if let Some(window) = &mut self.settings_window {
                    window.focus_taskbar_row();
                }
            } else {
                self.refresh_taskbar_safety();
            }
        }
    }

    /// Ends a trial as Restore: the switch reads off again (in memory and in the store) and the footer says
    /// `said`. The caller syncs the guard.
    pub(super) fn end_trial(&mut self, said: Option<&str>) {
        self.safety.trial = None;
        self.settings.hide_taskbar = false;
        self.store.settings.hide_taskbar = false;
        if let Some(window) = &mut self.settings_window {
            window.set_hide_taskbar(false);
            window.set_foot(Foot::Plain);
            if let Some(said) = said {
                let _ = window.say(said);
            }
        }
    }

    /// The switch's caption and the display map: failed, paused or as usual.
    pub(super) fn push_taskbar_state(&mut self) {
        let bar = if self.safety.failed {
            Bar::Failed
        } else if self.settings.hide_taskbar && self.taskbar.is_none() {
            Bar::Paused
        } else {
            Bar::Normal
        };
        if let Some(window) = &mut self.settings_window {
            window.set_bar(bar);
        }
    }

    /// The trial's countdown and endings, and the look after "Show taskbar"; `INFINITE` when neither runs.
    pub(super) fn refresh_taskbar_safety(&mut self) -> u32 {
        let now = Instant::now();
        let mut wait = INFINITE;
        if let Some(due) = self.safety.check {
            if due <= now {
                self.safety.check = None;
                self.report_taskbar();
            } else {
                wait = milliseconds_until(due, now);
            }
        }
        let Some((keeps, left, tick)) = self
            .safety
            .trial
            .as_ref()
            .map(|trial| (trial.keeps(now), trial.seconds_left(now), trial.tick(now)))
        else {
            return wait;
        };
        let shown = self
            .settings_window
            .as_ref()
            .and_then(|window| window.shown_on(&self.monitors))
            .is_some();
        let ended = if native_window::LOCKED.load(std::sync::atomic::Ordering::Relaxed) {
            Some("Screen locked. Taskbar is back.")
        } else if !shown {
            // Closed or minimized Settings: no window left to ask in.
            Some("Taskbar is back.")
        } else if !keeps {
            Some("Time ran out. Taskbar is back.")
        } else {
            None
        };
        if let Some(said) = ended {
            self.end_trial(Some(said));
            self.sync_taskbar();
            if let Some(window) = &mut self.settings_window {
                window.focus_taskbar_row();
            }
            return wait;
        }
        if let Some(window) = &mut self.settings_window {
            window.set_foot(Foot::Trial(left));
        }
        wait.min(milliseconds_until(tick, now))
    }

    /// A footer button (or Escape during a trial) was pressed.
    pub(super) fn foot_action(&mut self, action: FootAction) -> Result<()> {
        let now = Instant::now();
        match action {
            FootAction::Restore => {
                self.end_trial(Some("Taskbar is back."));
                self.sync_taskbar();
            }
            FootAction::Keep => match &self.safety.trial {
                Some(trial) if trial.keeps(now) => {
                    self.safety.trial = None;
                    self.pending.mark(now); // the store may say on now
                    if let Some(window) = &mut self.settings_window {
                        window.set_foot(Foot::Plain);
                        window.say("Desktop kept.")?;
                    }
                }
                Some(_) => {
                    self.end_trial(Some("Time ran out. Taskbar is back."));
                    self.sync_taskbar();
                }
                None => {}
            },
            FootAction::ShowTaskbar => {
                let mut next = self.settings.clone();
                next.hide_taskbar = false;
                self.apply_settings(next)?;
                self.safety.saving = self.store_path.is_some();
                if let Some(window) = &mut self.settings_window {
                    window.set_hide_taskbar(false);
                    window.set_foot(Foot::Plain);
                }
                // The request alone is not success: say so only once Windows shows it.
                if crate::taskbar::visible() {
                    self.report_taskbar();
                } else {
                    self.safety.check = Some(now + CHECK);
                }
            }
            FootAction::ShowRoqa => {
                if let Some(window) = &mut self.settings_window {
                    window.set_foot(Foot::Plain);
                }
                self.tray_show();
            }
            FootAction::TryAgain => {
                self.safety.saving = true;
                self.pending.mark(now);
                if let Some(window) = &mut self.settings_window {
                    window.set_foot(Foot::Plain);
                    window.say("")?;
                }
            }
            // SAFETY: a scalar quit request to this thread's own message loop; quitting drops the guard.
            FootAction::Quit => unsafe { PostQuitMessage(0) },
        }
        Ok(())
    }

    fn report_taskbar(&mut self) {
        if let Some(window) = &mut self.settings_window {
            if crate::taskbar::visible() {
                let _ = window.say("Taskbar is back.");
            } else {
                window.set_foot(Foot::NotShown);
            }
        }
    }

    /// A store write landed: after "Show taskbar", a failure keeps the taskbar back but says it is not saved.
    pub(super) fn taskbar_saved(&mut self, ok: bool) {
        if std::mem::take(&mut self.safety.saving)
            && !ok
            && let Some(window) = &mut self.settings_window
        {
            window.set_foot(Foot::SaveFailed);
        }
    }

    /// A plain second launch: Settings comes forward on its last page, with the way back in its footer.
    pub(super) fn reopen(&mut self) {
        if let Err(error) = self.open_settings() {
            eprintln!("Settings: {error}");
            return;
        }
        let foot = if self.safety.trial.is_some() {
            return;
        } else if self.taskbar.is_some() {
            Foot::Hidden
        } else if self.settings.hide_taskbar && self.hidden {
            Foot::Paused
        } else {
            return;
        };
        if let Some(window) = &mut self.settings_window {
            window.set_foot(foot);
            window.focus_foot();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trial(now: Instant) -> Trial {
        Trial {
            due: now + TRIAL,
            origin: "desk".into(),
        }
    }

    #[test]
    fn the_countdown_reads_whole_seconds_and_ticks_on_each() {
        let now = Instant::now();
        let trial = trial(now);
        assert_eq!(trial.seconds_left(now), 15);
        assert_eq!(trial.tick(now), now + Duration::from_secs(1));
        let late = now + Duration::from_millis(14_200);
        assert_eq!(trial.seconds_left(late), 1);
        assert_eq!(trial.tick(late), trial.due);
    }

    #[test]
    fn a_keep_at_or_after_expiry_is_a_timeout() {
        let now = Instant::now();
        let trial = trial(now);
        assert!(trial.keeps(now + Duration::from_millis(14_999)));
        assert!(!trial.keeps(trial.due));
        assert!(!trial.keeps(trial.due + Duration::from_secs(3)));
    }

    #[test]
    fn a_pending_hide_is_never_saved() {
        let mut store = store::Store::default();
        store.settings.hide_taskbar = true;
        let lines = |store: &store::Store| {
            let mut lines = String::new();
            store.settings.write_lines(&mut lines);
            lines
        };
        assert!(lines(&saved(&store, true)).contains("hidetaskbar=0"));
        assert!(store.settings.hide_taskbar, "only the written copy changes");
        assert!(lines(&saved(&store, false)).contains("hidetaskbar=1"));
    }
}
