use super::{shape::*, *};
use crate::{layout::Bounds, theme::Theme};

const CLOSED: Outline = Outline {
    left: 189.0,
    right: 523.0,
    bottom: 30.0,
    radius: 15.0,
};
const OPEN: Outline = Outline {
    left: 176.0,
    right: 536.0,
    bottom: 160.0,
    radius: 40.0,
};
const DOCK: Ledge = Ledge {
    left: 60.0,
    right: 652.0,
    top: 376.0,
};
const REST: eyes::Frame = eyes::Frame {
    mood: Mood::Idle,
    pose: Pose::Rest,
    alpha: 1.0,
    look: 0.0,
};
const MOODS: [Mood; 7] = [
    Mood::Idle,
    Mood::Busy,
    Mood::Needs,
    Mood::Happy,
    Mood::Adhan,
    Mood::Low,
    Mood::Song,
];
/// The two dots of the closed notch's clock, away from the middle.
const COLON: [Point; 2] = [(240.0, 13.0), (240.0, 17.5)];
const FRAME: Duration = Duration::from_micros(16_667);

/// A creature in a small world, stepped the way the host does: with each frame while it asks for one, else when it
/// is due or the pointer moves.
struct Stage {
    c: Companion,
    world: World,
    now: Instant,
    due: Option<Instant>,
    again: bool,
    frames: u32,
    paints: u32,
    events: Vec<Event>,
}

impl Stage {
    fn empty() -> Self {
        let now = Instant::now();
        Self {
            c: Companion::new(now),
            world: World {
                pointer: None,
                notch: Some(CLOSED),
                notch_out: true,
                colon: None,
                dock: Some(DOCK),
                dock_out: true,
                size: (712.0, 440.0),
                top: 0.0,
                bottom: 440.0,
                frame: REST,
                event: false,
                quiet: false,
                waiting: false,
                calm: false,
                ducked: false,
                offered: false,
            },
            now,
            due: None,
            again: false,
            frames: 0,
            paints: 0,
            events: Vec::new(),
        }
    }
    /// Settled at `place`.
    fn at(place: Place) -> Self {
        let mut stage = Self::empty();
        stage
            .c
            .arrive(place, Spot::new(String::new()).on(place), stage.now);
        stage.go(3.0);
        stage.events.clear();
        stage
    }
    fn step(&mut self) {
        let step = self.c.step(self.now, &self.world);
        self.frames += 1;
        self.paints += u32::from(step.changed);
        (self.again, self.due) = (step.again, step.due);
        self.events.extend(step.event);
    }
    fn go(&mut self, seconds: f32) {
        let end = self.now + Duration::from_secs_f32(seconds);
        self.step();
        while self.now < end {
            self.now = if self.again {
                (self.now + FRAME).min(end)
            } else {
                self.due.unwrap_or(end).min(end)
            };
            self.step();
        }
    }
    fn to(&mut self, x: f32, y: f32, seconds: f32) {
        let from = self.world.pointer.unwrap_or((x, y));
        let steps = (seconds * 60.0).round().max(1.0) as u32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            self.world.pointer = Some((mix(from.0, x, t), mix(from.1, y, t)));
            self.now += FRAME;
            self.step();
        }
    }
    fn look(&self) -> Look {
        *self.c.look().unwrap()
    }
    fn head(&self) -> Point {
        self.look().head
    }
    fn grab(&mut self) {
        let p = self.head();
        self.world.pointer = Some(p);
        assert!(self.c.press(p, self.now));
        self.step();
    }
    fn release(&mut self) -> Drop {
        let drop = self.c.release(self.now, &self.world);
        self.step();
        drop
    }
    /// Pulls it off its home and holds it at `p`.
    fn carry(&mut self, p: Point) {
        self.grab();
        self.to(p.0, p.1, 0.5);
        self.go(1.0);
        assert!(self.c.held() && self.c.loose());
    }
    fn rests(&mut self) {
        self.go(6.0);
        assert!(!self.again, "still moving: {:?}", self.c);
        let frames = self.frames;
        self.go(20.0);
        assert!(self.frames - frames < 6, "it wakes for nothing");
    }
}

fn picture(look: &Look, scale: f32, theme: Theme) -> (Bounds, Vec<u8>) {
    let bounds = look.bounds(scale).unwrap();
    let mut pixels = vec![0; (bounds.width * bounds.height * 4) as usize];
    raster(
        look,
        scale,
        &Skin::new(&theme.palette()),
        bounds,
        &mut pixels,
    );
    (bounds, pixels)
}

fn alpha((bounds, pixels): &(Bounds, Vec<u8>), x: i32, y: i32) -> u8 {
    let (x, y) = (x - bounds.x, y - bounds.y);
    if x < 0 || y < 0 || x >= bounds.width || y >= bounds.height {
        return 0;
    }
    pixels[((y * bounds.width + x) * 4 + 3) as usize]
}

#[test]
fn it_melts_into_the_notch_without_a_gap_at_every_scale() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (outline, seconds) in [
            (CLOSED, 0.0),
            (OPEN, 0.05),
            (OPEN, 0.1),
            (OPEN, 0.2),
            (OPEN, 2.0),
        ] {
            let mut stage = Stage::at(Place::Notch);
            stage.world.notch = Some(outline);
            stage.go(seconds);
            let picture = picture(&stage.look(), scale, Theme::Classic);
            // From the head up into the notch, and under it no further than the root, everything is solid.
            let (x, y) = stage.head();
            for i in 0..=200 {
                let y = mix(y, outline.bottom - 44.0, i as f32 / 200.0) * scale;
                let a = alpha(&picture, (x * scale) as i32, y as i32);
                assert!(a == 255 || y < 0.0, "{scale} {seconds} {y}");
            }
            assert!(picture.0.y as f32 >= (outline.bottom - 49.0) * scale);
        }
    }
}

