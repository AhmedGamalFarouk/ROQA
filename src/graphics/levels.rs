//! The approved roomier sliders, isolated from generic lists and Command Center.
use super::*;
use crate::dock_menu::{
    Item,
    levels::{self, Origin, Role},
};
use std::sync::Arc;

pub(crate) struct Scene<'a> {
    pub layout: &'a levels::Layout,
    pub origin: Origin,
    pub items: &'a [Item],
    pub titles: &'a [String],
    pub icons: &'a [Option<Arc<IconPixels>>],
    pub offset: usize,
    pub selected: Option<usize>,
    pub icon_hover: Option<usize>,
    pub reveal: f32,
}

impl Canvas {
    pub(crate) fn paint_levels(&self, scene: &Scene) -> Result<()> {
        let p = self.palette;
        let scale = scene.layout.dpi as f32 / 96.0;
        self.draw(|context, origin| {
            let panel = surface_rect(origin, scene.layout.panel);
            let stretch = 0.94 + 0.06 * scene.reveal;
            // SAFETY: the live context copies the popup's existing reveal transform.
            unsafe {
                context.SetTransform(&Matrix3x2 {
                    M11: stretch,
                    M22: stretch,
                    M12: 0.0,
                    M21: 0.0,
                    M31: (panel.left + panel.right) / 2.0 * (1.0 - stretch),
                    M32: panel.bottom * (1.0 - stretch),
                });
            }
            self.panel(
                context,
                panel,
                (40.0 * scale).min((panel.bottom - panel.top) / 2.0),
            )?;
            let font = Font {
                family: TEXT_FONT,
                size: LABEL * scale,
                weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_MEDIUM,
                designator: 1.0,
                align: DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let ink = text_ink(&p, STRONG, 1.0, crate::theme::TextSurface::Body, false);
            let over = (HOVER, crate::theme::Stand::Hover);
            for (index, &bounds) in scene.layout.rows.iter().enumerate() {
                let index = index + scene.offset;
                let item = scene.items[index];
                let role = scene.origin.role(index, item);
                let cell = surface_rect(origin, bounds);
                let name = scene.titles.get(index).map_or("", String::as_str);
                let box_at = |left: f32, top: f32, right: f32, height: f32| D2D_RECT_F {
                    left: cell.left + left * scale,
                    top: cell.top + top * scale,
                    right: cell.right - right * scale,
                    bottom: cell.top + (top + height) * scale,
                };
                if let Role::Device(current) = role {
                    if scene.selected == Some(index) {
                        let shape = rounded(cell, (cell.bottom - cell.top) / 2.0);
                        face::surface(context, &p, &shape, over, (1.0, scale))?;
                    }
                    if current {
                        let dot = pixel_square(
                            cell.left + 14.0 * scale,
                            cell.top + 19.0 * scale,
                            6.0 * scale,
                        );
                        capsule(context, dot, p.accent_dim(false, 1.0))?;
                    }
                    let font = Font {
                        weight: if current {
                            font.weight
                        } else {
                            DWRITE_FONT_WEIGHT_NORMAL
                        },
                        ..font
                    };
                    let text = box_at(32.0, 5.0, 16.0, 34.0);
                    let lines = device_lines(name, |line| {
                        text_width(line, &font).is_ok_and(|width| width <= text.right - text.left)
                    });
                    let line_height = 16.25 * scale;
                    let top = text.top
                        + if lines.1.is_empty() {
                            line_height / 2.0
                        } else {
                            0.0
                        };
                    for (i, line) in [lines.0, lines.1].iter().enumerate() {
                        draw_text(
                            context,
                            line,
                            &font,
                            D2D_RECT_F {
                                top: top + i as f32 * line_height,
                                bottom: top + (i + 1) as f32 * line_height,
                                ..text
                            },
                            ink,
                        )?;
                    }
                    continue;
                }
                let name_font = Font {
                    weight: if role == Role::Quiet {
                        DWRITE_FONT_WEIGHT_NORMAL
                    } else {
                        font.weight
                    },
                    ..font
                };
                draw_text(context, name, &name_font, box_at(0.0, 8.0, 60.0, 17.0), ink)?;
                if role == Role::Quiet {
                    continue;
                }
                let icon = surface_rect(origin, levels::icon(bounds, scene.layout.dpi));
                if scene.icon_hover == Some(index) {
                    let shape = rounded(icon, (icon.bottom - icon.top) / 2.0);
                    face::surface(context, &p, &shape, over, (1.0, scale))?;
                }
                let muted = matches!(item, Item::Level(_, true));
                let glyph_box = pixel_square(
                    icon.left + 6.0 * scale,
                    icon.top + 6.0 * scale,
                    20.0 * scale,
                );
                if let Some(pixels) = scene.icons.get(index).and_then(Option::as_deref) {
                    // SAFETY: bitmap and draw context are live for this paint.
                    unsafe {
                        context.DrawBitmap(
                            &upload(context, pixels)?,
                            Some(&glyph_box),
                            if muted { 0.40 } else { 1.0 },
                            D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                            None,
                            None,
                        );
                    }
                } else {
                    let glyph = if scene.origin == Origin::Brightness {
                        Glyph::Sun
                    } else {
                        Glyph::speaker(
                            match item {
                                Item::Level(p, _) => p,
                                _ => 0,
                            },
                            muted,
                        )
                    };
                    glyphs::draw(
                        context,
                        glyph_box,
                        glyph,
                        tint(p.ink_dim(false, if muted { 0.40 } else { STRONG })),
                    )?;
                }
                if let Role::State(reading) = role {
                    draw_text(
                        context,
                        if reading { "Reading" } else { "Not supported" },
                        &Font {
                            size: BODY * scale,
                            weight: DWRITE_FONT_WEIGHT_NORMAL,
                            ..font
                        },
                        box_at(40.0, 36.0, 0.0, 16.0),
                        text_ink(&p, SECONDARY, 1.0, crate::theme::TextSurface::Body, false),
                    )?;
                    continue;
                }
                let Item::Level(percent, muted) = item else {
                    continue;
                };
                let rail = surface_rect(origin, levels::rail(bounds, scene.layout.dpi));
                // off-ladder: the mixer track must remain readable beside the Lamp fill.
                draw_track(context, &p, &rounded(rail, 12.0 * scale), 0.30)?;
                let width = (rail.right - rail.left) * f32::from(percent.min(100)) / 100.0;
                if width > 0.0 {
                    capsule(
                        context,
                        D2D_RECT_F {
                            right: rail.left + width,
                            ..rail
                        },
                        p.accent_dim(muted, 0.40),
                    )?;
                }
                let value = if muted {
                    "Muted".to_owned()
                } else {
                    format!("{percent}%")
                };
                let value_box = D2D_RECT_F {
                    left: cell.right - 52.0 * scale,
                    ..box_at(0.0, 8.0, 0.0, 17.0)
                };
                draw_text(
                    context,
                    &value,
                    &Font {
                        align: DWRITE_TEXT_ALIGNMENT_TRAILING,
                        ..font
                    },
                    value_box,
                    ink,
                )?;
            }
            Ok(())
        })
    }
}

fn capsule(
    context: &ID2D1DeviceContext,
    rect: D2D_RECT_F,
    color: ((u8, u8, u8), f32),
) -> Result<()> {
    let radius = ((rect.right - rect.left) / 2.0).min((rect.bottom - rect.top) / 2.0);
    // SAFETY: the caller provides a live draw context; brush lives through this draw.
    unsafe {
        let brush = context.CreateSolidColorBrush(&tint(color), None)?;
        context.FillRoundedRectangle(&rounded(rect, radius), &brush);
    }
    Ok(())
}

/// Break only at whitespace; DirectWrite supplies measured end ellipsis on the second line.
fn device_lines(text: &str, fits: impl Fn(&str) -> bool) -> (&str, &str) {
    if fits(text) {
        return (text, "");
    }
    let cut = text
        .char_indices()
        .filter(|&(at, c)| c.is_whitespace() && fits(&text[..at]))
        .map(|(at, _)| at)
        .last();
    cut.map_or((text, ""), |at| {
        (text[..at].trim_end(), text[at..].trim_start())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_value_text_fits_its_reserved_box_at_every_scale() {
        for dpi in [96, 120, 144, 192] {
            let scale = dpi as f32 / 96.0;
            let font = Font {
                family: TEXT_FONT,
                size: LABEL * scale,
                weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_MEDIUM,
                designator: 1.0,
                align: DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            for percent in [0, 1, 50, 99, 100] {
                for value in [format!("{percent}%"), "Muted".into()] {
                    assert!(
                        text_width(&value, &font).unwrap() <= 52.0 * scale,
                        "{value} at {dpi} DPI"
                    );
                }
            }
            for name in [
                "Speakers (High Definition Audio Device connected through DisplayPort)",
                "An exceptionally long application name that must never cross into its percentage",
            ] {
                let layout = text_layout(name, &font, 236.0 * scale, 17.0 * scale).unwrap();
                let mut metrics = DWRITE_TEXT_METRICS::default();
                // SAFETY: layout and the output metrics are valid local objects.
                unsafe {
                    layout.GetMetrics(&mut metrics).unwrap();
                }
                assert_eq!(metrics.lineCount, 1);
                assert!(metrics.width <= 236.0 * scale);
            }
        }
    }

    #[test]
    fn device_names_wrap_at_spaces_and_keep_the_source_for_end_ellipsis() {
        assert_eq!(
            device_lines(
                "Speakers (High Definition Audio Device connected through DisplayPort)",
                |line| line.len() <= 35
            ),
            (
                "Speakers (High Definition Audio",
                "Device connected through DisplayPort)"
            )
        );
    }
}
