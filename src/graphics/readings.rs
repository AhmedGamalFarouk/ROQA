//! The dock widgets' readings and the tweens their tiles animate with.

use crate::{
    dock,
    motion::{self, Tween},
};
use std::time::Instant;

/// What a dock reading's line says: how far along something is, or which of a few it is (`done` of `count`, the
/// head at `now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    Track(u16),
    Dots {
        count: u8,
        done: u8,
        now: Option<u8>,
        water: bool,
    },
}

/// The dock widgets' readings and what their glyphs show: the Weather picture (and whether it is night), the Water
/// glass level and the Timer ring (both in thousandths), the day number on the Calendar leaf, the Prayer sun
/// turning Lamp, and whether the Timer chip's countdown is paused (drawn at 0.60 ink).
pub struct Readings {
    pub text: [String; 6],
    /// Each tile's number as the dock writes it over its line; empty where the tile keeps its icon and words.
    pub figure: [String; 6],
    pub under: [Option<Under>; 6],
    pub timer_paused: bool,
    /// A timer chip exists, and its countdown is an hour or more (`h:mm:ss`, a wider tile).
    pub timer_on: bool,
    pub timer_long: bool,
    pub weather: Option<(crate::weather::Icon, bool)>,
    pub water: u16,
    pub timer: u16,
    pub day: u8,
    pub prayer_soon: bool,
    /// Each tile's reading before its last change and how far that change has slid (0 to 1), and how far each
    /// tile is pressed. Motion only: they are not part of what `==` compares.
    pub old: [String; 6],
    pub slide: [Tween; 6],
    pub press: [Tween; 6],
    /// Glasses drunk today: tells an added glass from a lowered one when the level (`water`) does not move.
    pub drank: u8,
    /// The Water glass's shown level (0 to 1) and its ripple (0 to 1, once), with the ripple's boost and direction.
    pub level: Tween,
    pub ripple: Tween,
    pub splash: (f32, f32),
    /// After Drink on the water notice: 0 to 1 over `WATER_ANSWER_TIME` while its buttons fade and its title
    /// crossfades from `was`.
    pub answer: Tween,
    pub was: String,
    /// The Timer tile's width, 0 (no chip) to 1: it grows with the pop and leaves with the settle. `laid` is the
    /// width the dock last laid out, so one more frame lands exactly on the end.
    pub chip: Tween,
    pub laid: std::cell::Cell<u16>,
}
/// The glass's shown level for `water` thousandths of the goal: empty at 0, else one glass is always visible.
fn shown_level(water: u16) -> f32 {
    if water == 0 {
        0.0
    } else {
        0.12 + 0.88 * f32::from(water.min(1000)) / 1000.0
    }
}

/// A ripple's (boost, direction): a glass added runs right (1.0; 1.8 when it meets the goal; 0.6 past it), anything
/// else runs left, weaker.
fn splash_for(add: bool, was_full: bool, now_full: bool) -> (f32, f32) {
    match (add, was_full, now_full) {
        (true, false, true) => (1.8, 1.0),
        (true, true, _) => (0.6, 1.0),
        (true, ..) => (1.0, 1.0),
        _ => (0.6, -1.0),
    }
}

