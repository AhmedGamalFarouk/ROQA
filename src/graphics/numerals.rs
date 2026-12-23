//! ROQA's own numerals (`design/two-dots`): each figure is one stroke of the round pen that draws the name, on a box 20
//! high, and a colon is two dots. Any number of 11 DIPs and up is set in these; smaller ones stay in Segoe.

use super::*;

/// The height every figure is drawn on.
const BOX: f32 = 20.0;
/// How far down a colon's two dots are, as shares of the height.
const COLON: [f32; 2] = [0.31, 0.73];

/// How large a number is, in DIPs: its height, the pen and the gap between figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub height: f32,
    pub pen: f32,
    pub gap: f32,
}

const fn size(height: f32, pen: f32, gap: f32) -> Size {
    Size { height, pen, gap }
}
/// Beside text, and on the closed notch.
pub(super) const SMALL: Size = size(11.0, 2.0, 1.6);
/// A dock reading, a timer's length.
pub(super) const MEDIUM: Size = size(16.0, 2.5, 2.4);
/// A dock card's number.
pub(super) const CARD: Size = size(32.0, 4.4, 4.2);
/// A page's number.
pub(super) const LARGE: Size = size(25.0, 3.6, 3.4);

impl Size {
    fn unit(self) -> f32 {
        (self.height - self.pen) / BOX
    }
    /// A colon's or a point's dot.
    fn dot(self) -> f32 {
        (self.pen * 1.28).max(2.0)
    }
    fn advance(self, figure: char) -> f32 {
        match figure {
            ':' | '.' | ',' => self.dot(),
            ' ' => self.height * 0.25,
            _ => drawing(figure).map_or(0.0, |(width, _)| width * self.unit() + self.pen),
        }
    }
    /// The width of `text` in DIPs.
    pub(super) fn width(self, text: &str) -> f32 {
        let figures: f32 = text.chars().map(|c| self.advance(c) + self.gap).sum();
        (figures - self.gap).max(0.0)
    }
}

impl Size {
    /// The middles of the two dots of the colon in `text`, in DIPs from its top left corner; `None` without one.
    pub(super) fn colon(self, text: &str) -> Option<[(f32, f32); 2]> {
        let before = &text[..text.find(':')?];
        let gap = if before.is_empty() { 0.0 } else { self.gap };
        let x = self.width(before) + gap + self.dot() / 2.0;
        Some(COLON.map(|part| (x, self.height * part)))
    }
}

/// Whether every character of `text` has a figure.
pub(super) fn draws(text: &str) -> bool {
    text.chars()
        .all(|c| matches!(c, ':' | '.' | ',' | ' ') || drawing(c).is_some())
}

