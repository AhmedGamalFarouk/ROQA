//! The Muslim practice taps of the host (`cook/design/muslim-features.md` E and G): the Dhikr counter and the Prayer
//! tab's tracking marks. Both keep numbers in the store through the coalesced pending write, never text.

use super::*;
use crate::dhikr::{self, Count};
use crate::motion::Tween;

/// The Dhikr page's motion: the bead's press (1 on a tap, back to 0 on pop), the track's fill (settle) and the
/// count and helper cross-fade (settle, with the count they replace). All are made by the first tap, so opening
/// the page replays nothing. `mark` is the Prayer chip whose tracking mark just changed, popping in.
#[derive(Default)]
pub(super) struct Practice {
    /// The counter, kept in step with the store's copy (which is what reaches the file).
    pub count: Count,
    motion: Option<(Tween, Tween, Tween, Count)>,
    mark: Option<(usize, Tween)>,
    /// The Today tile's Hijri date and what it was read for (day, adjustment): the formatter runs once a day.
    pub today_hijri: Option<(crate::prayer::Ymd, i8, String)>,
    /// The open adhkar reading page (`cook/design/adhkar-spec.md` section 5); the page it makes is `Tab::Dhikr`.
    pub reading: Option<Read>,
}

/// An open reading page: its rules, the open list's counts (kept in step with the store's), the card's press (1 on
/// a tap, back to 0 on pop) and its slide in after an item changes (settled at 1).
pub(super) struct Read {
    pub page: dhikr::Reading,
    pub counts: dhikr::Counts,
    press: Tween,
    slide: Tween,
    dir: f32,
}

impl Read {
    fn new(page: dhikr::Reading, counts: dhikr::Counts) -> Read {
        Read {
            page,
            counts,
            press: Tween::rest(0.0),
            slide: Tween::rest(1.0),
            dir: 1.0,
        }
    }
    fn tapped(&mut self) {
        self.press = Tween::rest(1.0);
        self.press.retarget(0.0, motion::POP_TIME, motion::POP);
    }
    /// The item changed, in the direction of the chevron (-1 previous, 1 next).
    fn moved(&mut self, dir: f32) {
        self.dir = dir;
        self.slide = Tween::rest(0.0);
        self.slide.retarget(1.0, motion::PAGE_TIME, motion::SLIDE);
    }
}

impl Practice {
    fn tapped(&mut self, from: Count, to: Count) {
        let (press, fill, swap, old) = self.motion.get_or_insert_with(|| {
            (
                Tween::rest(0.0),
                Tween::rest(from.share()),
                Tween::rest(1.0),
                from,
            )
        });
        *press = Tween::rest(1.0);
        press.retarget(0.0, motion::POP_TIME, motion::POP);
        fill.retarget(to.share(), motion::SETTLE_TIME, motion::SETTLE);
        // A tap mid-fade keeps the number on screen at the alpha it has (old = it, so no jump to opaque).
        let now = Instant::now();
        *swap = Tween::rest(if swap.running(now) {
            1.0 - swap.value(now)
        } else {
            0.0
        });
        swap.retarget(1.0, motion::SETTLE_TIME, motion::SETTLE);
        *old = from;
    }
    /// What the page draws for `count` at `now`.
    pub fn view(&self, now: Instant) -> dhikr::View {
        let count = self.count;
        let (press, fill, swap, old) = self.motion.map_or((0.0, count.share(), 1.0, count), |m| {
            (m.0.value(now), m.1.value(now), m.2.value(now), m.3)
        });
        count.view(press, fill, old, swap)
    }
    /// A tracking mark changed on chip `index`: it pops in from nothing.
    fn marked(&mut self, index: usize) {
        let mut pop = Tween::rest(0.0);
        pop.retarget(1.0, motion::POP_TIME, motion::POP);
        self.mark = Some((index, pop));
    }
    /// The chip with a popping mark and the pop (1 at rest); no chip is `usize::MAX`.
    pub fn mark(&self, now: Instant) -> (usize, f32) {
        self.mark
            .map_or((usize::MAX, 1.0), |(index, pop)| (index, pop.value(now)))
    }
    /// What the reading page draws at `now`, when one is open.
    pub fn read_view(&self, now: Instant) -> Option<dhikr::ReadView> {
        let read = self.reading.as_ref()?;
        let slide = motion::smooth(read.slide.value(now));
        Some(
            read.page
                .view(&read.counts, read.press.value(now), (slide, read.dir)),
        )
    }
    pub fn running(&self, now: Instant) -> bool {
        self.motion.is_some_and(|(press, fill, swap, _)| {
            press.running(now) || fill.running(now) || swap.running(now)
        }) || self.mark.is_some_and(|(_, pop)| pop.running(now))
            || self
                .reading
                .as_ref()
                .is_some_and(|read| read.press.running(now) || read.slide.running(now))
    }
}

impl Desktop {
    /// A click on the Dhikr page: a bead tap counts, Reset clears the count, a chip picks its phrase.
    pub(super) fn dhikr_click(&mut self, hit: layout::dhikr::Hit) {
        use layout::dhikr::Hit;
        if hit == Hit::Entry {
            match dhikr::Entry::of(&self.pages.prayer) {
                dhikr::Entry::Open(evening) => self.open_reading(evening, false),
                dhikr::Entry::Message(_, weather::Action::Refresh(false)) => self.weather_refresh(),
                dhikr::Entry::Message(_, weather::Action::SetCity) => self.open_city_settings(),
                _ => {}
            }
            return;
        }
        let before = self.store.dhikr;
        let after = match hit {
            Hit::Bead => before.tap(),
            Hit::Reset => before.reset(),
            Hit::Chip(phrase) => before.pick(phrase),
            Hit::Entry => before,
        };
        if after == before {
            return;
        }
        self.store.dhikr = after;
        self.pages.practice.count = after;
        self.pages.practice.tapped(before, after);
        self.pending.mark(Instant::now());
        self.animate_notches();
    }

