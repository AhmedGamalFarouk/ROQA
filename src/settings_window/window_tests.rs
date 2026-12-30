//! The Settings window built for real but never shown: the nested viewport and content windows, notification
//! routing through them, Tab order, route switching and what a scroll does (and does not). Nothing here touches the
//! owner's settings or their screen; the window is hidden and destroyed with the test.

use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_ESCAPE};

#[test]
fn about_update_keeps_one_status_row_and_the_button_routes_to_the_host() {
    let mut window = sample(900, 700);
    window.show_page(page_of(UPDCHK)).unwrap();
    assert!(!window.extras.visible(UPD_TEXT) && !window.extras.visible(UPD_BTN));
    window
        .set_update(("Checking for updates.".into(), ""))
        .unwrap();
    assert!(window.extras.visible(UPD_TEXT) && !window.extras.visible(UPD_BTN));
    window
        .set_update(("ROQA 9.9.9 is ready.\nYou have 0.1.0.".into(), "Update"))
        .unwrap();
    assert!(!window.extras.visible(UPD_TEXT) && window.extras.visible(UPD_BTN));
    let item = window.items.iter().find(|item| item.id == UPD_BTN).unwrap();
    assert!(text(item.label, 256).contains("You have 0.1.0."));
    // SAFETY: click the hidden test window's own button; its action is recorded, never executed.
    unsafe {
        SendMessageW(window.h(UPD_BTN), BM_CLICK, None, None);
    }
    for message in drain(window.window) {
        window.message(&message).unwrap();
    }
    assert_eq!(window.take_extra(), Some(ExtraAction::Update));
    window.set_update((String::new(), "")).unwrap();
    assert!(!window.extras.visible(UPD_TEXT) && !window.extras.visible(UPD_BTN));
}

fn monitor(n: i32, x: i32) -> Monitor {
    let bounds = |x: i32| Bounds {
        x,
        y: 0,
        width: 1920,
        height: 1080,
    };
    Monitor {
        device: format!("\\\\.\\DISPLAY{n}"),
        work: bounds(x),
        rect: bounds(x),
        dpi: 120,
        taskbar: 0,
    }
}

/// A hidden window in a work area `width` by `height` (a small one makes the compact layout and a long scroll).
/// Setting the starting values posts the edits' change notes: they are taken off the queue, so a test sees only
/// what it causes.
pub(super) fn sample(width: i32, height: i32) -> SettingsWindow {
    let window = SettingsWindow::open(
        &Settings::default(),
        &[monitor(1, 0), monitor(2, 1920)],
        1.0,
        Bounds {
            x: 0,
            y: 0,
            width,
            height,
        },
    )
    .expect("the window builds");
    drain(window.window);
    window
}

#[test]
fn a_privacy_row_opens_the_page_with_its_setting() {
    for (link, setting) in [
        (GO, CITY),
        (GO + 1, LYRICS),
        (GO + 2, TAB + 5),
        (GO + 3, UPDCHK),
    ] {
        let mut window = sample(900, 700);
        window.show_page(page_of(GO)).unwrap();
        click(&mut window, link);
        assert_eq!(window.page, page_of(setting));
        assert!(window.take_change().is_none());
    }
}

#[test]
fn a_switch_that_waits_on_another_page_shows_a_link_to_it() {
    let mut window = sample(900, 700);
    let shown =
        |window: &SettingsWindow| [GO_SOUND, GO_PAUSE].map(|link| visible_style(window.h(link)));
    let on = Settings {
        prayer_remind: true,
        ..Settings::default()
    };
    window.set_current(&on).unwrap();
    assert_eq!(shown(&window), [false, false]);
    let mut off = on.clone();
    off.reminder_sounds = false;
    off.tabs[0] = false;
    window.set_current(&off).unwrap();
    assert_eq!(shown(&window), [true, true]);

    window.show_page(page_of(SOUND)).unwrap();
    let (row, link) = (rect(window.h(SOUND)), rect(window.h(GO_SOUND)));
    assert!(link.top >= row.top - 6 && link.bottom <= row.bottom);
    assert!(
        link.left < row.right - 40 && link.right > row.right,
        "over the switch"
    );
    click(&mut window, GO_SOUND);
    assert_eq!(window.page, page_of(RSOUNDS));
    window.show_page(page_of(PPAUSE)).unwrap();
    click(&mut window, GO_PAUSE);
    assert_eq!(window.page, page_of(TAB));

    // Prayer reminders is on the same page: that reason needs no link.
    let quiet = Settings {
        prayer_remind: false,
        ..on
    };
    window.set_current(&quiet).unwrap();
    assert_eq!(shown(&window), [false, false]);
}

#[test]
fn earlier_and_later_stand_on_one_line() {
    let mut window = sample(900, 700);
    window.show_page(page_of(EARLIER)).unwrap();
    let (earlier, later) = (rect(window.h(EARLIER)), rect(window.h(LATER)));
    assert_eq!((earlier.top, later.left), (later.top, earlier.right + 8));
    assert_eq!(earlier.right - earlier.left, later.right - later.left);
    let row = |id| window.items.iter().find(|i| i.id == id).unwrap().row.get();
    assert_eq!(row(EARLIER), row(LATER));
}

#[test]
fn the_dock_buttons_card_ends_at_its_last_row() {
    let mut window = sample(1400, 900);
    window.show_page(page_of(DBTN)).unwrap();
    let rows = window.items.iter().filter(|i| is_dock_button(i.id));
    let last = rows.map(|i| i.row.get().1).max().unwrap();
    let card = PAINT.with_borrow(|p| p.as_ref().unwrap().geometry.cards[0]);
    assert_eq!(card.bottom, last + 1);
}

#[test]
fn preview_stale_matching_and_undo_states_have_only_their_real_actions() {
    let mut window = sample(600, 472);
    let text = format!(
        "Review backup\nC:\\{}\\backup.roqa-backup\nPreview only. Nothing changed.\n",
        "a long folder\\".repeat(40)
    );
    window
        .set_backup(
            BackupView {
                text: text.clone(),
                preview: true,
                changed: true,
                ..Default::default()
            },
            false,
        )
        .unwrap();
    assert!(visible_style(window.h(BACKUP_CANCEL)) && visible_style(window.h(BACKUP_APPLY)));
    assert!(!visible_style(window.h(BACKUP_IMPORT)) && !visible_style(window.h(BACKUP_REFRESH)));
    window.show_page(page_of(BACKUP_CANCEL)).unwrap();
    let note = window.items.iter().find(|i| i.id == BACKUP_TEXT).unwrap();
    assert!(text.len() > 256);
    assert_eq!(
        super::text(note.label, 131072),
        text.strip_prefix("Review backup\n").unwrap()
    );
    assert!(
        note.row.get().1 - note.row.get().0 > 100,
        "full path grows the one page scroller"
    );
    window
        .set_backup(
            BackupView {
                preview: true,
                stale: true,
                changed: true,
                ..Default::default()
            },
            false,
        )
        .unwrap();
    assert!(!visible_style(window.h(BACKUP_APPLY)) && visible_style(window.h(BACKUP_REFRESH)));
    window
        .set_backup(
            BackupView {
                preview: true,
                ..Default::default()
            },
            false,
        )
        .unwrap();
    assert!(!visible_style(window.h(BACKUP_APPLY)) && !visible_style(window.h(BACKUP_REFRESH)));
    window
        .set_backup(
            BackupView {
                undo: true,
                text: "Backup imported\nLater edits stay.".into(),
                ..Default::default()
            },
            false,
        )
        .unwrap();
    assert!(
        visible_style(window.h(BACKUP_UNDO))
            && visible_style(window.h(BACKUP_KEEP))
            && visible_style(window.h(BACKUP_EXPORT))
    );
    assert!(!visible_style(window.h(BACKUP_IMPORT)));
    window.show_page(0).unwrap();
    window.show_page(page_of(BACKUP_UNDO)).unwrap();
    assert!(
        window.extras.backup.undo,
        "navigation cannot release the host's Undo"
    );
}

