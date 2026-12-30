//! What the closed notch says around its clock, which never leaves the middle (`design/one-place`): what is on now at its
//! left (the music's cover and level bars, a timer, or both), what comes next at its right (the next prayer, else the
//! date), and a song's line under them. A level just pulled takes the place of all of it for a moment.

use super::{
    clock::Clock,
    lines::{Ink, PAGE, Pen, Weight},
    media::{next_font, pill_margins, sysbar_wings, widest_time},
    *,
};
use crate::theme::TextSurface::Body;

/// The least room at the closed notch's ends and beside its clock, in DIPs.
const MARGIN: f32 = 16.0;
/// The middle of the clock's row.
pub(super) const MIDDLE: f32 = 15.0;
/// From a timer's figures to its line, or to the music's cover; then the line's length and weight.
const GAP: f32 = 10.0;
const LENGTH: f32 = 34.0;
const WEIGHT: Weight = (3.0, 8.0);
/// The music alone: its width, how far its cover stands out to the left, and where its level bars start.
const MUSIC: f32 = 46.0;
const OUT: f32 = 5.0;
const LEVELS: f32 = 23.0;
const COVER: f32 = 20.0;
/// The lyric line's row under the clock: its top and its height.
const LYRIC: (f32, f32) = (26.0, 18.0);
/// How wide the closed notch is with a pulled level's line, and the least with a song's.
pub const PULLED_WIDTH: f32 = 262.0;

/// A level just pulled, which the closed notch shows for a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pulled {
    Sound(Level),
    /// A screen's brightness in percent.
    Light(u8),
}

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

/// How wide what is on now is, in DIPs: the music, a timer, or the timer's figures and the music's cover.
pub fn left_width(music: bool, timer: Option<&TimerLine>) -> f32 {
    match timer {
        Some(line) if music => line.figures() + GAP + COVER,
        Some(line) if line.part.is_some() => line.figures() + GAP + LENGTH,
        Some(line) => line.figures(),
        None if music => MUSIC,
        None => 0.0,
    }
}

/// The width in DIPs of words beside the clock.
pub fn words_width(text: &str) -> Result<f32> {
    text_width(text, &next_font(1.0))
}

/// The closed notch's width in DIPs with this much at the left and at the right of its clock. Both sides get the room
/// the wider one needs, so the clock keeps the middle.
pub fn pill_width(
    time: &str,
    (left, right): (f32, f32),
    privacy: [f32; 4],
    low: bool,
) -> Result<f32> {
    let (from, to) = margins(privacy, low);
    let room = |margin: f32, wide: f32| if wide > 0.0 { margin + wide } else { 0.0 };
    let side = room(from, left).max(room(to, right));
    if side == 0.0 {
        return Ok(layout::NOTCH.width);
    }
    // Figures of one width: a new minute moves nothing.
    let still = time.replace(|c: char| c.is_ascii_digit(), "4");
    let clock = Clock::new(&still, 0.0, 1.0)?.width;
    let wide = clock + 2.0 * (side + MARGIN);
    Ok(wide.ceil().max(layout::NOTCH.width))
}

/// The room at both ends, clear of the marks there.
fn margins(privacy: [f32; 4], low: bool) -> (f32, f32) {
    let (left, right) = pill_margins(privacy, low);
    (left, right.max(MARGIN))
}

/// Where the figures' top is, in pixels from the top of the notch.
fn figures_top(scale: f32) -> f32 {
    (MIDDLE - numerals::SMALL.height / 2.0) * scale
}

/// Everything on the closed notch but its clock. It is gone before the open page's own content comes.
pub(super) fn draw(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    art: Option<&ID2D1Bitmap1>,
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    let alpha = (1.0 - motion::smooth(scene.progress) / 0.4).max(0.0);
    if let Some(view) = scene.sysbar {
        let widest = Clock::new(&widest_time(scene.time), 0.0, 1.0)?.width;
        let gap = (widest / 2.0 + 8.0).max(28.0);
        // The Keep awake mark takes 18 DIP at the pill's left: the pill widens by that on each side.
        let mark = if scene.low_battery {
            0.0
        } else {
            scene.privacy[3] * 18.0
        };
        let next = (view, scene.next);
        return sysbar_wings(context, next, body, (scale, gap, mark), alpha, p);
    }
    if alpha <= 0.0 {
        return Ok(());
    }
    let (from, to) = margins(scene.privacy, scene.low_battery);
    let left = body.left + from * scale;
    timer(context, scene, (left, body.top), alpha, p)?;
    music(context, scene, (left, body.top), (art, alpha), p)?;
    let (middle, right) = ((body.left + body.right) / 2.0, body.right - to * scale);
    let words = |text: &str, at_left: bool, shown: f32| {
        let (left, right, align) = if at_left {
            (left, middle, DWRITE_TEXT_ALIGNMENT_LEADING)
        } else {
            (middle, right, DWRITE_TEXT_ALIGNMENT_TRAILING)
        };
        let place = D2D_RECT_F {
            left,
            top: body.top,
            right,
            bottom: body.top + 2.0 * MIDDLE * scale,
        };
        let font = Font {
            align,
            ..next_font(scale)
        };
        let ink = text_ink(p, 0.75, alpha * shown, Body, false);
        draw_text(context, text, &font, place, ink)
    };
    if let Some(next) = scene.next {
        words(next.text, false, next.shown)?;
    }
    if let Some((day, at_left, shown)) = scene.day {
        words(day, at_left, shown)?;
    }
    lyric(context, scene, body, alpha, p)
}