    /// The press, fill, fade and pop run on the frame loop until they land.
    pub(super) fn animate_notches(&mut self) {
        for notch in &mut self.surfaces {
            if notch.kind() == SurfaceKind::Notch && notch.visible {
                notch.request(Repaint::Full);
                notch.live = true;
            }
        }
    }

    /// Opens the reading page on a list at its first dhikr below its target. From a notice it also opens the panel.
    pub(super) fn open_reading(&mut self, evening: bool, from_notice: bool) {
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        self.store.adhkar = self.store.adhkar.on(today);
        let counts = self.store.adhkar.counts[usize::from(evening)];
        let page = dhikr::Reading::open(evening, &counts, from_notice);
        self.pages.practice.reading = Some(Read::new(page, counts));
        if from_notice {
            self.move_notches(true);
        }
        self.request_notches(Repaint::Full, |_| true);
        self.animate_notches();
    }

    /// Opens or closes every visible notch's panel (the pointer is on the one clicked, so a click opens it for good).
    pub(super) fn move_notches(&mut self, open: bool) {
        for notch in &mut self.surfaces {
            if notch.kind() != SurfaceKind::Notch || !notch.visible {
                continue;
            }
            if let Role::Notch {
                intent, engaged, ..
            } = &mut notch.role
            {
                *engaged = open;
                if open {
                    open_notch(intent, &mut notch.motion);
                } else {
                    notch
                        .motion
                        .retarget(0.0, motion::CLOSE_TIME, motion::CLOSE);
                }
                notch.live = true;
            }
        }
    }

    /// Whether Reset shows: some count of the open list is above 0.
    pub(super) fn reading_counting(&self) -> bool {
        self.pages
            .practice
            .reading
            .as_ref()
            .is_some_and(|read| read.counts.iter().any(|&n| n > 0))
    }

    /// A click on the reading page: Back, Reset, a tap on the card, or a chevron. The counts are numbers in the store.
    pub(super) fn reading_click(&mut self, hit: layout::dhikr::ReadHit) {
        use layout::dhikr::ReadHit;
        let Some(read) = self.pages.practice.reading.as_mut() else {
            return;
        };
        let (before, which) = (read.page, usize::from(read.page.evening));
        let counts = read.counts;
        match hit {
            ReadHit::Back => {
                let closing = before.from_notice;
                self.pages.practice.reading = None;
                if closing {
                    self.move_notches(false);
                }
                self.request_notches(Repaint::Full, |_| true);
                return;
            }
            ReadHit::Reset => read.page.reset(&mut read.counts),
            ReadHit::Card => {
                read.page.tap(&mut read.counts);
                read.tapped();
            }
            ReadHit::Prev | ReadHit::Next => {
                read.page.step(hit == ReadHit::Next);
            }
        }
        if read.page.at != before.at {
            read.moved(if hit == ReadHit::Prev { -1.0 } else { 1.0 });
        }
        if read.counts != counts {
            let today = prayer_tab::day_number(prayer_os::local_now().ymd);
            self.store.adhkar = self.store.adhkar.on(today);
            self.store.adhkar.counts[which] = read.counts;
            self.pending.mark(Instant::now());
        }
        self.request_notches(Repaint::Full, |_| true);
        self.animate_notches();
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
        self.pages.practice.marked(index);
        self.animate_notches();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dhikr_fade_and_mark_pop_rest_first_then_run_to_their_targets() {
        let mut practice = Practice::default();
        let (start, later) = (Instant::now(), Instant::now() + Duration::from_secs(2));
        practice.count = Count { phrase: 0, n: 5 };
        // First show: nothing plays, no chip pops.
        let view = practice.view(start);
        assert_eq!((view.swap, view.press), (1.0, 0.0));
        assert!(view.old_count == view.count && !practice.running(start));
        assert_eq!(practice.mark(start), (usize::MAX, 1.0));
        // A tap: the old count fades out while the new one comes in, then it rests on the new one.
        let (from, to) = (Count { phrase: 0, n: 5 }, Count { phrase: 0, n: 6 });
        practice.count = to;
        practice.tapped(from, to);
        let (view, rest) = (practice.view(Instant::now()), practice.view(later));
        assert!(view.swap < 0.5 && view.old_count == "5" && view.count == "6");
        assert!(practice.running(Instant::now()) && !practice.running(later));
        assert_eq!((rest.swap, rest.press), (1.0, 0.0));
        // A second tap mid-fade: the number shown (6) keeps its alpha and fades out, 7 comes in; no opaque 6.
        let mut practice = Practice::default();
        let (a, b) = (Count { phrase: 0, n: 6 }, Count { phrase: 0, n: 7 });
        practice.count = a;
        practice.tapped(Count { phrase: 0, n: 5 }, a);
        let shown = practice.view(Instant::now()).swap;
        practice.count = b;
        practice.tapped(a, b);
        let view = practice.view(Instant::now());
        assert!(shown < 0.5 && view.old_count == "6" && view.count == "7");
        assert!(
            view.swap > 0.5 && (1.0 - view.swap - shown).abs() < 0.1,
            "6 starts at the alpha it had"
        );
        // A tracking mark pops on its own chip only, then rests at 1.
        practice.marked(2);
        let (chip, pop) = practice.mark(Instant::now());
        assert!(chip == 2 && pop < 0.5 && practice.running(Instant::now()));
        assert_eq!(practice.mark(later), (2, 1.0));
        assert!(!practice.running(later));
    }
}
