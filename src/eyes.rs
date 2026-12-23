//! The mascot's moods and shows: timed gestures over a resting face, with no idle paint loop. Its body is `companion.rs`.

use crate::agent;
mod companion;
use companion::Contact;
pub use companion::Memory;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    /// Nothing to add: two round dots that follow the pointer.
    #[default]
    Idle,
    /// Done: an agent or a timer. Glad arcs.
    Happy,
    /// An agent asks something. Tall eyes.
    Needs,
    /// Time to pray: lowered arcs, still.
    Adhan,
    /// A coding agent works or a timer runs: one dot above the other, reading along.
    Busy,
    /// The battery is low or it is nearly dawn: heavy lids.
    Low,
    /// A song plays: glad arcs that open when the pointer comes near.
    Song,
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
    /// The right eye hops, and the body with it.
    Wave,
    /// The right eye is a dash.
    Wink,
    /// Both look up.
    Up,
}

/// A visit after this long is a return.
pub const IDLE_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    /// A timer or Pomodoro round just finished.
    pub done: bool,
    /// A low or critical battery notice shows.
    pub low: bool,
    /// It is time to pray.
    pub adhan: bool,
    /// What the coding agents last reported (`agent::Agents::state`).
    pub agent: Option<agent::State>,
    /// A countdown or a focus round runs.
    pub focus: bool,
    /// A song plays.
    pub song: bool,
    /// The last hour before Fajr.
    pub dawn: bool,
}

/// Late means 23:00 to 04:59.
pub fn late(hour: u8) -> bool {
    !(5..23).contains(&hour)
}

/// The mood the facts call for, the first that holds: time to pray, the agents, a low battery, something finished, a
/// timer, a song, nearly dawn.
pub fn mood(facts: Facts) -> Mood {
    if facts.adhan {
        return Mood::Adhan;
    }
    match facts.agent {
        Some(agent::State::Working) => Mood::Busy,
        Some(agent::State::Needs) => Mood::Needs,
        Some(agent::State::Done) => Mood::Happy,
        None if facts.low => Mood::Low,
        None if facts.done => Mood::Happy,
        None if facts.focus => Mood::Busy,
        None if facts.song => Mood::Song,
        None if facts.dawn => Mood::Low,
        None => Mood::Idle,
    }
}

/// Two open eyes in DIPs: their size, how far under the face's middle, the share of their height a flat lid cuts off
/// from above, and how much lower the left one is than the middle (the right one is as much higher).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub top: f32,
    pub tilt: f32,
}

