//! The widget popups' card layout (`cook/design/widgets-mixed.md`): one panel, 304 DIPs wide, whose content is a
//! stack of blocks 256 DIPs wide, 24 in from each side. Pure geometry: nothing here draws or opens a window.
use super::{Item, WidgetAction};
use crate::{dock::px, edge::list_layout, layout::Bounds};

/// The panel's width and the content's side inset, in DIPs.
pub const WIDTH: i32 = 304;
const INSET: i32 = 24;
const TOP: i32 = 20;
const BOTTOM: i32 = 24;
/// The month bar's arrow capsules are this wide, at both ends.
pub const ARROW: i32 = 32;
/// A button's height, and the gap a button row keeps above itself and between two buttons.
const BUTTON: i32 = 36;
const GAP: i32 = 8;
const WATER_ADD: i32 = 44;

/// A card opens with its header, the weather hero or the month bar; every other list is a plain list of rows.
pub fn is_card(items: &[Item]) -> bool {
    matches!(
        items.first(),
        Some(Item::Head | Item::Hero(_) | Item::Month(_) | Item::Wait(_))
    )
}

/// Rows a card shows but never presses: they get no hover and no click.
pub fn inert(item: Item) -> bool {
    matches!(
        item,
        Item::Head
            | Item::Note
            | Item::Hero(_)
            | Item::Hours
            | Item::Glass(..)
            | Item::Ring(..)
            | Item::Wait(_)
            | Item::Slot(_)
            | Item::Meter(_)
    )
}

/// A button's height in DIPs: the Water card's Add is taller than the rest.
fn button(item: Item) -> i32 {
    if item == Item::Widget(WidgetAction::WaterAdd) {
        WATER_ADD
    } else {
        BUTTON
    }
}

/// A block's height in DIPs.
fn height(item: Item) -> i32 {
    match item {
        Item::Head => 30,
        Item::Hero(_) => 72,
        Item::Hours => 62, // band 6 down, 56 tall; the card's bottom or a button row's gap follows
        Item::Glass(..) => 92,
        Item::Ring(..) => 58,
        Item::Wait(_) => 76,
        Item::CalendarWeek(_, _, band) if band & super::TWO_DATES != 0 => 36,
        Item::Slot(_) | Item::CalendarWeek(..) | Item::Pair => 32,
        Item::Month(_) | Item::Tile(_) => 44,
        Item::Meter(_) => 38,
        Item::Widget(_) | Item::Refresh(_) => button(item) + GAP,
        _ => 26,
    }
}

/// The widths of a row of two buttons in `width` pixels: the Water minus is a round 44 DIPs beside its wide
/// button, any other two share the width.
fn split(second: Item, width: i32, dpi: u32) -> (i32, i32) {
    let gap = px(GAP, dpi);
    if matches!(second, Item::Widget(WidgetAction::WaterRemove)) {
        (width - px(WATER_ADD, dpi) - gap, px(WATER_ADD, dpi))
    } else {
        ((width - gap) / 2, (width - gap) - (width - gap) / 2)
    }
}

