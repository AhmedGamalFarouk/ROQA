//! A plain list row: a device, a stack's file, a folder member, or a mixer app with its level.
use super::{
    lines::{Ink, PAGE, Pen},
    *,
};

pub(super) fn draw(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    row: &ListRow,
    hovered: bool,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let font = Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let dot = 6.0 * scale;
    let (left, middle) = (
        cell.left + TEXT_INSET as f32 * scale,
        (cell.top + cell.bottom) / 2.0,
    );
    // A mixer row is a capsule slider: the track, and the level filled in the accent.
    if let Some((percent, muted)) = row.level {
        let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
        // off-ladder: a mixer level track needs to read against its Lamp fill
        let label = p.text_ink(STRONG, 1.0, crate::theme::TextSurface::Hover, false);
        let (wash, track) = p.level(0.40, 0.30, label);
        draw_track(context, p, &shape, track)?;
        let width = (cell.right - cell.left) * f32::from(percent.min(100)) / 100.0;
        if width >= 1.0 {
            let fill = D2D_RECT_F {
                right: cell.left + width,
                ..cell
            };
            // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this draw.
            unsafe {
                let (color, _) = p.accent_dim(muted, 0.40);
                let brush = context.CreateSolidColorBrush(&with_alpha(color, wash), None)?;
                context.FillRoundedRectangle(
                    &rounded(fill, ((cell.bottom - cell.top) / 2.0).min(width / 2.0)),
                    &brush,
                );
            }
        }
    }
    if row.grid {
        return grid(context, cell, row, hovered, scale, p);
    }
    if let Some(part) = row.routine {
        return super::routine_card::draw(context, cell, row, part, hovered, scale, p);
    }
    if let Some((right, part)) = row.gauge {
        return gauge(context, cell, row, (right, part), hovered, scale, p);
    }
    if row.heading {
        let quiet = text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false);
        let text = D2D_RECT_F {
            left: cell.left + 12.0 * scale,
            ..cell
        };
        let small = Font {
            size: BODY * scale,
            ..font
        };
        return draw_text(context, row.name, &small, text, quiet);
    }
    if hovered {
        let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
        // High contrast draws the outline alone, so a level under it still shows.
        face::wash(context, p, &shape, (p.ink, HOVER), (1.0, scale))?;
    }
    if row.current {
        let shape = D2D_RECT_F {
            left,
            top: middle - dot / 2.0,
            right: left + dot,
            bottom: middle + dot / 2.0,
        };
        // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this draw.
        unsafe {
            let brush = context.CreateSolidColorBrush(&tint(p.accent_dim(false, 1.0)), None)?;
            context.FillRoundedRectangle(&rounded(shape, dot / 2.0), &brush);
        }
    }
    if let Some(percent) = row.bar {
        limit_row::paint(context, p, cell, row.name, Some(percent), scale)?;
        return Ok(());
    }
    // Only a marked row keeps room for its dot; the others start on the inset.
    let mut text = D2D_RECT_F {
        left: if row.current {
            left + dot + 8.0 * scale
        } else {
            left
        },
        right: cell.right - 8.0 * scale,
        ..cell
    };
    if let Some(glyph) = row.glyph {
        let ink = text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Hover, false);
        let side = 18.0 * scale;
        let place = pixel_square(cell.left + 12.0 * scale, middle - side / 2.0, side);
        glyphs::draw(context, place, glyph, ink.color)?;
        text.left = cell.left + 42.0 * scale;
    // A mixer or stack row keeps room for its icon while the icon is still on its way.
    } else if row.icon.is_some() || row.level.is_some() || row.room {
        let side = 20.0 * scale;
        if let Some(pixels) = row.icon {
            // Whole pixels: a bitmap drawn on a half pixel is resampled, which looks soft.
            let frame = pixel_square(left, middle - side / 2.0, side.round());
            let muted = row.level.is_some_and(|(_, muted)| muted);
            // SAFETY: live draw context between BeginDraw/EndDraw; the bitmap is scoped to this draw.
            unsafe {
                context.DrawBitmap(
                    &upload(context, pixels)?,
                    Some(&frame),
                    if muted { 0.40 } else { 1.0 },
                    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                );
            }
        }
        text.left = left + side + 8.0 * scale;
    }
    if let Some((percent, muted)) = row.level {
        text.right = cell.right - MIX_PERCENT as f32 * scale;
        let label = if muted {
            "Muted".to_owned()
        } else {
            format!("{percent}%")
        };
        let digits = D2D_RECT_F {
            left: text.right,
            right: cell.right - 14.0 * scale,
            ..cell
        };
        let trailing = Font {
            align: DWRITE_TEXT_ALIGNMENT_TRAILING,
            ..font
        };
        let edge = cell.left + (cell.right - cell.left) * f32::from(percent.min(100)) / 100.0;
        return face::over_level(context, p, cell, edge, |p| {
            let ink = text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Hover, false);
            draw_text(context, &label, &trailing, digits, ink)?;
            draw_text(context, row.name, &font, text, ink)
        });
    }
    let ink = text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Hover, false);
    if let Some(detail) = row.detail {
        // The name keeps under half the row, the value the rest. An action's shortcut is smaller than a value.
        let middle = cell.left + (cell.right - cell.left) * 0.45;
        let (size, inset) = if row.glyph.is_some() {
            (BODY, 6.0)
        } else {
            (LABEL, 0.0)
        };
        let value = D2D_RECT_F {
            left: middle,
            right: text.right - inset * scale,
            ..text
        };
        text.right = middle;
        let trailing = Font {
            size: size * scale,
            align: DWRITE_TEXT_ALIGNMENT_TRAILING,
            ..font
        };
        let quiet = text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Hover, false);
        draw_text(context, detail, &trailing, value, quiet)?;
    }
    draw_text(context, row.name, &font, text, ink)
}

