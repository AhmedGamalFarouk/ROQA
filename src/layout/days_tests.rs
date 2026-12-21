//! Shared page controls and hit targets.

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
fn idle_timer_hits_each_preset_and_mode_but_leaves_the_gaps_clear() {
    for dpi in [96, 120, 144, 192] {
        let width = scaled(440.0, dpi);
        let left = notch_body(width, dpi, notch_shape(1.0, false)).left;
        let point = |x, y| (left + scaled(x, dpi), scaled(y, dpi));
        let hit = |p| page_button_at(width, dpi, 1.0, false, (5, false), p);
        for i in 0..4 {
            let x = 20.0 + 82.0 * i as f32;
            assert_eq!(hit(point(x + 1.0, 42.0)), Some(i));
            assert_eq!(hit(point(x + 73.0, 72.0)), Some(i));
            assert_eq!(hit(point(x + 78.0, 57.0)), None);
        }
        assert_eq!(hit(point(40.0, 98.0)), Some(4));
        assert_eq!(hit(point(40.0, 79.0)), None);
        let modes = [
            (145.0, true, false),
            (223.0, false, false),
            (250.0, false, true),
        ];
        for (x, remind, watch) in modes {
            let p = point(x, 98.0);
            assert_eq!(hit(p), None);
            assert_eq!(remind_button_at(width, dpi, 1.0, false, p), remind);
            assert_eq!(watch_button_at(width, dpi, 1.0, false, p), watch);
        }
    }
}

#[test]
fn every_page_control_sits_inside_the_band_and_the_margins() {
    // `cook/design/notch-spacing.md`: content from `BODY_Y` to `BODY_END`, 16 in from each side.
    for dpi in [96, 144, 192] {
        let dips = |(x, y, w, h): (f32, f32, f32, f32)| scaled_bounds((x, y, w, h), dpi);
        // Prayer and Dhikr have their own taller rows, checked in layout/dhikr.rs.
        let mut all = Vec::new();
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

#[test]
fn adjacent_tabs_share_a_boundary_even_at_fractional_scale() {
    for dpi in [96, 110, 120, 144, 168, 192] {
        let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
        let mut rail = Rail {
            count: 7,
            active: 3,
            expansion: [0.0; 7],
        };
        for amount in [0.0, 0.42, 1.0] {
            rail.expansion[3] = amount;
            let row = rail_bounds(width, dpi, 1.0, false, rail).unwrap();
            let first = rail_item(row, dpi, rail, 0);
            let last = rail_item(row, dpi, rail, 6);
            for x in first.x..last.x + last.width {
                assert!(
                    rail_tab_at(width, dpi, 1.0, false, rail, (x, row.y + row.height / 2))
                        .is_some()
                );
            }
        }
    }
}

#[test]
fn tab_hover_does_not_resize_the_panel_or_expose_a_seam() {
    for dpi in [96, 120, 144, 192, 240] {
        let window = scaled_bounds((0., 0., 440., 288.), dpi);
        let mut rail = Rail {
            count: 7,
            active: 0,
            expansion: [0.; 7],
        };
        let panel = notch_rows(window, dpi, 1., false, Some(rail));
        let y = notch_body(window.width, dpi, NOTCH_EXPANDED).height;
        let join = panel[y as usize];
        assert!(
            (panel[y as usize - 1].width - join.width).abs() <= 2,
            "ledge at {dpi} DPI"
        );
        for i in 0..7 {
            rail.expansion.fill(0.);
            rail.expansion[i] = 1.;
            assert!(
                panel == notch_rows(window, dpi, 1., false, Some(rail)),
                "tab {i} resized the window region at {dpi} DPI"
            );
        }
    }
}