#[test]
fn replay_the_hello_asks_the_host_and_says_when_it_plays() {
    let mut window = sample(900, 700);
    window.extra_click(GUIDE_SHOW).unwrap();
    assert_eq!(window.take_extra(), Some(ExtraAction::Hello));
    assert_eq!(
        text(window.status, 64),
        "The hello plays when Settings closes."
    );
    assert_eq!(page_of(GUIDE_SHOW), pages_of(ROUTES.len() - 1).start);
    for (button, action) in [
        (LICENCES, ExtraAction::Licences),
        (NEWS, ExtraAction::News),
        (PROBLEM, ExtraAction::Problem),
        (DIAGNOSTICS, ExtraAction::Report),
    ] {
        window.extra_click(button).unwrap();
        assert_eq!(window.take_extra(), Some(action));
    }
}

#[test]
fn what_a_gesture_does_stands_at_the_row_s_end_or_under_it() {
    for (width, stacked) in [(900, false), (300, true)] {
        let mut window = sample(width, 700);
        window.show_page(page_of(TIP + 7)).unwrap();
        let item = window.items.iter().find(|i| i.id == TIP + 7).unwrap();
        let (gesture, does) = (rect(item.label), rect(item.cap));
        assert_eq!(does.top >= gesture.bottom, stacked, "{width}");
        if !stacked {
            assert_eq!(gesture.top, does.top);
            assert!(gesture.right < does.left);
        }
        let row = item.row.get();
        assert!(row.1 - row.0 >= 44, "{width}");
    }
}

#[test]
fn a_searched_gesture_opens_its_page_at_its_row() {
    let mut window = sample(900, 420);
    set_text(window.search.edit, "stroke").unwrap();
    window.open_search_hit(None).unwrap();
    assert_eq!(window.page, page_of(TIP));
    let row = window.items.iter().find(|i| i.id == TIP + 8).unwrap();
    let (words, view) = (rect(row.label), rect(window.viewport));
    assert!(words.top >= view.top && words.bottom <= view.bottom);
}

#[test]
fn compact_preview_actions_stack_inside_the_panel() {
    let mut window = sample(330, 640);
    let view = BackupView {
        preview: true,
        changed: true,
        caption: "Changes 1 setting.".into(),
        ..Default::default()
    };
    window.set_backup(view, false).unwrap();
    window.show_page(page_of(BACKUP_CANCEL)).unwrap();
    assert!(rect(window.h(BACKUP_APPLY)).top > rect(window.h(BACKUP_CANCEL)).top);
    let apply = window.items.iter().find(|i| i.id == BACKUP_APPLY).unwrap();
    assert!(visible_style(apply.label), "the change line shows");
    assert!(rect(apply.label).bottom <= rect(window.h(BACKUP_CANCEL)).top);
}

#[test]
fn reopening_settings_has_a_new_owner() {
    let owner = sample(1400, 900).owner_id();
    let window = sample(1400, 900);
    assert_ne!(
        window.owner_id(),
        owner,
        "a reused native handle cannot receive old picker results"
    );
}

