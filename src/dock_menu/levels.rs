//! Geometry and roles exclusive to the dock's Volume and Brightness menus.
use super::{Bounds, Item, dock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    Volume,
    Brightness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Master,
    App,
    Monitor,
    State(bool),
    Quiet,
    Device(bool),
}

impl Origin {
    pub fn role(self, index: usize, item: Item) -> Role {
        match item {
            Item::Device(_, current) => Role::Device(current),
            Item::LevelState(reading) => Role::State(reading),
            Item::Level(..) => match self {
                Self::Brightness => Role::Monitor,
                Self::Volume if index == 0 => Role::Master,
                Self::Volume => Role::App,
            },
            _ => Role::Quiet,
        }
    }
}

pub(crate) struct Layout {
    pub dpi: u32,
    pub panel: Bounds,
    pub rows: Vec<Bounds>,
    /// The Sound popup's mute button, beside its title.
    pub mute: Option<Bounds>,
}

/// The pointer's "row" while it is over the title's mute button.
pub(crate) const HEAD: usize = usize::MAX;

/// Sound has a title and a mute button; the media panel's output list is its devices alone.
pub(crate) fn titled(origin: Origin, items: &[Item]) -> bool {
    origin == Origin::Volume && items.first().is_some_and(|&item| !device(item))
}

impl Layout {
    pub fn size(&self) -> (i32, i32) {
        (
            self.panel.width + 2 * self.panel.x,
            self.panel.height + 2 * self.panel.y,
        )
    }
}

fn device(item: Item) -> bool {
    matches!(item, Item::Device(..))
}

/// Fit the width first, then show a complete contiguous prefix at this offset.
/// Even tiny work areas use the same effective DPI for painting and input.
pub(crate) fn layout(
    native_dpi: u32,
    room: Bounds,
    items: &[Item],
    offset: usize,
    titled: bool,
) -> Layout {
    let mut dpi = native_dpi.max(1);
    let tall = |item| if device(item) { 44 } else { 60 };
    let tallest = items.iter().map(|&item| tall(item)).max().unwrap_or(60);
    let head = if titled { 56 } else { 12 };
    while dpi > 1
        && (dock::px(280, dpi) + 2 * dock::px(8, dpi) > room.width
            || dock::px(head + tallest + 12, dpi) + 2 * dock::px(8, dpi) > room.height)
    {
        dpi -= 1;
    }
    let px = |dip| dock::px(dip, dpi);
    let margin = px(8);
    let width = px(320).min(room.width - 2 * margin);
    let mut rows = Vec::new();
    // Accumulate DIP edges before scaling so fractional DPI cannot drift between rows.
    let mut bottom = head;
    let mut previous_device = true;
    for &item in &items[offset..] {
        let is_device = device(item);
        // Room for the "Plays from" caption over the devices.
        let gap = if !previous_device && is_device { 36 } else { 0 };
        let top = bottom + gap;
        let next = top + tall(item);
        if px(next + 12) + 2 * margin > room.height {
            break;
        }
        let (left, right) = if is_device { (8, 8) } else { (20, 24) };
        rows.push(Bounds {
            x: margin + px(left),
            y: margin + px(top),
            width: width - px(left) - px(right),
            height: px(next) - px(top),
        });
        bottom = next;
        previous_device = is_device;
    }
    Layout {
        dpi,
        panel: Bounds {
            x: margin,
            y: margin,
            width,
            height: px(bottom + 12),
        },
        rows,
        mute: titled.then(|| Bounds {
            x: margin + width - px(54),
            y: margin + px(12),
            width: px(36),
            height: px(36),
        }),
    }
}

/// The rail and icon use these exact rectangles in both the painter and pointer handling.
pub(crate) fn rail(row: Bounds, dpi: u32) -> Bounds {
    let px = |dip| dock::px(dip, dpi);
    Bounds {
        x: row.x + px(48),
        y: row.y + px(28),
        width: row.width - px(48),
        height: px(24),
    }
}

pub(crate) fn icon(row: Bounds, dpi: u32) -> Bounds {
    let px = |dip| dock::px(dip, dpi);
    Bounds {
        x: row.x,
        y: row.y + px(14),
        width: px(32),
        height: px(32),
    }
}

pub(crate) fn contains(rect: Bounds, point: (i32, i32)) -> bool {
    (rect.x..rect.x + rect.width).contains(&point.0)
        && (rect.y..rect.y + rect.height).contains(&point.1)
}