impl Default for Readings {
    fn default() -> Self {
        Self {
            text: Default::default(),
            figure: Default::default(),
            under: [None; 6],
            timer_paused: false,
            timer_on: false,
            timer_long: false,
            weather: None,
            water: 0,
            timer: 0,
            day: 0,
            prayer_soon: false,
            old: Default::default(),
            slide: [Tween::rest(1.0); 6],
            press: [Tween::rest(0.0); 6],
            drank: 0,
            level: Tween::rest(0.0),
            ripple: Tween::rest(1.0),
            splash: (0.0, 1.0),
            answer: Tween::rest(1.0),
            was: String::new(),
            chip: Tween::rest(0.0),
            laid: Default::default(),
        }
    }
}
impl PartialEq for Readings {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.figure == other.figure
            && self.under == other.under
            && self.timer_paused == other.timer_paused
            && self.timer_on == other.timer_on
            && self.timer_long == other.timer_long
            && self.weather == other.weather
            && self.water == other.water
            && self.drank == other.drank
            && self.timer == other.timer
            && self.day == other.day
            && self.prayer_soon == other.prayer_soon
    }
}
impl Readings {
    /// A Water card's glass holding `drank` of `goal` glasses (the card opens on `resting`, then `replace`s this).
    pub fn glass(drank: u8, goal: u8) -> Self {
        let water = (u32::from(drank) * 1000 / u32::from(goal.max(1))).min(1000) as u16;
        Self {
            water,
            drank,
            ..Self::default()
        }
    }
    /// That glass at rest: its level already shown, no ripple.
    pub fn resting(drank: u8, goal: u8) -> Self {
        let mut reads = Self::glass(drank, goal);
        reads.level = Tween::rest(shown_level(reads.water));
        reads
    }
    /// Takes `new` as the readings now; a tile whose text changed slides the old one out (the Timer's digits tick
    /// every second and never slide). True when anything differs.
    pub fn replace(&mut self, mut new: Readings) -> bool {
        if *self == new {
            return false;
        }
        (new.level, new.ripple, new.splash) = (self.level, self.ripple, self.splash);
        (new.answer, new.was) = (self.answer, std::mem::take(&mut self.was));
        new.chip = self.chip;
        new.laid = std::mem::take(&mut self.laid);
        if new.timer_on != self.timer_on {
            if new.timer_on {
                new.chip.retarget(1.0, motion::POP_TIME, motion::POP);
            } else {
                new.chip.retarget(0.0, motion::SETTLE_TIME, motion::SETTLE);
            }
        }
        if new.water != self.water || new.drank != self.drank {
            let add = new.drank > self.drank;
            let (time, curve) = if add {
                (motion::POP_TIME, motion::POP)
            } else {
                (motion::SETTLE_TIME, motion::SETTLE)
            };
            new.level.retarget(shown_level(new.water), time, curve);
            new.start_ripple(splash_for(add, self.water >= 1000, new.water >= 1000));
        }
        let timer = dock::Button::Timer.widget();
        for index in 0..6 {
            new.old[index] = std::mem::take(&mut self.old[index]);
            new.slide[index] = self.slide[index];
            new.press[index] = self.press[index];
            if new.text[index] != self.text[index] && Some(index) != timer {
                new.old[index] = std::mem::take(&mut self.text[index]);
                new.slide[index] = Tween::rest(0.0);
                new.slide[index].retarget(1.0, motion::PAGE_TIME, motion::SLIDE);
            }
        }
        *self = new;
        true
    }
    /// Starts the glass's ripple: `boost` more amplitude, running right (`dir` 1) or left (-1).
    pub fn start_ripple(&mut self, (boost, dir): (f32, f32)) {
        self.splash = (boost, dir);
        self.ripple = Tween::rest(0.0);
        self.ripple
            .retarget(1.0, motion::WATER_RIPPLE_TIME, motion::SETTLE);
    }
    /// The glass's shown level now (the pop's overshoot is clamped to the full glass).
    pub fn level_now(&self, now: Instant) -> f32 {
        self.level.value(now).clamp(0.0, 1.0)
    }
    /// The glass's ripple now (eased progress, boost, direction); at the end it is the rest wave.
    pub fn wave(&self, now: Instant) -> super::glyphs::Ripple {
        let (boost, dir) = self.splash;
        super::glyphs::Ripple {
            w: self.ripple.value(now).clamp(0.0, 1.0),
            boost,
            dir,
        }
    }
    /// The notice answers a Drink: its title is crossfading from `was`.
    pub fn start_answer(&mut self, was: &str) {
        self.was = was.to_owned();
        self.answer = Tween::rest(0.0);
        self.answer
            .retarget(1.0, motion::WATER_ANSWER_TIME, motion::SLIDE);
    }
    /// While the answer runs: (the old buttons' opacity, which fades out in the first 120 ms; the new title's
    /// opacity, which crossfades over `WATER_ANSWER_TIME`).
    pub fn answering(&self, now: Instant) -> Option<(f32, f32)> {
        self.answer.running(now).then(|| {
            let t = self.answer.value(now).clamp(0.0, 1.0);
            let buttons =
                motion::WATER_ANSWER_TIME.as_secs_f32() / motion::WATER_BUTTONS_FADE.as_secs_f32();
            ((1.0 - t * buttons).max(0.0), t)
        })
    }
    /// How many buttons the notice lays out: after Drink the water notice's two stay while they fade.
    pub fn buttons(&self, extra: crate::power::Extra, now: Instant) -> u8 {
        let fading = extra == crate::power::Extra::Peek(crate::power::Mark::Glass)
            && self.answering(now).is_some_and(|fade| fade.0 > 0.0);
        if fading {
            crate::power::Extra::Water.buttons()
        } else {
            extra.buttons()
        }
    }
    /// The glass is rising, falling, rippling or the notice is answering: whoever draws it keeps painting frames.
    pub fn water_running(&self, now: Instant) -> bool {
        self.level.running(now) || self.ripple.running(now) || self.answer.running(now)
    }
    /// A press on a widget tile starts (`down`) or ends: its glyph shrinks to 0.92 and springs back.
    pub fn press(&mut self, button: dock::Button, down: bool) {
        if let Some(index) = button.widget() {
            self.press[index].retarget(f32::from(u8::from(down)), motion::POP_TIME, motion::POP);
        }
    }
    pub fn release(&mut self) {
        for tween in &mut self.press {
            tween.retarget(0.0, motion::POP_TIME, motion::POP);
        }
    }
    pub(super) fn slide_value(&self, index: usize, now: Instant) -> f32 {
        self.slide[index].value(now).clamp(0.0, 1.0)
    }
    pub(super) fn press_value(&self, index: usize, now: Instant) -> f32 {
        self.press[index].value(now).clamp(0.0, 1.0)
    }
    /// The Timer tile's width in DIPs now (the pop's overshoot is clamped), and noted as the one laid out.
    pub fn chip_dips(&self, now: Instant) -> u16 {
        let dips = dock::timer_dips(self.timer_long, self.chip.value(now));
        self.laid.set(dips);
        dips
    }
    /// The width the Timer tile grows to for its reading, in DIPs.
    pub fn chip_full(&self) -> u16 {
        dock::timer_dips(self.timer_long, 1.0)
    }
    /// The Timer tile is on screen or on its way: growing, or still shrinking away.
    pub fn chip_shown(&self, now: Instant) -> bool {
        self.chip.target() > 0.0 || self.chip.running(now)
    }
    /// A slide, a press or the Timer tile's width is moving: the dock keeps painting frames. The tile counts until
    /// the dock has laid out its end width.
    pub fn running(&self, now: Instant) -> bool {
        let moving = self
            .slide
            .iter()
            .chain(&self.press)
            .chain([&self.level, &self.ripple, &self.chip])
            .any(|tween| tween.running(now));
        let end = dock::timer_dips(self.timer_long, self.chip.target());
        if !moving && self.laid.get() != end {
            // One last frame lays the end width out; a dock that never lays out (hidden or off) must not
            // keep the frame loop alive for good.
            self.laid.set(end);
            return true;
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn drank(drank: u8, goal: u8) -> Readings {
        Readings {
            drank,
            water: u16::from(drank) * 1000 / u16::from(goal),
            ..Default::default()
        }
    }

    #[test]
    fn one_glass_always_shows_and_a_full_glass_stops_below_the_rim() {
        assert_eq!(shown_level(0), 0.0);
        assert!((shown_level(33) - (0.12 + 0.88 * 0.033)).abs() < 1e-6);
        assert_eq!(shown_level(1000), 1.0);
    }

    /// A Water card opens on its glass at rest and follows the rows: a glass added or lowered moves the level.
    #[test]
    fn a_water_card_glass_opens_at_rest_and_follows_the_rows() {
        let later = Instant::now() + Duration::from_secs(2);
        let mut reads = Readings::resting(3, 8);
        assert_eq!(reads.level_now(Instant::now()), shown_level(375));
        assert!(!reads.water_running(Instant::now()));
        assert!(
            !reads.replace(Readings::glass(3, 8)),
            "the same rows change nothing"
        );
        assert!(reads.replace(Readings::glass(4, 8)));
        assert!(reads.water_running(Instant::now()));
        assert_eq!(reads.level_now(later), shown_level(500));
        // Past the goal and with none drunk: a full glass and an empty one.
        assert_eq!(Readings::glass(9, 8).water, 1000);
        assert_eq!(Readings::resting(0, 8).level_now(later), 0.0);
    }

    #[test]
    fn a_ripple_is_stronger_for_the_goal_and_runs_left_for_an_undo() {
        assert_eq!(splash_for(true, false, false), (1.0, 1.0));
        assert_eq!(splash_for(true, false, true), (1.8, 1.0));
        assert_eq!(splash_for(true, true, true), (0.6, 1.0));
        assert_eq!(splash_for(false, true, false), (0.6, -1.0));
    }

    #[test]
    fn an_added_glass_pops_up_and_lands_on_the_rest_wave() {
        let mut reads = Readings::default();
        let later = Instant::now() + Duration::from_secs(2);
        assert!(reads.replace(drank(3, 8)));
        assert!(reads.water_running(Instant::now()));
        assert_eq!(reads.level_now(later), shown_level(375));
        assert_eq!(reads.wave(later).w, 1.0);
        assert!(!reads.water_running(later) && !reads.running(later));
        // Past the goal the level stays full but the glass still answers the click.
        assert!(reads.replace(drank(8, 8)));
        assert_eq!(reads.splash, (1.8, 1.0));
        assert!(reads.replace(Readings {
            drank: 9,
            ..drank(8, 8)
        }));
        assert_eq!(reads.level_now(later), 1.0);
        assert_eq!(reads.splash, (0.6, 1.0));
        // A glass removed eases down and its ripple runs left.
        assert!(reads.replace(drank(7, 8)));
        assert_eq!(reads.level_now(later), shown_level(875));
        assert_eq!(reads.splash, (0.6, -1.0));
    }
}
