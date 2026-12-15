//! Dhikr controls in DIPs from the body's corner, shared by painting, pointer hits and keyboard focus.
use super::{PAD, on_slot, scaled_bounds};

pub const BEAD: (f32, f32, f32, f32) = (126.0, 33.0, 214.0, 34.0);
pub const RESET: (f32, f32, f32, f32) = (76.0, 11.0, 50.0, 18.0);
pub const ENTRY: (f32, f32, f32, f32) = (226.0, 11.0, 114.0, 18.0);
pub const MESSAGE: (f32, f32, f32, f32) = (132.0, 11.0, 208.0, 18.0);
/// The reading page (`cook/design/adhkar-spec.md` section 5): a tall page, its back disc, card and chevrons.
pub const READ_RESET: (f32, f32, f32, f32) = (290.0, 8.0, 54.0, 18.0);
pub const READ_HEIGHT: u16 = 208;
pub const BACK: (f32, f32, f32, f32) = (12.0, 7.0, 24.0, 24.0);
pub const CARD: (f32, f32, f32, f32) = (16.0, 38.0, 328.0, 128.0);
pub const PREV: (f32, f32, f32, f32) = (16.0, 174.0, 24.0, 24.0);
pub const NEXT: (f32, f32, f32, f32) = (320.0, 174.0, 24.0, 24.0);
/// Six-DIP gaps, with more room for the longer phrases.
pub fn chip(index: usize) -> (f32, f32, f32, f32) {
    let (x, width) = [(PAD, 81.0), (103.0, 88.0), (197.0, 81.0), (284.0, 60.0)][index];
    (x, 77.0, width, 38.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Bead,
    Reset,
    Chip(usize),
    Entry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadHit {
    Back,
    Reset,
    Card,
    Prev,
    Next,
}

/// What a window point is on (2 DIPs of slack; Reset only while `counting`); none closed.
pub fn hit_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
    (counting, entry): (bool, Option<bool>),
) -> Option<Hit> {
    let on = |(x, y, w, h): (f32, f32, f32, f32)| {
        let slot = scaled_bounds((x - 2.0, y - 2.0, w + 4.0, h + 4.0), dpi);
        on_slot(slot, window, dpi, progress, media, at.0, at.1)
    };
    if counting && on(RESET) {
        return Some(Hit::Reset);
    }
    if let Some(wide) = entry
        && on(if wide { MESSAGE } else { ENTRY })
    {
        return Some(Hit::Entry);
    }
    if on(BEAD) {
        return Some(Hit::Bead);
    }
    (0..4).find(|&i| on(chip(i))).map(Hit::Chip)
}

/// What a window point is on of the reading page (2 DIPs of slack; Reset only while `counting`); none closed.
pub fn read_hit_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
    counting: bool,
) -> Option<ReadHit> {
    let on = |(x, y, w, h): (f32, f32, f32, f32)| {
        let slot = scaled_bounds((x - 2.0, y - 2.0, w + 4.0, h + 4.0), dpi);
        on_slot(slot, window, dpi, progress, media, at.0, at.1)
    };
    [
        (BACK, ReadHit::Back, true),
        (READ_RESET, ReadHit::Reset, counting),
        (PREV, ReadHit::Prev, true),
        (NEXT, ReadHit::Next, true),
        (CARD, ReadHit::Card, true),
    ]
    .into_iter()
    .find(|&(slot, _, live)| live && on(slot))
    .map(|(_, hit, _)| hit)
}

