//! The Command Center's flow layout (`cook/design/command-center.md`): one panel, 304 DIPs wide (a card's width), 8 in from each
//! side. State tiles and the Lock and Sleep tiles go in pairs, every other row spans the width. Pure geometry.
use super::{Item, Quick};
use crate::{dock::px, layout::Bounds};

/// Where a slider's line starts in its row, how long it is and where its figures end, in DIPs: the same with an
/// arrow beside the row and without one.
pub const SLIDER_LEFT: i32 = 46;
pub const SLIDER_LONG: i32 = 146;
pub const SLIDER_END: i32 = 238;

/// A slider row's line, which the pointer's place is read on.
pub fn rail(row: Bounds, dpi: u32) -> Bounds {
    Bounds {
        x: row.x + px(SLIDER_LEFT, dpi),
        width: px(SLIDER_LONG, dpi),
        ..row
    }
}

/// The panel's width, and its padding on every side, in DIPs.
pub const WIDTH: i32 = super::card::WIDTH;
const PAD: i32 = 8;
/// What the Refused note says; the painter gives it a capsule.
pub const REFUSED: &str = "Couldn't connect.";

/// The popup is the Command Center: it opens with a state tile, or with a page's header.
pub fn is(items: &[Item]) -> bool {
    matches!(
        items.first(),
        Some(Item::QuickTile(..) | Item::Quick(Quick::Back))
    )
}

/// The popup shows a network page (Wi-Fi or Bluetooth), not the main body.
pub fn page(items: &[Item]) -> bool {
    items.first() == Some(&Item::Quick(Quick::Back))
}

/// A row nobody presses: a Bluetooth device, the connected network.
pub fn inert(item: Item) -> bool {
    matches!(
        item,
        Item::QuickTile(Quick::Row(_), ..) | Item::Quick(Quick::Power(_) | Quick::ThemeNote)
    )
}

/// The Windows settings page a right-click on a row opens; `None` for a row with no sensible page.
pub fn settings(item: Item, title: &str) -> Option<&'static str> {
    Some(match item {
        Item::QuickTile(Quick::WiFi, ..) => "ms-settings:network-wifi",
        Item::QuickTile(Quick::Bluetooth, ..) => "ms-settings:bluetooth",
        Item::QuickTile(Quick::Airplane, ..) => "ms-settings:network-airplanemode",
        Item::QuickTile(Quick::Hotspot, ..) => "ms-settings:network-mobilehotspot",
        Item::QuickTile(Quick::KeepAwake | Quick::Choice(_), ..)
        | Item::Quick(Quick::Power(_) | Quick::Sleep) => "ms-settings:powersleep",
        Item::Level(..) if title.starts_with("Brightness") => "ms-settings:display",
        Item::Level(..) => "ms-settings:sound",
        _ => return None,
    })
}

/// A round footer button's side, and how far the footer's parts stand in from the panel's padding, in DIPs.
const ROUND: i32 = 36;
const INSET: i32 = 16;
/// A network page's switch, and the room its header leaves for it.
const SWITCH: (i32, i32) = (40, 22);
const SWITCH_ROOM: i32 = 56;
/// The square an arrow is pressed in, and the room the row beside it leaves for it.
const ARROW: (i32, i32) = (32, 44);
/// The footer's section.
const FOOT: u8 = 5;

/// How many of a row share a line, its height and its section, in DIPs.
fn shape(item: Item, page: bool) -> (usize, i32, u8) {
    match item {
        Item::QuickTile(Quick::Row(_) | Quick::Connect(_), ..) => (1, 44, 3),
        Item::QuickTile(Quick::Choice(_), ..) => (3, 32, 6),
        Item::QuickTile(..) => (2, 48, 0),
        Item::Quick(Quick::Back) => (1, 48, 0),
        Item::Quick(Quick::WifiSettings | Quick::BluetoothSettings) => (1, 44, 4),
        Item::Quick(Quick::Lock | Quick::Sleep | Quick::Settings) => (1, ROUND, FOOT),
        Item::Quick(Quick::Power(_)) => (1, 24, 2),
        Item::Label if page => (1, 28, 3),
        Item::Label => (1, 36, 1),
        _ => (1, 40, 1),
    }
}

