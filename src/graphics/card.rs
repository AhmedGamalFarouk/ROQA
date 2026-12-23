//! The dock widget popups' blocks (`cook/design/widgets-mixed.md`): a header, a hero, the Water glass, a ring, meters, a month
//! bar and buttons, each drawn in the rectangle `dock_menu::card` gave it. Lamp only where the brand allows it: the
//! one primary button, progress fills, today and the prayer sun.

use super::*;
use crate::dock::Button;
use crate::dock_menu::{Item, WidgetAction};

fn font(
    family: PCWSTR,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
) -> Font {
    Font {
        family,
        size,
        weight,
        designator: 1.0,
        align,
    }
}

/// A rectangle `top` to `top + height` DIPs down `cell`, inset `left` and `right` DIPs from its sides.
fn band(
    cell: D2D_RECT_F,
    scale: f32,
    (left, right): (f32, f32),
    (top, height): (f32, f32),
) -> D2D_RECT_F {
    D2D_RECT_F {
        left: cell.left + left * scale,
        right: cell.right - right * scale,
        top: cell.top + top * scale,
        bottom: cell.top + (top + height) * scale,
    }
}

fn fill(context: &ID2D1DeviceContext, rect: D2D_RECT_F, color: D2D1_COLOR_F) -> Result<()> {
    // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this call.
    unsafe {
        let brush = context.CreateSolidColorBrush(&color, None)?;
        context.FillRoundedRectangle(&rounded(rect, (rect.bottom - rect.top) / 2.0), &brush);
    }
    Ok(())
}

fn lamp(p: &Palette) -> D2D1_COLOR_F {
    tint(p.accent_dim(false, 1.0))
}

/// A faint capsule: a track, a band, a raised row (outlined in high contrast, as every track is).
fn faint(
    context: &ID2D1DeviceContext,
    p: &Palette,
    rect: D2D_RECT_F,
    radius: f32,
    alpha: f32,
) -> Result<()> {
    draw_track(context, p, &rounded(rect, radius), alpha)
}

