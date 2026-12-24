//! A folder's popup (`design/two-dots`): its name, a pencil to change it, and its apps three to a line. Pure
//! geometry.
use super::Item;
use crate::{dock::px, layout::Bounds};

/// The panel's width, where the first icon stands and how far the next ones are, in DIPs.
const WIDTH: i32 = 232;
const ICON: i32 = 40;
const FIRST: (i32, i32) = (28, 60);
const PITCH: (i32, i32) = (64, 62);
const ACROSS: usize = 3;
/// A cell reaches this far round its icon.
const ROUND: i32 = 8;

/// The popup is a folder's: its name, its members, then the pencil.
pub fn is(items: &[Item]) -> bool {
    matches!(
        items,
        [Item::Label, members @ .., Item::Rename]
            if members.iter().all(|item| matches!(item, Item::Member(_)))
    )
}

/// The window's size and its panel inside the transparent margin `margin`, in pixels.
pub fn layout(dpi: u32, margin: i32, items: &[Item]) -> ((i32, i32), Bounds) {
    let lines = items.len().saturating_sub(2).div_ceil(ACROSS).max(1) as i32;
    let panel = Bounds {
        x: margin,
        y: margin,
        width: px(WIDTH, dpi),
        height: px(FIRST.1 + (lines - 1) * PITCH.1 + ICON + 22, dpi),
    };
    ((panel.width + 2 * margin, panel.height + 2 * margin), panel)
}

/// Each row's rectangle on `panel`: the name, a cell for each member, the pencil.
pub fn rects(dpi: u32, panel: Bounds, items: &[Item]) -> Vec<Bounds> {
    let at = |x, y, width, height| Bounds {
        x: panel.x + px(x, dpi),
        y: panel.y + px(y, dpi),
        width: px(width, dpi),
        height: px(height, dpi),
    };
    let members = items.len().saturating_sub(2);
    let side = ICON + 2 * ROUND;
    std::iter::once(at(24, 12, 148, 32))
        .chain((0..members).map(|index| {
            let (column, line) = ((index % ACROSS) as i32, (index / ACROSS) as i32);
            at(
                FIRST.0 - ROUND + column * PITCH.0,
                FIRST.1 - ROUND + line * PITCH.1,
                side,
                side,
            )
        }))
        .chain(std::iter::once(at(180, 10, 36, 36)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_apps_are_where_the_design_has_them() {
        let mut items = vec![Item::Label];
        items.extend((0..5).map(Item::Member));
        items.push(Item::Rename);
        assert!(is(&items) && !is(&[Item::Label, Item::SaveName]));
        let (_, panel) = layout(96, 0, &items);
        assert_eq!((panel.width, panel.height), (232, 184));
        let rects = rects(96, panel, &items);
        // Icons at 28 and 60, 64 apart and 62 down.
        assert_eq!((rects[1].x, rects[1].y), (20, 52));
        assert_eq!((rects[5].x, rects[5].y), (84, 114));
    }
}
