//! The line every page shares (`design/two-dots`). A count is a row of dots; an amount is one dot that has been pulled.
//! What has happened is full ink, what is to come is faint, and the head between them is lit while it moves by itself.

use super::*;
use crate::theme::LINE;

/// What a line is drawn in.
#[derive(Clone, Copy)]
pub(super) struct Ink {
    pub full: D2D1_COLOR_F,
    pub rest: D2D1_COLOR_F,
    pub head: D2D1_COLOR_F,
}

impl Ink {
    /// The palette's line at the opacity `fade`; `lit` when it moves by itself, or is held.
    pub(super) fn new(p: &Palette, lit: bool, fade: f32) -> Self {
        let (rest, _) = p.track(LINE);
        let faint = p.ink_alpha(LINE);
        Self {
            full: with_alpha(p.ink, fade),
            rest: with_alpha(rest, faint * fade),
            head: with_alpha(if lit { p.accent } else { p.ink }, fade),
        }
    }
}

/// How thick a line is and how wide its head, in DIPs.
pub(super) type Weight = (f32, f32);
/// A slider's line in a popup.
pub(super) const MENU: Weight = (4.0, 14.0);
/// A page's line.
pub(super) const PAGE: Weight = (3.0, 10.0);
/// A load's, in a column.
pub(super) const LOAD: Weight = (3.0, 7.0);
/// Under a dock reading.
pub(super) const DOCK: Weight = (2.5, 6.0);

/// Draws one frame's lines: its context, its scale and the ink.
#[derive(Clone, Copy)]
pub(super) struct Pen<'a> {
    pub context: &'a ID2D1RenderTarget,
    pub scale: f32,
    pub ink: Ink,
}

