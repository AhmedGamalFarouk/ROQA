//! Greetings and familiarity. Only the day and a bounded familiarity level survive a restart.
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
    pub(super) responding: bool,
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
            && !self.quiet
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

    /// It was stroked: familiarity grows, at most once every four seconds.
    pub fn pet(&mut self, now: Instant, memory: &mut Memory) {
        if self.contact.cooldown.is_none_or(|end| now >= end) {
            self.contact.cooldown = Some(now + Duration::from_secs(4));
            memory.bond = (memory.bond + 1).min(FAMILIAR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familiarity_grows_once_a_stroke_and_stops_at_the_top() {
        let now = Instant::now();
        let mut eyes = Eyes::new(now, 1);
        let mut memory = Memory::default();
        eyes.pet(now, &mut memory);
        eyes.pet(now + Duration::from_secs(1), &mut memory);
        assert_eq!(memory.bond, 1);
        for i in 1..5 {
            eyes.pet(now + Duration::from_secs(5 * i), &mut memory);
        }
        assert_eq!(memory.bond, FAMILIAR);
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
            assert_eq!(eyes.frame(), before);
            assert_eq!(memory, Memory::default());
        }
    }
}
