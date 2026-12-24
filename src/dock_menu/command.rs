//! The Command Center's flow layout (`cook/design/command-center.md`): one panel, 304 DIPs wide (a card's width), 8 in from each
//! side. State tiles and the Lock and Sleep tiles go in pairs, every other row spans the width. Pure geometry.
use super::{Item, Quick};
use crate::{dock::px, layout::Bounds};

/// Where a slider's line starts and how far from the row's right end it stops, in DIPs.
pub const SLIDER_LEFT: i32 = 40;
pub const SLIDER_RIGHT: i32 = 56;

/// A slider row's line, which the pointer's place is read on.
pub fn rail(row: Bounds, dpi: u32) -> Bounds {
    Bounds {
        x: row.x + px(SLIDER_LEFT, dpi),
        width: row.width - px(SLIDER_LEFT + SLIDER_RIGHT, dpi),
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
    matches!(item, Item::QuickTile(Quick::Row(_), ..))
}

/// The Windows settings page a right-click on a row opens; `None` for a row with no sensible page.
pub fn settings(item: Item, title: &str) -> Option<&'static str> {
    Some(match item {
        Item::QuickTile(Quick::WiFi, ..) => "ms-settings:network-wifi",
        Item::QuickTile(Quick::Bluetooth, ..) => "ms-settings:bluetooth",
        Item::QuickTile(Quick::Airplane, ..) => "ms-settings:network-airplanemode",
        Item::QuickTile(Quick::Hotspot, ..) => "ms-settings:network-mobilehotspot",
        Item::QuickTile(Quick::KeepAwake, ..) | Item::Quick(Quick::Power | Quick::Sleep) => {
            "ms-settings:powersleep"
        }
        Item::Level(..) if title.starts_with("Brightness") => "ms-settings:display",
        Item::Level(..) => "ms-settings:sound",
        _ => return None,
    })
}

/// Whether a row takes half the width, its height and its section, in DIPs.
fn shape(item: Item, page: bool) -> (bool, i32, u8) {
    match item {
        Item::QuickTile(Quick::Row(_) | Quick::Connect(_) | Quick::PickTheme(_), ..) => {
            (false, 44, 3)
        }
        Item::QuickTile(..) => (true, 48, 0),
        Item::Quick(Quick::Back) => (false, 48, 0),
        Item::Quick(Quick::WifiSettings | Quick::BluetoothSettings) => (false, 36, 4),
        Item::Quick(Quick::Lock | Quick::Sleep) => (true, 36, 2),
        Item::Quick(Quick::Power) => (false, 36, 2),
        Item::Label if page => (false, 28, 3),
        _ => (false, 36, 1),
    }
}

/// The space above a row in `section`, after a row of `last`.
fn gap(last: u8, section: u8) -> i32 {
    match (last, section) {
        (3, 3) => 4,
        (_, 4) => 8,
        (0, 1) | (1, 2) => 12,
        _ => 8,
    }
}

/// The rows' rectangles in `panel`, and the panel's height, all in pixels.
fn place(dpi: u32, width: i32, items: &[Item], page: bool) -> (Vec<Bounds>, i32) {
    let (pad, gutter) = (px(PAD, dpi), px(8, dpi));
    let inner = width - 2 * pad;
    let half = (inner - gutter) / 2;
    let mut rects = Vec::with_capacity(items.len());
    let mut y = pad;
    let mut last = None;
    let mut index = 0;
    while index < items.len() {
        let (is_half, height, section) = shape(items[index], page);
        let pair = is_half
            && items
                .get(index + 1)
                .is_some_and(|next| shape(*next, page) == (true, height, section));
        if let Some(last) = last {
            y += px(gap(last, section), dpi);
        }
        let row = |x, width| Bounds {
            x,
            y,
            width,
            height: px(height, dpi),
        };
        if pair {
            rects.push(row(pad, half));
            rects.push(row(pad + half + gutter, half));
            index += 2;
        } else {
            rects.push(row(pad, inner));
            index += 1;
        }
        y += px(height, dpi);
        last = Some(section);
    }
    (rects, y + pad)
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
    fn the_main_body_pairs_tiles_and_spans_the_rest() {
        let items = [
            tile(Quick::WiFi),
            tile(Quick::Airplane),
            tile(Quick::Hotspot),
            Item::Level(62, false),
            Item::Level(80, false),
            Item::Quick(Quick::Power),
            Item::Quick(Quick::Lock),
            Item::Quick(Quick::Sleep),
        ];
        let panel = Bounds {
            x: 0,
            y: 0,
            width: WIDTH,
            height: 0,
        };
        let rects = rects(96, panel, &items, false);
        // Two tiles share a line, the odd third one spans it, sliders follow 12 below.
        assert_eq!((rects[0].width, rects[1].x), (140, 8 + 140 + 8));
        assert_eq!((rects[2].x, rects[2].width), (8, 288));
        assert_eq!(rects[3].y, 8 + 48 + 8 + 48 + 12);
        assert_eq!(rects[7].x, rects[6].x + 140 + 8);
        assert_eq!(height(96, &items, false), rects[7].y + 36 + 8);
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
    fn a_page_stacks_its_rows_four_apart() {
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
        assert_eq!(rects[2].y, rects[1].y + 44 + 4);
        assert_eq!(rects[3].y, rects[2].y + 44 + 8);
        assert!(inert(items[2]) && !inert(items[1]));
    }
}
