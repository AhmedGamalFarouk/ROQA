//! The Arabic line of the adhkar notice and the reading page. The face is the system one with the clearest harakat
//! (`cook/design/adhkar-spec.md` section 2), found once; its size and line height come with it because the families
//! differ. Always its own right-to-left layout, never mixed with the English line.

use super::*;
use std::sync::OnceLock;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::core::BOOL;

/// A system family and the (size, line height) of each use, in DIPs.
#[derive(Clone, Copy)]
struct Face {
    family: PCWSTR,
    notice: (f32, f32),
    card: (f32, f32),
    two_lines: (f32, f32),
}

/// The chain, in the spec's order: a missing family drops to the default font, so each is probed (`found`).
fn face(index: usize) -> Face {
    let (family, notice, card, two_lines) = match index {
        0 => (w!("Dubai"), (17.0, 26.0), (36.0, 56.0), (26.0, 38.0)),
        1 => (
            w!("Simplified Arabic"),
            (19.0, 28.0),
            (36.0, 56.0),
            (26.0, 38.0),
        ),
        2 => (w!("Segoe UI"), (15.0, 24.0), (28.0, 44.0), (21.0, 32.0)),
        _ => (w!("Tahoma"), (14.0, 24.0), (27.0, 44.0), (20.0, 32.0)),
    };
    Face {
        family,
        notice,
        card,
        two_lines,
    }
}

/// The first family of the chain the machine has; Segoe UI (always there) when the probe itself fails.
fn found() -> Face {
    static FOUND: OnceLock<usize> = OnceLock::new();
    let probe = || -> Option<usize> {
        // SAFETY: the shared factory and its system collection are read once; the outputs are local.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let mut collection = None;
            factory
                .GetSystemFontCollection(&mut collection, false)
                .ok()?;
            let collection = collection?;
            (0..4).find(|&i| {
                let (mut at, mut exists) = (0, BOOL(0));
                collection
                    .FindFamilyName(face(i).family, &mut at, &mut exists)
                    .is_ok()
                    && exists.as_bool()
            })
        }
    };
    face(*FOUND.get_or_init(|| probe().unwrap_or(2)))
}

/// Which use of the face: the notice's one line, or the reading card (one line, two when it does not fit).
#[derive(Clone, Copy)]
pub(super) enum Size {
    Notice,
    Card,
}

fn layout(
    text: &str,
    (size, line): (f32, f32),
    scale: f32,
    (width, height): (f32, f32),
    wrap: bool,
) -> Result<IDWriteTextLayout> {
    let font = Font {
        family: found().family,
        size: size * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    let layout = layout_with(text, &font, width, height, true)?;
    // SAFETY: setters on a layout this call owns. Uniform spacing keeps the marks above and below clear of the box.
    unsafe {
        if wrap {
            layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
        }
        layout.SetLineSpacing(
            DWRITE_LINE_SPACING_METHOD_UNIFORM,
            line * scale,
            0.7 * line * scale,
        )?;
    }
    Ok(layout)
}

/// Draws `text` centred in `rect`. A layout that cannot be built leaves the line out of the frame.
pub(super) fn draw(
    context: &ID2D1DeviceContext,
    text: &str,
    rect: D2D_RECT_F,
    size: Size,
    scale: f32,
    color: impl Into<TextPaint>,
) -> Result<()> {
    let face = found();
    let area = (rect.right - rect.left, rect.bottom - rect.top);
    let built = match size {
        Size::Notice => layout(text, face.notice, scale, area, false),
        Size::Card => layout(text, face.card, scale, (f32::MAX, area.1), false).and_then(|one| {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            // SAFETY: a valid output struct for a layout this call owns.
            unsafe { one.GetMetrics(&mut metrics)? };
            if metrics.width <= area.0 {
                layout(text, face.card, scale, area, false)
            } else {
                layout(text, face.two_lines, scale, area, true)
            }
        }),
    };
    match built {
        Ok(layout) => draw_layout(context, &layout, rect, color),
        Err(_) => Ok(()),
    }
}