/// The notch's edge line stops where the creature covers it, and only there: awake, asleep, on the move and stretched.
#[test]
fn it_covers_the_edge_the_notch_leaves_out() {
    let covers = |stage: &Stage, widths: std::ops::Range<f32>| {
        let look = stage.look();
        let bottom = stage.world.notch.unwrap().bottom;
        let (left, right) = look.gap().unwrap();
        assert!(widths.contains(&(right - left)), "{left} {right}");
        for i in 0..=200 {
            let p = (mix(left, right, i as f32 / 200.0), bottom);
            assert!(look.distance(p) < -0.4, "{p:?}");
        }
        assert!(look.distance((left - 3.0, bottom)) > -0.8);
        assert!(look.distance((right + 3.0, bottom)) > -0.8);
    };
    for outline in [CLOSED, OPEN] {
        let mut stage = Stage::at(Place::Notch);
        stage.world.notch = Some(outline);
        stage.go(2.0);
        covers(&stage, 30.0..56.0);
        stage.go(130.0);
        assert!(stage.c.asleep());
        covers(&stage, 30.0..56.0);
        stage.grab();
        let (x, y) = stage.head();
        stage.to(x + 70.0, y, 0.2);
        covers(&stage, 20.0..56.0);
        stage.to(x + 70.0, y + 80.0, 0.5);
        covers(&stage, 20.0..56.0);
    }
    assert_eq!(Stage::at(Place::Dock).look().gap(), None);
}

/// It hangs from the middle, slides along the edge with the hand, stops at the ends and keeps its place there.
#[test]
fn it_slides_along_the_notch() {
    let middle = (CLOSED.left + CLOSED.right) / 2.0;
    let mut stage = Stage::at(Place::Notch);
    let (x, y) = stage.head();
    assert_eq!((x, y), (middle, CLOSED.bottom + HANGS));
    // Taken by its side, it does not jump to the hand.
    stage.world.pointer = Some((x + 12.0, y + 3.0));
    assert!(stage.c.press((x + 12.0, y + 3.0), stage.now));
    stage.to(x + 12.0 + 80.0, y + 3.0, 0.5);
    stage.go(1.0);
    assert!(length(between((x + 80.0, y), stage.head())) < 0.6);
    assert!(!stage.c.loose());
    assert_eq!(stage.release(), Drop::Slid);
    stage.world.pointer = None;
    stage.rests();
    let along = stage.c.along();
    assert_eq!(stage.head(), (CLOSED.at(along).round(), y));
    // An open notch keeps the proportion, and closing brings it back.
    stage.world.notch = Some(OPEN);
    stage.go(2.0);
    assert_eq!(stage.head().0, OPEN.at(along).round());
    stage.world.notch = Some(CLOSED);
    stage.go(2.0);
    assert_eq!(stage.head(), (CLOSED.at(along).round(), y));
    // Past the end it stretches a little, then it comes off; it never goes up into the notch.
    stage.grab();
    stage.to(CLOSED.right + 30.0, y - 25.0, 0.5);
    stage.go(1.0);
    assert!(!stage.c.loose() && stage.head().1 > y - 0.1);
    assert_eq!(stage.c.along(), 1.0);
    stage.to(CLOSED.right + 100.0, y - 25.0, 0.5);
    assert!(stage.c.loose());
    // A narrow notch has only its middle.
    let slim = Outline {
        right: CLOSED.left + 40.0,
        ..CLOSED
    };
    assert_eq!((slim.at(0.0), slim.at(1.0)), (209.0, 209.0));
    assert_eq!(slim.along(500.0), 0.5);
}

/// Nothing is cut off by the window's own edge, except where the area ends or the notch is in front.
fn uncut(look: &Look, name: &str) {
    let (bounds, pixels) = picture(look, 2.0, Theme::Classic);
    let homes = [
        match look.body {
            Body::Hang { home, .. } => home,
            _ => None,
        },
        look.drip.map(|drip| drip.home),
    ];
    let [left, top, right, bottom] = look.area.map(|v| (v * 2.0) as i32);
    for y in 0..bounds.height {
        for x in 0..bounds.width {
            if x > 0 && y > 0 && x + 1 < bounds.width && y + 1 < bounds.height {
                continue;
            }
            let (sx, sy) = (bounds.x + x, bounds.y + y);
            let cut = sx <= left || sy <= top || sx + 1 >= right || sy + 1 >= bottom;
            let p = (sx as f32 / 2.0, sy as f32 / 2.0);
            let under = homes.iter().flatten().any(|home| home.distance(p) < 1.0)
                || matches!(look.body, Body::Sit { floor, .. } if p.1 > floor - 0.6);
            if !cut && !under {
                let a = pixels[((y * bounds.width + x) * 4 + 3) as usize];
                assert_eq!(a, 0, "{name}: cut at {x},{y} of {bounds:?}, {look:?}");
            }
        }
    }
}

#[test]
fn the_body_and_the_eyes_stay_inside_the_window_in_every_mood() {
    for place in [Place::Notch, Place::Dock] {
        for mood in MOODS {
            for pose in [
                Pose::Rest,
                Pose::Squash,
                Pose::Stretch,
                Pose::Bump,
                Pose::Doze,
                Pose::Wave,
                Pose::Wink,
                Pose::Up,
            ] {
                let mut stage = Stage::at(place);
                stage.world.frame = eyes::Frame { mood, pose, ..REST };
                stage.go(0.1);
                uncut(&stage.look(), "early");
                stage.go(3.0);
                let look = stage.look();
                uncut(&look, "settled");
                for (eye, side) in look.eyes.iter().zip([-1.0, 1.0]) {
                    let x = look.gaze.0 - look.head.0 + side * look.spread;
                    let y = look.gaze.1 - look.head.1 + eye.dy;
                    // The capsule's round end, seen from the head's middle.
                    let end = length((x, y.abs() + (eye.h - eye.w).max(0.0) / 2.0)) + eye.w / 2.0;
                    assert!(end < look.radius, "{mood:?} {pose:?}: {end}");
                }
            }
        }
    }
}

#[test]
fn the_window_holds_every_frame_of_a_drag_and_a_fall() {
    let mut stage = Stage::at(Place::Notch);
    stage.grab();
    for p in [
        (560.0, 100.0),
        (600.0, 180.0),
        (300.0, 200.0),
        (430.0, 90.0),
    ] {
        for i in 1..=12 {
            let from = stage.world.pointer.unwrap();
            let t = i as f32 / 12.0;
            stage.to(mix(from.0, p.0, t), mix(from.1, p.1, t), 0.02);
            uncut(&stage.look(), "held");
        }
    }
    stage.to(300.0, 200.0, 0.3);
    stage.release();
    while stage.c.loose() {
        stage.go(0.016);
        uncut(&stage.look(), "falling");
    }
}