/// The space above a row in `section`, after a row of `last`.
fn gap(last: u8, section: u8) -> i32 {
    match (last, section) {
        (3, 3) | (1, 1) => 0,
        (_, 4) => 8,
        (0, 1) => 14,
        (1, 2 | 6) => 12,
        (_, FOOT) => INSET,
        _ => 8,
    }
}

/// A network page's switch for its radio, which sits in the header.
fn switch(item: Item, page: bool) -> bool {
    page && matches!(item, Item::QuickTile(Quick::WiFi | Quick::Bluetooth, ..))
}

/// An arrow at the end of the row before it: the apps' sound, the other screens, the devices' batteries.
fn arrow(item: Item) -> bool {
    matches!(
        item,
        Item::Quick(Quick::Sound | Quick::Screens | Quick::Devices)
    )
}

/// The theme page: Back on top, the pictures three to a line, and the note beside the last one.
fn themes(dpi: u32, items: &[Item]) -> (Vec<Bounds>, i32) {
    let at = |x, y, width, height| Bounds {
        x: px(x, dpi),
        y: px(y, dpi),
        width: px(width, dpi),
        height: px(height, dpi),
    };
    let mut picks = 0;
    let rects = items
        .iter()
        .map(|&item| match item {
            Item::Quick(Quick::Back) => at(PAD, PAD, WIDTH - 2 * PAD, 48),
            Item::Quick(Quick::ThemeNote) => at(120, 262, 160, 48),
            _ => {
                let (column, line) = (picks % 3, picks / 3);
                picks += 1;
                at(24 + 88 * column, 64 + 92 * line, 80, 80)
            }
        })
        .collect();
    (rects, px(344, dpi))
}

/// The rows' rectangles in `panel`, and the panel's height, all in pixels.
fn place(dpi: u32, width: i32, items: &[Item], page: bool) -> (Vec<Bounds>, i32) {
    if items.contains(&Item::Quick(Quick::ThemeNote)) {
        return themes(dpi, items);
    }
    let (pad, gutter, inset) = (px(PAD, dpi), px(8, dpi), px(INSET, dpi));
    let inner = width - 2 * pad;
    let mut rects = Vec::with_capacity(items.len());
    let mut y = pad;
    let mut last = None;
    let mut index = 0;
    while index < items.len() {
        let item = items[index];
        if switch(item, page) {
            // On the header's line, which leaves it room.
            let (wide, high) = (px(SWITCH.0, dpi), px(SWITCH.1, dpi));
            rects.push(Bounds {
                x: pad + inner - wide - px(14, dpi),
                y: pad + (px(48, dpi) - high) / 2,
                width: wide,
                height: high,
            });
            index += 1;
            continue;
        }
        if arrow(item)
            && let Some(row) = rects.last_mut()
        {
            let side = px(ARROW.0, dpi);
            row.width -= px(ARROW.1, dpi);
            let beside = Bounds {
                x: row.x + row.width,
                y: row.y + (row.height - side) / 2,
                width: side,
                height: side,
            };
            rects.push(beside);
            index += 1;
            continue;
        }
        let (across, height, section) = shape(item, page);
        if let Some(last) = last {
            y += px(gap(last, section), dpi);
        }
        let row = |x, width| Bounds {
            x,
            y,
            width,
            height: px(height, dpi),
        };
        let together = |count: usize| {
            items[index..]
                .iter()
                .take(count)
                .take_while(|&&next| shape(next, page) == (across, height, section))
                .count()
                == count
        };
        let taken = if section == FOOT {
            let side = px(ROUND, dpi);
            let count = items[index..]
                .iter()
                .take_while(|&&next| shape(next, page).2 == FOOT)
                .count();
            for (at, &next) in items[index..index + count].iter().enumerate() {
                // Settings stands at the right; the rest run from the left.
                let x = if next == Item::Quick(Quick::Settings) {
                    pad + inner - inset - side
                } else {
                    pad + inset + at as i32 * (side + gutter)
                };
                rects.push(row(x, side));
            }
            count
        } else if across == 3 && together(3) {
            let third = (inner - 2 * inset) / 3;
            rects.extend((0..3).map(|at| row(pad + inset + at * third, third)));
            3
        } else if across == 2 && together(2) {
            let half = (inner - gutter) / 2;
            rects.push(row(pad, half));
            rects.push(row(pad + half + gutter, half));
            2
        } else {
            let room = items.get(index + 1).is_some_and(|&next| switch(next, page));
            let room = if room { px(SWITCH_ROOM, dpi) } else { 0 };
            rects.push(row(pad, inner - room));
            1
        };
        index += taken;
        y += px(height, dpi);
        last = Some(section);
    }
    // The round buttons stand further from the panel's foot.
    let foot = if last == Some(FOOT) { inset } else { 0 };
    (rects, y + pad + foot)
}

