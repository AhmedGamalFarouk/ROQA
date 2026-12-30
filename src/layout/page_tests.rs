//! Every page of the open notch against the one grid: the same edges, nothing overlapping, every target its own.

use super::{tests::hit, *};

/// Every page's controls and drawn slots, by name, with the page's height.
fn pages(dpi: u32) -> Vec<(&'static str, u16, Vec<Bounds>)> {
    let dips = |rect| scaled_bounds(rect, dpi);
    let days = [days_switch(dpi, 0), days_switch(dpi, 1)];
    let hours = dips((PAD, ROW_Y, CONTENT, ROW_H));
    // Now's buttons lie on their chip or row, so only what they lie on is held apart here.
    let now = |on: now::On| {
        let under = |&(_, part): &_| !matches!(part, now::Part::Add | now::Part::Press(..));
        let parts = now::parts(on).into_iter().filter(under);
        parts.map(|(rect, _)| dips(rect)).collect::<Vec<_>>()
    };
    let all = now::On {
        weather: true,
        prayer: true,
        rows: [true; 3],
    };
    let media = |players: usize| {
        let row = media_controls(dpi, false)
            .into_iter()
            .chain([
                dips(MEDIA_COVER),
                volume_bar(dpi, true, false),
                output_button(dpi),
                dips(MEDIA_PROGRESS),
                dips(MEDIA_TIMES[0]),
                dips(MEDIA_TIMES[1]),
                mode_chip(dpi, 0),
                mode_chip(dpi, 1),
            ])
            .chain(
                (0..players)
                    .filter(|_| players >= 2)
                    .map(|index| player_chip(dpi, players, index)),
            );
        row.collect::<Vec<_>>()
    };
    let silent = vec![
        dips(MEDIA_COVER),
        media_controls(dpi, true)[crate::audio::MUTE],
        volume_bar(dpi, true, true),
        output_button(dpi),
    ];
    let idle: Vec<_> = (0..5)
        .map(|index| page_button(index, 0, dpi))
        .chain([remind_button(dpi), watch_button(dpi)])
        .collect();
    let reminders = idle
        .iter()
        .copied()
        .chain((0..REMIND_ROWS).map(|index| remind_row(index, dpi)))
        .collect();
    let running = |count| (0..count).map(|i| page_button(i, count, dpi)).collect();
    let prayer: Vec<_> = (0..5).map(|index| prayer_chip(index, dpi)).collect();
    let fasting = prayer.iter().copied().chain([fast_tick(dpi)]).collect();
    let mut dhikr: Vec<_> = [dhikr::BEAD, dhikr::RESET, dhikr::MORNING, dhikr::EVENING]
        .map(dips)
        .into();
    dhikr.extend((0..4).map(|index| dips(dhikr::chip(index))));
    vec![
        ("now", 164, now(now::On::default())),
        ("now, everything on", now::height(all), now(all)),
        ("media", 164, media(1)),
        ("media, nothing playing", 164, silent),
        ("media, two players", THREE_ROWS, media(2)),
        ("media, three players", THREE_ROWS, media(3)),
        ("weather", 164, [days[0], days[1], hours].into()),
        ("prayer", 164, prayer),
        ("prayer, Ramadan", THREE_ROWS, fasting),
        ("timer", 164, idle),
        ("reminders", reminders_height(REMIND_ROWS), reminders),
        ("timer, two controls", 164, running(2)),
        ("timer, three controls", 164, running(3)),
        ("dhikr", THREE_ROWS, dhikr),
        ("a message", 164, vec![recovery_button(dpi)]),
        (
            "no city",
            164,
            (0..2).map(|i| page_button(i, 2, dpi)).collect(),
        ),
    ]
}

#[test]
fn every_page_keeps_the_same_edges_and_nothing_overlaps() {
    for dpi in [96, 120, 144, 168, 192, 240] {
        for (page, height, slots) in pages(dpi) {
            for (index, slot) in slots.iter().enumerate() {
                assert!(slot.x >= scaled(PAD, dpi), "{page} {dpi}: {slot:?}");
                let right = scaled(NOTCH_EXPANDED.width - PAD, dpi) + 1;
                assert!(slot.x + slot.width <= right, "{page} {dpi}: {slot:?}");
                assert!(
                    slot.y >= scaled(BODY_Y - 1.0, dpi),
                    "{page} {dpi}: {slot:?}"
                );
                let bottom = scaled(f32::from(height) - PAD, dpi) + 1;
                assert!(slot.y + slot.height <= bottom, "{page} {dpi}: {slot:?}");
                for other in &slots[index + 1..] {
                    assert!(!hit(*slot, *other), "{page} {dpi}: {slot:?} {other:?}");
                }
            }
        }
    }
}