/// A figure's width and its centre line, on a box 20 high.
fn drawing(figure: char) -> Option<(f32, &'static str)> {
    Some(match figure {
        '0' => (
            12.0,
            "M6 0C10 0 12 3.8 12 10C12 16.2 10 20 6 20C2 20 0 16.2 0 10C0 3.8 2 0 6 0Z",
        ),
        '1' => (6.4, "M.4 4.6C3 3.8 5 2.2 6 0V20"),
        '2' => (
            11.4,
            "M.6 5.4C.8 2.2 3 0 6 0C9 0 11 2.1 11 5C11 9.4 6 12.6 .4 20H11.4",
        ),
        '3' => (
            11.6,
            "M.8 3C2 1.1 3.8 0 6 0C8.9 0 10.9 1.9 10.9 4.7C10.9 7.5 8.8 9.3 5.4 9.3C9.2 9.3 11.6 11.4 11.6 14.6C11.6 17.8 9.2 20 5.9 20C3.2 20 1 18.7 .2 16.3",
        ),
        '4' => (12.4, "M9.2 20V0L0 13.8H12.4"),
        '5' => (
            11.8,
            "M10.8 0H2.5L1.3 8.9C2.5 8 4.1 7.4 5.9 7.4C9.4 7.4 11.8 10 11.8 13.6C11.8 17.4 9.3 20 5.7 20C3.1 20 1 18.8 0 16.8",
        ),
        '6' => (
            12.0,
            "M9.6 0C4.6 3.6 0 8.6 0 14C0 17.5 2.5 20 6 20C9.5 20 12 17.5 12 14C12 10.5 9.5 8 6 8C3.1 8 .9 9.8 .2 12.4",
        ),
        '7' => (11.4, "M0 0H11.4C7.6 5.6 4.8 12.4 4 20"),
        '8' => (
            12.0,
            "M6 9.2C3 9.2 1 7.3 1 4.6C1 1.9 3 0 6 0C9 0 11 1.9 11 4.6C11 7.3 9 9.2 6 9.2C2.6 9.2 0 11.4 0 14.6C0 17.8 2.5 20 6 20C9.5 20 12 17.8 12 14.6C12 11.4 9.4 9.2 6 9.2Z",
        ),
        '9' => (
            12.0,
            "M2.4 20C7.4 16.4 12 11.4 12 6C12 2.5 9.5 0 6 0C2.5 0 0 2.5 0 6C0 9.5 2.5 12 6 12C8.9 12 11.1 10.2 11.8 7.6",
        ),
        '/' => (7.6, "M7.6 0L0 20"),
        '%' => (13.0, "M12.4 0L.6 20"),
        '-' | '\u{2212}' => (7.0, "M0 11H7"),
        '+' => (9.0, "M4.5 6.5V15.5M0 11H9"),
        '\u{b0}' => (5.0, "M2.6 0A2.6 2.6 0 1 1 2.6 5.2A2.6 2.6 0 1 1 2.6 0Z"),
        _ => return None,
    })
}

/// Draws `text` with its top left corner at (`x`, `y`) in pixels and returns its width in pixels. `lit` colours the
/// colon's two dots, or the one point. A character without a figure is left out.
pub(super) fn draw(
    context: &ID2D1RenderTarget,
    text: &str,
    size: Size,
    (x, y): (f32, f32),
    scale: f32,
    (ink, lit): (D2D1_COLOR_F, Option<D2D1_COLOR_F>),
) -> Result<f32> {
    let y = y.round();
    let (unit, pen) = (size.unit() * scale, size.pen * scale);
    // SAFETY: live draw context between BeginDraw/EndDraw; the brushes are scoped to this call and the transform is
    // put back after every figure.
    unsafe {
        let brush = context.CreateSolidColorBrush(&ink, None)?;
        let colon = context.CreateSolidColorBrush(&lit.unwrap_or(ink), None)?;
        let mut before = Matrix3x2::identity();
        context.GetTransform(&mut before);
        let dot = |x: f32, y: f32, across: f32, brush: &ID2D1SolidColorBrush| {
            let radius = across / 2.0;
            let ellipse = D2D1_ELLIPSE {
                point: Vector2 { X: x, Y: y },
                radiusX: radius,
                radiusY: radius,
            };
            context.FillEllipse(&ellipse, brush);
        };
        let mut left = x;
        for figure in text.chars() {
            let across = size.dot() * scale;
            let height = size.height * scale;
            match figure {
                ':' => {
                    for part in COLON {
                        dot(left + across / 2.0, y + height * part, across, &colon);
                    }
                }
                '.' | ',' => dot(
                    left + across / 2.0,
                    y + height - across / 2.0,
                    across,
                    &colon,
                ),
                _ => {
                    if let Some((_, path)) = drawing(figure) {
                        let (shape, style) = glyphs::figure(context, figure, path)?;
                        let place = Matrix3x2::translation(left + pen / 2.0, y + pen / 2.0);
                        context.SetTransform(&(Matrix3x2::scale(unit, unit) * place * before));
                        context.DrawGeometry(&shape, &brush, pen / unit, &style);
                        context.SetTransform(&before);
                    }
                    if figure == '%' {
                        let across = across * 1.2;
                        let width = size.advance(figure) * scale;
                        dot(left + across * 0.5, y + height * 0.27, across, &brush);
                        dot(
                            left + width - across * 0.5,
                            y + height * 0.73,
                            across,
                            &brush,
                        );
                    }
                }
            }
            left += (size.advance(figure) + size.gap) * scale;
        }
        Ok((left - size.gap * scale - x).max(0.0))
    }
}