pub(super) fn draw(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    (item, text): (Item, &str),
    hover: bool,
    (level, ripple): (f32, glyphs::Ripple),
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let ink = |alpha: f32| tint(p.ink_dim(false, alpha));
    let surface = match item {
        Item::Tile(_) if hover => crate::theme::TextSurface::Hover,
        Item::Widget(_) | Item::Refresh(_) => {
            if hover {
                crate::theme::TextSurface::Hover
            } else {
                crate::theme::TextSurface::Raised
            }
        }
        Item::Slot(1) | Item::Hours | Item::Month(_) | Item::Pair => {
            crate::theme::TextSurface::Raised
        }
        _ => crate::theme::TextSurface::Body,
    };
    let text_color = |alpha| text_ink(p, alpha, 1.0, surface, false);
    let (leading, centre, trailing) = (
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    );
    let normal = DWRITE_FONT_WEIGHT_NORMAL;
    let medium = DWRITE_FONT_WEIGHT(500);
    let bold = DWRITE_FONT_WEIGHT_SEMI_BOLD;
    let (label, value) = text.split_once('\t').unwrap_or((text, ""));
    match item {
        Item::Head => {
            let line = band(cell, scale, (0.0, 0.0), (0.0, 22.0));
            draw_text(
                context,
                label,
                &font(DISPLAY_FONT, TITLE * scale, bold, leading),
                line,
                text_color(1.0),
            )?;
            draw_text(
                context,
                value,
                &font(TEXT_FONT, BODY * scale, normal, trailing),
                line,
                text_color(SECONDARY),
            )?;
        }
        Item::Note | Item::Label => {
            let line = band(cell, scale, (0.0, 0.0), (0.0, 20.0));
            draw_text(
                context,
                label,
                &font(TEXT_FONT, BODY * scale, normal, leading),
                line,
                text_color(SECONDARY),
            )?;
        }
        Item::Hero(icon) => {
            let side = 28.0 * scale;
            let top = cell.top + 4.0 * scale;
            glyphs::draw(
                context,
                pixel_square(cell.left, top + 4.0 * scale, side),
                Glyph::weather(icon),
                ink(1.0),
            )?;
            let mut parts = text.split('\t');
            let (temp, place, sky) = (
                parts.next().unwrap_or(""),
                parts.next().unwrap_or(""),
                parts.next().unwrap_or(""),
            );
            let temp_box = band(cell, scale, (40.0, 120.0), (0.0, 44.0));
            draw_text(
                context,
                temp,
                &font(DISPLAY_FONT, 28.0 * scale, bold, leading),
                temp_box,
                text_color(1.0),
            )?;
            let side_box = band(cell, scale, (120.0, 0.0), (4.0, 20.0));
            draw_text(
                context,
                place,
                &font(TEXT_FONT, LABEL * scale, bold, trailing),
                side_box,
                text_color(1.0),
            )?;
            let sky_box = band(cell, scale, (120.0, 0.0), (24.0, 18.0));
            draw_text(
                context,
                sky,
                &font(TEXT_FONT, CAPTION * scale, normal, trailing),
                sky_box,
                text_color(SECONDARY),
            )?;
        }
        Item::Hours => {
            let band_rect = band(cell, scale, (0.0, 0.0), (6.0, 56.0));
            faint(context, p, band_rect, 14.0 * scale, RAISED)?;
            let hours: Vec<&str> = text.lines().collect();
            let column = (band_rect.right - band_rect.left) / hours.len().max(1) as f32;
            for (index, hour) in hours.iter().enumerate() {
                let mut parts = hour.split('\t');
                let (time, temp, picture) = (
                    parts.next().unwrap_or(""),
                    parts.next().unwrap_or(""),
                    parts.next().and_then(|n| n.parse::<usize>().ok()),
                );
                let left = band_rect.left + column * index as f32;
                let at = |top: f32, height: f32| D2D_RECT_F {
                    left,
                    right: left + column,
                    top: band_rect.top + top * scale,
                    bottom: band_rect.top + (top + height) * scale,
                };
                draw_text(
                    context,
                    time,
                    &font(TEXT_FONT, CAPTION * scale, medium, centre),
                    at(4.0, 14.0),
                    text_color(SECONDARY),
                )?;
                if let Some(icon) = picture.and_then(|n| crate::weather::Icon::ALL.get(n)) {
                    let side = 16.0 * scale;
                    glyphs::draw(
                        context,
                        pixel_square(
                            left + (column - side) / 2.0,
                            band_rect.top + 20.0 * scale,
                            side,
                        ),
                        Glyph::weather(*icon),
                        ink(1.0),
                    )?;
                }
                draw_text(
                    context,
                    temp,
                    &font(TEXT_FONT, BODY * scale, bold, centre),
                    at(37.0, 16.0),
                    text_color(1.0),
                )?;
            }
        }
        Item::Glass(drank, goal) => {
            // The live glass (the dock tile's, at 68 DIPs) with the count, the progress and the next reminder beside it.
            let goal = goal.max(1);
            let side = 68.0 * scale;
            glyphs::glass(
                context,
                pixel_square(cell.left, cell.top + 12.0 * scale, side),
                level,
                ripple,
                (p, true),
                with_alpha(p.glyph, 1.0),
            )?;
            let count = drank.min(99).to_string();
            let big = font(DISPLAY_FONT, HERO_L * scale, bold, leading);
            let column = band(cell, scale, (84.0, 0.0), (8.0, 38.0));
            draw_text(context, &count, &big, column, text_color(1.0))?;
            let noun = if goal == 1 { "glass" } else { "glasses" };
            draw_text(
                context,
                &format!("of {goal} {noun}"),
                &font(TEXT_FONT, BODY * scale, normal, leading),
                D2D_RECT_F {
                    left: column.left + text_width(&count, &big)? + 8.0 * scale,
                    ..band(cell, scale, (84.0, 0.0), (25.0, 20.0))
                },
                text_color(SECONDARY),
            )?;
            let water = glyphs::water_colors(p).0;
            let water = rgba(water[0], water[1], water[2], 1.0);
            let bar = band(cell, scale, (84.0, 0.0), (56.0, 8.0));
            let width = bar.right - bar.left;
            if goal <= 12 {
                let gap = 4.0 * scale;
                let pip = (22.0 * scale).min((width - gap * f32::from(goal - 1)) / f32::from(goal));
                for index in 0..goal {
                    let x = bar.left + (pip + gap) * f32::from(index);
                    let rect = D2D_RECT_F {
                        left: x,
                        right: x + pip,
                        ..bar
                    };
                    if index < drank {
                        fill(context, rect, water)?;
                    } else {
                        // The next glass to fill reads a little firmer than the rest.
                        // off-ladder: pips need to read over a card that is already raised
                        let alpha = if index == drank { 0.28 } else { 0.16 };
                        faint(context, p, rect, (rect.bottom - rect.top) / 2.0, alpha)?;
                    }
                }
            } else {
                faint(context, p, bar, 4.0 * scale, SELECTED)?;
                let share = (f32::from(drank) / f32::from(goal)).min(1.0);
                if share > 0.0 {
                    let right = bar.left + width * share;
                    fill(context, D2D_RECT_F { right, ..bar }, water)?;
                }
            }
            draw_text(
                context,
                text,
                &font(TEXT_FONT, CAPTION * scale, medium, leading),
                band(cell, scale, (84.0, 0.0), (72.0, 16.0)),
                text_color(SECONDARY),
            )?;
        }
        Item::Ring(thousandths, paused) => {
            let dim = if paused { 0.6 } else { 1.0 };
            let radius = 44.0 * scale;
            let mid = ((cell.left + cell.right) / 2.0, cell.top + 56.0 * scale);
            glyphs::ring(
                context,
                mid,
                radius,
                8.0 * scale,
                (
                    tint(p.track(SELECTED * dim)),
                    tint(p.accent_dim(paused, dim)),
                ),
                f32::from(thousandths) / 1000.0,
            )?;
            let line = D2D_RECT_F {
                left: mid.0 - 40.0 * scale,
                right: mid.0 + 40.0 * scale,
                top: mid.1 - 16.0 * scale,
                bottom: mid.1 + 16.0 * scale,
            };
            draw_text(
                context,
                text,
                &font(DISPLAY_FONT, HERO_S * scale, bold, centre),
                line,
                text_color(dim),
            )?;
        }
        Item::Sun(thousandths) => {
            let mid = (cell.top + cell.bottom) / 2.0;
            let (left, right) = (cell.left + 6.0 * scale, cell.right - 6.0 * scale);
            faint(
                context,
                p,
                D2D_RECT_F {
                    left,
                    right,
                    top: mid - 3.0 * scale,
                    bottom: mid + 3.0 * scale,
                },
                3.0 * scale,
                HOVER,
            )?;
            let at = |share: f32| left + (right - left) * share;
            let sun = f32::from(thousandths) / 1000.0;
            for stop in 0..5 {
                let share = stop as f32 / 4.0;
                let x = at(share);
                let dot = D2D_RECT_F {
                    left: x - 4.0 * scale,
                    right: x + 4.0 * scale,
                    top: mid - 4.0 * scale,
                    bottom: mid + 4.0 * scale,
                };
                faint(
                    context,
                    p,
                    dot,
                    4.0 * scale,
                    if share <= sun { SECONDARY } else { SELECTED },
                )?;
            }
            let x = at(sun);
            fill(
                context,
                D2D_RECT_F {
                    left: x - 6.0 * scale,
                    right: x + 6.0 * scale,
                    top: mid - 6.0 * scale,
                    bottom: mid + 6.0 * scale,
                },
                lamp(p),
            )?;
        }
        Item::Slot(state) => {
            // 0 passed (faint), 1 next (raised, with the Lamp dot), 2 later.
            if state == 1 {
                faint(context, p, cell, (cell.bottom - cell.top) / 2.0, RAISED)?;
                let mid = (cell.top + cell.bottom) / 2.0;
                fill(
                    context,
                    D2D_RECT_F {
                        left: cell.left + 12.0 * scale,
                        right: cell.left + 18.0 * scale,
                        top: mid - 3.0 * scale,
                        bottom: mid + 3.0 * scale,
                    },
                    lamp(p),
                )?;
            }
            // off-ladder: the dimmed prayer row reads just under primary
            let alpha = [TERTIARY, 1.0, 0.9][usize::from(state.min(2))];
            let weight = if state == 1 { bold } else { normal };
            let name = D2D_RECT_F {
                left: cell.left + 28.0 * scale,
                ..cell
            };
            draw_text(
                context,
                label,
                &font(TEXT_FONT, LABEL * scale, weight, leading),
                name,
                text_color(alpha),
            )?;
            let time = D2D_RECT_F {
                right: cell.right - 14.0 * scale,
                ..cell
            };
            draw_text(
                context,
                value,
                &font(TEXT_FONT, LABEL * scale, weight, trailing),
                time,
                text_color(alpha),
            )?;
        }
        Item::Month(browsing) => {
            let arrow = 32.0 * scale;
            let mid = (cell.top + cell.bottom) / 2.0;
            let capsule = |left: f32, width: f32| D2D_RECT_F {
                left,
                right: left + width,
                top: mid - 14.0 * scale,
                bottom: mid + 14.0 * scale,
            };
            let (back, next) = (
                capsule(cell.left, arrow),
                capsule(cell.right - arrow, arrow),
            );
            for (rect, shape) in [(back, Glyph::Back), (next, Glyph::Forward)] {
                faint(context, p, rect, 14.0 * scale, RAISED)?;
                let side = 16.0 * scale;
                let (x, y) = ((rect.left + rect.right) / 2.0, mid);
                glyphs::draw(
                    context,
                    pixel_square(x - side / 2.0, y - side / 2.0, side),
                    shape,
                    ink(1.0),
                )?;
            }
            let mut title = D2D_RECT_F {
                left: back.right + 6.0 * scale,
                right: next.left - 6.0 * scale,
                ..cell
            };
            if browsing {
                let today = capsule(next.left - 6.0 * scale - 56.0 * scale, 56.0 * scale);
                faint(
                    context,
                    p,
                    today,
                    14.0 * scale,
                    if hover { HOVER } else { RAISED },
                )?;
                draw_text(
                    context,
                    "Today",
                    &font(TEXT_FONT, CAPTION * scale, bold, centre),
                    today,
                    text_color(1.0),
                )?;
                title.right = today.left - 6.0 * scale;
            }
            let two = !value.is_empty();
            let captioned = two && !browsing;
            // Both texts share the box: split it by their rough widths and shrink both when it is too narrow.
            let (long, short) = (
                label.chars().count() as f32 * TITLE_CHAR,
                value.chars().count() as f32 * CAPTION_CHAR,
            );
            let room = (title.right - title.left) / scale;
            let fit = if captioned {
                (room / (long + short)).min(1.0)
            } else {
                1.0
            };
            let split = D2D_RECT_F {
                right: if captioned {
                    title.left + long * fit * scale
                } else {
                    title.right
                },
                ..title
            };
            draw_text(
                context,
                label,
                &font(
                    DISPLAY_FONT,
                    TITLE * scale * fit,
                    bold,
                    if two { leading } else { centre },
                ),
                split,
                text_color(1.0),
            )?;
            // The other calendar's month; the Today capsule has the room while browsing.
            if captioned {
                draw_text(
                    context,
                    value,
                    &font(TEXT_FONT, CAPTION * scale * fit, normal, trailing),
                    D2D_RECT_F {
                        left: split.right,
                        ..title
                    },
                    text_color(SECONDARY),
                )?;
            }
        }
        Item::Meter(percent) => {
            draw_text(
                context,
                label,
                &font(TEXT_FONT, BODY * scale, normal, leading),
                band(cell, scale, (0.0, 0.0), (0.0, 20.0)),
                text_color(SECONDARY),
            )?;
            draw_text(
                context,
                value,
                &font(TEXT_FONT, BODY * scale, medium, trailing),
                band(cell, scale, (0.0, 0.0), (0.0, 20.0)),
                text_color(if percent.is_some() { 1.0 } else { SECONDARY }),
            )?;
            let bar = band(cell, scale, (0.0, 0.0), (24.0, 6.0));
            faint(context, p, bar, 3.0 * scale, SELECTED)?;
            if let Some(percent) = percent.filter(|&percent| percent > 0) {
                let width = (bar.right - bar.left) * f32::from(percent.min(100)) / 100.0;
                fill(
                    context,
                    D2D_RECT_F {
                        right: bar.left + width.max(6.0 * scale),
                        ..bar
                    },
                    lamp(p),
                )?;
            }
        }
        Item::CalendarWeek(today, ends, band) => {
            week(context, cell, text, (today, ends, band), 1.0, scale, p)?
        }
        Item::Tile(button) => {
            if hover {
                faint(context, p, cell, 16.0 * scale, HOVER)?;
            }
            let mid = (cell.top + cell.bottom) / 2.0;
            let icon = |x: f32, side: f32| {
                pixel_square(
                    x - side * scale / 2.0,
                    mid - side * scale / 2.0,
                    side * scale,
                )
            };
            let x = cell.left + 22.0 * scale;
            faint(context, p, icon(x, 32.0), 16.0 * scale, RAISED)?;
            let glyph = match button {
                Button::Prayer => Glyph::Prayer,
                Button::Calendar => Glyph::Calendar,
                Button::Water => Glyph::Glass,
                Button::System => Glyph::Gauge,
                _ => Glyph::Cloud,
            };
            glyphs::draw(context, icon(x, 20.0), glyph, ink(1.0))?;
            // Separate text boxes keep the longest prayer reading clear of its name.
            let name = D2D_RECT_F {
                left: cell.left + 48.0 * scale,
                right: cell.left + 114.0 * scale,
                ..cell
            };
            draw_text(
                context,
                label,
                &font(TEXT_FONT, LABEL * scale, normal, leading),
                name,
                text_color(STRONG),
            )?;
            let reading = D2D_RECT_F {
                left: name.right + 6.0 * scale,
                right: cell.right - 30.0 * scale,
                ..cell
            };
            let missing = value.is_empty() || value == "--";
            draw_text(
                context,
                if missing { "—" } else { value },
                &font(TEXT_FONT, LABEL * scale, bold, trailing),
                reading,
                text_color(if missing { SECONDARY } else { 1.0 }),
            )?;
            glyphs::draw(
                context,
                icon(cell.right - 14.0 * scale, 16.0),
                Glyph::Forward,
                ink(if hover { 1.0 } else { SECONDARY }),
            )?;
        }
        Item::Pair => {
            draw_text(
                context,
                label,
                &font(TEXT_FONT, BODY * scale, normal, leading),
                cell,
                text_color(SECONDARY),
            )?;
            draw_text(
                context,
                value,
                &font(TEXT_FONT, BODY * scale, medium, trailing),
                cell,
                text_color(1.0),
            )?;
        }
        Item::Widget(action) => {
            let primary = matches!(
                action,
                WidgetAction::WaterAdd | WidgetAction::TimerPause | WidgetAction::TimerResume
            );
            let radius = (cell.bottom - cell.top) / 2.0;
            if primary {
                // The one ink fill of the card; hover lifts it a little.
                let brush = tint((p.main_button().0, 1.0));
                fill(
                    context,
                    cell,
                    D2D1_COLOR_F {
                        a: if hover { 1.0 } else { 0.92 },
                        ..brush
                    },
                )?;
                draw_text(
                    context,
                    label,
                    &font(TEXT_FONT, LABEL * scale, bold, centre),
                    cell,
                    text_ink(p, 1.0, 1.0, crate::theme::TextSurface::Primary, false),
                )?;
            } else {
                faint(context, p, cell, radius, if hover { HOVER } else { RAISED })?;
                if action == WidgetAction::WaterRemove {
                    let (x, y) = (
                        (cell.left + cell.right) / 2.0,
                        (cell.top + cell.bottom) / 2.0,
                    );
                    let half = 6.0 * scale;
                    fill(
                        context,
                        D2D_RECT_F {
                            left: x - half,
                            right: x + half,
                            top: y - 1.0 * scale,
                            bottom: y + 1.0 * scale,
                        },
                        ink(if hover { 1.0 } else { SECONDARY }),
                    )?;
                } else {
                    draw_text(
                        context,
                        label,
                        &font(TEXT_FONT, LABEL * scale, bold, centre),
                        cell,
                        text_color(1.0),
                    )?;
                }
            }
        }
        Item::Refresh(busy) => {
            // The recovery action: ink only. While a read runs it is dimmer and ignores the pointer.
            let radius = (cell.bottom - cell.top) / 2.0;
            let level = if busy {
                RAISED
            } else if hover {
                HOVER
            } else {
                RAISED
            };
            faint(context, p, cell, radius, level)?;
            let ink = ink(if busy { TERTIARY } else { 1.0 });
            let text_font = font(TEXT_FONT, LABEL * scale, bold, leading);
            let (side, gap) = (16.0 * scale, 8.0 * scale);
            // The glyph and the words are one group, centred.
            let left =
                (cell.left + cell.right - (side + gap + text_width(label, &text_font)?)) / 2.0;
            let middle = (cell.top + cell.bottom) / 2.0;
            glyphs::draw(
                context,
                pixel_square(left, middle - side / 2.0, side),
                Glyph::Refresh,
                ink,
            )?;
            draw_text(
                context,
                label,
                &text_font,
                D2D_RECT_F {
                    left: left + side + gap,
                    ..cell
                },
                text_ink(p, if busy { TERTIARY } else { 1.0 }, 1.0, surface, busy),
            )?;
        }
        _ => {}
    }
    Ok(())
}

