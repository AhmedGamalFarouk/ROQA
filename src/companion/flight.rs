//! From colon to eyes (`design/two-dots`): the clock's two dots leave it and become Nuqta's eyes while its body slides
//! out from behind the notch, and the same backwards when it goes home. Pure arithmetic over the time since the start.
use super::shape::{Dot, Point, mix};
use crate::motion::{self, Curve};
use std::time::{Duration, Instant};

/// The dots land after this long, going out and going home.
const OUT: Duration = Duration::from_millis(420);
pub const HOME: Duration = Duration::from_millis(240);
/// The clock's own colon then fades in.
const INK: Duration = Duration::from_millis(120);
/// How far behind the edge the body waits.
const BEHIND: f32 = 34.0;
const COME: Curve = Curve::Bezier(0.34, 1.14, 0.5, 1.0);

/// On the way out, at these times (ms): each eye's share of the way across and down, and how far across a dot is. The
/// upper dot becomes the left eye.
const WAY: [(f32, [Point; 2], f32); 5] = [
    (0.0, [(0.0, 0.0), (0.0, 0.0)], 2.56),
    (100.0, [(0.272, 0.278), (0.168, 0.367)], 3.1),
    (210.0, [(0.888, 0.599), (0.69, 0.782)], 4.8),
    (320.0, [(1.0, 1.087), (1.0, 1.079)], 6.0),
    (420.0, [(1.0, 1.0), (1.0, 1.0)], 6.0),
];
/// Going home at the first time (ms) it is where it was at the second on the way out.
const BACK: [(f32, f32); 4] = [(0.0, 420.0), (80.0, 210.0), (140.0, 100.0), (240.0, 0.0)];

/// The clock's colon: Nuqta's eyes while it is home, plain ink while it is out, and gone while the dots fly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Colon {
    pub lit: bool,
    /// 0 is all there, 1 is gone.
    pub hidden: f32,
    pub dots: Option<[Dot; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    start: Instant,
    out: bool,
    /// The colon it leaves or goes to; `None` with no clock in sight: then only the body moves.
    colon: Option<[Point; 2]>,
}

fn ms(time: Duration) -> f32 {
    time.as_secs_f32() * 1000.0
}

/// The straight way through `points` at `x`, which one of them holds.
fn along(points: impl Iterator<Item = Point> + Clone, x: f32) -> f32 {
    let (mut from, mut value) = (None::<Point>, 0.0);
    for (at, to) in points {
        value = to;
        match from {
            Some((start, was)) if x <= at => return mix(was, to, (x - start) / (at - start)),
            _ if x <= at => return to,
            _ => from = Some((at, to)),
        }
    }
    value
}

