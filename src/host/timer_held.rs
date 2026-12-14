//! A timer that ends while a full-screen app hides every notch only chimes; this holds one quiet "Timer done at 3:30 pm."
//! line until full screen ends (and the session is unlocked), the same way `adhkar.rs` holds the morning notice. It
//! never breaks through full screen. One deadline in the host's one wait while held; no timer, no thread.
//! It also keeps time state across a restart: the Pomodoro and a paused timer go to the store with the timers, and
//! a timer that ran out while ROQA was off leaves the same line at the next start.

use super::*;

/// A held line gives up this long after the timer ended, as a held adhkar notice does.
const HELD: Duration = Duration::from_secs(40 * 60);

/// What a held line does on a pass: keep waiting, show now, or give up.
#[derive(Debug, PartialEq, Eq)]
enum Held {
    Wait,
    Show,
    Drop,
}

fn gate(now: Instant, until: Instant, fullscreen: bool, locked: bool) -> Held {
    if now >= until {
        Held::Drop
    } else if fullscreen || locked {
        Held::Wait
    } else {
        Held::Show
    }
}

fn line(secs: i32) -> String {
    format!("Timer done at {}.", prayer_os::clock_label(secs))
}

impl Desktop {
    /// Mirrors the timers, the Pomodoro in progress and a paused timer into the store, dirty only on a change.
    pub(super) fn write_timers(&mut self, now: Instant) {
        self.timers
            .write_to(&mut self.store, &mut self.pending, now);
        let pomo = &self.pages.pomo;
        let running = self.timers.tagged_expiry();
        let (phase, done) = pomo.saved();
        let line = (running.is_some() || pomo.left.is_some())
            .then(|| (phase, done, running.unwrap_or(0), pomo.left.unwrap_or(0)));
        if (self.store.pomo, self.store.held) != (line, self.pages.held) {
            (self.store.pomo, self.store.held) = (line, self.pages.held);
            self.pending.mark(now);
        }
    }
    /// Start-up: brings back the Pomodoro and a paused timer, and holds the line for a timer that ran out
    /// `missed` (its Unix-second expiry) while ROQA was off. No chime: nothing rang then.
    pub(super) fn restore_timers(&mut self, missed: Option<u64>) {
        let (wall, now) = (timer::wall_now(), Instant::now());
        if let Some((phase, done, expiry, left)) = self.store.pomo
            && let Some(pomo) = pomo::Pomo::restored(
                phase,
                done,
                (left > 0).then_some(left),
                &self.settings.pomo_cfg,
            )
            && (pomo.left.is_some() || self.timers.tag(expiry, pomo.phase.label()))
        {
            self.pages.pomo = pomo;
        }
        self.pages.held = self.store.held;
        if let Some(expiry) = missed {
            let ago = wall.saturating_sub(expiry);
            let secs = prayer_os::local_now().secs - ago as i32;
            self.timer_held = Some((secs, now + HELD.saturating_sub(Duration::from_secs(ago))));
        }
        // Spent entries leave the file now, so the line shows once.
        self.write_timers(now);
    }
    /// A timer just ended: when a full-screen app hides every notch, keep its line for later (the latest end wins,
    /// it is one line either way).
    pub(super) fn hold_timer_done(&mut self) {
        let seen = self
            .surfaces
            .iter()
            .any(|s| s.kind() == SurfaceKind::Notch && s.visible);
        if !seen && !self.fullscreen.is_empty() {
            let secs = prayer_os::local_now().secs;
            self.timer_held = Some((secs, Instant::now() + HELD));
        }
    }
    /// Shows the held line once nothing blocks it, through the notice row's own show, wait or drop rules.
    pub(super) fn refresh_timer_held(&mut self) -> u32 {
        let Some((secs, until)) = self.timer_held else {
            return INFINITE;
        };
        let now = Instant::now();
        let locked = native_window::LOCKED.load(std::sync::atomic::Ordering::Relaxed);
        match gate(now, until, !self.fullscreen.is_empty(), locked) {
            Held::Wait => milliseconds_until(until, now),
            Held::Drop => {
                self.timer_held = None;
                INFINITE
            }
            Held::Show => {
                self.timer_held = None;
                self.show_notice_with(line(secs), now, power::Extra::Peek(power::Mark::Timer));
                INFINITE
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_timer_line_waits_out_full_screen_and_shows_once_after() {
        let now = Instant::now();
        let until = now + HELD;
        assert_eq!(gate(now, until, true, false), Held::Wait);
        assert_eq!(gate(now, until, false, true), Held::Wait);
        assert_eq!(gate(now, until, false, false), Held::Show);
        assert_eq!(gate(until, until, true, false), Held::Drop);
        assert_eq!(gate(until, until, false, false), Held::Drop);
    }

    #[test]
    fn the_held_line_is_short_and_quiet() {
        let text = line(10 * 3600 + 24 * 60);
        assert!(text.starts_with("Timer done at "), "{text}");
        assert!(text.split_whitespace().count() <= 7, "{text}");
        assert!(!text.contains('!'));
    }
}