#[test]
fn applying_plain_import_values_keeps_the_independent_settings_window_position() {
    let mut window = sample(1400, 900);
    // SAFETY: only our hidden test window moves, with no activation or change to the user's desktop.
    unsafe {
        SetWindowPos(
            window.window,
            None,
            250,
            190,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .unwrap();
    }
    let before = rect(window.window);
    let next = Settings {
        eyes: false,
        ..window.current.clone()
    };
    window.set_current(&next).unwrap();
    let after = rect(window.window);
    assert_eq!((after.left, after.top), (before.left, before.top));
}

/// Windows sends every open window a setting change now and then, and a theme or text size change lays it out again.
#[test]
fn laying_out_again_keeps_the_window_where_it_was_dragged() {
    let mut window = sample(1400, 900);
    // SAFETY: only our hidden test window moves, with no activation or change to the user's desktop.
    unsafe {
        SetWindowPos(
            window.window,
            None,
            40,
            30,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .unwrap();
    }
    let before = rect(window.window);
    window.relayout().unwrap();
    assert_eq!(rect(window.window), before);
}

#[test]
fn an_imported_iftar_sound_shows_and_survives_the_next_edit() {
    let mut window = sample(1400, 900);
    let next = Settings {
        iftar_sound: r"D:\mine\iftar.mp3".into(),
        ..window.current.clone()
    };
    window.set_current(&next).unwrap();
    assert!(
        window.isound_row(&next.iftar_sound) > 1,
        "the file is listed"
    );
    window.commit().unwrap();
    assert_eq!(window.current.iftar_sound, next.iftar_sound);
}

#[test]
fn an_imported_text_contrast_choice_recolours_the_open_window() {
    let mut window = sample(1400, 900);
    let next = Settings {
        theme: Theme::Light,
        text_contrast: !window.current.text_contrast,
        ..window.current.clone()
    };
    window.set_current(&next).unwrap();
    window.pal.side = 1; // a mark that only new colours remove
    let next = Settings {
        text_contrast: !next.text_contrast,
        ..next
    };
    window.set_current(&next).unwrap();
    assert_ne!(window.pal.side, 1);
}

pub(super) fn page_of(id: usize) -> usize {
    PAGES
        .iter()
        .position(|p| p.cards.iter().any(|c| c.rows.iter().any(|r| r.id == id)))
        .expect("a page holds it")
}

pub(super) fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: a live window of the test.
    unsafe { GetWindowRect(h, &mut r).expect("a window rectangle") };
    r
}

fn parent(h: HWND) -> HWND {
    // SAFETY: a scalar query of a live window.
    unsafe { GetParent(h) }.expect("a parent")
}

pub(super) fn visible_style(h: HWND) -> bool {
    // SAFETY: a scalar query of a live window.
    unsafe { GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 }
}

/// The posted messages of `window` that are Settings' own (actions and scrolls), taken from the queue.
/// Presses a button of the hidden window and hands it what that posted, as the host's loop does.
pub(super) fn click(window: &mut SettingsWindow, id: usize) {
    // SAFETY: a click on the hidden test window's own button.
    unsafe { SendMessageW(window.h(id), BM_CLICK, None, None) };
    for message in drain(window.window) {
        window.message(&message).unwrap();
    }
}

pub(super) fn drain(window: HWND) -> Vec<MSG> {
    let mut found = Vec::new();
    let mut message = MSG::default();
    // SAFETY: reads this thread's queue for our own window.
    while unsafe {
        PeekMessageW(
            &mut message,
            Some(window),
            ACTION_FIRST,
            SCROLL_LAST,
            PM_REMOVE,
        )
    }
    .as_bool()
    {
        found.push(message);
    }
    found
}
const ACTION_FIRST: u32 = crate::dialog::ACTION;
const SCROLL_LAST: u32 = crate::dialog::SCROLL;

#[test]
fn a_dropdown_prints_only_inside_the_dirty_strip_without_native_erase() {
    let mut window = sample(720, 600);
    window
        .show_page(page_of(NETU))
        .expect("the notch page opens");
    let combo = window.h(NETU);
    let bounds = rect(combo);
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    let untouched = 0x00ff00ff;
    let expected = PAINT.with(|paint| paint.borrow().as_ref().expect("paint data").pal.card);
    let mut observed = None;
    crate::graphics::sample(width.max(height), |dc, surface| {
        // SAFETY: a live test-owned control and offscreen DC; the sample helper releases the renderer.
        unsafe {
            fill(dc, surface, untouched);
            let erased = SendMessageW(combo, WM_ERASEBKGND, Some(WPARAM(dc.0 as usize)), None);
            IntersectClipRect(dc, 0, 0, width, 3);
            SendMessageW(
                combo,
                WM_PRINTCLIENT,
                Some(WPARAM(dc.0 as usize)),
                Some(LPARAM(PRF_CLIENT as isize)),
            );
            let corner = GetPixel(dc, 0, 0);
            SelectClipRgn(dc, None);
            observed = Some((erased.0, corner, GetPixel(dc, 0, height - 1)));
        }
    });
    assert_eq!(observed, Some((1, rgb(expected), rgb(untouched))));
}

/// Where `h` is inside its page (screen position less the page's), which a scroll must never change.
fn within_page(w: &SettingsWindow, h: HWND) -> (i32, i32) {
    let (r, c) = (rect(h), rect(w.contents[w.page]));
    (r.left - c.left, r.top - c.top)
}

#[test]
fn every_control_is_a_child_of_its_pages_content_window_inside_the_viewport() {
    let w = sample(1400, 900);
    assert_eq!(parent(w.viewport), w.window);
    for (index, &content) in w.contents.iter().enumerate() {
        assert_eq!(parent(content), w.viewport, "page {index}");
    }
    for item in &w.items {
        let content = w.contents[usize::from(item.page)];
        for h in [item.h, item.label, item.cap] {
            if !h.0.is_null() {
                assert_eq!(parent(h), content, "control {}", item.id);
            }
        }
    }
    // The rail, picker, tabs, footer and Close are the dialog's own: they never move with the page.
    for h in [w.side, w.nav, w.search.edit, w.status, w.close] {
        assert_eq!(parent(h), w.window);
    }
    // The viewport sits where the frame says, and the page's window is as wide as it.
    let (v, f) = (rect(w.viewport), w.frame.viewport);
    assert_eq!(v.right - v.left, f.right - f.left);
    assert_eq!(v.bottom - v.top, f.bottom - f.top);
    assert_eq!(
        rect(w.contents[0]).right - rect(w.contents[0]).left,
        f.right - f.left
    );
}

#[test]
fn every_page_has_a_row_for_each_connected_display() {
    let w = sample(1400, 900);
    let shown: Vec<_> = w
        .items
        .iter()
        .filter(|i| (MONITOR..MONITOR + MAX_OFF).contains(&i.id))
        .collect();
    assert_eq!(shown.len(), 2);
    assert!(
        shown
            .iter()
            .all(|i| i.page == 0 && usize::from(i.card) == DISPLAYS_CARD)
    );
    assert!(text(shown[0].h, 256).starts_with("Display 1, primary, 1920 by 1080 at 125%"));
}

#[test]
fn general_groups_the_native_switches_and_reveals_the_last_privacy_control() {
    let mut window = sample(2200, 1600);
    window
        .refresh_monitors(&[monitor(1, 0), monitor(2, -1920), monitor(3, 1920)])
        .unwrap();
    let px = |dip| (f64::from(dip) * window.font.as_ref().unwrap().scale).round() as i32;
    let dock = rect(window.h(DOCK));
    let taskbar = rect(window.h(HIDE_TASKBAR));
    let notch = rect(window.h(NOTCH));
    assert_eq!(dock.bottom - dock.top, px(46));
    assert_eq!(dock.bottom + px(6), taskbar.top);
    assert_eq!(taskbar.bottom, notch.top);
    let first = rect(window.h(MONITOR + 1));
    let second = rect(window.h(MONITOR));
    let third = rect(window.h(MONITOR + 2));
    assert_eq!(second.left - first.right, px(12));
    assert_eq!(third.top - first.bottom, px(12));
    assert_eq!(third.left, first.left);
    assert!(third.bottom < rect(window.h(AUTOSTART)).top);
    let close = rect(window.close);
    let last = window.h(CLICK_KEY);
    window.reveal_control(last).unwrap();
    assert!(window.scroll > 0);
    assert!(rect(last).bottom <= rect(window.viewport).bottom);
    assert_eq!(rect(window.close), close);
    assert!(window.take_change().is_none());
}

#[test]
fn general_fills_keep_high_contrast_and_the_users_accent() {
    for (theme, card, selected, on) in [
        (Theme::Classic, 0x171719, 0x29292d, 0x171719),
        (Theme::Light, 0xdde1e7, 0xcfd4dc, 0xffffff),
    ] {
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        let mut base = palette(&settings);
        base.contrast = false;
        base.dark = theme == Theme::Classic;
        let general = base.general(&settings);
        assert_eq!(
            (general.card, general.sel, general.on_accent),
            (card, selected, on)
        );
        assert_eq!(general.accent, base.accent);
        base.contrast = true;
        let accessible = base.general(&settings);
        assert_eq!((accessible.card, accessible.sel), (base.card, base.sel));
    }
}

#[test]
fn both_close_buttons_take_the_dialog_close_route() {
    for header in [false, true] {
        let mut window = sample(1400, 900);
        let button = if header { window.dismiss } else { window.close };
        if header && window.pal.contrast {
            assert!(
                !visible_style(button),
                "Windows provides high contrast Close"
            );
            continue;
        }
        assert!(visible_style(button));
        // SAFETY: native click on our hidden test dialog's own child.
        unsafe { SendMessageW(button, BM_CLICK, None, None) };
        for message in drain(window.window) {
            window.message(&message).unwrap();
        }
        assert!(window.closed());
    }
}

#[test]
fn display_tiles_follow_physical_order_and_the_last_active_tile_stays_on() {
    let mut window = sample(1400, 900);
    window
        .refresh_monitors(&[monitor(1, 0), monitor(2, -1920)])
        .unwrap();
    let primary = window.h(MONITOR);
    let secondary = window.h(MONITOR + 1);
    let (primary_rect, secondary_rect) = (rect(primary), rect(secondary));
    assert!(
        secondary_rect.right < primary_rect.left,
        "physical left precedes primary"
    );
    assert_eq!(primary_rect.top, secondary_rect.top);
    let order = tab_order(&window);
    let display_id = (MONITOR + 1).to_string();
    let primary_id = MONITOR.to_string();
    assert!(
        order.iter().position(|id| *id == display_id).unwrap()
            < order.iter().position(|id| *id == primary_id).unwrap()
    );
    for tile in [primary, secondary] {
        // SAFETY: activate one native checkbox on our own test window.
        unsafe { SendMessageW(tile, BM_CLICK, None, None) };
        for message in drain(window.window) {
            window.message(&message).unwrap();
        }
    }
    assert!(!checked(primary));
    assert!(checked(secondary));
    assert_eq!(text(window.status, 128), "Keep at least one monitor on.");
}

/// The Tab stops in order from the first, as ids (the rail, the tabs and Close are named).
fn tab_order(w: &SettingsWindow) -> Vec<String> {
    let mut order = Vec::new();
    let mut at: Option<HWND> = None;
    for _ in 0..64 {
        // SAFETY: the dialog manager's own query on our live dialog.
        let next = unsafe { GetNextDlgTabItem(w.window, at, false) }.expect("a next stop");
        if Some(next) == order.first().map(|(h, _)| *h) {
            break;
        }
        let name = if next == w.side {
            "rail".to_owned()
        } else if next == w.nav {
            "picker".to_owned()
        } else if next == w.pick {
            "tab picker".to_owned()
        } else if next == w.search.edit {
            "search".to_owned()
        } else if next == w.close {
            "close".to_owned()
        } else if let Some(tab) = w.tabs.iter().position(|t| *t == next) {
            format!("tab {}", PAGES[tab].name)
        } else if let Some(item) = w.items.iter().find(|i| i.h == next) {
            item.id.to_string()
        } else {
            format!("unknown {next:?}")
        };
        order.push((next, name));
        at = Some(next);
    }
    order.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn tab_order_is_the_rail_search_local_tab_page_then_close() {
    let mut w = sample(1400, 900);
    let ids = |list: &[usize]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    let mut want: Vec<String> = vec!["rail".into(), "search".into()];
    want.push("tab Basics".into());
    want.extend(ids(&[
        DOCK,
        HIDE_TASKBAR,
        NOTCH,
        MONITOR,
        MONITOR + 1,
        AUTOSTART,
        RSOUNDS,
        FSHIDE,
        CLICK_THRU,
        CLICK_KEY,
    ]));
    want.push("close".into());
    assert_eq!(tab_order(&w), want, "General: one tab, its own controls");

    // Dock's Apps page: one stop in the tabs (the current one), then only that page's controls.
    w.show_page(page_of(PIN)).unwrap();
    let mut want: Vec<String> = vec!["rail".into(), "search".into(), "tab Apps".into()];
    want.extend(ids(&[PIN, EARLIER, LATER, HIDDEN, SHOW]));
    want.push("close".into());
    assert_eq!(tab_order(&w), want);

    // A disabled control is not a stop (an empty pin list disables its three).
    w.set_pins(Vec::new(), 0);
    let mut want: Vec<String> = vec!["rail".into(), "search".into(), "tab Apps".into()];
    want.extend(ids(&[HIDDEN, SHOW]));
    want.push("close".into());
    assert_eq!(tab_order(&w), want);
}

#[test]
fn clearing_search_restores_the_page_scroll_and_status() {
    let mut window = sample(600, 472);
    window.show_page(page_of(PBROWSE)).unwrap();
    window.jump(window.scroll_max).unwrap();
    window.say("Keep this message.").unwrap();
    let before = (window.page, window.scroll);
    set_text(window.search.edit, "sound").unwrap();
    window.search_changed().unwrap();
    assert_eq!(tab_order(&window), ["picker", "search", "close"]);
    assert_eq!(window.scrolling_body(), window.search.body);
    set_text(window.search.edit, " ").unwrap();
    window.search_changed().unwrap();
    assert_eq!((window.page, window.scroll), before);
    assert_eq!(text(window.status, 64), "Keep this message.");
}

#[test]
fn search_enter_reveals_the_exact_setting_without_applying_it() {
    let mut window = sample(720, 600);
    set_text(window.search.edit, "finish sound").unwrap();
    window.open_search_hit(None).unwrap();
    let finish = PAGES[window.page]
        .cards
        .iter()
        .flat_map(|card| card.rows)
        .find(|row| row.title == "Finish sound")
        .expect("timer finish sound");
    assert!(checked(window.h(finish.id)) == flag(&mut window.current, finish.id).copied().unwrap());
    assert!(!window.search.is_open() && window.take_change().is_none());
}

#[test]
fn enter_in_empty_results_does_not_close_settings() {
    let mut window = sample(600, 472);
    set_text(window.search.edit, "no-such-setting").unwrap();
    let enter = MSG {
        hwnd: window.search.edit,
        message: WM_KEYDOWN,
        wParam: WPARAM(13),
        ..Default::default()
    };
    assert!(window.key(&enter).unwrap());
    assert!(window.search.is_open() && !window.closed());
}

#[test]
fn a_result_click_cannot_land_on_a_reordered_result() {
    let mut window = sample(720, 600);
    set_text(window.search.edit, "finish sound").unwrap();
    window.search_changed().unwrap();
    let clicked = PAINT.with(|paint| {
        paint
            .borrow()
            .as_ref()
            .unwrap()
            .results
            .as_ref()
            .unwrap()
            .click(window.search.body, 10)
            .unwrap()
    });
    set_text(window.search.edit, "reminder sounds").unwrap();
    window.open_search_hit(Some(clicked)).unwrap();
    assert!(window.search.is_open());
    assert!(window.take_change().is_none());
}

#[test]
fn a_click_reaches_the_dialog_through_both_nested_windows_and_applies_once() {
    let mut w = sample(1400, 900);
    assert!(w.current.dock, "the default shows the dock");
    // SAFETY: a button click on our own live control; its parent is the content window.
    unsafe { SendMessageW(w.h(DOCK), BM_CLICK, None, None) };
    let posted = drain(w.window);
    assert_eq!(
        posted.len(),
        1,
        "one action, from the content window's forward"
    );
    assert_eq!(posted[0].message, crate::dialog::ACTION);
    assert_eq!(posted[0].wParam.0 & 0xffff, DOCK);
    assert_eq!((posted[0].wParam.0 >> 16) as u32, BN_CLICKED);
    assert!(w.message(&posted[0]).unwrap());
    let change = w.take_change().expect("the switch applied");
    assert!(!change.dock && change.notch, "only the dock changed");
    assert!(w.take_change().is_none());
}

#[test]
fn a_drop_down_choice_and_an_edit_commit_through_the_same_route() {
    let mut w = sample(1400, 900);
    // SAFETY: selecting a row of our own combo box and sending the notification its parent would get.
    unsafe {
        SendMessageW(w.h(ANIM), CB_SETCURSEL, Some(WPARAM(1)), None);
        SendMessageW(
            parent(w.h(ANIM)),
            WM_COMMAND,
            Some(WPARAM(ANIM | (CBN_SELCHANGE as usize) << 16)),
            Some(LPARAM(w.h(ANIM).0 as isize)),
        );
    }
    let posted = drain(w.window);
    assert_eq!(posted.len(), 1);
    w.message(&posted[0]).unwrap();
    assert!(w.take_change().expect("applied").anim_fast);
}

#[test]
fn scrolling_moves_the_page_window_only_and_applies_nothing() {
    // A short work area: the compact layout, a short viewport, a long Prayer page.
    let mut w = sample(1000, 560);
    assert!(w.frame.compact);
    w.show_page(page_of(PSHIFT)).unwrap();
    assert!(w.scroll_max > 0, "the page overflows");
    let before: Vec<_> = w
        .items
        .iter()
        // A Note row has only its label, no control.
        .filter(|i| usize::from(i.page) == w.page && !i.h.is_invalid())
        .map(|i| (i.id, within_page(&w, i.h)))
        .collect();
    let settings = w.current.clone();
    let viewport_top = rect(w.viewport).top;
    for _ in 0..6 {
        w.scroll_message(WHEEL, -120).unwrap();
    }
    assert!(w.scroll > 0 && w.scroll <= w.scroll_max);
    assert_eq!(
        rect(w.contents[w.page]).top - viewport_top,
        -w.scroll,
        "one window moved by exactly the offset"
    );
    let after: Vec<_> = w
        .items
        .iter()
        // A Note row has only its label, no control.
        .filter(|i| usize::from(i.page) == w.page && !i.h.is_invalid())
        .map(|i| (i.id, within_page(&w, i.h)))
        .collect();
    assert_eq!(before, after, "no control moved inside its page");
    // Scrolling reads and writes no settings and posts nothing for the loop to act on.
    assert!(w.take_change().is_none() && w.current == settings);
    assert!(drain(w.window).is_empty());
    assert_eq!(
        text(w.status, 128),
        DEFAULT_STATUS,
        "the footer is untouched"
    );
}

#[test]
fn the_wheel_stops_at_both_ends_and_the_first_turn_back_moves_at_once() {
    let mut w = sample(1000, 560);
    w.show_page(page_of(PSHIFT)).unwrap();
    for _ in 0..200 {
        w.scroll_message(WHEEL, -120).unwrap();
    }
    assert_eq!(w.scroll, w.scroll_max, "the end holds");
    assert_eq!(w.wheel_remainder, 0, "nothing is carried past the end");
    w.scroll_message(WHEEL, -30).unwrap();
    assert_eq!(w.scroll, w.scroll_max);
    w.scroll_message(WHEEL, 120).unwrap();
    assert!(w.scroll < w.scroll_max, "the first turn back moves");
    for _ in 0..200 {
        w.scroll_message(WHEEL, 120).unwrap();
    }
    assert_eq!(w.scroll, 0);
    // The thumb and the track agree with the offset the page stands at.
    w.jump(w.scroll_max / 2).unwrap();
    let bar = PAINT
        .with(|p| p.borrow().as_ref().map(|p| p.bar))
        .expect("painted");
    assert_eq!(bar.scroll, w.scroll);
    assert_eq!(bar.max(), w.scroll_max);
}

#[test]
fn a_page_keeps_its_offset_when_you_leave_and_return_and_only_it_shows() {
    let mut w = sample(1000, 560);
    let prayer = page_of(PSHIFT);
    w.show_page(prayer).unwrap();
    w.jump(37).unwrap();
    w.show_route(0).unwrap();
    assert_eq!(w.scroll, 0, "General has its own place");
    let shown: Vec<_> = (0..PAGES.len())
        .filter(|&i| visible_style(w.contents[i]))
        .collect();
    assert_eq!(shown, [0], "never two live pages");
    w.show_route(usize::from(PAGES[prayer].route)).unwrap();
    assert_eq!(w.scroll, 37);
    assert_eq!(w.page, prayer);
    // The destination remembers the local page it was left on.
    let apps = page_of(PIN);
    w.show_page(apps).unwrap();
    w.show_route(0).unwrap();
    w.show_route(2).unwrap();
    assert_eq!(w.page, apps);
}

#[test]
fn a_page_change_clears_the_footer_and_a_refused_value_keeps_it_until_then() {
    let mut w = sample(1400, 900);
    w.say("Keep at least one monitor on.").unwrap();
    assert_eq!(text(w.status, 128), "Keep at least one monitor on.");
    w.show_route(1).unwrap();
    assert_eq!(text(w.status, 128), DEFAULT_STATUS);
}

#[test]
fn the_rail_gives_way_to_a_picker_below_the_rail_size() {
    let wide = sample(1400, 900);
    assert!(!wide.frame.compact);
    assert!(visible_style(wide.side) && !visible_style(wide.nav));
    let small = sample(700, 560);
    assert!(small.frame.compact);
    assert!(!visible_style(small.side) && visible_style(small.nav));
}

#[test]
fn focus_in_a_hidden_page_does_not_stay_there() {
    // Focus belongs on a page's own control only while that page shows; leaving moves it to the rail's stop.
    let mut w = sample(1400, 900);
    // SAFETY: a focus move on our own hidden window's control (it may fail while the window is hidden).
    let moved = unsafe { SetFocus(Some(w.h(DOCK))) }.is_ok();
    w.show_route(2).unwrap();
    // SAFETY: a scalar query.
    let focus = unsafe { GetFocus() };
    assert!(!moved || focus != w.h(DOCK));
}

#[test]
fn a_closed_drop_down_is_the_box_high_and_its_list_shows_at_most_eight_rows() {
    let mut w = sample(1400, 900);
    w.show_route(1).unwrap();
    let scale = w.font.as_ref().map(|f| f.scale).unwrap();
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    let h = w.h(ANIM);
    for n in 0..40 {
        add_row(h, &format!("row {n}"));
    }
    w.layout().unwrap();
    let (mut client, mut list) = (RECT::default(), RECT::default());
    // SAFETY: our own live combo box and a rectangle of ours.
    unsafe {
        GetClientRect(h, &mut client).unwrap();
        SendMessageW(
            h,
            CB_GETDROPPEDCONTROLRECT,
            None,
            Some(LPARAM(&mut list as *mut RECT as isize)),
        );
    }
    assert_eq!(
        client.bottom,
        px(32),
        "the box is 32 DIPs, with no region to cut it"
    );
    assert_eq!(rect(h).bottom - rect(h).top, px(32));
    let rows = (list.bottom - list.top - px(32)) / px(36);
    assert!(
        rows <= 8,
        "a long list scrolls after eight rows, not {rows}"
    );
    assert!(rows >= 7, "and shows them whole");
}

#[test]
fn a_drop_down_list_is_rounded_off_high_contrast() {
    use windows::Win32::Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmGetWindowAttribute,
    };
    let mut w = sample(1400, 900);
    w.show_route(1).unwrap();
    let mut info = COMBOBOXINFO {
        cbSize: size_of::<COMBOBOXINFO>() as u32,
        ..Default::default()
    };
    let mut corner = DWMWCP_ROUND;
    // SAFETY: our own live combo box, a struct of the size it declares, and a scalar read of its list window.
    let read = unsafe {
        GetComboBoxInfo(w.h(ANIM), &mut info).unwrap();
        DwmGetWindowAttribute(
            info.hwndList,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&mut corner as *mut DWM_WINDOW_CORNER_PREFERENCE).cast(),
            4,
        )
    };
    // Windows 10 and high contrast keep the system list.
    if !high_contrast() && read.is_ok() {
        assert_eq!(corner, DWMWCP_ROUND);
    }
}

