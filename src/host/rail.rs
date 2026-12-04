//! The notch tab rail's motion state. The slots never move (`layout::rail_item`): hover only fades a soft fill and the
//! glyph's ink, and only the current tab shows its name. Spec: `cook/design/notch-rail.md`.
use super::*;

/// Hover fills, name cross-fades and the sliding indicator share the existing frame clock. Reduced motion lands instantly.
#[derive(Clone, Copy)]
pub(super) struct RailFx {
    pub(super) ind: Tween,
    pub(super) pop: Tween,
    /// Per-slot hover strength (fill and glyph ink); it never changes a slot's size or place.
    pub(super) hover: [Tween; 7],
    /// Per-slot name strength: 1 only for the current tab, so the name and the glyph cross-fade.
    pub(super) name: [Tween; 7],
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
            hover: [Tween::rest(0.0); 7],
            name: std::array::from_fn(|index| Tween::rest(f32::from(index == 0))),
            press: Tween::rest(0.0),
            line: Tween::rest(0.0),
            active: 0,
            down: None,
        }
    }
    pub(super) fn running(&self, now: Instant) -> bool {
        [self.ind, self.pop, self.press, self.line]
            .iter()
            .chain(self.hover.iter())
            .chain(self.name.iter())
            .any(|tween| tween.running(now))
    }
    /// Fades the hovered slot's fill in and the others out, and the current tab's name in and the others' out;
    /// interrupted transitions turn around from where they are.
    pub(super) fn aim(&mut self, hover: Option<usize>) {
        for (index, tween) in self.hover.iter_mut().enumerate() {
            let on = hover == Some(index);
            let time = if on {
                motion::HOVER_IN_TIME
            } else {
                motion::HOVER_OUT_TIME
            };
            Self::go(tween, f32::from(on), time, motion::SETTLE);
        }
        for (index, tween) in self.name.iter_mut().enumerate() {
            let on = index == self.active;
            Self::go(tween, f32::from(on), motion::HOVER_IN_TIME, motion::SETTLE);
        }
    }
    /// A hidden notch gets no frames: everything is at rest at once.
    pub(super) fn settle(&mut self) {
        let active = self.active;
        self.hover = [Tween::rest(0.0); 7];
        self.name = std::array::from_fn(|index| Tween::rest(f32::from(index == active)));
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
        let slot = self.pages.rail(media).and_then(|rail| {
            layout::rail_tab_at(
                surface.bounds.width,
                surface.dpi,
                surface.motion.value(Instant::now()),
                media,
                rail,
                point(message.lParam),
            )
        });
        let rail = &mut surface.rail_fx;
        if message.message == WM_LBUTTONDOWN {
            rail.down = slot;
            if slot == Some(rail.active) {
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
    fn only_the_current_tab_aims_at_its_name_whatever_is_hovered() {
        let mut fx = RailFx::new();
        fx.active = 3;
        for hover in [None, Some(0), Some(3), Some(6)] {
            fx.aim(hover);
            for index in 0..7 {
                assert_eq!(fx.name[index].target(), f32::from(index == 3), "{hover:?}");
                assert_eq!(fx.hover[index].target(), f32::from(hover == Some(index)));
            }
        }
    }

    #[test]
    fn a_hidden_rail_rests_with_the_current_name_and_no_press() {
        let mut fx = RailFx::new();
        (fx.active, fx.down) = (5, Some(1));
        fx.aim(Some(1));
        fx.settle();
        assert_eq!(fx.down, None);
        for index in 0..7 {
            assert_eq!(fx.hover[index].target(), 0.0);
            assert_eq!(fx.name[index].target(), f32::from(index == 5));
        }
    }
}
