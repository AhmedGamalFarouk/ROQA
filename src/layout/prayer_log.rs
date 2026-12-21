//! The prayer calendar page (`tracking::Calendar`) in DIPs from the body's corner, shared by painting, pointer hits
//! and keyboard stops: the back disc, the title and the Day, Week and Month chips on the header, five prayer rows by
//! date columns with each prayer's share at the row's end, and the chevrons around the two summary lines.
use super::{on_slot, scaled_bounds};

pub type Rect = (f32, f32, f32, f32);

/// The page's height; with the shadow room it fits the notch window like the reading page.
pub const LOG_HEIGHT: u16 = 208;
pub const BACK: Rect = (12.0, 7.0, 24.0, 24.0);
pub const TITLE: Rect = (44.0, 10.0, 150.0, 18.0);
pub const ZOOMS: [Rect; 3] = [
    (196.0, 8.0, 44.0, 22.0),
    (244.0, 8.0, 48.0, 22.0),
    (296.0, 8.0, 48.0, 22.0),
];
/// The date labels over the columns.
pub const HEAD: Rect = (62.0, 36.0, 248.0, 12.0);
/// The prayer names, the grid and the shares, on rows `ROW_PITCH` apart from `ROW_Y`.
pub const NAME_X: f32 = 16.0;
pub const NAME_W: f32 = 44.0;
pub const GRID_X: f32 = 62.0;
pub const GRID_W: f32 = 248.0;
pub const SHARE: (f32, f32) = (312.0, 32.0);
pub const ROW_Y: f32 = 50.0;
pub const ROW_PITCH: f32 = 22.0;
pub const ROW_H: f32 = 20.0;
pub const PREV: Rect = (16.0, 168.0, 24.0, 24.0);
pub const NEXT: Rect = (320.0, 168.0, 24.0, 24.0);
pub const SUMMARY: Rect = (46.0, 165.0, 268.0, 15.0);
pub const INSIGHT: Rect = (46.0, 181.0, 268.0, 15.0);

/// A row of prayer `prayer` (its full width, name to share).
pub fn row(prayer: usize) -> Rect {
    (NAME_X, ROW_Y + ROW_PITCH * prayer as f32, 328.0, ROW_H)
}

/// The cell of column `col` of `columns` in prayer row `prayer`.
pub fn cell(columns: usize, col: usize, prayer: usize) -> Rect {
    let pitch = GRID_W / columns.max(1) as f32;
    (
        GRID_X + pitch * col as f32,
        ROW_Y + ROW_PITCH * prayer as f32,
        pitch,
        ROW_H,
    )
}