#[test]
fn reset_restores_the_notch_page_order_in_the_change_it_hands_over() {
    let mut window = sample(1400, 900);
    let custom = Settings {
        page_order: crate::tabs::normalize_order("shelf,timer"),
        ..Default::default()
    };
    window.set_current(&custom).unwrap();
    assert!(window.take_change().is_none());
    window.reset().unwrap();
    let next = window
        .take_change()
        .expect("the order change reaches the host");
    assert_eq!(next.page_order, Settings::default().page_order);
    assert_eq!(window.current.page_order, next.page_order);
}

/// Only the picked prayer's sound is on the page, so the others must not depend on the controls.
#[test]
fn reset_clears_the_sounds_chosen_for_single_prayers() {
    let mut window = sample(1400, 900);
    let mut custom = Settings::default();
    custom.prayer_sounds[2] = SILENT.into();
    window.set_current(&custom).unwrap();
    window.reset().unwrap();
    let next = window.take_change().expect("the change reaches the host");
    assert_eq!(next.prayer_sounds, Settings::default().prayer_sounds);
    assert_eq!(next.prayer_sound, Settings::default().prayer_sound);
    assert_eq!(window.current, next);
}

#[test]
fn pin_move_buttons_turn_off_at_the_ends() {
    let window = sample(1400, 900);
    let names: Vec<Pinned> = ["a", "b", "c"].map(|name| (name.into(), None)).into();
    let on = |id: usize| {
        // SAFETY: a scalar query of a live test control.
        unsafe { IsWindowEnabled(window.h(id)) }.as_bool()
    };
    window.set_pins(names, 0);
    assert!(!on(EARLIER) && on(LATER));
    window.select_pin(1);
    assert!(on(EARLIER) && on(LATER));
    window.select_pin(2);
    assert!(on(EARLIER) && !on(LATER));
}

