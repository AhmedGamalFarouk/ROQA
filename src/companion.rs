//! The mascot's body and what it does: hang from the notch, slide along it, sit on the dock, be stroked, sleep, peek,
//! be carried, fall and melt from one home into another. Pure state: the host says what is around it (`World`) and paints the
//! `Look`; moods and shows come from `eyes.rs`. Lengths are DIPs from the monitor's top-left corner.
pub mod shape;
#[cfg(test)]
mod tests;

use crate::{
    eyes::{self, Mood, Pose},
    motion::smooth,
};
use shape::{Body, Drip, Eye, Look, Outline, Point, between, length, mix};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Notch,
    Dock,
}

/// Where it was left: the monitor's device path (its short name can mean another screen after a restart), the place along
/// that monitor's dock and the place along its notch.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub monitor: String,
    pub along: f32,
    pub hang: f32,
}

// Both places are always numbers: `parse` and the homes' own arithmetic give nothing else.
impl Eq for Spot {}

impl Spot {
    /// The places nobody chose.
    pub fn new(monitor: String) -> Self {
        Self {
            monitor,
            along: 0.62,
            hang: 0.5,
        }
    }

    pub fn on(&self, place: Place) -> f32 {
        match place {
            Place::Notch => self.hang,
            Place::Dock => self.along,
        }
    }

    /// The store's `<along>,<hang>,<path>`, or the older `<along>,<path>`; `None` for a place that is not on its home
    /// or an empty path.
    pub fn parse(line: &str) -> Option<Self> {
        let (along, rest) = line.split_once(',')?;
        let old = Self::new(rest.to_owned());
        let spot = Self {
            along: along.parse().ok()?,
            ..match rest.split_once(',') {
                Some((hang, monitor)) => hang.parse().map_or(old, |hang| Self {
                    hang,
                    ..Self::new(monitor.to_owned())
                }),
                None => old,
            }
        };
        let on = |place: f32| (0.0..=1.0).contains(&place);
        (on(spot.along) && on(spot.hang) && !spot.monitor.is_empty()).then_some(spot)
    }
}

/// Where it comes out: its saved home, then the same kind on the main monitor or elsewhere, then the other kind on its own
/// monitor, on the main one or elsewhere. `monitors` starts with the main one; `None` with no home left.
pub fn home<'a>(
    place: Place,
    saved: Option<&str>,
    monitors: &[&'a str],
    open: impl Fn(Place, &str) -> bool,
) -> Option<(Place, &'a str)> {
    let own = monitors.iter().filter(|m| saved == Some(**m));
    let order = own.chain(monitors);
    let other = match place {
        Place::Notch => Place::Dock,
        Place::Dock => Place::Notch,
    };
    [place, other].into_iter().find_map(|place| {
        order
            .clone()
            .find(|monitor| open(place, monitor))
            .map(|monitor| (place, *monitor))
    })
}

/// The dock's top edge, and the stretch of it a creature can stand on (inside the rounded ends).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub left: f32,
    pub right: f32,
    pub top: f32,
}

impl Ledge {
    fn at(&self, along: f32) -> f32 {
        mix(self.left, self.right, along)
    }
    fn along(&self, x: f32) -> f32 {
        let room = self.right - self.left;
        if room > 0.0 {
            ((x - self.left) / room).clamp(0.0, 1.0)
        } else {
            0.5
        }
    }
}

/// What is around the creature now, on the monitor it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    /// The pointer, `None` while it is on another monitor or may not be read.
    pub pointer: Option<Point>,
    /// The notch as it was last painted, and whether it is on the screen.
    pub notch: Option<Outline>,
    pub notch_out: bool,
    pub dock: Option<Ledge>,
    pub dock_out: bool,
    /// The monitor's size, and the work area's top and bottom, where it peeks.
    pub size: Point,
    pub top: f32,
    pub bottom: f32,
    pub frame: eyes::Frame,
    /// A mood's own show runs.
    pub event: bool,
    /// The adhan is on or a reading page is open.
    pub quiet: bool,
    /// A notice, an agent's question or a finished timer still shows: it stays awake.
    pub waiting: bool,
    /// Reduced motion.
    pub calm: bool,
    /// A popup is open on its dock.
    pub ducked: bool,
}

/// What happened in a step, for the host to act on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The pointer stopped by.
    Visited,
    Petted,
    /// It landed on the dock, this far along it.
    Landed(f32),
    /// It fell past the bottom of the screen.
    Lost,
    /// It has melted away; the host says where it comes out (`arrive`).
    Gone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    /// The picture is not the one of the last step.
    pub changed: bool,
    /// Something still moves: step again with the next frame.
    pub again: bool,
    /// Otherwise step (with a fresh pointer) at this time.
    pub due: Option<Instant>,
    pub event: Option<Event>,
}

/// What a release did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    /// A click.
    Back,
    /// It was moved along its notch.
    Slid,
    /// It is the notch's again.
    Notch,
    Falls,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    from: Point,
    /// From the pointer to the head: it stays under the finger where it was taken.
    grip: Point,
    moved: bool,
    free: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Not on the screen yet, or melted away: only `arrive` changes that.
    Away,
    Home,
    Held(Hold),
    Falling,
    Leaving(Instant),
}

