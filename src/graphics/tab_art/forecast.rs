//! The Weather page: the place's weather now over one capsule of the next hours or days.
use super::*;

/// The words beside the number: their left edge and their width, up to 4 before the Hours | Days choice.
const LINE_X: f32 = 118.0;
const LINE_W: f32 = 150.0;
/// The number's left edge, right of the sky's icon, and the room it has.
const TEMP_X: f32 = 58.0;
const TEMP_W: f32 = 54.0;
/// Six columns of hours or days.
const COLUMN: f32 = 60.4;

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
        g.at(23.0, FIGURE_Y, 26.0, 26.0),
        Glyph::weather(view.icon),
        g.icon(hero),
    )?;
    let mut size = numerals::LARGE;
    if size.width(&view.temp) > TEMP_W {
        size = numerals::MEDIUM;
    }
    let top = FIGURE_Y + numerals::LARGE.height - size.height;
    g.number(&view.temp, size, (TEMP_X, top), hero)?;
    g.text(
        &view.cond,
        &g.fitted(&view.cond, g.font(LABEL, SEMI, LEAD), LINE_W)?,
        g.at(LINE_X, 52.0, LINE_W, 19.0),
        g.text_ink(1.0, body),
    )?;
    // The day's low and high with a still head where it is now.
    if let Some((low, high, at)) = view.span() {
        let small = g.font(11.0, NORMAL, LEAD);
        for (text, x) in [(low, LINE_X), (high, 225.0)] {
            g.text(
                text,
                &small,
                g.at(x, 72.0, 30.0, 14.0),
                g.text_ink(SECONDARY, body),
            )?;
        }
        g.amount((144.0, 79.0, 74.0), at, lines::PAGE, false)?;
    }
    // The source is always credited.
    g.text(
        &view.footer,
        &g.fitted(&view.footer, g.font(CAPTION, NORMAL, LEAD), LINE_W)?,
        g.at(LINE_X, 87.0, LINE_W, 15.0),
        g.text_ink(TERTIARY, body),
    )?;
    // The switch goes out then in: the hours fade and slide 8 left over its first half, the days fade in from
    // 8 right over the second (and back the other way).
    let t = scene.fx.days.clamp(0.0, 1.0);
    g.switch(
        [0, 1].map(|half| g.slot(layout::days_switch(scene.dpi, half))),
        ["Hours", "Days"],
        t,
    )?;
    let strip = g.at(layout::PAD, layout::ROW_Y, STRIP_W, layout::ROW_H);
    let (hours, days) = ((1.0 - 2.0 * t).max(0.0), (2.0 * t - 1.0).max(0.0));
    let top = layout::ROW_Y;
    if hours > 0.0 {
        let g = &g.faded(hours);
        let shown = &view.hours[..view.hours.len().min(crate::weather::HOURS)];
        let pitch = COLUMN.min(STRIP_W / shown.len().max(1) as f32);
        for (index, cell) in shown.iter().enumerate() {
            let x = layout::PAD + pitch * index as f32 - 8.0 * (1.0 - hours);
            label(g, &cell.label, (x, top, 50.0))?;
            icon(g, cell.icon, (x - 1.0, top + 18.0))?;
            g.text(
                &cell.temp,
                &g.fitted(&cell.temp, g.font(BODY, SEMI, LEAD), 32.0)?,
                g.at(x + 22.0, top + 17.0, 33.0, 18.0),
                g.text_ink(1.0, body),
            )?;
        }
        if shown.is_empty() {
            empty(g, "Hours return on next update", strip)?;
        }
    }
    if days > 0.0 {
        let g = &g.faded(days);
        let pitch = COLUMN.min(STRIP_W / view.days.len().max(1) as f32);
        for (index, cell) in view.days.iter().enumerate() {
            let x = layout::PAD + pitch * index as f32 + 8.0 * (1.0 - days);
            label(g, cell.label, (x, top, 26.0))?;
            icon(g, cell.icon, (x + 25.0, top - 2.0))?;
            for (text, dx, size, weight, alpha) in [
                (&cell.hi, 0.0, BODY, SEMI, 1.0),
                (&cell.lo, 26.0, CAPTION, NORMAL, SECONDARY),
            ] {
                g.text(
                    text,
                    &g.fitted(text, g.font(size, weight, LEAD), 25.0)?,
                    g.at(x + dx, top + 18.0, 26.0, 18.0),
                    g.text_ink(alpha, body),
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

/// A column's time or day over its reading.
fn label(g: &Page, text: &str, (x, top, width): (f32, f32, f32)) -> Result<()> {
    g.text(
        text,
        &g.fitted(text, g.font(11.0, NORMAL, LEAD), width)?,
        g.at(x, top, width, 15.0),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
    )
}

fn icon(g: &Page, icon: crate::weather::Icon, (x, y): (f32, f32)) -> Result<()> {
    glyphs::draw(
        g.context,
        g.at(x, y, 18.0, 18.0),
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
        g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
    )
}
