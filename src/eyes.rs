//! The mascot's moods and shows: timed gestures over a resting face, with no idle paint loop. Its body is `companion.rs`.

use crate::agent;
mod companion;
use companion::Contact;
pub use companion::Memory;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    /// Music is playing.
    Happy,
    /// Long idle, or late at night.
    Sleepy,
    /// A power or device notice shows.
    Surprised,
    /// A low or critical battery notice shows: small and flat.
    Wince,
    /// A prayer reminder is active: half-lidded, with a stepped glow.
    Adhan,
    /// The weather report says it rains or storms: droopy.
    Rain,
    /// A coding agent is working: narrowed and steady.
    Busy,
}

/// Squash and stretch: the shape the eye holds for one step of a show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Rest,
    Squash,
    Stretch,
    /// The pointer arrived: wide and a little flat, sitting low (brand "squash on hover").
    Bump,
    /// Lids sliding down for a doze.
    Doze,
    /// The right eye hops, and the body waves with it; the shape is the rest one.
    Wave,
    /// Left lid stays shut a beat longer.
    Wink,
}

/// No input for this long counts as long idle.
pub const IDLE_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    pub playing: bool,
    pub alert: bool,
    /// A timer or Pomodoro round just finished.
    pub timer_done: bool,
    /// A low or critical battery notice shows.
    pub low: bool,
    pub idle: bool,
    /// A prayer reminder is active.
    pub adhan: bool,
    /// What the coding agents last reported (`agent::Agents::state`).
    pub agent: Option<agent::State>,
    /// The weather report shows a rain or storm condition.
    pub rain: bool,
    /// Local hour, 0 to 23.
    pub hour: u8,
}

/// Late means 23:00 to 04:59.
pub fn late(hour: u8) -> bool {
    !(5..23).contains(&hour)
}

/// The mood the facts call for: a prayer reminder, then a fresh alert, outrank the rain page, which outranks
/// music; music outranks sleep.
pub fn mood(facts: Facts) -> Mood {
    if facts.adhan {
        Mood::Adhan
    } else if let Some(state) = facts.agent {
        match state {
            agent::State::Working => Mood::Busy,
            agent::State::Needs => Mood::Surprised,
            agent::State::Done => Mood::Happy,
        }
    } else if facts.low {
        Mood::Wince
    } else if facts.timer_done {
        Mood::Happy
    } else if facts.alert {
        Mood::Surprised
    } else if facts.rain {
        Mood::Rain
    } else if facts.playing {
        Mood::Happy
    } else if facts.idle || late(facts.hour) {
        Mood::Sleepy
    } else {
        Mood::Idle
    }
}

/// One open eye in DIPs: size, vertical offset from the face's middle, and the fractions of its height cut off by
/// a flat top and bottom lid. The top lid may slant: down towards the nose (above 0) or away from it. Both eyes
/// share it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub top: f32,
    pub bottom: f32,
    pub slant: f32,
}

/// The base capsule.
const BASE: (f32, f32) = (4.7, 10.0);

