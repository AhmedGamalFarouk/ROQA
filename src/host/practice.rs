//! The Muslim practice taps of the host (`cook/design/muslim-features.md` E and G): the Dhikr counter and the Prayer
//! tab's tracking marks. Both keep numbers in the store through the coalesced pending write, never text.

use super::*;
use crate::dhikr::{self, Count};
use crate::motion::Tween;

/// The Dhikr page's motion: the bead's press (1 on a tap, back to 0 on pop) and the track's fill (settle). Both
/// are made by the first tap, so opening the page replays nothing.
#[derive(Default)]
pub(super) struct Practice {
    /// The counter, kept in step with the store's copy (which is what reaches the file).
    pub count: Count,
    motion: Option<(Tween, Tween)>,
    /// The Today tile's Hijri date and what it was read for (day, adjustment): the formatter runs once a day.
    pub today_hijri: Option<(crate::prayer::Ymd, i8, String)>,
}

impl Practice {
    fn tapped(&mut self, from: Count, to: Count) {
        let (press, fill) = self
            .motion
            .get_or_insert_with(|| (Tween::rest(0.0), Tween::rest(from.share())));
        *press = Tween::rest(1.0);
        press.retarget(0.0, motion::POP_TIME, motion::POP);
        fill.retarget(to.share(), motion::SETTLE_TIME, motion::SETTLE);
    }
    /// What the page draws for `count` at `now`.
    pub fn view(&self, now: Instant) -> dhikr::View {
        let count = self.count;
        let (press, fill) = self
            .motion
            .map_or((0.0, count.share()), |(p, f)| (p.value(now), f.value(now)));
        count.view(press, fill)
    }
    pub fn running(&self, now: Instant) -> bool {
        self.motion
            .is_some_and(|(press, fill)| press.running(now) || fill.running(now))
    }
}

impl Desktop {
    /// A click on the Dhikr page: a bead tap counts, Reset clears the count, a chip picks its phrase.
    pub(super) fn dhikr_click(&mut self, hit: layout::dhikr::Hit) {
        use layout::dhikr::Hit;
        let before = self.store.dhikr;
        let after = match hit {
            Hit::Bead => before.tap(),
            Hit::Reset => before.reset(),
            Hit::Chip(phrase) => before.pick(phrase),
        };
        if after == before {
            return;
        }
        self.store.dhikr = after;
        self.pages.practice.count = after;
        self.pages.practice.tapped(before, after);
        self.pending.mark(Instant::now());
        // The press and the fill run on the frame loop until they land.
        for notch in &mut self.surfaces {
            if notch.kind() == SurfaceKind::Notch && notch.visible {
                notch.request(Repaint::Full);
                notch.live = true;
            }
        }
    }

    /// A click on the Prayer tab's chip `index` with tracking on: its tick is set by the time of the tap, or cleared.
    /// False when nothing changed (tracking off, no times, a window that has not begun).
    pub(super) fn track_tap(&mut self, index: usize) -> bool {
        let Some((slots, today, _)) = self.pages.prayer.tracking else {
            return false;
        };
        let local = prayer_os::local_now();
        // The page is rebuilt every minute: a click on a stale day waits for the new one.
        if prayer_tab::day_number(local.ymd) != today {
            return false;
        }
        let slot = slots[index];
        let day = today + slot.day;
        let Some(tick) = crate::tracking::tap(slot, local.secs, self.store.tracked.get(day, index))
        else {
            return false;
        };
        self.store.tracked = self.store.tracked.set(day, index, tick);
        self.pending.mark(Instant::now());
        self.pages.prayer_key = None;
        self.refresh_prayer();
        self.request_notches(Repaint::Full, |_| true);
        true
    }
}
