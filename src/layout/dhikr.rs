//! Dhikr controls in DIPs from the body's corner, shared by painting, pointer hits and keyboard focus.
use super::{PAD, ROW_H, ROW_Y, THIRD_Y, on_slot, scaled_bounds};

pub const BEAD: Rect = (120.0, 52.0, 192.0, 40.0);
pub const RESET: Rect = (320.0, 52.0, 56.0, 40.0);
/// The two reading lists on the third row, always there: Morning, then Evening.
pub const MORNING: Rect = (PAD, THIRD_Y, 172.0, ROW_H);
pub const EVENING: Rect = (204.0, THIRD_Y, 172.0, ROW_H);
/// The reading page: one fixed, tall page whatever the passage (it never jumps between readings). Under the tab row,
/// the back disc, title, other list and Reset; the passage pane, where the Arabic and its panels scroll instead of
/// shrinking; a footer that switches between counting and reading options.
pub const READ_HEIGHT: u16 = 376;
pub const BACK: Rect = (PAD, 52.0, 24.0, 24.0);
pub const SWITCH: Rect = (192.0, 52.0, 118.0, 24.0);
pub const READ_RESET: Rect = (318.0, 52.0, 58.0, 24.0);
pub const TEXT: Rect = (14.0, 84.0, 372.0, 190.0);
/// The passage's text column inside the pane, from its left edge: room for the scroll bar on the left.
pub const COLUMN: (f32, f32) = (16.0, 340.0);
pub const OPTIONS: Rect = (PAD, 282.0, 92.0, 26.0);
pub const POSITION: Rect = (124.0, 282.0, 152.0, 26.0);
pub const UNDO: Rect = (284.0, 282.0, 92.0, 26.0);
pub const AUDIO: Rect = POSITION;
pub const AUDIO_REMOVE: Rect = UNDO;
pub const ENGLISH: Rect = (PAD, 316.0, 112.0, ROW_H);
pub const FADL: Rect = (144.0, 316.0, 112.0, ROW_H);
pub const SOURCE: Rect = (264.0, 316.0, 112.0, ROW_H);
/// Split the full row between translation and source when the reading has no virtue note.
pub fn panel_slots(fadl: bool) -> [Rect; 3] {
    if fadl {
        [ENGLISH, FADL, SOURCE]
    } else {
        [
            (PAD, 316.0, 172.0, ROW_H),
            FADL,
            (204.0, 316.0, 172.0, ROW_H),
        ]
    }
}
pub const PREV: Rect = (PAD, 316.0, 64.0, ROW_H);
pub const COUNT: Rect = (96.0, 316.0, 208.0, ROW_H);
pub const NEXT: Rect = (312.0, 316.0, 64.0, ROW_H);
/// On the Done card, in the pane: the other collection (the expanded one, or back to the daily one).
pub const MORE: Rect = (116.0, 226.0, 168.0, 28.0);

/// One wheel notch scrolls one line of the passage; a page is most of the pane, a line kept for context.
pub const LINE: f32 = 38.0;
pub fn max_scroll(document: f32) -> f32 {
    (document - TEXT.3).max(0.0)
}
/// The scroll after a wheel `delta` (120 a notch, smaller from a precision touchpad).
pub fn wheel(scroll: f32, delta: i32, document: f32) -> f32 {
    (scroll - delta as f32 / 120.0 * LINE).clamp(0.0, max_scroll(document))
}
/// The scroll after a page on (`true`) or back; on from the end starts at the top again, so Enter can read on.
pub fn page(scroll: f32, forward: bool, document: f32) -> f32 {
    let max = max_scroll(document);
    let step = TEXT.3 - LINE;
    match forward {
        true if scroll >= max - 0.5 => 0.0,
        true => (scroll + step).min(max),
        false => (scroll - step).max(0.0),
    }
}

type Rect = (f32, f32, f32, f32);

