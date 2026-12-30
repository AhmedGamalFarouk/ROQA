//! What one closed notch says around its clock, or in place of it (`design/one-place`): what is on at the left (the
//! music, a timer or both), what comes next at the right (the next prayer with `Settings::pill_prayer`, else the date),
//! and a pulled level's line for a moment. The prayer's words come from the Prayer page's own view, so they change with
//! the minute clock and add no timer.

use super::*;
use crate::graphics::{
    NextPrayer, PULLED_WIDTH, Pulled, TimerLine, left_width, pill_width, words_width,
};

/// One of them and how much of it shows. The last one stays while it fades out.
struct Shown<T> {
    last: Option<T>,
    fx: Tween,
}
impl<T> Shown<T> {
    fn new() -> Self {
        Self {
            last: None,
            fx: Tween::rest(0.0),
        }
    }
    /// This frame's. True when it starts to come or go, so the notch needs frames; a hidden notch lands at once.
    fn set(&mut self, item: Option<T>, visible: bool) -> bool {
        let to = if item.is_some() { 1.0 } else { 0.0 };
        self.last = item.or(self.last.take());
        turn(&mut self.fx, to, visible)
    }
    fn at(&self, now: Instant) -> Option<(&T, f32)> {
        let shown = self.fx.value(now);
        self.last.as_ref().filter(|_| shown > 0.0).zip(Some(shown))
    }
}

/// Eases `fx` to `to`; true when that starts.
fn turn(fx: &mut Tween, to: f32, visible: bool) -> bool {
    if fx.target() == to {
        return false;
    }
    if visible {
        fx.retarget(to, motion::SETTLE_TIME, motion::SETTLE);
    } else {
        *fx = Tween::rest(to);
    }
    visible
}

pub(super) struct ClosedPill {
    /// The prayer's text and its widest form (`prayer_tab::pill_line`).
    prayer: Shown<[String; 2]>,
    /// The date, and whether it is at the left.
    day: Shown<(String, bool)>,
    timer: Shown<TimerLine>,
    music: Shown<()>,
    pulled: Shown<Pulled>,
    /// The plain pill's width in DIPs.
    width: Tween,
}

impl ClosedPill {
    pub(super) fn new() -> Self {
        Self {
            prayer: Shown::new(),
            day: Shown::new(),
            timer: Shown::new(),
            music: Shown::new(),
            pulled: Shown::new(),
            width: Tween::rest(layout::NOTCH.width),
        }
    }
    /// This frame's words, and the closed notch's width for them. True when something starts to move.
    pub(super) fn step(
        &mut self,
        pages: &Pages,
        (timer, music): (Option<&timer::View>, bool),
        (time, low, visible): (&str, bool, bool),
        now: Instant,
    ) -> Result<bool> {
        let dots = pages.dots.alpha();
        let pulled = pages.pulled.map(|(level, _)| level);
        let line = timer.and_then(TimerLine::of);
        let prayer = pages.closed_prayer();
        let left = left_width(music, line.as_ref());
        // The system readings stand at both sides while nothing is on.
        let readings = pages.sysbar.on && left == 0.0;
        // The date fills the side that what is on, or the prayer, leaves empty. The clock alone needs neither.
        let dated = !readings && (left > 0.0) != prayer.is_some();
        let day = dated.then(|| (pages.today.short.clone(), prayer.is_some()));
        let width = if pulled.is_some() {
            PULLED_WIDTH
        } else if readings {
            layout::sysbar_width()
        } else {
            let date = match &day {
                Some((text, _)) => words_width(text)?,
                None => 0.0,
            };
            let sides = match &prayer {
                Some([_, widest]) => (left.max(date), words_width(widest)?),
                None => (left, date),
            };
            let wide = pill_width(time, sides, dots, low)?;
            if music && pages.lyrics.band.target() > 0.0 {
                wide.max(PULLED_WIDTH)
            } else {
                wide
            }
        };
        let moves = [
            self.prayer.set(prayer, visible),
            self.day.set(day, visible),
            self.timer.set(line, visible),
            self.music.set(music.then_some(()), visible),
            self.pulled.set(pulled, visible),
            turn(&mut self.width, width, visible),
        ];
        layout::set_pill_width(self.width.value(now));
        Ok(moves.contains(&true))
    }
    pub(super) fn running(&self, now: Instant) -> bool {
        [
            &self.prayer.fx,
            &self.day.fx,
            &self.timer.fx,
            &self.music.fx,
            &self.pulled.fx,
            &self.width,
        ]
        .iter()
        .any(|fx| fx.running(now))
    }
    pub(super) fn prayer(&self, now: Instant) -> Option<NextPrayer<'_>> {
        let ([text, widest], shown) = self.prayer.at(now)?;
        Some(NextPrayer {
            text,
            widest,
            shown,
        })
    }
    pub(super) fn day(&self, now: Instant) -> Option<(&str, bool, f32)> {
        let ((text, left), shown) = self.day.at(now)?;
        Some((text, *left, shown))
    }
    pub(super) fn timer(&self, now: Instant) -> Option<(&TimerLine, f32)> {
        self.timer.at(now)
    }
    pub(super) fn music(&self, now: Instant) -> f32 {
        self.music.fx.value(now)
    }
    pub(super) fn pulled(&self, now: Instant) -> Option<(Pulled, f32)> {
        self.pulled.at(now).map(|(level, shown)| (*level, shown))
    }
}