/// The time left at the left end, and its line where the music leaves it the room.
fn timer(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    (left, top): (f32, f32),
    alpha: f32,
    p: &Palette,
) -> Result<()> {
    let Some((line, shown)) = scene.timer_line else {
        return Ok(());
    };
    let alpha = alpha * shown;
    let scale = scene.dpi as f32 / 96.0;
    let strength = if line.paused { SECONDARY } else { 1.0 };
    let ink = text_ink(p, strength, alpha, Body, false).color;
    let at = (left, top + figures_top(scale));
    numerals::draw(context, &line.time, numerals::SMALL, at, scale, (ink, None))?;
    let alpha = alpha * (1.0 - scene.music);
    if let Some(part) = line.part.filter(|_| alpha > 0.0) {
        let from = left + (line.figures() + GAP) * scale;
        let pen = Pen {
            context,
            scale,
            ink: Ink::new(p, !line.paused, alpha),
        };
        pen.track((from, top + MIDDLE * scale, LENGTH * scale), part, WEIGHT)?;
    }
    Ok(())
}

/// The track's cover with its state, and the live level beside it. A timer takes the bars' place and moves the cover to
/// its right.
fn music(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    (left, top): (f32, f32),
    (art, alpha): (Option<&ID2D1Bitmap1>, f32),
    p: &Palette,
) -> Result<()> {
    let alpha = alpha * scene.music;
    let Some(track) = scene.track.filter(|_| alpha > 0.0) else {
        return Ok(());
    };
    let scale = scene.dpi as f32 / 96.0;
    let (figures, timed) = scene
        .timer_line
        .map_or((0.0, 0.0), |(line, shown)| (line.figures(), shown));
    let out = (figures + GAP + OUT) * timed - OUT;
    let side = (COVER * scale).round();
    let cover = pixel_square(
        left + out * scale,
        top + (MIDDLE - COVER / 2.0) * scale,
        side,
    );
    let shape = rounded(cover, 5.0 * scale);
    let dim = if track.playing { 1.0 } else { SECONDARY };
    let state = if track.playing {
        Glyph::Play
    } else {
        Glyph::Pause
    };
    let fill = |shape: &D2D1_ROUNDED_RECT, color: D2D1_COLOR_F| -> Result<()> {
        // SAFETY: context is live between surface BeginDraw/EndDraw; the brush is scoped to this call.
        unsafe {
            let brush = context.CreateSolidColorBrush(&color, None)?;
            context.FillRoundedRectangle(shape, &brush);
        }
        Ok(())
    };
    let glyph = |place: D2D_RECT_F, size: f32| {
        let size = (size * scale).round();
        let inset = ((place.right - place.left - size) / 2.0).round();
        let square = pixel_square(place.left + inset, place.top + inset, size);
        let ink = with_alpha(p.ink, p.ink_alpha(dim) * alpha);
        glyphs::draw(context, square, state, ink)
    };
    if let (Some((_, pixels)), Some(bitmap)) = (scene.art, art) {
        fill_art(context, &shape, pixels.width, bitmap, dim * alpha)?;
        // Its state on a small disc over the art's corner.
        let side = (11.0 * scale).round();
        let badge = pixel_square(
            cover.right + 4.0 * scale - side,
            cover.bottom + 4.0 * scale - side,
            side,
        );
        fill(&rounded(badge, side / 2.0), with_alpha(p.on_ink, alpha))?;
        glyph(badge, 6.0)?;
    } else {
        let (color, strength) = p.track(SELECTED);
        fill(&shape, with_alpha(color, strength * alpha))?;
        glyph(cover, 10.0)?;
    }
    let ink = with_alpha(p.ink, p.ink_alpha(SECONDARY * alpha * dim * (1.0 - timed)));
    if timed >= 1.0 {
        return Ok(());
    }
    let (dot, full) = layout::meter(scene.dpi);
    for (index, height) in scene.bars.into_iter().enumerate() {
        let level = (height - dot) as f32 / (full - dot).max(1) as f32;
        let height = ((3.0 + 9.0 * level) * scale).round();
        let x = (left + (LEVELS + 4.0 * index as f32) * scale).round();
        let y = top + MIDDLE * scale - height / 2.0;
        let bar = D2D_RECT_F {
            left: x,
            top: y,
            right: x + 2.0 * scale,
            bottom: y + height,
        };
        fill(&rounded(bar, scale), ink)?;
    }
    Ok(())
}

