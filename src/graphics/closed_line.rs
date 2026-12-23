//! The line on the closed notch (`design/two-dots`): a timer's beside the clock, and the sound's in place of everything
//! else for a moment after its keys pulled it.

use super::{
    clock::Clock,
    lines::{Ink, PAGE, Pen, Weight},
    media::{pill_margins, widest_time},
    *,
};
use crate::audio::Level;

/// The closed notch's margin, and the least room between the clock and a timer, in DIPs.
const MARGIN: f32 = 16.0;
/// A timer's line: its length, its weight and the room between it and the time left.
const LENGTH: f32 = 50.0;
const WEIGHT: Weight = (3.0, 8.0);
const GAP: f32 = 17.0;
/// How wide the closed notch is with a timer's line, and with the sound's.
const TIMER_WIDTH: f32 = 236.0;
pub const SOUND_WIDTH: f32 = 262.0;

/// A timer, as the closed notch shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TimerLine {
    /// The time left, or a stopwatch's time so far.
    time: String,
    /// How much of it is gone, 0 to 1. A stopwatch has no end, so no line.
    part: Option<f32>,
    paused: bool,
}
impl TimerLine {
    /// `None` once it has finished: the open notch says so.
    pub fn of(view: &timer::View) -> Option<Self> {
        (!view.done).then(|| Self {
            time: view.panel.split(' ').next().unwrap_or_default().into(),
            part: (!view.watch).then(|| view.elapsed()),
            paused: view.paused,
        })
    }
    /// The room its figures get: the seconds at their widest, so that a second moves nothing.
    fn figures(&self) -> f32 {
        let still = self.time.len().saturating_sub(2);
        numerals::SMALL.width(&format!("{}44", &self.time[..still]))
    }
}

/// The closed notch's width in DIPs with `line` beside its clock.
pub fn timer_pill_width(time: &str, line: &TimerLine, privacy: [f32; 4], low: bool) -> Result<f32> {
    let (left, right) = pill_margins(privacy, low);
    let clock = Clock::new(&widest_time(time), 0.0, 1.0)?.width;
    let (track, least) = match line.part {
        Some(_) => (LENGTH + GAP, TIMER_WIDTH),
        None => (0.0, 0.0),
    };
    let wide = left + clock + MARGIN + track + line.figures() + right.max(MARGIN);
    Ok(wide.ceil().max(least))
}

/// Where the figures' top is, in pixels from the top of the notch.
fn figures_top(scale: f32) -> f32 {
    (15.0 - numerals::SMALL.height / 2.0) * scale
}

/// The timer's line and the time left, at the right end of the closed notch.
pub(super) fn timer(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    alpha: f32,
    p: &Palette,
) -> Result<()> {
    let Some((line, shown)) = scene.timer_line else {
        return Ok(());
    };
    let alpha = alpha * shown;
    let scale = scene.dpi as f32 / 96.0;
    let (_, right) = pill_margins(scene.privacy, scene.low_battery);
    let from = body.right - (right.max(MARGIN) + line.figures()) * scale;
    if let Some(part) = line.part {
        let ink = Ink::new(p, !line.paused, alpha);
        let at = (
            from - (GAP + LENGTH) * scale,
            body.top + 15.0 * scale,
            LENGTH * scale,
        );
        Pen {
            context,
            scale,
            ink,
        }
        .track(at, part, WEIGHT)?;
    }
    let strength = if line.paused { SECONDARY } else { 1.0 };
    let ink = text_ink(p, strength, alpha, crate::theme::TextSurface::Body, false).color;
    let at = (from, body.top + figures_top(scale));
    numerals::draw(context, &line.time, numerals::SMALL, at, scale, (ink, None))?;
    Ok(())
}

/// The sound's line across the closed notch: its glyph, the level and the percent. `fill` is the eased percent.
pub(super) fn sound(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    (level, alpha): (Level, f32),
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    let strength = if level.muted { SECONDARY } else { 1.0 };
    let ink = text_ink(p, strength, alpha, crate::theme::TextSurface::Body, false).color;
    let glyph = if level.muted {
        Glyph::Muted
    } else {
        Glyph::Speaker
    };
    let place = pixel_square(
        body.left + 14.0 * scale,
        body.top + 6.0 * scale,
        (18.0 * scale).round(),
    );
    glyphs::draw(context, place, glyph, ink)?;
    // The microphone and camera dots keep their place at the right.
    let (_, right) = pill_margins(scene.privacy, false);
    let right = body.right - right.max(MARGIN) * scale;
    let from = body.left + 47.0 * scale;
    let at = (from, body.top + 15.0 * scale, right - 49.0 * scale - from);
    Pen {
        context,
        scale,
        ink: Ink::new(p, !level.muted, alpha),
    }
    .track(at, scene.volume_fill / 100.0, PAGE)?;
    let percent = format!("{}%", level.percent);
    let at = (
        right - numerals::SMALL.width(&percent) * scale,
        body.top + figures_top(scale),
    );
    numerals::draw(context, &percent, numerals::SMALL, at, scale, (ink, None))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(secs: u64) -> TimerLine {
        TimerLine::of(&timer::View::paused(secs, 1500, String::new(), None)).unwrap()
    }

    #[test]
    fn a_second_never_moves_the_line() {
        let width = |secs| timer_pill_width("3:27 am", &left(secs), [0.0; 4], false).unwrap();
        assert_eq!(width(18 * 60 + 42), TIMER_WIDTH, "the design's own");
        assert_eq!(left(18 * 60 + 42).figures(), left(18 * 60 + 1).figures());
        assert!((left(18 * 60 + 42).figures() - 35.95).abs() < 1.0);
        let marked = timer_pill_width("12:44 am", &left(3 * 3600), [1.0; 4], true).unwrap();
        assert!(marked > TIMER_WIDTH, "marks and hours add room: {marked}");
    }

    #[test]
    fn a_stopwatch_has_no_line_and_a_finished_timer_nothing() {
        let now = Instant::now();
        let mut watch = crate::stopwatch::Stopwatch::default();
        watch.start(now);
        let line = TimerLine::of(&watch.view(now).unwrap()).unwrap();
        assert_eq!(line.part, None);
        let narrow = timer_pill_width("3:27 am", &line, [0.0; 4], false).unwrap();
        assert!(narrow < 180.0, "{narrow}");
        let done = timer::View {
            done: true,
            ..timer::View::paused(0, 60, String::new(), None)
        };
        assert_eq!(TimerLine::of(&done), None);
    }
}