#[test]
fn local_tabs_become_a_drop_down_when_they_do_not_fit() {
    let mut wide = sample(1400, 900);
    wide.show_page(page_of(PIN)).unwrap();
    assert!(visible_style(wide.tabs[page_of(PIN)]) && !visible_style(wide.pick));
    let mut narrow = sample(344, 640);
    narrow.show_page(page_of(PIN)).unwrap();
    assert!(!visible_style(narrow.tabs[page_of(PIN)]) && visible_style(narrow.pick));
    let first = pages_of(2).start;
    assert_eq!(chosen_row(narrow.pick), Some(page_of(PIN) - first));
    select(narrow.pick, Some(1));
    let pick = MSG {
        hwnd: narrow.window,
        message: ACTION,
        wParam: WPARAM(TABPICK | ((CBN_SELCHANGE as usize) << 16)),
        ..Default::default()
    };
    narrow.message(&pick).unwrap();
    assert_eq!(narrow.page, first + 1, "the drop-down reaches every page");
}

#[test]
fn the_tab_strip_and_the_drop_down_hand_the_keyboard_to_each_other() {
    // A hidden window cannot take focus (and a shown one would steal the owner's), so the decision is tested on
    // its own, in both directions: `arrange` feeds it the focus read before anything hides.
    assert_eq!(tab_handoff(true, false, true, false), Some(Stop::Picker));
    assert_eq!(tab_handoff(true, true, false, true), Some(Stop::Tab));
    assert_eq!(
        tab_handoff(true, true, true, false),
        None,
        "a shown tab keeps it"
    );
    assert_eq!(
        tab_handoff(true, false, false, true),
        None,
        "so does a shown picker"
    );
    assert_eq!(
        tab_handoff(true, false, false, false),
        None,
        "and focus elsewhere stays"
    );
    assert_eq!(
        tab_handoff(false, true, false, true),
        None,
        "no strip, no handoff"
    );
}

#[test]
fn a_shift_row_shows_the_calculated_and_the_new_time_while_it_is_typed() {
    let cap = |w: &SettingsWindow| {
        let row = w.items.iter().find(|i| i.id == PSHIFT + 3);
        text(row.unwrap().cap, 128)
    };
    let mut w = sample(1400, 900);
    let clock = crate::prayer_os::clock_label;
    let sunset = 17 * 3600;
    w.set_times(Some([5 * 3600, 12 * 3600, 15 * 3600, sunset, 19 * 3600]))
        .unwrap();
    assert_eq!(cap(&w), muslim::shift_note(sunset, 0, clock));
    set_text(w.h(PSHIFT + 3), "7").unwrap();
    w.shift_notes();
    assert_eq!(cap(&w), clock(sunset + 420));
    assert!(w.take_change().is_none(), "shown before it is applied");
    w.set_times(None).unwrap();
    assert_eq!(cap(&w), "No place");
}