/// The song's line under the clock, cut to its own row while one line leaves for the next; its title in a gap.
fn lyric(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    alpha: f32,
    p: &Palette,
) -> Result<()> {
    let Some((lyric, track)) = scene.lyric.zip(scene.track) else {
        return Ok(());
    };
    let scale = scene.dpi as f32 / 96.0;
    let alpha = alpha * lyric.band;
    let row = D2D_RECT_F {
        left: body.left + MARGIN * scale,
        top: body.top + LYRIC.0 * scale,
        right: body.right - MARGIN * scale,
        bottom: body.top + (LYRIC.0 + LYRIC.1) * scale,
    };
    let font = Font {
        family: TEXT_FONT,
        size: BODY * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    let line = |text: &str, rise: f32, strength: f32, shown: f32| {
        if text.is_empty() || shown <= 0.0 {
            return Ok(());
        }
        let place = D2D_RECT_F {
            top: row.top + rise * scale,
            bottom: row.bottom + rise * scale,
            ..row
        };
        let ink = text_ink(p, strength, alpha * shown, Body, false);
        draw_text(context, text, &font, place, ink)
    };
    // SAFETY: live draw context between BeginDraw/EndDraw; popped below on every path.
    unsafe { context.PushAxisAlignedClip(&row, D2D1_ANTIALIAS_MODE_ALIASED) };
    let drawn = line(&track.title, 0.0, SECONDARY, lyric.gap()).and_then(|()| {
        lyric
            .lines()
            .into_iter()
            .try_for_each(|(text, rise, shown)| line(text, rise, 1.0, shown))
    });
    // SAFETY: balances the push above.
    unsafe { context.PopAxisAlignedClip() };
    drawn
}

/// A pulled level's line across the closed notch: its glyph, the line and the percent.
pub(super) fn pulled(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    (pulled, alpha): (Pulled, f32),
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    // The sound's fill eases with the panel's bar; the brightness follows its slider at once.
    let (glyph, percent, fill, muted) = match pulled {
        Pulled::Sound(level) if level.muted => {
            (Glyph::Muted, level.percent, scene.volume_fill, true)
        }
        Pulled::Sound(level) => (Glyph::Speaker, level.percent, scene.volume_fill, false),
        Pulled::Light(percent) => (Glyph::Sun, percent, f32::from(percent), false),
    };
    let strength = if muted { SECONDARY } else { 1.0 };
    let ink = text_ink(p, strength, alpha, Body, false).color;
    let place = pixel_square(
        body.left + 14.0 * scale,
        body.top + 6.0 * scale,
        (18.0 * scale).round(),
    );
    glyphs::draw(context, place, glyph, ink)?;
    // The microphone and camera dots keep their place at the right.
    let (_, right) = margins(scene.privacy, false);
    let right = body.right - right * scale;
    let from = body.left + 47.0 * scale;
    let at = (from, body.top + MIDDLE * scale, right - 49.0 * scale - from);
    Pen {
        context,
        scale,
        ink: Ink::new(p, !muted, alpha),
    }
    .track(at, fill / 100.0, PAGE)?;
    let percent = format!("{percent}%");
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

    const QUIET: [f32; 4] = [0.0; 4];

    fn left(secs: u64) -> TimerLine {
        TimerLine::of(&timer::View::paused(secs, 1500, String::new(), None)).unwrap()
    }
    fn width(time: &str, left: f32, right: f32) -> f32 {
        pill_width(time, (left, right), QUIET, false).unwrap()
    }

    #[test]
    fn the_closed_notch_is_as_wide_as_the_pictures() {
        let (line, day) = (left(18 * 60 + 42), words_width("Wed 23").unwrap());
        assert_eq!(
            width("3:27 am", 0.0, 0.0),
            layout::NOTCH.width,
            "nothing on"
        );
        for (left, picture) in [
            (left_width(true, None), 205.0),
            (left_width(false, Some(&line)), 273.0),
            (left_width(true, Some(&line)), 245.0),
        ] {
            let wide = width("3:27 am", left, day);
            assert!((wide - picture).abs() <= 3.0, "{wide} for {picture}");
        }
    }

    #[test]
    fn a_second_or_a_minute_never_moves_what_is_shown_and_marks_add_room() {
        assert_eq!(left(18 * 60 + 42).figures(), left(18 * 60 + 1).figures());
        assert_eq!(width("9:41 pm", 46.0, 40.0), width("9:58 pm", 46.0, 40.0));
        // The next prayer's words are as wide as they get before the wording changes.
        let next = |widest| width("9:50", 0.0, words_width(widest).unwrap());
        assert!(next("Maghrib in 00 min") > next("Fajr 0:00"));
        let marked = pill_width("9:41 pm", (46.0, 40.0), [1.0; 4], true).unwrap();
        assert_eq!(marked, width("9:41 pm", 46.0, 40.0) + 32.0);
    }

    #[test]
    fn a_stopwatch_has_no_line_and_a_finished_timer_nothing() {
        let now = Instant::now();
        let mut watch = crate::stopwatch::Stopwatch::default();
        watch.start(now);
        let line = TimerLine::of(&watch.view(now).unwrap()).unwrap();
        assert_eq!(line.part, None);
        assert_eq!(left_width(false, Some(&line)), line.figures());
        let done = timer::View {
            done: true,
            ..timer::View::paused(0, 60, String::new(), None)
        };
        assert_eq!(TimerLine::of(&done), None);
    }
}