/// The eyes notice a pointer this near; one faster than `FAST` (DIPs a second) only passes.
const REACH: f32 = 149.0;
const FAST: f32 = 450.0;
const SLOW_TIME: Duration = Duration::from_millis(80);
/// Stopping by: this near for this long wakes it and gets a greeting.
const BESIDE: f32 = 60.0;
const VISIT_TIME: Duration = Duration::from_millis(250);
/// Stroking: on it for this long, or a stroke of this many DIPs.
const TOUCH: f32 = 21.0;
/// Once stroked it moves under the pointer, by less than this: it stays stroked meanwhile.
const CLING: f32 = 14.0;
const PET_TIME: Duration = Duration::from_millis(400);
const STROKE: f32 = 22.0;
/// It breathes for this long after the pointer moved near it, then it is still.
const BREATH_TIME: Duration = Duration::from_millis(1500);
/// Nobody near for this long and it sleeps.
pub const SLEEP_AFTER: Duration = Duration::from_secs(120);
/// A press that moves less is a click; a neck pulled further than `SNAP` breaks; a drop this near the notch merges.
const SLOP: f32 = 6.0;
const SNAP: f32 = 90.0;
const MERGE: f32 = 80.0;
/// The drip on the notch ends when the hand is this far away: both share one window.
const DRIP_END: f32 = 400.0;
const GRAVITY: f32 = 2300.0;
const MELT_TIME: Duration = Duration::from_millis(340);
/// Reduced motion fades instead.
const FADE_TIME: Duration = Duration::from_millis(120);
const SUBSTEP: f32 = 1.0 / 240.0;
const LONGEST: f32 = 0.05;
/// While it peeks at the bottom it stands this far below the work area.
const PEEK_LEDGE: f32 = 14.0;
/// How far a working face reads to the left, in units of the gaze.
const ASIDE: f32 = -0.6;

#[derive(Clone, Copy, Debug)]
struct Spring {
    v: f32,
    to: f32,
    d: f32,
    f: f32,
    z: f32,
}

impl Spring {
    fn new(v: f32, f: f32, z: f32) -> Self {
        Self {
            v,
            to: v,
            d: 0.0,
            f,
            z,
        }
    }
    fn set(&mut self, v: f32) {
        (self.v, self.to, self.d) = (v, v, 0.0);
    }
    fn tune(&mut self, f: f32, z: f32) {
        (self.f, self.z) = (f, z);
    }
    /// One substep; true while it still moves. Reduced motion goes straight to the target.
    fn run(&mut self, dt: f32, calm: bool) -> bool {
        if !calm {
            self.d += (self.f * self.f * (self.to - self.v) - 2.0 * self.z * self.f * self.d) * dt;
            self.v += self.d * dt;
            if (self.to - self.v).abs() > 0.03 || self.d.abs() > 0.8 {
                return true;
            }
        }
        (self.v, self.d) = (self.to, 0.0);
        false
    }
}

/// Eases `v` towards `to` (an infinite rate jumps); true while it still moves.
fn glide(v: &mut f32, to: f32, rate: f32, dt: f32) -> bool {
    if rate.is_finite() {
        *v += (to - *v) * (1.0 - (-rate * dt).exp());
        if (to - *v).abs() > 0.006 {
            return true;
        }
    }
    *v = to;
    false
}

/// Where the creature hangs: the root under the notch, and the head at rest and asleep.
#[derive(Clone, Copy)]
struct Hang {
    root: Point,
    head: Point,
    asleep: Point,
}

#[derive(Clone, Copy, Debug)]
pub struct Companion {
    place: Place,
    phase: Phase,
    /// How far along its home it is, 0 to 1.
    along: f32,
    x: Spring,
    y: Spring,
    h: Spring,
    lean: Spring,
    sink: Spring,
    /// The line it stands on, and how far the notch has given way to the screen's edge.
    floor: Spring,
    tuck: Spring,
    drip: Spring,
    drip_way: Point,
    tail: f32,
    tail_way: Point,
    fall: f32,
    gaze: Point,
    lid: f32,
    bend: f32,
    /// It slept or was quiet, and its eyes are not open again yet.
    drowsy: bool,
    wide: f32,
    happy: f32,
    lit: f32,
    hands: f32,
    grow: f32,
    fade: f32,
    sway: f32,
    /// The sway's clock: it runs with the frames.
    time: f32,
    pose: Pose,
    /// Freshly arrived: the next step puts it at its new home.
    fresh: bool,
    /// Its home is off the screen: it looks out from the edge.
    peeks: bool,
    /// The notch it hung from in the last step.
    ridden: Option<Outline>,
    last: Option<Instant>,
    resting: bool,
    seen: Option<(Point, Instant)>,
    speed: f32,
    stirred: Option<Instant>,
    slow: Option<Instant>,
    beside: Option<Instant>,
    visiting: bool,
    touched: Option<Instant>,
    stroke: f32,
    petted: bool,
    attention: Instant,
    asleep: bool,
    startled: Option<Instant>,
    hello: Option<Instant>,
    look: Option<Look>,
}

