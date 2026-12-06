//! Clipboard QR's card: the code on a white paper tile in every theme, and the clip's one-line caption under it.

use super::*;

/// The card in `cell` (238 tile, 6 gap, 34 caption): `text` is the caption line, then the module rows (`1` dark).
/// Modules are whole device pixels and drawn aliased, so a phone reads crisp edges at any scale.
pub(super) fn card(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    text: &str,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let mut lines = text.lines();
    let caption = lines.next().unwrap_or_default();
    let rows: Vec<&[u8]> = lines.map(str::as_bytes).collect();
    let tile = (238.0 * scale).round();
    let paper = D2D_RECT_F {
        left: cell.left.round(),
        top: cell.top.round(),
        right: cell.left.round() + tile,
        bottom: cell.top.round() + tile,
    };
    let n = rows.len() as f32;
    // At least a 4-module quiet zone on each side: the rest of the tile is margin.
    let module = (tile / (n + 8.0)).floor().max(1.0);
    let inset = ((tile - module * n) / 2.0).floor();
    // SAFETY: context is live between surface BeginDraw/EndDraw; brushes are scoped to this draw.
    unsafe {
        let white = context.CreateSolidColorBrush(&rgba(255, 255, 255, 1.0), None)?;
        context.FillRoundedRectangle(&rounded(paper, 17.0 * scale), &white);
        let ink = context.CreateSolidColorBrush(&rgba(0x14, 0x16, 0x1A, 1.0), None)?;
        context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
        for (y, row) in rows.iter().enumerate() {
            let top = paper.top + inset + y as f32 * module;
            let mut x = 0;
            while x < row.len() {
                if row[x] != b'1' {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < row.len() && row[x] == b'1' {
                    x += 1;
                }
                let left = paper.left + inset;
                context.FillRectangle(
                    &D2D_RECT_F {
                        left: left + start as f32 * module,
                        top,
                        right: left + x as f32 * module,
                        bottom: top + module,
                    },
                    &ink,
                );
            }
        }
        context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
    let font = Font {
        family: TEXT_FONT,
        size: BODY * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let line = D2D_RECT_F {
        left: cell.left + 10.0 * scale,
        top: cell.top + 244.0 * scale,
        right: cell.right - 10.0 * scale,
        bottom: cell.top + 278.0 * scale,
    };
    draw_text(
        context,
        caption,
        &font,
        line,
        text_ink(p, 0.6, 1.0, crate::theme::TextSurface::Body, false),
    )
}