#[test]
fn a_corrected_number_says_which_box_and_the_value_used() {
    let mut w = sample(1400, 900);
    let say = |w: &mut SettingsWindow, id: usize, typed: &str| {
        set_text(w.h(id), typed).unwrap();
        w.commit().unwrap();
        text(w.status, 80)
    };
    assert_eq!(say(&mut w, SHELF, "99"), "Shelf size: using 12.");
    assert_eq!(say(&mut w, SHELF, "abc"), "Shelf size: using 12.");
    assert_eq!(say(&mut w, PSHIFT + 3, "45"), "Maghrib shift: using 30.");
    // The end hour cannot be at or before the start hour.
    set_text(w.h(WCFG + 2), "10").unwrap();
    assert_eq!(say(&mut w, WCFG + 3, "5"), "Active until: using 11.");
    // A start hour that drags the end with it names both, and the long Pomodoro label is cut for the footer.
    set_text(w.h(WCFG + 3), "21").unwrap();
    assert_eq!(say(&mut w, WCFG + 2, "99"), "Active hours: 23 to 24.");
    assert_eq!(say(&mut w, PCFG + 3, "99"), "Rounds: using 12.");
}

#[test]
fn a_switch_click_keeps_the_correction_the_leaving_edit_just_wrote() {
    let mut w = sample(1400, 900);
    set_text(w.h(SHELF), "99").unwrap();
    w.commit().unwrap();
    set_checked(w.h(WATER), !checked(w.h(WATER)));
    w.commit().unwrap();
    assert_eq!(text(w.status, 80), "Shelf size: using 12.", "kept once");
    set_checked(w.h(WATER), !checked(w.h(WATER)));
    w.commit().unwrap();
    assert_eq!(text(w.status, 80), "Applied.", "the next save speaks again");
}

#[test]
fn a_dependent_row_greys_with_a_reason_and_keeps_its_value() {
    let on = |window: &SettingsWindow, id: usize| {
        // SAFETY: a scalar query of a live test control.
        unsafe { IsWindowEnabled(window.h(id)) }.as_bool()
    };
    let cap = |window: &SettingsWindow, id: usize| {
        text(window.items.iter().find(|i| i.id == id).unwrap().cap, 128)
    };
    let window = sample(900, 700);
    let mut settings = Settings {
        click_through: false,
        reminder_sounds: false,
        timer_sound: true,
        ..Settings::default()
    };
    window.show(&settings);
    assert!(!on(&window, CLICK_KEY) && !on(&window, SOUND));
    assert_eq!(cap(&window, CLICK_KEY), "Turn on Click through above.");
    assert_eq!(cap(&window, SOUND), "Reminder sounds are off in General.");
    assert!(checked(window.h(SOUND)), "the stored value is still shown");
    settings.click_through = true;
    settings.reminder_sounds = true;
    window.show(&settings);
    assert!(on(&window, CLICK_KEY) && on(&window, SOUND));
    assert_eq!(cap(&window, CLICK_KEY), "The key you hold.");
    assert_eq!(cap(&window, SOUND), "Play a sound when a timer ends.");
}

#[test]
fn rows_that_wait_on_a_switch_grey_and_the_ones_that_still_work_do_not() {
    let window = sample(900, 700);
    let greyed = |settings: &Settings| -> Vec<usize> {
        window.show(settings);
        let mut off: Vec<_> = window
            .items
            .iter()
            // SAFETY: a scalar query of a live test control.
            .filter(|i| !i.h.is_invalid() && !unsafe { IsWindowEnabled(i.h) }.as_bool())
            .map(|i| i.id)
            .collect();
        off.sort_unstable();
        off
    };
    let on = Settings {
        water: true,
        prayer_remind: true,
        prayer_track: true,
        tabs: [true; 8],
        ..Settings::default()
    };
    let base = greyed(&on);
    let newly = |settings: Settings| -> Vec<usize> {
        let off = greyed(&settings);
        assert!(base.iter().all(|id| off.contains(id)));
        off.into_iter().filter(|id| !base.contains(id)).collect()
    };
    let sorted = |mut ids: Vec<usize>| {
        ids.sort_unstable();
        ids
    };
    // The goal and the glass size still drive the dock's Water tile.
    let water = Settings {
        water: false,
        ..on.clone()
    };
    assert_eq!(newly(water), [WCFG + 2, WCFG + 3, WCFG + 4]);
    // Adhkar need a place only; Imsak and the fasting tick also show on the Prayer tab.
    let quiet = Settings {
        prayer_remind: false,
        ..on.clone()
    };
    assert_eq!(
        newly(quiet),
        sorted(vec![
            PLEAD, PPAUSE, SOUNDFOR, PSOUND, PBROWSE, DHIKRNUDGE, SUHOOR, ISOUND, JUMUAH, KAHF,
            TAHAJJUD, DUHA, SFAST, EID,
        ])
    );
    let never = Settings {
        ramadan: prayer_tab::RAMADAN_NEVER,
        ..on.clone()
    };
    assert_eq!(newly(never), sorted(vec![IMSAK, SUHOOR, ISOUND, FASTTICK]));
    let each: Vec<_> = (PTREM..=PTREM_END).collect();
    let untracked = Settings {
        prayer_track: false,
        ..on.clone()
    };
    assert_eq!(
        newly(untracked),
        sorted([vec![PTLEAD, PTSTREAK], each.clone()].concat())
    );
    let unasked = Settings {
        track_lead: 0,
        ..on.clone()
    };
    assert_eq!(newly(unasked), each);
    let mut hidden = on;
    hidden.tabs[crate::tabs::Tab::Limits.index()] = false;
    assert_eq!(newly(hidden), sorted(vec![LIMCODEX, LIMAGY, LIMGROUP]));
}

/// A local tab whose id is also a row's would run the row instead of opening its page.
#[test]
fn every_local_tab_opens_its_own_page() {
    let mut w = sample(1400, 900);
    for (page, shown) in PAGES.iter().enumerate() {
        assert!(w.items.iter().all(|i| i.id != TABBTN + page), "page {page}");
        if w.tabs[page].0.is_null() {
            continue;
        }
        w.show_route(0).unwrap();
        // SAFETY: a native click on our hidden test dialog's own tab.
        unsafe { SendMessageW(w.tabs[page], BM_CLICK, None, None) };
        for message in drain(w.window) {
            w.message(&message).unwrap();
        }
        assert_eq!(w.page, page, "{}", shown.name);
    }
}

#[test]
fn both_city_rows_ask_for_the_city_where_they_are() {
    for id in [CITY, PLOC] {
        let mut w = sample(900, 700);
        w.show_page(page_of(id)).unwrap();
        w.extra_click(id).unwrap();
        assert_eq!(w.page, page_of(id));
        assert!(w.take_change().is_none());
        assert!(matches!(w.take_extra(), Some(ExtraAction::City)));
    }
}

#[test]
fn the_place_shows_on_both_city_rows_with_its_method_and_goes_again() {
    let mut w = sample(900, 700);
    let caps = |w: &SettingsWindow| {
        [CITY, PLOC, PMETHOD].map(|id| {
            let row = w.items.iter().find(|item| item.id == id).unwrap();
            text(row.cap, 256)
        })
    };
    let own = [NO_CITY, NO_CITY, caption(PMETHOD)];
    assert_eq!(caps(&w), own);
    let place = "Al Mansurah, Egypt";
    w.set_place(place, "Egypt").unwrap();
    assert_eq!(caps(&w), [place, place, "Usual in Egypt."]);
    // Another method says which is the country's own.
    let mut other = w.current.clone();
    other.prayer_method = Method::Mwl;
    w.set_current(&other).unwrap();
    assert_eq!(caps(&w), [place, place, "Usual in Egypt: Egyptian."]);
    w.set_place("", "").unwrap();
    assert_eq!(caps(&w), own);
}

#[test]
fn a_reset_forgets_the_city_although_no_control_holds_it() {
    let mut w = sample(900, 700);
    let mut own = w.current.clone();
    own.city = "Al Mansurah, Egypt".into();
    w.set_current(&own).unwrap();
    w.reset().unwrap();
    assert_eq!(w.take_change().unwrap().city, "");
}

/// Only a button that acts on the row above it may stand without a title.
#[test]
fn button_rows_say_what_they_are_for() {
    let mut bare: Vec<_> = PAGES
        .iter()
        .flat_map(|p| p.cards)
        .flat_map(|c| c.rows)
        .filter(|r| matches!(r.kind, Kind::Btn(_)) && r.title.is_empty())
        .map(|r| r.id)
        .collect();
    bare.sort_unstable();
    let mut want = vec![
        LATER,
        PLOG_RESTORE,
        PLOG_CLEAR_YES,
        BACKUP_UNDO,
        BACKUP_KEEP,
        BACKUP_CANCEL,
        BACKUP_REFRESH,
        RESET_YES,
        REMOVE_YES,
    ];
    want.sort_unstable();
    assert_eq!(bare, want);
}