/// The panel's height in pixels at `dpi` for `items`.
pub fn height(dpi: u32, items: &[Item], page: bool) -> i32 {
    place(dpi, px(WIDTH, dpi), items, page).1
}

/// Each row's rectangle, placed on `panel`.
pub fn rects(dpi: u32, panel: Bounds, items: &[Item], page: bool) -> Vec<Bounds> {
    let mut rects = place(dpi, panel.width, items, page).0;
    for rect in &mut rects {
        rect.x += panel.x;
        rect.y += panel.y;
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(action: Quick) -> Item {
        Item::QuickTile(action, false, false)
    }

    #[test]
    fn the_main_body_is_where_the_design_has_it() {
        let items = [
            tile(Quick::WiFi),
            tile(Quick::Bluetooth),
            tile(Quick::Airplane),
            tile(Quick::Hotspot),
            tile(Quick::KeepAwake),
            tile(Quick::Theme),
            Item::Level(62, false),
            Item::Level(80, false),
            Item::Quick(Quick::Power(Some((82, false)))),
            tile(Quick::Choice(0)),
            tile(Quick::Choice(1)),
            tile(Quick::Choice(2)),
            Item::Quick(Quick::Lock),
            Item::Quick(Quick::Sleep),
            Item::Quick(Quick::Settings),
        ];
        let panel = Bounds {
            x: 0,
            y: 0,
            width: WIDTH,
            height: 0,
        };
        let rects = rects(96, panel, &items, false);
        // The design's card (design/two-dots): 304 by 414.
        assert_eq!(height(96, &items, false), 414);
        assert_eq!((rects[1].x, rects[1].y, rects[1].width), (156, 8, 140));
        assert_eq!((rects[6].y, rects[7].y), (182, 222));
        assert_eq!((rects[8].y, rects[9].y), (274, 306));
        assert_eq!((rects[9].x, rects[11].x + rects[11].width), (24, 279));
        assert_eq!((rects[12].x, rects[13].x, rects[14].x), (24, 68, 244));
        assert_eq!(rects[12].y, 354);
    }

    #[test]
    fn an_arrow_stands_beside_its_row_and_moves_nothing_else() {
        let plain = [
            tile(Quick::WiFi),
            Item::Level(62, false),
            Item::Level(80, false),
            Item::Quick(Quick::Power(Some((82, false)))),
            Item::Quick(Quick::Lock),
        ];
        let mut items = plain.to_vec();
        items.insert(2, Item::Quick(Quick::Sound));
        items.insert(5, Item::Quick(Quick::Devices));
        let panel = |dpi| Bounds {
            x: 0,
            y: 0,
            width: px(WIDTH, dpi),
            height: 0,
        };
        for dpi in [96, 144, 192] {
            let (before, after) = (
                rects(dpi, panel(dpi), &plain, false),
                rects(dpi, panel(dpi), &items, false),
            );
            assert_eq!(height(dpi, &items, false), height(dpi, &plain, false));
            let tops = |at: &[usize], rects: &[Bounds]| -> Vec<i32> {
                at.iter().map(|&row| rects[row].y).collect()
            };
            assert_eq!(
                tops(&[0, 1, 3, 4, 6], &after),
                tops(&[0, 1, 2, 3, 4], &before)
            );
            for (row, arrow) in [(1, 2), (4, 5)] {
                assert_eq!(after[arrow].x, after[row].x + after[row].width);
                assert_eq!(
                    after[arrow].y + after[arrow].height / 2,
                    after[row].y + after[row].height / 2
                );
            }
            // The line is the same with an arrow and without one, and the figures end before the arrow.
            assert_eq!(rail(after[1], dpi), rail(before[1], dpi));
            assert!(rail(after[1], dpi).width < after[1].width);
            assert!(after[1].x + px(SLIDER_END, dpi) <= after[2].x);
        }
        let arrow = rects(96, panel(96), &items, false)[2];
        assert_eq!((arrow.x + arrow.width / 2, arrow.width), (268, 32));
    }

    #[test]
    fn a_network_page_has_its_switch_on_the_header_s_line() {
        let items = [
            Item::Quick(Quick::Back),
            tile(Quick::WiFi),
            tile(Quick::Connect(0)),
        ];
        let panel = Bounds {
            x: 0,
            y: 0,
            width: WIDTH,
            height: 0,
        };
        let rects = rects(96, panel, &items, true);
        assert_eq!((rects[1].x, rects[1].y), (242, 21));
        assert!(rects[0].x + rects[0].width <= rects[1].x);
        assert_eq!(rects[2].y, 64);
    }

    #[test]
    fn the_theme_page_has_three_pictures_to_a_line() {
        let mut items = vec![Item::Quick(Quick::Back)];
        items.extend([tile(Quick::PickTheme(crate::theme::Theme::Classic)); 7]);
        items.push(Item::Quick(Quick::ThemeNote));
        let panel = Bounds {
            x: 0,
            y: 0,
            width: WIDTH,
            height: 0,
        };
        let rects = rects(96, panel, &items, true);
        assert_eq!(height(96, &items, true), 344);
        assert_eq!((rects[3].x, rects[3].y), (200, 64));
        assert_eq!((rects[7].x, rects[7].y), (24, 248));
    }

    #[test]
    fn right_click_names_a_settings_page() {
        assert_eq!(
            settings(tile(Quick::Bluetooth), "Bluetooth\tOn"),
            Some("ms-settings:bluetooth")
        );
        assert_eq!(
            settings(tile(Quick::WiFi), "Wi-Fi"),
            Some("ms-settings:network-wifi")
        );
        assert_eq!(
            settings(Item::Level(40, false), "Brightness"),
            Some("ms-settings:display")
        );
        assert_eq!(
            settings(Item::Level(40, false), "Volume"),
            Some("ms-settings:sound")
        );
        assert_eq!(settings(Item::Quick(Quick::Lock), "Lock"), None);
        assert_eq!(settings(tile(Quick::Row(false)), "Mouse"), None);
    }

    #[test]
    fn a_page_stacks_its_rows_as_the_design_has_them() {
        let items = [
            Item::Quick(Quick::Back),
            tile(Quick::Connect(0)),
            Item::QuickTile(Quick::Row(true), true, false),
            Item::Quick(Quick::WifiSettings),
        ];
        let panel = Bounds {
            x: 0,
            y: 0,
            width: WIDTH,
            height: 0,
        };
        let rects = rects(96, panel, &items, true);
        assert_eq!((rects[1].y, rects[2].y), (64, 64 + 44));
        assert_eq!(rects[3].y, rects[2].y + 44 + 8);
        assert!(inert(items[2]) && !inert(items[1]));
    }
}
