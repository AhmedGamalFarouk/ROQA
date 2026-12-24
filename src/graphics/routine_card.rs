//! A row of a routine's card (`dock_menu::routine_card`): the count of its steps, a step and what it is set to, or a
//! button.
use super::*;
use crate::{dock_menu::RoutineRow, edge::ListRow, routine::Step};

pub(super) fn draw(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    row: &ListRow,
    part: RoutineRow,
    hovered: bool,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let px = |dips: f32| dips * scale;
    let body = crate::theme::TextSurface::Body;
    let ink = text_ink(p, STRONG, 1.0, body, false);
    let font = |weight, align| Font {
        family: TEXT_FONT,
        size: px(LABEL),
        weight,
        designator: 1.0,
        align,
    };
    let bold = font(DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
    let line = |left: f32, top: f32| D2D_RECT_F {
        left: cell.left + px(left),
        top: cell.top + px(top),
        right: cell.right - px(16.0),
        bottom: cell.top + px(top + 20.0),
    };
    let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
    match part {
        RoutineRow::Count(steps) => {
            let at = (cell.left + px(16.0), cell.top + px(14.0));
            let figure = steps.to_string();
            numerals::draw(
                context,
                &figure,
                numerals::CARD,
                at,
                scale,
                (ink.color, None),
            )?;
            draw_text(context, row.name, &bold, line(58.0, 28.0), ink)
        }
        RoutineRow::Shown(step) => {
            let (name, value) = row.name.split_once('\t').unwrap_or((row.name, ""));
            let glyph = match step {
                Step::Apps => Glyph::Apps,
                Step::Output => Glyph::Headphones,
                Step::Volume => Glyph::Speaker,
                Step::Brightness => Glyph::Sun,
                Step::Awake => Glyph::Awake,
                Step::Timer => Glyph::Timer,
                Step::Theme => Glyph::Theme,
            };
            let quiet = text_ink(p, SECONDARY, 1.0, body, false);
            let place = pixel_square(cell.left + px(16.0), cell.top + px(9.0), px(18.0));
            glyphs::draw(context, place, glyph, quiet.color)?;
            let regular = font(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
            draw_text(context, name, &regular, line(46.0, 8.0), ink)?;
            draw_text(context, value, &bold, line(162.0, 8.0), ink)
        }
        _ => {
            // Run is the card's one ink button.
            let main = part == RoutineRow::Run;
            let colour = if main {
                let fill = tint((p.main_button().0, 1.0));
                let alpha = if hovered { 1.0 } else { 0.92 };
                // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this call.
                unsafe {
                    let brush =
                        context.CreateSolidColorBrush(&D2D1_COLOR_F { a: alpha, ..fill }, None)?;
                    context.FillRoundedRectangle(&shape, &brush);
                }
                TextPaint::from(tint((p.main_button().1, 1.0)))
            } else {
                face::surface(
                    context,
                    p,
                    &shape,
                    (0.09, crate::theme::Stand::Rest),
                    (1.0, scale),
                )?;
                if hovered {
                    face::wash(context, p, &shape, (p.ink, HOVER), (1.0, scale))?;
                }
                ink
            };
            let centred = font(DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER);
            draw_text(context, row.name, &centred, cell, colour)
        }
    }
}