#[test]
fn full_rows_reach_both_margins() {
    let ends = |first: Bounds, last: Bounds| (first.x, last.x + last.width);
    for dpi in [96, 144, 192] {
        let content = (scaled(PAD, dpi), scaled(NOTCH_EXPANDED.width - PAD, dpi));
        let near = |(left, right): (i32, i32)| left == content.0 && (right - content.1).abs() <= 1;
        assert!(near(ends(prayer_chip(0, dpi), prayer_chip(4, dpi))));
        assert!(near(ends(page_button(0, 0, dpi), page_button(3, 0, dpi))));
        assert!(near(ends(page_button(4, 0, dpi), watch_button(dpi))));
        assert!(near(ends(player_chip(dpi, 3, 0), player_chip(dpi, 3, 2))));
        for count in [2, 3] {
            let row = ends(
                page_button(0, count, dpi),
                page_button(count - 1, count, dpi),
            );
            assert!(near(row), "{count} at {dpi}");
        }
    }
}

#[test]
fn idle_timer_hits_each_preset_and_mode_but_leaves_the_gaps_clear() {
    for dpi in [96, 120, 144, 192] {
        let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
        let left = notch_body(width, dpi, notch_shape(1.0, false)).left;
        let point = |x, y| (left + scaled(x, dpi), scaled(y, dpi));
        let hit = |p| page_button_at(width, dpi, 1.0, false, (5, false), p);
        for i in 0..4 {
            let x = PAD + 90.0 * i as f32;
            assert_eq!(hit(point(x + 1.0, 53.0)), Some(i));
            assert_eq!(hit(point(x + 80.0, 91.0)), Some(i));
            assert_eq!(hit(point(x + 86.0, 70.0)), None);
        }
        assert_eq!(hit(point(40.0, 120.0)), Some(4));
        assert_eq!(hit(point(40.0, 98.0)), None);
        let modes = [
            (200.0, true, false),
            (260.0, false, false),
            (300.0, false, true),
        ];
        for (x, remind, watch) in modes {
            let p = point(x, 120.0);
            assert_eq!(hit(p), None);
            assert_eq!(remind_button_at(width, dpi, 1.0, false, p), remind);
            assert_eq!(watch_button_at(width, dpi, 1.0, false, p), watch);
        }
    }
}

#[test]
fn each_half_of_the_hours_and_days_switch_answers_only_while_open() {
    for dpi in [96, 120, 144, 192] {
        let window = scaled(NOTCH_WINDOW.0 as f32, dpi);
        let left = notch_body(window, dpi, notch_shape(1.0, false)).left;
        for index in 0..2 {
            let half = days_switch(dpi, index);
            let at = (left + half.x + half.width / 2, half.y + half.height / 2);
            assert_eq!(days_switch_at(window, dpi, 1.0, false, at), Some(index));
            assert_eq!(days_switch_at(window, dpi, 0.5, false, at), None);
        }
    }
}

#[test]
fn a_notice_row_sits_under_any_page_with_the_margin_below_it() {
    for (base, room, row) in [
        (164.0, 0.0, NOTICE_ROW),
        (196.0, ASK_ROOM, 36.0),
        (332.0, SHOT_ROOM - NOTICE_ROOM, 44.0),
    ] {
        for dpi in [96, 144, 192] {
            let slot = notice_slot(base, room, dpi);
            let content = scaled(base - PAD, dpi);
            assert!(slot.y - content >= scaled(8.0, dpi) - 1);
            assert_eq!(slot.height, scaled(row, dpi));
            let panel = scaled(base + NOTICE_ROOM + room, dpi);
            let below = panel - (slot.y + slot.height);
            assert!((below - scaled(PAD, dpi)).abs() <= 1, "{base} {dpi}");
        }
    }
}

#[test]
fn the_tallest_page_and_its_notice_fit_the_window_at_the_open_overshoot() {
    let tallest = [
        reminders_height(REMIND_ROWS),
        list_height(ROWS_SHOWN),
        dhikr::READ_HEIGHT,
        prayer_log::LOG_HEIGHT,
    ]
    .into_iter()
    .max()
    .map_or(0.0, f32::from);
    let open = tallest + NOTICE_ROOM.max(SHOT_ROOM);
    let sprung = NOTCH.height + (open - NOTCH.height) * 1.07;
    // The soft shadow keeps 20 below even that frame.
    assert!(sprung + 20.0 <= NOTCH_WINDOW.1 as f32, "{sprung}");
}
