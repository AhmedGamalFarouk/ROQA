//! Touch and pen on the dock: a swipe scrolls overflowing pins, a hold lets a pin be dragged.
use crate::dock::{Buttons, SLOT_DIPS, px, visible_slots};
use std::time::{Duration, Instant};

/// A finger must rest this long on a pin before it can be dragged to a new place; moving sooner scrolls.
pub const TOUCH_HOLD: Duration = Duration::from_millis(400);

/// A press that came from touch or pen (Windows marks the synthesized mouse messages in the extra info).
pub fn is_touch(extra_info: isize) -> bool {
    extra_info as u32 & 0xFFFF_FF00 == 0xFF51_5700
}

/// One touch press on a slot: when it began, the first visible slot then, and whether it became a scroll.
pub struct Touch {
    pub since: Instant,
    pub first: usize,
    pub scroll: bool,
    /// Moved before the hold with nothing to scroll: this press never turns into a reorder.
    pub cancelled: bool,
    pub pinned: bool,
}

impl Touch {
    /// One move of the finger: whether the drag may start, and the first slot a swipe now shows.
    pub fn step(
        &mut self,
        from_x: i32,
        x: i32,
        moved: bool,
        overflow: bool,
        dpi: u32,
    ) -> (bool, Option<usize>) {
        if moved && !overflow && self.since.elapsed() < TOUCH_HOLD {
            self.cancelled = true;
        }
        if self.cancelled {
            return (false, None);
        }
        match touch_intent(self.since.elapsed(), moved, overflow, self.scroll) {
            Swipe::Scroll => {
                self.scroll = true;
                (false, Some(swiped_first(self.first, x - from_x, dpi)))
            }
            Swipe::Reorder => (self.pinned, None),
            Swipe::Wait => (false, None),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Swipe {
    Wait,
    Scroll,
    Reorder,
}

/// What a moving finger does: after the hold it reorders; before it, a dock that overflows scrolls and
/// one that fits waits. A scroll that began keeps scrolling.
pub fn touch_intent(held: Duration, moved: bool, overflow: bool, scrolling: bool) -> Swipe {
    if scrolling {
        Swipe::Scroll
    } else if !moved {
        Swipe::Wait
    } else if held >= TOUCH_HOLD {
        Swipe::Reorder
    } else if overflow {
        Swipe::Scroll
    } else {
        Swipe::Wait
    }
}

/// First visible slot after the finger moved `dx_px` from where the swipe began: content follows the finger.
pub fn swiped_first(first: usize, dx_px: i32, dpi: u32) -> usize {
    (first as isize - (dx_px / px(SLOT_DIPS, dpi).max(1)) as isize).max(0) as usize
}

/// Whether the pins are too many to fit, so the dock scrolls.
pub fn overflows(buttons: Buttons, width_px: i32, dpi: u32, slots: usize) -> bool {
    visible_slots(
        Buttons {
            first: 0,
            ..buttons
        },
        width_px,
        dpi,
        slots,
    ) < slots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_scrolls_before_the_hold_and_reorders_after_it() {
        let (early, late) = (Duration::from_millis(50), TOUCH_HOLD);
        assert_eq!(touch_intent(early, false, true, false), Swipe::Wait);
        assert_eq!(touch_intent(early, true, true, false), Swipe::Scroll);
        assert_eq!(touch_intent(early, true, false, false), Swipe::Wait);
        assert_eq!(touch_intent(late, true, true, false), Swipe::Reorder);
        assert_eq!(touch_intent(late, true, false, false), Swipe::Reorder);
        assert_eq!(touch_intent(late, false, true, false), Swipe::Wait);
        // A scroll that began keeps scrolling even when the finger rests past the hold.
        assert_eq!(touch_intent(late, true, true, true), Swipe::Scroll);
        assert!(is_touch(0xFF51_5780u32 as isize) && is_touch(0xFF51_5700u32 as isize));
        assert!(!is_touch(0) && !is_touch(0x1234));
        // Moving early on a dock that fits cancels the press for good: no reorder after the hold.
        let mut press = Touch {
            since: Instant::now(),
            first: 0,
            scroll: false,
            cancelled: false,
            pinned: true,
        };
        assert_eq!(press.step(0, 40, true, false, 96), (false, None));
        press.since -= TOUCH_HOLD;
        assert_eq!(press.step(0, 80, true, false, 96), (false, None));
        // Swiping left by two slots moves two slots on; swiping right never passes the first.
        let slot = px(SLOT_DIPS, 96);
        assert_eq!(swiped_first(1, -2 * slot - 3, 96), 3);
        assert_eq!(swiped_first(1, 5 * slot, 96), 0);
    }
}