pub(crate) fn mute(
    origin: Origin,
    index: usize,
    item: Item,
    row: Bounds,
    dpi: u32,
    point: (i32, i32),
) -> bool {
    origin.role(index, item) == Role::App && contains(icon(row, dpi), point)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Mute,
    Level,
    Device(usize),
    Inert,
}

pub(crate) fn target(
    origin: Origin,
    index: usize,
    item: Item,
    row: Bounds,
    dpi: u32,
    point: (i32, i32),
) -> Target {
    if !contains(row, point) {
        return Target::Inert;
    }
    if mute(origin, index, item, row, dpi, point) {
        return Target::Mute;
    }
    match item {
        Item::Level(..) => Target::Level,
        Item::Device(index, _) => Target::Device(index),
        _ => Target::Inert,
    }
}

/// Scroll by the incumbent three-row step, bounded by the visible count so a
/// one-row viewport cannot skip controls that would then be unreachable.
pub(crate) fn scroll(offset: usize, visible: usize, count: usize, up: bool) -> usize {
    let step = visible.clamp(1, 3);
    if up {
        offset.saturating_sub(step)
    } else if offset + visible < count {
        (offset + step).min(count.saturating_sub(1))
    } else {
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::mix_percent;

    fn room(width: i32, height: i32) -> Bounds {
        Bounds {
            x: -1920,
            y: -240,
            width,
            height,
        }
    }

    #[test]
    fn approved_panels_have_the_mock_dimensions_and_row_rhythm() {
        let apps = [Item::Level(68, false); 4];
        assert_eq!(
            layout(96, room(1920, 1000), &apps, 0, false).size(),
            (336, 280)
        );
        let monitors = [
            Item::Level(72, false),
            Item::LevelState(true),
            Item::LevelState(false),
        ];
        assert_eq!(
            layout(96, room(1920, 1000), &monitors, 0, false).size(),
            (336, 220)
        );
        let devices = [
            Item::Level(54, false),
            Item::Label,
            Item::Device(0, false),
            Item::Device(1, true),
            Item::Device(2, false),
        ];
        assert_eq!(
            layout(96, room(1920, 1000), &devices, 0, false).size(),
            (336, 328)
        );
        // With its title, the design's card: 320 by 372.
        let titled = layout(96, room(1920, 1000), &devices, 0, true);
        assert_eq!(titled.size(), (336, 372));
        assert!(titled.mute.is_some_and(|mute| mute.y < titled.rows[0].y));
    }

    #[test]
    fn rail_mapping_uses_the_separate_track_and_clamps_the_name_and_value_area() {
        for dpi in [96, 120, 144, 192] {
            let l = layout(dpi, room(1920, 1500), &[Item::Level(50, false)], 0, false);
            let row = l.rows[0];
            let rail = rail(row, dpi);
            for (x, expected) in [
                (row.x, 0),
                (rail.x, 0),
                (rail.x + rail.width / 2, 50),
                (rail.x + rail.width, 100),
                (rail.x + rail.width + 100, 100),
            ] {
                assert_eq!(mix_percent(x, rail), expected, "{dpi} DPI, x={x}");
            }
            assert_eq!(rail.width, dock::px(228, dpi));
        }
    }

    #[test]
    fn only_app_icon_targets_mute_including_when_no_bitmap_has_arrived() {
        for dpi in [96, 120, 144, 192] {
            let row = layout(
                dpi,
                room(1920, 1500),
                &[Item::Level(50, false); 2],
                0,
                false,
            )
            .rows[1];
            let icon = icon(row, dpi);
            let inside = (icon.x + icon.width / 2, icon.y + icon.height / 2);
            assert!(mute(
                Origin::Volume,
                1,
                Item::Level(50, false),
                row,
                dpi,
                inside
            ));
            assert!(!mute(
                Origin::Volume,
                0,
                Item::Level(50, false),
                row,
                dpi,
                inside
            ));
            assert!(!mute(
                Origin::Brightness,
                1,
                Item::Level(50, false),
                row,
                dpi,
                inside
            ));
            assert!(!mute(
                Origin::Volume,
                1,
                Item::Level(50, false),
                row,
                dpi,
                (inside.0, row.y + dock::px(8, dpi))
            ));
            assert!(!mute(
                Origin::Volume,
                1,
                Item::Level(50, false),
                row,
                dpi,
                (icon.x + icon.width, inside.1)
            ));
        }
    }

    #[test]
    fn presses_distinguish_mute_drag_device_identity_and_inert_states() {
        let row = layout(96, room(1920, 1500), &[Item::Level(50, false)], 0, false).rows[0];
        let at_icon = (row.x + 16, row.y + 30);
        assert_eq!(
            target(Origin::Volume, 2, Item::Level(50, false), row, 96, at_icon),
            Target::Mute
        );
        assert_eq!(
            target(
                Origin::Volume,
                2,
                Item::Level(50, false),
                row,
                96,
                (row.x + 16, row.y + 8)
            ),
            Target::Level
        );
        assert_eq!(
            target(Origin::Volume, 0, Item::Level(50, false), row, 96, at_icon),
            Target::Level
        );
        assert_eq!(
            target(Origin::Volume, 6, Item::Device(3, true), row, 96, at_icon),
            Target::Device(3)
        );
        for item in [Item::Label, Item::LevelState(true), Item::LevelState(false)] {
            assert_eq!(
                target(Origin::Brightness, 1, item, row, 96, at_icon),
                Target::Inert
            );
        }
    }

    #[test]
    fn reading_and_unsupported_slots_are_inert_and_do_not_move_other_monitors() {
        let before = [
            Item::Level(72, false),
            Item::LevelState(true),
            Item::LevelState(false),
        ];
        let after = [
            Item::Level(72, false),
            Item::Level(35, false),
            Item::LevelState(false),
        ];
        for dpi in [96, 120, 144, 192] {
            let a = layout(dpi, room(1920, 1500), &before, 0, false);
            let b = layout(dpi, room(1920, 1500), &after, 0, false);
            assert_eq!(a.rows, b.rows);
            for (index, item) in before.into_iter().enumerate().skip(1) {
                assert!(matches!(
                    Origin::Brightness.role(index, item),
                    Role::State(_)
                ));
                assert!(!mute(
                    Origin::Volume,
                    index,
                    item,
                    a.rows[index],
                    dpi,
                    (a.rows[index].x, a.rows[index].y)
                ));
            }
        }
    }

    #[test]
    fn mixed_height_prefixes_scroll_without_phantom_gaps_or_partial_rows() {
        let items = [
            Item::Level(50, false),
            Item::Label,
            Item::Device(0, false),
            Item::Device(1, true),
            Item::Device(2, false),
        ];
        for dpi in [96, 120, 144, 192] {
            let room = room(1920, dock::px(260, dpi));
            let first = layout(dpi, room, &items, 0, false);
            assert_eq!(first.rows.len(), 3);
            assert_eq!(
                first.rows[2].y - first.rows[1].y - first.rows[1].height,
                dock::px(36, dpi)
            );
            let offset = scroll(0, first.rows.len(), items.len(), false);
            let next = layout(dpi, room, &items, offset, false);
            assert_eq!(offset, 3);
            assert_eq!(next.rows[0].y, dock::px(20, dpi));
            assert_eq!(next.rows[0].height, dock::px(44, dpi));
            assert_eq!(next.rows.len(), 2);
            assert!(next.size().1 <= room.height);
        }
        assert_eq!(scroll(0, 1, 5, false), 1);
        assert_eq!(scroll(1, 1, 5, true), 0);
        assert_eq!(scroll(3, 2, 5, false), 3);
    }

    #[test]
    fn narrow_short_and_negative_origin_work_areas_fit_complete_rows_at_each_scale() {
        let items = [
            Item::Level(50, false),
            Item::LevelState(true),
            Item::Device(0, true),
        ];
        for dpi in [96, 120, 144, 192] {
            for (width, height) in [
                (376, 600),
                (320, 600),
                (296, 600),
                (180, 150),
                (32, 24),
                (640, 120),
            ] {
                let work = room(width, height);
                let l = layout(dpi, work, &items, 0, false);
                let (w, h) = l.size();
                assert!(!l.rows.is_empty(), "{width}x{height} at {dpi}");
                assert!(w <= width && h <= height, "{w}x{h}, room {width}x{height}");
                let dock = Bounds {
                    x: -1800,
                    y: work.y + height,
                    width: 100,
                    height: 60,
                };
                let placed = super::super::place(-1750, dock, work, (w, h));
                assert!(placed.x >= work.x && placed.x + w <= work.x + width);
                assert!(placed.y >= work.y && placed.y + h <= dock.y);
                let rail = rail(l.rows[0], l.dpi);
                assert!(rail.width > 0 && rail.x + rail.width <= l.panel.x + l.panel.width);
            }
        }
        let narrow = layout(96, room(296, 600), &items, 0, false);
        assert_eq!(rail(narrow.rows[0], 96).width, 188);
    }
}
