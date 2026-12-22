//! The Weather page and its hours/days switch.
use super::*;

const TILE_W: f32 = 168.0;

/// Preserve the normal type sizes where possible. Six columns leave 28 DIPs each,
/// so longer local time labels and signed temperatures may need a smaller face.
fn hour_font(mut font: Font, text: &str, pitch: f32, scale: f32) -> Result<Font> {
    if pitch < TILE_W / 4.0 && text.chars().count() > 3 {
        let room = (pitch - 2.0) * scale;
        let width = text_width(text, &font)?;
        if width > room {
            font.size *= room / width;
        }
    }
    Ok(font)
}

/// The Weather header's hours/days disc (`layout::days_button`): no fill on hours; on days the selected fill
/// and the accent glyph, both following the switch (`fx.days`).
pub(super) fn days_disc(g: &Page, scene: &NotchScene) -> Result<()> {
    let days = scene.fx.days.clamp(0.0, 1.0);
    let disc = g.slot(layout::days_button(scene.dpi));
    g.faded(days).surface(disc, None, RAISED, Stand::Selected)?;
    let inset = ((disc.right - disc.left - 16.0 * g.scale) / 2.0).round();
    let square = D2D_RECT_F {
        left: disc.left + inset,
        top: disc.top + inset,
        right: disc.right - inset,
        bottom: disc.bottom - inset,
    };
    let on = g.p.on(Stand::Selected);
    let (from, to) = (g.ink(STRONG), Page { p: &on, ..*g }.accent(1.0));
    let mix = |a: f32, b: f32| a + (b - a) * days;
    let colour = D2D1_COLOR_F {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    };
    glyphs::draw(g.context, square, Glyph::Ahead, colour)
}

/// Whether the range still fits after the condition on the 148 DIP left of the hours tile, 8 between them.
fn range_fits(cond: f32, range: f32) -> bool {
    cond + 8.0 + range <= 148.0
}