impl Flight {
    pub fn out(now: Instant, colon: Option<[Point; 2]>) -> Self {
        Self {
            start: now,
            out: true,
            colon,
        }
    }
    /// Home from the face, or from wherever the way out had got to.
    pub fn home(now: Instant, colon: Option<[Point; 2]>, was: Option<Self>) -> Self {
        let left = was.filter(|was| was.out).map_or(OUT, |was| now - was.start);
        // The two times the other way round, and rising.
        let back = BACK.iter().rev().map(|&(home, out)| (out, home));
        let done = along(back, ms(left).min(ms(OUT)));
        Self {
            start: now - Duration::from_secs_f32(done / 1000.0),
            out: false,
            colon,
        }
    }
    /// The way out waits for frames that came this much late, as Windows' media service makes them at start-up.
    pub fn held_up(&mut self, late: Duration) {
        if self.out {
            self.start += late;
        }
    }
    fn since(&self, now: Instant) -> f32 {
        ms(now.saturating_duration_since(self.start))
    }
    /// When the body has gone in.
    pub fn end(&self) -> Instant {
        self.start + HOME
    }
    pub fn over(&self, now: Instant) -> bool {
        self.out && now >= self.start + OUT + INK
    }
    /// The dots still fly: nothing moves the eyes yet.
    pub fn flies(&self, now: Instant) -> bool {
        !self.out || now < self.start + OUT
    }
    /// How far the body still is behind the edge, up being less than 0.
    pub fn behind(&self, now: Instant) -> f32 {
        let t = self.since(now);
        BEHIND
            * if self.out {
                COME.at((t - 60.0) / 360.0) - 1.0
            } else {
                -motion::SLIDE.at((t - 50.0) / 190.0)
            }
    }
    /// The clock's colon now, its dots on the way between `eyes` and the clock.
    pub fn colon(&self, now: Instant, eyes: [Point; 2]) -> Colon {
        let t = self.since(now);
        let Some(colon) = self.colon else {
            return Colon::default();
        };
        if !self.flies(now) {
            return Colon {
                hidden: 1.0 - ((t - ms(OUT)) / ms(INK)).min(1.0),
                ..Colon::default()
            };
        }
        let at = if self.out {
            t
        } else {
            along(BACK.into_iter(), t)
        };
        // Softer where it leaves the clock and where it lands.
        let (soft, last) = (WAY[1].0, WAY[3].0);
        let at = if at < soft {
            at * at / soft
        } else if at > last {
            let left = 1.0 - (at - last) / (ms(OUT) - last);
            ms(OUT) - left * left * (ms(OUT) - last)
        } else {
            at
        };
        let dot = |i: usize| {
            let x = along(WAY.iter().map(|way| (way.0, way.1[i].0)), at);
            let y = along(WAY.iter().map(|way| (way.0, way.1[i].1)), at);
            let across = along(WAY.iter().map(|way| (way.0, way.2)), at);
            let (from, to) = (colon[i], eyes[i]);
            ((mix(from.0, to.0, x), mix(from.1, to.1, y)), across)
        };
        Colon {
            lit: false,
            hidden: if self.out { 1.0 } else { (t / 80.0).min(1.0) },
            dots: Some([dot(0), dot(1)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: [Point; 2] = [(100.0, 13.0), (100.0, 17.5)];
    const FACE: [Point; 2] = [(114.0, 46.5), (126.0, 46.5)];

    fn after(flight: &Flight, ms: u64) -> Colon {
        flight.colon(flight.start + Duration::from_millis(ms), FACE)
    }
    fn near(a: Point, b: Point) -> bool {
        (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05
    }

    #[test]
    fn the_dots_leave_the_colon_and_land_as_the_eyes() {
        let out = Flight::out(Instant::now(), Some(CLOCK));
        let [left, right] = after(&out, 0).dots.unwrap();
        assert!(near(left.0, CLOCK[0]) && near(right.0, CLOCK[1]) && left.1 == 2.56);
        // The design's moment at 210 ms.
        let [left, right] = after(&out, 210).dots.unwrap();
        assert!(near(left.0, (112.43, 33.07)), "{left:?}");
        assert!(near(right.0, (117.94, 40.18)), "{right:?}");
        let [left, right] = after(&out, 419).dots.unwrap();
        assert!(near(left.0, FACE[0]) && near(right.0, FACE[1]) && left.1 == 6.0);
        // Then the clock gets its own colon back, in ink.
        assert_eq!(
            (after(&out, 420).hidden, after(&out, 420).dots),
            (1.0, None)
        );
        assert_eq!(after(&out, 540), Colon::default());
    }

    #[test]
    fn it_goes_home_the_same_way_and_from_the_middle_of_the_way_out() {
        let now = Instant::now();
        let home = Flight::home(now, Some(CLOCK), None);
        let [left, _] = after(&home, 0).dots.unwrap();
        assert!(near(left.0, FACE[0]));
        assert_eq!(after(&home, 80).hidden, 1.0);
        let [left, right] = after(&home, 240).dots.unwrap();
        assert!(near(left.0, CLOCK[0]) && near(right.0, CLOCK[1]));

        let out = Flight::out(now, Some(CLOCK));
        for ms in [40, 100, 160, 300, 400] {
            let turn = now + Duration::from_millis(ms);
            let back = Flight::home(turn, Some(CLOCK), Some(out));
            let (was, is) = (out.colon(turn, FACE), back.colon(turn, FACE));
            let jump = was.dots.unwrap().map(|dot| dot.0);
            let to = is.dots.unwrap().map(|dot| dot.0);
            assert!(near(jump[0], to[0]) && near(jump[1], to[1]), "{ms}");
        }
    }

    #[test]
    fn the_body_waits_behind_the_edge_and_comes_all_the_way() {
        let out = Flight::out(Instant::now(), None);
        let at = |flight: &Flight, ms| flight.behind(flight.start + Duration::from_millis(ms));
        assert!((at(&out, 0) + BEHIND).abs() < 0.01 && (at(&out, 60) + BEHIND).abs() < 0.01);
        assert!(at(&out, 420).abs() < 0.01 && at(&out, 240) > -6.0);
        assert_eq!(after(&out, 100), Colon::default(), "no clock, no dots");
        let home = Flight::home(out.start, None, None);
        assert!(at(&home, 50).abs() < 0.01);
        assert!((at(&home, 240) + BEHIND).abs() < 0.01);
    }
}