/// How wide the name is at `x_height`.
pub(super) fn wordmark_width(x_height: f32) -> f32 {
    x_height / 48.0 * 216.5
}

/// The name, drawn by the same pen: r, o, q and a on their centre lines with an x-height of 48, and two dots over
/// the q, lit (`design/two-dots`, "The story of the q"). (`x`, `y`) is its top left and `x_height` is in pixels.
pub(super) fn wordmark(
    context: &ID2D1RenderTarget,
    (x, y): (f32, f32),
    x_height: f32,
    (ink, dot): (D2D1_COLOR_F, D2D1_COLOR_F),
) -> Result<()> {
    const PEN: f32 = 11.0;
    const LETTERS: [(char, f32, &str); 4] = [
        ('r', 0.0, "M0 48V17C0 6.5 6.5 0 16 0"),
        ('o', 30.5, "M48 24A24 24 0 1 1 0 24A24 24 0 1 1 48 24Z"),
        (
            'q',
            94.0,
            "M48 24A24 24 0 1 1 0 24A24 24 0 1 1 48 24ZM48 24V70",
        ),
        (
            'a',
            157.5,
            "M48 24A24 24 0 1 1 0 24A24 24 0 1 1 48 24ZM48 24V48",
        ),
    ];
    let u = x_height / 48.0;
    // SAFETY: live draw context between BeginDraw/EndDraw; the brushes are scoped to this call and the transform is
    // put back after the letters.
    unsafe {
        let brush = context.CreateSolidColorBrush(&ink, None)?;
        let mut before = Matrix3x2::identity();
        context.GetTransform(&mut before);
        for (letter, at, path) in LETTERS {
            let (shape, style) = glyphs::figure(context, letter, path)?;
            let place =
                Matrix3x2::translation(x + (PEN / 2.0 + at) * u, y + (PEN / 2.0 + 24.0) * u);
            context.SetTransform(&(Matrix3x2::scale(u, u) * place * before));
            context.DrawGeometry(&shape, &brush, PEN, &style);
        }
        context.SetTransform(&before);
        let brush = context.CreateSolidColorBrush(&dot, None)?;
        let radius = 7.25 * u;
        for centre in [106.0, 130.0] {
            let ellipse = D2D1_ELLIPSE {
                point: Vector2 {
                    X: x + (PEN / 2.0 + centre) * u,
                    Y: y + radius,
                },
                radiusX: radius,
                radiusY: radius,
            };
            context.FillEllipse(&ellipse, &brush);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_as_wide_as_its_figures_and_the_gaps_between_them() {
        assert_eq!(LARGE.width(""), 0.0);
        let one = LARGE.width("1");
        assert!((LARGE.width("11") - (2.0 * one + LARGE.gap)).abs() < 1e-4);
        // The box the design draws "3:27" on, to the nearest DIP.
        assert_eq!(LARGE.width("3:27").round(), 62.0);
        assert_eq!(SMALL.width("3:27").round(), 29.0);
    }

    #[test]
    fn every_figure_a_page_shows_is_drawn_inside_its_box() {
        for text in [
            "0123456789",
            "12:45",
            "5/8",
            "-3\u{b0}",
            "+2",
            "86%",
            "1.2",
            "1 024",
        ] {
            assert!(draws(text), "{text}");
        }
        assert!(!draws("12 h"));
        for figure in "0123456789/%-+\u{b0}".chars() {
            let (width, path) = drawing(figure).expect("a figure");
            glyphs::parse(path, |segment| {
                use glyphs::Seg::{A, C, L, M};
                if let M(x, y) | L(x, y) | A(_, _, _, x, y) | C(_, _, _, _, x, y) = segment {
                    assert!((-0.1..=width + 0.3).contains(&x), "{figure}: {x}");
                    assert!((0.0..=BOX).contains(&y), "{figure}: {y}");
                }
            });
        }
    }
}