/// The window size, the panel and each item's rectangle (window pixels) for a card of `items`.
pub fn layout(dpi: u32, items: &[Item]) -> ((i32, i32), Bounds, Vec<Bounds>) {
    let (_, margin) = list_layout(dpi, 0);
    let (x, width) = (margin.x + px(INSET, dpi), px(WIDTH - 2 * INSET, dpi));
    let mut y = margin.y + px(TOP, dpi);
    let mut rects = Vec::with_capacity(items.len());
    let mut at = 0;
    while at < items.len() {
        let item = items[at];
        let block = px(height(item), dpi);
        if let Item::Widget(_) | Item::Refresh(_) = item {
            let top = y + px(GAP, dpi);
            let row = |left: i32, width: i32| Bounds {
                x: left,
                y: top,
                width,
                height: px(button(item), dpi),
            };
            if let Some(&next @ Item::Widget(_)) = items.get(at + 1) {
                let (first, second) = split(next, width, dpi);
                rects.push(row(x, first));
                rects.push(row(x + width - second, second));
                at += 1;
            } else {
                rects.push(row(x, width));
            }
        } else {
            rects.push(Bounds {
                x,
                y,
                width,
                height: block,
            });
        }
        y += block;
        at += 1;
    }
    let panel = Bounds {
        height: y + px(BOTTOM, dpi) - margin.y,
        width: px(WIDTH, dpi),
        ..margin
    };
    let size = (panel.width + 2 * margin.x, panel.height + 2 * margin.y);
    (size, panel, rects)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_widgets_have_full_width_contiguous_hit_targets() {
        let mut items = vec![Item::Head];
        items.extend(
            crate::dock::Button::WIDGETS[..5]
                .iter()
                .copied()
                .map(Item::Tile),
        );
        for dpi in [96, 120, 144, 192] {
            let (_, panel, rows) = layout(dpi, &items);
            for (above, row) in rows.iter().zip(&rows[1..]) {
                assert_eq!(row.y, above.y + above.height);
                assert_eq!(row.height, px(44, dpi));
                assert_eq!(row.width, px(WIDTH - 2 * INSET, dpi));
            }
            let last = rows.last().unwrap();
            assert_eq!(
                last.y + last.height + px(BOTTOM, dpi),
                panel.y + panel.height
            );
        }
    }

    #[test]
    fn a_card_stacks_its_blocks_inside_one_panel() {
        let items = [
            Item::Head,
            Item::Glass(3, 8),
            Item::Note,
            Item::Widget(WidgetAction::WaterAdd),
            Item::Widget(WidgetAction::WaterRemove),
        ];
        assert!(is_card(&items));
        let (size, panel, rects) = layout(96, &items);
        assert_eq!(rects.len(), items.len());
        assert_eq!(panel.width, 304);
        // The head, glass and note sit one under the other; both buttons share one row.
        assert!(rects[0].y + rects[0].height <= rects[1].y);
        assert!(rects[1].y + rects[1].height <= rects[2].y);
        assert_eq!(rects[3].y, rects[4].y);
        assert!(rects[3].x + rects[3].width < rects[4].x);
        // The minus is a 44 DIP circle at the right edge of the content; the panel closes under the buttons.
        assert_eq!((rects[4].width, rects[4].height), (44, 44));
        assert_eq!(rects[3].height, 44);
        assert_eq!(rects[4].x + rects[4].width, panel.x + 304 - 24);
        assert!(rects[4].y + rects[4].height < panel.y + panel.height);
        assert_eq!(size.0, panel.width + 2 * panel.x);
    }

    /// The Water card is 244 DIPs tall: 20 + head 30 + glass 92 + note 26 + 8 and a 44 button row + 24.
    #[test]
    fn the_water_card_is_244_dips_tall() {
        for glass in [Item::Glass(0, 8), Item::Glass(9, 8), Item::Glass(3, 30)] {
            let items = [
                Item::Head,
                glass,
                Item::Note,
                Item::Widget(WidgetAction::WaterAdd),
            ];
            let (_, panel, rects) = layout(96, &items);
            assert_eq!((rects[1].height, rects[3].height), (92, 44));
            assert_eq!(panel.height, 244);
        }
    }

    #[test]
    fn two_buttons_share_the_width_and_one_button_takes_it_all() {
        let two = [
            Item::Head,
            Item::Widget(WidgetAction::TimerPause),
            Item::Widget(WidgetAction::TimerExtend),
        ];
        let (_, _, rects) = layout(96, &two);
        assert_eq!(rects[1].width, rects[2].width);
        assert_eq!(rects[1].x + rects[1].width + 8, rects[2].x);
        let one = [Item::Head, Item::Widget(WidgetAction::WaterAdd)];
        assert_eq!(layout(96, &one).2[1].width, 256);
    }

    #[test]
    fn the_refresh_button_is_one_full_width_block_at_the_end() {
        let items = [
            Item::Hero(crate::weather::Icon::Clear),
            Item::Refresh(false),
        ];
        let (_, panel, rects) = layout(96, &items);
        assert_eq!(rects[1].width, 256);
        assert_eq!(rects[1].height, 36);
        assert_eq!(height(Item::Refresh(true)), 44);
        assert_eq!(rects[1].x, panel.x + 24);
        // A lone button never pairs with the Refresh that follows a pair.
        let next = [Item::Widget(WidgetAction::SetCity), Item::Refresh(false)];
        let (_, _, rects) = layout(96, &next);
        assert_eq!((rects[0].width, rects[1].width), (256, 256));
        assert!(rects[0].y + rects[0].height < rects[1].y);
    }

    #[test]
    fn only_the_list_rows_that_do_something_are_pressable() {
        assert!(inert(Item::Glass(8, 8)) && inert(Item::Slot(1)) && inert(Item::Head));
        assert!(!inert(Item::Widget(WidgetAction::WaterAdd)) && !inert(Item::Month(false)));
        assert!(!is_card(&[Item::Label, Item::Pair]));
        assert!(!is_card(&[]));
    }

    /// Spacing spec (cards): 24 under the last block's ink, so the hours band (6 down, 56 tall) ends 24 above the edge.
    #[test]
    fn the_weather_card_closes_24_under_the_hours_band() {
        let items = [Item::Hero(crate::weather::Icon::Clear), Item::Hours];
        let (_, panel, rects) = layout(96, &items);
        assert_eq!(panel.y + panel.height - (rects[1].y + 6 + 56), 24);
    }

    #[test]
    fn a_card_scales_with_the_dpi() {
        let items = [Item::Month(false), Item::CalendarWeek(None, 0, 0)];
        let (small, ..) = layout(96, &items);
        let (large, ..) = layout(192, &items);
        assert_eq!(large.0, 2 * small.0);
    }
}
