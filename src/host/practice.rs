//! The Muslim practice taps of the host (`cook/design/muslim-features.md` E and G): the Dhikr counter and the Prayer
//! tab's tracking marks. Both keep numbers in the store through the coalesced pending write, never text.

use super::*;
use crate::dhikr::{self, Count};
use crate::motion::Tween;

/// The Dhikr page's motion: the pad's press (1 on a tap, back to 0 on pop), then on settle the beads' fill, the
/// helper's cross-fade (with the count it replaces) and the count shown, which rolls. All are made by the first tap, so opening
/// the page replays nothing. `mark` is the Prayer chip whose tracking mark just changed, popping in.
#[derive(Default)]
pub(super) struct Practice {
    /// The counter, kept in step with the store's copy (which is what reaches the file).
    pub count: Count,
    /// The count Reset or another phrase just cleared, and when: Undo until the next count or the page closes. Never
    /// stored.
    undo: Option<(Count, Instant)>,
    motion: Option<(Tween, Tween, Tween, Tween, Count)>,
    mark: Option<(usize, Tween)>,
    /// The Today tile's Hijri date and what it was read for (day, adjustment): the formatter runs once a day.
    pub today_hijri: Option<(crate::prayer::Ymd, i8, String)>,
    /// The open adhkar reading page (`cook/design/adhkar-spec.md` section 5); the page it makes is `Tab::Dhikr`.
    pub reading: Option<Read>,
    /// The store's adhkar progress as of `today` (the local day number), kept in step by `adhkar_today`: the Dhikr
    /// header and the reading page read their progress and week from it.
    pub adhkar: dhikr::Progress,
    pub today: i64,
    /// The store's reader state (expanded-list counts, panels, recordings), kept in step like `adhkar`.
    pub reader: dhikr::Reader,
    /// Prayer tracking's calendar, edit menu and reminder.
    pub track: super::prayer_log::TrackRun,
}

/// An open reading page: its rules, the open list's counts (kept in step with the store's) and the local day they
/// are for, the dhikr counted since it opened (newest last, for Undo), whether Reset waits for its second press,
/// the counter's press (1 on a tap, back to 0 on pop), the pane's slide in after an item changes (settled at 1),
/// the passage's scroll in DIPs, the moment until which a counter press is ignored after the page went on by
/// itself, and the reading's recording (its player, when it should end, and whether it failed to play).
pub(super) struct Read {
    pub page: dhikr::Reading,
    pub counts: dhikr::Counts,
    day: i64,
    undo: Vec<u8>,
    confirm: bool,
    options: bool,
    press: Tween,
    slide: Tween,
    dir: f32,
    scroll: Tween,
    hold: Option<Instant>,
    player: crate::prayer_os::Player,
    until: Option<Instant>,
    failed: bool,
}

/// Undo remembers this many counts, the longest list's taps over (100 + 10 + the rest); older ones drop off.
const UNDO_DEPTH: usize = 160;
/// After the last repetition moves the page on, a counter press this soon is the same press repeated (a double
/// click, a bounce), not a count of the next reading.
const HOLD: Duration = Duration::from_millis(450);