#[test]
fn every_state_comes_to_rest_with_a_still_pointer() {
    for place in [Place::Notch, Place::Dock] {
        for mood in MOODS {
            let mut stage = Stage::at(place);
            stage.world.frame.mood = mood;
            stage.rests();
        }
        let mut stage = Stage::at(place);
        let (x, y) = stage.head();
        stage.to(x + 40.0, y + 20.0, 0.3);
        stage.rests();
        let (x, y) = stage.head();
        stage.to(x + 2.0, y, 0.3);
        stage.rests();
        stage.world.pointer = None;
        stage.world.quiet = true;
        stage.rests();
        stage.world.quiet = false;
        (stage.world.notch_out, stage.world.dock_out) = (false, false);
        stage.rests();
        (stage.world.notch_out, stage.world.dock_out) = (true, true);
        stage.rests();
        stage.carry((300.0, 200.0));
        stage.rests();
        assert!(stage.c.held(), "a hold without movement asks for nothing");
        stage.release();
        stage.world.pointer = None;
        stage.rests();
        stage.go(130.0);
        assert!(stage.c.asleep());
        stage.rests();
    }
}

#[test]
fn eight_hours_of_rest_are_one_small_step() {
    let mut stage = Stage::at(Place::Notch);
    stage.rests();
    stage.now += Duration::from_secs(8 * 3600);
    let before = stage.head();
    stage.step();
    assert!(length(between(before, stage.head())) < 0.1, "nothing jumps");
    stage.rests();
}

#[test]
fn a_fast_pass_moves_only_the_eyes() {
    for place in [Place::Notch, Place::Dock] {
        let mut stage = Stage::at(place);
        let before = stage.look();
        let (x, y) = before.head;
        stage.world.pointer = Some((x - 200.0, y + 30.0));
        stage.step();
        let mut looked = false;
        for i in 1..=24 {
            stage.to(x - 200.0 + 16.7 * i as f32, y + 30.0, 0.016);
            let now = stage.look();
            assert_eq!(
                (now.head, now.body),
                (before.head, before.body),
                "{place:?}"
            );
            looked |= now.gaze != before.gaze;
        }
        assert!(stage.events.is_empty() && looked);
    }
    // Asleep it does not even look.
    let mut stage = Stage::at(Place::Notch);
    stage.go(130.0);
    let before = stage.look();
    let (x, y) = before.head;
    stage.world.pointer = Some((x - 200.0, y + 30.0));
    for i in 1..=24 {
        stage.to(x - 200.0 + 16.7 * i as f32, y + 30.0, 0.016);
    }
    assert!(stage.c.asleep() && stage.look() == before);
}

#[test]
fn a_slow_pointer_draws_it_and_stopping_by_greets_once() {
    let mut stage = Stage::at(Place::Notch);
    let home = stage.head();
    stage.world.pointer = Some((home.0 + 140.0, home.1 + 60.0));
    stage.to(home.0 + 80.0, home.1 + 50.0, 0.5);
    stage.go(1.0);
    let lean = length(between(home, stage.head()));
    assert!((5.0..26.0).contains(&lean), "{lean}");
    assert!(stage.events.is_empty(), "only near");
    stage.to(home.0 + 40.0, home.1 + 25.0, 0.2);
    stage.go(3.0);
    assert_eq!(stage.events[0], Event::Visited);
    assert_eq!(
        stage
            .events
            .iter()
            .filter(|e| **e == Event::Visited)
            .count(),
        1
    );

    // The pointer may stop between two reads: a rest is counted without another word from the mouse.
    let mut stage = Stage::at(Place::Dock);
    let home = stage.head();
    stage.world.pointer = Some((home.0 + 40.0, home.1 - 10.0));
    stage.go(1.0);
    assert_eq!(stage.events, [Event::Visited]);
}

#[test]
fn it_is_stroked_by_resting_or_rubbing() {
    let mut stage = Stage::at(Place::Notch);
    let (x, y) = stage.head();
    stage.world.pointer = Some((x + 6.0, y + 4.0));
    stage.go(0.3);
    assert!(!stage.events.contains(&Event::Petted));
    stage.go(1.2);
    assert!(stage.events.contains(&Event::Petted));
    let eye = stage.look().eyes[0];
    assert!(eye.open < 0.05 && eye.bend < -0.9, "happy: {eye:?}");

    let mut stage = Stage::at(Place::Notch);
    let (x, y) = stage.head();
    for i in 0..9 {
        let side = if i % 2 == 0 { 7.0 } else { -7.0 };
        stage.to(x + side, y, 0.034);
    }
    assert!(stage.events.contains(&Event::Petted), "a quick rub");
}

#[test]
fn it_sleeps_alone_and_only_a_visit_or_an_event_wakes_it() {
    for wake in 0..3 {
        let mut stage = Stage::at(Place::Notch);
        stage.go(100.0);
        assert!(!stage.c.asleep());
        stage.go(25.0);
        let eye = stage.look().eyes[0];
        assert!(
            stage.c.asleep() && eye.open < 0.05 && eye.bend.abs() < 0.05,
            "dashes"
        );
        match wake {
            0 => {
                let (x, y) = stage.head();
                stage.world.pointer = Some((x + 30.0, y + 30.0));
                stage.go(0.5);
            }
            1 => stage.world.event = true,
            _ => stage.world.waiting = true,
        }
        stage.go(1.0);
        assert!(!stage.c.asleep());
    }
    // A finished timer that is still on show keeps it awake.
    let mut stage = Stage::at(Place::Dock);
    stage.world.waiting = true;
    stage.go(200.0);
    assert!(!stage.c.asleep());
}

#[test]
fn quiet_lowers_the_eyes_and_ignores_the_pointer() {
    let mut stage = Stage::at(Place::Notch);
    let (x, y) = stage.head();
    stage.world.quiet = true;
    stage.world.frame.mood = Mood::Busy;
    stage.world.pointer = Some((x + 3.0, y));
    stage.go(3.0);
    assert!(stage.events.is_empty());
    let [eye, other] = stage.look().eyes;
    assert!(eye.open < 0.01 && eye.bend > 0.99);
    assert!((eye.dy - other.dy).abs() < 0.05, "level, timer or not");
    // It can still be dragged.
    stage.carry((300.0, 200.0));
    assert!(stage.look().eyes[0].open > 0.9);
}

