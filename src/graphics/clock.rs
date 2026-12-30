//! The clock in ROQA's own figures with its half-day word small beside it: in the middle of the closed notch, at the end
//! of the open one's tab row, and grown into the Now page's number (`design/two-dots`). Its colon is the two dots Nuqta's
//! eyes come from.

use super::*;
use crate::companion::{flight::Colon, shape::Point};

/// From the figures to the word, on the pill and on a page.
const GAP: (f32, f32) = (5.0, 7.0);
/// How far the word stands under the middle of a page's figures.
const UNDER: f32 = 4.5;

pub(super) struct Clock<'a> {
    time: &'a str,
    half: &'a str,
    size: numerals::Size,
    /// 0 on the pill, 1 as the page's number.
    open: f32,
    scale: f32,
    /// How wide the figures are, and all of it, in pixels.
    figures: f32,
    pub width: f32,
}

impl<'a> Clock<'a> {
    pub fn new(text: &'a str, open: f32, scale: f32) -> Result<Self> {
        let (small, large) = (numerals::SMALL, numerals::LARGE);
        let at = |small: f32, large: f32| small + (large - small) * open;
        let size = numerals::Size {
            height: at(small.height, large.height),
            pen: at(small.pen, large.pen),
            gap: at(small.gap, large.gap),
        };
        let (time, half) = crate::prayer_tab::split_half(text);
        let mut clock = Self {
            time,
            half,
            size,
            open,
            scale,
            figures: 0.0,
            width: 0.0,
        };
        if clock.drawn() {
            clock.figures = size.width(time) * scale;
            clock.width = clock.figures;
            if !half.is_empty() {
                clock.width += clock.gap() + text_width(half, &clock.word())?;
            }
        } else {
            // A time the figures cannot write ("17 h 15") is set in Segoe, whole.
            (clock.time, clock.half) = (text, "");
            clock.width = text_width(text, &clock.words())?;
            clock.figures = clock.width;
        }
        Ok(clock)
    }
    fn drawn(&self) -> bool {
        numerals::draws(self.time)
    }
    fn gap(&self) -> f32 {
        (GAP.0 + (GAP.1 - GAP.0) * self.open) * self.scale
    }
    fn word(&self) -> Font {
        Font {
            family: TEXT_FONT,
            size: (CAPTION + (BODY - CAPTION) * self.open) * self.scale,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        }
    }
    fn words(&self) -> Font {
        Font {
            size: self.size.height * 1.36 * self.scale,
            weight: DWRITE_FONT_WEIGHT_BOLD,
            designator: TIME_DESIGNATOR,
            ..self.word()
        }
    }
    /// Draws it from `left` around the line `middle` at `alpha`, its half-day word at `word` of that. Returns where the
    /// colon's two dots are, the upper one first.
    fn draw(
        &self,
        context: &ID2D1DeviceContext,
        (left, middle): (f32, f32),
        (alpha, word): (f32, f32),
        colon: Colon,
        p: &Palette,
    ) -> Result<Option<[Point; 2]>> {
        let ink = |strength: f32, alpha: f32| {
            text_ink(p, strength, alpha, crate::theme::TextSurface::Body, false)
        };
        let line = |left: f32, middle: f32, width: f32| D2D_RECT_F {
            left,
            right: left + width + self.scale,
            top: middle - 24.0 * self.scale,
            bottom: middle + 24.0 * self.scale,
        };
        if !self.drawn() {
            let at = line(left, middle, self.width);
            draw_text(context, self.time, &self.words(), at, ink(1.0, alpha))?;
            return Ok(None);
        }
        let top = (middle - self.size.height / 2.0 * self.scale).round();
        let color = ink(1.0, alpha).color;
        let mut dots = if colon.lit {
            with_alpha(p.accent, p.ink_alpha(1.0) * alpha)
        } else {
            color
        };
        dots.a *= 1.0 - colon.hidden;
        let at = (left, top);
        let figures = (color, Some(dots));
        numerals::draw(context, self.time, self.size, at, self.scale, figures)?;
        // The word stands beside small figures and on the line of large ones.
        let under = middle + UNDER * self.open * self.scale;
        let from = left + self.figures + self.gap();
        let place = line(from, under, self.width - self.figures);
        let word = ink(SECONDARY, alpha * word);
        draw_text(context, self.half, &self.word(), place, word)?;
        Ok(self
            .size
            .colon(self.time)
            .map(|dots| dots.map(|(x, y)| (left + x * self.scale, top + y * self.scale))))
    }
}

/// The notch's one clock: in the middle of the closed one, and on `page` grown into Now's number or, on any other, its
/// figures alone at the end of the tab row. `alpha` is how much of it shows and `slid` how far that page has slid, in
/// pixels. Returns where its colon is.
pub(super) fn time(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    (page, alpha, slid): (Tab, f32, f32),
    p: &Palette,
) -> Result<Option<[Point; 2]>> {
    let scale = scene.dpi as f32 / 96.0;
    let open = motion::smooth(scene.progress);
    let now = page == Tab::Now;
    let clock = Clock::new(scene.time, if now { open } else { 0.0 }, scale)?;
    let (left, middle, word) = if now {
        let left = body.left + layout::PAD * scale + slid;
        (left, tab_art::FIGURE_MIDDLE, 1.0)
    } else {
        let left = body.right - layout::PAD * scale - clock.figures;
        (left, layout::RAIL_MIDDLE, 1.0 - open)
    };
    let closed = (body.left + body.right - clock.width) / 2.0;
    let at = (
        closed + (left - closed) * open,
        body.top + (closed_line::MIDDLE + (middle - closed_line::MIDDLE) * open) * scale,
    );
    clock.draw(context, at, (alpha, word), scene.colon, p)
}

/// Nuqta's eyes over the notch, on their way out of the clock or back into it; under its edge the mascot's own window
/// shows them.
pub(super) fn flying_dots(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    rect: D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let Some(dots) = scene.colon.dots else {
        return Ok(());
    };
    // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this call.
    unsafe {
        let brush = context.CreateSolidColorBrush(&tint(p.accent_dim(false, 1.0)), None)?;
        for ((x, y), across) in dots {
            let dot = D2D1_ELLIPSE {
                point: Vector2 {
                    X: rect.left + x,
                    Y: rect.top + y,
                },
                radiusX: across / 2.0,
                radiusY: across / 2.0,
            };
            context.FillEllipse(&dot, &brush);
        }
    }
    Ok(())
}
