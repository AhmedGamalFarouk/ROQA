//! Notice identity and automatic hover opening share the host's finite deadline dispatch.
use super::*;

const GRACE: Duration = Duration::from_millis(1800);
type Identity = (Instant, power::Extra);

#[derive(Default)]
pub(super) struct Grace {
    shown: Option<Identity>,
    until: Option<Instant>,
    pub(super) consumed: bool,
    held: bool,
}
impl Grace {
    fn sync(&mut self, shown: Option<Identity>, now: Instant) -> bool {
        if self.shown == shown {
            return false;
        }
        self.shown = shown;
        self.until = shown
            .map(|(start, _)| start + GRACE)
            .filter(|&due| due > now);
        true
    }
    pub(super) fn blocks(&self, now: Instant) -> bool {
        self.consumed || self.until.is_some_and(|due| now < due)
    }
    fn dwell(&self, now: Instant, released: Option<Instant>, wait: Duration) -> Option<Instant> {
        (!self.blocks(now)).then(|| released.unwrap_or(now) + wait)
    }
    fn finish(&mut self, now: Instant) -> Option<Instant> {
        self.until.filter(|&due| now >= due).inspect(|_| {
            self.until = None;
        })
    }
}

impl Desktop {
    pub(super) fn refresh_notice_open(&mut self) -> u32 {
        let now = Instant::now();
        let eligible = self.settings.notice_grace
            && !self.settings.open_click
            && matches!(
                self.power.extra(),
                power::Extra::Bell
                    | power::Extra::Toast
                    | power::Extra::Snooze
                    | power::Extra::Water
                    | power::Extra::Track(_)
                    | power::Extra::Peek(power::Mark::Notice)
                    | power::Extra::Hello(_)
            );
        let shown = self
            .power
            .started()
            .filter(|_| eligible)
            .map(|start| (start, self.power.extra()));
        let owners = self.interaction_owners();
        let media = self.pages.track(&self.media).is_some();
        let mut next: Option<Instant> = None;
        for surface in &mut self.surfaces {
            let limits = surface.notice_limits_glance();
            let Role::Notch {
                engaged,
                intent,
                strip,
                ..
            } = &mut surface.role
            else {
                continue;
            };
            let active = surface.visible && !*strip && surface.motion.target() < 1.0;
            let changed = surface
                .notice_input
                .grace
                .sync(shown.filter(|_| active), now);
            if changed && surface.notice_input.grace.until.is_some() {
                *intent = None;
            }
            let held = owners.contains(&Some(surface.window.0));
            let was_held = std::mem::replace(&mut surface.notice_input.grace.held, held);
            let released = surface.notice_input.grace.finish(now).filter(|_| !was_held);
            let dirty = std::mem::take(&mut surface.notice_input.glance_dirty);
            let check = changed
                || released.is_some()
                || was_held != held
                || dirty
                || intent.is_some_and(|due| now >= due);
            if !surface.visible || *strip || held || motion::click_to_open() {
                *intent = None;
                continue;
            }
            // Without a notice the glance is not limited, so ordinary hover keeps its own intent.
            if check && limits {
                let was_inside = *engaged;
                let mut at = windows::Win32::Foundation::POINT::default();
                let mut bounds = Default::default();
                // SAFETY: local output buffers and this surface's live HWND; no input is synthesized.
                let inside = unsafe {
                    GetCursorPos(&mut at).is_ok()
                        && WindowFromPoint(at) == surface.window.0
                        && GetWindowRect(surface.window.0, &mut bounds).is_ok()
                } && layout::notice_glance_at(
                    surface.bounds.width,
                    surface.dpi,
                    media,
                    (at.x - bounds.left, at.y - bounds.top),
                );
                // Geometry changes can invalidate an entry, but cannot manufacture new pointer intent.
                let over =
                    inside && (was_inside || changed && surface.notice_input.grace.until.is_some());
                *engaged = over;
                if !over {
                    *intent = None;
                } else if intent.is_none() {
                    *intent = surface.notice_input.grace.dwell(
                        now,
                        released,
                        motion::time(motion::open_wait()),
                    );
                }
            }
            if surface.notice_input.grace.blocks(now) {
                *intent = None;
            }
            if intent.is_some_and(|due| now >= due) {
                open_notch(intent, &mut surface.motion);
                surface.live = true;
            }
            let due = intent.or(surface
                .notice_input
                .grace
                .until
                .filter(|_| *engaged && !surface.notice_input.grace.consumed));
            if let Some(due) = due {
                next = Some(next.map_or(due, |at| at.min(due)));
            }
        }
        next.map_or(INFINITE, |due| milliseconds_until(due, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_wait_starts_at_grace_boundary_for_every_preference_and_fast_mode() {
        let now = Instant::now();
        for ms in [0, 320, 600, 1000] {
            for fast in [false, true] {
                let wait = Duration::from_millis(ms).mul_f32(if fast { 0.6 } else { 1.0 });
                let mut grace = Grace::default();
                grace.sync(Some((now, power::Extra::Bell)), now);
                assert_eq!(
                    grace.dwell(now + GRACE - Duration::from_millis(1), None, wait),
                    None
                );
                let end = grace.finish(now + GRACE);
                assert_eq!(
                    grace.dwell(now + GRACE, end, wait),
                    Some(now + GRACE + wait)
                );
                let mut late = Grace::default();
                late.sync(Some((now, power::Extra::Bell)), now);
                let end = late.finish(now + GRACE + Duration::from_millis(5));
                assert_eq!(
                    late.dwell(now + GRACE + Duration::from_millis(5), end, wait),
                    Some(now + GRACE + wait)
                );
            }
        }
    }
    #[test]
    fn grace_is_fixed_to_admission_and_finishes_once() {
        let now = Instant::now();
        let mut grace = Grace::default();
        let id = Some((now, power::Extra::Bell));
        assert!(grace.sync(id, now));
        for ms in [0, 1799] {
            assert!(grace.blocks(now + Duration::from_millis(ms)));
        }
        assert!(!grace.sync(id, now + Duration::from_secs(1)));
        assert_eq!(grace.finish(now + GRACE), Some(now + GRACE));
        assert!(!grace.blocks(now + GRACE));
        assert_eq!(grace.finish(now + GRACE), None);
        assert!(!grace.sync(id, now + GRACE));
    }
    #[test]
    fn replacement_retirement_and_hidden_reveal_cannot_reuse_a_stale_deadline() {
        let now = Instant::now();
        let mut grace = Grace::default();
        grace.sync(Some((now, power::Extra::Bell)), now);
        let later = now + Duration::from_secs(1);
        grace.sync(Some((later, power::Extra::Snooze)), later);
        assert_eq!(grace.finish(now + GRACE), None);
        grace.sync(None, later);
        assert_eq!(grace.finish(later + GRACE), None);
        grace.sync(Some((now, power::Extra::Bell)), later);
        assert_eq!(grace.until, Some(now + GRACE));
        grace.sync(None, later);
        grace.sync(Some((now, power::Extra::Bell)), later + GRACE);
        assert_eq!(grace.until, None);
    }
    #[test]
    fn consumed_dismissal_stays_blocked_after_retirement() {
        let now = Instant::now();
        let mut grace = Grace {
            consumed: true,
            ..Default::default()
        };
        grace.sync(None, now);
        assert!(grace.blocks(now + GRACE));
        grace.consumed = false;
        assert!(!grace.blocks(now + GRACE));
    }
}