#[test]
fn the_first_state_that_applies_wins() {
    let mut stage = Stage::at(Place::Notch);
    let (x, y) = stage.head();
    // A mood's show outranks the lean.
    stage.world.event = true;
    stage.world.pointer = Some((x + 40.0, y + 30.0));
    stage.go(1.5);
    let lean = length(between((x, y), stage.head()));
    assert!(lean < 2.0, "it breathes and no more: {lean}");
    // Stroking outranks the show, quiet outranks stroking, and the hand outranks quiet.
    stage.to(x + 4.0, y + 4.0, 0.2);
    stage.go(1.0);
    assert!(stage.look().eyes[0].bend < -0.9);
    stage.world.quiet = true;
    stage.go(2.0);
    assert!(stage.look().eyes[0].bend > 0.99);
    stage.carry((300.0, 200.0));
    assert!(stage.look().eyes[0].open > 0.9);
}

#[test]
fn it_peeks_from_both_edges_with_both_eyes_and_does_not_lean() {
    for place in [Place::Notch, Place::Dock] {
        let mut stage = Stage::at(place);
        (stage.world.top, stage.world.bottom) = (20.0, 400.0);
        (stage.world.notch_out, stage.world.dock_out) = (false, false);
        stage.go(3.0);
        let look = stage.look();
        let (bounds, _) = picture(&look, 1.0, Theme::Classic);
        match place {
            Place::Notch => {
                assert_eq!(bounds.y, 20, "from the edge of the work area");
                assert!(look.head.1 + look.radius >= 33.0);
                assert!(look.gaze.1 - 3.0 >= 20.0);
            }
            Place::Dock => {
                assert_eq!(bounds.y + bounds.height, 400);
                assert!(look.head.1 - look.radius <= 387.0);
                assert!(look.gaze.1 + 3.0 <= 400.0);
            }
        }
        assert!(!stage.c.press(look.head, stage.now), "nothing picks it up");
        let head = look.head;
        stage.world.pointer = Some((head.0 + 50.0, head.1.clamp(60.0, 340.0)));
        stage.go(3.0);
        let now = stage.look();
        assert_eq!((now.head, now.body), (head, look.body), "only the eyes");
        assert_ne!(now.gaze, look.gaze);
        // It can still be stroked, and asleep it draws back.
        stage.world.pointer = Some(head);
        stage.go(1.5);
        assert!(stage.events.contains(&Event::Petted));
        stage.world.pointer = None;
        stage.go(130.0);
        assert!(stage.c.asleep());
        assert!((stage.head().1 - head.1).abs() > 1.5);
        (stage.world.notch_out, stage.world.dock_out) = (true, true);
        stage.rests();
    }
}

#[test]
fn it_ducks_under_a_popup_and_rises_after() {
    let mut stage = Stage::at(Place::Dock);
    let before = stage.head();
    stage.world.ducked = true;
    stage.go(2.0);
    let look = stage.look();
    let shown = DOCK.top - (look.head.1 - look.radius);
    assert!((6.0..10.0).contains(&shown), "{shown}");
    stage.world.ducked = false;
    stage.go(3.0);
    assert!((stage.head().1 - before.1).abs() < 0.1);
}

#[test]
fn a_click_only_widens_the_eyes() {
    for place in [Place::Notch, Place::Dock] {
        let mut stage = Stage::at(place);
        let head = stage.head();
        stage.grab();
        let (x, y) = stage.world.pointer.unwrap();
        stage.to(x + 4.0, y, 0.05);
        stage.go(0.1);
        assert_eq!(stage.release(), Drop::Back);
        stage.go(0.2);
        assert!(stage.look().eyes[0].h > 8.0, "wide");
        assert!(stage.c.settled() && !stage.c.loose());
        assert!(length(between(head, stage.head())) < 12.0);
        stage.world.pointer = None;
        stage.go(5.0);
        assert!(length(between(head, stage.head())) < 0.1);
        assert_eq!(stage.look().eyes[0].h, 6.0);
    }
}

#[test]
fn the_neck_springs_back_before_90_dips_and_snaps_past_them() {
    let mut stage = Stage::at(Place::Notch);
    let (x, y) = stage.head();
    stage.grab();
    stage.to(x, y + 86.0, 0.5);
    stage.go(1.0);
    assert!(stage.c.held() && !stage.c.loose());
    let pulled = stage.head().1 - y;
    assert!((56.0..60.0).contains(&pulled), "it resists: {pulled}");
    assert_eq!(stage.release(), Drop::Slid);
    stage.world.pointer = None;
    stage.rests();
    assert_eq!((stage.c.place(), stage.head()), (Place::Notch, (x, y)));

    stage.grab();
    stage.to(x, y + 94.0, 0.5);
    assert!(stage.c.loose());
    assert!(stage.look().drip.is_some(), "a drip stays on the notch");
    // Off the dock it lifts at once.
    let mut stage = Stage::at(Place::Dock);
    stage.grab();
    let (x, y) = stage.head();
    stage.to(x, y - 8.0, 0.1);
    assert!(stage.c.loose());
}

/// What is left on the notch goes back in without a jump of the edge.
#[test]
fn the_drip_shrinks_to_nothing() {
    let mut stage = Stage::at(Place::Notch);
    stage.grab();
    let (x, y) = stage.head();
    while stage.look().drip.is_none() {
        let (x, y) = stage.world.pointer.unwrap_or((x, y));
        stage.to(x + 1.0, y + 6.0, 0.02);
    }
    let mut look = stage.look();
    let drip = look.drip.as_mut().expect("a piece is left on the notch");
    // Nearly in: the notch's own edge is all there is.
    drip.size = 0.02;
    drip.to = (drip.root.0, drip.root.1 + 0.6);
    let home = drip.home;
    let picture = picture(&look, 1.0, Theme::Classic);
    for (x, y) in (316..396).flat_map(|x| (0..40).map(move |y| (x, y))) {
        let out = home.distance((x as f32 + 0.5, y as f32 + 0.5)) > 1.0;
        assert!(!out || alpha(&picture, x, y) == 0, "{x} {y}");
    }
    stage.go(1.5);
    assert_eq!(stage.look().drip, None);
}