impl Companion {
    /// Away until `arrive`.
    pub fn new(now: Instant) -> Self {
        Self {
            place: Place::Notch,
            phase: Phase::Away,
            along: 0.5,
            x: Spring::new(0.0, 13.0, 0.42),
            y: Spring::new(0.0, 13.0, 0.42),
            h: Spring::new(24.0, 15.0, 0.36),
            lean: Spring::new(4.5, 12.0, 0.5),
            sink: Spring::new(0.0, 15.0, 0.62),
            floor: Spring::new(0.0, 16.0, 0.9),
            tuck: Spring::new(0.0, 16.0, 0.9),
            drip: Spring::new(0.0, 20.0, 0.35),
            drip_way: (0.0, 1.0),
            tail: 0.0,
            tail_way: (0.0, -1.0),
            fall: 0.0,
            gaze: (0.0, 0.0),
            lid: 0.1,
            bend: 0.0,
            drowsy: false,
            wide: 0.0,
            happy: 0.0,
            lit: 0.0,
            hands: 0.0,
            grow: 1.0,
            fade: 1.0,
            sway: 0.0,
            time: 0.0,
            pose: Pose::Rest,
            fresh: false,
            peeks: false,
            ridden: None,
            last: None,
            resting: true,
            seen: None,
            speed: f32::MAX,
            stirred: None,
            slow: None,
            beside: None,
            visiting: false,
            touched: None,
            stroke: 0.0,
            petted: false,
            attention: now,
            asleep: false,
            startled: None,
            hello: None,
            look: None,
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }
    pub fn along(&self) -> f32 {
        self.along
    }
    pub fn away(&self) -> bool {
        self.phase == Phase::Away
    }
    pub fn held(&self) -> bool {
        matches!(self.phase, Phase::Held(_))
    }
    /// In the hand with nothing holding it to its home, or falling: the notch and the dock come out for it.
    pub fn loose(&self) -> bool {
        matches!(
            self.phase,
            Phase::Falling | Phase::Held(Hold { free: true, .. })
        )
    }
    /// At home and not melting away: the host may move it.
    pub fn settled(&self) -> bool {
        self.phase == Phase::Home
    }
    pub fn asleep(&self) -> bool {
        self.asleep
    }
    pub fn peeks(&self) -> bool {
        self.peeks && self.phase == Phase::Home
    }
    pub fn look(&self) -> Option<&Look> {
        self.look.as_ref()
    }

    /// Comes out of `place`, this far `along` it.
    pub fn arrive(&mut self, place: Place, along: f32, now: Instant) {
        (self.place, self.along) = (place, along.clamp(0.0, 1.0));
        self.phase = Phase::Home;
        self.fresh = true;
        self.rouse(now);
    }

    /// Melts into the home it is on; `Event::Gone` follows. Nothing happens in the hand or while it falls.
    pub fn leave(&mut self, now: Instant, calm: bool) {
        if self.phase == Phase::Home {
            self.phase = Phase::Leaving(now + if calm { FADE_TIME } else { MELT_TIME });
        }
    }

    /// Something happened that it should be awake for.
    pub fn rouse(&mut self, now: Instant) {
        self.attention = now;
        self.asleep = false;
    }

    /// Off the screen at once, a hold included: the mascot was switched off, or its window failed.
    pub fn vanish(&mut self) {
        self.phase = Phase::Away;
        self.look = None;
        self.seen = None;
        self.resting = true;
    }

    /// The same creature seen from another monitor: `map` turns a point of the old one into one of the new one, and
    /// `ratio` is the old scale over the new.
    pub fn rebase(&mut self, map: impl Fn(Point) -> Point, ratio: f32) {
        let (at, to) = (map((self.x.v, self.y.v)), map((self.x.to, self.y.to)));
        (self.x.v, self.y.v, self.x.to, self.y.to) = (at.0, at.1, to.0, to.1);
        self.x.d *= ratio;
        self.y.d *= ratio;
        self.seen = self.seen.map(|(p, when)| (map(p), when));
        if let Phase::Held(hold) = &mut self.phase {
            hold.from = map(hold.from);
        }
        self.drip.set(0.0);
        self.ridden = None;
    }

    /// The left button went down at `p`; true when that is on the creature, which is then held.
    pub fn press(&mut self, p: Point, now: Instant) -> bool {
        let on = self.settled()
            && !self.peeks
            && self.look.is_some_and(|look| {
                length(between(look.head, p)) <= 24.0 || look.distance(p) < 0.0
            });
        if let Some(look) = self.look.filter(|_| on) {
            self.phase = Phase::Held(Hold {
                from: p,
                grip: between(p, look.head),
                moved: false,
                free: false,
            });
            self.rouse(now);
        }
        on
    }

    /// The hold is over, by a release or because the capture is gone; the host calls it once for each hold.
    pub fn release(&mut self, now: Instant, world: &World) -> Drop {
        let Phase::Held(hold) = self.phase else {
            return Drop::Back;
        };
        self.phase = Phase::Home;
        self.attention = now;
        if hold.moved && !hold.free && self.place == Place::Notch {
            return Drop::Slid;
        }
        if !hold.free {
            // A click: wide eyes for a moment.
            self.startled = Some(now + Duration::from_millis(450));
            return Drop::Back;
        }
        if let Some(notch) = world.notch.filter(|_| world.notch_out) {
            // Where the hand already was, or where it is: after a quick throw it is still on its way there.
            let near = [(self.x.to, self.y.to), (self.x.v, self.y.v)]
                .into_iter()
                .find(|&at| length(between(self.nearest(&notch, at.0, world), at)) < MERGE);
            let on = world.pointer.filter(|&p| notch.distance(p) < 6.0);
            if let Some((x, _)) = near.or(on) {
                self.place = Place::Notch;
                self.along = notch.along(x);
                self.ridden = None;
                self.drip.set(0.0);
                self.tuck.set(0.0);
                self.grow = 1.0;
                // Dropped on an open notch, far from its edge: it comes out of that.
                self.fresh = near.is_none();
                return Drop::Notch;
            }
        }
        self.phase = Phase::Falling;
        self.fall = self.y.d.clamp(-500.0, 900.0);
        Drop::Falls
    }

    /// One look at the world: moves everything by the time since the last step.
    pub fn step(&mut self, now: Instant, world: &World) -> Step {
        let since = self.last.map_or(Duration::ZERO, |last| now - last);
        self.last = Some(now);
        if self.phase == Phase::Away {
            return Step::default();
        }
        if std::mem::take(&mut self.fresh) {
            self.settle(world, now);
        }
        // The clock starts with the first frame after a rest.
        let dt = if self.resting {
            0.0
        } else {
            since.as_secs_f32().min(LONGEST)
        };
        let mut event = None;
        let mut due = self.feel(now, since, world, &mut event);
        for end in [&mut self.startled, &mut self.hello] {
            *end = end.filter(|end| now < *end);
            due = due.into_iter().chain(*end).min();
        }
        self.pull(now, world);
        let parts = (dt / SUBSTEP).ceil().max(1.0);
        let mut again = false;
        for _ in 0..parts as u32 {
            again = self.advance(dt / parts, now, world, &mut event);
        }
        if let Phase::Leaving(until) = self.phase {
            again = true;
            if now >= until {
                self.vanish();
                (again, due, event) = (false, None, Some(Event::Gone));
            }
        }
        self.resting = !again;
        let look = (self.phase != Phase::Away).then(|| self.draw(world));
        let changed = look != self.look;
        self.look = look;
        Step {
            changed,
            again,
            due,
            event,
        }
    }

    /// Puts a fresh arrival into its home, ready to come out.
    fn settle(&mut self, world: &World, now: Instant) {
        self.peeks = !self.out(world);
        self.tuck.set(f32::from(self.peeks));
        self.floor.set(self.ledge(world));
        if let Some(notch) = world.notch {
            let (x, y) = self.hang(&notch, world).root;
            self.x.set(x);
            self.y.set(y);
        }
        self.h.set(12.0);
        self.sink.set(50.0);
        self.lean.set(4.5);
        self.drip.set(0.0);
        self.tail = 0.0;
        self.grow = 0.3;
        self.lid = 0.1;
        self.fade = 0.0;
        self.ridden = None;
        self.seen = None;
        self.visiting = false;
        self.resting = false;
        self.hello = Some(now + Duration::from_millis(1500));
    }

    /// Its home is on the screen.
    fn out(&self, world: &World) -> bool {
        match self.place {
            Place::Notch => world.notch_out,
            Place::Dock => world.dock_out,
        }
    }

    /// The line it stands on: the dock's top edge, no lower than its peeking height.
    fn ledge(&self, world: &World) -> f32 {
        let low = world.bottom + PEEK_LEDGE;
        match world.dock {
            Some(dock) if world.dock_out => dock.top.min(low),
            _ => low,
        }
    }

    fn hang(&self, notch: &Outline, world: &World) -> Hang {
        let t = self.tuck.v.clamp(0.0, 1.0);
        let at = notch.at(self.along);
        // On a whole DIP the shell's straight edges are crisp; in the hand it follows without steps.
        let x = if self.held() { at } else { at.round() };
        // Tucked, everything gathers under the screen's edge at `edge` below it.
        let y = |below: f32, edge: f32| (x, mix(notch.bottom + below, world.top + edge, t));
        Hang {
            root: y(-7.0, -9.0),
            head: y(14.0, 6.0),
            asleep: y(3.0, 2.0),
        }
    }

    /// Where it would hang from `notch` for a hand at `x`.
    fn nearest(&self, notch: &Outline, x: f32, world: &World) -> Point {
        let (_, y) = self.hang(notch, world).head;
        (notch.at(notch.along(x)), y)
    }

    /// Nothing about it moves: the adhan, a reading page or a prayer reminder. Not in the hand.
    fn hushed(&self, world: &World) -> bool {
        let quiet = world.quiet || world.frame.mood == Mood::Adhan;
        quiet && !self.held() && self.phase != Phase::Falling
    }

    fn foot(&self, world: &World) -> f32 {
        world
            .dock
            .map_or(world.size.0 / 2.0, |dock| dock.at(self.along))
    }

    fn sitting(&self) -> bool {
        self.place == Place::Dock && !self.loose()
    }

    fn head(&self, world: &World) -> Point {
        if self.sitting() {
            (
                self.foot(world) + self.lean.v,
                self.floor.v - self.h.v + self.sink.v,
            )
        } else {
            (self.x.v, self.y.v)
        }
    }

    /// Reads the pointer: its distance to the head and how far it moved since the last read.
    fn sense(&mut self, now: Instant, world: &World) -> (f32, f32) {
        let Some(p) = world.pointer.filter(|_| self.held() || !world.quiet) else {
            (self.seen, self.speed) = (None, f32::MAX);
            return (f32::MAX, 0.0);
        };
        let mut moved = 0.0;
        match self.seen {
            // Two reads for one frame: keep the older one to measure from.
            Some((_, when)) if now - when < Duration::from_millis(8) => {}
            Some((was, when)) => {
                moved = length(between(was, p));
                self.speed = moved / (now - when).as_secs_f32();
                self.seen = Some((p, now));
            }
            None => (self.seen, self.speed) = (Some((p, now)), f32::MAX),
        }
        (length(between(self.head(world), p)), moved)
    }

    /// How near and how fast the pointer is, stopping by, stroking, and sleep. Returns the next time that matters.
    fn feel(
        &mut self,
        now: Instant,
        since: Duration,
        world: &World,
        event: &mut Option<Event>,
    ) -> Option<Instant> {
        let (mut far, moved) = self.sense(now, world);
        let home = self.settled();
        if !home {
            far = f32::MAX;
        }
        let mut due: Option<Instant> = None;
        let mut passed = |at: Instant| {
            if at > now {
                due = Some(due.map_or(at, |due| due.min(at)));
            }
            now >= at
        };

        let near = far < REACH;
        if near && self.speed < FAST {
            passed(*self.slow.get_or_insert(now) + SLOW_TIME);
        } else {
            self.slow = None;
            if near {
                // It may stop right there without another word from the mouse.
                passed(now + SLOW_TIME);
            }
        }
        if self.slow.is_some() && !self.asleep && moved > 0.4 {
            self.stirred = Some(now);
        }

        self.visiting &= far < BESIDE * 1.5;
        if far < BESIDE {
            let beside = *self.beside.get_or_insert(now);
            if !self.visiting && passed(beside + VISIT_TIME) {
                self.visiting = true;
                self.rouse(now);
                *event = Some(Event::Visited);
            }
        } else {
            self.beside = None;
        }

        if far < TOUCH + if self.petted { CLING } else { 0.0 } {
            let touched = *self.touched.get_or_insert(now);
            self.stroke = (self.stroke - 60.0 * since.as_secs_f32()).max(0.0) + moved;
            let rested = passed(touched + PET_TIME);
            if !self.petted && !self.asleep && (rested || self.stroke > STROKE) {
                self.petted = true;
                *event = Some(Event::Petted);
            }
        } else {
            (self.touched, self.stroke, self.petted) = (None, 0.0, false);
        }

        let busy = world.event || world.waiting || world.quiet || !home;
        if busy || near && !self.asleep {
            self.rouse(now);
        }
        if !self.asleep && !busy && passed(self.attention + SLEEP_AFTER) {
            self.asleep = true;
        }
        due
    }

    /// How much the pointer draws the body, 0 to 1: it must be near and slow, with nothing more important going on.
    fn drawn(&self, now: Instant, world: &World) -> f32 {
        let slow = self.slow.is_some_and(|slow| now >= slow + SLOW_TIME);
        let still = world.event || world.calm || self.asleep || self.peeks || self.hushed(world);
        match self.seen {
            Some((p, _)) if slow && !still => {
                smooth(1.0 - (length(between(self.head(world), p)) - 14.0) / 135.0)
            }
            _ => 0.0,
        }
    }

    /// Sets every spring's target from the state.
    fn pull(&mut self, now: Instant, world: &World) {
        let home = self.settled();
        let peeks = !self.out(world);
        if home && std::mem::replace(&mut self.peeks, peeks) != peeks {
            // Reduced motion fades into the new place.
            self.fade = 0.0;
        }
        let quiet = self.hushed(world);
        let plain = !(self.asleep || quiet || self.petted || peeks);
        let pointer = self.seen.map(|(p, _)| p).filter(|_| home);
        let near = self.drawn(now, world);
        let sway = |rate: f32| (self.time * rate).sin() * self.sway;

        self.tuck.to = f32::from(self.place == Place::Notch && peeks);
        self.floor.to = self.ledge(world);
        if self.place == Place::Dock && !peeks {
            // The dock moves by its own tween: ride it.
            self.floor.set(self.floor.to);
        }

        let hang = world.notch.map(|notch| (notch, self.hang(&notch, world)));
        if let Some((notch, hang)) = hang.filter(|_| self.place == Place::Notch && !self.loose()) {
            // It rides the edge, a little behind it.
            if let Some(was) = self.ridden.replace(notch).filter(|was| *was != notch) {
                let (dx, dy) = between(self.hang(&was, world).head, hang.head);
                self.x.v += dx * 0.7;
                self.y.v += dy * 0.7;
            }
            let (mut x, mut y) = hang.head;
            if !home {
                (x, y) = hang.root;
            } else if self.asleep || quiet && peeks {
                (x, y) = hang.asleep;
            } else if let Some(p) = pointer.filter(|_| !peeks) {
                let way = between(hang.head, p);
                let far = length(way).max(1.0);
                let pull = if self.petted && !world.calm {
                    far * 0.3
                } else {
                    (24.0 * near).min((far - 13.0).max(0.0))
                };
                x += way.0 / far * pull + sway(0.9) * 1.5;
                y = (y + way.1 / far * pull + sway(1.35)).max(hang.root.1 + 13.0);
            }
            (self.x.to, self.y.to) = (x, y);
            let (f, z) = match (self.asleep, self.petted) {
                (true, _) => (6.0, 1.0),
                (_, true) => (13.0, 0.8),
                _ => (13.0, 0.42),
            };
            self.x.tune(f, z);
            self.y.tune(f, z);
        }

        let side = pointer.map_or(0.0, |p| p.0 - self.head(world).0);
        let above = pointer.is_some_and(|p| p.1 < self.floor.v - self.h.v);
        self.lean.to = if self.asleep {
            5.0
        } else if self.petted && !peeks && !world.calm {
            (side * 0.4).clamp(-6.0, 6.0)
        } else if near > 0.05 {
            (side / 40.0).clamp(-1.0, 1.0) * 12.0 * near
        } else {
            4.5 + sway(0.8) * 1.2
        };
        self.h.to = match (peeks, self.asleep || quiet) {
            // Only the eyes tell anything while it peeks.
            (true, true) => 20.0,
            (true, false) => 24.0,
            (false, _) if self.asleep => 13.0,
            (false, _) if self.petted => 16.0,
            _ => 24.0 + if above { 6.0 * near } else { 0.0 } + sway(1.5) * 0.7,
        };
        let (f, z) = if self.asleep {
            (6.0, 1.0)
        } else {
            (15.0, 0.36)
        };
        self.h.tune(f, z);
        self.sink.to = if matches!(self.phase, Phase::Leaving(_)) {
            52.0
        } else if world.ducked && !peeks {
            // Eight DIPs of head stay above the dock under an open popup.
            self.h.to + 11.5 - 8.0
        } else {
            0.0
        };

        // A wave: it hops, with its hands up on the dock.
        let waved = std::mem::replace(&mut self.pose, world.frame.pose) != Pose::Wave
            && world.frame.pose == Pose::Wave;
        if waved && plain && home && !world.calm {
            self.y.d += 90.0;
            self.sink.d -= 190.0;
            self.hello = self.hello.max(Some(now + Duration::from_millis(900)));
        }
        if let Phase::Held(hold) = self.phase {
            self.carry(hold, now, world);
        }
    }

    /// In the hand: it slides along the notch, the neck stretches and snaps, then it hangs from the pointer.
    fn carry(&mut self, mut hold: Hold, now: Instant, world: &World) {
        let Some(p) = world.pointer else { return };
        hold.moved |= length(between(hold.from, p)) >= SLOP;
        let to = (p.0 + hold.grip.0, p.1 + hold.grip.1);
        let notch = world.notch.filter(|_| world.notch_out);
        if !hold.free
            && let Some(notch) = notch.filter(|_| self.place == Place::Notch)
        {
            if hold.moved {
                self.along = notch.along(to.0);
            }
            let hang = self.hang(&notch, world);
            (self.x.to, self.y.to) = hang.head;
            if hold.moved {
                self.x.tune(26.0, 0.62);
                self.y.tune(26.0, 0.62);
                // Along the edge the root follows the hand; the rest of the way pulls on the neck.
                let way = (to.0 - hang.head.0, (to.1 - hang.head.1).max(0.0));
                let far = length(way);
                let give = far.min(12.0 + (far - 12.0) * 0.62) / far.max(1.0);
                self.x.to += way.0 * give;
                self.y.to += way.1 * give;
                if far > SNAP {
                    hold.free = true;
                    self.startled = Some(now + Duration::from_millis(550));
                    if !world.calm {
                        let way = between(hang.root, to);
                        let far = length(way).max(1.0);
                        self.drip_way = (way.0 / far, way.1 / far);
                        (self.drip.v, self.drip.d) = (30.0, 0.0);
                        self.tail = 24.0;
                        self.tail_way = (-self.drip_way.0, -self.drip_way.1);
                    }
                }
            }
        } else if hold.moved && !hold.free {
            // Off the dock, or off a notch that went away, it lifts at once.
            self.x.tune(26.0, 0.62);
            self.y.tune(26.0, 0.62);
            if self.place == Place::Dock {
                let (x, y) = self.head(world);
                self.x.set(x);
                self.y.set(y);
            }
            self.tail = 0.0;
            hold.free = true;
        }
        self.drip.to = 0.0;
        if hold.free {
            (self.x.to, self.y.to) = to;
            if let Some(notch) = notch.filter(|_| !world.calm) {
                let head = (self.x.v, self.y.v);
                // Anywhere along the edge a neck reaches out for it, once the broken one has pulled back.
                let healed = self.startled.is_none_or(|end| now >= end);
                if healed {
                    self.along = notch.along(head.0);
                }
                let hang = self.hang(&notch, world);
                let way = between(hang.root, head);
                let far = length(way).max(1.0);
                let gap = length(between(hang.head, head));
                if gap < MERGE && healed {
                    self.drip_way = (way.0 / far, way.1 / far);
                    self.drip.to = (1.0 - gap / MERGE) * 34.0;
                }
                if far > DRIP_END {
                    self.drip.set(0.0);
                }
            }
        }
        self.phase = Phase::Held(hold);
    }

    /// One substep; true while something still moves.
    fn advance(&mut self, dt: f32, now: Instant, world: &World, event: &mut Option<Event>) -> bool {
        let calm = world.calm;
        self.time += dt;
        let mut moving = false;
        for spring in [&mut self.tuck, &mut self.floor, &mut self.drip] {
            moving |= spring.run(dt, calm);
        }
        if self.phase == Phase::Falling {
            moving = true;
            self.fall_by(dt, now, world, event);
        } else if self.sitting() {
            for spring in [&mut self.lean, &mut self.h, &mut self.sink] {
                moving |= spring.run(dt, calm);
            }
            self.h.v = self.h.v.clamp(8.0, 46.0);
        } else {
            for spring in [&mut self.x, &mut self.y] {
                moving |= spring.run(dt, calm);
            }
        }
        let part = dt / FADE_TIME.as_secs_f32();
        self.fade = match (calm, self.phase) {
            (false, _) => 1.0,
            (true, Phase::Leaving(_)) => (self.fade - part).max(0.0),
            (true, _) => (self.fade + part).min(1.0),
        };
        moving |= self.fade < 1.0;
        self.express(dt, now, world) | moving
    }

    /// The eyes, the hands and everything else that eases.
    fn express(&mut self, dt: f32, now: Instant, world: &World) -> bool {
        let held = self.held() || self.phase == Phase::Falling;
        let quiet = self.hushed(world);
        let frame = &world.frame;
        let awake = !self.asleep && !quiet;
        let shown = !self.peeks;
        let head = self.head(world);
        let watched = self
            .seen
            .map(|(p, _)| between(head, p))
            .filter(|way| awake && length(*way) < REACH);
        // Left alone, a show is a few steps and never a glide.
        let stepped = self.resting && watched.is_none();
        let pace = |rate: f32| if world.calm { f32::INFINITY } else { rate };

        // Gaze: you first, then the look of a show.
        let (look, rate) = match watched {
            Some(way) => {
                let far = length(way).max(BESIDE);
                ((way.0 / far, way.1 / far), 16.0)
            }
            None if self.asleep => ((0.0, if shown { 0.3 } else { 0.0 }), 7.0),
            None => (
                (
                    if awake && frame.mood == Mood::Busy {
                        ASIDE
                    } else {
                        frame.look * 0.2
                    },
                    0.0,
                ),
                if stepped { f32::INFINITY } else { 7.0 },
            ),
        };
        let mut moving = glide(&mut self.gaze.0, look.0, pace(rate), dt)
            | glide(&mut self.gaze.1, look.1, pace(rate), dt);

        let shut = !held && (!awake || self.petted || frame.mood == Mood::Happy);
        self.drowsy |= !awake;
        let rate = match (self.drowsy, shut) {
            (true, true) => 5.0,
            (false, _) if stepped => f32::INFINITY,
            _ => 30.0,
        };
        if shut {
            // Up is happy, down is asleep, level is quiet.
            let bend = match (self.asleep, quiet) {
                (true, _) => 1.0,
                (_, true) => 0.0,
                _ => -1.0,
            };
            if self.lid > 0.9 {
                self.bend = bend;
            }
            moving |= glide(&mut self.bend, bend, pace(12.0), dt);
        }
        moving |= glide(&mut self.lid, f32::from(!shut), pace(rate), dt);
        self.drowsy &= !awake || self.lid < 1.0;

        let mut ease = |v: &mut f32, to: f32, rate: f32| moving |= glide(v, to, pace(rate), dt);
        let pressed = matches!(self.phase, Phase::Held(Hold { free: false, .. }));
        ease(
            &mut self.wide,
            f32::from(pressed || self.startled.is_some()),
            12.0,
        );
        ease(
            &mut self.happy,
            f32::from(self.petted),
            if self.petted { 12.0 } else { 4.0 },
        );
        let lit = frame.mood == Mood::Needs && !world.quiet;
        ease(&mut self.lit, f32::from(lit), 9.0);
        let greets = self.hello.is_some() || self.visiting && !world.event;
        let on_dock = self.place == Place::Dock && self.phase == Phase::Home;
        let hands = match self.phase {
            _ if world.calm => 0.0,
            Phase::Falling | Phase::Held(Hold { free: true, .. }) => 0.8,
            _ if on_dock && shown && awake && greets && !self.petted && !world.ducked => 1.0,
            _ => 0.0,
        };
        ease(&mut self.hands, hands, 11.0);
        ease(&mut self.tail, 0.0, 9.0);
        let melting = matches!(self.phase, Phase::Leaving(_));
        ease(&mut self.grow, if melting { 0.3 } else { 1.0 }, 11.0);
        let stirred = self.stirred.is_some_and(|at| now - at < BREATH_TIME);
        let breathes = stirred && awake && shown && !world.calm;
        ease(&mut self.sway, f32::from(breathes), 3.0);
        moving || breathes
    }

    /// One substep of a fall, steered so that it meets the dock where it can stand.
    fn fall_by(&mut self, dt: f32, now: Instant, world: &World, event: &mut Option<Event>) {
        let Some(dock) = world.dock.filter(|_| world.dock_out) else {
            self.fall += GRAVITY * dt;
            self.y.v += self.fall * dt;
            if self.y.v > world.size.1 + 60.0 || world.calm {
                self.vanish();
                *event = Some(Event::Lost);
            }
            return;
        };
        let line = dock.top - 20.0;
        let to = self.x.v.clamp(dock.left, dock.right.max(dock.left));
        let beside = (to - self.x.v).abs() > 12.0 && self.y.v > line - 8.0;
        if self.fall >= 0.0 && (beside || self.y.v > line + 40.0) {
            // Already too low, beside the dock or on its face: hop up to it.
            self.fall = -(2.0 * GRAVITY * (self.y.v - line + 46.0)).sqrt();
        }
        let left = self.fall * self.fall + 2.0 * GRAVITY * (line - self.y.v);
        let time = ((left.max(0.0).sqrt() - self.fall) / GRAVITY).max(0.02);
        if to == self.x.v {
            self.x.d *= (-2.0 * dt).exp();
        } else {
            self.x.d = (to - self.x.v) / time;
        }
        self.fall += GRAVITY * dt;
        self.x.v += self.x.d * dt;
        self.y.v += self.fall * dt;
        if self.y.v > line && self.fall > 0.0 || world.calm {
            self.phase = Phase::Home;
            self.place = Place::Dock;
            self.along = dock.along(self.x.v);
            self.peeks = false;
            self.lean.set(0.0);
            self.h.set(20.0);
            self.h.d = -self.fall * 0.3;
            self.sink.set(0.0);
            self.floor.set(dock.top);
            self.drip.set(0.0);
            self.grow = 1.0;
            self.fade = 0.0;
            self.hello = Some(now + Duration::from_millis(1600));
            *event = Some(Event::Landed(self.along));
        }
    }

    fn draw(&self, world: &World) -> Look {
        let head = self.head(world);
        let (sitting, loose, held) = (self.sitting(), self.loose(), self.held());
        let speed = match self.phase {
            _ if sitting => (0.0, 0.0),
            Phase::Falling => (self.x.d, self.fall),
            _ => (self.x.d, self.y.d),
        };
        let rush = length(speed);
        let stretch = (rush / 1500.0).min(0.22);
        let rush = if stretch > 0.01 {
            (speed.0 / rush, speed.1 / rush, stretch)
        } else {
            (1.0, 0.0, 0.0)
        };
        let (body, radius, squash) = if loose {
            (self.airborne(), 12.0, 0.0)
        } else if sitting {
            let short = ((24.0 - self.h.v) / 16.0).clamp(-0.4, 1.0);
            let body = Body::Sit {
                x: self.foot(world),
                floor: self.floor.v + self.sink.v,
                toe: (self.lean.v * 0.9).clamp(-6.0, 6.0),
                width: (15.5 * (24.0 / self.h.v).powf(0.75)).clamp(11.0, 25.0),
            };
            (body, 11.5 - short * 1.2, 0.16 * self.happy)
        } else {
            let root = world
                .notch
                .map_or(head, |notch| self.hang(&notch, world).root);
            let far = length(between(root, head));
            let body = Body::Hang {
                root,
                mid: (
                    (root.0 + head.0) / 2.0 - (self.x.d * 0.02).clamp(-7.0, 7.0),
                    (root.1 + head.1) / 2.0 - (self.y.d * 0.012).clamp(-5.0, 5.0),
                ),
                thin: (1.0 - (far - 22.0) / 70.0).clamp(0.2, 1.0),
                home: world.notch.filter(|_| world.notch_out),
            };
            let thin = ((far - 30.0) / 60.0).clamp(0.0, 1.0) * 1.6;
            (body, 12.5 - thin, 0.13 * self.happy)
        };
        let swing = (self.x.d * 0.0004).clamp(-0.3, 0.3);
        let turn = match body {
            Body::Sit { .. } => {
                (self.lean.v / self.h.v * 0.75).clamp(-0.3, 0.3) * mix(0.4, 1.0, self.lid)
            }
            Body::Hang { root, .. } => ((head.0 - root.0) / 60.0).clamp(-0.5, 0.5) * -0.35 + swing,
            Body::Air { .. } => swing,
        };
        let drip = world
            .notch
            .filter(|_| world.notch_out && loose && self.drip.v > 0.6)
            .map(|home| {
                let (x, y) = self.hang(&home, world).root;
                let far = self.drip.v.min(40.0);
                Drip {
                    root: (x, y),
                    to: (x + self.drip_way.0 * far, y + self.drip_way.1 * far),
                    size: smooth(far / 8.0),
                    home,
                }
            });
        let mut gaze = (
            head.0 + self.gaze.0 * 3.3,
            head.1 + f32::from(!sitting) + self.gaze.1 * 2.6,
        );
        if self.peeks() {
            // Both eyes stay on the screen.
            gaze.1 = gaze.1.clamp(world.top + 6.0, world.bottom - 6.0);
        } else if let Some(notch) = world.notch.filter(|_| self.asleep && !sitting && !loose) {
            // The notch is in front of the lump: closed eyes show under its edge.
            gaze.1 = gaze.1.max(notch.bottom + 4.0);
        }
        Look {
            head,
            radius,
            squash,
            rush,
            grow: if loose || sitting { 1.0 } else { self.grow },
            body,
            arms: self.arms(head, world),
            drip,
            gaze,
            turn,
            spread: mix(6.0, eyes::eye(world.frame.mood, Pose::Rest).apart, self.lid)
                * (1.0 - self.gaze.0.abs() * 0.08),
            eyes: self.eyes(&world.frame, held),
            glow: 1.0 - 0.2 * self.level(),
            lit: self.lit,
            alpha: self.fade,
            area: self.area(world),
        }
    }

    /// Where it may be painted. In the hand it may be on two monitors at once.
    fn area(&self, world: &World) -> [f32; 4] {
        if self.held() {
            return [-1e6, -1e6, 1e6, 1e6];
        }
        let (width, height) = world.size;
        let (top, bottom) = match self.place {
            Place::Dock if self.sitting() && !self.peeks => {
                // A little under the dock, which is in front of it.
                (0.0, world.dock.map_or(height, |dock| dock.top + 6.0))
            }
            Place::Dock if self.sitting() => (0.0, world.bottom),
            Place::Notch if self.peeks() => (world.top, height),
            _ => (0.0, height),
        };
        [0.0, top, width, bottom.min(height)]
    }

    fn airborne(&self) -> Body {
        let sag = if self.held() {
            11.0
        } else {
            (9.0 - self.fall * 0.012).clamp(-9.0, 9.0)
        };
        let tail = if self.tail > 1.0 {
            self.tail + 6.0
        } else {
            0.0
        };
        Body::Air {
            belly: ((-self.x.d * 0.016).clamp(-9.0, 9.0), sag),
            tail: (self.tail_way.0 * tail, self.tail_way.1 * tail),
        }
    }

    fn arms(&self, head: Point, world: &World) -> Option<[(Point, Point); 2]> {
        let up = self.hands;
        if up <= 0.05 || !self.loose() && !self.sitting() {
            return None;
        }
        Some([-1.0, 1.0].map(|side: f32| {
            if self.loose() {
                let from = (head.0 + side * 8.0, head.1 + 7.0);
                return (from, (from.0 + side * 10.0 * up, head.1 + 1.0));
            }
            let from = (
                self.foot(world) + self.lean.v * 0.45 + side * 9.0,
                self.floor.v + self.sink.v - 14.0,
            );
            // One hand points at you.
            let rise = match self.seen {
                Some((p, _)) if self.hello.is_none() && (p.0 - head.0) * side > 0.0 => {
                    ((p.1 - from.1) / 40.0).clamp(-1.0, 0.3)
                }
                _ => -0.75,
            };
            (from, (from.0 + side * 11.0 * up, from.1 + rise * 9.0 * up))
        }))
    }

    /// How much the eyes are the quiet bars: closed and level.
    fn level(&self) -> f32 {
        (1.0 - self.lid) * (1.0 - self.bend.abs())
    }

    fn eyes(&self, frame: &eyes::Frame, held: bool) -> [Eye; 2] {
        // Closed eyes are arcs of their own; open ones take the mood's shape, except in the hand.
        let mood = if held || frame.mood == Mood::Happy {
            Mood::Idle
        } else {
            frame.mood
        };
        let shape = eyes::eye(mood, frame.pose);
        let mut pair = [Eye {
            w: shape.w + self.wide * 0.5,
            h: shape.h + self.wide * 2.6,
            dy: shape.dy + 3.75 * self.level(),
            top: shape.top,
            open: self.lid,
            bend: self.bend,
        }; 2];
        match frame.pose {
            Pose::Wave => pair[1].dy -= 2.0,
            Pose::Wink => (pair[0].open, pair[0].bend) = (0.0, -1.0),
            _ => {}
        }
        pair
    }
}
