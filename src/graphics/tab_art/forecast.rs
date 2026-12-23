//! The Weather page: the place's weather now over one capsule of the next hours or days.
use super::*;

/// The capsule's content starts this far inside its ends, clear of the round corners.
const INSET: f32 = 4.0;
/// The room for the range and the source line, from the condition's edge to 8 before the switch.
const LINE_X: f32 = 138.0;
const LINE_W: f32 = 134.0;

pub(super) fn weather_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(view) = scene.weather else {
        return Ok(());
    };
    if let Some(message) = view.message {
        return g.message(message, view.action);
    }
    let body = crate::theme::TextSurface::Body;
    // A report 6 h old or more dims to the secondary ink.
    let hero = if view.stale { SECONDARY } else { 1.0 };
    glyphs::draw(
        g.context,
        g.at(layout::PAD, 53.0, 38.0, 38.0),
        Glyph::weather(view.icon),
        g.icon(hero),
    )?;
    g.text(
        &view.temp,
        &g.fitted(&view.temp, g.display(HERO_L, BOLD, LEAD), 64.0)?,
        g.at(70.0, layout::BODY_Y, 66.0, 40.0),
        g.text_ink(hero, body),
    )?;
    g.text(
        &view.cond,
        &g.fitted(&view.cond, g.font(LABEL, SEMI, LEAD), LINE_W)?,
        g.at(LINE_X, 53.0, LINE_W, 20.0),
        g.text_ink(1.0, body),
    )?;
    let range_font = g.font(BODY, NORMAL, LEAD);
    let source_font = g.font(CAPTION, NORMAL, LEAD);
    let width = |text: &str, font: &Font| Ok::<_, Error>(super::text_width(text, font)? / g.scale);
    let range_w = width(&view.range, &range_font)?;
    // The source always shows; the range gives way to a longer one ("Open-Meteo · updated 2 h ago"), as the days
    // still have it.
    let range_shows =
        !view.range.is_empty() && range_w + 6.0 + width(&view.footer, &source_font)? <= LINE_W;
    let mut source_x = LINE_X;
    if range_shows {
        g.text(
            &view.range,
            &range_font,
            g.at(LINE_X, 73.0, range_w + 1.0, 18.0),
            g.text_ink(SECONDARY, body),
        )?;
        source_x += range_w + 6.0;
    }
    let source_w = LINE_X + LINE_W - source_x;
    g.text(
        &view.footer,
        &g.fitted(&view.footer, source_font, source_w)?,
        g.at(source_x, 73.0, source_w, 18.0),
        g.text_ink(TERTIARY, body),
    )?;
    // The switch goes out then in: the hours fade and slide 8 left over its first half, the days fade in from
    // 8 right over the second (and back the other way). The capsule stays.
    let t = scene.fx.days.clamp(0.0, 1.0);
    g.switch(
        [0, 1].map(|half| g.slot(layout::days_switch(scene.dpi, half))),
        ["Hours", "Days"],
        t,
    )?;
    let strip = g.at(layout::PAD, layout::ROW_Y, STRIP_W, layout::ROW_H);
    g.choice(strip, false, Stand::Rest)?;
    let (hours, days) = ((1.0 - 2.0 * t).max(0.0), (2.0 * t - 1.0).max(0.0));
    let top = layout::ROW_Y;
    let cells = STRIP_W - 2.0 * INSET;
    if hours > 0.0 {
        let g = &g.faded(hours);
        let shown = &view.hours[..view.hours.len().min(crate::weather::HOURS)];
        let pitch = cells / shown.len().max(1) as f32;
        for (index, cell) in shown.iter().enumerate() {
            let x = layout::PAD + INSET + pitch * index as f32 - 8.0 * (1.0 - hours);
            label(g, &cell.label, (x, top, pitch))?;
            // The icon and the temperature (15, 3 between, about 22) sit centred as one.
            let left = x + (pitch - 40.0) / 2.0;
            icon(g, cell.icon, (left, top))?;
            g.text(
                &cell.temp,
                &g.fitted(&cell.temp, g.font(LABEL, SEMI, LEAD), 30.0)?,
                g.at(left + 18.0, top + 15.0, 31.0, 17.0),
                g.text_ink(1.0, crate::theme::TextSurface::Raised),
            )?;
        }
        if shown.is_empty() {
            empty(g, "Hours return on next update", strip)?;
        }
    }
    if days > 0.0 {
        let g = &g.faded(days);
        let pitch = cells / view.days.len().max(1) as f32;
        for (index, cell) in view.days.iter().enumerate() {
            let x = layout::PAD + INSET + pitch * index as f32 + 8.0 * (1.0 - days);
            label(g, cell.label, (x, top, pitch))?;
            let left = x + (pitch - 74.0) / 2.0;
            icon(g, cell.icon, (left, top))?;
            for (text, dx, weight, alpha) in [
                (&cell.hi, 18.0, SEMI, 1.0),
                (&cell.lo, 48.0, NORMAL, SECONDARY),
            ] {
                g.text(
                    text,
                    &g.fitted(text, g.font(LABEL, weight, LEAD), 28.0)?,
                    g.at(left + dx, top + 15.0, 29.0, 17.0),
                    g.text_ink(alpha, crate::theme::TextSurface::Raised),
                )?;
            }
        }
        if view.days.is_empty() {
            empty(g, "Days arrive on next update", strip)?;
        }
    }
    Ok(())
}

const STRIP_W: f32 = layout::NOTCH_EXPANDED.width - 2.0 * layout::PAD;

/// A cell's time or day over its reading.
fn label(g: &Page, text: &str, (x, top, pitch): (f32, f32, f32)) -> Result<()> {
    g.text(
        text,
        &g.fitted(text, g.font(11.0, NORMAL, MIDDLE), pitch - 2.0)?,
        g.at(x, top + 1.0, pitch, 15.0),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
    )
}

fn icon(g: &Page, icon: crate::weather::Icon, (x, top): (f32, f32)) -> Result<()> {
    glyphs::draw(
        g.context,
        g.at(x, top + 16.0, 15.0, 15.0),
        Glyph::weather(icon),
        g.icon(STRONG),
    )
}

/// An empty side says why.
fn empty(g: &Page, line: &str, strip: D2D_RECT_F) -> Result<()> {
    g.text(
        line,
        &g.font(BODY, NORMAL, MIDDLE),
        strip,
        g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
    )
}
