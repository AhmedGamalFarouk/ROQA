//! Hover and keyboard focus share the same moving highlight.
use super::*;

/// One critically damped response transfers space between tabs. Sampling the
/// current velocity as well as the width keeps a quick reversal continuous.
#[derive(Clone, Copy, Default)]
struct Hover {
    start: Option<Instant>,
    target: Option<usize>,
    // Expansion and expansion per second, sampled when the target changed.
    from: [(f32, f32); 7],
}

impl Hover {
    fn running(&self, now: Instant) -> bool {
        self.start
            .is_some_and(|start| now.saturating_duration_since(start) < motion::HOVER_IN_TIME)
    }

    fn sample(&self, now: Instant) -> [(f32, f32); 7] {
        let goal = |i| f32::from(self.target == Some(i));
        let Some(start) = self.start.filter(|_| self.running(now)) else {
            return std::array::from_fn(|i| (goal(i), 0.));
        };
        // 90% travel in 108 ms, less than 0.1 DIP left when the clock stops.
        const RATE: f32 = 36.;
        let t = now.saturating_duration_since(start).as_secs_f32();
        let decay = (-RATE * t).exp();
        std::array::from_fn(|i| {
            let (value, velocity) = self.from[i];
            let delta = value - goal(i);
            let slope = velocity + RATE * delta;
            (
                goal(i) + (delta + slope * t) * decay,
                (velocity - RATE * slope * t) * decay,
            )
        })
    }

    fn aim(&mut self, target: Option<usize>, now: Instant) {
        if self.target != target {
            self.from = self.sample(now);
            self.start = (!motion::calm()).then_some(now);
            self.target = target;
        }
    }
}

/// Dot expansion and the sliding indicator share the existing frame clock. Reduced motion lands instantly.
#[derive(Clone, Copy)]
pub(super) struct RailFx {
    pub(super) ind: Tween,
    pub(super) pop: Tween,
    hover: Hover,
    pub(super) press: Tween,
    /// The wash behind the Media page's glance line while the pointer is on it (`tabs::glance`).
    pub(super) line: Tween,
    pub(super) active: usize,
    /// The slot the button went down on: a release selects only the slot it started on.
    pub(super) down: Option<usize>,
}

impl RailFx {
    pub(super) fn new() -> Self {
        Self {
            ind: Tween::rest(0.0),
            pop: Tween::rest(1.0),
            hover: Hover::default(),
            press: Tween::rest(0.0),
            line: Tween::rest(0.0),
            active: 0,
            down: None,
        }
    }
    pub(super) fn running(&self, now: Instant) -> bool {
        self.hover.running(now)
            || [self.ind, self.pop, self.press, self.line]
                .iter()
                .any(|tween| tween.running(now))
    }

    pub(super) fn expansion(&self, now: Instant) -> [f32; 7] {
        self.hover.sample(now).map(|(width, _)| width.clamp(0., 1.))
    }

    pub(super) fn aim(&mut self, hover: Option<usize>) {
        self.hover.aim(hover, Instant::now());
    }
    /// A hidden notch gets no frames: everything is at rest at once.
    pub(super) fn settle(&mut self) {
        self.hover = Hover::default();
        self.press = Tween::rest(0.0);
        self.down = None;
    }
    /// The button came up on slot `up`: it selects only when it went down on that same slot. Either way the press ends.
    pub(super) fn release(&mut self, up: Option<usize>) -> Option<usize> {
        self.down.take().filter(|&down| Some(down) == up)
    }
    pub(super) fn go(tween: &mut Tween, to: f32, time: Duration, curve: motion::Curve) {
        tween.retarget(
            to,
            if motion::calm() { Duration::ZERO } else { time },
            curve,
        );
    }
}

