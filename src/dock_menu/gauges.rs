//! The Drives and Device batteries popups (`design/two-dots`): a title, then a line for each drive or device, with
//! a drive's eject button on its row and the Recycle Bin last. Pure geometry.
use super::Item;
use crate::{dock::px, layout::Bounds};

/// The panel's width, where the first row starts, a row's height and the bin's, in DIPs.
const WIDTH: i32 = 304;
const TOP: i32 = 46;
const ROW: i32 = 56;
const BIN: i32 = 32;
/// How much of its row an eject button takes.
const EJECT: i32 = 50;

/// The popup lists drives and the Recycle Bin.
fn drives(items: &[Item]) -> bool {
    items
        .iter()
        .all(|item| matches!(item, Item::Place(_) | Item::Eject(_)))
}

/// The popup is one of the two.
pub fn is(items: &[Item]) -> bool {
    !items.is_empty() && (drives(items) || items.iter().all(|&item| item == Item::Battery))
}

pub fn title(items: &[Item]) -> &'static str {
    if drives(items) { "Drives" } else { "Batteries" }
}

/// Each row's rectangle from the panel's corner, in DIPs, and the panel's height.
fn place(items: &[Item]) -> (Vec<Bounds>, i32) {
    let drives = drives(items);
    let mut rects: Vec<Bounds> = Vec::with_capacity(items.len());
    let mut y = TOP;
    for (index, &item) in items.iter().enumerate() {
        let row = |y, height| Bounds {
            x: 8,
            y,
            width: WIDTH - 16,
            height,
        };
        if let Item::Eject(_) = item {
            if let Some(drive) = rects.last_mut() {
                drive.width -= EJECT;
                let (x, y) = (WIDTH - 58, drive.y + 17);
                rects.push(Bounds {
                    x,
                    y,
                    width: 36,
                    height: 36,
                });
            }
        } else if drives && index + 1 == items.len() {
            // The Recycle Bin comes last (`places::list`), on a lower row of its own.
            y += 12;
            rects.push(row(y, BIN));
            y += BIN;
        } else {
            rects.push(row(y, ROW));
            y += ROW;
        }
    }
    (rects, y + if drives { 10 } else { 18 })
}

/// The window's size and its panel inside the transparent margin `margin`, in pixels.
pub fn layout(dpi: u32, margin: i32, items: &[Item]) -> ((i32, i32), Bounds) {
    let panel = Bounds {
        x: margin,
        y: margin,
        width: px(WIDTH, dpi),
        height: px(place(items).1, dpi),
    };
    ((panel.width + 2 * margin, panel.height + 2 * margin), panel)
}

/// Each row's rectangle on `panel`.
pub fn rects(dpi: u32, panel: Bounds, items: &[Item]) -> Vec<Bounds> {
    place(items)
        .0
        .into_iter()
        .map(|row| Bounds {
            x: panel.x + px(row.x, dpi),
            y: panel.y + px(row.y, dpi),
            width: px(row.width, dpi),
            height: px(row.height, dpi),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_drives_and_the_bin_are_where_the_design_has_them() {
        let items = [
            Item::Place(0),
            Item::Place(1),
            Item::Place(2),
            Item::Eject(2),
            Item::Place(3),
        ];
        assert!(is(&items) && is(&[Item::Battery]) && !is(&[Item::Settings]));
        let (_, panel) = layout(96, 0, &items);
        assert_eq!((panel.width, panel.height), (304, 268));
        let rects = rects(96, panel, &items);
        assert_eq!((rects[1].y, rects[2].width), (102, 238));
        assert_eq!((rects[3].x, rects[3].y), (246, 175));
        assert_eq!((rects[4].y, rects[4].height), (226, 32));
        assert_eq!(layout(96, 0, &[Item::Battery; 3]).1.height, 232);
    }
}