impl Read {
    fn new(page: dhikr::Reading, counts: dhikr::Counts, day: i64) -> Read {
        Read {
            page,
            counts,
            day,
            undo: Vec::new(),
            confirm: false,
            options: false,
            press: Tween::rest(0.0),
            slide: Tween::rest(1.0),
            dir: 1.0,
            scroll: Tween::rest(0.0),
            hold: None,
            player: crate::prayer_os::Player::named("roqaadhkar"),
            until: None,
            failed: false,
        }
    }
    /// One count of dhikr `at` to take back later.
    fn counted(&mut self, at: usize) {
        if self.undo.len() == UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.undo.push(at as u8);
    }
    /// A counter press counts at `now`: not within `HOLD` of the page going on by itself.
    fn accepts(&self, now: Instant) -> bool {
        self.hold.is_none_or(|until| now >= until)
    }
    /// The counter was pressed: one count (or, on a finished reading, on to the next open one). When that count
    /// finished the reading and the page went on, presses are held off for `HOLD`. True when a count was added.
    fn count(&mut self, now: Instant) -> bool {
        if !self.accepts(now) {
            return false;
        }
        let (before, counts) = (self.page, self.counts);
        self.page.tap(&mut self.counts);
        let counted = self.counts != counts;
        if counted {
            self.counted(before.at);
        }
        if counted && self.page.at != before.at {
            self.hold = Some(now + HOLD);
        }
        self.press = Tween::rest(1.0);
        self.press.retarget(0.0, motion::POP_TIME, motion::POP);
        counted
    }
    /// Undo: the newest count is taken back and its reading shown (the one before the page went on by itself,
    /// if that is where it was), and the counter answers at once again. False when there is none.
    fn take_back(&mut self) -> bool {
        let Some(at) = self.undo.pop() else {
            return false;
        };
        self.hold = None;
        self.page.undo(&mut self.counts, usize::from(at))
    }
    /// The item changed, in the direction of the chevron (-1 previous, 1 next): its passage starts at the top and
    /// the last one's recording stops.
    fn moved(&mut self, dir: f32) {
        self.options = false;
        self.dir = dir;
        self.slide = Tween::rest(0.0);
        self.slide.retarget(1.0, motion::PAGE_TIME, motion::SLIDE);
        self.scroll = Tween::rest(0.0);
        self.stop_audio();
    }
    fn stop_audio(&mut self) {
        self.player.stop();
        (self.until, self.failed) = (None, false);
    }
    /// Scrolls the passage to `to` DIPs (already clamped), easing there.
    fn scroll_to(&mut self, to: f32) {
        self.scroll
            .retarget(to, motion::SETTLE_TIME, motion::SETTLE);
    }
    /// The recording's state for the view, with `path` the one chosen for this reading.
    fn audio(&self, path: Option<&str>, now: Instant) -> dhikr::Audio {
        match (path, self.failed, self.until) {
            (None, ..) => dhikr::Audio::None,
            (Some(_), true, _) => dhikr::Audio::Failed,
            (Some(_), false, Some(until)) if now < until => dhikr::Audio::Playing,
            _ => dhikr::Audio::Ready,
        }
    }
}

impl Practice {
    /// The counter after a click on `hit` at `now`. Clearing a count keeps it for Undo, which takes Reset's place at
    /// zero; a second click of a double click on Reset is not an Undo.
    fn click(&mut self, hit: layout::dhikr::Hit, now: Instant) -> Count {
        use layout::dhikr::Hit;
        let before = self.count;
        let after = match hit {
            Hit::List(_) => before,
            Hit::Bead => before.tap(),
            Hit::Chip(phrase) => before.pick(phrase),
            Hit::Reset => match self.undo {
                Some((count, since)) if now >= since + HOLD => count,
                Some(_) => before,
                None => before.reset(),
            },
        };
        if after.n > 0 {
            self.undo = None;
        } else if before.n > 0 {
            self.undo = Some((before, now));
        }
        self.count = after;
        after
    }
    /// The Dhikr header shows Reset, or Undo in its place.
    pub(super) fn resets(&self) -> bool {
        self.count.n > 0 || self.undo.is_some()
    }
    fn tapped(&mut self, from: Count, to: Count) {
        let (press, fill, swap, shown, old) = self.motion.get_or_insert_with(|| {
            (
                Tween::rest(0.0),
                Tween::rest(from.share()),
                Tween::rest(1.0),
                Tween::rest(from.n as f32),
                from,
            )
        });
        *press = Tween::rest(1.0);
        press.retarget(0.0, motion::POP_TIME, motion::POP);
        fill.retarget(to.share(), motion::SETTLE_TIME, motion::SETTLE);
        shown.retarget(to.n as f32, motion::SETTLE_TIME, motion::SETTLE);
        // A tap mid-fade keeps the helper on screen at the alpha it has (old = it, so no jump to opaque).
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
        let undo = self.undo.is_some();
        let Some((press, fill, swap, shown, old)) = self.motion else {
            return dhikr::View {
                undo,
                ..count.view(0.0, count.share(), count, 1.0)
            };
        };
        dhikr::View {
            undo,
            shown: shown.value(now),
            ..count.view(press.value(now), fill.value(now), old, swap.value(now))
        }
    }
    /// Something ends when the page closes: the adhkar reading page, the prayer calendar or the counter's Undo.
    pub fn open_page(&self) -> bool {
        self.reading.is_some() || self.track.log.is_some() || self.undo.is_some()
    }
    /// Ends both pages and the counter's Undo; true when there was one to end.
    pub fn end_pages(&mut self) -> bool {
        self.undo.take().is_some() | self.reading.take().is_some() | self.track.log.take().is_some()
    }
    /// A tracking mark changed on chip `index`: it pops in from nothing.
    pub(super) fn marked(&mut self, index: usize) {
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
        let other = usize::from(!read.page.evening);
        let side = dhikr::Side {
            other: if read.page.more {
                &self.reader.more.counts[other]
            } else {
                &self.adhkar.counts[other]
            },
            week: self.adhkar.week(self.today),
            confirm: read.confirm,
            options: read.options,
            undo: !read.undo.is_empty(),
            show: self.reader.show,
            scroll: read.scroll.value(now),
            audio: read.audio(self.recording(read), now),
        };
        Some(
            read.page
                .view(&read.counts, read.press.value(now), (slide, read.dir), side),
        )
    }
    /// The recording chosen for the open reading, if any.
    fn recording(&self, read: &Read) -> Option<&str> {
        read.page
            .item()
            .and_then(|item| self.reader.audio(item.seen))
    }
    /// The Dhikr page header's two lists, with today's progress.
    pub fn entry(&self, prayer: &crate::prayer_tab::View) -> dhikr::Entry {
        dhikr::Entry::of(prayer, &self.adhkar, self.today)
    }
    pub fn running(&self, now: Instant) -> bool {
        self.motion.is_some_and(|(press, fill, swap, shown, _)| {
            [press, fill, swap, shown].iter().any(|t| t.running(now))
        }) || self.mark.is_some_and(|(_, pop)| pop.running(now))
            || self.reading.as_ref().is_some_and(|read| {
                read.press.running(now) || read.slide.running(now) || read.scroll.running(now)
            })
    }
}