/// A whole date column (the month's stop: it opens that day).
pub fn column(columns: usize, col: usize) -> Rect {
    let (x, y, w, _) = cell(columns, col, 0);
    (x, y, w, ROW_PITCH * 4.0 + ROW_H)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogHit {
    Back,
    Zoom(usize),
    Prev,
    Next,
    /// A cell: its column and prayer.
    Cell(usize, usize),
}

/// The page's targets in reading order: back, the three zooms, the cells row by row (a month's columns, which are
/// too narrow for a cell each, one stop a column), then the chevrons (Next only while a later span may show).
pub fn targets(columns: usize, month: bool, next: bool) -> Vec<(Rect, LogHit)> {
    let mut out = vec![(BACK, LogHit::Back)];
    out.extend(ZOOMS.iter().enumerate().map(|(i, &r)| (r, LogHit::Zoom(i))));
    if month {
        out.extend((0..columns).map(|c| (column(columns, c), LogHit::Cell(c, 0))));
    } else {
        for prayer in 0..5 {
            out.extend((0..columns).map(|c| (cell(columns, c, prayer), LogHit::Cell(c, prayer))));
        }
    }
    out.push((PREV, LogHit::Prev));
    if next {
        out.push((NEXT, LogHit::Next));
    }
    out
}

/// What a window point is on (2 DIPs of slack around the controls, none between cells); none closed.
pub fn hit_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
    (columns, month, next): (usize, bool, bool),
) -> Option<LogHit> {
    let on = |(x, y, w, h): Rect, slack: f32| {
        let slot = scaled_bounds(
            (x - slack, y - slack, w + 2.0 * slack, h + 2.0 * slack),
            dpi,
        );
        on_slot(slot, window, dpi, progress, media, at.0, at.1)
    };
    targets(columns, month, next)
        .into_iter()
        .find(|&(rect, hit)| {
            on(
                rect,
                if matches!(hit, LogHit::Cell(..)) {
                    0.0
                } else {
                    2.0
                },
            )
        })
        .map(|(_, hit)| hit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{notch_body, notch_shape, scaled};

    #[test]
    fn the_calendar_fits_its_page_and_every_control_is_apart() {
        let controls = [BACK, ZOOMS[0], ZOOMS[1], ZOOMS[2], PREV, NEXT];
        for (i, a) in controls.iter().enumerate() {
            assert!(
                a.0 >= 0.0 && a.0 + a.2 <= 344.01,
                "{a:?} inside the margins"
            );
            assert!(a.1 + a.3 <= f32::from(LOG_HEIGHT), "{a:?}");
            for b in &controls[i + 1..] {
                let apart = a.0 + a.2 + 4.0 <= b.0
                    || b.0 + b.2 + 4.0 <= a.0
                    || a.1 + a.3 + 4.0 <= b.1
                    || b.1 + b.3 + 4.0 <= a.1;
                assert!(apart, "{a:?} and {b:?}");
            }
        }
        let last = row(4);
        assert!(last.1 + last.3 < SUMMARY.1 && HEAD.1 + HEAD.3 <= ROW_Y);
        assert!(GRID_X + GRID_W < SHARE.0 && SHARE.0 + SHARE.1 <= 344.01);
        assert!(SUMMARY.0 >= PREV.0 + PREV.2 + 4.0 && SUMMARY.0 + SUMMARY.2 + 4.0 <= NEXT.0);
        assert!(
            f32::from(LOG_HEIGHT) + 44.0 <= 288.0,
            "page plus shadow room fits the window"
        );
        for columns in [1, 7, 31] {
            let (x, _, w, _) = cell(columns, columns - 1, 4);
            assert!((x + w - (GRID_X + GRID_W)).abs() < 0.01);
        }
    }

    #[test]
    fn a_click_finds_its_cell_and_the_keyboard_reads_rows_in_order() {
        for dpi in [96, 120, 144, 192] {
            let window = scaled(440.0, dpi);
            let left = notch_body(window, dpi, notch_shape(1.0, false)).left;
            let hit = |rect: Rect, state| {
                let b = scaled_bounds(rect, dpi);
                hit_at(
                    window,
                    dpi,
                    1.0,
                    false,
                    (left + b.x + b.width / 2, b.y + b.height / 2),
                    state,
                )
            };
            let week = (7, false, true);
            assert_eq!(hit(cell(7, 3, 2), week), Some(LogHit::Cell(3, 2)));
            assert_eq!(hit(cell(7, 6, 4), week), Some(LogHit::Cell(6, 4)));
            assert_eq!(hit(BACK, week), Some(LogHit::Back));
            assert_eq!(hit(ZOOMS[2], week), Some(LogHit::Zoom(2)));
            assert_eq!(hit(NEXT, week), Some(LogHit::Next));
            assert_eq!(
                hit(NEXT, (7, false, false)),
                None,
                "no Next into the future"
            );
            assert_eq!(
                hit(cell(31, 30, 3), (31, true, true)),
                Some(LogHit::Cell(30, 0))
            );
            assert_eq!(hit(SUMMARY, week), None);
        }
        let stops = targets(7, false, true);
        assert_eq!(stops.len(), 1 + 3 + 35 + 2);
        assert_eq!(stops[4].1, LogHit::Cell(0, 0));
        assert_eq!(stops[5].1, LogHit::Cell(1, 0), "along the Fajr row first");
        assert_eq!(targets(31, true, false).len(), 1 + 3 + 31 + 1);
    }
}
