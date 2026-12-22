//! Dhikr controls in DIPs from the body's corner, shared by painting, pointer hits and keyboard focus.
use super::{PAD, on_slot, scaled_bounds};

pub const BEAD: (f32, f32, f32, f32) = (126.0, 33.0, 214.0, 34.0);
pub const RESET: (f32, f32, f32, f32) = (76.0, 11.0, 50.0, 18.0);
/// The two reading lists in the header, always there: Morning, then Evening.
pub const MORNING: (f32, f32, f32, f32) = (132.0, 11.0, 104.0, 18.0);
pub const EVENING: (f32, f32, f32, f32) = (240.0, 11.0, 104.0, 18.0);
/// The reading page: one fixed, tall page whatever the passage (it never jumps between readings). The header's back
/// disc, title, other list and Reset; the passage pane, where the Arabic and its panels scroll instead of shrinking;
/// a footer that switches between counting and reading options.
pub const READ_HEIGHT: u16 = 320;
pub const BACK: Rect = (12.0, 7.0, 24.0, 24.0);
pub const SWITCH: Rect = (166.0, 8.0, 118.0, 18.0);
pub const READ_RESET: Rect = (290.0, 8.0, 54.0, 18.0);
pub const TEXT: Rect = (8.0, 44.0, 344.0, 192.0);
/// The passage's text column inside the pane, from its left edge: room for the scroll bar on the left.
pub const COLUMN: (f32, f32) = (14.0, 316.0);
pub const OPTIONS: Rect = (16.0, 240.0, 88.0, 26.0);
pub const POSITION: Rect = (112.0, 240.0, 136.0, 26.0);
pub const UNDO: Rect = (256.0, 240.0, 88.0, 26.0);
pub const AUDIO: Rect = (112.0, 240.0, 136.0, 26.0);
pub const AUDIO_REMOVE: Rect = (256.0, 240.0, 88.0, 26.0);
pub const ENGLISH: Rect = (16.0, 272.0, 104.0, 36.0);
pub const FADL: Rect = (128.0, 272.0, 104.0, 36.0);
pub const SOURCE: Rect = (240.0, 272.0, 104.0, 36.0);
/// Split the full row between translation and source when the reading has no virtue note.
pub fn panel_slots(fadl: bool) -> [Rect; 3] {
    if fadl {
        [ENGLISH, FADL, SOURCE]
    } else {
        [
            (16.0, 272.0, 160.0, 36.0),
            FADL,
            (184.0, 272.0, 160.0, 36.0),
        ]
    }
}
pub const PREV: Rect = (40.0, 270.0, 40.0, 40.0);
pub const COUNT: Rect = (96.0, 270.0, 168.0, 40.0);
pub const NEXT: Rect = (280.0, 270.0, 40.0, 40.0);
/// On the Done card, in the pane: the other collection (the expanded one, or back to the daily one).
pub const MORE: Rect = (96.0, 186.0, 168.0, 28.0);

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

/// Six-DIP gaps, with more room for the longer phrases.
pub fn chip(index: usize) -> (f32, f32, f32, f32) {
    let (x, width) = [(PAD, 81.0), (103.0, 88.0), (197.0, 81.0), (284.0, 60.0)][index];
    (x, 77.0, width, 38.0)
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
            let window = scaled(440.0, dpi);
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
                let b = scaled_bounds(chip(i), dpi);
                assert!(b.x >= scaled(PAD, dpi) && b.x + b.width <= scaled(344.0, dpi) + 1);
                assert!((b.y + b.height - scaled(115.0, dpi)).abs() <= 1);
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
        }
        // The counter is the largest control after the pane: easy to hit, 32 DIPs tall.
        assert!(COUNT.2 >= 96.0 && COUNT.3 >= 32.0);
        assert!(POSITION.0 + POSITION.2 + 4.0 <= UNDO.0);
        assert!((NEXT.0 + NEXT.2 - (360.0 - PREV.0)).abs() < 0.01);
        assert!((AUDIO_REMOVE.0 + AUDIO_REMOVE.2 - (360.0 - PAD)).abs() < 0.01);
        assert!(
            MORE.1 + MORE.3 + 4.0 <= TEXT.1 + TEXT.3,
            "the Done card's button sits in the pane"
        );
        assert!(
            f32::from(READ_HEIGHT) + 56.0 + 44.0 <= super::super::NOTCH_WINDOW.1 as f32,
            "page plus a notice row and shadow room fits the window"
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
        for link in [MORNING, EVENING] {
            assert!(RESET.0 + RESET.2 + 4.0 <= link.0);
            assert!(link.1 + link.3 + 4.0 <= by);
            assert!(link.0 + link.2 <= 360.0 - PAD + 0.01);
        }
        assert!(MORNING.0 + MORNING.2 + 4.0 <= EVENING.0);
    }
}