/// A folder popup's cell: its name, or an app's icon or the pencil alone, centred.
fn grid(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    row: &ListRow,
    hovered: bool,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let ink = text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Body, false);
    if row.heading {
        let font = Font {
            family: TEXT_FONT,
            size: LABEL * scale,
            weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        if let Some(value) = row.detail {
            let quiet = text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false);
            reading(context, value, cell, (quiet, quiet), scale)?;
        }
        return draw_text(context, row.name, &font, cell, ink);
    }
    // The eject button shows its disc at rest.
    let button = row.glyph == Some(Glyph::Eject);
    if hovered || button {
        let radius = if button { 18.0 } else { 16.0 };
        let shape = rounded(cell, radius * scale);
        let alpha = if hovered && button { SELECTED } else { HOVER };
        face::wash(context, p, &shape, (p.ink, alpha), (1.0, scale))?;
    }
    let centred = |side: f32| {
        pixel_square(
            (cell.left + cell.right - side) / 2.0,
            (cell.top + cell.bottom - side) / 2.0,
            side.round(),
        )
    };
    if let Some(glyph) = row.glyph {
        return glyphs::draw(context, centred(18.0 * scale), glyph, ink.color);
    }
    if let Some(pixels) = row.icon {
        // SAFETY: live draw context between BeginDraw/EndDraw; the bitmap is scoped to this draw.
        unsafe {
            context.DrawBitmap(
                &upload(context, pixels)?,
                Some(&centred(40.0 * scale)),
                1.0,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
        }
    }
    Ok(())
}

/// A drive's or a device's row: its icon, name and figure, over its line. Without a line (the Recycle Bin, a note)
/// it is one line.
fn gauge(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    row: &ListRow,
    (right, part): (&str, Option<u8>),
    hovered: bool,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let px = |dips: f32| dips * scale;
    let ink = text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Body, false);
    let quiet = text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false);
    let font = |size, align| Font {
        family: TEXT_FONT,
        size: px(size),
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align,
    };
    if hovered {
        let shape = rounded(cell, px(16.0));
        face::wash(context, p, &shape, (p.ink, HOVER), (1.0, scale))?;
    }
    // A row that gave room to an eject button ends closer to it.
    let short = cell.right - cell.left < px(280.0);
    let end = cell.right - px(if short { 6.0 } else { 16.0 });
    let top = if part.is_none() {
        (cell.top + cell.bottom) / 2.0 - px(10.0)
    } else {
        cell.top + px(6.0)
    };
    if let Some(glyph) = row.glyph {
        let middle = if part.is_none() {
            top + px(10.0)
        } else {
            cell.top + px(24.0)
        };
        let place = pixel_square(cell.left + px(16.0), middle - px(9.0), px(18.0));
        glyphs::draw(context, place, glyph, ink.color)?;
    }
    let line = D2D_RECT_F {
        left: cell.left + px(46.0),
        top,
        right: end,
        bottom: top + px(20.0),
    };
    let name = D2D_RECT_F {
        right: end - px(if right.is_empty() { 0.0 } else { 80.0 }),
        ..line
    };
    let leading = font(LABEL, DWRITE_TEXT_ALIGNMENT_LEADING);
    draw_text(context, row.name, &leading, name, ink)?;
    reading(context, right, line, (ink, quiet), scale)?;
    let Some(part) = part else { return Ok(()) };
    let mut ink = Ink::new(p, false, 1.0);
    // A device nearly empty says so with its head.
    if right.ends_with('%') && part <= NEARLY_EMPTY && p.high_contrast.is_none() {
        ink.head = tint((RED, 1.0));
    }
    Pen {
        context,
        scale,
        ink,
    }
    .track(
        (line.left, cell.top + px(35.0), end - line.left),
        f32::from(part.min(100)) / 100.0,
        PAGE,
    )
}

/// What stands at the right end of `line`: a percent in ROQA's own figures, or words, each in its ink.
fn reading(
    context: &ID2D1DeviceContext,
    value: &str,
    line: D2D_RECT_F,
    (figures, words): (TextPaint, TextPaint),
    scale: f32,
) -> Result<()> {
    if value.ends_with('%') {
        let size = numerals::SMALL;
        let at = (
            line.right - size.width(value) * scale,
            (line.top + line.bottom - size.height * scale) / 2.0,
        );
        numerals::draw(context, value, size, at, scale, (figures.color, None))?;
        return Ok(());
    }
    let font = Font {
        family: TEXT_FONT,
        size: BODY * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_TRAILING,
    };
    draw_text(context, value, &font, line, words)
}

/// The percent a device's head turns red at, and that red (`design/two-dots`).
const NEARLY_EMPTY: u8 = 20;
const RED: crate::theme::Rgb = (0xff, 0x8a, 0x7c);
