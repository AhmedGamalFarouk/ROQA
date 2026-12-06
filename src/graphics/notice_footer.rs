use super::*;
use crate::power::Step;
use windows::Win32::Graphics::{
    Direct2D::{D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, ID2D1Geometry},
    DirectWrite::{DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_WORD_WRAPPING_WRAP},
};

pub(super) fn shadow_strength(scene: &NotchScene) -> f32 {
    let open = motion::smooth(scene.progress);
    if scene.extra.footer() {
        open.max(0.55 * scene.fx.notice)
    } else {
        open
    }
}

pub(super) fn glance_body(scene: &NotchScene, body: D2D_RECT_F, scale: f32) -> D2D_RECT_F {
    if !scene.extra.footer() || motion::reveal(scene.progress) > 0.0 {
        return body;
    }
    let shape = layout::notch_shape_with_notice(scene.progress, scene.track.is_some(), false);
    let offset = (body.right - body.left - (shape.width * scale).round()) / 2.0;
    D2D_RECT_F {
        left: body.left + offset.floor(),
        right: body.right - offset.ceil(),
        bottom: body.top + (shape.height * scale).round(),
        ..body
    }
}

pub(super) fn draw(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    outline: &ID2D1PathGeometry,
    p: &Palette,
) -> Result<()> {
    let (Some(footer), Some(text)) = (scene.footer, scene.notice) else {
        return Ok(());
    };
    let scale = scene.dpi as f32 / 96.0;
    let rect = |slot: Bounds| D2D_RECT_F {
        left: body.left + slot.x as f32,
        top: body.top + slot.y as f32,
        right: body.left + (slot.x + slot.width) as f32,
        bottom: body.top + (slot.y + slot.height) as f32,
    };
    let plate = rect(footer.plate);
    let mut copy = rect(footer.text);
    let alpha = scene.fx.notice
        * if footer.compact {
            1.0
        } else {
            motion::reveal(scene.progress)
        };
    let mut mask = D2D1_LAYER_PARAMETERS1 {
        contentBounds: plate,
        geometricMask: ManuallyDrop::new(Some(outline.cast::<ID2D1Geometry>()?)),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity: alpha,
        opacityBrush: ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    };
    // SAFETY: the live context and the referenced outline outlive the layer. Pop on all draw results.
    unsafe { context.PushLayer(&mask, None) };
    let painted = (|| {
        let fill = |rect: D2D_RECT_F, radius, color| -> Result<()> {
            // SAFETY: the brush and the draw are local to this live layer.
            unsafe {
                let brush = context.CreateSolidColorBrush(&color, None)?;
                context.FillRoundedRectangle(&rounded(rect, radius), &brush);
            }
            Ok(())
        };
        let ink = |alpha| with_alpha(p.ink, p.ink_alpha(alpha));
        let text_surface = if footer.compact {
            crate::theme::TextSurface::Body
        } else {
            crate::theme::TextSurface::Raised
        };
        let copy_ink = |alpha| text_ink(p, alpha, 1.0, text_surface, false);
        if !footer.compact {
            fill(plate, footer.plate_radius(), with_alpha(p.ink, RAISED))?;
        }
        if let Some(glyph) = mark_glyph(scene.extra.mark()) {
            let disc = rect(footer.disc());
            fill(
                disc,
                (disc.right - disc.left) / 2.0,
                with_alpha(p.ink, HOVER),
            )?;
            let size = 16.0 * scale;
            glyphs::draw(
                context,
                pixel_square(
                    (disc.left + disc.right) / 2.0 - size / 2.0,
                    (disc.top + disc.bottom) / 2.0 - size / 2.0,
                    size,
                ),
                glyph,
                ink(STRONG),
            )?;
        } else {
            // No disc: the line starts where it would.
            copy.left = plate.left + 16.0 * scale;
        }
        let font = Font {
            family: TEXT_FONT,
            size: 13.0 * scale,
            weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let progress = match scene.extra {
            Extra::Progress(percent) | Extra::Update(Step::Getting(percent)) => Some(percent),
            _ => None,
        };
        let (title, subtitle) = split_copy(text, scene.extra == Extra::Bell);
        if copy.right > copy.left {
            if scene.extra == Extra::Bell && subtitle.is_none() && title.chars().count() > WRAP_AT {
                let wrapped = Font {
                    weight: DWRITE_FONT_WEIGHT_NORMAL,
                    ..font
                };
                bell_text(
                    context,
                    text,
                    wrapped,
                    copy,
                    scale,
                    footer.compact,
                    copy_ink(1.0),
                )?;
            } else if subtitle.is_some() || progress.is_some() {
                let top = plate.top + (plate.bottom - plate.top - 32.0 * scale) / 2.0;
                let line = |top| D2D_RECT_F {
                    top,
                    bottom: top + 16.0 * scale,
                    ..copy
                };
                draw_text(context, title, &font, line(top), copy_ink(1.0))?;
                if let Some(percent) = progress {
                    // A quiet track with the accent fill: the one progress fill, in the subtitle's slot.
                    let mid = top + 24.0 * scale;
                    let track = D2D_RECT_F {
                        top: mid - 2.0 * scale,
                        bottom: mid + 2.0 * scale,
                        ..copy
                    };
                    let fraction = f32::from(percent.min(100)) / 100.0;
                    let radius = 2.0 * scale;
                    fill(track, radius, ink(SELECTED))?;
                    fill(
                        D2D_RECT_F {
                            right: track.left + (track.right - track.left) * fraction,
                            ..track
                        },
                        radius,
                        with_alpha(p.accent, 1.0),
                    )?;
                } else if let Some(subtitle) = subtitle {
                    let small = Font {
                        size: 12.0 * scale,
                        weight: DWRITE_FONT_WEIGHT_NORMAL,
                        ..font
                    };
                    draw_text(
                        context,
                        subtitle,
                        &small,
                        line(top + 16.0 * scale),
                        copy_ink(SECONDARY),
                    )?;
                }
            } else {
                draw_text(context, title, &font, copy, copy_ink(1.0))?;
            }
        }
        let neutral = !footer.compact
            && match scene.tab {
                Tab::Media => scene.track.is_some(),
                Tab::Timer => scene.timer.is_some_and(|timer| !timer.done),
                _ => false,
            };
        let action = Font {
            size: 12.0 * scale,
            align: DWRITE_TEXT_ALIGNMENT_CENTER,
            ..font
        };
        let quiet = (
            with_alpha(p.ink, SELECTED),
            text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Stacked, false),
            p.ink,
        );
        let labels = match scene.extra {
            Extra::Snooze => ("Snooze", "Done"),
            Extra::Water => ("Later", "Drank"),
            Extra::Eject(_) => ("", "Eject"),
            Extra::Update(Step::Offer) => ("Later", "Update"),
            Extra::Update(Step::OpenRelease) => ("", "Open release page"),
            Extra::Update(Step::Getting(_)) => ("", "Cancel"),
            Extra::Update(Step::Ready) => ("Later", "Restart"),
            _ => return Ok(()),
        };
        // Cancel is a quiet button: only Update and Restart are the primary action.
        let primary = if neutral
            || matches!(
                scene.extra,
                Extra::Update(Step::Getting(_) | Step::OpenRelease)
            ) {
            quiet
        } else {
            (
                with_alpha(p.accent, 1.0),
                text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Primary, false),
                p.ink_on_accent(),
            )
        };
        let button = |slot: Option<Bounds>, label, (back, front, wash), hovered| -> Result<()> {
            let Some(slot) = slot.map(rect) else {
                return Ok(());
            };
            let radius = (slot.bottom - slot.top) / 2.0;
            fill(slot, radius, back)?;
            if hovered {
                fill(slot, radius, with_alpha(wash, HOVER))?;
            }
            draw_text(context, label, &action, slot, front)
        };
        button(
            footer.quiet,
            labels.0,
            quiet,
            footer.hover == Some(layout::Part::Quiet),
        )?;
        button(
            footer.button,
            labels.1,
            primary,
            footer.hover == Some(layout::Part::Primary),
        )
    })();
    // SAFETY: balances the layer above and releases the owned geometry once it is no longer in use.
    unsafe {
        context.PopLayer();
        ManuallyDrop::drop(&mut mask.geometricMask);
    }
    painted
}