pub(super) fn weather_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(view) = scene.weather else {
        return Ok(());
    };
    if let Some(message) = view.message {
        return g.message(message, view.action);
    }
    // A report 6 h old or more dims to the secondary ink.
    let hero = if view.stale { SECONDARY } else { 1.0 };
    glyphs::draw(
        g.context,
        g.at(layout::PAD, 40.0, 36.0, 36.0),
        Glyph::weather(view.icon),
        g.icon(hero),
    )?;
    g.text(
        &view.temp,
        &g.display(HERO_L, BOLD, LEAD),
        g.at(60.0, 36.0, 108.0, 42.0),
        g.text_ink(hero, crate::theme::TextSurface::Body),
    )?;
    // The hours (or the days) sit together on one soft tile filling the band, so the strip reads as a unit.
    let tile_x = layout::PAD + 328.0 - TILE_W;
    // The range shares the condition's line, ending 12 before the tile. A condition that leaves it no room (a long
    // rain line) keeps its whole text and the range hides: the days tile still has it.
    let cond_font = g.font(BODY, NORMAL, LEAD);
    let range_font = g.font(
        CAPTION,
        NORMAL,
        windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
    );
    let range_w = super::text_width(&view.range, &range_font)? / g.scale;
    let cond_w = super::text_width(&view.cond, &cond_font)? / g.scale;
    let range_shows = !view.range.is_empty() && range_fits(cond_w, range_w);
    let cond_end = tile_x - 12.0 - if range_shows { range_w + 8.0 } else { 0.0 };
    g.text(
        &view.cond,
        &cond_font,
        g.at(layout::PAD, 84.0, cond_end - layout::PAD, 16.0),
        g.text_ink(
            if view.rain { 1.0 } else { STRONG },
            crate::theme::TextSurface::Body,
        ),
    )?;
    if range_shows {
        g.text(
            &view.range,
            &range_font,
            g.at(tile_x - 12.0 - 60.0, 84.0, 60.0, 16.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )?;
    }
    g.tile(g.at(
        tile_x,
        layout::BODY_Y,
        TILE_W,
        layout::BODY_END - layout::BODY_Y,
    ))?;
    // The switch goes out then in: the hours fade and slide 8 left over its first half, the days fade in from
    // 8 right over the second (and back the other way). The tile stays.
    let t = scene.fx.days.clamp(0.0, 1.0);
    let (hours, days) = ((1.0 - 2.0 * t).max(0.0), (2.0 * t - 1.0).max(0.0));
    let shift = -8.0 * (1.0 - hours);
    // The cells share the tile: its width divided by the hours (or days) there are.
    let pitch = |count: usize| TILE_W / count.max(1) as f32;
    let hour_pitch = pitch(view.hours.len().min(crate::weather::HOURS));
    for (index, cell) in view
        .hours
        .iter()
        .take(crate::weather::HOURS)
        .enumerate()
        .filter(|_| hours > 0.0)
    {
        let x = tile_x + hour_pitch * index as f32 + shift;
        g.text(
            &cell.label,
            &hour_font(
                g.font(CAPTION, NORMAL, MIDDLE),
                &cell.label,
                hour_pitch,
                g.scale,
            )?,
            g.at(x, 52.0, hour_pitch, 12.0),
            text_ink(
                g.p,
                SECONDARY,
                g.reveal * hours,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
        glyphs::draw(
            g.context,
            g.at(x + (hour_pitch - 14.0) / 2.0, 66.0, 14.0, 14.0),
            Glyph::weather(cell.icon),
            g.icon(STRONG * hours),
        )?;
        g.text(
            &cell.temp,
            &hour_font(g.font(BODY, SEMI, MIDDLE), &cell.temp, hour_pitch, g.scale)?,
            g.at(x, 83.0, hour_pitch, 14.0),
            text_ink(
                g.p,
                1.0,
                g.reveal * hours,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
    }
    // An empty side says why in the tile, in the side's own fade.
    for (shown, empty, x, line) in [
        (
            hours,
            view.hours.is_empty(),
            shift,
            "Hours return on next update",
        ),
        (
            days,
            view.days.is_empty(),
            8.0 * (1.0 - days),
            "Days arrive on next update",
        ),
    ] {
        if shown > 0.0 && empty {
            g.text(
                line,
                &g.font(CAPTION, NORMAL, MIDDLE),
                g.at(tile_x + x, 68.0, TILE_W, 16.0),
                text_ink(
                    g.p,
                    SECONDARY,
                    g.reveal * shown,
                    crate::theme::TextSurface::Raised,
                    false,
                ),
            )?;
        }
    }
    let shift = 8.0 * (1.0 - days);
    for (index, cell) in view.days.iter().take(4).enumerate().filter(|_| days > 0.0) {
        let x = tile_x + pitch(view.days.len()) * index as f32 + shift;
        let row = |y: f32, h: f32| g.at(x, y, pitch(view.days.len()), h);
        g.text(
            cell.label,
            &g.font(CAPTION, NORMAL, MIDDLE),
            row(51.0, 11.0),
            text_ink(
                g.p,
                SECONDARY,
                g.reveal * days,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
        glyphs::draw(
            g.context,
            g.at(x + (pitch(view.days.len()) - 14.0) / 2.0, 63.0, 14.0, 14.0),
            Glyph::weather(cell.icon),
            g.icon(STRONG * days),
        )?;
        g.text(
            &cell.hi,
            &g.font(BODY, SEMI, MIDDLE),
            row(78.0, 12.0),
            text_ink(
                g.p,
                1.0,
                g.reveal * days,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
        g.text(
            &cell.lo,
            &g.font(CAPTION, NORMAL, MIDDLE),
            row(91.0, 11.0),
            text_ink(
                g.p,
                SECONDARY,
                g.reveal * days,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
    }
    g.footer(scene, &view.footer, TERTIARY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_hours_fit_with_local_times_and_signed_temperatures() {
        let pitch = TILE_W / crate::weather::HOURS as f32;
        assert_eq!(pitch, 28.0);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (text, size, weight) in [("12 PM", CAPTION, NORMAL), ("-148°", BODY, SEMI)] {
                let font = Font {
                    family: TEXT_FONT,
                    size: size * scale,
                    weight,
                    designator: 1.0,
                    align: MIDDLE,
                };
                let fitted = hour_font(font, text, pitch, scale).unwrap();
                assert!(text_width(text, &fitted).unwrap() <= (pitch - 1.0) * scale);
            }
        }
    }

    #[test]
    fn a_long_rain_line_hides_the_range_rather_than_trim() {
        // Widths measured in Segoe UI Variable (cook/design/rain-chance.md).
        assert!(range_fits(86.0, 51.0), "Rain from 12 pm and H 31°  L 19°");
        assert!(!range_fits(86.0, 61.0), "and H -12°  L -20°");
    }
}
