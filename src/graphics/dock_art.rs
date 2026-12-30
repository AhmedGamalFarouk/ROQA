use super::{
    lines::{Ink, MENU, Pen},
    *,
};
use crate::theme::Stand;

/// The dock's inline widget reading sits beside its icon.
pub(super) fn caption(
    cell: D2D_RECT_F,
    square: D2D_RECT_F,
    px: &dyn Fn(i32) -> f32,
) -> (Font, D2D_RECT_F) {
    let font = Font {
        family: w!("Segoe UI Variable"),
        size: px(13),
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let room = D2D_RECT_F {
        left: square.right + px(5),
        right: cell.right - px(5),
        ..cell
    };
    (font, room)
}

/// The dock's status button (`design/one-place`): one capsule with the Wi-Fi sign, its dot lit while Windows is
/// online, the sound, and the laptop's battery beside its percent.
pub(super) fn status(
    context: &ID2D1DeviceContext,
    (cell, dpi): (&D2D_RECT_F, u32),
    hover: f32,
    buttons: &dock::Buttons,
    p: &Palette,
) -> Result<()> {
    const REST: f32 = 0.12;
    let scale = dpi as f32 / 96.0;
    let middle = (cell.top + cell.bottom) / 2.0;
    let hover = hover.clamp(0.0, 1.0);
    let body = D2D_RECT_F {
        left: cell.left + 8.0 * scale,
        top: middle - 20.0 * scale,
        right: cell.right - 8.0 * scale,
        bottom: middle + 20.0 * scale,
    };
    let stand = if hover > 0.0 {
        Stand::Hover
    } else {
        Stand::Rest
    };
    face::surface(
        context,
        p,
        &rounded(body, 20.0 * scale),
        (REST + (SELECTED - REST) * hover, stand),
        (1.0, scale),
    )?;
    let sign = |left: f32| {
        pixel_square(
            body.left + left * scale,
            middle - 10.0 * scale,
            20.0 * scale,
        )
    };
    let dock = crate::theme::TextSurface::Dock;
    let ink = with_alpha(p.glyph, 1.0);
    let (wifi, dot) = if buttons.online {
        (ink, Some(tint(p.accent_dim(false, 1.0))))
    } else {
        (tint(p.icon_ink(TERTIARY, 1.0, dock, true)), None)
    };
    glyphs::draw_lit(context, sign(16.0), Glyph::WiFi, wifi, dot)?;
    let sound = if buttons.muted {
        Glyph::Muted
    } else {
        Glyph::Speaker
    };
    glyphs::draw(context, sign(48.0), sound, ink)?;
    let Some(charge) = buttons.charge else {
        return Ok(());
    };
    let ink = text_ink(p, 1.0, 1.0, dock, false).color;
    battery(context, sign(80.0), charge, (ink, p))?;
    let at = (
        body.left + 107.0 * scale,
        middle - numerals::SMALL.height * scale / 2.0,
    );
    let value = format!("{}%", charge.0);
    numerals::draw(context, &value, numerals::SMALL, at, scale, (ink, None))?;
    Ok(())
}

/// The laptop's battery in `square`: filled to its charge in Lamp, with a bolt while it is plugged in. Drawn here,
/// not from `Glyph::Battery`, whose dot would hide the level.
fn battery(
    context: &ID2D1DeviceContext,
    square: D2D_RECT_F,
    (percent, plugged): (u8, bool),
    (ink, p): (D2D1_COLOR_F, &Palette),
) -> Result<()> {
    // Places on the icons' 24 unit box.
    let unit = (square.right - square.left) / 24.0;
    let at = |x: f32, y: f32| Vector2 {
        X: square.left + x * unit,
        Y: square.top + y * unit,
    };
    let part = |left: f32, top: f32, right: f32, bottom: f32| D2D_RECT_F {
        left: at(left, top).X,
        top: at(left, top).Y,
        right: at(right, bottom).X,
        bottom: at(right, bottom).Y,
    };
    // SAFETY: live draw context between BeginDraw and EndDraw; the brush is scoped to this call.
    let pen = unsafe { context.CreateSolidColorBrush(&ink, None)? };
    let cell = D2D1_ROUNDED_RECT {
        rect: part(2.6, 7.0, 19.4, 17.0),
        radiusX: 3.6 * unit,
        radiusY: 3.6 * unit,
    };
    // SAFETY: the same live context and brush.
    unsafe { context.DrawRoundedRectangle(&cell, &pen, 1.75 * unit, None) };
    capsule_shape(context, part(21.0, 9.8, 23.0, 14.2), ink)?;
    let full = 12.4 * f32::from(percent.min(100)) / 100.0;
    capsule(
        context,
        part(4.8, 9.2, 4.8 + full.max(2.0), 14.8),
        p.accent_dim(false, 1.0),
    )?;
    if plugged {
        // SAFETY: the factory, path and sink are local; the sink is closed before the path is drawn.
        unsafe {
            let bolt = context.GetFactory()?.CreatePathGeometry()?;
            let sink = bolt.Open()?;
            sink.BeginFigure(at(13.0, 4.0), D2D1_FIGURE_BEGIN_FILLED);
            for (x, y) in [
                (7.0, 12.8),
                (10.8, 12.8),
                (9.6, 20.0),
                (15.8, 11.2),
                (12.0, 11.2),
            ] {
                sink.AddLine(at(x, y));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            // A rim in the dock's own colour keeps the bolt clear of the fill and the outline.
            let crate::theme::Rgba(r, g, b, _) = p.body;
            let rim = context.CreateSolidColorBrush(&with_alpha((r, g, b), 1.0), None)?;
            context.DrawGeometry(&bolt, &rim, 2.0 * unit, None);
            context.FillGeometry(&bolt, &pen, None);
        }
    }
    Ok(())
}

/// A capsule of `color` over `rect`.
fn capsule(
    context: &ID2D1DeviceContext,
    rect: D2D_RECT_F,
    color: (crate::theme::Rgb, f32),
) -> Result<()> {
    // SAFETY: the live Direct2D context copies the brush and capsule values.
    unsafe {
        let brush = context.CreateSolidColorBrush(&tint(color), None)?;
        context.FillRoundedRectangle(&rounded(rect, (rect.bottom - rect.top) / 2.0), &brush);
    }
    Ok(())
}

/// Whether a one-tone app icon would vanish on the dock bar: white on a light body, black on a dark one.
fn needs_plate(mono: Option<crate::icons::Mono>, p: &Palette) -> bool {
    use crate::icons::Mono;
    let crate::theme::Rgba(r, g, b, _) = p.body;
    let luma = (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 255.0;
    p.high_contrast.is_none()
        && match mono {
            Some(Mono::Light) => luma > 0.6,
            Some(Mono::Dark) => luma < 0.35,
            None => false,
        }
}

/// A dock app icon in `frame`, on a neutral capsule disc when its one tone would vanish on the bar. The plate
/// shares the frame, so hover growth, lift, pixel snap and the faded opacity move both as one.
pub(super) fn app_icon(
    context: &ID2D1DeviceContext,
    frame: D2D_RECT_F,
    pixels: &IconPixels,
    faded: bool,
    p: &Palette,
) -> Result<()> {
    let opacity = if faded { 0.5 } else { 1.0 };
    // SAFETY: the live Direct2D context copies the brush and bitmap values; the bitmap is scoped to this draw.
    unsafe {
        if needs_plate(pixels.mono, p) {
            capsule(context, frame, (p.ink, 0.85 * opacity))?;
        }
        // shortcut: bitmaps are rebuilt per paint (catalog/icon/hover changes and the frames of a ~0.2 s hover animation); cache per device if profiling shows cost.
        context.DrawBitmap(
            &upload(context, pixels)?,
            Some(&frame),
            opacity,
            D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
            None,
            None,
        );
    }
    Ok(())
}

/// A capsule tile's or row's two lines, or its one name, from `left`.
fn lines_of(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    (name, state): (&str, &str),
    (left, top, strong): (f32, f32, bool),
    (scale, palette): (f32, &Palette),
) -> Result<()> {
    let quick = crate::theme::TextSurface::Quick;
    let font = Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight: if strong {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        },
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let text = D2D_RECT_F {
        left: cell.left + left * scale,
        right: cell.right - 8.0 * scale,
        ..cell
    };
    let ink = text_ink(
        palette,
        if strong { 1.0 } else { STRONG },
        1.0,
        quick,
        false,
    );
    if state.is_empty() {
        return draw_text(context, name, &font, text, ink);
    }
    let line = |from: f32, high: f32| D2D_RECT_F {
        top: cell.top + from * scale,
        bottom: cell.top + (from + high) * scale,
        ..text
    };
    draw_text(context, name, &font, line(top, 20.0), ink)?;
    draw_text(
        context,
        state,
        &Font {
            size: BODY * scale,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            ..font
        },
        line(top + 19.0, 16.0),
        text_ink(palette, SECONDARY, 1.0, quick, false),
    )
}

/// A Command Center row: a state tile, a header, a page row, a power mode, a round button, a slider or a note.
pub(super) fn command_row(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    row: &crate::edge::ListRow,
    hover: bool,
    scale: f32,
    palette: &Palette,
) -> Result<()> {
    use crate::dock_menu::Quick;
    let middle = (cell.top + cell.bottom) / 2.0;
    let quick = crate::theme::TextSurface::Quick;
    let (name, state) = row.name.split_once('\t').unwrap_or((row.name, ""));
    let font = Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    if let Some((percent, muted)) = row.level {
        return slider(context, cell, (name, percent, muted), hover, scale, palette);
    }
    let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
    let shown = (1.0, scale);
    let glyph_at =
        |left: f32| pixel_square(cell.left + left * scale, middle - 9.0 * scale, 18.0 * scale);
    let wash = |shape: &D2D1_ROUNDED_RECT, palette: &Palette| {
        // High contrast draws the outline alone.
        face::wash(context, palette, shape, (palette.ink, HOVER), shown)
    };
    let Some((action, on, details)) = row.quick else {
        // A note: the quiet capsule of a missing control, a refusal, a caption or a reading placeholder.
        let tall = cell.bottom - cell.top > 32.0 * scale;
        let refused = name == crate::dock_menu::REFUSED;
        let stand = if tall { Stand::Disabled } else { Stand::Rest };
        if tall || refused || name.is_empty() {
            let tone = if refused {
                0.18
            } else if name.is_empty() {
                0.06
            } else {
                0.08
            };
            face::surface(context, palette, &shape, (tone, stand), shown)?;
        }
        let centered = !tall && !refused && !name.is_empty();
        return draw_text(
            context,
            name,
            &Font {
                size: if tall { LABEL } else { CAPTION } * scale,
                align: if centered {
                    DWRITE_TEXT_ALIGNMENT_CENTER
                } else {
                    DWRITE_TEXT_ALIGNMENT_LEADING
                },
                ..font
            },
            D2D_RECT_F {
                left: cell.left + if centered { 0.0 } else { 16.0 * scale },
                right: cell.right - if centered { 0.0 } else { 16.0 * scale },
                ..cell
            },
            text_ink(
                palette,
                if tall { TERTIARY } else { SECONDARY },
                1.0,
                quick,
                tall && palette.high_contrast.is_some(),
            ),
        );
    };
    let stand = if on { Stand::Selected } else { Stand::Rest };
    let content = palette.on(stand);
    let ink = |color: f32| content.icon_ink(color, 1.0, quick, false);
    let glyph = match action {
        Quick::WiFi | Quick::Connect(_) | Quick::Row(true) => Glyph::WiFi,
        Quick::Bluetooth | Quick::Row(false) => Glyph::Bluetooth,
        Quick::Airplane => Glyph::Airplane,
        Quick::Hotspot => Glyph::Hotspot,
        Quick::KeepAwake => Glyph::Awake,
        Quick::Back => Glyph::Back,
        Quick::Lock => Glyph::Lock,
        Quick::Sleep => Glyph::MoonTheme,
        Quick::Power(_) => Glyph::Battery,
        Quick::Sound | Quick::Screens | Quick::Devices => Glyph::Forward,
        Quick::Settings | Quick::WifiSettings | Quick::BluetoothSettings => Glyph::Gear,
        _ => Glyph::Theme,
    };
    match action {
        Quick::PickTheme(theme) => {
            let shown = (name, theme);
            return theme_picture::draw(context, cell, shown, (on, hover), scale, palette);
        }
        Quick::ThemeNote => return theme_picture::note(context, cell, scale, palette),
        _ => {}
    }
    // A network page's switch: the radio's row, small enough to be one.
    if matches!(action, Quick::WiFi | Quick::Bluetooth) && cell.bottom - cell.top < 30.0 * scale {
        face::surface(context, palette, &shape, (0.20, Stand::Rest), shown)?;
        let across = 14.0 * scale;
        let left = if on {
            cell.right - across - 4.0 * scale
        } else {
            cell.left + 4.0 * scale
        };
        let knob = pixel_square(left, middle - across / 2.0, across);
        let color = if on {
            tint(palette.accent_dim(false, 1.0))
        } else {
            tint(palette.ink_dim(false, SECONDARY))
        };
        return capsule_shape(context, knob, color);
    }
    match action {
        Quick::Choice(index) => {
            if index == 0 {
                let whole = D2D_RECT_F {
                    right: cell.left + 3.0 * (cell.right - cell.left),
                    ..cell
                };
                let track = rounded(whole, (cell.bottom - cell.top) / 2.0);
                face::surface(context, palette, &track, (0.09, Stand::Rest), shown)?;
            }
            if on {
                face::surface(context, palette, &shape, (0.20, stand), shown)?;
            } else if hover {
                wash(&shape, palette)?;
            }
            draw_text(
                context,
                name,
                &Font {
                    size: BODY * scale,
                    weight: if on {
                        DWRITE_FONT_WEIGHT_SEMI_BOLD
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    align: DWRITE_TEXT_ALIGNMENT_CENTER,
                    ..font
                },
                cell,
                text_ink(
                    &content,
                    if on { 1.0 } else { SECONDARY },
                    1.0,
                    quick,
                    false,
                ),
            )
        }
        Quick::Lock | Quick::Sleep | Quick::Settings => {
            face::surface(context, palette, &shape, (0.09, Stand::Rest), shown)?;
            if hover {
                wash(&shape, palette)?;
            }
            glyphs::draw(context, glyph_at(9.0), glyph, tint(ink(STRONG)))
        }
        // The arrow beside a row: what its own dock button used to open.
        Quick::Sound | Quick::Screens | Quick::Devices => {
            let across = (cell.left + cell.right) / 2.0;
            let round = |side: f32| {
                let half = side / 2.0 * scale;
                pixel_square(across - half, middle - half, side * scale)
            };
            let shape = rounded(round(24.0), 12.0 * scale);
            face::surface(context, palette, &shape, (SELECTED, Stand::Rest), shown)?;
            if hover {
                wash(&shape, palette)?;
            }
            glyphs::draw(context, round(12.0), glyph, tint(ink(1.0)))
        }
        Quick::Power(charge) => {
            let ink = tint(ink(STRONG));
            match charge {
                Some(charge) => battery(context, glyph_at(16.0), charge, (ink, palette))?,
                None => glyphs::draw(context, glyph_at(16.0), glyph, ink)?,
            }
            lines_of(
                context,
                cell,
                (name, ""),
                (46.0, 0.0, true),
                (scale, palette),
            )
        }
        Quick::Back => {
            if hover {
                wash(&shape, palette)?;
            }
            glyphs::draw(context, glyph_at(11.0), glyph, tint(ink(STRONG)))?;
            lines_of(
                context,
                cell,
                (name, ""),
                (46.0, 0.0, true),
                (scale, palette),
            )
        }
        Quick::WifiSettings | Quick::BluetoothSettings => {
            if hover {
                wash(&shape, palette)?;
            }
            glyphs::draw(context, glyph_at(16.0), glyph, tint(ink(STRONG)))?;
            lines_of(
                context,
                cell,
                (name, ""),
                (46.0, 0.0, false),
                (scale, palette),
            )
        }
        _ => {
            let listed = matches!(
                action,
                Quick::Connect(_) | Quick::Row(_) | Quick::PickTheme(_)
            );
            // A tile always has its capsule; a list's row only while it is the one in use.
            if on || !listed {
                let tone = if on && !listed { 0.20 } else { 0.09 };
                face::surface(context, palette, &shape, (tone, stand), shown)?;
            }
            if hover {
                wash(&shape, &content)?;
            }
            let lamp = on.then(|| tint(content.accent_dim(false, 1.0)));
            glyphs::draw_lit(context, glyph_at(16.0), glyph, tint(ink(STRONG)), lamp)?;
            let (left, top) = if listed { (48.0, 4.0) } else { (46.0, 6.0) };
            let room = D2D_RECT_F {
                right: cell.right - if details && hover { 22.0 * scale } else { 0.0 },
                ..cell
            };
            lines_of(
                context,
                room,
                (name, state),
                (left, top, on || !listed),
                (scale, &content),
            )?;
            if listed && hover && matches!(action, Quick::Connect(_)) {
                draw_text(
                    context,
                    "Connect",
                    &Font {
                        size: BODY * scale,
                        align: DWRITE_TEXT_ALIGNMENT_TRAILING,
                        ..font
                    },
                    D2D_RECT_F {
                        left: cell.left + 140.0 * scale,
                        right: cell.right - 14.0 * scale,
                        ..cell
                    },
                    text_ink(&content, SECONDARY, 1.0, quick, false),
                )?;
            }
            if details && hover {
                let chevron = pixel_square(
                    cell.right - 22.0 * scale,
                    middle - 7.0 * scale,
                    14.0 * scale,
                );
                glyphs::draw(context, chevron, Glyph::Forward, tint(ink(SECONDARY)))?;
            }
            Ok(())
        }
    }
}

/// A filled circle or capsule.
fn capsule_shape(
    context: &ID2D1DeviceContext,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let radius = (rect.bottom - rect.top) / 2.0;
    // SAFETY: the live Direct2D context copies the brush and geometry.
    unsafe {
        let brush = context.CreateSolidColorBrush(&color, None)?;
        context.FillRoundedRectangle(&rounded(rect, radius), &brush);
    }
    Ok(())
}

/// The Volume and Brightness sliders: the glyph, a line with a head and the level in figures.
fn slider(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    (name, percent, muted): (&str, u8, bool),
    hover: bool,
    scale: f32,
    palette: &Palette,
) -> Result<()> {
    let middle = (cell.top + cell.bottom) / 2.0;
    let glyph = if name == "Volume" {
        Glyph::speaker(percent, muted)
    } else {
        Glyph::Sun
    };
    let strength = if muted { SECONDARY } else { 1.0 };
    let quick = crate::theme::TextSurface::Quick;
    let ink = text_ink(palette, strength, 1.0, quick, false).color;
    let place = pixel_square(cell.left + 16.0 * scale, middle - 9.0 * scale, 18.0 * scale);
    glyphs::draw(context, place, glyph, ink)?;
    let px = |dips: f32| dips * scale;
    let left = cell.left + px(crate::dock_menu::SLIDER_LEFT as f32);
    Pen {
        context,
        scale,
        // High contrast keeps every line at full strength.
        ink: Ink::new(
            palette,
            hover && !muted,
            if muted && palette.high_contrast.is_none() {
                0.5
            } else {
                1.0
            },
        ),
    }
    .track(
        (left, middle, px(crate::dock_menu::SLIDER_LONG as f32)),
        f32::from(percent.min(100)) / 100.0,
        MENU,
    )?;
    let value = format!("{percent}%");
    let at = (
        cell.left + px(crate::dock_menu::SLIDER_END as f32) - numerals::SMALL.width(&value) * scale,
        middle - px(numerals::SMALL.height / 2.0),
    );
    numerals::draw(context, &value, numerals::SMALL, at, scale, (ink, None))?;
    Ok(())
}

pub(super) fn calendar_week(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    text: &str,
    today: Option<u8>,
    font: &Font,
    palette: &Palette,
) -> Result<()> {
    let width = (cell.right - cell.left) / 7.0;
    let centered = Font {
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
        ..*font
    };
    let mut days: Vec<&str> = text.split('\t').collect();
    if days.len() == 8 {
        days.remove(0); // the week number: only the card shows it
    }
    for (column, day) in days.into_iter().enumerate() {
        let left = cell.left + width * column as f32;
        let color = if today == Some(column as u8) {
            TextPaint::from(with_alpha(palette.accent_text_ink(), 1.0))
        } else {
            text_ink(palette, 0.9, 1.0, crate::theme::TextSurface::Body, false)
        };
        draw_text(
            context,
            day,
            &centered,
            D2D_RECT_F {
                left,
                right: left + width,
                ..cell
            },
            color,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{icons::Mono, theme::Theme};

    #[test]
    fn a_white_icon_is_plated_only_on_a_light_bar() {
        let light = Theme::Light.palette();
        let classic = Theme::Classic.palette();
        assert!(needs_plate(Some(Mono::Light), &light));
        assert!(!needs_plate(Some(Mono::Light), &classic));
        assert!(!needs_plate(Some(Mono::Dark), &light));
        assert!(needs_plate(Some(Mono::Dark), &classic));
        assert!(!needs_plate(None, &light));
    }

    #[test]
    fn high_contrast_never_plates() {
        let mut light = Theme::Light.palette();
        light.high_contrast = Some(((0, 0, 0), (128, 128, 128)));
        assert!(!needs_plate(Some(Mono::Light), &light));
    }

    #[test]
    fn every_dark_theme_plates_black_icons_only() {
        for theme in [
            Theme::Midnight,
            Theme::Ember,
            Theme::Moss,
            Theme::Frosted,
            Theme::Liquid,
        ] {
            let p = theme.palette();
            assert!(needs_plate(Some(Mono::Dark), &p));
            assert!(!needs_plate(Some(Mono::Light), &p));
        }
    }
}