#[test]
fn a_drop_merges_anywhere_along_the_notch_and_falls_elsewhere() {
    let y = CLOSED.bottom + HANGS;
    let mut stage = Stage::at(Place::Dock);
    stage.carry((450.0, y + 40.0));
    assert!(stage.look().drip.is_some(), "a neck reaches out");
    assert_eq!(stage.release(), Drop::Notch);
    stage.world.pointer = None;
    stage.go(5.0);
    assert_eq!((stage.c.place(), stage.look().drip), (Place::Notch, None));
    assert!(length(between(stage.head(), (450.0, y))) < 1.0);

    // Dropped high on an open notch it comes out of the edge below.
    stage.carry((300.0, 200.0));
    stage.world.notch = Some(OPEN);
    stage.to(280.0, 15.0, 0.4);
    stage.go(0.5);
    assert_eq!(stage.release(), Drop::Notch);
    stage.world.pointer = None;
    stage.go(5.0);
    assert!(length(between(stage.head(), (280.0, OPEN.bottom + HANGS))) < 1.0);
    stage.world.notch = Some(CLOSED);

    // Thrown at it and let go while the body still trails behind the hand.
    stage.carry((300.0, 240.0));
    stage.to(400.0, y, 0.05);
    assert_eq!(stage.release(), Drop::Notch);
    stage.world.pointer = None;
    stage.go(5.0);
    assert!(length(between(stage.head(), (400.0, y))) < 1.0);

    stage.carry((300.0, 200.0));
    assert_eq!(stage.release(), Drop::Falls);
    stage.go(2.0);
    let landed = stage.events.iter().find_map(|event| match event {
        Event::Landed(along) => Some(*along),
        _ => None,
    });
    assert!((landed.unwrap() - 0.405).abs() < 0.05, "{landed:?}");
    assert_eq!(stage.c.place(), Place::Dock);
}

#[test]
fn a_fall_beside_the_dock_drifts_to_it_and_one_without_a_dock_is_lost() {
    for (x, y) in [
        (40.0, 100.0),
        (690.0, 100.0),
        (30.0, 400.0),
        (690.0, 420.0),
        (300.0, 420.0),
    ] {
        let mut stage = Stage::at(Place::Notch);
        stage.world.dock = Some(Ledge {
            left: 250.0,
            right: 450.0,
            top: 376.0,
        });
        stage.carry((x, y));
        assert_eq!(stage.release(), Drop::Falls);
        let mut last = stage.head();
        while stage.c.loose() {
            stage.go(0.016);
            let next = stage.head();
            let jump = length(between(last, next));
            assert!(jump < 60.0, "from {last:?} to {next:?}");
            last = next;
        }
        assert!(matches!(stage.events[..], [.., Event::Landed(_)]));
        stage.world.pointer = None;
        stage.go(5.0);
        assert!((250.0..=456.0).contains(&stage.head().0));
    }
    let mut stage = Stage::at(Place::Notch);
    stage.world.dock_out = false;
    stage.carry((300.0, 200.0));
    stage.release();
    stage.go(2.0);
    assert_eq!(stage.events.last(), Some(&Event::Lost));
    assert!(stage.c.away() && stage.c.look().is_none());
}

#[test]
fn it_melts_from_one_home_into_the_other_and_survives_a_target_that_goes() {
    let mut stage = Stage::at(Place::Notch);
    stage.c.leave(stage.now, false);
    stage.go(0.2);
    assert!(!stage.c.settled() && stage.c.look().is_some());
    // Leaving twice, or the notch going meanwhile, changes nothing.
    stage.c.leave(stage.now, false);
    stage.world.notch_out = false;
    stage.go(0.3);
    assert_eq!(stage.events, [Event::Gone]);
    assert!(stage.c.away());
    stage.world.notch_out = true;
    stage.c.arrive(Place::Dock, 0.25, stage.now);
    stage.go(4.0);
    assert!((stage.head().0 - (60.0 + 592.0 * 0.25)).abs() < 6.0);
    stage.rests();
}

#[test]
fn a_hold_ends_once_and_a_late_loss_does_nothing() {
    let mut stage = Stage::at(Place::Dock);
    stage.carry((300.0, 200.0));
    assert_eq!(stage.release(), Drop::Falls);
    assert_eq!(stage.release(), Drop::Back);
    assert!(stage.c.loose(), "it goes on falling");
    stage.go(3.0);
    assert_eq!(stage.c.place(), Place::Dock);
}

#[test]
fn a_notch_that_opens_leaves_it_in_the_hand() {
    let mut stage = Stage::at(Place::Notch);
    stage.grab();
    let (x, y) = stage.head();
    stage.to(x + 20.0, y + 40.0, 0.2);
    stage.world.notch = Some(OPEN);
    stage.go(1.0);
    assert!(stage.c.held());
    // A notch that hides lets go.
    stage.world.notch_out = false;
    stage.go(0.1);
    assert!(stage.c.loose());
}

#[test]
fn another_monitor_keeps_it_under_the_pointer() {
    let mut stage = Stage::at(Place::Dock);
    stage.carry((300.0, 200.0));
    // The next monitor starts 712 DIPs to the right, at one and a half times the scale.
    let map = |(x, y): Point| ((x - 712.0) / 1.5, y / 1.5);
    let to = map(stage.head());
    stage.c.rebase(map, 1.0 / 1.5);
    stage.world.pointer = Some(map((300.0, 200.0)));
    stage.step();
    // The hand holds it where it took it at every scale, so it only sways a little.
    assert!(length(between(to, stage.head())) < 3.0);
}

#[test]
fn reduced_motion_takes_a_handful_of_frames_and_never_leans() {
    fn change(stage: &mut Stage, name: &str) {
        let paints = stage.paints;
        stage.go(3.0);
        let paints = stage.paints - paints;
        assert!(!stage.again && paints <= 10, "{name}: {paints}");
    }
    for place in [Place::Notch, Place::Dock] {
        let mut stage = Stage::empty();
        stage.world.calm = true;
        stage.c.arrive(place, 0.62, stage.now);
        change(&mut stage, "start");
        let head = stage.head();
        stage.world.frame.mood = Mood::Needs;
        change(&mut stage, "mood");
        stage.world.frame = REST;
        change(&mut stage, "back");
        assert_eq!(stage.head(), head);
        stage.world.pointer = Some((head.0 + 40.0, head.1 + 30.0));
        change(&mut stage, "near");
        assert_eq!(stage.head(), head);
        stage.world.pointer = None;
        change(&mut stage, "left");
        (stage.world.notch_out, stage.world.dock_out) = (false, false);
        change(&mut stage, "peek");
        (stage.world.notch_out, stage.world.dock_out) = (true, true);
        change(&mut stage, "out");
        stage.world.notch = Some(OPEN);
        change(&mut stage, "open");
        stage.world.notch = Some(CLOSED);
        change(&mut stage, "closed");
        stage.c.leave(stage.now, true);
        change(&mut stage, "leave");
        stage.c.arrive(place, 0.62, stage.now);
        change(&mut stage, "arrive");
        stage.carry((300.0, 200.0));
        assert_eq!(stage.head(), (300.0, 200.0 + CARRIED));
        stage.release();
        change(&mut stage, "drop");
        assert_eq!(stage.c.place(), Place::Dock);
    }
}

