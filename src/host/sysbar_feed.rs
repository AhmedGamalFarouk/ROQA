//! The system capsule's host half (`sysbar.rs`): the switch widens the plain pill, and while the capsule is drawn
//! one host deadline every `sysbar::STEP` takes a reading (no thread, no worker). This bends the "no idle timers"
//! rule by owner decision (`cook/design/sohrus-extras.md` item 2): 30 wakes a minute, only while it shows.

use super::*;

impl Desktop {
    /// The wait until the next reading; `INFINITE` while the capsule is off or not drawn.
    pub(super) fn refresh_sysbar(&mut self) -> u32 {
        let now = Instant::now();
        // A timer's line takes the readings' place while it lasts.
        let timed = || {
            let view = self.pages.timer_view(&self.timers, now);
            self.pages.tabs.on(Tab::Timer) && view.is_some_and(|view| !view.done)
        };
        let on = self.settings.sysbar && !timed();
        let mut repaint = self.pages.sysbar.switch(on);
        let drawn =
            on && capsule_drawn(
                self.pages.track(&self.media).is_some(),
                self.power.text().is_some() || self.shelf.shots.showing(),
                native_window::LOCKED.load(std::sync::atomic::Ordering::Relaxed),
            ) && self.surfaces.iter().any(|s| {
                s.visible
                    && s.kind() == SurfaceKind::Notch
                    && s.collapsed(now)
                    && s.slim(now) == 0.0
            });
        let shown = self.pages.sysbar.view().is_some();
        repaint |= self
            .pages
            .sysbar
            .tick(drawn, self.settings.widgets.net_bits, now);
        if repaint || shown != drawn {
            self.request_notches(Repaint::Full, |s| !s.live);
        }
        self.pages
            .sysbar
            .due()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }
}

/// Only the plain closed pill carries the capsule: a media pill, a notice or the screenshot pill, or a locked
/// session takes over (and the open panel, the full-screen strip or a hidden notch, checked per surface).
fn capsule_drawn(track: bool, notice: bool, locked: bool) -> bool {
    !track && !notice && !locked
}

#[cfg(test)]
mod tests {
    use super::capsule_drawn;

    #[test]
    fn a_media_pill_a_notice_or_a_lock_takes_over_the_capsule() {
        assert!(capsule_drawn(false, false, false));
        for (track, notice, locked) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert!(!capsule_drawn(track, notice, locked));
        }
    }
}