impl Desktop {
    /// A click on the Dhikr page: a bead tap counts, Reset clears the count (or Undo brings it back), a chip picks its
    /// phrase, a list opens.
    pub(super) fn dhikr_click(&mut self, hit: layout::dhikr::Hit) {
        if let layout::dhikr::Hit::List(evening) = hit {
            self.pages.practice.undo = None;
            return self.open_reading(evening, false);
        }
        let before = self.store.dhikr;
        let after = self.pages.practice.click(hit, Instant::now());
        if after == before {
            return;
        }
        self.store.dhikr = after;
        self.pages.practice.tapped(before, after);
        self.pending.mark(Instant::now());
        self.animate_notches();
    }

    /// Today's local day number, with the store's adhkar progress moved onto it (the day before goes to the log)
    /// and the page's copy kept in step. Written only when the stored lines change.
    pub(super) fn adhkar_today(&mut self) -> i64 {
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let (old, next) = (self.store.adhkar, self.store.adhkar.on(today));
        if old.day != today
            && (old.counts != next.counts || old.previous != next.previous || old.log != next.log)
        {
            self.pending.mark(Instant::now());
        }
        self.store.adhkar = next;
        // The expanded list's counts are a day's only: another day's read as none.
        let more = self.store.reader.more;
        if more.day != today {
            if more.line().is_some() {
                self.pending.mark(Instant::now());
            }
            self.store.reader.more = more.on(today);
        }
        let practice = &mut self.pages.practice;
        if (practice.adhkar, practice.today) != (next, today)
            || practice.reader != self.store.reader
        {
            (practice.adhkar, practice.today) = (next, today);
            practice.reader.clone_from(&self.store.reader);
            self.request_notches(Repaint::Full, |_| true);
        }
        today
    }

    /// An open reading page left from another day (past midnight, a sleep, a clock or time-zone change) opens again
    /// on today's counts, so no old count is written into today. True when it did.
    pub(super) fn sync_reading(&mut self) -> bool {
        let today = self.adhkar_today();
        let Some(read) = self.pages.practice.reading.as_ref() else {
            return false;
        };
        if read.day == today {
            return false;
        }
        let page = read.page;
        self.show_reading(page.evening, page.more, page.from_notice, today);
        true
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
        let today = self.adhkar_today();
        self.show_reading(evening, false, from_notice, today);
        if from_notice {
            self.move_notches(true);
        }
    }