/// The Prayer page's chip under a window point (for tracking marks); none closed.
pub fn prayer_chip_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
) -> Option<usize> {
    (0..5).find(|&i| {
        on_slot(
            super::prayer_chip(i, dpi),
            window,
            dpi,
            progress,
            media,
            at.0,
            at.1,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{fast_tick, fast_tick_at, notch_body, notch_shape, prayer_chip, scaled};

    #[test]
    fn counting_and_reading_links_hit_only_when_present_at_each_scale() {
        for dpi in [96, 120, 144, 192, 240] {
            let window = scaled(440.0, dpi);
            let left = notch_body(window, dpi, notch_shape(1.0, false)).left;
            let hit = |slot, state| {
                let b = scaled_bounds(slot, dpi);
                let at = (left + b.x + b.width / 2, b.y + b.height / 2);
                hit_at(window, dpi, 1.0, false, at, state)
            };
            for (wide, link) in [(false, ENTRY), (true, MESSAGE)] {
                let state = (true, Some(wide));
                assert_eq!(hit(link, state), Some(Hit::Entry));
                assert_eq!(hit(RESET, state), Some(Hit::Reset));
                assert_eq!(hit(BEAD, state), Some(Hit::Bead));
                assert_eq!(hit(link, (true, None)), None);
                assert_eq!(hit(RESET, (false, Some(wide))), None);
            }
            for i in 0..4 {
                let b = scaled_bounds(chip(i), dpi);
                assert!(b.x >= scaled(PAD, dpi) && b.x + b.width <= scaled(344.0, dpi) + 1);
                assert!((b.y + b.height - scaled(115.0, dpi)).abs() <= 1);
                assert_eq!(hit(chip(i), (false, None)), Some(Hit::Chip(i)));
            }
        }
    }

    #[test]
    fn fasting_target_and_prayer_rows_stay_separate_at_each_scale() {
        for dpi in [96, 120, 144, 192, 240] {
            let window = scaled(440.0, dpi);
            let left = notch_body(window, dpi, notch_shape(1.0, false)).left;
            let tick = fast_tick(dpi);
            let at = (left + tick.x + tick.width / 2, tick.y + tick.height / 2);
            assert!(fast_tick_at(window, dpi, 1.0, false, at));
            assert_eq!(prayer_chip_at(window, dpi, 1.0, false, at), None);
            for i in 0..5 {
                let b = prayer_chip(i, dpi);
                assert_eq!(b.width, scaled(60.0, dpi));
                let x = left + b.x + b.width / 2;
                for y in [b.y, b.y + b.height - 1] {
                    let at = (x, y);
                    assert_eq!(prayer_chip_at(window, dpi, 1.0, false, at), Some(i));
                    assert!(!fast_tick_at(window, dpi, 1.0, false, at));
                }
            }
        }
    }

    #[test]
    fn the_reading_page_targets_are_apart_and_inside_the_panel_and_its_window() {
        let parts = [BACK, READ_RESET, CARD, PREV, NEXT];
        for (i, a) in parts.iter().enumerate() {
            assert!(
                a.0 >= 0.0 && a.0 + a.2 <= 360.0,
                "{a:?} inside the 360 wide panel"
            );
            assert!(a.1 + a.3 <= f32::from(READ_HEIGHT), "{a:?} inside the page");
            for b in &parts[i + 1..] {
                let apart = a.0 + a.2 + 4.0 <= b.0
                    || b.0 + b.2 + 4.0 <= a.0
                    || a.1 + a.3 + 4.0 <= b.1
                    || b.1 + b.3 + 4.0 <= a.1;
                assert!(apart, "{a:?} and {b:?} keep their 2 DIP slack apart");
            }
        }
        assert!((NEXT.0 + NEXT.2 - (360.0 - PAD)).abs() < 0.01);
        assert!(
            f32::from(READ_HEIGHT) + 44.0 <= 288.0,
            "page plus shadow room fits the window"
        );
    }

    #[test]
    fn the_four_chips_fill_the_content_width_and_clear_the_bead_and_reset() {
        let (last_x, _, last_w, _) = chip(3);
        assert!((last_x + last_w - (360.0 - PAD)).abs() < 0.01);
        for i in 0..3 {
            let (x, _, w, _) = chip(i);
            assert!(chip(i + 1).0 - (x + w) >= 5.99);
        }
        let (_, by, _, bh) = BEAD;
        assert!(by + bh < chip(0).1, "the bead sits above the chips");
        assert!(RESET.1 + RESET.3 < by, "Reset sits above the bead");
        for link in [ENTRY, MESSAGE] {
            assert!(RESET.0 + RESET.2 + 4.0 <= link.0);
            assert!(link.1 + link.3 + 4.0 <= by);
        }
    }
}
