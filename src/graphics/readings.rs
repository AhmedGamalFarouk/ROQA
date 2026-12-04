//! The dock widgets' readings and the tweens their tiles animate with.

use crate::{
    dock,
    motion::{self, Tween},
};
use std::time::Instant;

/// The dock widgets' readings and what their glyphs show: the Weather picture (and whether it is night), the Water
/// glass level and the Timer ring (both in thousandths), the day number on the Calendar leaf, the Prayer sun
/// turning Lamp, and whether the Timer chip's countdown is paused (drawn at 0.60 ink).
pub struct Readings {
    pub text: [String; 6],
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
    /// The Water glass's hop when a glass is added (0 to 1, once).
    pub hop: Tween,
    /// The Timer tile's width, 0 (no chip) to 1: it grows with the pop and leaves with the settle. `laid` is the
    /// width the dock last laid out, so one more frame lands exactly on the end.
    pub chip: Tween,
    pub laid: std::cell::Cell<u16>,
}
impl Default for Readings {
    fn default() -> Self {
        Self {
            text: Default::default(),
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
            hop: Tween::rest(1.0),
            chip: Tween::rest(0.0),
            laid: Default::default(),
        }
    }
}
impl PartialEq for Readings {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.timer_paused == other.timer_paused
            && self.timer_on == other.timer_on
            && self.timer_long == other.timer_long
            && self.weather == other.weather
            && self.water == other.water
            && self.timer == other.timer
            && self.day == other.day
            && self.prayer_soon == other.prayer_soon
    }
}
impl Readings {
    /// Takes `new` as the readings now; a tile whose text changed slides the old one out (the Timer's digits tick
    /// every second and never slide). True when anything differs.
    pub fn replace(&mut self, mut new: Readings) -> bool {
        if *self == new {
            return false;
        }
        new.hop = self.hop;
        new.chip = self.chip;
        new.laid = std::mem::take(&mut self.laid);
        if new.timer_on != self.timer_on {
            if new.timer_on {
                new.chip.retarget(1.0, motion::POP_TIME, motion::POP);
            } else {
                new.chip.retarget(0.0, motion::SETTLE_TIME, motion::SETTLE);
            }
        }
        if new.water > self.water {
            new.hop = Tween::rest(0.0);
            new.hop.retarget(1.0, motion::POP_TIME, motion::POP);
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
            .chain([&self.hop, &self.chip])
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
