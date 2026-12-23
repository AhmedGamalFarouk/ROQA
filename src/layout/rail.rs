//! The open notch's tab row, in DIPs from the body's corner: icons that never move at the top left, and the page's
//! name (or the pointed tab's) at the right. Shared by painting, pointer hits and keyboard focus.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rail {
    pub count: usize,
    pub active: usize,
}

/// One tab's 30 square cell; its 18 icon sits centred, so the first icon lines up with the content margin.
const SLOT: f32 = 30.0;
const LEFT: f32 = PAD - 7.0;
const TOP: f32 = 8.0;
/// The row takes clicks down to here, above the content's first line.
const ROW_END: f32 = 44.0;
/// The name at the row's right end.
pub const RAIL_LABEL: (f32, f32, f32, f32) = (236.0, 12.0, 140.0, 22.0);

/// Tab `index`'s cell. Nothing but the index moves it: not the page, the pointer or the panel's height.
pub fn rail_cell(index: usize) -> (f32, f32, f32, f32) {
    (LEFT + SLOT * index as f32, TOP, SLOT, SLOT)
}

/// The tab under a window point; none while the panel rows are not drawn.
pub fn rail_tab_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    rail: Rail,
    at: (i32, i32),
) -> Option<usize> {
    let row = scaled_bounds((LEFT, 0.0, SLOT * rail.count as f32, ROW_END), dpi);
    let x = panel_offset_in(window_width, dpi, progress, media, row, at)?;
    // Round each shared boundary once so fractional DPI never leaves a dead pixel.
    (0..rail.count).find(|&index| x < scaled(SLOT * (index + 1) as f32, dpi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_share_boundaries_and_each_centre_picks_its_own_at_every_scale() {
        let rail = Rail {
            count: 7,
            active: 3,
        };
        for dpi in [96, 110, 120, 144, 168, 192, 240] {
            let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
            let left = notch_body(width, dpi, notch_shape(1.0, false)).left;
            let hit = |at| rail_tab_at(width, dpi, 1.0, false, rail, at);
            let cells: Vec<_> = (0..7).map(|i| scaled_bounds(rail_cell(i), dpi)).collect();
            for (index, cell) in cells.iter().enumerate() {
                let centre = (left + cell.x + cell.width / 2, cell.y + cell.height / 2);
                assert_eq!(hit(centre), Some(index), "{dpi}");
            }
            let end = cells[6].x + cells[6].width;
            for x in cells[0].x + 1..end - 1 {
                assert!(hit((left + x, cells[0].y)).is_some(), "{dpi}: gap at {x}");
            }
            assert_eq!(hit((left + end + 1, cells[0].y)), None);
            assert_eq!(hit((left + cells[2].x + 4, scaled(ROW_END, dpi))), None);
        }
    }

    #[test]
    fn the_tab_row_is_closed_with_the_notch_and_leaves_the_name_and_content_clear() {
        let rail = Rail {
            count: 7,
            active: 0,
        };
        assert_eq!(rail_tab_at(480, 96, 0.0, false, rail, (240, 20)), None);
        let (x, _, w, h) = rail_cell(6);
        assert!(x + w <= RAIL_LABEL.0);
        assert!(TOP + h <= ROW_END && ROW_END < BODY_Y);
        assert_eq!(RAIL_LABEL.0 + RAIL_LABEL.2, NOTCH_EXPANDED.width - PAD);
        // The first icon starts on the content margin, to the icon's own bearing.
        assert!((rail_cell(0).0 + 6.0 - PAD).abs() <= 1.0);
    }
}