#[test]
fn a_show_moves_only_the_eyes_and_ends() {
    let mut stage = Stage::at(Place::Notch);
    let before = stage.look();
    for (pose, look) in [
        (Pose::Squash, 0.0),
        (Pose::Up, 0.0),
        (Pose::Wink, 0.0),
        (Pose::Rest, 4.0),
    ] {
        stage.world.frame = eyes::Frame { pose, look, ..REST };
        stage.go(1.0);
        assert!(!stage.again, "{pose:?}");
        let now = stage.look();
        assert_eq!((now.head, now.body), (before.head, before.body));
        assert!(now.eyes != before.eyes || now.gaze != before.gaze);
        stage.world.frame = REST;
        stage.go(1.0);
        assert_eq!(stage.look(), before, "{pose:?}");
    }
    // A wink is the right eye's.
    stage.world.frame.pose = Pose::Wink;
    stage.go(0.4);
    let [left, right] = stage.look().eyes;
    assert!(left.open > 0.99 && right.open < 0.01);
}

/// The outlines in `design/two-dots`, a few points each: hanging (from the notch's edge down), sitting, landing and
/// lying asleep (from the dock's edge up).
#[test]
fn its_body_is_the_design_s() {
    let hang = Stage::at(Place::Notch).look();
    let edge = (hang.head.0, CLOSED.bottom);
    for (x, y) in [
        (14.68, 1.71),
        (12.2, 6.0),
        (15.0, 16.2),
        (10.37, 26.49),
        (0.0, 30.0),
    ] {
        for side in [-1.0, 1.0] {
            let d = hang.distance((edge.0 + side * x, edge.1 + y));
            assert!(d.abs() < 0.2, "hanging {x} {y}: {d}");
        }
    }
    let mut look = Stage::at(Place::Dock).look();
    for (height, outline) in [
        (SITS, [(15.0, 7.4), (10.9, 20.3), (0.0, 25.0)]),
        (LANDS, [(21.4, 5.6), (13.3, 12.8), (0.0, 15.4)]),
        (LIES, [(21.0, 4.8), (12.3, 10.4), (0.0, 12.4)]),
    ] {
        look.body = Body::Sit {
            x: 300.0,
            floor: 376.0,
            height,
            lean: 0.0,
        };
        for (x, y) in outline {
            let d = look.distance((300.0 + x, 376.0 - y));
            assert!(d.abs() < 0.5, "{height}: {x} {y}: {d}");
        }
    }
}

/// Its eyes leave the clock, become the eyes and go home; the clock's colon is lit only while they are in it.
#[test]
fn its_eyes_come_out_of_the_clock_and_go_home() {
    let mut stage = Stage::empty();
    stage.world.colon = Some(COLON);
    assert!(stage.c.clock().lit);
    stage.c.arrive(Place::Notch, 0.5, stage.now);
    stage.world.pointer = Some((430.0, 60.0));
    stage.step();
    let dots = stage.look().dots.unwrap();
    assert_eq!(dots.map(|dot| dot.0), COLON);
    assert_eq!(stage.c.clock().dots, Some(dots), "the notch draws the same");
    assert!(stage.look().distance((356.0, CLOSED.bottom + 1.0)) > 0.0);
    stage.go(0.41);
    let look = stage.look();
    let [left, right] = look.dots.unwrap().map(|dot| dot.0);
    let y = CLOSED.bottom + HANGS;
    assert!(length(between(left, (350.0, y))) < 0.2, "{left:?}");
    assert!(length(between(right, (362.0, y))) < 0.2, "{right:?}");
    stage.go(0.3);
    assert_eq!(stage.look().dots, None);
    assert_eq!(stage.c.clock(), Colon::default(), "ink again");

    stage.c.leave(stage.now, false);
    stage.go(0.12);
    assert!(stage.look().dots.is_some() && stage.c.clock().hidden == 1.0);
    stage.go(0.2);
    assert!(stage.c.away() && stage.c.clock().lit);
    assert_eq!(stage.events.last(), Some(&Event::Gone));

    // An open notch has no clock to come from, and with reduced motion nothing flies.
    for (colon, calm) in [(None, false), (Some(COLON), true)] {
        (stage.world.colon, stage.world.calm) = (colon, calm);
        stage.c.arrive(Place::Notch, 0.5, stage.now);
        stage.step();
        assert_eq!(stage.look().dots, None);
        assert_eq!(stage.c.clock(), Colon::default());
        stage.go(1.0);
        stage.c.vanish();
    }
}

/// Windows can hold up the first frames at start-up; the way out waits for them.
#[test]
fn a_held_up_frame_does_not_eat_the_way_out_of_the_clock() {
    let mut stage = Stage::empty();
    stage.world.colon = Some(COLON);
    stage.c.arrive(Place::Notch, 0.5, stage.now);
    stage.step();
    stage.now += Duration::from_millis(700);
    stage.step();
    let [left, _] = stage.look().dots.expect("still on its way");
    assert!(length(between(left.0, COLON[0])) < 10.0, "{left:?}");
    stage.go(1.0);
    assert_eq!(stage.look().dots, None);
}

/// Hanging far from the clock, its eyes cross the open air between the two.
#[test]
fn the_flying_eyes_show_beside_the_body_too() {
    let mut stage = Stage::empty();
    stage.world.colon = Some(COLON);
    stage.c.arrive(Place::Notch, 0.5, stage.now);
    stage.step();
    let mut open = 0;
    while let Some(dots) = stage.look().dots {
        let look = stage.look();
        let frame = picture(&look, 2.0, Theme::Classic);
        for (at, _) in dots {
            if look.distance(at) > 3.0 {
                open += 1;
                let solid = alpha(&frame, (at.0 * 2.0) as i32, (at.1 * 2.0) as i32);
                assert!(solid > 200, "{at:?} is {solid}");
            }
        }
        stage.go(0.016);
    }
    assert!(open > 0, "the way leads through the open");
}