/// A month change: the old week row leaves 8 DIPs in `dir` (+1 for the next month) and fades while the new one
/// arrives from the other side (`slide` runs 0 to 1). Each row is a calendar week item with its text.
pub(super) fn slide_week(
    context: &ID2D1DeviceContext,
    cell: D2D_RECT_F,
    (old_item, old_text): (Item, &str),
    (item, text): (Item, &str),
    (slide, dir): (f32, f32),
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let marks = |item| match item {
        Item::CalendarWeek(today, ends, band) => (today, ends, band),
        _ => (None, 0, 0),
    };
    let (gone, coming) = week_shifts(slide, dir, scale);
    let moved = |shift: f32| D2D_RECT_F {
        left: cell.left + shift,
        right: cell.right + shift,
        ..cell
    };
    week(
        context,
        moved(gone),
        old_text,
        marks(old_item),
        1.0 - slide,
        scale,
        p,
    )?;
    week(context, moved(coming), text, marks(item), slide, scale, p)
}

/// How far (pixels) the old and the new week row sit from their place at `slide` (0 to 1): the old one leaves
/// 8 DIPs against `dir` (+1 next month), the new one comes in from that side.
fn week_shifts(slide: f32, dir: f32, scale: f32) -> (f32, f32) {
    (
        -slide * 8.0 * scale * dir,
        (1.0 - slide) * 8.0 * scale * dir,
    )
}