/// The four phrases across the press row.
pub fn chip(index: usize) -> Rect {
    (PAD + 90.0 * index as f32, ROW_Y, 82.0, ROW_H)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Bead,
    /// Reset, or Undo in its place.
    Reset,
    Chip(usize),
    /// A reading list: `false` morning, `true` evening.
    List(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadHit {
    Back,
    Switch,
    Reset,
    /// The passage pane: a page on (Enter on it too).
    Text,
    More,
    Options,
    AudioRemove,
    English,
    Fadl,
    Source,
    Audio,
    Prev,
    Undo,
    Count,
    Next,
}

/// Which of the reading page's controls show: Reset while counting, Undo while there is one, the Done card's way
/// on instead of the passage, its row and the counter, the virtue chip for a reading with a virtue, and the
/// recording's remove chip while one is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub counting: bool,
    pub undo: bool,
    pub done: bool,
    pub fadl: bool,
    pub recording: bool,
    pub options: bool,
}

/// What a window point is on (2 DIPs of slack; Reset, or Undo in its place, only while `counting`); none closed.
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
    if let Some(evening) = [false, true]
        .into_iter()
        .find(|&evening| on(if evening { EVENING } else { MORNING }))
    {
        return Some(Hit::List(evening));
    }
    if on(BEAD) {
        return Some(Hit::Bead);
    }
    (0..4).find(|&i| on(chip(i))).map(Hit::Chip)
}

/// The reading page's controls in reading order (keyboard stops too), each only while `shown` says it shows.
pub fn read_targets(shown: Shown) -> Vec<(Rect, ReadHit)> {
    let item = !shown.done;
    let options = item && shown.options;
    let [english, fadl, source] = panel_slots(shown.fadl);
    [
        (BACK, ReadHit::Back, true),
        (SWITCH, ReadHit::Switch, true),
        (READ_RESET, ReadHit::Reset, shown.counting),
        (TEXT, ReadHit::Text, item),
        (MORE, ReadHit::More, shown.done),
        (OPTIONS, ReadHit::Options, item),
        (AUDIO, ReadHit::Audio, options),
        (
            AUDIO_REMOVE,
            ReadHit::AudioRemove,
            options && shown.recording,
        ),
        (english, ReadHit::English, options),
        (fadl, ReadHit::Fadl, options && shown.fadl),
        (source, ReadHit::Source, options),
        (UNDO, ReadHit::Undo, !options && shown.undo),
        (PREV, ReadHit::Prev, !options),
        (COUNT, ReadHit::Count, item && !options),
        (NEXT, ReadHit::Next, !options),
    ]
    .into_iter()
    .filter(|&(_, _, live)| live)
    .map(|(slot, hit, _)| (slot, hit))
    .collect()
}

