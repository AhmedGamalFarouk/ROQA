//! The Limits popup's rows (`cook/design/limits-icons-polish.md` A, `limits-rework.md`): a limit row is the
//! label and the used percent over a thin capsule bar (the fill is a capsule of the track's own height, so it
//! never leaves the track); a window awaiting its update is the label over a bare track; a tool's header is
//! its name and one caption; the Refresh row is a full-width capsule.

use super::*;
use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_MEDIUM;

/// Paints one limit row in `cell` (a 34 DIP list row): `label` leading, `percent` trailing, the bar under them.
/// With no percent the window awaits its update: the label and a bare, fainter track, no number.
pub(super) fn paint(
    context: &ID2D1DeviceContext,
    p: &Palette,
    cell: D2D_RECT_F,
    label: &str,
    percent: Option<u8>,
    scale: f32,
) -> Result<()> {
    let (left, right) = (
        (cell.left + 12.0 * scale).round(),
        (cell.right - 12.0 * scale).round(),
    );
    let top = cell.top + 4.0 * scale;
    let digits = D2D_RECT_F {
        left: right - 40.0 * scale,
        top,
        right,
        bottom: top + 18.0 * scale,
    };
    let font = |weight, align| Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight,
        designator: 1.0,
        align,
    };
    draw_text(
        context,
        label,
        &font(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING),
        D2D_RECT_F {
            left,
            right: digits.left - 8.0 * scale,
            ..digits
        },
        text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false),
    )?;
    // Segoe UI Variable's default figures are tabular, so the percents line up.
    if let Some(percent) = percent {
        draw_text(
            context,
            &format!("{percent}%"),
            &font(DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_TRAILING),
            digits,
            text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Body, false),
        )?;
    }
    let height = (4.0 * scale).round();
    let bar_top = (cell.top + 23.0 * scale).round();
    let track = D2D_RECT_F {
        left,
        top: bar_top,
        right,
        bottom: bar_top + height,
    };
    let faint = if percent.is_some() { SELECTED } else { RAISED };
    draw_track(
        context,
        p,
        &rounded(track, height / 2.0),
        p.ink_alpha(faint),
    )?;
    let Some(percent) = percent.filter(|&percent| percent > 0) else {
        return Ok(());
    };
    let span = right - left;
    let width = (span * f32::from(percent.min(100)) / 100.0)
        .round()
        .clamp(height, span);
    let fill = D2D_RECT_F {
        right: left + width,
        ..track
    };
    // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this draw.
    unsafe {
        let brush = context.CreateSolidColorBrush(&tint(p.accent_dim(false, 1.0)), None)?;
        context.FillRoundedRectangle(&rounded(fill, height / 2.0), &brush);
    }
    Ok(())
}

/// A tool's header in `cell`: its name leading, its caption trailing ("name\tcaption").
pub(super) fn head(
    context: &ID2D1DeviceContext,
    p: &Palette,
    cell: D2D_RECT_F,
    text: &str,
    scale: f32,
) -> Result<()> {
    let (name, caption) = text.split_once('\t').unwrap_or((text, ""));
    let line = D2D_RECT_F {
        left: (cell.left + 12.0 * scale).round(),
        right: (cell.right - 12.0 * scale).round(),
        ..cell
    };
    let font = |size, weight, align| Font {
        family: TEXT_FONT,
        size: size * scale,
        weight,
        designator: 1.0,
        align,
    };
    draw_text(
        context,
        name,
        &font(
            13.0,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        ),
        line,
        text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Body, false),
    )?;
    draw_text(
        context,
        caption,
        &font(
            12.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        ),
        line,
        text_ink(p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false),
    )
}

/// The Refresh row in `cell`: a faint capsule, the refresh glyph and the text (ink only); a neutral wash
/// under the pointer. While a read runs it is dimmer and ignores the pointer.
pub(super) fn refresh(
    context: &ID2D1DeviceContext,
    p: &Palette,
    cell: D2D_RECT_F,
    (text, busy, hover): (&str, bool, bool),
    scale: f32,
) -> Result<()> {
    let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
    let ink = |alpha: f32| tint(p.ink_dim(false, if busy { alpha * 0.45 } else { alpha }));
    // SAFETY: live draw context between BeginDraw/EndDraw; the brushes are scoped to this draw.
    unsafe {
        let rest = context.CreateSolidColorBrush(&ink(RAISED), None)?;
        context.FillRoundedRectangle(&shape, &rest);
        if hover && !busy {
            let wash = context.CreateSolidColorBrush(&tint(p.ink_dim(false, HOVER)), None)?;
            context.FillRoundedRectangle(&shape, &wash);
        }
    }
    let middle = (cell.top + cell.bottom) / 2.0;
    let side = 16.0 * scale;
    glyphs::draw(
        context,
        pixel_square(cell.left + 12.0 * scale, middle - side / 2.0, side),
        Glyph::Refresh,
        ink(1.0),
    )?;
    draw_text(
        context,
        text,
        &Font {
            family: TEXT_FONT,
            size: LABEL * scale,
            weight: DWRITE_FONT_WEIGHT_MEDIUM,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        },
        D2D_RECT_F {
            left: cell.left + 36.0 * scale,
            right: cell.right - 12.0 * scale,
            ..cell
        },
        text_ink(
            p,
            if busy { 0.45 } else { 1.0 },
            1.0,
            crate::theme::TextSurface::Stacked,
            busy,
        ),
    )
}