/// The weekday header row: letters and no digit (a week row of the two-date modes has both; a blank one neither).
pub(super) fn is_header(text: &str) -> bool {
    text.chars().any(char::is_alphabetic) && !text.chars().any(|c| c.is_ascii_digit())
}

/// The weekday letters over the weeks; a week that starts mid-row has blank cells, never letters. `fade` scales
/// every ink, the today circle included (a month change cross-fades two rows). `marks` is today's column, the
/// ringed columns and the band's columns (`Item::CalendarWeek`); an eighth leading field is the week number.
fn week(
    context: &ID2D1DeviceContext,
    mut cell: D2D_RECT_F,
    text: &str,
    (today, ends, band): (Option<u8>, u8, u8),
    fade: f32,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let header = is_header(text);
    let two = band & crate::dock_menu::TWO_DATES != 0;
    let band = band & !crate::dock_menu::TWO_DATES;
    let (size, weight, alpha) = if header {
        (CAPTION, DWRITE_FONT_WEIGHT(500), SECONDARY)
    } else {
        (BODY, DWRITE_FONT_WEIGHT(500), 0.9) // off-ladder: day digits sit just under primary
    };
    let mut days: Vec<&str> = text.split('\t').collect();
    if days.len() == 8 {
        let number = days.remove(0);
        let column = D2D_RECT_F {
            right: cell.left + 24.0 * scale,
            ..cell
        };
        cell.left = column.right;
        draw_text(
            context,
            number,
            &font(
                TEXT_FONT,
                CAPTION * scale,
                DWRITE_FONT_WEIGHT(400),
                DWRITE_TEXT_ALIGNMENT_CENTER,
            ),
            column,
            text_ink(p, SECONDARY, fade, crate::theme::TextSurface::Body, false),
        )?;
    }
    let width = (cell.right - cell.left) / 7.0;
    let (mid_y, half) = (
        (cell.top + cell.bottom) / 2.0,
        if two { 15.0 } else { 13.0 } * scale,
    );
    let centre = |column: u32| cell.left + width * (column as f32 + 0.5);
    // The range's band: one capsule per run of columns; it starts and ends under a ring's circle, else at the
    // cell's edge (the range carries on in the next or the last row).
    let mut bits = band;
    while bits != 0 {
        let first = bits.trailing_zeros();
        let last = first + (bits >> first).trailing_ones() - 1;
        bits &= !(((1u16 << (last + 1)) - 1) as u8);
        let edge = |column: u32, side: f32| {
            if ends & (1 << column) != 0 {
                centre(column) + side * half
            } else {
                centre(column) + side * width / 2.0
            }
        };
        let run = D2D_RECT_F {
            left: edge(first, -1.0),
            right: edge(last, 1.0),
            top: mid_y - half,
            bottom: mid_y + half,
        };
        faint(context, p, run, half, HOVER * fade)?;
    }
    for (column, day) in days.into_iter().enumerate() {
        let left = cell.left + width * column as f32;
        let day_box = D2D_RECT_F {
            left,
            right: left + width,
            ..cell
        };
        let mut colour = text_ink(p, alpha, fade, crate::theme::TextSurface::Body, false);
        if ends & (1 << column) != 0 {
            // A picked day: a Lamp ring, outside today's fill when it is today.
            let radius = if today == Some(column as u8) {
                half + 3.0 * scale
            } else {
                half
            };
            let brush = lamp(p);
            // SAFETY: live draw context between BeginDraw/EndDraw; the brush is scoped to this call.
            unsafe {
                let brush = context.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        a: brush.a * fade,
                        ..brush
                    },
                    None,
                )?;
                context.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: Vector2 {
                            X: centre(column as u32),
                            Y: mid_y,
                        },
                        radiusX: radius,
                        radiusY: radius,
                    },
                    &brush,
                    1.75 * scale,
                    None,
                );
            }
        }
        if today == Some(column as u8) {
            let mid = ((left + left + width) / 2.0, mid_y);
            let brush = lamp(p);
            fill(
                context,
                D2D_RECT_F {
                    left: mid.0 - half,
                    right: mid.0 + half,
                    top: mid.1 - half,
                    bottom: mid.1 + half,
                },
                D2D1_COLOR_F {
                    a: brush.a * fade,
                    ..brush
                },
            )?;
            colour = with_alpha(p.ink_on_accent(), fade).into();
        }
        if let Some((_, rest)) = day.split_once(crate::dock_menu::CELL_SEP).filter(|_| two) {
            // Two numbers: the big one above the small one, a neighbour month's days dim.
            let (big, small) = rest
                .split_once(crate::dock_menu::CELL_SEP)
                .unwrap_or((rest, ""));
            let outside = day.starts_with(crate::dock_menu::CELL_SEP);
            let level = |alpha: f32| {
                if today == Some(column as u8) {
                    with_alpha(p.ink_on_accent(), fade * alpha).into()
                } else {
                    text_ink(p, alpha, fade, crate::theme::TextSurface::Body, false)
                }
            };
            let tag = small.starts_with(char::is_alphabetic);
            let line = |top: f32, bottom: f32| D2D_RECT_F {
                top: mid_y + top * scale,
                bottom: mid_y + bottom * scale,
                ..day_box
            };
            draw_text(
                context,
                big,
                &font(
                    TEXT_FONT,
                    BODY * scale,
                    weight,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                ),
                line(-15.0, 1.5),
                level(if outside { 0.3 } else { 0.9 }),
            )?;
            draw_text(
                context,
                small,
                &font(
                    TEXT_FONT,
                    CAPTION * scale,
                    DWRITE_FONT_WEIGHT(400),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                ),
                line(1.0, 15.0),
                level(match (outside, tag) {
                    (true, _) => 0.2,
                    (_, true) => 0.62,
                    _ => 0.42,
                }),
            )?;
            continue;
        }
        draw_text(
            context,
            day,
            &font(
                TEXT_FONT,
                size * scale,
                weight,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            ),
            day_box,
            colour,
        )?;
    }
    Ok(())
}

