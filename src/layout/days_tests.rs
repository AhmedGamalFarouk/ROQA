//! The Weather page's hours/days disc (`days_button`): its slot and its target.

use super::*;

#[test]
fn the_days_disc_takes_the_header_corner_and_its_target_clears_the_header() {
    for dpi in [96, 120, 144, 192] {
        let (days, title) = (days_button(dpi), page_title(dpi));
        assert_eq!(days, scaled_bounds((320.0, 7.0, 24.0, 24.0), dpi), "{dpi}");
        let eyes = scaled(NOTCH_EXPANDED.width / 2.0 + HEAD_EYES.0 / 2.0, dpi);
        let slack = scaled(2.0, dpi);
        let (left, right) = (days.x - slack, days.x + days.width + slack);
        // The target stays inside the right margin plus its slack, and starts after the eyes and the title.
        assert!(
            right <= scaled(NOTCH_EXPANDED.width - PAD, dpi) + slack,
            "{dpi}"
        );
        assert!(left >= eyes.max(title.x + title.width), "{dpi}");
        let window = scaled(440.0, dpi);
        let body = notch_body(window, dpi, notch_shape(1.0, false)).left;
        let at = |x: i32, progress: f32| {
            days_button_at(
                window,
                dpi,
                progress,
                false,
                (body + x, days.y + days.height / 2),
            )
        };
        assert!(at(days.x - 1, 1.0) && at(days.x + days.width / 2, 1.0));
        assert!(!at(right + 1, 1.0), "off the slack");
        assert!(!at(days.x + 4, 0.5), "closed");
    }
}

#[test]
fn every_page_control_sits_inside_the_band_and_the_margins() {
    // `cook/design/notch-spacing.md`: content from `BODY_Y` to `BODY_END`, 16 in from each side.
    for dpi in [96, 144, 192] {
        let dips = |(x, y, w, h): (f32, f32, f32, f32)| scaled_bounds((x, y, w, h), dpi);
        let mut all: Vec<Bounds> = (0..5).map(|i| prayer_chip(i, dpi)).collect();
        all.extend((0..4).map(|i| dips(dhikr::chip(i))));
        all.push(dips(dhikr::BEAD));
        all.extend((0..5).map(|i| page_button(i, 0, dpi)));
        all.extend((0..2).map(|i| page_button(i, 2, dpi)));
        all.extend([remind_button(dpi), watch_button(dpi), shelf_zone(dpi)]);
        all.extend((0..crate::shelf::VISIBLE).map(|i| shelf_slot(false, i, dpi)));
        all.extend(TODAY_TILES.into_iter().chain([TODAY_PLUS]).map(dips));
        all.push(dips(footer(false)));
        for b in all {
            assert!(
                b.y >= scaled(BODY_Y, dpi),
                "{dpi}: {b:?} starts in the band"
            );
            assert!(
                b.y + b.height <= scaled(BODY_END, dpi),
                "{dpi}: {b:?} ends by BODY_END"
            );
            assert!(
                b.x >= scaled(PAD, dpi),
                "{dpi}: {b:?} inside the left margin"
            );
            assert!(
                b.x + b.width <= scaled(NOTCH_EXPANDED.width - PAD, dpi) + 1,
                "{dpi}: {b:?} inside the right margin"
            );
        }
    }
}

/// The Copied header (not the Weather page, but the same header row): Files | Copied, Clear, Pause never overlap.
#[test]
fn the_copied_header_switch_clear_and_pause_never_overlap() {
    for dpi in [96, 120, 144, 192] {
        let switch = shelf_switch(dpi, 1);
        let (clear, pause) = (copied_button(dpi, false), copied_button(dpi, true));
        assert!(switch.x + switch.width < clear.x, "{dpi}");
        assert!(clear.x + clear.width < pause.x, "{dpi}");
        assert!(
            pause.x + pause.width <= scaled(NOTCH_EXPANDED.width - PAD, dpi),
            "{dpi}"
        );
    }
}