fn bell_text(
    context: &ID2D1DeviceContext,
    text: &str,
    mut font: Font,
    rect: D2D_RECT_F,
    scale: f32,
    compact: bool,
    ink: TextPaint,
) -> Result<()> {
    font.size = 13.0 * scale;
    let step = if compact { 14.0 } else { 16.0 } * scale;
    let layout = text_layout(text, &font, rect.right - rect.left, 2.0 * step)?;
    // SAFETY: the layout is local. DirectWrite wraps and trims at shaped cluster boundaries.
    unsafe {
        layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
        layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, step, 0.8 * step)?;
    }
    let top = (rect.top + rect.bottom) / 2.0 - step;
    draw_layout(context, &layout, D2D_RECT_F { top, ..rect }, ink)
}

fn mark_glyph(mark: Mark) -> Option<Glyph> {
    Some(match mark {
        Mark::None => return None,
        Mark::Bell => Glyph::Bell,
        Mark::Clock => Glyph::Clock,
        Mark::Glass => Glyph::Glass,
        Mark::Prayer => Glyph::Prayer,
        Mark::Timer => Glyph::Timer,
        Mark::Battery => Glyph::Battery,
        Mark::Charging => Glyph::Charging,
        Mark::Speaker => Glyph::Speaker,
        Mark::Muted => Glyph::Muted,
        Mark::Drive => Glyph::Drive,
        Mark::Keys => Glyph::Keys,
        Mark::Rain => Glyph::Rain,
        Mark::Info | Mark::Notice => Glyph::Info,
        Mark::Download => Glyph::Download,
        Mark::Check => Glyph::Check,
    })
}

