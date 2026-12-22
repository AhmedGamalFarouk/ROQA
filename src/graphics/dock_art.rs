use super::*;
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

/// A round disc of `size` DIPs at `left`, centred on `middle`, with a `glyph` of `inner` DIPs in it.
fn disc(
    context: &ID2D1DeviceContext,
    (left, middle): (f32, f32),
    (size, inner): (f32, f32),
    (glyph, tone, ink): (Glyph, f32, f32),
    (scale, palette): (f32, &Palette),
) -> Result<()> {
    capsule(
        context,
        pixel_square(left, middle - size * scale / 2.0, size * scale),
        palette.fill(tone),
    )?;
    glyphs::draw(
        context,
        pixel_square(
            left + (size - inner) * scale / 2.0,
            middle - inner * scale / 2.0,
            inner * scale,
        ),
        glyph,
        tint(palette.icon_ink(ink, 1.0, crate::theme::TextSurface::Quick, false)),
    )
}

/// One command row: its capsule (`tone` and `stand`, and the Lamp wash while hovered), the disc, then the text.
/// `state` is the second line.
struct Row<'a> {
    glyph: Glyph,
    name: &'a str,
    state: &'a str,
    tone: f32,
    stand: Stand,
    disc_tone: f32,
    ink: f32,
    hover: bool,
    /// A page header: the name is a 15 point title.
    big: bool,
}

fn tile_row(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    row: &Row,
    (inset, size, right, dot): (f32, f32, f32, bool),
    (scale, palette): (f32, &Palette),
) -> Result<()> {
    let middle = (cell.top + cell.bottom) / 2.0;
    let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
    let shown = (1.0, scale);
    face::surface(context, palette, &shape, (row.tone, row.stand), shown)?;
    let palette = &palette.on(row.stand);
    if row.hover {
        let wash = if palette.sheen.is_some() {
            0.09
        } else {
            ACCENT_WASH
        };
        face::wash(context, palette, &shape, (palette.accent, wash), shown)?;
    }
    disc(
        context,
        (cell.left + inset * scale, middle),
        (size, size / 2.0 + 2.0),
        (row.glyph, row.disc_tone, row.ink),
        (scale, palette),
    )?;
    let font = Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let left = cell.left + (2.0 * inset + size) * scale;
    let quick = crate::theme::TextSurface::Quick;
    let caption = Font {
        size: CAPTION * scale,
        ..font
    };
    let text = |top, bottom| D2D_RECT_F {
        left,
        right: cell.right - right * scale,
        top,
        bottom,
    };
    if row.state.is_empty() {
        return draw_text(
            context,
            row.name,
            &font,
            text(cell.top, cell.bottom),
            text_ink(palette, 1.0, 1.0, quick, false),
        );
    }
    let title = Font {
        size: TITLE * scale,
        weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
        ..font
    };
    draw_text(
        context,
        row.name,
        if row.big { &title } else { &font },
        text(middle - 17.0 * scale, middle + scale),
        text_ink(palette, 1.0, 1.0, quick, false),
    )?;
    let mut state = text(middle, middle + 16.0 * scale);
    if dot {
        // The selected indicator sits before the state text: Lamp, the one accent here.
        let mark = pixel_square(left, middle + 5.0 * scale, 6.0 * scale);
        // SAFETY: the live Direct2D context copies the brush and dot geometry.
        unsafe {
            let lamp =
                context.CreateSolidColorBrush(&tint(palette.accent_dim(false, 1.0)), None)?;
            context.FillRoundedRectangle(&rounded(mark, 3.0 * scale), &lamp);
        }
        state.left += 10.0 * scale;
    }
    draw_text(
        context,
        row.state,
        &caption,
        state,
        text_ink(palette, SECONDARY, 1.0, quick, false),
    )
}