/// What a window point is on of the reading page (2 DIPs of slack, shown controls only); none closed.
pub fn read_hit_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
    shown: Shown,
) -> Option<ReadHit> {
    let on = |(x, y, w, h): (f32, f32, f32, f32)| {
        let slot = scaled_bounds((x - 2.0, y - 2.0, w + 4.0, h + 4.0), dpi);
        on_slot(slot, window, dpi, progress, media, at.0, at.1)
    };
    read_targets(shown)
        .into_iter()
        .find(|&(slot, _)| on(slot))
        .map(|(_, hit)| hit)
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
            let window = scaled(480.0, dpi);
            let left = notch_body(window, dpi, notch_shape(1.0, false)).left;
            let hit = |slot, state| {
                let b = scaled_bounds(slot, dpi);
                let at = (left + b.x + b.width / 2, b.y + b.height / 2);
                hit_at(window, dpi, 1.0, false, at, state)
            };
            for (evening, link) in [(false, MORNING), (true, EVENING)] {
                assert_eq!(hit(link, true), Some(Hit::List(evening)));
                assert_eq!(hit(link, false), Some(Hit::List(evening)), "always there");
            }
            assert_eq!(hit(RESET, true), Some(Hit::Reset));
            assert_eq!(hit(BEAD, true), Some(Hit::Bead));
            assert_eq!(hit(RESET, false), None);
            for i in 0..4 {
                assert_eq!(hit(chip(i), false), Some(Hit::Chip(i)));
            }
            // The reading page: every shown control answers its own middle; hidden ones do not.
            let read = |slot, shown| {
                let b = scaled_bounds(slot, dpi);
                let at = (left + b.x + b.width / 2, b.y + b.height / 2);
                read_hit_at(window, dpi, 1.0, false, at, shown)
            };
            let all = Shown {
                counting: true,
                undo: true,
                done: false,
                fadl: true,
                recording: true,
                options: false,
            };
            for shown in [
                Shown {
                    options: true,
                    ..Shown::default()
                },
                all,
                Shown {
                    options: true,
                    ..all
                },
                Shown::default(),
                Shown { done: true, ..all },
            ] {
                for (slot, want) in read_targets(shown) {
                    assert_eq!(read(slot, shown), Some(want), "{want:?} at {dpi}");
                }
            }
            // The same area must never count a tap while choosing a panel.
            assert_eq!(read(COUNT, all), Some(ReadHit::Count));
            assert_eq!(
                read(
                    COUNT,
                    Shown {
                        options: true,
                        ..all
                    }
                ),
                Some(ReadHit::Fadl)
            );
            let none = Shown::default();
            for slot in [READ_RESET, UNDO, AUDIO_REMOVE] {
                assert_eq!(read(slot, none), None, "{slot:?} hidden");
            }
            let done = Shown { done: true, ..all };
            for slot in [COUNT, OPTIONS, AUDIO] {
                assert_eq!(
                    read(slot, done),
                    None,
                    "no counter or panels on the Done card"
                );
            }
            assert_eq!(read(MORE, done), Some(ReadHit::More));
            assert_eq!(
                read(MORE, all),
                Some(ReadHit::Text),
                "the pane, not a hidden button"
            );
        }
    }

    #[test]
    fn fasting_target_and_prayer_rows_stay_separate_at_each_scale() {
        for dpi in [96, 120, 144, 192, 240] {
            let window = scaled(480.0, dpi);
            let left = notch_body(window, dpi, notch_shape(1.0, false)).left;
            let tick = fast_tick(dpi);
            let at = (left + tick.x + tick.width / 2, tick.y + tick.height / 2);
            assert!(fast_tick_at(window, dpi, 1.0, false, at));
            assert_eq!(prayer_chip_at(window, dpi, 1.0, false, at), None);
            for i in 0..5 {
                let b = prayer_chip(i, dpi);
                assert_eq!(b.width, scaled(64.0, dpi));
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
        let all = Shown {
            counting: true,
            undo: true,
            done: false,
            fadl: true,
            recording: true,
            options: false,
        };
        for shown in [
            Shown {
                options: true,
                ..Shown::default()
            },
            all,
            Shown {
                options: true,
                ..all
            },
            Shown { done: true, ..all },
        ] {
            let parts: Vec<_> = read_targets(shown)
                .into_iter()
                .map(|(slot, _)| slot)
                .collect();
            for (i, a) in parts.iter().enumerate() {
                assert!(
                    a.0 >= 0.0 && a.0 + a.2 <= 400.0,
                    "{a:?} inside the 400 wide panel"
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
        }
        // The counter is the largest control after the pane: easy to hit, 32 DIPs tall.
        assert!(COUNT.2 >= 96.0 && COUNT.3 >= 32.0);
        assert!(POSITION.0 + POSITION.2 + 4.0 <= UNDO.0);
        assert!((NEXT.0 + NEXT.2 - (400.0 - PREV.0)).abs() < 0.01);
        assert!((AUDIO_REMOVE.0 + AUDIO_REMOVE.2 - (400.0 - PAD)).abs() < 0.01);
        assert!(
            MORE.1 + MORE.3 + 4.0 <= TEXT.1 + TEXT.3,
            "the Done card's button sits in the pane"
        );
    }

    #[test]
    fn a_long_passage_scrolls_to_its_end_and_a_short_one_does_not_scroll() {
        let short = TEXT.3 - 10.0;
        assert_eq!(max_scroll(short), 0.0);
        assert_eq!(wheel(0.0, -120, short), 0.0);
        assert_eq!(page(0.0, true, short), 0.0);
        let long = TEXT.3 * 3.0 + 7.0;
        let end = max_scroll(long);
        assert_eq!(end, TEXT.3 * 2.0 + 7.0);
        // Wheel down a notch is one line; up from the top and down past the end stay put.
        assert_eq!(wheel(0.0, -120, long), LINE);
        assert_eq!(wheel(0.0, 120, long), 0.0);
        assert_eq!(wheel(end, -120, long), end);
        assert!(
            (wheel(0.0, -30, long) - LINE / 4.0).abs() < 0.01,
            "a touchpad's small step"
        );
        // Paging reaches every line: from the top to the end in steps that overlap by a line, then the top again.
        let mut at = 0.0;
        let mut pages = 0;
        while at < end {
            let next = page(at, true, long);
            assert!(next > at && next - at <= TEXT.3 - LINE + 0.01);
            at = next;
            pages += 1;
        }
        assert_eq!((at, pages), (end, 3));
        assert_eq!(
            page(end, true, long),
            0.0,
            "on from the end reads from the top"
        );
        assert_eq!(page(LINE, false, long), 0.0);
    }
}
