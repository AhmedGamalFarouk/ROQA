//! Settings in high contrast, drawn offscreen by the window's own handlers (the window is never shown).
use super::window_tests::{click, page_of, rect, sample, visible_style};
use super::*;
use crate::graphics::stills::Shot;
use crate::theme::{Rgb, contrast};
use windows::Win32::{
    Graphics::Gdi::{IntersectClipRect, OffsetViewportOrgEx, RestoreDC, SaveDC},
    UI::WindowsAndMessaging::{
        UIS_SET, UISF_HIDEACCEL, UISF_HIDEFOCUS, WM_CHANGEUISTATE, WM_PRINT,
    },
};

/// Windows 11's Night sky and Desert colours.
fn themes() -> [(&'static str, Pal); 2] {
    let pal = |[window, text, select, on_select, face, on_face, gray]: [u32; 7]| {
        Pal::system(|index| match index {
            COLOR_WINDOW => window,
            COLOR_WINDOWTEXT => text,
            COLOR_HIGHLIGHT => select,
            COLOR_HIGHLIGHTTEXT => on_select,
            COLOR_BTNFACE => face,
            COLOR_BTNTEXT => on_face,
            _ => gray,
        })
    };
    [
        (
            "night-sky",
            pal([
                0x000000, 0xffffff, 0xd6b4fd, 0x2b2b2b, 0x000000, 0xffee32, 0xa6a6a6,
            ]),
        ),
        (
            "desert",
            pal([
                0xfffaef, 0x3d3d3d, 0x903909, 0xfff5e3, 0xfffaef, 0x202020, 0x676767,
            ]),
        ),
    ]
}

fn print(window: &SettingsWindow) -> Shot {
    // Windows gives a new window its keyboard marks when a key was pressed last: a picture never has them.
    let no_marks = UIS_SET | (UISF_HIDEACCEL | UISF_HIDEFOCUS) << 16;
    // SAFETY: our own live window; the message carries no pointer.
    unsafe {
        SendMessageW(
            window.window,
            WM_CHANGEUISTATE,
            Some(WPARAM(no_marks as usize)),
            None,
        )
    };
    let bounds = rect(window.window);
    let side = (bounds.right - bounds.left).max(bounds.bottom - bounds.top);
    let pixels = crate::graphics::sample(side, |dc, _| {
        let parts = PRF_ERASEBKGND | PRF_CLIENT | PRF_CHILDREN;
        // SAFETY: our own live window draws on the sample's DC.
        unsafe {
            SendMessageW(
                window.window,
                WM_PRINT,
                Some(WPARAM(dc.0 as usize)),
                Some(LPARAM(parts as isize)),
            )
        };
        // WM_PRINT draws the topmost control first: what lies over a switch is drawn once more, last.
        let view = rect(window.viewport);
        for item in &window.items {
            let over = match item.kind {
                Kind::Check => item.cap,
                _ if (KEYS..=KEYS_END).contains(&item.id) || is_link(item.id) => item.h,
                _ => continue,
            };
            if usize::from(item.page) != window.page || over.is_invalid() || !visible_style(over) {
                continue;
            }
            let at = rect(over);
            // SAFETY: a live control draws on the sample's DC, which gets its state back.
            unsafe {
                let saved = SaveDC(dc);
                IntersectClipRect(
                    dc,
                    view.left - bounds.left,
                    view.top - bounds.top,
                    view.right - bounds.left,
                    view.bottom - bounds.top,
                );
                let _ = OffsetViewportOrgEx(dc, at.left - bounds.left, at.top - bounds.top, None);
                SendMessageW(
                    over,
                    WM_PRINT,
                    Some(WPARAM(dc.0 as usize)),
                    Some(LPARAM((PRF_ERASEBKGND | PRF_CLIENT) as isize)),
                );
                let _ = RestoreDC(dc, saved);
            }
        }
    });
    Shot {
        pixels: pixels.iter().flat_map(|p| p.to_le_bytes()).collect(),
        width: side as u32,
        height: side as u32,
    }
}

/// Every page, drawn in `pal` when given, else in the theme's own colours.
fn pages(
    window: &mut SettingsWindow,
    name: &str,
    pal: Option<Pal>,
    check: &dyn Fn(&SettingsWindow, &Shot, usize),
) {
    for page in 0..PAGES.len() {
        window.show_page(page).expect("the page opens");
        if let Some(pal) = pal {
            PAINT.with(|paint| paint.borrow_mut().as_mut().expect("paint data").pal = pal);
        }
        let shot = print(window);
        shot.still(&format!("{name}-settings-{page}"));
        check(window, &shot, page);
    }
}

/// The label of `h` stands out from what it lies on.
fn assert_reads(window: &SettingsWindow, shot: &Shot, h: HWND, what: &str) {
    let (frame, r) = (rect(window.window), rect(h));
    let (dx, dy) = ((r.bottom - r.top) / 3, (r.bottom - r.top) / 5);
    let pixels: Vec<Rgb> = (r.top + dy..r.bottom - dy)
        .flat_map(|y| (r.left + dx..r.right - dx).map(move |x| (x, y)))
        .map(|(x, y)| shot.at((x - frame.left) as u32, (y - frame.top) as u32))
        .collect();
    let mut counts = std::collections::HashMap::new();
    for &pixel in &pixels {
        *counts.entry(pixel).or_insert(0) += 1;
    }
    let (&ground, _) = counts
        .iter()
        .max_by_key(|&(_, &count)| count)
        .expect("a control has pixels");
    let inked = pixels
        .iter()
        .filter(|&&c| contrast(c, ground) >= 4.5)
        .count();
    assert!(inked > 10, "{what}: {inked} readable pixels on {ground:?}");
}

#[test]
fn every_button_and_drop_down_reads_in_high_contrast() {
    let mut window = sample(1100, 900);
    for (theme, pal) in themes() {
        pages(&mut window, theme, Some(pal), &|window, shot, page| {
            let foot = rect(window.close).top;
            for item in window.items.iter().filter(|i| usize::from(i.page) == page) {
                if visible_style(item.h)
                    && !text(item.h, 128).is_empty()
                    && rect(item.h).bottom < foot
                    && matches!(item.kind, Kind::Btn(_) | Kind::Combo(_))
                {
                    assert_reads(window, shot, item.h, &format!("{theme} {}", item.id));
                }
            }
        });
    }
}

#[test]
fn every_page_draws_in_the_lamp_and_paper_themes() {
    for (name, theme) in [("lampblack", Theme::Classic), ("paper", Theme::Light)] {
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        let bounds = Bounds {
            x: 0,
            y: 0,
            width: 1100,
            height: 900,
        };
        let mut window = SettingsWindow::open(&settings, &[], 1.0, bounds).expect("builds");
        window
            .set_times(Some([5, 12, 15, 17, 19].map(|hour| hour * 3600)))
            .expect("times");
        window
            .set_place(
                "Mansoura, Algeria. Its clock differs from this PC's.",
                "Algeria",
            )
            .expect("place");
        // A month with something in each state a day can be in.
        use crate::tracking::Mark;
        let month = (0..31)
            .map(|day| match day {
                0..20 if day % 7 == 3 => [
                    Mark::Done,
                    Mark::Missed,
                    Mark::Late,
                    Mark::Done,
                    Mark::Excused,
                ],
                0..20 => [Mark::Done; 5],
                20 => [Mark::Done, Mark::Done, Mark::Open, Mark::Later, Mark::Later],
                _ => [Mark::Later; 5],
            })
            .collect();
        let log = LogView {
            month,
            ..Default::default()
        };
        window.set_prayer_log(log).expect("record");
        pages(&mut window, name, None, &|_, shot, page| {
            assert!(shot.pixels.iter().any(|&b| b != 0), "{name} page {page}");
        });
        // One row waits for its new keys, another says why it kept the old ones.
        window.show_page(page_of(HOTKEY)).expect("the page opens");
        let mut notes: [String; hotkeys::COUNT] = Default::default();
        notes[0] = "Another app uses Ctrl+Alt+N.".to_owned();
        window.set_hotkeys(notes);
        click(&mut window, KEYS + 2);
        print(&window).still(&format!("{name}-settings-keys"));
        // A switch that waits on another page shows the way there.
        let quiet = Settings {
            reminder_sounds: false,
            ..settings
        };
        window.set_current(&quiet).expect("applies");
        window.show_page(page_of(SOUND)).expect("the page opens");
        print(&window).still(&format!("{name}-settings-waits"));
    }
}

#[test]
fn every_button_state_is_a_system_pair_that_reads() {
    let rgb = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    for (theme, pal) in themes() {
        let any = (0x123456, 0x123456);
        let [rest, lit, off] = [(true, false), (true, true), (false, true)]
            .map(|(live, lit)| pal.face(live, lit, any));
        for (fill, ink, _) in [rest, lit, off] {
            assert!(
                contrast(rgb(fill), rgb(ink)) >= 4.5,
                "{theme} {fill:06x} {ink:06x}"
            );
        }
        assert_eq!(rest, (pal.button.0, pal.button.1, pal.button.1));
        assert_eq!(lit, (pal.sel, pal.seltext, pal.sel));
        assert_eq!(off, (pal.card, pal.disabled, pal.disabled));
        assert!(rest != lit && rest != off && lit != off);
    }
}

#[test]
fn greyed_controls_read_on_their_fill_on_every_theme() {
    let rgb = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    for theme in Theme::ALL {
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        let pal = palette(&settings).general(&settings);
        // High contrast has its own pairs, checked above.
        if pal.contrast {
            continue;
        }
        for fill in [pal.sel, pal.card] {
            let ratio = contrast(rgb(fill), rgb(pal.disabled));
            assert!(ratio >= 3.0, "{theme:?} {fill:06x} {ratio}");
        }
    }
}

#[test]
fn a_switch_thumb_reads_on_its_track_in_both_states_on_light() {
    let light = Settings {
        theme: Theme::Light,
        ..Settings::default()
    };
    let pal = palette(&light).general(&light);
    let rgb = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    for on in [false, true] {
        let (track, thumb) = pal.switch(on, true);
        assert!(
            contrast(rgb(track), rgb(thumb)) >= 3.0,
            "on {on}: {track:06x} {thumb:06x}"
        );
    }
}

#[test]
fn the_selected_rail_icon_reads_with_a_dark_windows_accent() {
    let mut pal = palette(&Settings::default());
    let rgb = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    assert_eq!(pal.rail_icon(), pal.accent, "the theme's own accent stays");
    pal.accent = 0x0067c0;
    assert!(contrast(rgb(pal.rail_icon()), rgb(pal.sel)) >= 3.0);
}