/// (width factor, height factor, dy, top lid, bottom lid, slant) per mood, then the pose's factors on top: wide and flat
/// at the squash, tall and thin at the stretch. Happy eyes are closed arcs, which the body draws.
pub fn eye(mood: Mood, pose: Pose) -> Eye {
    let (sx, sy, dy, top, bottom, slant) = match mood {
        Mood::Idle | Mood::Happy => (1.0, 1.0, 0.0, 0.0, 0.0, 0.0),
        Mood::Sleepy => (1.35, 1.0, -0.5, 0.5, 0.0, 0.0),
        Mood::Surprised => (1.05, 1.32, 0.0, 0.0, 0.0, 0.0),
        Mood::Wince => (1.35, 0.36, 1.5, 0.0, 0.0, 0.0),
        Mood::Adhan => (1.45, 1.0, 0.0, 0.26, 0.26, 0.0),
        Mood::Rain => (1.3, 1.0, 1.0, 0.36, 0.0, -0.45),
        Mood::Busy => (1.3, 1.0, 0.0, 0.38, 0.0, 0.3),
    };
    // Pose factors: width, height, extra dy and extra top lid.
    let (px, py, pdy, ptop) = match pose {
        Pose::Rest | Pose::Wave | Pose::Wink => (1.0, 1.0, 0.0, 0.0),
        Pose::Squash => (1.1, 0.12, 0.0, 0.0),
        Pose::Stretch => (0.86, 1.14, 0.0, 0.0),
        Pose::Bump => (1.28, 0.82, 1.0, 0.0),
        Pose::Doze => (1.15, 0.5, 1.6, 0.2),
    };
    Eye {
        w: BASE.0 * sx * px,
        h: BASE.1 * sy * py,
        dy: dy + pdy,
        top: top + ptop,
        bottom,
        slant,
    }
}

