//! The mascot's moods and shows: timed gestures over a resting face, with no idle paint loop. Its body is `companion.rs`.

use crate::agent;
mod companion;
use companion::Contact;
pub use companion::Memory;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    /// Done: an agent, a timer or the water goal. Closed, smiling arcs.
    Happy,
    /// It needs you: an agent asks or the battery is low. Tall eyes and a lit edge.
    Needs,
    /// A prayer reminder is active: two level bars, still.
    Adhan,
    /// A coding agent is working: narrowed, reading to one side.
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

/// A visit after this long is a return.
pub const IDLE_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    /// A timer or Pomodoro round just finished, or the water goal is met.
    pub done: bool,
    /// A low or critical battery notice shows.
    pub low: bool,
    /// A prayer reminder is active.
    pub adhan: bool,
    /// What the coding agents last reported (`agent::Agents::state`).
    pub agent: Option<agent::State>,
}

/// Late means 23:00 to 04:59.
pub fn late(hour: u8) -> bool {
    !(5..23).contains(&hour)
}

/// The mood the facts call for: a prayer reminder outranks the agents, then a low battery, then something finished.
pub fn mood(facts: Facts) -> Mood {
    if facts.adhan {
        return Mood::Adhan;
    }
    match facts.agent {
        Some(agent::State::Working) => Mood::Busy,
        Some(agent::State::Needs) => Mood::Needs,
        Some(agent::State::Done) => Mood::Happy,
        None if facts.low => Mood::Needs,
        None if facts.done => Mood::Happy,
        None => Mood::Idle,
    }
}

/// One open eye in DIPs: size, vertical offset from the face's middle, the share of its height a flat lid cuts off from
/// above, and how far it is from the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub top: f32,
    pub apart: f32,
}

/// The logo's eye.
const BASE: (f32, f32) = (5.0, 9.0);

/// The mood's shape with the pose's factors on top: wide and flat at the squash, tall and thin at the stretch. Happy and
/// prayer eyes are closed, which the body draws.
pub fn eye(mood: Mood, pose: Pose) -> Eye {
    let (sx, sy, top, apart) = match mood {
        Mood::Idle | Mood::Happy | Mood::Adhan => (1.0, 1.0, 0.0, 5.5),
        Mood::Needs => (1.0, 1.67, 0.0, 6.5),
        Mood::Busy => (1.2, 1.0, 0.39, 5.5),
    };
    // Pose factors: width, height, dy and extra top lid.
    let (px, py, dy, ptop) = match pose {
        Pose::Rest | Pose::Wave | Pose::Wink => (1.0, 1.0, 0.0, 0.0),
        Pose::Squash => (1.1, 0.12, 0.0, 0.0),
        Pose::Stretch => (0.86, 1.14, 0.0, 0.0),
        Pose::Bump => (1.28, 0.82, 1.0, 0.0),
        Pose::Doze => (1.15, 0.5, 1.6, 0.2),
    };
    Eye {
        w: BASE.0 * sx * px,
        h: BASE.1 * sy * py,
        dy,
        top: top + ptop,
        apart,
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
/// A mood event (happy, busy or needs you): fade in squashing, overshoot, hold, fade out.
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

/// Waking up (start-up, resume): the eyes open from a squash, stretch, smile and fade.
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
    /// A new happy, busy or needs-you mood shows the eyes once; any other change is silent. Returns whether a show
    /// started (a repaint is needed).
    pub fn set_mood(&mut self, mood: Mood, now: Instant) -> bool {
        if mood == self.mood {
            return false;
        }
        self.mood = mood;
        if self.quiet || matches!(mood, Mood::Idle | Mood::Adhan) {
            return false;
        }
        self.start(&EVENT, now);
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
                let shows: [&'static [Step]; 3] = [&BLINK, &LOOK, &SMILE];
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
        assert!(eyes.set_mood(Mood::Needs, now) && eyes.eventful());
    }

    #[test]
    fn a_prayer_outranks_agents_and_agents_outrank_a_low_battery_and_a_finish() {
        let all = Facts {
            done: true,
            low: true,
            adhan: true,
            agent: Some(agent::State::Working),
        };
        assert_eq!(mood(all), Mood::Adhan);
        let with = |agent| {
            mood(Facts {
                adhan: false,
                agent,
                ..all
            })
        };
        assert_eq!(with(Some(agent::State::Working)), Mood::Busy);
        assert_eq!(with(Some(agent::State::Needs)), Mood::Needs);
        assert_eq!(with(Some(agent::State::Done)), Mood::Happy);
        assert_eq!(with(None), Mood::Needs, "the battery first");
        let done = Facts {
            done: true,
            ..Facts::default()
        };
        assert_eq!(mood(done), Mood::Happy);
        assert_eq!(mood(Facts::default()), Mood::Idle);
        assert!(late(23) && late(0) && late(4) && !late(5) && !late(22));
    }

    #[test]
    fn a_prayer_reminder_and_leaving_it_show_nothing() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 9);
        assert!(!eyes.set_mood(Mood::Adhan, t0) && !eyes.set_mood(Mood::Idle, t0));
        assert!(eyes.frame().is_none());
    }

    #[test]
    fn poses_squash_wide_and_flat_and_stretch_tall() {
        let rest = eye(Mood::Idle, Pose::Rest);
        assert_eq!((rest.w, rest.h), BASE);
        let squash = eye(Mood::Idle, Pose::Squash);
        assert!(squash.w > rest.w && squash.h < rest.h / 5.0);
        let stretch = eye(Mood::Idle, Pose::Stretch);
        assert!(stretch.w < rest.w && stretch.h > rest.h);
        assert!(eye(Mood::Needs, Pose::Rest).h > rest.h);
        assert!(eye(Mood::Busy, Pose::Rest).top > 0.0);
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
        assert!(frames.iter().all(|f| f.mood != Mood::Needs));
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
        // Time before the deadline and the same mood start nothing.
        assert!(!eyes.tick(due - Duration::from_millis(1)));
        assert!(!eyes.set_mood(Mood::Idle, t0));
        assert!(eyes.frame().is_none());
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
    fn happy_and_needs_you_show_once_and_other_moods_stay_hidden() {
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
        assert!(eyes.set_mood(Mood::Needs, t0));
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
    fn waking_plays_open_smile_fade_and_keeps_the_idle_gap() {
        let t0 = Instant::now();
        let mut eyes = Eyes::new(t0, 5);
        assert!(eyes.wake(t0));
        let (frames, end) = play(&mut eyes, t0);
        assert!(frames.iter().any(|f| f.pose == Pose::Stretch));
        assert!(frames.iter().any(|f| f.mood == Mood::Happy), "smiles");
        assert!(end - t0 < Duration::from_secs(3) && eyes.frame().is_none());
        let gap = eyes.due();
        assert!(eyes.wake(t0));
        play(&mut eyes, t0);
        assert_eq!(eyes.due(), gap);
    }
}
