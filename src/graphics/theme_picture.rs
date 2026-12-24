//! The theme page's pictures (`design/two-dots`, "Card / Themes"): a small screen with the theme's notch, and Nuqta
//! hanging from it, awake only on the theme in use. Its name stands under it.
use super::*;
use crate::theme::Theme;

/// The screen behind the small notch.
const WALL: crate::theme::Rgb = (0x6b, 0x78, 0x85);
/// The screen's height, its corner and the notch across its top, in DIPs.
const SCREEN: f32 = 60.0;
const CORNER: f32 = 16.0;
const NOTCH: f32 = 16.0;
/// Where Nuqta's drop hangs from in the screen, and its outline from there.
const HANG: (f32, f32) = (17.0, 12.0);
const DROP: &str = "M0 0L0 4C7.4 4 10.6 6.2 10.8 10C11 13 8 15 8 20.2C8 28.4 14.4 34 23 34\
                    C31.6 34 38 28.4 38 20.2C38 15 35 13 35.2 10C35.4 6.2 38.6 4 46 4L46 0Z";

/// How Nuqta's eyes look: asleep, peeking at the pointer, or awake.
#[derive(Clone, Copy)]
enum Eyes {
    Shut,
    Low,
    Open,
}

pub(super) fn draw(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    (name, theme): (&str, Theme),
    (chosen, hover): (bool, bool),
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let px = |dips: f32| dips * scale;
    let screen = D2D_RECT_F {
        bottom: cell.top + px(SCREEN),
        ..cell
    };
    let shape = rounded(screen, px(CORNER));
    let shown = theme.palette();
    let body = shown.body;
    // Solid: the notch and the drop overlap, and a glass body would darken there.
    let body = tint(((body.0, body.1, body.2), 1.0));
    // SAFETY: live draw context between BeginDraw/EndDraw; brushes and geometry are scoped to this call, and the clip
    // is popped before it returns.
    unsafe {
        let wall = context.CreateSolidColorBrush(&tint((WALL, 1.0)), None)?;
        context.FillRoundedRectangle(&shape, &wall);
        let brush = context.CreateSolidColorBrush(&body, None)?;
        // The notch: the screen's top edge, its corners with it.
        let top = D2D_RECT_F {
            bottom: screen.top + px(NOTCH),
            ..screen
        };
        context.PushAxisAlignedClip(&top, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        context.FillRoundedRectangle(&shape, &brush);
        context.PopAxisAlignedClip();
        let at = |x: f32, y: f32| (screen.left + px(HANG.0 + x), screen.top + px(HANG.1 + y));
        let mut segments = Vec::new();
        glyphs::parse(DROP, |segment| {
            use glyphs::Seg;
            segments.push(match segment {
                Seg::M(x, y) => {
                    let (x, y) = at(x, y);
                    Seg::M(x, y)
                }
                Seg::L(x, y) => {
                    let (x, y) = at(x, y);
                    Seg::L(x, y)
                }
                Seg::C(a, b, c, d, x, y) => {
                    let ((a, b), (c, d), (x, y)) = (at(a, b), at(c, d), at(x, y));
                    Seg::C(a, b, c, d, x, y)
                }
                other => other,
            });
        });
        let drop =
            glyphs::path_geometry(&context.GetFactory()?, segments, D2D1_FIGURE_BEGIN_FILLED)?;
        context.FillGeometry(&drop, &brush, None);
        let lamp = context.CreateSolidColorBrush(&tint((shown.accent, 1.0)), None)?;
        let eyes = match (chosen, hover) {
            (true, _) => Eyes::Open,
            (false, true) => Eyes::Low,
            (false, false) => Eyes::Shut,
        };
        for side in [0.0, 12.0] {
            let eye = |x: f32, y: f32, width: f32, height: f32| {
                let (left, top) = at(x + side, y);
                D2D_RECT_F {
                    left,
                    top,
                    right: left + px(width),
                    bottom: top + px(height),
                }
            };
            match eyes {
                Eyes::Shut => {
                    let bar = eye(13.4, 19.3, 7.2, 2.4);
                    context.FillRoundedRectangle(&rounded(bar, px(1.2)), &lamp);
                }
                Eyes::Low => {
                    context.PushAxisAlignedClip(
                        &eye(13.8, 20.1, 6.4, 3.4),
                        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    );
                    let whole = eye(13.8, 17.1, 6.4, 6.4);
                    context.FillRoundedRectangle(&rounded(whole, px(3.2)), &lamp);
                    context.PopAxisAlignedClip();
                }
                Eyes::Open => {
                    let dot = eye(14.0, 17.5, 6.0, 6.0);
                    context.FillRoundedRectangle(&rounded(dot, px(3.0)), &lamp);
                }
            }
        }
    }
    if hover && p.high_contrast.is_some() {
        face::wash(context, p, &shape, (p.ink, HOVER), (1.0, scale))?;
    }
    let font = Font {
        family: TEXT_FONT,
        size: px(BODY),
        weight: if chosen {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        },
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    let under = D2D_RECT_F {
        top: screen.bottom + px(4.0),
        ..cell
    };
    let alpha = if chosen { 1.0 } else { SECONDARY };
    let ink = text_ink(p, alpha, 1.0, crate::theme::TextSurface::Body, false);
    draw_text(context, name, &font, under, ink)
}

/// The words beside the last picture.
pub(super) fn note(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let font = Font {
        family: TEXT_FONT,
        size: BODY * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let ink = text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false);
    let words = ["Press one to wake it.", "Everything changes at once."];
    for (line, words) in words.into_iter().enumerate() {
        let top = cell.top + line as f32 * 16.0 * scale;
        let rect = D2D_RECT_F {
            top,
            bottom: top + 16.0 * scale,
            ..cell
        };
        draw_text(context, words, &font, rect, ink)?;
    }
    Ok(())
}
