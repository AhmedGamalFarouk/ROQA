//! The prayer calendar page (`layout::prayer_log`): ink only, Lamp for the chosen zoom's underline. A cell carries
//! the same marks as the Prayer chips; the month's narrow cells are soft bars, darker the more surely prayed.
use super::*;
use crate::layout::prayer_log as at;
use crate::tracking::{CalendarView, Mark, NAMES, Zoom};

pub(super) fn log_page(g: &Page, view: &CalendarView) -> Result<()> {
    let body = crate::theme::TextSurface::Body;
    let rect = |(x, y, w, h): at::Rect| g.at(x, y, w, h);
    g.surface(rect(at::BACK), None, RAISED, Stand::Rest)?;
    glyph_in(g, Glyph::Back, rect(at::BACK), 16.0, g.ink(SECONDARY))?;
    g.text(
        &view.title,
        &g.font(BODY, SEMI, LEAD),
        rect(at::TITLE),
        g.text_ink(1.0, body),
    )?;
    for (zoom, &slot) in Zoom::ALL.iter().zip(&at::ZOOMS) {
        let selected = *zoom == view.zoom;
        let on = choice_chip(g, rect(slot), selected)?;
        let g = &Page { p: &on, ..*g };
        g.text(
            zoom.label(),
            &g.font(CAPTION, if selected { SEMI } else { NORMAL }, MIDDLE),
            rect(slot),
            g.text_ink(
                if selected { 1.0 } else { SECONDARY },
                crate::theme::TextSurface::Selected,
            ),
        )?;
    }
    let columns = view.columns.len();
    // Today's column sits on a soft band, under its header and all five rows.
    if let Some(col) = view
        .columns
        .iter()
        .position(|c| c.today && view.zoom != Zoom::Day)
    {
        let (x, _, w, _) = at::cell(columns, col, 0);
        let top = at::HEAD.1 - 2.0;
        g.surface(
            g.at(
                x + 1.0,
                top,
                w - 2.0,
                at::ROW_Y + 4.0 * at::ROW_PITCH + at::ROW_H - top,
            ),
            Some(6.0),
            RAISED,
            Stand::Rest,
        )?;
    }
    for (col, column) in view.columns.iter().enumerate() {
        if column.label.is_empty() {
            continue;
        }
        let (x, _, w, _) = at::cell(columns, col, 0);
        // A month's sparse labels start at their day and may run past the narrow column.
        let (x, w, align) = if view.zoom == Zoom::Month {
            (x, 24.0, LEAD)
        } else {
            (x, w, MIDDLE)
        };
        g.text(
            &column.label,
            &g.font(10.0, if column.today { SEMI } else { NORMAL }, align),
            g.at(x, at::HEAD.1, w, at::HEAD.3),
            g.text_ink(if column.today { 1.0 } else { SECONDARY }, body),
        )?;
    }
    for (prayer, name) in NAMES.iter().enumerate() {
        let (_, y, _, h) = at::row(prayer);
        g.text(
            name,
            &g.font(11.0, NORMAL, LEAD),
            g.at(at::NAME_X, y + 2.0, at::NAME_W, 16.0),
            g.text_ink(STRONG, body),
        )?;
        for (col, column) in view.columns.iter().enumerate() {
            let cell = rect(at::cell(columns, col, prayer));
            let mark = column.marks[prayer];
            match view.zoom {
                Zoom::Day => {
                    let words = match mark {
                        Mark::Later if !column.open[prayer] => "Not yet",
                        Mark::Later => "",
                        Mark::Open => "Now",
                        _ => column.states[prayer].label(),
                    };
                    track_mark(
                        g,
                        mark,
                        (cell.left + 8.0 * g.scale, cell.top + 10.0 * g.scale),
                        1.0,
                        1.0,
                    )?;
                    g.text(
                        words,
                        &g.font(11.0, NORMAL, LEAD),
                        D2D_RECT_F {
                            left: cell.left + 20.0 * g.scale,
                            top: cell.top + 2.0 * g.scale,
                            ..cell
                        },
                        g.text_ink(
                            if mark == Mark::Unrecorded {
                                SECONDARY
                            } else {
                                1.0
                            },
                            body,
                        ),
                    )?;
                }
                Zoom::Week => {
                    let middle = (cell.left + cell.right) / 2.0;
                    track_mark(g, mark, (middle, (cell.top + cell.bottom) / 2.0), 1.0, 1.0)?;
                }
                Zoom::Month => month_cell(g, mark, cell)?,
            }
        }
        g.text(
            &view.rows[prayer],
            &g.font(
                10.0,
                NORMAL,
                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
            ),
            g.at(at::SHARE.0, y + 3.0, at::SHARE.1, h - 4.0),
            g.text_ink(SECONDARY, body),
        )?;
    }
    glyph_in(g, Glyph::Back, rect(at::PREV), 16.0, g.ink(SECONDARY))?;
    if view.next {
        glyph_in(g, Glyph::Forward, rect(at::NEXT), 16.0, g.ink(SECONDARY))?;
    }
    g.text(
        &view.summary,
        &g.font(11.0, SEMI, MIDDLE),
        rect(at::SUMMARY),
        g.text_ink(STRONG, body),
    )?;
    g.text(
        &view.insight,
        &g.font(CAPTION, NORMAL, MIDDLE),
        rect(at::INSIGHT),
        g.text_ink(SECONDARY, body),
    )
}

/// A month cell is one dot: full on time, fainter late, lit while its window is open, a ring when nothing was
/// recorded, a dash when missed, faint when excused and a speck for what is still to come. High contrast has no
/// accent or lighter ink: late and unrecorded are grey and the open window is a heavy ring.
fn month_cell(g: &Page, mark: Mark, cell: D2D_RECT_F) -> Result<()> {
    let middle = (cell.left + cell.right) / 2.0;
    let centre = (cell.top + cell.bottom) / 2.0;
    let across = |wide: f32, high: f32| {
        let (half, tall) = (wide * g.scale / 2.0, high * g.scale / 2.0);
        D2D_RECT_F {
            left: middle - half,
            top: centre - tall,
            right: middle + half,
            bottom: centre + tall,
        }
    };
    let ring = |color: D2D1_COLOR_F, width: f32| -> Result<()> {
        let radius = (5.0 - width) * g.scale / 2.0;
        // SAFETY: a brush and a shape on the frame's own device context.
        unsafe {
            let brush = g.context.CreateSolidColorBrush(&color, None)?;
            g.context.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 {
                        X: middle,
                        Y: centre,
                    },
                    radiusX: radius,
                    radiusY: radius,
                },
                &brush,
                width * g.scale,
                None,
            );
        }
        Ok(())
    };
    match mark {
        Mark::Later => g.fill(across(2.2, 2.2), None, g.ink(SELECTED)),
        Mark::Done => g.fill(across(5.0, 5.0), None, g.ink(1.0)),
        Mark::Late => g.fill(across(5.0, 5.0), None, g.quiet(TERTIARY)),
        Mark::Open if g.p.high_contrast.is_some() => ring(g.ink(1.0), 2.0),
        Mark::Open => g.fill(across(6.0, 6.0), None, g.accent(1.0)),
        Mark::Missed => g.fill(across(5.0, 1.75), None, g.ink(STRONG)),
        Mark::Excused => g.fill(across(3.0, 3.0), None, g.quiet(DISABLED)),
        Mark::Unrecorded => ring(g.quiet(SECONDARY), 1.25),
    }
}