impl Desktop {
    /// The volume keys or another app changed the sound, or ROQA changed a screen's brightness (no event says when
    /// something else does): every closed notch shows its line for a moment, and an open one says it in words.
    pub(super) fn show_pulled(&mut self, pulled: Pulled) {
        let now = Instant::now();
        self.pages.pulled = Some((pulled, now + PULLED_NOTICE));
        self.peek_tucked_notches();
        if self.surfaces.iter().any(Surface::expanded) {
            let (text, mark) = match pulled {
                Pulled::Sound(level) if level.muted => ("Muted".to_owned(), power::Mark::Muted),
                Pulled::Sound(level) => {
                    (format!("Volume {}%", level.percent), power::Mark::Speaker)
                }
                Pulled::Light(percent) => (format!("Brightness {percent}%"), power::Mark::Sun),
            };
            let extra = power::Extra::Peek(mark);
            self.power.announce(text, now, PULLED_NOTICE, extra);
        }
        self.request_notches(Repaint::Full, |_| true);
    }
    /// Ends the pulled line; returns the wait until then.
    pub(super) fn refresh_pulled(&mut self) -> u32 {
        let Some((_, until)) = self.pages.pulled else {
            return INFINITE;
        };
        let now = Instant::now();
        if now < until {
            return milliseconds_until(until, now);
        }
        self.pages.pulled = None;
        self.request_notches(Repaint::Full, |_| true);
        INFINITE
    }
    /// A closed notch shows a timer that runs, so its seconds must follow.
    pub(super) fn timer_on_pill(&self, now: Instant) -> bool {
        self.pages.tabs.on(Tab::Timer)
            && (self.timers.running() || self.pages.stopwatch.running())
            && self.surfaces.iter().any(|s| {
                s.visible
                    && s.kind() == SurfaceKind::Notch
                    && s.collapsed(now)
                    && s.slim(now) == 0.0
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_keeps_its_words_while_it_fades_out_and_a_hidden_notch_gets_no_frames() {
        let later = || Instant::now() + Duration::from_secs(1);
        let mut next = Shown::new();
        assert!(!next.set(None, true));
        assert!(next.at(later()).is_none());
        assert!(
            !next.set(Some("Fajr 5:15"), false),
            "hidden: it lands without frames"
        );
        assert_eq!(next.at(Instant::now()), Some((&"Fajr 5:15", 1.0)));
        assert!(!next.set(Some("Fajr 5:15"), true), "nothing new");
        assert!(next.set(None, true));
        assert_eq!(next.last, Some("Fajr 5:15"));
        assert!(next.at(later()).is_none());
    }
}