impl Desktop {
    pub(super) fn rail_input(&mut self, notch: usize, message: &MSG) -> bool {
        let surface = &mut self.surfaces[notch];
        match message.message {
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                surface.rail_fx.down = None;
                surface.rail_fx.press = Tween::rest(0.0);
                surface.request(Repaint::Full);
                return false;
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => {}
            _ => return false,
        }
        let media = self.pages.track(&self.media).is_some();
        let now = Instant::now();
        let slot = surface.tab_rail(&self.pages, media, now).and_then(|rail| {
            layout::rail_tab_at(
                surface.bounds.width,
                surface.dpi,
                surface.motion.value(now),
                media,
                rail,
                point(message.lParam),
            )
        });
        let rail = &mut surface.rail_fx;
        if message.message == WM_LBUTTONDOWN {
            rail.down = slot;
            if slot.is_some() {
                RailFx::go(
                    &mut rail.press,
                    1.0,
                    motion::HOVER_IN_TIME / 3,
                    motion::SETTLE,
                );
                surface.request(Repaint::Full);
                surface.live = true;
            }
            return slot.is_some();
        }
        let consumed = rail.down.is_some() || slot.is_some();
        let selected = rail.release(slot);
        if rail.press.target() > 0.0 {
            RailFx::go(&mut rail.press, 0.0, motion::POP_TIME, motion::POP);
            surface.request(Repaint::Full);
            surface.live = true;
        }
        if consumed {
            self.pages.touch();
            if let Some(tab) =
                selected.and_then(|index| self.pages.tabs.visible().as_slice().get(index).copied())
            {
                self.select_tab(tab);
            }
        }
        consumed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_rail_has_no_phantom_hover() {
        let fx = RailFx::new();
        assert_eq!(fx.expansion(Instant::now()), [0.; 7]);
    }

    #[test]
    fn switching_tabs_transfers_the_width_without_a_pulse() {
        let mut fx = RailFx::new();
        fx.hover.target = Some(1);
        let start = Instant::now();
        fx.hover.aim(Some(2), start);
        for ms in (0..=360).step_by(8) {
            let now = start + Duration::from_millis(ms);
            let sum: f32 = fx.expansion(now).into_iter().sum();
            assert!((sum - 1.).abs() < 0.001, "width changed at {ms} ms, {sum}");
        }
    }

    #[test]
    fn a_fast_reversal_preserves_velocity_and_settles_on_the_last_tab() {
        let mut hover = Hover::default();
        let start = Instant::now();
        hover.aim(Some(4), start);
        let turn = start + Duration::from_millis(46);
        let before = hover.sample(turn);
        hover.aim(Some(1), turn);
        let after = hover.sample(turn);
        assert!((before[4].0 - after[4].0).abs() < 1e-5);
        assert!((before[4].1 - after[4].1).abs() < 1e-5);
        assert_eq!(hover.sample(turn + motion::HOVER_IN_TIME)[1], (1., 0.));
    }

    #[test]
    fn a_release_selects_only_the_slot_the_press_started_on() {
        let mut fx = RailFx::new();
        fx.down = Some(2);
        assert_eq!(fx.release(Some(4)), None);
        assert_eq!(fx.release(Some(4)), None);
        fx.down = Some(4);
        assert_eq!(fx.release(Some(4)), Some(4));
        assert_eq!(fx.down, None);
        fx.down = Some(4);
        assert_eq!(fx.release(None), None);
        assert_eq!(fx.down, None);
    }

    #[test]
    fn only_the_hovered_tab_aims_open() {
        let mut fx = RailFx::new();
        fx.active = 3;
        for hover in [None, Some(0), Some(3), Some(6)] {
            fx.aim(hover);
            for index in 0..7 {
                let open = hover == Some(index);
                assert_eq!(
                    fx.expansion(Instant::now() + Duration::from_secs(1))[index],
                    f32::from(open),
                    "{hover:?}"
                );
            }
        }
    }

    #[test]
    fn a_hidden_rail_rests_closed_with_no_press() {
        let mut fx = RailFx::new();
        (fx.active, fx.down) = (5, Some(1));
        fx.aim(Some(1));
        fx.settle();
        assert_eq!(fx.down, None);
        for index in 0..7 {
            assert_eq!(
                fx.expansion(Instant::now() + Duration::from_secs(1))[index],
                0.0
            );
        }
    }
}