    /// The reading page of a list (`more`: the expanded one) on `today`'s stored counts, at its first dhikr below
    /// its target. Any recording of the page it replaces stops with it.
    fn show_reading(&mut self, evening: bool, more: bool, from_notice: bool, today: i64) {
        let counts = if more {
            self.store.reader.more.counts[usize::from(evening)]
        } else {
            self.store.adhkar.counts[usize::from(evening)]
        };
        let page = dhikr::Reading::open_in(evening, more, &counts, from_notice);
        self.pages.practice.track.log = None;
        self.pages.practice.reading = Some(Read::new(page, counts, today));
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

    /// Which controls the open reading page shows.
    pub(super) fn reading_shown(&self) -> layout::dhikr::Shown {
        let practice = &self.pages.practice;
        practice
            .reading
            .as_ref()
            .map_or_else(Default::default, |read| layout::dhikr::Shown {
                counting: read.counts.iter().any(|&n| n > 0),
                undo: !read.undo.is_empty(),
                done: read.page.done(),
                options: read.options,
                fadl: read
                    .page
                    .item()
                    .and_then(dhikr::Item::notes)
                    .is_some_and(|notes| !notes.fadl.is_empty()),
                recording: practice.recording(read).is_some(),
            })
    }

    /// The open passage's document height and panel starts, in DIPs (`graphics::reading_extent`).
    fn reading_extent(&self) -> (f32, [Option<f32>; 3]) {
        self.pages
            .practice
            .read_view(Instant::now())
            .map_or((0.0, [None; 3]), |view| {
                crate::graphics::reading_extent(&view)
            })
    }

    /// The wheel over the open reading page scrolls its passage, never the tabs behind it.
    pub(super) fn reading_wheel(&mut self, delta: i32) {
        let (height, _) = self.reading_extent();
        if let Some(read) = self.pages.practice.reading.as_mut() {
            let to = layout::dhikr::wheel(read.scroll.target(), delta, height);
            read.scroll_to(to);
            self.animate_notches();
        }
    }

    /// A key on the open reading page: Page Down and Page Up page the passage; Down and Up step a line while the
    /// keyboard focus is on the passage (`focus`, its stop). False when the key is not the reader's.
    pub(super) fn reading_key(
        &mut self,
        notch: usize,
        key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY,
        focus: Option<Bounds>,
    ) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_NEXT, VK_PRIOR, VK_UP};
        let on_text = focus
            == Some(layout::scaled_bounds(
                layout::dhikr::TEXT,
                self.surfaces[notch].dpi,
            ));
        let step = match key {
            VK_NEXT | VK_PRIOR => Some((key == VK_NEXT, true)),
            VK_DOWN | VK_UP if on_text => Some((key == VK_DOWN, false)),
            _ => None,
        };
        let Some((forward, whole)) = step.filter(|_| self.pages.practice.reading.is_some()) else {
            return false;
        };
        let (height, _) = self.reading_extent();
        if let Some(read) = self.pages.practice.reading.as_mut() {
            let at = read.scroll.target();
            let max = layout::dhikr::max_scroll(height);
            // Page Down stops at the end (only the passage's own press reads on from the top).
            let to = match (whole, forward) {
                (true, true) if at >= max - 0.5 => at,
                (true, _) => layout::dhikr::page(at, forward, height),
                (false, _) => layout::dhikr::wheel(at, if forward { -120 } else { 120 }, height),
            };
            read.scroll_to(to);
            self.animate_notches();
        }
        true
    }

    /// The file dialog for reading record `seen` closed with `paths`: an audio file becomes its recording and plays
    /// once, so the choice is heard; anything else (or Cancel) changes nothing. A path only, kept in the local store.
    pub(super) fn choose_reading_audio(&mut self, seen: u8, paths: Vec<String>) {
        let Some(path) = paths
            .into_iter()
            .next()
            .filter(|path| prayer_tab::is_audio(std::path::Path::new(path)))
        else {
            return;
        };
        self.store.reader.set_audio(seen, Some(path));
        self.pending.mark(Instant::now());
        self.adhkar_today();
        let open = self.pages.practice.reading.as_ref();
        if open
            .and_then(|read| read.page.item())
            .is_some_and(|item| item.seen == seen)
        {
            self.play_reading_audio();
        }
        self.request_notches(Repaint::Full, |_| true);
    }

    /// Plays the open reading's recording from the start; a file that will not play marks it failed (the chip then
    /// says so, and a press chooses another).
    fn play_reading_audio(&mut self) {
        let practice = &mut self.pages.practice;
        let Some(read) = practice.reading.as_ref() else {
            return;
        };
        let Some(path) = practice.recording(read).map(str::to_owned) else {
            return;
        };
        let Some(read) = practice.reading.as_mut() else {
            return;
        };
        let now = Instant::now();
        match read.player.play(&path) {
            Some(length) => (read.until, read.failed) = (Some(now + length), false),
            None => {
                read.stop_audio();
                read.failed = true;
            }
        }
    }

    /// When the open reading's recording ends: the page repaints then, so its chip says Play again.
    pub(super) fn reading_audio_wait(&self, now: Instant) -> u32 {
        self.pages
            .practice
            .reading
            .as_ref()
            .and_then(|read| read.until)
            .filter(|&until| until > now)
            .map_or(INFINITE, |until| milliseconds_until(until, now))
    }

    /// A click on the reading page: Back, the other list, Reset (twice: the first press asks), the passage (a page
    /// on), the other collection, the panel chips, the recording's chips, a chevron, Undo or the counter. A page left
    /// from another day opens on today first and the click is not acted on. The counts are numbers in the store.
    pub(super) fn reading_click(&mut self, hit: layout::dhikr::ReadHit) {
        use layout::dhikr::ReadHit;
        if hit != ReadHit::Back && self.sync_reading() {
            return;
        }
        let (height, _) = self.reading_extent();
        let today = self.pages.practice.today;
        let seen = self.reading_shown().recording;
        let Some(read) = self.pages.practice.reading.as_mut() else {
            return;
        };
        let (before, counts) = (read.page, read.counts);
        let confirm = std::mem::take(&mut read.confirm);
        let item = before.item().map(|item| item.seen);
        match hit {
            ReadHit::Options => read.options = !read.options,
            ReadHit::Back if read.options => read.options = false,
            ReadHit::Back => {
                self.pages.practice.reading = None;
                if before.from_notice {
                    self.move_notches(false);
                }
                self.request_notches(Repaint::Full, |_| true);
                return;
            }
            ReadHit::Switch => {
                return self.show_reading(!before.evening, before.more, before.from_notice, today);
            }
            ReadHit::More => {
                return self.show_reading(before.evening, !before.more, before.from_notice, today);
            }
            ReadHit::Reset if confirm => {
                read.options = false;
                read.page.reset(&mut read.counts);
                read.undo.clear();
            }
            ReadHit::Reset => read.confirm = true,
            ReadHit::Text => {
                let to = layout::dhikr::page(read.scroll.target(), true, height);
                read.scroll_to(to);
            }
            ReadHit::English | ReadHit::Fadl | ReadHit::Source => {
                let (bit, panel) = match hit {
                    ReadHit::English => (dhikr::SHOW_EN, 0),
                    ReadHit::Fadl => (dhikr::SHOW_FADL, 1),
                    _ => (dhikr::SHOW_SOURCE, 2),
                };
                let on = self.store.reader.show & bit == 0;
                self.store.reader.show ^= bit;
                self.pending.mark(Instant::now());
                self.adhkar_today();
                // An opened panel below the view scrolls up into it; a closed one leaves no scroll past the end.
                let (height, marks) = self.reading_extent();
                let max = layout::dhikr::max_scroll(height);
                if let Some(read) = self.pages.practice.reading.as_mut() {
                    let at = read.scroll.target();
                    let to = match marks[panel].filter(|_| on) {
                        Some(top) if top > at + layout::dhikr::TEXT.3 - layout::dhikr::LINE => {
                            top - 4.0
                        }
                        _ => at,
                    };
                    read.scroll_to(to.clamp(0.0, max));
                }
            }
            ReadHit::AudioRemove => {
                read.stop_audio();
                if let Some(item) = item {
                    self.store.reader.set_audio(item, None);
                    self.pending.mark(Instant::now());
                    self.adhkar_today();
                }
            }
            ReadHit::Audio => {
                let playing = read.until.is_some_and(|until| Instant::now() < until);
                let failed = read.failed;
                if playing {
                    read.stop_audio();
                } else if seen && !failed {
                    self.play_reading_audio();
                } else if let Some(item) = item
                    && !self.file_picker.busy()
                {
                    // Not busy, so this opens a new dialog and returns no earlier result.
                    read.stop_audio();
                    let _ = self.file_picker.start_with(true);
                    self.file_picker.for_reading = Some(item);
                }
            }
            ReadHit::Count => {
                read.count(Instant::now());
            }
            ReadHit::Prev | ReadHit::Next => {
                read.page.step(hit == ReadHit::Next, &read.counts);
            }
            ReadHit::Undo => {
                read.take_back();
            }
        }
        let Some(read) = self.pages.practice.reading.as_mut() else {
            return;
        };
        if read.page != before {
            read.moved(if hit == ReadHit::Prev || read.page.at < before.at {
                -1.0
            } else {
                1.0
            });
        }
        if read.counts != counts {
            let which = usize::from(before.evening);
            if before.more {
                self.store.reader.more.counts[which] = read.counts;
            } else {
                self.store.adhkar.counts[which] = read.counts;
            }
            self.pending.mark(Instant::now());
            self.adhkar_today();
            // A list finished now needs no reminder still waiting for it.
            self.drop_stale_adhkar();
        }
        self.request_notches(Repaint::Full, |_| true);
        self.animate_notches();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dhikr_roll_and_mark_pop_rest_first_then_run_to_their_targets() {
        let mut practice = Practice::default();
        let (start, later) = (Instant::now(), Instant::now() + Duration::from_secs(2));
        practice.count = Count { phrase: 0, n: 5 };
        // First show: nothing plays, no chip pops.
        let view = practice.view(start);
        assert_eq!((view.swap, view.press), (1.0, 0.0));
        assert!(view.shown == 5.0 && !practice.running(start));
        assert_eq!(practice.mark(start), (usize::MAX, 1.0));
        // A tap: the count rolls from the old one, then rests on the new one.
        let (from, to) = (Count { phrase: 0, n: 5 }, Count { phrase: 0, n: 6 });
        practice.count = to;
        practice.tapped(from, to);
        let (view, rest) = (practice.view(Instant::now()), practice.view(later));
        assert!(view.swap < 0.5 && (5.0..5.5).contains(&view.shown));
        assert!(practice.running(Instant::now()) && !practice.running(later));
        assert_eq!((rest.swap, rest.press, rest.shown), (1.0, 0.0, 6.0));
        // A second tap mid-roll goes on from the figure on screen, with no jump. Reset rolls back to zero.
        let mut practice = Practice::default();
        let (a, b) = (Count { phrase: 0, n: 6 }, Count { phrase: 0, n: 7 });
        practice.count = a;
        practice.tapped(Count { phrase: 0, n: 5 }, a);
        let shown = practice.view(Instant::now()).shown;
        practice.count = b;
        practice.tapped(a, b);
        let view = practice.view(Instant::now());
        assert!((shown..shown + 0.5).contains(&view.shown));
        assert_eq!(practice.view(later).shown, 7.0);
        practice.count = b.reset();
        practice.tapped(b, b.reset());
        assert_eq!(practice.view(later).shown, 0.0);
        // A tracking mark pops on its own chip only, then rests at 1.
        practice.marked(2);
        let (chip, pop) = practice.mark(Instant::now());
        assert!(chip == 2 && pop < 0.5 && practice.running(Instant::now()));
        assert_eq!(practice.mark(later), (2, 1.0));
        assert!(!practice.running(later));
    }

    #[test]
    fn a_cleared_count_comes_back_once_until_the_next_count_or_the_page_closes() {
        use layout::dhikr::Hit;
        let (now, reached) = (Instant::now(), Count { phrase: 0, n: 32 });
        let counting = || Practice {
            count: reached,
            ..Default::default()
        };
        let mut p = counting();
        assert_eq!(p.click(Hit::Chip(0), now), reached, "the chosen phrase");
        assert!(!p.view(now).undo);
        // Reset, then the second click of a double click, then a real Undo.
        assert_eq!(p.click(Hit::Reset, now).n, 0);
        assert!(p.view(now).undo && p.resets());
        assert_eq!(p.click(Hit::Reset, now + Duration::from_millis(120)).n, 0);
        assert_eq!(p.click(Hit::Reset, now + HOLD), reached);
        assert!(!p.view(now).undo, "one Undo");
        // Another phrase, and one more before counting: the count reached is still the one that comes back.
        p.click(Hit::Chip(1), now);
        p.click(Hit::Chip(2), now);
        assert_eq!(p.click(Hit::Reset, now + HOLD), reached);
        // The next count, and the page closing, end it.
        p.click(Hit::Chip(1), now);
        p.click(Hit::Bead, now);
        assert!(!p.view(now).undo && p.count == Count { phrase: 1, n: 1 });
        let mut p = counting();
        p.click(Hit::Reset, now);
        assert!(p.open_page(), "the host ends it once every notch closed");
        assert!(p.end_pages(), "the page is drawn again without Undo");
        assert!(!p.view(now).undo && !p.resets());
        // Nothing was counted: nothing to undo.
        p.click(Hit::Chip(3), now);
        assert!(!p.resets());
    }

    fn reader() -> Read {
        let counts = [0; 13];
        Read::new(dhikr::Reading::open(false, &counts, false), counts, 20_000)
    }

    #[test]
    fn a_press_right_after_the_page_goes_on_is_not_a_count_of_the_next_reading() {
        let mut read = reader();
        let now = Instant::now();
        // Ayat al-Kursi's one count finishes it and the page goes on to the Ikhlas.
        assert!(read.count(now));
        assert_eq!((read.page.at, read.counts[0], read.counts[1]), (1, 1, 0));
        // The same press repeated (a double click) does not count the Ikhlas.
        assert!(!read.count(now + Duration::from_millis(120)));
        assert_eq!(read.counts[1], 0);
        // Once the hold has passed, presses count, and within one reading they are never held.
        assert!(read.count(now + HOLD));
        assert!(read.count(now + HOLD + Duration::from_millis(5)));
        assert_eq!((read.page.at, read.counts[1]), (1, 2));
        assert_eq!(read.undo, [0, 1, 1]);
    }

    #[test]
    fn undo_across_the_page_going_on_returns_to_the_reading_and_counts_at_once() {
        let mut read = reader();
        let now = Instant::now();
        for i in 0..4 {
            read.count(now + HOLD * i);
        }
        // Ikhlas done (3): the page went on to the Falaq and holds presses.
        assert_eq!((read.page.at, read.counts[1]), (2, 3));
        assert!(!read.accepts(now + HOLD * 3 + Duration::from_millis(1)));
        // Undo takes the Ikhlas's third count back and shows it; the counter answers at once.
        assert!(read.take_back());
        assert_eq!((read.page.at, read.counts[1]), (1, 2));
        assert!(read.accepts(now + HOLD * 3 + Duration::from_millis(1)));
        assert!(read.take_back() && read.take_back() && read.take_back());
        assert_eq!((read.page.at, read.counts), (0, [0; 13]));
        assert!(!read.take_back(), "nothing left");
    }

    #[test]
    fn a_recording_plays_stops_on_a_move_and_says_when_it_will_not_play() {
        let mut read = reader();
        let now = Instant::now();
        assert_eq!(read.audio(None, now), dhikr::Audio::None);
        assert_eq!(read.audio(Some("a.mp3"), now), dhikr::Audio::Ready);
        read.until = Some(now + Duration::from_secs(30));
        assert_eq!(read.audio(Some("a.mp3"), now), dhikr::Audio::Playing);
        assert_eq!(
            read.audio(Some("a.mp3"), now + Duration::from_secs(31)),
            dhikr::Audio::Ready,
            "ended"
        );
        read.scroll_to(120.0);
        read.options = true;
        read.moved(1.0);
        assert!(!read.options);
        assert_eq!(
            (read.until, read.failed, read.scroll.target()),
            (None, false, 0.0)
        );
        // A file that is not there does not play: the reader shows it as failed instead.
        assert!(read.player.play(r"C:\no\such\recitation.mp3").is_none());
        read.failed = true;
        assert_eq!(read.audio(Some("a.mp3"), now), dhikr::Audio::Failed);
    }
}