#[test]
fn a_button_rows_caption_sits_under_its_title_beside_the_button() {
    for (width, stacked) in [(1400, false), (330, true)] {
        let mut w = sample(width, 900);
        w.show_page(page_of(BACKUP_EXPORT)).unwrap();
        let item = w.items.iter().find(|i| i.id == BACKUP_EXPORT).unwrap();
        let (title, cap, button) = (rect(item.label), rect(item.cap), rect(item.h));
        assert!(title.bottom <= cap.top, "{width}");
        assert_eq!(button.top >= cap.bottom, stacked, "{width}");
        assert_eq!(button.left < cap.right, stacked, "{width}");
    }
}

/// High contrast draws a card as an outline, and a control over it would cut it.
#[test]
fn no_control_covers_the_outline_of_a_card() {
    let mut w = sample(1400, 900);
    for page in 0..PAGES.len() {
        w.show_page(page).unwrap();
        let cards = PAINT.with_borrow(|p| p.as_ref().unwrap().geometry.cards.clone());
        let shown = w.items.iter().filter(|item| {
            usize::from(item.page) == page && item.row.get() != (0, 0) && !item.h.0.is_null()
        });
        for item in shown {
            let (r, top) = (rect(item.h), rect(w.contents[page]).top);
            let (from, to) = (r.top - top, r.bottom - top);
            let clear = |card: &RECT| {
                to <= card.top || from >= card.bottom || (from > card.top && to < card.bottom)
            };
            assert!(cards.iter().all(clear), "page {page}, control {}", item.id);
        }
    }
}

#[test]
fn a_restore_question_is_shown() {
    let mut w = sample(900, 700);
    let asks = LogView {
        question: Some("Replace 3 days?".into()),
        ..Default::default()
    };
    w.set_prayer_log(asks).unwrap();
    let item = w.items.iter().find(|i| i.id == PLOG_KEEP).unwrap();
    assert_eq!(text(item.label, 64), "Replace 3 days?");
    assert!(visible_style(item.label));
}

#[test]
fn reset_asks_in_place_and_keep_puts_the_button_back() {
    let mut window = sample(900, 700);
    window.show_page(page_of(RESET)).unwrap();
    let click = |window: &mut SettingsWindow, id: usize| {
        // SAFETY: click the hidden test window's own button; nothing reaches the owner's settings.
        unsafe {
            SendMessageW(window.h(id), BM_CLICK, None, None);
        }
        for message in drain(window.window) {
            window.message(&message).unwrap();
        }
    };
    assert!(window.extras.visible(RESET) && !window.extras.visible(RESET_KEEP));
    click(&mut window, RESET);
    assert!(!window.extras.visible(RESET) && window.extras.visible(RESET_YES));
    click(&mut window, RESET_KEEP);
    assert!(window.extras.visible(RESET) && !window.extras.visible(RESET_KEEP));
    window.current.click_through = !Settings::default().click_through;
    // Reset keeps display choices, the hidden taskbar and Start with Windows.
    let kept = Settings {
        off_monitors: vec!["projector".into()],
        hide_taskbar: true,
        autostart: true,
        ..Settings::default()
    };
    (window.current.hide_taskbar, window.current.autostart) = (true, true);
    window.current.off_monitors.clone_from(&kept.off_monitors);
    click(&mut window, RESET);
    click(&mut window, RESET_YES);
    assert!(window.extras.visible(RESET));
    assert_eq!(window.take_change(), Some(kept));
    assert_eq!(text(window.status, 64), "Settings reset. Your pins stayed.");
    // Leaving the page answers Keep.
    click(&mut window, RESET);
    window.show_route(0).unwrap();
    assert!(!window.extras.reset);
}

/// Esc answers Keep to the record's two questions, as it does to Reset, and leaves Settings open.
#[test]
fn escape_keeps_the_prayer_record_and_the_window() {
    let mut window = sample(900, 700);
    window.show_page(page_of(PLOG_CLEAR)).unwrap();
    let escape = |window: &mut SettingsWindow, h: HWND| {
        let message = MSG {
            hwnd: h,
            message: WM_KEYDOWN,
            wParam: WPARAM(usize::from(VK_ESCAPE.0)),
            ..Default::default()
        };
        window.message(&message).unwrap();
        drain(window.window)
            .iter()
            .any(|m| m.message == ACTION && m.wParam.0 & 0xffff == CLOSE)
    };
    window.extra_click(PLOG_CLEAR).unwrap();
    let h = window.h(PLOG_CLEAR_KEEP);
    assert!(!escape(&mut window, h), "Settings stays open");
    assert!(!window.extras.clearing);
    assert_eq!(window.take_extra(), None);

    let asks = LogView {
        question: Some("Replace 3 days?".into()),
        ..Default::default()
    };
    window.set_prayer_log(asks).unwrap();
    let h = window.h(PLOG_KEEP);
    assert!(!escape(&mut window, h), "Settings stays open");
    assert_eq!(window.take_extra(), Some(ExtraAction::PrayerKeep));
    // The Restore question outlives its page: Esc elsewhere closes Settings as ever.
    window.show_route(0).unwrap();
    let h = window.h(DOCK);
    assert!(escape(&mut window, h));
    assert_eq!(window.take_extra(), None);
}

/// The Update result has no button of its own until there is an update: it leads to the switch beside it.
#[test]
fn the_update_result_reaches_a_control_that_shows() {
    let mut window = sample(900, 700);
    assert_eq!(window.search_id(UPD_BTN), UPDCHK);
    window
        .set_update(("ROQA 9.9.9 is ready.".into(), "Update"))
        .unwrap();
    assert_eq!(window.search_id(UPD_BTN), UPD_BTN);
    // An open question stands in for the button that asked it.
    for (ask, keep) in [
        (PLOG_CLEAR, PLOG_CLEAR_KEEP),
        (RESET, RESET_KEEP),
        (REMOVE, REMOVE_KEEP),
    ] {
        assert_eq!(window.search_id(ask), ask);
        window.show_page(page_of(ask)).unwrap();
        if ask == RESET {
            window.confirm_reset(true).unwrap();
        } else {
            window.extra_click(ask).unwrap();
        }
        assert_eq!(window.search_id(ask), keep);
        assert!(window.extras.visible(keep));
    }
}

#[test]
fn clearing_history_says_nothing_until_it_happened_and_a_busy_record_disables_every_button() {
    let mut window = sample(900, 700);
    window.show_page(page_of(PLOG_CLEAR)).unwrap();
    window.extra_click(PLOG_CLEAR).unwrap();
    window.extra_click(PLOG_CLEAR_YES).unwrap();
    assert_eq!(window.take_extra(), Some(ExtraAction::PrayerClear));
    assert_eq!(text(window.status, 128), DEFAULT_STATUS);
    for busy in [true, false] {
        let view = LogView {
            busy,
            ..Default::default()
        };
        window.set_prayer_log(view).unwrap();
        for id in PLOG_EXPORT..=PLOG_CLEAR_YES {
            // SAFETY: scalar query on the test window's own live control.
            let on = unsafe {
                windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(window.h(id))
            };
            assert_eq!(on.as_bool(), !busy, "{id:#x}");
        }
        window.extra_click(PLOG_CLEAR_YES).unwrap();
        let action = window.take_extra();
        assert_eq!(action, (!busy).then_some(ExtraAction::PrayerClear));
    }
}