/// One step of a show: the eyes' opacity, horizontal look (DIPs), whether they smile, the squash pose and how
/// long it holds (ms). Stepped opacity is the fade; a show is about a dozen paints.
type Step = (f32, f32, bool, Pose, u64);
const R: Pose = Pose::Rest;
const SQ: Pose = Pose::Squash;
const ST: Pose = Pose::Stretch;
const BP: Pose = Pose::Bump;
const DZ: Pose = Pose::Doze;
const WV: Pose = Pose::Wave;
/// A blink anticipates with a stretch, squashes and overshoots back (U3). The last step of every show is the
/// resting one: it ends the show.
const BLINK: [Step; 10] = [
    (0.3, 0.0, false, R, 60),
    (0.7, 0.0, false, R, 60),
    (1.0, 0.0, false, R, 450),
    (1.0, 0.0, false, ST, 50),
    (1.0, 0.0, false, SQ, 90),
    (1.0, 0.0, false, ST, 60),
    (1.0, 0.0, false, R, 450),
    (0.7, 0.0, false, R, 60),
    (0.3, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];
const LOOK: [Step; 11] = [
    (0.3, 0.0, false, R, 60),
    (0.7, 0.0, false, R, 60),
    (1.0, -4.0, false, R, 350),
    (1.0, 4.0, false, R, 350),
    (1.0, 0.0, false, ST, 50),
    (1.0, 0.0, false, SQ, 90),
    (1.0, 0.0, false, ST, 60),
    (1.0, 0.0, false, R, 250),
    (0.6, 0.0, false, R, 60),
    (0.3, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];
const SMILE: [Step; 7] = [
    (0.3, 0.0, false, R, 60),
    (0.7, 0.0, false, R, 60),
    (1.0, 0.0, true, SQ, 100),
    (1.0, 0.0, true, R, 900),
    (0.6, 0.0, true, R, 60),
    (0.3, 0.0, true, R, 60),
    (0.0, 0.0, false, R, 0),
];
/// A sleepy blink: close 160 ms, hold 120, open 260, then fade (`Doze` is the half-closed pose).
const SLOW_BLINK: [Step; 8] = [
    (0.5, 0.0, false, R, 60),
    (1.0, 0.0, false, R, 500),
    (1.0, 0.0, false, DZ, 160),
    (1.0, 0.0, false, SQ, 120),
    (1.0, 0.0, false, DZ, 260),
    (1.0, 0.0, false, R, 450),
    (0.5, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];
/// The pointer arrived while the eyes show: a quick squash, then back with the pop curve's overshoot (a
/// stretch step), rest and out.
const BUMP: [Step; 6] = [
    (1.0, 0.0, false, BP, 90),
    (1.0, 0.0, false, ST, 70),
    (1.0, 0.0, false, R, 700),
    (0.6, 0.0, false, R, 60),
    (0.3, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];
/// The pointer arrived while the eyes were hidden: they pop in squashed, overshoot, settle and fade.
const HELLO: [Step; 7] = [
    (0.5, 0.0, false, BP, 80),
    (1.0, 0.0, false, BP, 90),
    (1.0, 0.0, false, ST, 70),
    (1.0, 0.0, false, R, 600),
    (0.6, 0.0, false, R, 60),
    (0.3, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];
/// A mood event (happy or surprised): fade in squashing, overshoot, hold, fade out.
const EVENT: [Step; 8] = [
    (0.4, 0.0, false, SQ, 80),
    (1.0, 0.0, false, SQ, 120),
    (1.0, 0.0, false, ST, 120),
    (1.0, 0.0, false, R, 1500),
    (0.7, 0.0, false, R, 60),
    (0.4, 0.0, false, R, 60),
    (0.15, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];

/// The adhan: fade in, three slow glow pulses (stepped opacity), fade out; 11 paints in about 4 s.
const ADHAN: [Step; 11] = [
    (0.4, 0.0, false, R, 80),
    (0.7, 0.0, false, R, 80),
    (1.0, 0.0, false, R, 700),
    (0.65, 0.0, false, R, 700),
    (1.0, 0.0, false, R, 700),
    (0.65, 0.0, false, R, 700),
    (1.0, 0.0, false, R, 700),
    (0.65, 0.0, false, R, 300),
    (0.35, 0.0, false, R, 80),
    (0.15, 0.0, false, R, 80),
    (0.0, 0.0, false, R, 0),
];
/// Rain: the droopy eyes fade in, hold and fade out.
const RAIN: [Step; 6] = [
    (0.4, 0.0, false, R, 80),
    (0.8, 0.0, false, R, 80),
    (1.0, 0.0, false, R, 1800),
    (0.6, 0.0, false, R, 60),
    (0.3, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];

/// A timer finished: the event's squash and stretch, then the right eye hops once (the pop, no loop) and the
/// eyes fade.
const CHEER: [Step; 10] = [
    (0.4, 0.0, false, SQ, 80),
    (1.0, 0.0, false, SQ, 120),
    (1.0, 0.0, false, ST, 120),
    (1.0, 0.0, false, R, 250),
    (1.0, 0.0, false, WV, 160),
    (1.0, 0.0, false, R, 900),
    (0.7, 0.0, false, R, 60),
    (0.4, 0.0, false, R, 60),
    (0.15, 0.0, false, R, 60),
    (0.0, 0.0, false, R, 0),
];

/// Waking up (start-up, resume, back from sleepy): the eyes open from a squash, stretch, smile and fade.
/// then wave: the right eye hops twice.
const WAKE: [Step; 11] = [
    (0.4, 0.0, false, SQ, 80),
    (1.0, 0.0, false, SQ, 120),
    (1.0, 0.0, false, ST, 120),
    (1.0, 0.0, false, R, 250),
    (1.0, 0.0, true, WV, 140),
    (1.0, 0.0, true, R, 140),
    (1.0, 0.0, true, WV, 140),
    (1.0, 0.0, true, R, 300),
    (0.6, 0.0, true, R, 60),
    (0.3, 0.0, true, R, 60),
    (0.0, 0.0, false, R, 0),
];

/// The gap before the next idle show: `MIN_GAP` plus up to `SPREAD_MS` more.
const MIN_GAP: Duration = Duration::from_secs(40);
const SPREAD_MS: u32 = 60_000;

/// What the face shows now: the mood's shape (or a smile), the pose, the glow and the look to one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub mood: Mood,
    pub pose: Pose,
    pub alpha: f32,
    pub look: f32,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    steps: &'static [Step],
    at: usize,
    next: Instant,
}

#[derive(Clone, Copy, Debug)]
pub struct Eyes {
    mood: Mood,
    run: Option<Run>,
    next_show: Instant,
    seed: u32,
    /// The finished timer already got its wave (cleared when it is no longer finished).
    cheered: bool,
    /// The show that runs was started by a mood.
    event: bool,
    /// Nothing starts while the adhan is on or a page is read; no idle show while it sleeps.
    quiet: bool,
    asleep: bool,
    contact: Contact,
}

impl Default for Eyes {
    fn default() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.subsec_nanos());
        Self::new(Instant::now(), seed)
    }
}

impl Eyes {
    /// Resting, with the first show a random gap after `now`.
    pub fn new(now: Instant, seed: u32) -> Self {
        let mut eyes = Self {
            mood: Mood::Idle,
            run: None,
            next_show: now,
            seed: seed | 1,
            cheered: false,
            event: false,
            quiet: false,
            asleep: false,
            contact: Contact::default(),
        };
        eyes.next_show = now + eyes.gap();
        eyes
    }
    #[cfg(test)]
    pub fn mood(&self) -> Mood {
        self.mood
    }
    /// The face now: the running show's step, else at rest.
    pub fn scene(&self) -> Frame {
        self.frame().unwrap_or(Frame {
            mood: self.mood,
            pose: Pose::Rest,
            alpha: 1.0,
            look: 0.0,
        })
    }
    /// A mood's own show runs.
    pub fn eventful(&self) -> bool {
        self.event && self.run.is_some()
    }
    /// The adhan or a reading page began or ended, and the creature fell asleep or woke. Quiet ends a running show.
    pub fn hush(&mut self, quiet: bool, asleep: bool, now: Instant) {
        if quiet {
            self.run = None;
        }
        if (self.quiet || self.asleep) && !(quiet || asleep) {
            self.next_show = now + self.gap();
        }
        (self.quiet, self.asleep) = (quiet, asleep);
    }
    /// xorshift32: cheap, and the shows only need to look unpredictable.
    fn roll(&mut self) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed
    }
    fn gap(&mut self) -> Duration {
        MIN_GAP + Duration::from_millis(u64::from(self.roll() % SPREAD_MS))
    }
    /// `None` at rest, between gestures.
    pub fn frame(&self) -> Option<Frame> {
        let run = self.run?;
        let (alpha, look, smile, pose, _) = run.steps[run.at];
        Some(Frame {
            mood: if smile { Mood::Happy } else { self.mood },
            pose,
            alpha,
            look,
        })
    }
    fn start(&mut self, steps: &'static [Step], now: Instant) {
        self.contact.responding = false;
        self.event = false;
        self.run = Some(Run {
            steps,
            at: 0,
            next: now + Duration::from_millis(steps[0].4),
        });
    }
    /// A new happy, surprised, busy, adhan or rain mood shows the eyes once; any other change is silent. Returns whether a show
    /// started (a repaint is needed).
    pub fn set_mood(&mut self, mood: Mood, now: Instant) -> bool {
        if mood == self.mood {
            return false;
        }
        let was = std::mem::replace(&mut self.mood, mood);
        if self.quiet {
            return false;
        }
        // The night ends without a greeting for someone who is not there.
        if was == Mood::Sleepy && mood == Mood::Idle && !self.responding() && !self.asleep {
            return self.wake(now);
        }
        let show: &'static [Step] = match mood {
            Mood::Happy | Mood::Surprised | Mood::Wince | Mood::Busy => &EVENT,
            Mood::Adhan => &ADHAN,
            Mood::Rain => &RAIN,
            _ => return false,
        };
        self.start(show, now);
        self.event = true;
        true
    }
    /// A timer just finished (`done`): once per finish, happy eyes wave once in place of the plain happy show.
    /// Another mood that outranks happy keeps its own show. True when a show started (a repaint is needed).
    pub fn cheer(&mut self, done: bool, now: Instant) -> bool {
        // A finish in a quiet time waves after it.
        let fresh = done && !self.cheered && !self.quiet;
        self.cheered = done && (fresh || self.cheered);
        if fresh && self.mood == Mood::Happy {
            self.start(&CHEER, now);
            self.event = true;
        }
        fresh && self.mood == Mood::Happy
    }
    /// A timer finished while the last finish's alert still shows: the next `cheer` waves again.
    pub fn rearm(&mut self) {
        self.cheered = false;
    }
    /// The pointer stopped by: a small squash, unless another show is on its way in or out. True when it started.
    pub fn poke(&mut self, now: Instant) -> bool {
        if !self.receptive() {
            return false;
        }
        match self.run {
            None => self.start(&HELLO, now),
            Some(run) if run.steps[run.at].0 >= 1.0 => self.start(&BUMP, now),
            _ => return false,
        }
        true
    }
    /// A quiet invitation can share the idle smile, never interrupt a greeting or urgent mood.
    pub fn dhikr(&mut self, now: Instant) {
        if self.run.is_none() && !self.asleep && self.receptive() {
            self.start(&SMILE, now);
        }
    }

    /// Plays the wake animation now, replacing any show; false in a quiet time.
    pub fn wake(&mut self, now: Instant) -> bool {
        if !self.quiet {
            self.start(&WAKE, now);
        }
        !self.quiet
    }
    /// Moves to the step now due, or starts the idle show whose deadline passed; returns whether the frame
    /// changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.frame();
        let Some(mut run) = self.run else {
            if now >= self.next_show && !self.quiet && !self.asleep {
                self.next_show = now + self.gap();
                let blink: &'static [Step] = if self.mood == Mood::Sleepy {
                    &SLOW_BLINK
                } else {
                    &BLINK
                };
                let shows = [blink, &LOOK, &SMILE];
                let pick = if self.mood == Mood::Idle
                    && !crate::motion::calm()
                    && self.roll().is_multiple_of(24)
                {
                    &companion::PEEK
                } else {
                    shows[self.roll() as usize % shows.len()]
                };
                self.start(pick, now);
            }
            return self.frame() != before;
        };
        if now >= run.next {
            run.at += 1;
            self.run = if run.at + 1 < run.steps.len() {
                run.next = now + Duration::from_millis(run.steps[run.at].4);
                Some(run)
            } else {
                None
            };
        }
        self.frame() != before
    }
    /// The next step's time while a show runs, else the next show's: the only wait the eyes ask for. `None` while
    /// quiet or asleep.
    pub fn due(&self) -> Option<Instant> {
        match self.run {
            Some(run) => Some(run.next),
            None => (!self.quiet && !self.asleep).then_some(self.next_show),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_stops_and_holds_every_show_and_sleep_only_the_idle_ones() {
        let now = Instant::now();
        let mut eyes = Eyes::new(now, 1);
        eyes.wake(now);
        eyes.hush(true, false, now);
        assert!(eyes.frame().is_none() && eyes.due().is_none());
        assert!(!eyes.set_mood(Mood::Happy, now) && !eyes.wake(now) && !eyes.poke(now));
        assert!(!eyes.cheer(true, now) && !eyes.tick(now + IDLE_AFTER));
        // A timer that ended in the quiet time waves after it.
        let later = now + IDLE_AFTER;
        eyes.hush(false, false, later);
        assert!(eyes.due().unwrap() >= later + MIN_GAP);
        assert!(eyes.cheer(true, later) && eyes.eventful());

        let mut eyes = Eyes::new(now, 1);
        eyes.hush(false, true, now);
        assert!(!eyes.tick(later) && eyes.due().is_none());
        assert!(eyes.set_mood(Mood::Surprised, now) && eyes.eventful());
    }

    #[test]
    fn the_night_ends_without_a_greeting_while_it_sleeps() {
        let now = Instant::now();
        let mut eyes = Eyes::new(now, 1);
        eyes.set_mood(Mood::Sleepy, now);
        eyes.hush(false, true, now);
        assert!(!eyes.set_mood(Mood::Idle, now) && eyes.frame().is_none());
    }

    fn facts(playing: bool, alert: bool, idle: bool, hour: u8) -> Facts {
        Facts {
            playing,
            alert,
            idle,
            hour,
            ..Facts::default()
        }
    }

    #[test]
    fn an_agent_report_outranks_alerts_but_not_the_adhan() {
        let base = facts(true, true, true, 3);
        let with = |agent| Facts {
            agent: Some(agent),
            ..base
        };
        assert_eq!(mood(with(agent::State::Working)), Mood::Busy);
        assert_eq!(mood(with(agent::State::Needs)), Mood::Surprised);
        assert_eq!(mood(with(agent::State::Done)), Mood::Happy);
        let adhan = Facts {
            adhan: true,
            ..with(agent::State::Done)
        };
        assert_eq!(mood(adhan), Mood::Adhan);
        let mut eyes = Eyes::new(Instant::now(), 7);
        assert!(
            eyes.set_mood(Mood::Busy, Instant::now()),
            "a busy mood shows once"
        );
    }

    #[test]
    fn adhan_outranks_everything_and_rain_outranks_music_and_sleep() {
        let base = facts(true, true, true, 3);
        assert_eq!(
            mood(Facts {
                adhan: true,
                rain: true,
                ..base
            }),
            Mood::Adhan
        );
        assert_eq!(
            mood(Facts { rain: true, ..base }),
            Mood::Surprised,
            "alerts first"
        );
        let calm = facts(true, false, true, 3);
        assert_eq!(mood(Facts { rain: true, ..calm }), Mood::Rain);
        assert_eq!(
            mood(Facts {
                adhan: true,
                ..facts(false, false, false, 14)
            }),
            Mood::Adhan
        );
        assert_eq!(
            mood(Facts {
                rain: false,
                ..calm
            }),
            Mood::Happy
        );
    }

    #[test]
    fn adhan_and_rain_show_once_with_their_own_shapes() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 9);
        assert!(eyes.set_mood(Mood::Adhan, t0));
        let (frames, end) = play(&mut eyes, t0);
        assert!(frames.iter().all(|f| f.mood == Mood::Adhan));
        // Stepped glow: opacity returns to full more than once, and the show is short.
        assert!(frames.iter().filter(|f| f.alpha == 1.0).count() >= 3);
        assert!(frames.len() <= 12 && end - t0 < Duration::from_secs(5));
        assert!(
            !eyes.set_mood(Mood::Adhan, t0),
            "the same mood shows nothing"
        );
        assert!(!eyes.set_mood(Mood::Idle, t0), "leaving it is silent");
        assert!(eyes.set_mood(Mood::Rain, t0));
        let (frames, _) = play(&mut eyes, t0);
        assert!(frames.iter().all(|f| f.mood == Mood::Rain) && frames.len() <= 6);
        let (half, droop) = (eye(Mood::Adhan, Pose::Rest), eye(Mood::Rain, Pose::Rest));
        assert!(half.top > 0.0 && half.bottom > 0.0, "half-lidded");
        assert!(
            droop.top > 0.0 && droop.dy > 0.0,
            "droopy: lid down, sitting low"
        );
    }

    #[test]
    fn events_pick_the_mood_and_alerts_outrank_music_and_sleep() {
        assert_eq!(mood(facts(false, false, false, 14)), Mood::Idle);
        assert_eq!(mood(facts(true, false, false, 14)), Mood::Happy);
        assert_eq!(mood(facts(false, true, false, 14)), Mood::Surprised);
        assert_eq!(mood(facts(true, true, true, 3)), Mood::Surprised);
        assert_eq!(
            mood(facts(true, false, true, 3)),
            Mood::Happy,
            "music keeps it awake"
        );
        assert_eq!(
            mood(facts(false, false, true, 14)),
            Mood::Sleepy,
            "long idle"
        );
        assert_eq!(mood(facts(false, false, false, 2)), Mood::Sleepy, "late");
        assert!(late(23) && late(0) && late(4) && !late(5) && !late(22));
    }

    #[test]
    fn a_finished_timer_is_happy_a_low_battery_winces_and_sleepy_blinks_slowly() {
        let done = Facts {
            alert: true,
            timer_done: true,
            ..Facts::default()
        };
        assert_eq!(mood(done), Mood::Happy);
        assert_eq!(mood(Facts { low: true, ..done }), Mood::Wince);
        assert_eq!(
            mood(Facts {
                alert: true,
                ..Facts::default()
            }),
            Mood::Surprised
        );
        let wince = eye(Mood::Wince, Pose::Rest);
        assert!(wince.h < eye(Mood::Idle, Pose::Rest).h && wince.top == 0.0 && wince.bottom == 0.0);
    }

    #[test]
    fn poses_squash_wide_and_flat_and_stretch_tall() {
        let rest = eye(Mood::Idle, Pose::Rest);
        assert_eq!((rest.w, rest.h), BASE);
        let squash = eye(Mood::Idle, Pose::Squash);
        assert!(squash.w > rest.w && squash.h < rest.h / 5.0);
        let stretch = eye(Mood::Idle, Pose::Stretch);
        assert!(stretch.w < rest.w && stretch.h > rest.h);
        assert!(eye(Mood::Surprised, Pose::Rest).h > rest.h);
        assert!(eye(Mood::Sleepy, Pose::Rest).top > 0.0);
    }

    #[test]
    fn stopping_by_squashes_only_shown_eyes() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 11);
        assert!(eyes.poke(t0), "hidden eyes pop in");
        assert_eq!(eyes.frame().unwrap().pose, Pose::Bump);
        eyes.run = None;
        eyes.start(&WAKE, t0);
        assert!(!eyes.poke(t0), "mid fade-in does not react");
        eyes.tick(eyes.due().unwrap());
        assert!(eyes.poke(t0));
        assert_eq!(eyes.frame().unwrap().pose, Pose::Bump);
    }

    /// Runs the show now under way to its end; returns the frames painted and the time it ended.
    fn play(eyes: &mut Eyes, mut now: Instant) -> (Vec<Frame>, Instant) {
        let mut seen = Vec::new();
        while eyes.frame().is_some() {
            now = eyes.due().unwrap();
            if eyes.tick(now)
                && let Some(frame) = eyes.frame()
            {
                seen.push(frame);
            }
        }
        (seen, now)
    }

    #[test]
    fn dhikr_smiles_once_and_leaves_other_reactions_alone() {
        let now = Instant::now();
        let mut eyes = Eyes::new(now, 7);
        eyes.dhikr(now);
        let (frames, end) = play(&mut eyes, now);
        assert!(frames.iter().any(|f| f.mood == Mood::Happy));
        assert!(frames.iter().all(|f| f.mood != Mood::Surprised));
        assert!(eyes.frame().is_none());
        eyes.wake(end);
        let wake = eyes.frame();
        eyes.dhikr(end);
        assert_eq!(eyes.frame(), wake);
        eyes.set_mood(Mood::Busy, end);
        let (_, end) = play(&mut eyes, end);
        eyes.dhikr(end);
        assert!(eyes.frame().is_none());
    }

    #[test]
    fn at_rest_nothing_is_drawn_and_the_only_wait_is_the_next_show() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 7);
        assert!(eyes.frame().is_none());
        let due = eyes.due().unwrap();
        assert!(due >= t0 + MIN_GAP && due < t0 + MIN_GAP + Duration::from_millis(60_000));
        // Time before the deadline, the same mood and a quiet mood start nothing.
        assert!(!eyes.tick(due - Duration::from_millis(1)));
        assert!(!eyes.set_mood(Mood::Idle, t0));
        assert!(!eyes.set_mood(Mood::Sleepy, t0), "sleep is silent");
        assert!(eyes.frame().is_none() && eyes.mood() == Mood::Sleepy);
    }

    #[test]
    fn every_idle_show_fades_in_does_its_trick_fades_out_and_reschedules() {
        let t0 = Instant::now();
        let mut kinds = std::collections::HashSet::new();
        for seed in 1..40 {
            let mut eyes = Eyes::new(t0, seed);
            let mut now = eyes.due().unwrap();
            for _ in 0..3 {
                assert!(eyes.tick(now), "the show's first frame is painted");
                let first = eyes.frame().unwrap();
                assert!(first.alpha > 0.0 && first.alpha < 1.0, "fades in");
                let (frames, end) = play(&mut eyes, now);
                assert!(frames.iter().any(|f| f.alpha == 1.0));
                assert!(frames.len() <= 12, "a handful of paints: {}", frames.len());
                assert!(end - now < Duration::from_secs(3), "short");
                assert!(frames.iter().all(|f| f.look.abs() <= 4.0));
                kinds.insert((
                    frames.iter().any(|f| f.look != 0.0),
                    frames.iter().any(|f| f.mood == Mood::Happy),
                ));
                assert!(eyes.frame().is_none(), "back to the time");
                assert!(eyes.due().unwrap() >= end + MIN_GAP - Duration::from_secs(3));
                now = eyes.due().unwrap();
            }
        }
        assert!(
            kinds.len() >= 3,
            "blink, look and smile all occur: {kinds:?}"
        );
    }

    #[test]
    fn happy_and_surprised_show_once_and_other_moods_stay_hidden() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 3);
        assert!(eyes.set_mood(Mood::Happy, t0));
        assert_eq!(eyes.frame().unwrap().mood, Mood::Happy);
        let (frames, _) = play(&mut eyes, t0);
        assert!(frames.iter().any(|f| f.pose == Pose::Stretch));
        assert!(eyes.frame().is_none());
        assert!(
            !eyes.set_mood(Mood::Happy, t0),
            "the same mood shows nothing"
        );
        assert!(eyes.set_mood(Mood::Surprised, t0));
        assert!(!eyes.set_mood(Mood::Idle, t0));
    }

    #[test]
    fn a_finished_timer_waves_once_and_only_while_happy() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 3);
        assert!(
            !eyes.cheer(true, t0),
            "a mood that is not happy keeps its show"
        );
        assert!(!eyes.cheer(false, t0));
        assert!(eyes.set_mood(Mood::Happy, t0));
        assert!(eyes.cheer(true, t0), "happy and fresh waves");
        let (frames, _) = play(&mut eyes, t0);
        assert_eq!(
            frames.iter().filter(|f| f.pose == Pose::Wave).count(),
            1,
            "one hop, no loop"
        );
        assert!(frames.iter().all(|f| f.mood == Mood::Happy));
        assert!(!eyes.cheer(true, t0), "the same finish waves once");
        assert!(!eyes.cheer(false, t0));
        assert!(eyes.cheer(true, t0), "the next finish waves again");
        // A second finish inside the first one's alert never sees `done` drop: the host re-arms it.
        assert!(!eyes.cheer(true, t0));
        eyes.rearm();
        assert!(eyes.cheer(true, t0), "an overlapping finish waves too");
    }

    #[test]
    fn waking_plays_open_smile_fade_and_waking_from_sleepy_wakes() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 5);
        assert!(eyes.wake(t0));
        let (frames, end) = play(&mut eyes, t0);
        assert!(frames.iter().any(|f| f.pose == Pose::Stretch));
        assert!(frames.iter().any(|f| f.mood == Mood::Happy), "smiles");
        assert!(end - t0 < Duration::from_secs(3) && eyes.frame().is_none());
        // Falling asleep is silent; coming back to idle wakes; the idle gap is not touched.
        let gap = eyes.due();
        assert!(!eyes.set_mood(Mood::Sleepy, t0));
        assert!(eyes.set_mood(Mood::Idle, t0));
        assert!(eyes.frame().is_some());
        play(&mut eyes, t0);
        assert_eq!(eyes.due(), gap);
    }
}
