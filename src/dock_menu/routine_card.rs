//! The card a routine's dock button shows on hover (`design/two-dots`, "Card / A routine"): how many steps it has,
//! each with what it is set to, then Run and Edit steps. Pure geometry.
use super::{Item, RoutineRow};
use crate::{dock::px, layout::Bounds};

/// The panel's width, the header's place, where the steps start and a step's height, in DIPs.
const WIDTH: i32 = 304;
const HEAD: (i32, i32) = (20, 60);
const TOP: i32 = 92;
const STEP: i32 = 36;

/// The popup is a routine's card.
pub fn is(items: &[Item]) -> bool {
    matches!(items.first(), Some(Item::Routine(RoutineRow::Count(_))))
}

/// Each row's rectangle from the panel's corner, in DIPs, and the panel's height.
fn place(items: &[Item]) -> (Vec<Bounds>, i32) {
    let at = |x, y, width, height| Bounds {
        x,
        y,
        width,
        height,
    };
    let steps = items
        .iter()
        .filter(|item| matches!(item, Item::Routine(RoutineRow::Shown(_))))
        .count() as i32;
    let buttons = TOP + STEP * steps + 12;
    let mut y = TOP;
    let rects = items
        .iter()
        .map(|item| match item {
            Item::Routine(RoutineRow::Count(_)) => at(8, HEAD.0, WIDTH - 16, HEAD.1),
            Item::Routine(RoutineRow::Run) => at(24, buttons, 140, 36),
            Item::Routine(RoutineRow::Edit) => at(172, buttons, 108, 36),
            _ => {
                y += STEP;
                at(8, y - STEP, WIDTH - 16, STEP)
            }
        })
        .collect();
    (rects, buttons + 36 + 24)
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
    use crate::routine::Step;

    #[test]
    fn five_steps_make_the_card_the_design_has() {
        let mut items = vec![Item::Routine(RoutineRow::Count(5))];
        items.extend([Item::Routine(RoutineRow::Shown(Step::Apps)); 5]);
        items.extend([
            Item::Routine(RoutineRow::Run),
            Item::Routine(RoutineRow::Edit),
        ]);
        assert!(is(&items));
        let (_, panel) = layout(96, 0, &items);
        assert_eq!((panel.width, panel.height), (304, 344));
        let rects = rects(96, panel, &items);
        assert_eq!((rects[1].y, rects[5].y), (92, 236));
        assert_eq!((rects[6].x, rects[6].y, rects[7].x), (24, 284, 172));
    }
}