/// The mood's shape (`design/two-dots`, "Nuqta") with the pose's factors on top: wide and flat at the squash, tall and
/// thin at the stretch. Glad, praying and sleeping eyes are closed, which the body draws.
pub fn eye(mood: Mood, pose: Pose) -> Eye {
    let (w, h, dy, top, tilt) = match mood {
        Mood::Idle | Mood::Happy | Mood::Song | Mood::Adhan => (6.0, 6.0, 0.0, 0.0, 0.0),
        Mood::Needs => (6.4, 11.4, -0.4, 0.0, 0.0),
        Mood::Busy => (6.0, 6.0, 0.0, 0.0, 2.2),
        Mood::Low => (6.4, 6.4, -0.2, 0.47, 0.0),
    };
    // Pose factors: width, height, dy, extra top lid and tilt.
    let (px, py, pdy, ptop, ptilt) = match pose {
        Pose::Rest | Pose::Wink => (1.0, 1.0, 0.0, 0.0, 0.0),
        Pose::Squash => (1.1, 0.12, 0.0, 0.0, 0.0),
        Pose::Stretch => (0.86, 1.14, 0.0, 0.0, 0.0),
        Pose::Bump => (1.28, 0.82, 1.0, 0.0, 0.0),
        Pose::Doze => (1.15, 0.5, 1.6, 0.2, 0.0),
        Pose::Wave => (1.0, 1.0, -1.0, 0.0, 1.0),
        Pose::Up => (1.0, 1.0, -2.4, 0.0, 0.0),
    };
    Eye {
        w: w * px,
        h: h * py,
        dy: dy + pdy,
        top: top + ptop,
        tilt: tilt + ptilt,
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
const WK: Pose = Pose::Wink;
const UP: Pose = Pose::Up;
// The last step of every show is the resting one: it ends the show.
/// You did something nice.
const WINK: [Step; 5] = [
    (1.0, 0.0, false, R, 120),
    (1.0, 0.0, false, WK, 420),
    (1.0, 0.0, false, ST, 70),
    (1.0, 0.0, false, R, 200),
    (0.0, 0.0, false, R, 0),
];
/// A prayer is close: it looks up once.
const GLANCE: [Step; 3] = [
    (1.0, 0.0, false, UP, 1200),
    (1.0, 0.0, false, R, 200),
    (0.0, 0.0, false, R, 0),
];
/// A quiet invitation.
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

/// Waking up (start-up, resume): the eyes open from a squash, stretch, smile and wave once.
const WAKE: [Step; 9] = [
    (0.4, 0.0, false, SQ, 80),
    (1.0, 0.0, false, SQ, 120),
    (1.0, 0.0, false, ST, 120),
    (1.0, 0.0, false, R, 250),
    (1.0, 0.0, true, WV, 140),
    (1.0, 0.0, true, R, 440),
    (0.6, 0.0, true, R, 60),
    (0.3, 0.0, true, R, 60),
    (0.0, 0.0, false, R, 0),
];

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

#[derive(Clone, Copy, Debug, Default)]
pub struct Eyes {
    mood: Mood,
    run: Option<Run>,
    /// A prayer is close, and it has looked up for it.
    soon: bool,
    /// The finished timer already got its wave (cleared when it is no longer finished).
    cheered: bool,
    /// The show that runs was started by a mood.
    event: bool,
    /// Nothing starts while the adhan is on or a page is read, and no invitation while it sleeps.
    quiet: bool,
    asleep: bool,
    contact: Contact,
}

impl Eyes {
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
    pub fn hush(&mut self, quiet: bool, asleep: bool) {
        if quiet {
            self.run = None;
        }
        (self.quiet, self.asleep) = (quiet, asleep);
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
        if self.quiet || !matches!(mood, Mood::Happy | Mood::Busy | Mood::Needs) {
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

    /// Whether a prayer is close: when that begins it looks up, once.
    pub fn soon(&mut self, soon: bool, now: Instant) {
        let begins = !std::mem::replace(&mut self.soon, soon) && soon;
        if begins && self.run.is_none() && !self.quiet && !self.asleep {
            self.start(&GLANCE, now);
        }
    }
    /// You did something nice: it winks, unless something more important shows.
    pub fn wink(&mut self, now: Instant) {
        if !self.quiet && !self.eventful() {
            self.start(&WINK, now);
        }
    }

    /// Plays the wake animation now, replacing any show; false in a quiet time.
    pub fn wake(&mut self, now: Instant) -> bool {
        if !self.quiet {
            self.start(&WAKE, now);
        }
        !self.quiet
    }
    /// Moves to the step now due; returns whether the frame changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.frame();
        if let Some(run) = &mut self.run
            && now >= run.next
        {
            run.at += 1;
            if run.at + 1 < run.steps.len() {
                run.next = now + Duration::from_millis(run.steps[run.at].4);
            } else {
                self.run = None;
            }
        }
        self.frame() != before
    }
    /// The next step's time while a show runs. At rest it keeps still and waits for nothing.
    pub fn due(&self) -> Option<Instant> {
        self.run.map(|run| run.next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_stops_and_holds_every_show() {
        let now = Instant::now();
        let mut eyes = Eyes::default();
        eyes.wake(now);
        eyes.hush(true, false);
        assert!(eyes.frame().is_none() && eyes.due().is_none());
        assert!(!eyes.set_mood(Mood::Happy, now) && !eyes.wake(now) && !eyes.poke(now));
        eyes.soon(true, now);
        eyes.wink(now);
        assert!(!eyes.cheer(true, now) && eyes.frame().is_none());
        // A timer that ended in the quiet time waves after it.
        eyes.hush(false, false);
        assert!(eyes.cheer(true, now) && eyes.eventful());
        // Asleep, a mood still shows and an invitation does not.
        let mut eyes = Eyes::default();
        eyes.hush(false, true);
        eyes.dhikr(now);
        assert!(eyes.frame().is_none());
        assert!(eyes.set_mood(Mood::Needs, now) && eyes.eventful());
    }

    #[test]
    fn a_prayer_that_comes_close_gets_one_look_up_and_a_nice_thing_one_wink() {
        let now = Instant::now();
        let mut eyes = Eyes::default();
        eyes.soon(true, now);
        assert_eq!(eyes.frame().unwrap().pose, Pose::Up);
        let (_, end) = play(&mut eyes, now);
        eyes.soon(true, end);
        assert!(eyes.frame().is_none(), "never twice for the same one");
        eyes.soon(false, end);
        eyes.soon(true, end);
        assert!(eyes.frame().is_some());
        play(&mut eyes, end);
        eyes.wink(end);
        let (frames, _) = play(&mut eyes, end);
        let winks = frames.iter().filter(|f| f.pose == Pose::Wink).count();
        assert_eq!(winks, 1);
        // A question keeps its own show.
        eyes.set_mood(Mood::Needs, end);
        let before = eyes.frame();
        eyes.wink(end);
        assert_eq!(eyes.frame(), before);
    }

    #[test]
    fn a_prayer_outranks_agents_and_agents_outrank_a_low_battery_and_a_finish() {
        let all = Facts {
            done: true,
            low: true,
            adhan: true,
            agent: Some(agent::State::Working),
            focus: true,
            song: true,
            dawn: true,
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
        assert_eq!(with(None), Mood::Low, "the battery first");
        // Then each of the rest over the ones after it.
        let mut facts = Facts {
            low: false,
            adhan: false,
            agent: None,
            ..all
        };
        assert_eq!(mood(facts), Mood::Happy);
        facts.done = false;
        assert_eq!(mood(facts), Mood::Busy);
        facts.focus = false;
        assert_eq!(mood(facts), Mood::Song);
        facts.song = false;
        assert_eq!(mood(facts), Mood::Low, "nearly dawn");
        facts.dawn = false;
        assert_eq!(mood(facts), Mood::Idle);
        assert!(late(23) && late(0) && late(4) && !late(5) && !late(22));
    }

    #[test]
    fn a_prayer_a_song_and_dawn_show_nothing() {
        let t0 = Instant::now();
        let mut eyes = Eyes::default();
        for mood in [Mood::Adhan, Mood::Song, Mood::Low, Mood::Idle] {
            assert!(!eyes.set_mood(mood, t0));
        }
        assert!(eyes.frame().is_none());
    }

    #[test]
    fn poses_squash_wide_and_flat_and_stretch_tall() {
        let rest = eye(Mood::Idle, Pose::Rest);
        assert_eq!((rest.w, rest.h), (6.0, 6.0));
        let squash = eye(Mood::Idle, Pose::Squash);
        assert!(squash.w > rest.w && squash.h < rest.h / 5.0);
        let stretch = eye(Mood::Idle, Pose::Stretch);
        assert!(stretch.w < rest.w && stretch.h > rest.h);
        assert!(eye(Mood::Needs, Pose::Rest).h > rest.h);
        assert!(eye(Mood::Busy, Pose::Rest).tilt > 0.0);
        assert!(eye(Mood::Low, Pose::Rest).top > 0.0);
    }

    #[test]
    fn stopping_by_squashes_only_shown_eyes() {
        let t0 = Instant::now();
        let mut eyes = Eyes::default();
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
        let mut eyes = Eyes::default();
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
    fn at_rest_it_keeps_still_and_waits_for_nothing() {
        let now = Instant::now();
        let mut eyes = Eyes::default();
        assert!(eyes.frame().is_none() && eyes.due().is_none());
        assert!(!eyes.tick(now + IDLE_AFTER) && !eyes.set_mood(Mood::Idle, now));
    }

    #[test]
    fn happy_and_needs_you_show_once_and_other_moods_stay_hidden() {
        let t0 = Instant::now();
        let mut eyes = Eyes::default();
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
        let mut eyes = Eyes::default();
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
    fn waking_plays_open_smile_and_waves_once() {
        let t0 = Instant::now();
        let mut eyes = Eyes::default();
        assert!(eyes.wake(t0));
        let (frames, end) = play(&mut eyes, t0);
        assert!(frames.iter().any(|f| f.pose == Pose::Stretch));
        assert!(frames.iter().any(|f| f.mood == Mood::Happy), "smiles");
        assert!(end - t0 < Duration::from_secs(3) && eyes.frame().is_none());
        assert_eq!(frames.iter().filter(|f| f.pose == Pose::Wave).count(), 1);
    }
}
