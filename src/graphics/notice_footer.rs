use super::*;
use crate::power::Step;
use crate::theme::Stand;
use windows::Win32::Graphics::{
    Direct2D::{D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, ID2D1Geometry},
    DirectWrite::{DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_WORD_WRAPPING_WRAP},
};

/// The notch shadow's strength and the body that casts it: all a shadow paint depends on.
pub fn shadow_frame(scene: &NotchScene) -> (f32, layout::NotchShape) {
    let open = motion::smooth(scene.progress);
    let strength = if scene.extra.footer() {
        open.max(0.55 * scene.fx.notice)
    } else {
        open
    };
    cast(
        strength,
        layout::notch_shape(scene.progress, scene.track.is_some()),
    )
}

/// A closed notch casts nothing, so its changing width is no new frame.
fn cast(strength: f32, shape: layout::NotchShape) -> (f32, layout::NotchShape) {
    if strength > 0.0 {
        (strength, shape)
    } else {
        (0.0, layout::NOTCH)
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
        let fading_ink = |fade| text_ink(p, 1.0, fade, text_surface, false);
        if !footer.compact {
            let shape = rounded(plate, footer.plate_radius());
            face::surface(context, p, &shape, (RAISED, Stand::Rest), (1.0, scale))?;
        }
        if scene.extra.mark() == Mark::Beads
            && let Some(lines) = text.split_once('\n')
        {
            let wash = footer.hover == Some(layout::Part::Row);
            return adhkar_row(context, scene, (plate, wash), lines, p);
        }
        if let Some(read) = scene.water.filter(|_| scene.extra.mark() == Mark::Glass) {
            // The glass is the mark itself, no disc: the tile's glass, level and ripple, at 32 DIP (24 open).
            let disc = rect(footer.disc());
            let size = if footer.compact { 32.0 } else { 24.0 } * scale;
            let now = Instant::now();
            glyphs::glass(
                context,
                pixel_square(
                    (disc.left + disc.right) / 2.0 - size / 2.0,
                    (disc.top + disc.bottom) / 2.0 - size / 2.0,
                    size,
                ),
                read.level_now(now),
                read.wave(now),
                (p, footer.compact),
                ink(STRONG),
            )?;
        } else if let Some(glyph) = mark_glyph(scene.extra.mark()) {
            // Each notice's object is its character: drawn big with no disc, and it plays one move while the row
            // reveals (the notice tween, no clock of its own).
            let disc = rect(footer.disc());
            let size = (if footer.compact { 32.0 } else { 24.0 }) * scale;
            let (dx, dy, grow) = entry_move(scene.extra.mark(), scene.fx.notice);
            let size = size * grow;
            glyphs::draw(
                context,
                pixel_square(
                    (disc.left + disc.right) / 2.0 - size / 2.0 + dx * scale,
                    (disc.top + disc.bottom) / 2.0 - size / 2.0 + dy * scale,
                    size,
                ),
                glyph,
                ink(STRONG),
            )?;
        } else if scene.extra.mark() == Mark::Eyes {
            // An agent's eyes: two accent capsules, the notch's own look.
            let disc = rect(footer.disc());
            let size = (if footer.compact { 32.0 } else { 24.0 }) * scale;
            let (_, _, grow) = entry_move(Mark::Eyes, scene.fx.notice);
            let unit = size * grow / 24.0;
            let (cx, cy) = (
                (disc.left + disc.right) / 2.0,
                (disc.top + disc.bottom) / 2.0,
            );
            for left in [4.5, 14.5] {
                let x = cx + (left - 12.0) * unit;
                fill(
                    D2D_RECT_F {
                        left: x,
                        top: cy - 6.0 * unit,
                        right: x + 5.0 * unit,
                        bottom: cy + 6.0 * unit,
                    },
                    2.5 * unit,
                    with_alpha(p.accent, 1.0),
                )?;
            }
        } else {
            // No disc: the line starts where it would.
            copy.left = plate.left + (if footer.compact { 8.0 } else { 16.0 }) * scale;
        }
        let font = Font {
            family: TEXT_FONT,
            size: 13.0 * scale,
            // A hello line is a quiet hint, not an alert.
            weight: if matches!(scene.extra, Extra::Hello(_)) {
                DWRITE_FONT_WEIGHT_NORMAL
            } else {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            },
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let progress = match scene.extra {
            Extra::Progress(percent) | Extra::Update(Step::Getting(percent)) => Some(percent),
            _ => None,
        };
        let bell = matches!(scene.extra, Extra::Bell | Extra::Toast);
        let (title, subtitle) = split_copy(text, bell);
        if copy.right > copy.left {
            if bell && subtitle.is_none() && title.chars().count() > WRAP_AT {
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
                // After Drink the new title fades in over the old one.
                match scene.water.filter(|_| scene.extra != Extra::Water) {
                    Some(read) if read.answering(Instant::now()).is_some() => {
                        let fade = read.answering(Instant::now()).map_or(1.0, |fade| fade.1);
                        draw_text(context, &read.was, &font, line(top), fading_ink(1.0 - fade))?;
                        draw_text(context, title, &font, line(top), fading_ink(fade))?;
                    }
                    _ => draw_text(context, title, &font, line(top), copy_ink(1.0))?,
                }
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
                    if p.high_contrast.is_some() {
                        draw_track(context, p, &rounded(track, radius), 1.0)?;
                    } else {
                        fill(track, radius, ink(SELECTED))?;
                    }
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
            Stand::Rest,
            text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Stacked, false),
            p.ink,
        );
        let buttons_fade = scene
            .water
            .and_then(|read| read.answering(Instant::now()))
            .map_or(0.0, |fade| fade.0);
        let labels = match scene.extra {
            Extra::Snooze => ("Snooze", "Done"),
            Extra::Water => ("Snooze", "Drink"),
            // Dismiss takes Later's place when it could not ask again (and its own slot beside Later otherwise).
            Extra::Track(later) => (if later { "Later" } else { "Dismiss" }, "Prayed"),
            // The old buttons fade out after Drink (their hits died with the notice's extra).
            Extra::Peek(Mark::Glass) if buttons_fade > 0.0 => ("Snooze", "Drink"),
            Extra::Eject(_) => ("", "Eject"),
            Extra::Peek(Mark::Prayer) => ("", "Mute"),
            Extra::Catch(_) => ("", "Record"),
            Extra::Update(Step::Offer) => ("Later", "Update"),
            Extra::Update(Step::OpenRelease) => ("", "Open release page"),
            Extra::Update(Step::Getting(_)) => ("", "Cancel"),
            Extra::Update(Step::Ready) => ("Later", "Restart"),
            Extra::Hello(true) => ("", "Skip"),
            _ => return Ok(()),
        };
        // Cancel and the hello's Skip are quiet buttons: only Update and Restart are the primary action.
        let primary = if neutral
            || matches!(
                scene.extra,
                Extra::Update(Step::Getting(_) | Step::OpenRelease) | Extra::Hello(_)
            ) {
            quiet
        } else {
            (
                Stand::Selected,
                text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Primary, false),
                p.main_button().1,
            )
        };
        let button = |slot: Option<Bounds>,
                      label,
                      (stand, front, wash): (Stand, super::text_ink::TextPaint, (u8, u8, u8)),
                      hovered|
         -> Result<()> {
            let Some(slot) = slot.map(rect) else {
                return Ok(());
            };
            let radius = (slot.bottom - slot.top) / 2.0;
            let fade = |mut color: D2D1_COLOR_F| {
                if scene.extra != Extra::Water && buttons_fade > 0.0 {
                    color.a *= buttons_fade;
                }
                color
            };
            let shape = rounded(slot, radius);
            if stand == Stand::Selected {
                fill(slot, radius, fade(with_alpha(p.main_button().0, 1.0)))?;
            } else {
                let shown = (fade(with_alpha(p.ink, 1.0)).a, scale);
                face::surface(context, p, &shape, (SELECTED, stand), shown)?;
            }
            if hovered {
                let p = &p.on(stand);
                face::wash(context, p, &shape, (wash, HOVER), (1.0, scale))?;
            }
            draw_text(
                context,
                label,
                &action,
                slot,
                super::text_ink::TextPaint {
                    color: fade(front.color),
                    backing: front.backing.map(fade),
                },
            )
        };
        button(
            footer.dismiss,
            "Dismiss",
            quiet,
            footer.hover == Some(layout::Part::Dismiss),
        )?;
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

/// The adhkar row (spec section 4): a quiet bead ring at the left that turns one bead as the row enters, the Arabic
/// line over its meaning, both centred, and a capsule wash while the pointer is on a row a click opens.
fn adhkar_row(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    (plate, wash): (D2D_RECT_F, bool),
    (arabic, meaning): (&str, &str),
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    let ink = |alpha| with_alpha(p.ink, p.ink_alpha(alpha * scene.fx.notice));
    if wash {
        let shape = rounded(plate, (plate.bottom - plate.top) / 2.0);
        let over = (HOVER, Stand::Hover);
        face::surface(context, p, &shape, over, (scene.fx.notice, scale))?;
    }
    let middle = (plate.top + plate.bottom) / 2.0;
    let ring = pixel_square(
        plate.left + 12.0 * scale,
        middle - 12.0 * scale,
        24.0 * scale,
    );
    // SAFETY: reads and restores the frame's transform around one glyph.
    let base = unsafe {
        let mut base = Matrix3x2::identity();
        context.GetTransform(&mut base);
        base
    };
    let turn = if motion::calm() {
        0.0
    } else {
        60.0 * (1.0 - scene.fx.notice.clamp(0.0, 1.0))
    };
    // SAFETY: a transform on the live context, put back right after the glyph.
    unsafe {
        let centre = Vector2 {
            X: (ring.left + ring.right) / 2.0,
            Y: middle,
        };
        context.SetTransform(&(Matrix3x2::rotation_around(turn, centre) * base));
    }
    let drawn = glyphs::draw(context, ring, Glyph::Dhikr, ink(SECONDARY));
    // SAFETY: restores what was read above.
    unsafe { context.SetTransform(&base) };
    drawn?;
    let line = |top: f32, height: f32| D2D_RECT_F {
        left: plate.left + 36.0 * scale,
        right: plate.left + 278.0 * scale,
        top: plate.top + top * scale,
        bottom: plate.top + (top + height) * scale,
    };
    // The list's own name, or a phrase to say.
    let names = [
        crate::prayer_tab::MORNING_LINE,
        crate::prayer_tab::EVENING_LINE,
    ];
    let size = if names.iter().any(|line| line.starts_with(arabic)) {
        arabic::Size::Name
    } else {
        arabic::Size::Notice
    };
    arabic::draw(
        context,
        arabic,
        line(5.0, 26.0),
        size,
        scale,
        text_ink(
            p,
            scene.fx.notice,
            1.0,
            crate::theme::TextSurface::Body,
            false,
        ),
    )?;
    let small = Font {
        family: TEXT_FONT,
        size: 12.0 * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    draw_text(
        context,
        meaning,
        &small,
        line(31.0, 16.0),
        text_ink(
            p,
            SECONDARY * scene.fx.notice,
            1.0,
            crate::theme::TextSurface::Body,
            false,
        ),
    )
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

/// The one move a notice's character plays while its row reveals (`t` is the reveal, 0 to 1): a sway, a slide or a
/// pop, as a shift in DIPs and a size factor. It ends at rest, so nothing draws after the reveal.
fn entry_move(mark: Mark, t: f32) -> (f32, f32, f32) {
    let u = (1.0 - t).clamp(0.0, 1.0);
    match mark {
        Mark::Bell | Mark::Clock => (2.5 * u * (t * std::f32::consts::TAU * 2.0).sin(), 0.0, 1.0),
        Mark::Prayer => (0.0, 6.0 * u, 1.0),
        Mark::Moon | Mark::Rain | Mark::Download => (0.0, -5.0 * u, 1.0),
        Mark::Info => (0.0, 3.0 * u, 1.0),
        Mark::Drive => (-8.0 * u, 0.0, 1.0),
        _ => (0.0, 0.0, 1.0 - 0.2 * u),
    }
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
        Mark::Sun => Glyph::Sun,
        Mark::Drive => Glyph::Drive,
        Mark::Keys => Glyph::Keys,
        Mark::Rain => Glyph::Rain,
        Mark::Info | Mark::Notice => Glyph::Info,
        Mark::Download => Glyph::Download,
        Mark::Check => Glyph::Check,
        Mark::Moon => Glyph::MoonTheme,
        Mark::Beads => Glyph::Dhikr,
        Mark::Eyes => return None,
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
    use super::{cast, layout, split_copy};

    #[test]
    fn the_shadow_is_redrawn_when_the_page_height_changes_but_not_for_a_closed_notch() {
        let taller = layout::NotchShape {
            height: layout::NOTCH.height + 100.0,
            ..layout::NOTCH
        };
        assert_ne!(cast(1.0, taller), cast(1.0, layout::NOTCH));
        assert_eq!(cast(0.0, taller), cast(0.0, layout::NOTCH));
    }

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