#[test]
fn removing_prayer_history_says_so_and_stays_until_quit_when_a_copy_was_kept() {
    use crate::removal::{Outcome, Step};
    let mut w = sample(900, 700);
    w.show_page(page_of(REMOVE)).unwrap();
    // The review as `confirm_remove` opens it, without asking this PC which steps apply.
    w.extras.remove = Some(sohrus::Remove {
        steps: vec![(Step::Startup, None), (Step::Settings, None)],
        delete: true,
        ..Default::default()
    });
    let label = |w: &SettingsWindow, id: usize| {
        let item = w.items.iter().find(|i| i.id == id).unwrap();
        text(item.label, 1024)
    };
    for (history, title, first) in [
        (
            false,
            "Also delete my settings and pins",
            "Stop starting with Windows.",
        ),
        (
            true,
            "Also delete settings, pins and prayer history",
            "Delete your prayer history.",
        ),
    ] {
        let view = LogView {
            text: format!("{history}"),
            history,
            ..Default::default()
        };
        w.set_prayer_log(view).unwrap();
        assert_eq!(text(w.h(REMOVE_DATA), 128), title);
        assert!(label(&w, REMOVE_TEXT).starts_with(first));
    }
    let run = |w: &mut SettingsWindow| {
        let done = [Step::Startup, Step::Settings].map(|step| (step, true));
        let outcome = Outcome {
            done: done.to_vec(),
            copies: Some(vec![r"C:\Users\A\Documents\a.roqa-prayers".into()]),
        };
        w.set_remove_done(outcome, true).unwrap();
    };
    run(&mut w);
    let lines = label(&w, REMOVE_TEXT);
    assert!(
        lines.starts_with("A copy was kept.\nC:\\Users\\A\\Documents\\a.roqa-prayers\n"),
        "{lines}"
    );
    assert!(w.removed() && !w.extras.visible(REMOVE_YES) && !w.extras.visible(REMOVE_DATA));
    // Leaving the page does not take the results away, and the one button quits.
    w.show_route(0).unwrap();
    assert!(w.removed());
    assert_eq!(text(w.h(REMOVE_KEEP), 64), "Quit ROQA");
    w.extra_click(REMOVE_KEEP).unwrap();
    assert_eq!(w.take_extra(), Some(ExtraAction::QuitAnyway));
    // Settings was closed and opened again while it ran: the results still show.
    let mut again = sample(900, 700);
    run(&mut again);
    assert!(again.removed() && label(&again, REMOVE_TEXT).starts_with("A copy was kept."));
    // A review opened in it meanwhile, with its switch off, does not change what the run did.
    let mut review = sample(900, 700);
    review.show_page(page_of(REMOVE)).unwrap();
    review.extra_click(REMOVE).unwrap();
    run(&mut review);
    assert!(label(&review, REMOVE_TEXT).contains("Settings and pins deleted."));
}

#[test]
fn the_footer_says_changes_are_not_saved_until_a_write_lands() {
    let mut w = sample(900, 700);
    let status = |w: &SettingsWindow| text(w.status, 128);
    w.say("Settings reset. Your pins stayed.").unwrap();
    w.set_unsaved(true);
    assert_eq!(status(&w), "Changes aren't being saved.");
    w.say("Removing ROQA.").unwrap();
    w.say("").unwrap();
    assert_eq!(status(&w), "Changes aren't being saved.");
    // A question in the footer keeps its words, and the truth comes back after it.
    w.set_foot(Foot::Hidden);
    w.set_unsaved(false);
    w.set_unsaved(true);
    assert!(status(&w).starts_with("Taskbar is hidden."));
    w.set_foot(Foot::Plain);
    assert_eq!(status(&w), "Changes aren't being saved.");
    w.set_unsaved(false);
    assert_eq!(status(&w), DEFAULT_STATUS);
}

#[test]
fn the_import_review_names_each_setting_as_its_row_does() {
    let rows = || PAGES.iter().flat_map(|p| p.cards).flat_map(|c| c.rows);
    let mut wrong = Vec::new();
    let mut check = |key: &str, title: &str| {
        let name = crate::backup::setting_name(key);
        if name != title {
            wrong.push(format!("{key}: {name} is {title}"));
        }
    };
    // A switch names its own key: flip it and see which one changed.
    let before = Settings::default();
    let values = crate::backup::values;
    for row in rows().filter(|r| r.kind == Kind::Check) {
        let mut after = before.clone();
        let Some(on) = flag(&mut after, row.id) else {
            continue;
        };
        *on = !*on;
        let old = values(&before);
        for (key, _) in values(&after).iter().filter(|(k, v)| old[*k] != **v) {
            // Several rows share these two.
            if key != "dockwidgets" && key != "ptremind" {
                check(key, row.title);
            }
        }
    }
    for (key, id) in [
        ("shelfcap", SHELF),
        ("theme", THEME),
        ("dockstyle", DOCKSTYLE),
        ("docksize", DOCK_SIZE),
        ("middleclick", MIDDLE_CLICK),
        ("mascotdock", MASCOT_HOME),
        ("city", CITY),
        ("units", UNITS),
        ("pmethod", PMETHOD),
        ("hanafi", ASR),
        ("plead", PLEAD),
        ("hijriadj", HIJRIADJ),
        ("psound", PSOUND),
        ("limgroup", LIMGROUP),
        ("fshide", FSHIDE),
        ("revealdelay", REVEAL),
        ("hidedelay", HIDE),
        ("openwait", NWAIT),
        ("notchopen", NOPEN),
        ("notchsize", NSIZE),
        ("animspeed", ANIM),
        ("clickkey", CLICK_KEY),
        ("dockwidgetlimit", WIDGET_LIMIT),
        ("dockgroupstyle", GROUP_STYLE),
        ("dockgroupopen", GROUP_OPEN),
        ("netbits", NETU),
        ("weeksun", WEEK1),
        ("caldate", CALDATE),
        ("lowat", LOWAT),
        ("diskdrive", DISKD),
        ("ramadan", RAMADAN),
        ("imsak", IMSAK),
        ("suhoor", SUHOOR),
        ("isound", ISOUND),
        ("jumuah", JUMUAH),
        ("sfast", SFAST),
        ("dhikrrand", DHIKRRAND),
        ("adhkarat", ADHKARAT),
        ("ptlead", PTLEAD),
    ] {
        check(key, rows().find(|r| r.id == id).unwrap().title);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_export_row_says_what_the_file_holds() {
    let w = sample(900, 700);
    let item = w.items.iter().find(|i| i.id == BACKUP_EXPORT).unwrap();
    assert_eq!(text(item.cap, 128), "Includes hidden apps and local paths.");
    assert!(w.extras.visible(BACKUP_EXPORT));
}

#[test]
fn moving_sound_for_back_to_all_prayers_never_saves_silent_from_the_old_list() {
    let mut w = sample(1400, 900);
    let choose = |w: &mut SettingsWindow, id: usize, row: usize| {
        // SAFETY: selecting a row of our own combo box and sending the notification its parent would get.
        unsafe {
            SendMessageW(w.h(id), CB_SETCURSEL, Some(WPARAM(row)), None);
            SendMessageW(
                parent(w.h(id)),
                WM_COMMAND,
                Some(WPARAM(id | (CBN_SELCHANGE as usize) << 16)),
                Some(LPARAM(w.h(id).0 as isize)),
            );
        }
        for msg in drain(w.window) {
            w.message(&msg).unwrap();
        }
    };
    choose(&mut w, SOUNDFOR, 1);
    let shown = w.current.clone();
    w.show(&shown); // the list now starts with "Same as all prayers"
    assert_eq!(w.picked.listed.get(), 1);
    choose(&mut w, SOUNDFOR, 0);
    let saved = w
        .take_change()
        .map_or(shown.prayer_sound.clone(), |s| s.prayer_sound);
    assert_eq!(saved, shown.prayer_sound, "the shared sound is untouched");
    assert_eq!(w.sound_for(), 0);
}

/// Drawn on a DC of its own, the cue marked the whole double-buffered window for paint again, without end.
#[test]
fn the_empty_search_cue_is_drawn_in_the_edits_own_paint() {
    let window = sample(1400, 900);
    let edit = window.search.edit;
    let bounds = rect(edit);
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    let mut inked = false;
    crate::graphics::sample(width.max(height), |dc, _| {
        // SAFETY: a live test-owned control paints on this offscreen DC, which is then only read.
        unsafe {
            SendMessageW(edit, WM_PAINT, Some(WPARAM(dc.0 as usize)), None);
            let paper = GetPixel(dc, width - 1, height / 2);
            inked = (0..height).any(|y| (0..width).any(|x| GetPixel(dc, x, y) != paper));
        }
    });
    assert!(inked);
}