#[test]
fn it_listens_to_a_song_and_opens_its_eyes_for_you() {
    let mut stage = Stage::at(Place::Notch);
    stage.world.frame.mood = Mood::Song;
    stage.go(1.0);
    let eye = stage.look().eyes[0];
    assert!(eye.open < 0.01 && eye.bend < -0.99);
    stage.go(300.0);
    assert!(!stage.c.asleep(), "as long as it plays");
    let (x, y) = stage.head();
    stage.world.pointer = Some((x + 90.0, y));
    stage.go(0.5);
    let look = stage.look();
    assert!(look.eyes[0].open > 0.99 && look.gaze.0 > look.head.0 + 1.0);
}

#[test]
fn a_file_above_it_widens_its_eyes_and_it_hops_once() {
    let mut stage = Stage::at(Place::Notch);
    stage.go(125.0);
    assert!(stage.c.asleep());
    let (_, y) = stage.head();
    stage.world.offered = true;
    stage.go(0.1);
    assert!((stage.head().1 - y).abs() > 1.0, "it hops");
    stage.go(2.0);
    assert!(!stage.c.asleep() && !stage.again);
    let eye = stage.look().eyes[0];
    assert!(eye.open > 0.99 && (eye.w - 8.4).abs() < 0.1);
    stage.world.offered = false;
    stage.go(2.0);
    assert_eq!(stage.look().eyes[0].w, 6.0);
}

#[test]
fn eyes_read_on_the_body_in_every_theme() {
    for theme in Theme::ALL {
        let skin = Skin::new(&theme.palette());
        let crate::theme::Rgba(r, g, b, _) = skin.body;
        assert!(crate::theme::contrast(skin.eyes, (r, g, b)) >= 3.0);
        // Glass over a white window.
        let seen = |v: u8| 255 - ((255.0 - f32::from(v)) * skin.body.3) as u8;
        assert!(crate::theme::contrast(skin.eyes, (seen(r), seen(g), seen(b))) >= 3.0);
        for mood in [Mood::Idle, Mood::Needs, Mood::Busy, Mood::Low] {
            let mut stage = Stage::at(Place::Notch);
            stage.world.frame.mood = mood;
            stage.go(2.0);
            let (_, pixels) = picture(&stage.look(), 1.0, theme);
            let (r, g, b) = skin.eyes;
            let full = pixels.as_chunks::<4>().0.contains(&[b, g, r, 255]);
            assert!(full, "{theme:?} {mood:?}");
        }
    }
}

/// Behind its glass home it paints nothing, or it would show through as a dark patch.
#[test]
fn smoked_glass_stops_at_the_notch() {
    let look = Stage::at(Place::Notch).look();
    let picture = picture(&look, 1.0, Theme::Liquid);
    let head = look.head;
    assert_eq!(alpha(&picture, head.0 as i32, CLOSED.bottom as i32 - 6), 0);
    assert!(alpha(&picture, head.0 as i32, head.1 as i32 + 9) > 200);
}

/// A frame at 200 % must take under 4 ms.
#[test]
#[ignore = "a timing, for the release build"]
fn a_frame_at_200_percent_is_quick() {
    let mut stage = Stage::at(Place::Notch);
    stage.grab();
    let (x, y) = stage.head();
    stage.to(x + 60.0, y + 110.0, 0.3);
    assert!(stage.look().drip.is_some());
    for (name, look) in [
        ("drag and drip", stage.look()),
        ("notch", Stage::at(Place::Notch).look()),
        ("dock", Stage::at(Place::Dock).look()),
    ] {
        let bounds = look.bounds(2.0).unwrap();
        let mut buffer = vec![0; (bounds.width * bounds.height * 4) as usize];
        let skin = Skin::new(&Theme::Classic.palette());
        let start = Instant::now();
        for _ in 0..100 {
            raster(&look, 2.0, &skin, bounds, &mut buffer);
        }
        let each = start.elapsed() / 100;
        println!("{name}: {each:?} for {bounds:?}");
        assert!(each < Duration::from_millis(4));
    }
}

#[test]
fn an_hour_of_random_events_ends_with_one_home_at_rest() {
    let mut seed = 7u32;
    let mut roll = |n: u32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed % n
    };
    for _ in 0..4 {
        let mut stage = Stage::at(Place::Notch);
        let end = stage.now + Duration::from_secs(900);
        while stage.now < end {
            match roll(12) {
                0 => stage.world.notch = Some(if roll(2) == 0 { OPEN } else { CLOSED }),
                1 => stage.world.notch_out = roll(3) > 0,
                2 => stage.world.dock_out = roll(3) > 0,
                3 => stage.world.quiet = roll(4) == 0,
                4 => stage.world.event = roll(3) == 0,
                5 => stage.world.frame.mood = MOODS[roll(MOODS.len() as u32) as usize],
                6 => stage.world.pointer = None,
                7 => {
                    if let Some(head) = stage.c.look().map(|look| look.head) {
                        stage.world.pointer = Some(head);
                        stage.c.press(head, stage.now);
                    }
                }
                8 => {
                    stage.c.release(stage.now, &stage.world);
                }
                9 => stage.c.leave(stage.now, false),
                10 => stage.world.ducked = roll(3) == 0,
                _ => {
                    let (x, y) = (roll(712) as f32, roll(440) as f32);
                    stage.to(x, y, 0.1 + roll(8) as f32 / 10.0);
                }
            }
            stage.go(0.1 + roll(30) as f32 / 10.0);
            if stage.c.away() {
                let place = [Place::Notch, Place::Dock][roll(2) as usize];
                stage.c.arrive(place, roll(100) as f32 / 100.0, stage.now);
                stage.step();
            }
            if let Some(look) = stage.c.look() {
                assert!((-40.0..760.0).contains(&look.head.0), "{look:?}");
                assert!((-60.0..600.0).contains(&look.head.1), "{look:?}");
            }
        }
        stage.c.release(stage.now, &stage.world);
        stage.world = Stage::empty().world;
        stage.go(5.0);
        if stage.c.away() {
            stage.c.arrive(Place::Notch, 0.5, stage.now);
        }
        stage.rests();
        assert!(stage.c.settled());
    }
}