/// A Command Center row: a state tile, a header, a page row, a footer, an action tile, a slider or a note.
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
            let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
            face::surface(context, palette, &shape, (tone, stand), (1.0, scale))?;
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
    let (glyph, rest) = match action {
        Quick::WiFi | Quick::Connect(_) | Quick::Row(true) | Quick::WifiSettings => {
            (Glyph::WiFi, 0.08)
        }
        Quick::Bluetooth | Quick::Row(false) | Quick::BluetoothSettings => (Glyph::Bluetooth, 0.08),
        Quick::Airplane => (Glyph::Airplane, 0.08),
        Quick::Hotspot => (Glyph::Hotspot, 0.08),
        Quick::KeepAwake => (Glyph::Sun, 0.08),
        Quick::Back => (Glyph::Back, 0.08),
        Quick::Lock => (Glyph::Lock, 0.08),
        Quick::Sleep => (Glyph::Power, 0.08),
        Quick::Power => (Glyph::Battery, 0.08),
        _ => (Glyph::MoonTheme, 0.08),
    };
    let stand = if on { Stand::Selected } else { Stand::Rest };
    let content = palette.on(stand);
    let tile = Row {
        glyph,
        name,
        state,
        tone: if on { 0.18 } else { rest },
        stand,
        disc_tone: if on { 0.20 } else { 0.10 },
        ink: if on { 1.0 } else { STRONG },
        hover,
        big: action == Quick::Back,
    };
    let chevron = |color| -> Result<()> {
        glyphs::draw(
            context,
            pixel_square(
                cell.right - 23.0 * scale,
                middle - 7.0 * scale,
                14.0 * scale,
            ),
            Glyph::Forward,
            tint(content.icon_ink(color, 1.0, quick, false)),
        )
    };
    let value = |text: &str, size: f32, right: f32| {
        draw_text(
            context,
            text,
            &Font {
                size: size * scale,
                align: DWRITE_TEXT_ALIGNMENT_TRAILING,
                ..font
            },
            D2D_RECT_F {
                left: cell.left + 140.0 * scale,
                right: cell.right - right * scale,
                ..cell
            },
            text_ink(&content, SECONDARY, 1.0, quick, false),
        )
    };
    match action {
        Quick::Back => tile_row(
            context,
            cell,
            &tile,
            (8.0, 32.0, 8.0, false),
            (scale, palette),
        ),
        Quick::Connect(_) | Quick::Row(_) | Quick::PickTheme(_) => {
            tile_row(
                context,
                cell,
                &tile,
                (8.0, 28.0, 80.0, false),
                (scale, palette),
            )?;
            if on {
                // The connected row: a Lamp dot at the right end.
                let mark =
                    pixel_square(cell.right - 18.0 * scale, middle - 3.0 * scale, 6.0 * scale);
                // SAFETY: the live Direct2D context copies the brush and dot geometry.
                unsafe {
                    let lamp = context
                        .CreateSolidColorBrush(&tint(content.accent_dim(false, 1.0)), None)?;
                    context.FillRoundedRectangle(&rounded(mark, 3.0 * scale), &lamp);
                }
            }
            if hover {
                value("Connect", BODY, 14.0)?;
            }
            Ok(())
        }
        Quick::WifiSettings | Quick::BluetoothSettings => {
            tile_row(
                context,
                cell,
                &tile,
                (4.0, 28.0, 36.0, false),
                (scale, palette),
            )?;
            chevron(SECONDARY)
        }
        Quick::Lock | Quick::Sleep => tile_row(
            context,
            cell,
            &tile,
            (4.0, 28.0, 8.0, false),
            (scale, palette),
        ),
        Quick::Power => {
            let mode = Row { state: "", ..tile };
            tile_row(
                context,
                cell,
                &mode,
                (4.0, 28.0, 8.0, false),
                (scale, palette),
            )?;
            value(state, CAPTION, 14.0)
        }
        _ => {
            tile_row(
                context,
                cell,
                &tile,
                (8.0, 32.0, if details { 33.0 } else { 8.0 }, on),
                (scale, palette),
            )?;
            if details { chevron(SECONDARY) } else { Ok(()) }
        }
    }
}

/// The Volume and Brightness sliders: a capsule track, the level filled in Lamp (never narrower than the disc), a
/// glyph disc at the left, the name, and the level at the right.
fn slider(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    (name, percent, muted): (&str, u8, bool),
    hover: bool,
    scale: f32,
    palette: &Palette,
) -> Result<()> {
    let middle = (cell.top + cell.bottom) / 2.0;
    let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
    // off-ladder: a slider track needs to read against its Lamp fill
    let glass = palette.sheen.is_some();
    let (wash, track, surface) = if glass {
        (0.19, 0.08, crate::theme::TextSurface::Quick)
    } else {
        (0.40, 0.30, crate::theme::TextSurface::Hover)
    };
    let label = palette.text_ink(1.0, 1.0, surface, false);
    let (wash, track) = palette.level(wash, track, label);
    draw_track(context, palette, &shape, track)?;
    let width = ((cell.right - cell.left) * f32::from(percent.min(100)) / 100.0).max(32.0 * scale);
    let fill = D2D_RECT_F {
        right: cell.left + width,
        ..cell
    };
    let level = if muted {
        let (gray, faint) = palette.accent_dim(true, 0.16);
        with_alpha(gray, faint.min(wash))
    } else {
        with_alpha(palette.accent, wash)
    };
    // SAFETY: the live Direct2D context copies the brush and capsule values.
    unsafe {
        let brush = context.CreateSolidColorBrush(&level, None)?;
        context.FillRoundedRectangle(
            &rounded(fill, ((cell.bottom - cell.top) / 2.0).min(width / 2.0)),
            &brush,
        );
    }
    let glyph = if name == "Volume" {
        Glyph::speaker(percent, muted)
    } else {
        Glyph::Sun
    };
    let font = Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let level = if muted {
        "Muted".to_owned()
    } else {
        format!("{percent}%")
    };
    face::over_level(context, palette, cell, fill.right, |palette| {
        disc(
            context,
            (cell.left + 4.0 * scale, middle),
            (28.0, 16.0),
            (glyph, if hover { 0.30 } else { 0.20 }, STRONG),
            (scale, palette),
        )?;
        let ink = text_ink(palette, 1.0, 1.0, surface, false);
        draw_text(
            context,
            name,
            &font,
            D2D_RECT_F {
                left: cell.left + 40.0 * scale,
                right: cell.right - 70.0 * scale,
                ..cell
            },
            ink,
        )?;
        draw_text(
            context,
            &level,
            &Font {
                size: BODY * scale,
                align: DWRITE_TEXT_ALIGNMENT_TRAILING,
                ..font
            },
            D2D_RECT_F {
                left: cell.right - 70.0 * scale,
                right: cell.right - 14.0 * scale,
                ..cell
            },
            ink,
        )
    })?;
    if hover && palette.high_contrast.is_some() {
        // The other themes lighten the disc; high contrast has only the hover outline.
        face::wash(
            context,
            palette,
            &shape,
            (palette.accent, 0.0),
            (1.0, scale),
        )?;
    }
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