/// Longer than this with no title and subtitle split, a bell line wraps over two lines instead.
const WRAP_AT: usize = 30;

/// Splits a notice line into a title and a subtitle (`"Title\nSubtitle"`, a Bell's `"App: text"`, or the first
/// sentence); a trailing full stop is dropped from both.
fn split_copy(text: &str, bell: bool) -> (&str, Option<&str>) {
    let (title, subtitle) = if let Some(at) = text.find('\n') {
        (&text[..at], Some(&text[at + 1..]))
    } else if bell
        && let Some(at) = text
            .find(": ")
            .filter(|&at| text[..at].chars().count() <= 24)
    {
        (&text[..at], Some(&text[at + 2..]))
    } else if let Some(at) = text.find(". ") {
        (&text[..at], Some(&text[at + 2..]))
    } else {
        (text, None)
    };
    fn trim(line: &str) -> &str {
        line.strip_suffix('.').unwrap_or(line)
    }
    (
        trim(title),
        subtitle.map(trim).filter(|line| !line.is_empty()),
    )
}

#[cfg(test)]
mod tests {
    use super::split_copy;

    #[test]
    fn copy_splits_at_a_newline_a_bell_colon_or_the_first_sentence() {
        assert_eq!(
            split_copy("Time for water\nOne of eight", false),
            ("Time for water", Some("One of eight"))
        );
        assert_eq!(
            split_copy("Mail: Alice, lunch at noon?", true),
            ("Mail", Some("Alice, lunch at noon?"))
        );
        assert_eq!(split_copy("Mail: Alice", false), ("Mail: Alice", None));
        assert_eq!(
            split_copy("Couldn't read settings. Changes won't save.", false),
            ("Couldn't read settings", Some("Changes won't save"))
        );
        assert_eq!(
            split_copy("Snoozed for 10 min.", false),
            ("Snoozed for 10 min", None)
        );
        let long = format!("{}: text", "x".repeat(25));
        assert_eq!(split_copy(&long, true), (long.as_str(), None));
    }
}
