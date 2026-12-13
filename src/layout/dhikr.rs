//! The Dhikr page's grid (`cook/design/muslim-features.md` E), in DIPs from the body's corner: the bead capsule, the
//! Reset capsule above it and the four phrase chips on the Prayer page's chip row.
use super::{BODY_END, BODY_Y, GUTTER, PAD, on_slot, scaled_bounds};

pub const BEAD: (f32, f32, f32, f32) = (136.0, BODY_Y, 208.0, 36.0);
pub const RESET: (f32, f32, f32, f32) = (290.0, 8.0, 54.0, 18.0);
/// The Morning or Evening entry left of Reset, and the wider slot that says why there is none (no place yet).
pub const ENTRY: (f32, f32, f32, f32) = (182.0, 8.0, 100.0, 18.0);
pub const MESSAGE: (f32, f32, f32, f32) = (96.0, 8.0, 186.0, 18.0);
/// The reading page (`cook/design/adhkar-spec.md` section 5): a tall page, its back disc, card and chevrons.
pub const READ_HEIGHT: u16 = 208;
pub const BACK: (f32, f32, f32, f32) = (12.0, 7.0, 24.0, 24.0);
pub const CARD: (f32, f32, f32, f32) = (16.0, 38.0, 328.0, 128.0);
pub const PREV: (f32, f32, f32, f32) = (16.0, 174.0, 24.0, 24.0);
pub const NEXT: (f32, f32, f32, f32) = (320.0, 174.0, 24.0, 24.0);
/// Four chips across the content width with the 8 gutter, ending the band.
pub fn chip(index: usize) -> (f32, f32, f32, f32) {
    const WIDTH: f32 = (super::NOTCH_EXPANDED.width - 2.0 * PAD - 3.0 * GUTTER) / 4.0;
    (
        PAD + (WIDTH + GUTTER) * index as f32,
        BODY_END - 28.0,
        WIDTH,
        28.0,
    )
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
        (RESET, ReadHit::Reset, counting),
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

    #[test]
    fn the_reading_page_targets_are_apart_and_inside_the_panel_and_its_window() {
        let parts = [BACK, RESET, CARD, PREV, NEXT];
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
        assert!(ENTRY.0 + ENTRY.2 < RESET.0 && MESSAGE.0 + MESSAGE.2 < RESET.0);
    }

    #[test]
    fn the_four_chips_fill_the_content_width_and_clear_the_bead_and_reset() {
        let (last_x, _, last_w, _) = chip(3);
        assert!((last_x + last_w - (360.0 - PAD)).abs() < 0.01);
        for i in 0..3 {
            let (x, _, w, _) = chip(i);
            assert!(chip(i + 1).0 - (x + w) >= 7.99);
        }
        let (_, by, _, bh) = BEAD;
        assert!(by + bh < chip(0).1, "the bead sits above the chips");
        assert!(RESET.1 + RESET.3 < by, "Reset sits above the bead");
        assert!((RESET.0 + RESET.2 - (360.0 - PAD)).abs() < 0.01);
    }
}
