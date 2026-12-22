//! Control surfaces. A theme tells a control's states apart by tone; high contrast does it by outline, so the label
//! always lies on the body colour, or on ink in the body colour (`theme::Stand`).
use super::*;
use crate::theme::{Rgb, Stand};

/// A control's surface at `strength` on the tone ladder, at the opacity `fade`.
pub(super) fn surface(
    context: &ID2D1DeviceContext,
    p: &Palette,
    shape: &D2D1_ROUNDED_RECT,
    (strength, stand): (f32, Stand),
    (fade, scale): (f32, f32),
) -> Result<()> {
    let (color, alpha) = p.on(stand).fill(strength);
    // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this call.
    unsafe {
        let brush = context.CreateSolidColorBrush(&with_alpha(color, alpha * fade), None)?;
        context.FillRoundedRectangle(shape, &brush);
    }
    line(context, p, shape, stand, (fade, scale))
}

/// A tint over a surface with the pointer on it. In high contrast only the hover outline, so a level under it shows.
pub(super) fn wash(
    context: &ID2D1DeviceContext,
    p: &Palette,
    shape: &D2D1_ROUNDED_RECT,
    (color, alpha): (Rgb, f32),
    (fade, scale): (f32, f32),
) -> Result<()> {
    if p.high_contrast.is_some() {
        return line(context, p, shape, Stand::Hover, (fade, scale));
    }
    // SAFETY: as in `surface`.
    unsafe {
        let brush = context.CreateSolidColorBrush(&with_alpha(color, alpha * fade), None)?;
        context.FillRoundedRectangle(shape, &brush);
    }
    Ok(())
}

/// The state's outline, drawn inside the shape so a control never grows.
fn line(
    context: &ID2D1DeviceContext,
    p: &Palette,
    shape: &D2D1_ROUNDED_RECT,
    stand: Stand,
    (fade, scale): (f32, f32),
) -> Result<()> {
    let Some((color, width)) = p.outline(stand) else {
        return Ok(());
    };
    let width = width * scale;
    let half = width / 2.0;
    let D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    } = shape.rect;
    let inner = D2D_RECT_F {
        left: left + half,
        top: top + half,
        right: right - half,
        bottom: bottom - half,
    };
    // SAFETY: as in `surface`.
    unsafe {
        let brush = context.CreateSolidColorBrush(&with_alpha(color, fade), None)?;
        context.DrawRoundedRectangle(
            &rounded(inner, (shape.radiusX - half).max(0.0)),
            &brush,
            width,
            None,
        );
    }
    Ok(())
}

/// Draws a level's labels. In high contrast its filled part, up to `edge`, is solid ink, so the text there takes the
/// body colour.
pub(super) fn over_level(
    context: &ID2D1DeviceContext,
    p: &Palette,
    cell: D2D_RECT_F,
    edge: f32,
    draw: impl Fn(&Palette) -> Result<()>,
) -> Result<()> {
    if p.high_contrast.is_none() {
        return draw(p);
    }
    let filled = D2D_RECT_F {
        right: edge,
        ..cell
    };
    let rest = D2D_RECT_F { left: edge, ..cell };
    for (part, stand) in [(filled, Stand::Selected), (rest, Stand::Rest)] {
        // SAFETY: the clip is popped on the same live context whatever the labels' drawing returns.
        unsafe { context.PushAxisAlignedClip(&part, D2D1_ANTIALIAS_MODE_ALIASED) };
        let drawn = draw(&p.on(stand));
        // SAFETY: balances the push above.
        unsafe { context.PopAxisAlignedClip() };
        drawn?;
    }
    Ok(())
}
