//! The tab row's state: the light on the pointed or focused tab, the chosen one's capsule and the press.
use super::*;

/// The disc and the sliding capsule share the existing frame clock. Reduced motion lands instantly.
#[derive(Clone, Copy)]
pub(super) struct RailFx {
    pub(super) ind: Tween,
    pub(super) pop: Tween,
    /// The disc's fade and the tab it lies under; it jumps between tabs and never travels.
    disc: Tween,
    disc_at: usize,
    /// The tab the pointer or the keyboard is on.
    on: Option<usize>,
    pub(super) press: Tween,
    /// The pointer is on a part of Now, the output button, or the Timer page's Focus.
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
            disc: Tween::rest(0.0),
            disc_at: 0,
            on: None,
            press: Tween::rest(0.0),
            line: Tween::rest(0.0),
            active: 0,
            down: None,
        }
    }
    pub(super) fn running(&self, now: Instant) -> bool {
        [self.ind, self.pop, self.disc, self.press, self.line]
            .iter()
            .any(|tween| tween.running(now))
    }

    /// The tab the disc is under and how much of it shows.
    pub(super) fn hover(&self, now: Instant) -> Option<(usize, f32)> {
        let shown = self.disc.value(now);
        (shown > 0.0).then_some((self.disc_at, shown))
    }

    pub(super) fn aim(&mut self, on: Option<usize>) {
        if on.is_some() != self.on.is_some() {
            let (to, time) = match on {
                Some(_) => (1.0, motion::HOVER_IN_TIME),
                None => (0.0, motion::HOVER_OUT_TIME),
            };
            Self::go(&mut self.disc, to, time, motion::SETTLE);
        }
        self.disc_at = on.unwrap_or(self.disc_at);
        self.on = on;
    }
    /// A hidden notch gets no frames: everything is at rest at once.
    pub(super) fn settle(&mut self) {
        (self.disc, self.on) = (Tween::rest(0.0), None);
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
    /// The pointer moved over notch `notch`: its tab, Shelf row, or the control with a light of its own (a part of Now,
    /// the output button, the idle Timer page's Focus) lights.
    pub(super) fn hover_page(&mut self, notch: usize, at: (i32, i32), progress: f32) {
        let surface = &self.surfaces[notch];
        let (width, dpi) = (surface.bounds.width, surface.dpi);
        let live = self.pages.track(&self.media).is_some();
        let tab = (self.pages.rail())
            .and_then(|rail| layout::rail_tab_at(width, dpi, progress, live, rail, at));
        let page = self.page();
        let over = (page == Tab::Now)
            .then(|| self.now_part(notch, at))
            .flatten();
        let line = match page {
            Tab::Now => over.is_some(),
            Tab::Media => layout::output_at(width, dpi, progress, at.0, at.1),
            Tab::Timer => {
                let view = self.pages.timer_view(&self.timers, Instant::now());
                let controls = timer::controls(view.as_ref());
                let buttons = (controls.len(), false);
                view.is_none_or(|view| view.done)
                    && layout::page_button_at(width, dpi, progress, live, buttons, at)
                        .is_some_and(|button| controls[button] == timer::Ctl::Focus)
            }
            _ => false,
        };
        let count = self.shelf.count();
        let row = (page == Tab::Shelf && count > 0)
            .then(|| layout::list_at(width, dpi, progress, live, count, at))
            .flatten();
        let surface = &mut self.surfaces[notch];
        surface.set_line_hover(line);
        if over.is_some() && over != surface.over {
            surface.over = over;
            surface.request(Repaint::Full);
        }
        if (tab, row) != (surface.tab_hover, surface.row_hover) {
            surface.row_hover = row;
            surface.set_tab_hover(tab);
            surface.request(Repaint::Full);
        }
    }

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
        let slot = self.pages.rail().and_then(|rail| {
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
                let other = tab != self.page();
                self.select_tab(tab);
                if other {
                    self.tab_clicked();
                }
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
    fn the_disc_jumps_with_the_pointer_and_a_hidden_row_rests_without_it() {
        let mut fx = RailFx::new();
        let later = || Instant::now() + Duration::from_secs(1);
        assert_eq!(fx.hover(later()), None, "no phantom hover");
        for on in [0, 3, 6] {
            fx.aim(Some(on));
            assert_eq!(fx.hover(later()), Some((on, 1.0)));
        }
        fx.aim(None);
        assert_eq!(fx.hover(later()), None);
        (fx.active, fx.down) = (5, Some(1));
        fx.aim(Some(1));
        fx.settle();
        assert_eq!((fx.down, fx.hover(Instant::now())), (None, None));
        fx.aim(Some(1));
        assert_eq!(fx.hover(later()), Some((1, 1.0)), "it lights again");
    }
}