/// The poses of a drag and a visit, then every mood on both homes, at 200 %. `ROQA_SHEET=<file.ppm>` names the picture,
/// `ROQA_THEME` the theme's place in `Theme::ALL`, over a light backdrop with `ROQA_LIGHT`.
#[test]
#[ignore = "writes a picture for a person to look at"]
fn pose_sheet() {
    let mut cells: Vec<Vec<u8>> = Vec::new();
    let mut s = Stage::at(Place::Notch);
    s.go(2.0);
    cells.push(cell(&s));
    let (x, y) = s.head();
    s.world.pointer = Some((x + 140.0, y + 80.0));
    s.to(x + 75.0, y + 45.0, 0.4);
    s.go(0.6);
    cells.push(cell(&s));
    let (x, y) = s.head();
    s.to(x + 4.0, y + 3.0, 0.3);
    s.go(1.0);
    cells.push(cell(&s));
    s.world.pointer = None;
    s.world.notch = Some(OPEN);
    s.go(1.2);
    cells.push(cell(&s));
    s.world.notch = Some(CLOSED);
    s.go(1.5);
    s.grab();
    let (x, y) = s.head();
    s.to(x + 60.0, y, 0.25);
    cells.push(cell(&s));
    let (x, y) = s.head();
    s.to(x + 10.0, y + 62.0, 0.5);
    s.go(0.3);
    cells.push(cell(&s));
    s.to(x + 15.0, y + 110.0, 0.2);
    s.go(0.02);
    cells.push(cell(&s));
    s.go(0.4);
    cells.push(cell(&s));
    s.release();
    s.go(0.14);
    cells.push(cell(&s));
    while s.c.loose() {
        s.go(0.005);
    }
    s.go(0.05);
    cells.push(cell(&s));
    s.go(0.5);
    cells.push(cell(&s));
    s.world.pointer = None;
    s.go(3.0);
    cells.push(cell(&s));
    let (x, y) = s.head();
    s.world.pointer = Some((x + 90.0, y - 30.0));
    s.to(x + 48.0, y - 18.0, 0.4);
    s.go(0.6);
    cells.push(cell(&s));
    let (x, y) = s.head();
    s.to(x + 6.0, y, 0.4);
    s.go(1.2);
    cells.push(cell(&s));
    s.world.pointer = None;
    s.go(125.0);
    cells.push(cell(&s));
    for place in [Place::Dock, Place::Notch] {
        let mut s = Stage::at(place);
        (s.world.dock_out, s.world.notch_out) = (false, false);
        s.go(2.0);
        cells.push(cell(&s));
    }
    let mut s = Stage::at(Place::Notch);
    s.go(125.0);
    cells.push(cell(&s));
    for place in [Place::Notch, Place::Dock] {
        for mood in MOODS {
            let mut s = Stage::at(place);
            s.world.frame.mood = mood;
            s.go(3.0);
            cells.push(cell(&s));
        }
    }
    let rows = cells.len().div_ceil(3);
    let mut out = format!("P6 1380 {} 255\n", rows * 300).into_bytes();
    for row in 0..rows {
        for y in 0..300 {
            for column in 0..3 {
                match cells.get(row * 3 + column) {
                    Some(cell) => out.extend_from_slice(&cell[y * 1380..][..1380]),
                    None => out.extend([255; 1380]),
                }
            }
        }
    }
    let path = std::env::var("ROQA_SHEET").expect("set ROQA_SHEET");
    #[expect(clippy::disallowed_methods, reason = "a test picture, not saved data")]
    std::fs::write(path, out).unwrap();
}

/// 230 x 150 DIPs around the head at 200 %: the creature over a backdrop, then its home in front of it.
fn cell(stage: &Stage) -> Vec<u8> {
    let look = stage.look();
    let theme = std::env::var("ROQA_THEME").map_or(0, |theme| theme.parse().unwrap());
    let theme = Theme::ALL[theme];
    let light = std::env::var("ROQA_LIGHT").is_ok();
    let crate::theme::Rgba(r, g, b, _) = theme.palette().body;
    let (bounds, pixels) = picture(&look, 2.0, theme);
    let x0 = ((look.head.0 - 125.0).clamp(0.0, 482.0) * 2.0) as i32;
    let y0 = ((look.head.1 - 75.0).clamp(0.0, 290.0) * 2.0) as i32;
    let world = &stage.world;
    let mut out = Vec::with_capacity(460 * 300 * 3);
    for y in y0..y0 + 300 {
        for x in x0..x0 + 460 {
            let p = ((x as f32 + 0.5) / 2.0, (y as f32 + 0.5) / 2.0);
            let dark = 14.0 + p.1 * 0.35;
            let mut rgb = [dark * 0.75, dark, dark * 1.5 + 20.0];
            if light {
                rgb = [243.0; 3];
            }
            let (px, py) = (x - bounds.x, y - bounds.y);
            if (0..bounds.width).contains(&px) && (0..bounds.height).contains(&py) {
                let at = ((py * bounds.width + px) * 4) as usize;
                let keep = 1.0 - f32::from(pixels[at + 3]) / 255.0;
                for (i, value) in rgb.iter_mut().enumerate() {
                    *value = *value * keep + f32::from(pixels[at + 2 - i]);
                }
            }
            let notch = world.notch.filter(|_| world.notch_out);
            let dock = world.dock.filter(|_| world.dock_out);
            if notch.is_some_and(|n| n.distance(p) < 0.0) || dock.is_some_and(|d| p.1 > d.top) {
                rgb = [r, g, b].map(f32::from);
            }
            out.extend(rgb.map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// One case for each step of the order; a saved home that is away is never replaced here, only passed over.
#[test]
fn the_home_is_its_own_then_the_same_kind_then_the_other_kind() {
    use Place::{Dock, Notch};
    let monitors = ["main", "left", "right"];
    let at = |open: &[(Place, &str)], saved| {
        home(Dock, saved, &monitors, |place, monitor| {
            open.contains(&(place, monitor))
        })
    };
    let mut open = vec![
        (Notch, "right"),
        (Notch, "main"),
        (Notch, "left"),
        (Dock, "right"),
        (Dock, "main"),
        (Dock, "left"),
    ];
    for expected in [
        (Dock, "left"),
        (Dock, "main"),
        (Dock, "right"),
        (Notch, "left"),
        (Notch, "main"),
        (Notch, "right"),
    ] {
        assert_eq!(at(&open, Some("left")), Some(expected));
        open.retain(|home| *home != expected);
    }
    assert_eq!(at(&open, Some("left")), None);
    // Never saved, or a monitor that is not there now: the main one first.
    let both = [(Dock, "left"), (Dock, "main")];
    assert_eq!(at(&both, None), Some((Dock, "main")));
    assert_eq!(at(&both, Some("gone")), Some((Dock, "main")));
}