/// A generous width per character (DIPs) of the month bar's title and caption: the title and caption split the bar
/// by it, and both shrink when the sum is wider than the bar.
const TITLE_CHAR: f32 = 8.4;
const CAPTION_CHAR: f32 = 6.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The estimate that splits the month bar is never below the real width of any month name and year, in either
    /// order, so the longest ones ("Dhu al-Hijjah 1448", "September 2027") shrink to fit instead of overlapping.
    #[test]
    fn the_month_bar_estimate_covers_every_month_name() {
        let (leading, trailing) = (
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
        let title = font(DISPLAY_FONT, TITLE, DWRITE_FONT_WEIGHT_SEMI_BOLD, leading);
        let caption = font(TEXT_FONT, CAPTION, DWRITE_FONT_WEIGHT_NORMAL, trailing);
        let names: Vec<String> = crate::prayer_tab::MONTHS
            .iter()
            .map(|m| format!("{m} 1448"))
            .chain(crate::widgets::MONTHS.iter().map(|m| format!("{m} 2027")))
            .collect();
        for name in &names {
            let chars = name.chars().count() as f32;
            assert!(
                text_width(name, &title).unwrap() <= chars * TITLE_CHAR,
                "{name} title {}",
                text_width(name, &title).unwrap()
            );
            assert!(
                text_width(name, &caption).unwrap() <= chars * CAPTION_CHAR,
                "{name} caption"
            );
        }
    }

    /// A pressed tile springs back whenever the press ends, even when no button-up reaches the dock.
    #[test]
    fn a_released_tile_springs_back() {
        use crate::dock::Button;
        use std::time::{Duration, Instant};
        let mut reads = Readings::default();
        let later = Instant::now() + Duration::from_secs(2);
        let water = Button::Water.widget().unwrap();
        reads.press(Button::Water, true);
        assert!(reads.press_value(water, later) > 0.99);
        reads.release();
        assert!(reads.press_value(water, later) < 0.01);
    }

    /// The Timer chip grows with the pop and leaves with the settle; the dock keeps asking for frames until it has laid
    /// out the end width, and the tile stays until its width is 0.
    #[test]
    fn the_timer_chip_grows_and_leaves_and_the_dock_lays_out_the_end() {
        use crate::dock::{TIMER_DIPS, TIMER_LONG_DIPS};
        use std::time::{Duration, Instant};
        let mut reads = Readings::default();
        let later = Instant::now() + Duration::from_secs(2);
        assert!(!reads.running(later) && !reads.chip_shown(later));
        assert!(reads.replace(Readings {
            timer_on: true,
            ..Default::default()
        }));
        assert!(
            reads.chip_dips(Instant::now()) < 20,
            "it starts from no width"
        );
        assert!(reads.running(Instant::now()));
        assert_eq!(reads.chip_dips(later), TIMER_DIPS, "it lands on its width");
        assert!(!reads.running(later), "and stops asking for frames");
        // An hour or more left: the long tile.
        assert!(reads.replace(Readings {
            timer_on: true,
            timer_long: true,
            ..Default::default()
        }));
        assert_eq!(reads.chip_dips(later), TIMER_LONG_DIPS);
        // The chip ends: it shrinks to nothing, staying until then.
        assert!(reads.replace(Readings {
            timer_long: true,
            ..Default::default()
        }));
        assert!(reads.chip_shown(Instant::now()));
        assert!(reads.running(later), "the dock still has to lay out 0");
        assert!(
            !reads.running(later),
            "but never asks twice for a dock that does not lay out"
        );
        assert_eq!(reads.chip_dips(later), 0);
        assert!(!reads.running(later) && !reads.chip_shown(later));
    }

    /// A month change slides the old rows out and the new ones in 8 DIPs, against the direction it moves.
    #[test]
    fn the_month_slides_8_dips_in_its_direction() {
        for dir in [1.0, -1.0] {
            assert_eq!(
                week_shifts(0.0, dir, 1.0),
                (0.0, 8.0 * dir),
                "starts at rest"
            );
            assert_eq!(
                week_shifts(1.0, dir, 1.0),
                (-8.0 * dir, 0.0),
                "ends in place"
            );
            assert_eq!(
                week_shifts(1.0, dir, 1.5).0,
                -12.0 * dir,
                "scales with the dpi"
            );
        }
        let (gone, coming) = week_shifts(0.5, 1.0, 1.0);
        assert!(
            gone < 0.0 && coming > 0.0,
            "next: out to the left, in from the right"
        );
    }

    /// The widest reading each tile can show fits its text room at 13 DIPs (the room is the tile less its glyph).
    #[test]
    fn a_tile_reading_fits_its_room() {
        use crate::dock::{Button, reading_room};
        let font = Font {
            family: windows::core::w!("Segoe UI Variable"),
            size: LABEL,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let names = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];
        let prayer = names
            .iter()
            .flat_map(|name| [format!("{name} 59m"), format!("{name} 12:59")])
            .map(|text| (Button::Prayer, text));
        let others = [
            (Button::Weather, "-40\u{b0}"),
            (Button::Calendar, "Wed"),
            (Button::Water, "99/30"), // the tile stops counting at 99
            (Button::Timer, "59:59"),
        ]
        .map(|(button, text)| (button, text.to_owned()));
        for (button, text) in prayer.chain(others) {
            let width = text_width(&text, &font).unwrap();
            assert!(width <= reading_room(button) as f32, "{text}: {width}");
        }
        // Past the hour the Timer tile widens for `h:mm:ss`.
        let long_room = f32::from(crate::dock::TIMER_LONG_DIPS) - 39.0;
        for text in ["1:05:00", "9:59:59", "23:59:59"] {
            let width = text_width(text, &font).unwrap();
            assert!(width <= long_room, "{text}: {width}");
        }
    }
}
