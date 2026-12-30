//! The open notch's tab row, in DIPs from the body's corner: each tab's icon over its name. Only how many tabs there
//! are moves them. Shared by painting, pointer hits and keyboard focus.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rail {
    pub count: usize,
    pub active: usize,
}

/// The first tab's middle.
const FIRST: f32 = 44.0;
/// The line the icons, the time and the microphone and camera dots stand on.
pub const RAIL_MIDDLE: f32 = 16.0;
/// The row takes clicks down to here, above the content's first line.
const ROW_END: f32 = 44.0;

/// From one tab's middle to the next. Seven stand closer, so that the time keeps its place at the row's end.
pub fn rail_step(count: usize) -> f32 {
    if count > 6 { 45.0 } else { 50.0 }
}

/// Tab `index`'s capsule of `count`: the chosen one's fill, the pointer's wash and the keyboard's ring. A fraction is
/// between two tabs.
pub fn rail_cell(count: usize, index: f32) -> (f32, f32, f32, f32) {
    let middle = FIRST + rail_step(count) * index;
    (middle - 20.0, RAIL_MIDDLE - 12.0, 40.0, 24.0)
}

/// The tab under a window point, its name included; none while the panel rows are not drawn.
pub fn rail_tab_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    rail: Rail,
    at: (i32, i32),
) -> Option<usize> {
    let step = rail_step(rail.count);
    let row = (FIRST - step / 2.0, 0.0, step * rail.count as f32, ROW_END);
    let row = scaled_bounds(row, dpi);
    let x = panel_offset_in(window_width, dpi, progress, media, row, at)?;
    // Round each shared boundary once so fractional DPI never leaves a dead pixel.
    (0..rail.count).find(|&index| x < scaled(step * (index + 1) as f32, dpi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_share_boundaries_and_each_centre_picks_its_own_at_every_scale() {
        for (count, dpi) in [1, 5, 7]
            .into_iter()
            .flat_map(|count| [96, 110, 120, 144, 168, 192, 240].map(|dpi| (count, dpi)))
        {
            let rail = Rail { count, active: 0 };
            let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
            let left = notch_body(width, dpi, notch_shape(1.0, false)).left;
            let hit = |at| rail_tab_at(width, dpi, 1.0, false, rail, at);
            let cells: Vec<_> = (0..count)
                .map(|i| scaled_bounds(rail_cell(count, i as f32), dpi))
                .collect();
            for (index, cell) in cells.iter().enumerate() {
                let centre = left + cell.x + cell.width / 2;
                for y in [cell.y + cell.height / 2, scaled(36.0, dpi)] {
                    assert_eq!(hit((centre, y)), Some(index), "{dpi}: icon and name");
                }
            }
            let end = cells[count - 1].x + cells[count - 1].width;
            for x in cells[0].x..end {
                assert!(hit((left + x, cells[0].y)).is_some(), "{dpi}: gap at {x}");
            }
            assert_eq!(hit((left + cells[0].x, scaled(ROW_END, dpi))), None);
        }
    }

    #[test]
    fn the_tab_row_is_closed_with_the_notch_and_leaves_the_time_and_content_clear() {
        let rail = Rail {
            count: 7,
            active: 0,
        };
        assert_eq!(rail_tab_at(480, 96, 0.0, false, rail, (240, 20)), None);
        // The chosen tab's capsule starts on the content margin, and the last one leaves the time its 40.
        assert_eq!(rail_cell(7, 0.0).0, PAD);
        for count in [6, 7] {
            let (x, _, w, _) = rail_cell(count, count as f32 - 1.0);
            assert!(x + w <= NOTCH_EXPANDED.width - PAD - 40.0, "{count}");
        }
    }
}
