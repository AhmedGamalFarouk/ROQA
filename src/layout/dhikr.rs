//! The Dhikr page's grid (`cook/design/muslim-features.md` E), in DIPs from the body's corner: the bead capsule, the
//! Reset capsule above it and the four phrase chips on the Prayer page's chip row.
use super::{PAD, on_slot, scaled_bounds};

pub const BEAD: (f32, f32, f32, f32) = (136.0, 36.0, 208.0, 52.0);
pub const RESET: (f32, f32, f32, f32) = (290.0, 8.0, 54.0, 18.0);
/// Four chips across the content width with the 6 gutter.
pub fn chip(index: usize) -> (f32, f32, f32, f32) {
    const WIDTH: f32 = (super::NOTCH_EXPANDED.width - 2.0 * PAD - 3.0 * 6.0) / 4.0;
    (PAD + (WIDTH + 6.0) * index as f32, 92.0, WIDTH, 28.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Bead,
    Reset,
    Chip(usize),
}

/// What a window point is on (2 DIPs of slack; Reset only while `counting`); none closed.
pub fn hit_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
    counting: bool,
) -> Option<Hit> {
    let on = |(x, y, w, h): (f32, f32, f32, f32)| {
        let slot = scaled_bounds((x - 2.0, y - 2.0, w + 4.0, h + 4.0), dpi);
        on_slot(slot, window, dpi, progress, media, at.0, at.1)
    };
    if counting && on(RESET) {
        return Some(Hit::Reset);
    }
    if on(BEAD) {
        return Some(Hit::Bead);
    }
    (0..4).find(|&i| on(chip(i))).map(Hit::Chip)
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
        assert!((RESET.0 + RESET.2 - (360.0 - PAD)).abs() < 0.01);
    }
}