impl Pen<'_> {
    fn dot(&self, (x, y): (f32, f32), across: f32, color: D2D1_COLOR_F) -> Result<()> {
        let radius = across * self.scale / 2.0;
        let at = D2D_RECT_F {
            left: x - radius,
            top: y - radius,
            right: x + radius,
            bottom: y + radius,
        };
        self.fill(at, color)
    }
    fn fill(&self, rect: D2D_RECT_F, color: D2D1_COLOR_F) -> Result<()> {
        let radius = (rect.right - rect.left).min(rect.bottom - rect.top) / 2.0;
        if radius <= 0.0 || color.a <= 0.0 {
            return Ok(());
        }
        // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this call.
        unsafe {
            let brush = self.context.CreateSolidColorBrush(&color, None)?;
            self.context
                .FillRoundedRectangle(&rounded(rect, radius), &brush);
        }
        Ok(())
    }
    /// One dot pulled from `x` over `width`, `part` of the way (0 to 1). `x`, the middle `y` and `width` are pixels.
    pub(super) fn track(
        &self,
        (x, y, width): (f32, f32, f32),
        part: f32,
        (thick, head): Weight,
    ) -> Result<()> {
        let thick = (thick * self.scale).round().max(1.0);
        let top = (y - thick / 2.0).round();
        let at = x + width * part.clamp(0.0, 1.0);
        let clear = (head / 2.0 + 2.0) * self.scale;
        for (left, right, color) in [
            (x, at - clear, self.ink.full),
            (at + clear, x + width, self.ink.rest),
        ] {
            let bar = D2D_RECT_F {
                left,
                top,
                right,
                bottom: top + thick,
            };
            self.fill(bar, color)?;
        }
        self.dot((at, top + thick / 2.0), head, self.ink.head)
    }
    /// `count` dots `across` wide, the first centred on `x` and `pitch` pixels apart: the first `done` full, the one
    /// at `now` a head.
    pub(super) fn dots(
        &self,
        (x, y): (f32, f32),
        (count, pitch): (usize, f32),
        (across, head): (f32, f32),
        (done, now): (usize, Option<usize>),
    ) -> Result<()> {
        for index in 0..count {
            let (size, color) = if now == Some(index) {
                (head, self.ink.head)
            } else if index < done {
                (across, self.ink.full)
            } else {
                (across, self.ink.rest)
            };
            self.dot((x + pitch * index as f32, y), size, color)?;
        }
        Ok(())
    }
    /// The rounds of a focus session from `x` over `width`: the one it is in (`now`, `part` of the way) is a line, the
    /// others dots, the breaks small dots between them and the long break a short bar at the end.
    pub(super) fn rounds(
        &self,
        (x, y, width): (f32, f32, f32),
        count: usize,
        (now, part): (usize, f32),
    ) -> Result<()> {
        let count = count.max(1);
        let (mut line, mut round, mut pause, mut long) = (60.0, 8.0, 4.0, 16.0);
        // Many rounds shrink together, so that 2 stays between them.
        let wanted = line + (round + pause) * (count - 1) as f32 + long;
        let fit = (width / self.scale / (wanted + 2.0 * (2 * count - 1) as f32)).min(1.0);
        for size in [&mut line, &mut round, &mut pause, &mut long] {
            *size *= fit;
        }
        let sizes = wanted * fit;
        let gap = (width / self.scale - sizes) / (2 * count - 1) as f32;
        let mut at = x;
        for index in 0..count {
            let ink = if index < now {
                self.ink.full
            } else {
                self.ink.rest
            };
            let bar = |left: f32, wide: f32, high: f32| D2D_RECT_F {
                left,
                top: y - high * self.scale / 2.0,
                right: left + wide * self.scale,
                bottom: y + high * self.scale / 2.0,
            };
            let wide = if index == now {
                self.track((at, y, line * self.scale), part, PAGE)?;
                line
            } else {
                self.fill(bar(at, round, round), ink)?;
                round
            };
            at += (wide + gap) * self.scale;
            let rest = if index + 1 == count { long } else { pause };
            self.fill(bar(at, rest, pause), ink)?;
            at += (rest + gap) * self.scale;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::stills::offscreen;
    use crate::theme::Theme;

    /// The line of `part`, its head lit or not, on a 200 by 20 body of `theme`.
    fn line(p: &Palette, part: f32, lit: bool) -> super::super::stills::Shot {
        offscreen((200, 20), p, |context, _| {
            let pen = Pen {
                context,
                scale: 1.0,
                ink: Ink::new(p, lit, 1.0),
            };
            pen.track((10.0, 10.0, 180.0), part, PAGE)
        })
    }

    #[test]
    fn a_line_is_full_behind_its_head_and_faint_ahead_of_it() {
        for theme in [Theme::Classic, Theme::Light] {
            let p = theme.palette();
            let shot = line(&p, 0.5, true);
            assert_eq!(shot.at(50, 10), p.ink, "{theme:?} behind");
            assert_eq!(shot.at(100, 10), p.accent, "{theme:?} head");
            let ahead = shot.at(150, 10);
            assert!(
                ahead != p.ink && ahead != shot.at(150, 2),
                "{theme:?} ahead"
            );
            // The head stands clear of both parts.
            assert_eq!(shot.at(94, 10), shot.at(150, 2), "{theme:?} gap");
            assert_eq!(line(&p, 0.5, false).at(100, 10), p.ink, "{theme:?} still");
        }
    }

    #[test]
    fn a_line_at_either_end_is_only_its_head_and_one_part() {
        let p = Theme::Classic.palette();
        let (start, end) = (line(&p, -1.0, true), line(&p, 2.0, true));
        assert_eq!((start.at(10, 10), end.at(190, 10)), (p.accent, p.accent));
        assert_eq!(end.at(100, 10), p.ink);
        assert!(start.at(100, 10) != p.ink && start.at(100, 10) != (0, 0, 0));
    }

    /// The parts sheet of `design/two-dots`, twice its size: what the pages are built from.
    #[test]
    fn the_parts_are_drawn() {
        for (theme, name) in [(Theme::Classic, "classic"), (Theme::Light, "light")] {
            let p = theme.palette();
            let shot = offscreen((1520, 1240), &p, |context, _| {
                let ink = with_alpha(p.ink, 1.0);
                let lamp = Some(with_alpha(p.accent, 1.0));
                let mut y = 20.0;
                for size in [numerals::LARGE, numerals::MEDIUM, numerals::SMALL] {
                    let text = "0123456789 12:45 5/8 86% 24\u{b0} -3 +2 1.2";
                    let wide = numerals::draw(context, text, size, (20.0, y), 2.0, (ink, lamp))?;
                    assert!((wide - size.width(text) * 2.0).abs() < 0.1);
                    y += size.height * 2.0 + 24.0;
                }
                let pen = |lit| Pen {
                    context,
                    scale: 2.0,
                    ink: Ink::new(&p, lit, 1.0),
                };
                let width = 352.0;
                pen(true).track((20.0, y, width), 0.84, PAGE)?;
                pen(false).track((420.0, y, 176.0), 0.12, LOAD)?;
                pen(true).track((1310.0, y, 68.0), 0.38, DOCK)?;
                y += 50.0;
                pen(true).dots((24.0, y), (24, 344.0 / 23.0), (3.0, 8.0), (3, Some(3)))?;
                pen(true).dots((420.0, y), (33, 11.0), (3.2, 9.0), (11, Some(11)))?;
                pen(true).rounds((800.0, y, width), 4, (1, 0.7))?;
                pen(true).rounds((1160.0, y, width), 4, (0, 0.4))?;
                y += 40.0;
                for (row, size) in [36.0, 72.0].into_iter().enumerate() {
                    let across = 1480.0 / if row == 0 { 24.0 } else { 18.0 };
                    let mut x = 20.0;
                    for (index, &glyph) in glyphs::ALL.iter().enumerate() {
                        if x + size > 1500.0 {
                            x = 20.0;
                            y += size + 16.0;
                        }
                        let square = pixel_square(x, y, size);
                        let lit = lamp.filter(|_| index % 2 == 0);
                        glyphs::draw_lit(context, square, glyph, ink, lit)?;
                        x += across;
                    }
                    y += size + 24.0;
                }
                Ok(())
            });
            shot.still(&format!("parts-{name}"));
            assert!(
                shot.pixels
                    .chunks(4)
                    .any(|c| c[2] == p.accent.0 && c[1] == p.accent.1)
            );
        }
    }
}
