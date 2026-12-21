//! Short, local interactions. Only the day and a bounded familiarity level survive a restart.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub day: i64,
    pub bond: u8,
}

const FAMILIAR: u8 = 3;

impl Memory {
    pub fn parse(value: &str) -> Self {
        let Some((day, bond)) = value.split_once(',') else {
            return Self::default();
        };
        match (day.parse(), bond.parse()) {
            (Ok(day), Ok(bond)) if day >= 0 && bond <= FAMILIAR => Self { day, bond },
            _ => Self::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Contact {
    pub(super) gaze: f32,
    pub(super) responding: bool,
    side: i8,
    crossings: u8,
    since: Option<Instant>,
    cooldown: Option<Instant>,
    last_visit: Option<Instant>,
}

pub(super) const PEEK: [Step; 8] = [
    (0.4, 0.0, false, SQ, 80),
    (1.0, 0.0, false, Pose::Wink, 230),
    (1.0, 3.0, false, Pose::Wink, 180),
    (1.0, 0.0, false, ST, 90),
    (1.0, 0.0, true, WV, 150),
    (1.0, 0.0, true, R, 320),
    (0.5, 0.0, true, R, 100),
    (0.0, 0.0, false, R, 0),
];
const PET: [Step; 6] = [
    (1.0, 0.0, false, BP, 90),
    (1.0, 0.0, false, SQ, 360),
    (1.0, 0.0, true, ST, 100),
    (1.0, 0.0, true, R, 560),
    (0.5, 0.0, true, R, 100),
    (0.0, 0.0, false, R, 0),
];
const NIGHT: [Step; 6] = [
    (0.6, 0.0, false, SQ, 140),
    (1.0, 0.0, false, DZ, 280),
    (1.0, 0.0, false, R, 220),
    (1.0, 0.0, true, R, 420),
    (0.5, 0.0, true, R, 100),
    (0.0, 0.0, false, R, 0),
];

impl Eyes {
    pub fn responding(&self) -> bool {
        self.run.is_some() && self.contact.responding
    }

    pub(super) fn receptive(&self) -> bool {
        matches!(
            self.mood,
            Mood::Idle | Mood::Sleepy | Mood::Happy | Mood::Rain
        ) && !self.cheered
    }

    /// First visit of the day or a return after a long absence. Ordinary visits keep the hover cue.
    pub fn visit(&mut self, now: Instant, day: i64, hour: u8, memory: &mut Memory) -> bool {
        let away = self
            .contact
            .last_visit
            .replace(now)
            .is_some_and(|last| now.duration_since(last) >= IDLE_AFTER);
        if !self.receptive() || self.responding() || (!away && memory.day == day) {
            return false;
        }
        memory.day = day;
        let steps: &[Step] = if late(hour) {
            &NIGHT
        } else if memory.bond >= FAMILIAR || away {
            &PEEK
        } else {
            &WAKE
        };
        self.start(steps, now);
        self.contact.responding = true;
        true
    }

    pub fn leave(&mut self) -> bool {
        self.contact.since = None;
        self.contact.side = 0;
        self.contact.crossings = 0;
        std::mem::take(&mut self.contact.gaze) != 0.0
    }

    /// Coordinates relative to the eyes in DIPs. Require two deliberate passes through the pair,
    /// with a dead zone so a tremor at the centre cannot count as a stroke.
    pub fn follow(&mut self, now: Instant, dx: f32, dy: f32, memory: &mut Memory) -> bool {
        if !self.receptive() || dy.abs() > 44.0 || dx.abs() > 120.0 {
            return self.leave();
        }
        let gaze = (dx / 12.0).round().clamp(-4.0, 4.0);
        let changed = self.contact.gaze != gaze;
        self.contact.gaze = gaze;
        if dx.abs() > 36.0 || dy.abs() > 17.0 || self.contact.cooldown.is_some_and(|end| now < end)
        {
            self.contact.since = None;
            return changed;
        }
        if dx.abs() < 7.0 {
            return changed;
        }
        let side = if dx < 0.0 { -1 } else { 1 };
        let c = &mut self.contact;
        if c.since
            .is_none_or(|start| now.duration_since(start) > Duration::from_millis(1400))
        {
            c.since = Some(now);
            c.crossings = 0;
        } else if c.side != side {
            c.crossings += 1;
        }
        c.side = side;
        if c.crossings < 2
            || c.since
                .is_none_or(|start| now.duration_since(start) < Duration::from_millis(160))
        {
            return changed;
        }
        c.since = None;
        c.cooldown = Some(now + Duration::from_secs(4));
        memory.bond = (memory.bond + 1).min(FAMILIAR);
        self.start(&PET, now);
        self.contact.responding = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rub(eyes: &mut Eyes, now: Instant, memory: &mut Memory) {
        for (t, x) in [(0, -14.0), (120, 14.0), (240, -14.0)] {
            eyes.follow(now + Duration::from_millis(t), x, 0.0, memory);
        }
    }

    #[test]
    fn gaze_is_bounded_and_a_pass_or_jitter_does_not_pet() {
        let now = Instant::now();
        let mut eyes = Eyes::new(now, 1);
        let mut memory = Memory::default();
        let next = eyes.due();
        for x in [-100.0, -12.0, 2.0, -2.0, 14.0, 90.0] {
            eyes.follow(now, x, 0.0, &mut memory);
        }
        assert_eq!(eyes.scene(true).look, 4.0);
        assert!(eyes.leave());
        assert_eq!(eyes.scene(true).look, 0.0);
        assert_eq!(eyes.due(), next);
        assert_eq!(memory.bond, 0);
    }

    #[test]
    fn two_strokes_close_the_eyes_then_smile_and_cool_down() {
        let now = Instant::now();
        let mut eyes = Eyes::new(now, 1);
        let mut memory = Memory::default();
        rub(&mut eyes, now, &mut memory);
        assert!(eyes.responding());
        eyes.tick(eyes.due());
        assert_eq!(eyes.scene(true).pose, SQ);
        eyes.tick(eyes.due());
        assert_eq!(eyes.scene(true).mood, Mood::Happy);
        rub(&mut eyes, now + Duration::from_secs(1), &mut memory);
        assert_eq!(memory.bond, 1);
        for i in 1..5 {
            rub(&mut eyes, now + Duration::from_secs(5 * i), &mut memory);
        }
        assert_eq!(memory.bond, FAMILIAR);
        while eyes.responding() {
            eyes.tick(eyes.due());
        }
        assert_eq!(eyes.scene(true).pose, R);
        assert!(eyes.frame().is_none());
    }

    #[test]
    fn greetings_distinguish_night_familiarity_and_long_returns() {
        let now = Instant::now();
        let mut memory = Memory::default();
        let mut eyes = Eyes::new(now, 1);
        assert!(eyes.visit(now, 42, 23, &mut memory));
        assert_eq!(eyes.run.unwrap().steps, NIGHT);
        let mut restart = Eyes::new(now, 2);
        assert!(!restart.visit(now, 42, 12, &mut memory));
        assert!(restart.visit(now + IDLE_AFTER, 42, 12, &mut memory));
        assert_eq!(restart.run.unwrap().steps, PEEK);
        memory.bond = FAMILIAR;
        let mut next = Eyes::new(now, 3);
        assert!(next.visit(now, 43, 9, &mut memory));
        assert_eq!(next.run.unwrap().steps, PEEK);
    }

    #[test]
    fn notices_and_timer_cheers_take_priority() {
        let now = Instant::now();
        for mood in [
            Mood::Adhan,
            Mood::Busy,
            Mood::Surprised,
            Mood::Wince,
            Mood::Happy,
        ] {
            let mut eyes = Eyes::new(now, 1);
            let mut memory = Memory::default();
            eyes.set_mood(mood, now);
            eyes.cheer(mood == Mood::Happy, now);
            let before = eyes.frame();
            assert!(!eyes.visit(now, 42, 9, &mut memory));
            rub(&mut eyes, now, &mut memory);
            assert_eq!(eyes.frame(), before);
            assert_eq!(memory, Memory::default());
        }
    }
}
