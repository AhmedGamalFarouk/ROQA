use crate::motion::{PAGE_TIME, SLIDE, Tween};
use std::time::Instant;

#[test]
fn scrolling_shows_a_later_run_of_slots_and_clamps_at_the_end() {
    let narrow = Buttons::default();
    let width = width_px(narrow, 4, 96);
    let (slots, fit) = (10, visible_slots(narrow, width, 96, 10));
    assert!(fit < slots);
    let end = narrow.scrolled(99, width, 96, slots);
    assert_eq!(end.first, slots - fit);
    let moved = narrow.scrolled(2, width, 96, slots);
    let (left, size) = span(moved, width, 96, Hit::Slot(2));
    assert_eq!(
        hit_at(moved, left + size / 2, width, 96, slots),
        Some(Hit::Slot(2))
    );
    assert_eq!(drop_index(moved, left, width, 96, slots, slots), Some(2));
    assert_eq!(narrow.scrolled(3, width_px(narrow, 3, 96), 96, 3).first, 0);
}

#[test]
fn the_settings_cog_follows_the_bell_and_hits_its_own_cell() {
    for dpi in [96, 144] {
        for rtl in [false, true] {
            let buttons = Buttons {
                settings: true,
                rtl,
                ..Buttons::default()
            };
            let width = width_px(buttons, 3, dpi);
            let (left, size) = span(buttons, width, dpi, Hit::Button(Button::Settings));
            assert_eq!(size, px(BTN_DIPS, dpi));
            assert_eq!(
                hit_at(buttons, left + size / 2, width, dpi, 3),
                Some(Hit::Button(Button::Settings))
            );
            let bell = cell_index(buttons, 3, Hit::Button(Button::Notices)).unwrap();
            let cog = cell_index(buttons, 3, Hit::Button(Button::Settings)).unwrap();
            let pill = cell_index(buttons, 3, Hit::Button(Button::Desktop)).unwrap();
            let hide = cell_index(buttons, 3, Hit::Button(Button::Hide)).unwrap();
            assert_eq!((cog, hide, pill), (bell + 1, bell + 2, bell + 3));
        }
    }
}

#[test]
fn battery_is_beside_tray_and_hits_its_own_cell_at_all_scales() {
    for dpi in [96, 120, 144, 192] {
        for rtl in [false, true] {
            let buttons = Buttons {
                battery: true,
                rtl,
                ..Buttons::default()
            };
            let width = width_px(buttons, 3, dpi);
            let (left, size) = span(buttons, width, dpi, Hit::Button(Button::Battery));
            assert_eq!(
                hit_at(buttons, left + size / 2, width, dpi, 3),
                Some(Hit::Button(Button::Battery))
            );
            let tray = cell_index(buttons, 3, Hit::Button(Button::Tray)).unwrap();
            let battery = cell_index(buttons, 3, Hit::Button(Button::Battery)).unwrap();
            assert_eq!(tray, battery + 1);
            assert_eq!(
                cell(buttons, 3, battery),
                Some(Hit::Button(Button::Battery))
            );
            assert_eq!(size, px(BTN_DIPS, dpi));
            // AI limits leads the tail and has its own hit when switched on.
            let with = Buttons {
                limits: true,
                ..buttons
            };
            let width = width_px(with, 3, dpi);
            assert_eq!(width - width_px(buttons, 3, dpi), px(BTN_DIPS, dpi));
            let limits = cell_index(with, 3, Hit::Button(Button::Limits)).unwrap();
            assert_eq!(limits, battery - 1);
            let (left, _) = span(with, width, dpi, Hit::Button(Button::Limits));
            let (beside, _) = span(with, width, dpi, Hit::Button(Button::Battery));
            assert_eq!(left - beside, if rtl { 2 * size } else { -2 * size });
            assert_eq!(
                hit_at(with, left + size / 2, width, dpi, 3),
                Some(Hit::Button(Button::Limits))
            );
            assert_eq!(cell_index(buttons, 3, Hit::Button(Button::Limits)), None);
            // The moon sits before limits, with its own hit.
            let moon = Buttons {
                moon: Some((84, true)),
                ..with
            };
            let width = width_px(moon, 3, dpi);
            assert_eq!(cell_index(moon, 3, Hit::Button(Button::Moon)), Some(limits));
            let (left, _) = span(moon, width, dpi, Hit::Button(Button::Moon));
            assert_eq!(
                hit_at(moon, left + size / 2, width, dpi, 3),
                Some(Hit::Button(Button::Moon))
            );
            assert_eq!(cell_index(with, 3, Hit::Button(Button::Moon)), None);
            // Volume and brightness each take a cell and their own hit, and are absent when off.
            let both = Buttons {
                volume: true,
                brightness: true,
                ..moon
            };
            let width = width_px(both, 3, dpi);
            assert_eq!(
                width - width_px(moon, 3, dpi),
                2 * px(BTN_DIPS, dpi),
                "two cells"
            );
            for button in [Button::Volume, Button::Brightness] {
                let (left, _) = span(both, width, dpi, Hit::Button(button));
                assert_eq!(
                    hit_at(both, left + size / 2, width, dpi, 3),
                    Some(Hit::Button(button))
                );
                assert_eq!(cell_index(moon, 3, Hit::Button(button)), None);
            }
        }
    }
}

#[test]
fn tail_groups_readings_before_controls_and_windows_shortcuts() {
    use Button::{
        Battery, Brightness, Calendar, Desktop, Limits, Moon, Notices, Prayer, Quick, System,
        Timer, Tray, Volume, Water, Weather,
    };
    let all = Buttons {
        battery: true,
        limits: true,
        moon: Some((84, true)),
        volume: true,
        brightness: true,
        widgets: [true; 6],
        ..ALL
    };
    let full = [
        Weather, Prayer, Calendar, Moon, Water, System, Timer, Limits, Quick, Volume, Brightness,
        Battery, Tray, Notices, Desktop,
    ];
    let sparse = Buttons {
        brightness: true,
        ..only(Tray)
    };
    for (config, expected) in [
        (all, full.as_slice()),
        (Buttons::default(), &[Quick, Tray, Notices, Desktop]),
        (sparse, &[Brightness, Tray]),
        (only(Desktop), &[Desktop]),
        (N, &[]),
    ] {
        assert!(config.tail().eq(expected.iter().copied()));
        for dpi in [96, 120, 144, 192] {
            for rtl in [false, true] {
                let config = Buttons { rtl, ..config };
                for extra_width in [0, px(240, dpi)] {
                    let width = width_px(config, 3, dpi) + extra_width;
                    for &button in expected {
                        let hit = Hit::Button(button);
                        let (left, size) = span(config, width, dpi, hit);
                        assert_eq!(hit_at(config, left + size / 2, width, dpi, 3), Some(hit));
                    }
                }
            }
        }
    }
}

#[test]
fn slide_offset_runs_from_the_full_height_to_zero_and_stays_inside_the_window() {
    assert_eq!(super::slide_offset(0.0, 64), 64);
    assert_eq!(super::slide_offset(1.0, 64), 0);
    assert_eq!(super::slide_offset(0.5, 64), 32);
    // The easing may leave 0..1 by float error; the content never rises above or sinks below the window.
    assert_eq!(
        (super::slide_offset(-0.3, 64), super::slide_offset(1.4, 64)),
        (64, 0)
    );
    assert_eq!(super::slide_offset(0.5, 0), 0);
    let steps: Vec<i32> = (0..=10)
        .map(|i| super::slide_offset(i as f32 / 10.0, 63))
        .collect();
    assert!(steps.windows(2).all(|pair| pair[0] >= pair[1]));
}

#[test]
fn the_slide_timeline_starts_hidden_ends_settled_and_is_idle_afterwards() {
    let mut slide = Tween::rest(0.0);
    let start = Instant::now();
    assert_eq!(super::slide_offset(slide.value(start), 64), 64);
    slide.retarget(1.0, PAGE_TIME, SLIDE);
    // Past its end the tween sits exactly on 1 and reports no running frames, so nothing keeps ticking.
    let end = Instant::now() + PAGE_TIME * 2;
    assert_eq!(slide.value(end), 1.0);
    assert!(!slide.running(end));
    assert_eq!(super::slide_offset(slide.value(end), 64), 0);
    // Leaving again starts from where it is, so an interruption never jumps.
    slide.retarget(0.0, PAGE_TIME, SLIDE);
    assert!(slide.running(Instant::now()));
}

use super::*;
use crate::window_model::WindowRecord;

#[test]
fn folder_open_focuses_running_members_without_minimizing_or_launching_again() {
    let mut pins = Pins::default();
    let exe = Identity::Executable(r"c:\vendor.exe".into());
    pins.group(&exe, &Identity::Application("Idle".into()));
    let mut window = record(1, Identity::Application("Vendor!App".into()), true);
    window.executable = Some(r"c:\vendor.exe".into());
    window.current_desktop = false;
    let model = WindowModel {
        windows: vec![window],
        ..Default::default()
    };
    let tiles = items_with_pins(&model, &pins, true);
    assert_eq!(tiles.len(), 1);
    assert_eq!(tiles[0].members.len(), 2);
    let running = tiles[0]
        .members
        .iter()
        .find(|member| !member.windows.is_empty())
        .unwrap();
    assert_eq!(open_action(running, None), Some(Action::Activate(key(1))));
    // A folder brings each running member's most recent window, never a stranger.
    let mut busy = running.clone();
    busy.windows = vec![key(1), key(2), key(3)];
    assert_eq!(
        open_action(&busy, Some(key(3))),
        Some(Action::Activate(key(3)))
    );
    assert_eq!(
        open_action(&busy, Some(key(9))),
        Some(Action::Activate(key(1)))
    );
    let idle = tiles[0]
        .members
        .iter()
        .find(|member| member.windows.is_empty())
        .unwrap();
    assert!(matches!(open_action(idle, None), Some(Action::Launch(_))));
    assert_eq!(pins.folder(&tiles[0].identity).unwrap().members.len(), 2);
}

#[test]
fn cross_desktop_folder_claims_canonical_pins_in_either_order() {
    let executable = Identity::Executable(r"c:\vendor.exe".into());
    let idle = Identity::Application("Idle".into());
    let mut window = record(1, Identity::Application("Vendor!App".into()), true);
    window.executable = Some(r"c:\vendor.exe".into());
    window.current_desktop = false;
    let model = WindowModel {
        windows: vec![window],
        ..Default::default()
    };
    for (source, target) in [(&executable, &idle), (&idle, &executable)] {
        let mut pins = Pins::default();
        assert!(pins.group(source, target));
        let tiles = items_with_pins(&model, &pins, true);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].members.len(), 2);
        assert_eq!(tiles[0].windows, [key(1)]);
        assert_eq!(
            tiles[0]
                .members
                .iter()
                .filter(|member| !member.windows.is_empty())
                .count(),
            1
        );
    }
}

#[test]
fn folder_drop_has_a_center_target_and_reorder_edges_at_every_scale() {
    for dpi in [96, 120, 144, 192] {
        let width = px(SLOT_DIPS, dpi);
        assert!(folder_drop(width / 2, width, dpi));
        assert!(!folder_drop(0, width, dpi));
        assert!(!folder_drop(width - 1, width, dpi));
    }
    let previews: Vec<_> = (0..4).map(|index| mini_cell(index).unwrap()).collect();
    assert!(mini_cell(4).is_none());
    assert!(previews.iter().all(|&(left, top, side)| left >= 0.0
        && top >= 0.0
        && left + side <= 1.0
        && top + side <= 1.0));
    assert!(previews[0].0 + previews[0].2 < previews[1].0);
    assert!(previews[0].1 + previews[0].2 < previews[2].1);
}

#[test]
fn folders_fold_badges_and_windows_but_keep_every_launcher() {
    let mut pins = Pins::default();
    pins.group(
        &Identity::Application("A".into()),
        &Identity::Application("B".into()),
    );
    pins.add(Identity::Application("C".into())).unwrap();
    let mut window = record(1, Identity::Application("B".into()), true);
    window.title = "Inbox (7)".into();
    let model = WindowModel {
        windows: vec![window],
        ..Default::default()
    };
    let folded = items_with_pins(&model, &pins, false);
    assert_eq!(folded.len(), 2);
    assert_eq!(folded[0].members.len(), 2);
    assert_eq!(folded[0].windows, [key(1)]);
    assert!(folded[0].active);
    assert_eq!(folded[0].badge, Badge::Count(7));
    assert!(
        folded[0]
            .members
            .iter()
            .any(|member| member.windows.is_empty())
    );
}

const N: Buttons = Buttons::NONE;
fn slot_at(x: i32, width: i32, dpi: u32, slots: usize) -> Option<usize> {
    hit_at(N, x, width, dpi, slots).and_then(Hit::slot)
}

fn record(handle: usize, identity: Identity, foreground: bool) -> WindowRecord {
    WindowRecord {
        key: WindowKey {
            handle,
            process: handle as u32,
        },
        title: format!("w{handle}"),
        identity,
        executable: Some(format!("c:\\{handle}.exe")),
        minimized: false,
        foreground,
        current_desktop: true,
        unlaunchable_id: None,
    }
}
fn key(handle: usize) -> WindowKey {
    WindowKey {
        handle,
        process: handle as u32,
    }
}

#[test]
fn groups_real_windows_by_identity_in_stable_order() {
    let app = Identity::Application("Contoso.Mail".into());
    let exe = Identity::Executable("c:\\editor.exe".into());
    let model = WindowModel {
        generation: 1,
        windows: vec![
            record(9, exe.clone(), false),
            record(3, app.clone(), false),
            record(5, exe, true),
            record(7, Identity::Unavailable(7), false),
        ],
        incomplete: None,
    };
    let items = items(&model, false);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].identity, app);
    assert_eq!(items[1].windows, vec![key(5), key(9)]);
    assert!(items[1].active && !items[0].active);
    assert_eq!(items[2].identity, Identity::Unavailable(7));
    assert!(super::items(&WindowModel::default(), false).is_empty());
}

#[test]
fn closed_apps_stay_faded_until_they_open_again() {
    let app = |name: &str, windows: Vec<WindowKey>| DockItem {
        identity: Identity::Executable(format!("c:\\{name}.exe")),
        executable: Some(format!("c:\\{name}.exe")),
        windows,
        active: false,
        badge: Badge::Count(2),
        members: Vec::new(),
        letter: None,
        recent: false,
    };
    let pins = pins_of(&[Identity::Executable("c:\\pinned.exe".into())]);
    let none = WindowModel::default();
    // "web" still has a window somewhere (another virtual desktop).
    let open = WindowModel {
        generation: 1,
        windows: vec![record(3, Identity::Executable("c:\\web.exe".into()), false)],
        incomplete: None,
    };
    let mut recent = Vec::new();
    // A pin's last window closing leaves its launcher; only the unpinned app becomes recent.
    let before = vec![app("pinned", vec![key(1)]), app("mail", vec![key(2)])];
    let mut items = vec![app("pinned", Vec::new())];
    with_recent(&mut items, &mut recent, &before, &pins, &none);
    assert_eq!(items.len(), 2);
    assert!(items[1].recent && items[1].windows.is_empty());
    assert_eq!(items[1].badge, Badge::None);
    // Still open on another desktop: not closed.
    let mut items = Vec::new();
    let mut others = Vec::new();
    with_recent(
        &mut items,
        &mut others,
        &[app("web", vec![key(3)])],
        &pins,
        &open,
    );
    assert!(items.is_empty() && others.is_empty());
    // Newest first, at most RECENT; a reopened app leaves the list.
    for name in ["a", "b", "c"] {
        let mut items = vec![app("pinned", Vec::new())];
        with_recent(
            &mut items,
            &mut recent,
            &[app(name, vec![key(4)])],
            &pins,
            &none,
        );
    }
    let names: Vec<_> = recent
        .iter()
        .map(|r| r.executable.clone().unwrap())
        .collect();
    assert_eq!(names, ["c:\\c.exe", "c:\\b.exe", "c:\\a.exe"]);
    let mut items = vec![app("b", vec![key(5)])];
    with_recent(&mut items, &mut recent, &[], &pins, &none);
    assert_eq!(items.len(), 3);
    assert!(!items[0].recent && items[1..].iter().all(|item| item.recent));
    // Pinning one takes it off the list (it is a pin now).
    let pins = pins_of(&[Identity::Executable("c:\\c.exe".into())]);
    let mut items = Vec::new();
    with_recent(&mut items, &mut recent, &[], &pins, &none);
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].executable.as_deref(), Some("c:\\a.exe"));
}

fn pins_of(identities: &[Identity]) -> Pins {
    let mut pins = Pins::default();
    for identity in identities {
        pins.add(identity.clone()).unwrap();
    }
    pins
}

fn sample_model() -> WindowModel {
    WindowModel {
        generation: 1,
        windows: vec![
            record(9, Identity::Executable("c:\\9.exe".into()), false),
            record(3, Identity::Application("Contoso.Mail".into()), true),
            record(5, Identity::Executable("c:\\5.exe".into()), false),
            record(7, Identity::Unavailable(7), false),
        ],
        incomplete: None,
    }
}

#[test]
fn empty_pins_equal_todays_items() {
    let model = sample_model();
    assert_eq!(
        items_with_pins(&model, &Pins::default(), false),
        items(&model, false)
    );
    assert!(items_with_pins(&WindowModel::default(), &Pins::default(), false).is_empty());
}

#[test]
fn a_hidden_app_leaves_the_dock_and_comes_back() {
    let model = sample_model();
    let mut pins = Pins::default();
    assert!(pins.hide(Identity::Executable("c:\\9.exe".into())));
    let shown = items_with_pins(&model, &pins, false);
    assert_eq!(shown.len(), items(&model, false).len() - 1);
    assert!(
        shown
            .iter()
            .all(|item| item.executable.as_deref() != Some("c:\\9.exe"))
    );
    assert!(pins.unhide(0));
    assert_eq!(items_with_pins(&model, &pins, false), items(&model, false));
}

#[test]
fn merge_orders_pinned_first_then_running_in_stable_order() {
    let model = sample_model();
    let missing = Identity::Executable("c:\\gone.exe".into());
    let pinned = [
        Identity::Executable("c:\\9.exe".into()), // running, pinned
        missing.clone(),                          // pinned only
        Identity::Application("Contoso.Mail".into()),
    ];
    let merged = items_with_pins(&model, &pins_of(&pinned), false);
    let ids: Vec<_> = merged.iter().map(|i| i.identity.clone()).collect();
    // Pin order, then unpinned running (5.exe, Unavailable) in the old identity order.
    assert_eq!(
        ids,
        [
            pinned[0].clone(),
            missing,
            pinned[2].clone(),
            Identity::Executable("c:\\5.exe".into()),
            Identity::Unavailable(7)
        ]
    );
    assert_eq!(merged[0].windows, vec![key(9)]);
    assert!(merged[1].windows.is_empty() && !merged[1].active);
    assert_eq!(merged[1].executable.as_deref(), Some("c:\\gone.exe"));
    assert!(merged[2].active);
    // Stable: the same inputs give the same order, and a window churn does not reorder pins.
    assert_eq!(merged, items_with_pins(&model, &pins_of(&pinned), false));
    let mut fewer = sample_model();
    fewer.windows.retain(|w| w.key != key(9));
    let ids: Vec<_> = items_with_pins(&fewer, &pins_of(&pinned), false)
        .iter()
        .map(|i| i.identity.clone())
        .collect();
    assert_eq!(ids[..3], pinned);
}

#[test]
fn executable_pin_claims_a_group_that_gained_an_aumid() {
    let mut model = WindowModel::default();
    model
        .windows
        .push(record(4, Identity::Application("Vendor.App".into()), false));
    model.windows[0].executable = Some("c:\\vendor.exe".into());
    let merged = items_with_pins(
        &model,
        &pins_of(&[Identity::Executable("C:\\Vendor.exe".into())]),
        false,
    );
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].windows, vec![key(4)]);
    // An exact identity match wins and a group is claimed once.
    model.windows.push(record(
        6,
        Identity::Executable("c:\\vendor.exe".into()),
        false,
    ));
    let pins = pins_of(&[Identity::Executable("c:\\vendor.exe".into())]);
    let merged = items_with_pins(&model, &pins, false);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].windows, vec![key(6)]);
    assert_eq!(merged[1].windows, vec![key(4)]);
}

#[test]
fn desktop_filter_drops_other_desktop_windows_but_keeps_pins() {
    let mut model = sample_model();
    // 9.exe (pinned) and 5.exe live only on another desktop; Mail (3) and 7 are here.
    for window in &mut model.windows {
        window.current_desktop = !matches!(window.key.handle, 9 | 5);
    }
    let pin = Identity::Executable("c:\\9.exe".into());
    let pins = pins_of(std::slice::from_ref(&pin));
    let ids = |desktop_only| -> Vec<_> {
        items_with_pins(&model, &pins, desktop_only)
            .into_iter()
            .map(|item| (item.identity, item.windows.len()))
            .collect()
    };
    // Off: everything, pin first. On: the pin stays as a launcher (no windows), 5.exe is gone.
    assert_eq!(ids(false).len(), 4);
    assert_eq!(
        ids(true),
        [
            (pin, 0),
            (Identity::Application("Contoso.Mail".into()), 1),
            (Identity::Unavailable(7), 1)
        ]
    );
    // A group keeps the windows that are here: only the other desktop's one leaves.
    model.windows.push(record(
        8,
        Identity::Application("Contoso.Mail".into()),
        false,
    ));
    model.windows[4].current_desktop = false;
    let mail = items(&model, true)
        .into_iter()
        .find(|item| item.identity == Identity::Application("Contoso.Mail".into()))
        .unwrap();
    assert_eq!(mail.windows, vec![key(3)]);
    assert_eq!(items(&model, false).len(), 4);
}

#[test]
fn launcher_items_get_names_and_a_launch_action() {
    let pins = pins_of(&[
        Identity::Application("Contoso.Mail_abc!App".into()),
        Identity::Executable("c:\\tools\\edit.exe".into()),
    ]);
    let model = WindowModel::default();
    let merged = items_with_pins(&model, &pins, false);
    assert_eq!(
        action(&merged[0], None, None),
        Some(Action::Launch(
            "shell:AppsFolder\\Contoso.Mail_abc!App".into()
        ))
    );
    assert_eq!(
        action(&merged[1], Some(key(1)), None),
        Some(Action::Launch("c:\\tools\\edit.exe".into()))
    );
    assert!(!perform(Action::Launch("c:\\tools\\edit.exe".into()))); // S4 wires the launch
}

#[test]
fn failed_launches_merge_into_one_named_line() {
    let names = |list: &[&str]| list.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(launch_failure(&[]), None);
    assert_eq!(
        launch_failure(&names(&["Notes"])).as_deref(),
        Some("Couldn't open Notes.")
    );
    assert_eq!(
        launch_failure(&names(&["Notes", "Mail"])).as_deref(),
        Some("Couldn't open Notes and Mail.")
    );
    assert_eq!(
        launch_failure(&names(&["Notes", "Mail", "Paint"])).as_deref(),
        Some("Couldn't open Notes and 2 more.")
    );
    assert_eq!(
        launch_failure(&names(&[""])).as_deref(),
        Some("Couldn't open this app.")
    );
}

#[test]
fn a_click_on_an_app_in_front_with_several_windows_lists_them() {
    let item = |handles: &[usize]| DockItem {
        members: Vec::new(),
        letter: None,
        identity: Identity::Unavailable(0),
        executable: None,
        windows: handles.iter().map(|h| key(*h)).collect(),
        active: false,
        badge: Badge::None,
        recent: false,
    };
    assert!(lists_windows(&item(&[1, 2]), Some(key(2))));
    // Not in front, one window, or no window: the click acts as before.
    assert!(!lists_windows(&item(&[1, 2]), Some(key(8))));
    assert!(!lists_windows(&item(&[1, 2]), None));
    assert!(!lists_windows(&item(&[1]), Some(key(1))));
    assert!(!lists_windows(&item(&[]), None));
    // A folder slot keeps its own click.
    let mut folder = item(&[1, 2]);
    folder.members = vec![item(&[1, 2])];
    assert!(!lists_windows(&folder, Some(key(1))));
}

#[test]
fn a_middle_click_closes_only_a_lone_window_and_lists_several() {
    let item = |windows: &[usize]| DockItem {
        identity: Identity::Executable(r"c:\programs\ardia\ardia.exe".into()),
        windows: windows.iter().map(|&handle| key(handle)).collect(),
        members: Vec::new(),
        letter: None,
        executable: None,
        active: false,
        badge: Badge::None,
        recent: false,
    };
    let launch = Some(Middle::Launch(r"c:\programs\ardia\ardia.exe".into()));
    for windows in [&[][..], &[1], &[1, 2]] {
        assert_eq!(middle_click(&item(windows), MiddleClick::New), launch);
        assert_eq!(middle_click(&item(windows), MiddleClick::Nothing), None);
    }
    let close = |windows| middle_click(&item(windows), MiddleClick::Close);
    assert_eq!(close(&[]), None);
    assert_eq!(close(&[1]), Some(Middle::Close(key(1))));
    assert_eq!(close(&[1, 2]), Some(Middle::List));
    // A folder's windows belong to several apps.
    let mut folder = item(&[1]);
    folder.members = vec![item(&[1])];
    assert_eq!(middle_click(&folder, MiddleClick::Close), None);
}

#[test]
fn a_failed_activation_points_to_the_windows_taskbar() {
    let missing = WindowKey {
        handle: 0,
        process: 0,
    };
    assert_eq!(
        action_failure(Action::Activate(missing)),
        Some("Can't switch. Try the Windows taskbar.")
    );
    assert_eq!(
        action_failure(Action::Minimize(missing)),
        Some("Windows couldn't minimize this window.")
    );
}

#[test]
fn browser_tabs_do_not_set_the_dock_badge() {
    let id = Identity::Application("Ardia".into());
    let mut video = record(1, id.clone(), true);
    video.executable = Some(r"c:\programs\ardia\ardia.exe".into());
    video.title = "(68) Video - YouTube - Ardia".into();
    let mut other = record(2, id, false);
    other.executable.clone_from(&video.executable);
    other.title = "[4] Another tab - Ardia".into();
    let model = WindowModel {
        windows: vec![video, other],
        ..Default::default()
    };
    let group = &items(&model, false)[0];
    assert_eq!(group.windows, [key(1), key(2)]);
    assert_eq!(group.badge, Badge::None);
}

#[test]
fn a_separately_grouped_web_app_keeps_its_own_count() {
    let path = r"c:\programs\chrome.exe";
    let mut browser = record(1, Identity::Executable(path.into()), false);
    browser.executable = Some(path.into());
    browser.title = "(68) Video - YouTube - Google Chrome".into();
    let mut mail = record(2, Identity::Application("Chrome._crx_mail".into()), false);
    mail.executable = Some(path.into());
    mail.title = "(3) Inbox".into();
    let model = WindowModel {
        windows: vec![browser, mail],
        ..Default::default()
    };
    let groups = items(&model, false);
    assert_eq!(groups[0].badge, Badge::Count(3));
    assert_eq!(groups[1].badge, Badge::None);
}

#[test]
fn title_indicators_and_group_badges() {
    assert_eq!(title_badge("(3) Mail"), Badge::Count(3));
    assert_eq!(title_badge("Chat [2]"), Badge::Count(2));
    assert_eq!(title_badge("(99+) Chat"), Badge::Count(100));
    assert_eq!(title_badge("? Downloads"), Badge::Dot);
    for title in [
        "Mail (0)",
        "Report (2026) draft",
        "[abc] chat",
        "(3x) chat",
        "hello",
    ] {
        assert_eq!(title_badge(title), Badge::None, "{title}");
    }
    assert_eq!(title_badge("(999999999999) Mail"), Badge::Count(100));
    let id = Identity::Unavailable(1);
    let make = |handle, title: &str, current_desktop| WindowRecord {
        key: WindowKey { handle, process: 1 },
        title: title.into(),
        identity: id.clone(),
        executable: None,
        minimized: false,
        foreground: false,
        current_desktop,
        unlaunchable_id: None,
    };
    let model = WindowModel {
        windows: vec![make(1, "(3) A", true), make(2, "[7] B", false)],
        ..Default::default()
    };
    assert_eq!(items(&model, false)[0].badge, Badge::Count(7));
    assert_eq!(items(&model, true)[0].badge, Badge::Count(3));
}

#[test]
fn click_activates_cycles_and_minimizes_like_a_taskbar() {
    let item = |handles: &[usize]| DockItem {
        members: Vec::new(),
        letter: None,
        identity: Identity::Unavailable(0),
        executable: None,
        windows: handles.iter().map(|h| key(*h)).collect(),
        active: false,
        badge: Badge::None,
        recent: false,
    };
    assert_eq!(
        action(&item(&[1, 2]), Some(key(8)), None),
        Some(Action::Activate(key(1)))
    );
    assert_eq!(
        action(&item(&[1, 2]), None, None),
        Some(Action::Activate(key(1)))
    );
    assert_eq!(
        action(&item(&[1, 2, 3]), Some(key(3)), None),
        Some(Action::Activate(key(1)))
    );
    assert_eq!(
        action(&item(&[1]), Some(key(1)), None),
        Some(Action::Minimize(key(1)))
    );
    assert_eq!(action(&item(&[]), None, None), None);
    // A background group comes forward on the window its preview lists first; a stranger is ignored, and a
    // focused group still cycles.
    assert_eq!(
        action(&item(&[1, 2, 3]), None, Some(key(3))),
        Some(Action::Activate(key(3)))
    );
    assert_eq!(
        action(&item(&[1, 2, 3]), Some(key(8)), Some(key(9))),
        Some(Action::Activate(key(1)))
    );
    assert_eq!(
        action(&item(&[1, 2, 3]), Some(key(2)), Some(key(3))),
        Some(Action::Activate(key(3)))
    );
    // The wheel steps both ways and wraps; it never minimizes a lone window.
    let three = item(&[1, 2, 3]);
    assert_eq!(wheel_target(&three, Some(key(3)), true), Some(key(1)));
    assert_eq!(wheel_target(&three, Some(key(1)), false), Some(key(3)));
    assert_eq!(wheel_target(&three, Some(key(8)), false), Some(key(3)));
    assert_eq!(wheel_target(&three, None, true), Some(key(1)));
    assert_eq!(wheel_target(&item(&[1]), Some(key(1)), true), Some(key(1)));
    assert_eq!(wheel_target(&item(&[]), None, false), None);
}

#[test]
fn slot_hit_testing_matches_scaled_geometry_and_clipping() {
    // 150%: pad 12px, slot 84px. Three slots need 276px.
    assert_eq!(width_px(N, 3, 144), 276);
    assert_eq!(slot_at(11, 276, 144, 3), None);
    assert_eq!(slot_at(12, 276, 144, 3), Some(0));
    assert_eq!(slot_at(95, 276, 144, 3), Some(0));
    assert_eq!(slot_at(96, 276, 144, 3), Some(1));
    assert_eq!(slot_at(263, 276, 144, 3), Some(2));
    assert_eq!(slot_at(264, 276, 144, 3), None);
    // Work area narrower than the content: only fully visible slots are hit targets.
    assert_eq!(visible_slots(N, 200, 144, 3), 2);
    assert_eq!(slot_at(190, 200, 144, 3), None);
    assert_eq!(width_px(N, 0, 96), width_px(N, 1, 96));
}

#[test]
fn drag_starts_only_past_the_threshold_at_any_scale() {
    assert!(!drag_started(100, 105, 96) && drag_started(100, 106, 96));
    assert!(!drag_started(100, 95, 96) && drag_started(100, 94, 96));
    // 150%: 9 px.
    assert!(!drag_started(100, 108, 144) && drag_started(100, 109, 144));
    assert!(!drag_started(0, 0, 96));
}

#[test]
fn drop_index_uses_the_dock_slots_and_clamps_to_the_pins() {
    // 96 dpi: pad 8, slot 56; item i is slot i at x = 8 + 56 * i.
    let at = |x, slots, pins| drop_index(N, x, width_px(N, slots, 96), 96, slots, pins);
    // 4 pins among 7 slots (4 pins, 3 running): slots 0..=3 are pins.
    assert_eq!(at(8, 7, 4), Some(0));
    assert_eq!(at(8 + 56 * 2 + 55, 7, 4), Some(2));
    assert_eq!(at(8 + 56 * 3, 7, 4), Some(3));
    // Left of the bar, or beyond the pins: first and last pin.
    assert_eq!(at(-300, 7, 4), Some(0));
    assert_eq!(at(8 + 56 * 6, 7, 4), Some(3));
    assert_eq!(at(10_000, 7, 4), Some(3));
    // No pins: nothing to drop on.
    assert_eq!(at(70, 7, 0), None);
    // Clipped bar (width for 2 slots, so only 2 pins visible): the drop never lands on a hidden pin.
    assert_eq!(drop_index(N, 10_000, width_px(N, 2, 96), 96, 7, 4), Some(1));
    // Agrees with `slot_at`: the slot a click would hit is the slot a drop lands on.
    let width = width_px(N, 7, 96);
    for x in 0..width {
        if let Some(slot @ 0..=3) = slot_at(x, width, 96, 7) {
            assert_eq!(drop_index(N, x, width, 96, 7, 4), Some(slot), "x {x}");
        }
    }
    // 150%: pad 12, slot 84.
    assert_eq!(
        drop_index(N, 12 + 84 * 2, width_px(N, 5, 144), 144, 5, 3),
        Some(2)
    );
}

#[test]
fn a_drag_released_off_the_app_lane_has_no_drop() {
    // 96 dpi, no buttons but the pads: lane x 8..8 + 56 * 5, height 64.
    let width = width_px(N, 5, 96);
    let lane = |x, y| in_lane(N, (x, y), (width, 64), 96);
    assert!(lane(8, 0) && lane(width - 9, 63));
    // The empty room at either end of the lane is still the lane (it clamps to the first or last pin).
    assert!(lane(20, 32) && lane(width - 20, 32));
    // Above, below, left of or right of the bar: no drop.
    assert!(!lane(100, -1) && !lane(100, 64) && !lane(100, 500));
    assert!(!lane(7, 32) && !lane(width - 8, 32) && !lane(-300, 32) && !lane(10_000, 32));
    // Over the lead or tail buttons is not the lane either.
    let wide = Buttons::of([true; 8]);
    let width = width_px(wide, 5, 96);
    assert!(!in_lane(wide, (10, 32), (width, 64), 96));
    assert!(in_lane(wide, (width / 2, 32), (width, 64), 96));
    // A mirrored bar flips the columns.
    let rtl = Buttons { rtl: true, ..wide };
    assert!(in_lane(rtl, (width / 2, 32), (width, 64), 96));
    assert!(!in_lane(rtl, (width - 11, 32), (width, 64), 96));
    assert!(!in_lane(rtl, (10, 32), (width, 64), 96));
}

fn plain_item(id: &str) -> DockItem {
    DockItem {
        members: Vec::new(),
        letter: None,
        identity: Identity::Application(id.into()),
        executable: None,
        windows: Vec::new(),
        active: false,
        badge: Badge::None,
        recent: false,
    }
}

#[test]
fn only_a_plain_app_dropped_on_another_slots_middle_groups() {
    let mut folder = plain_item("F");
    folder.members = vec![plain_item("A"), plain_item("B")];
    let items = [plain_item("X"), plain_item("Y"), folder];
    let pins = pins_of(&[
        Identity::Application("X".into()),
        Identity::Application("Y".into()),
        Identity::Application("F".into()),
    ]);
    let kind = |drop, from| classify_drop(drop, from, &items, &pins);
    // Another slot's middle groups a plain app; its edge, its own slot, no drop and a stale index do not.
    assert_eq!(kind(Some((1, true)), 0), Some(DropKind::Group(1)));
    assert_eq!(kind(Some((1, false)), 0), Some(DropKind::Reorder(1)));
    assert_eq!(kind(Some((0, true)), 0), Some(DropKind::Reorder(0)));
    assert_eq!(kind(None, 0), None);
    assert_eq!(kind(Some((1, true)), 9), None);
    assert_eq!(kind(Some((9, true)), 0), None);
    // A folder only reorders: its drag never lights or commits a group.
    assert_eq!(kind(Some((1, true)), 2), Some(DropKind::Reorder(1)));
    // A plain app may still drop on a folder tile (it joins that folder).
    assert_eq!(kind(Some((2, true)), 0), Some(DropKind::Group(2)));
}

#[test]
fn the_folder_cue_and_the_release_share_one_eligibility() {
    let items = [plain_item("X"), plain_item("Y"), plain_item("Z")];
    let middle = Some((1, true));
    // At the pin limit a new target cannot join: refused with the notice, never a cue.
    let mut full = Pins::default();
    for n in 0..crate::pins::MAX_PINS - 1 {
        full.add(Identity::Application(format!("p{n}"))).unwrap();
    }
    full.add(Identity::Application("X".into())).unwrap();
    assert_eq!(
        classify_drop(middle, 0, &items, &full),
        Some(DropKind::Full)
    );
    // A dock item with no usable pin identity is refused quietly.
    let mut unusable = plain_item("U");
    unusable.identity = Identity::Unavailable(5);
    let pins = pins_of(&[Identity::Application("X".into())]);
    let with_unusable = [plain_item("X"), unusable, plain_item("Z")];
    assert_eq!(
        classify_drop(middle, 0, &with_unusable, &pins),
        Some(DropKind::Refused)
    );
    // Already together: refused quietly.
    let mut together = pins_of(&[
        Identity::Application("X".into()),
        Identity::Application("Y".into()),
    ]);
    assert!(together.group(
        &Identity::Application("X".into()),
        &Identity::Application("Y".into())
    ));
    assert_eq!(
        classify_drop(middle, 0, &items, &together),
        Some(DropKind::Refused)
    );
}

#[test]
fn a_release_must_be_inside_the_bar_in_both_axes() {
    assert!(in_bar((0, 0), (100, 64)) && in_bar((99, 63), (100, 64)));
    assert!(!in_bar((50, -1), (100, 64)) && !in_bar((50, 64), (100, 64)));
    assert!(!in_bar((-1, 10), (100, 64)) && !in_bar((100, 10), (100, 64)));
}

#[test]
fn a_click_needs_its_release_on_the_same_dock_and_item() {
    let item = plain_item;
    let items = [item("A"), item("B")];
    let slot = |n| Some(Hit::Slot(n));
    let press = Press::new(7, slot(0), &items);
    assert!(press.matches(7, slot(0), &items));
    // Another cell, another dock, no hit at all, or no press-time hit.
    assert!(!press.matches(7, slot(1), &items));
    assert!(!press.matches(8, slot(0), &items));
    assert!(!press.matches(7, None, &items));
    assert!(!Press::new(7, None, &items).matches(7, slot(0), &items));
    // The slot now holds another app (an item replaced between press and release).
    assert!(!press.matches(7, slot(0), &[item("B"), item("A")]));
    assert!(!press.matches(7, slot(0), &[]));
    // A button matches itself only.
    let button = Some(Hit::Button(Button::Start));
    let press = Press::new(7, button, &items);
    assert!(press.matches(7, button, &items));
    assert!(!press.matches(7, Some(Hit::Button(Button::Search)), &items));
}

#[test]
fn drag_shift_opens_the_gap_at_either_end_and_in_a_one_icon_dock() {
    // Holding item 1 of 4, gap at rest on 1: nothing moves.
    assert!((0..4).all(|i| drag_shift(1, 1.0, i) == 0.0));
    // Gap dragged right to 3: items 2 and 3 close left, item 0 stays.
    let to = |gap| [0, 2, 3].map(|i| drag_shift(1, gap, i));
    assert_eq!(to(3.0), [0.0, -1.0, -1.0]);
    // Gap dragged left to 0: item 0 steps right, the later items stay.
    assert_eq!(drag_shift(1, 0.0, 0), 1.0);
    assert_eq!(drag_shift(1, 0.0, 2), 0.0);
    // Halfway between slots is halfway shifted.
    assert_eq!(drag_shift(1, 1.5, 2), -0.5);
    // A one-icon dock has nothing to shift.
    assert_eq!(drag_shift(0, 0.0, 0), 0.0);
}

#[test]
fn pin_toggle_target_follows_the_claiming_pin() {
    let running = |identity, exe: &str| DockItem {
        members: Vec::new(),
        letter: None,
        identity,
        executable: Some(exe.into()),
        windows: vec![key(1)],
        active: false,
        badge: Badge::None,
        recent: false,
    };
    let aumid = running(Identity::Application("Vendor.App".into()), r"c:\vendor.exe");
    let mut pins = Pins::default();
    assert_eq!(pinned_as(&aumid, &pins), None);
    // An executable pin that claimed this group is the one to remove.
    pins.add(Identity::Executable(r"c:\vendor.exe".into()))
        .unwrap();
    assert_eq!(
        pinned_as(&aumid, &pins),
        Some(Identity::Executable(r"c:\vendor.exe".into()))
    );
    // The exact identity wins when both exist.
    pins.add(aumid.identity.clone()).unwrap();
    assert_eq!(pinned_as(&aumid, &pins), Some(aumid.identity.clone()));
    // A pin-only item and an unpinnable one.
    let gone = DockItem {
        members: Vec::new(),
        letter: None,
        identity: Identity::Application("Gone".into()),
        executable: None,
        windows: vec![],
        active: false,
        badge: Badge::None,
        recent: false,
    };
    assert_eq!(pinned_as(&gone, &pins), None);
    let unavailable = running(Identity::Unavailable(3), r"c:\other.exe");
    assert_eq!(pinned_as(&unavailable, &pins), None);
}

fn only(button: Button) -> Buttons {
    let mut on = [false; 8];
    on[button.index()] = true;
    Buttons::of(on)
}
const ALL: Buttons = Buttons::of([true; 8]);

#[test]
fn width_grows_by_each_button_and_none_keeps_the_old_dock() {
    let base = width_px(N, 3, 96);
    assert_eq!(base, PAD_DIPS * 2 + SLOT_DIPS * 3);
    // Lead buttons share one separator; the tail has one separator, the hidden-icons chevron and the strip.
    // A button beside a hairline reaches INNER_DIPS into its room.
    let sep = SEP_DIPS - INNER_DIPS;
    assert_eq!(width_px(only(Button::Start), 3, 96), base + BTN_DIPS + sep);
    assert_eq!(
        width_px(only(Button::TaskView), 3, 96),
        base + BTN_DIPS + sep
    );
    assert_eq!(width_px(only(Button::Tray), 3, 96), base + sep + BTN_DIPS);
    assert_eq!(
        width_px(only(Button::Desktop), 3, 96),
        base - PAD_DIPS + sep + STRIP_DIPS
    );
    assert_eq!(
        width_px(ALL, 3, 96),
        PAD_DIPS + 4 * BTN_DIPS + sep + SLOT_DIPS * 3 + sep + 3 * BTN_DIPS + GROUP_DIPS
            - 2 * INNER_DIPS
            + STRIP_DIPS
    );
    assert_eq!(
        Buttons::default().shown,
        [true, true, false, true, true, false, true, true]
    );
}

#[test]
fn cells_never_overlap_and_tile_the_dock_at_any_scale() {
    for dpi in [96, 120, 144, 192] {
        for mask in 0..256u32 {
            let b = Buttons::of(std::array::from_fn(|i| mask >> i & 1 == 1));
            let slots = 4;
            let width = width_px(b, slots, dpi);
            assert_eq!(cell_count(b, slots), slots + mask.count_ones() as usize);
            let mut end = 0;
            for index in 0..cell_count(b, slots) {
                let hit = cell(b, slots, index).unwrap();
                assert_eq!(cell_index(b, slots, hit), Some(index));
                let (left, w) = span(b, width, dpi, hit);
                assert!(left >= end && w > 0, "mask {mask} dpi {dpi} cell {index}");
                end = left + w;
                // The centre of every cell hits that cell.
                assert_eq!(hit_at(b, left + w / 2, width, dpi, slots), Some(hit));
            }
            assert!(end <= width);
            assert_eq!(cell(b, slots, cell_count(b, slots)), None);
        }
    }
}

#[test]
fn widgets_fit_in_order_and_hit_the_same_cells_in_both_directions() {
    for rtl in [false, true] {
        for dpi in [96, 120, 144, 192] {
            let all = Buttons {
                limits: true,
                moon: Some((84, true)),
                widgets: [true; 6],
                rtl,
                ..Buttons::NONE
            };
            for count in 0..=Button::WIDGETS.len() {
                let expected = Buttons {
                    widgets: std::array::from_fn(|index| index < count),
                    ..all
                };
                let width = width_px(expected, 1, dpi);
                let fitted = all.fit_widgets(width, dpi);
                assert_eq!(fitted, expected);
                for button in Button::WIDGETS[..count].iter().copied() {
                    let hit = Hit::Button(button);
                    let (left, size) = span(fitted, width, dpi, hit);
                    assert_eq!(hit_at(fitted, left + size / 2, width, dpi, 1), Some(hit));
                }
                assert_eq!(visible_slots(fitted, width, dpi, 1), 1);
            }
        }
    }
}

#[test]
fn a_program_is_pinned_beside_an_icon_and_opened_on_its_middle() {
    for rtl in [false, true] {
        for dpi in [96, 120, 192] {
            let buttons = Buttons {
                rtl,
                ..Buttons::default()
            };
            let width = width_px(buttons, 3, dpi);
            let (left, cell) = span(buttons, width, dpi, Hit::Slot(1));
            let gap = |x| gap_at(buttons, x, width, dpi, 1);
            assert_eq!(gap(left + cell / 2), None);
            let (first, last) = if rtl { (2, 1) } else { (1, 2) };
            assert_eq!(gap(left + 1), Some(first));
            assert_eq!(gap(left + cell - 1), Some(last));
            // The mark sits on that side of the icon.
            assert_eq!(gap_x(buttons, width, dpi, first), left);
            assert_eq!(gap_x(buttons, width, dpi, last), left + cell);
        }
    }
}

#[test]
fn dock_spacing_and_tiles_follow_the_four_dip_grid() {
    let sizes = [
        SLOT_DIPS,
        PAD_DIPS,
        ICON_DIPS,
        HEIGHT_DIPS,
        RADIUS_DIPS,
        BTN_DIPS,
        SEP_DIPS,
        GROUP_DIPS,
        INNER_DIPS,
        STRIP_DIPS,
        i32::from(TIMER_LONG_DIPS),
    ];
    for size in sizes.into_iter().chain(Button::WIDGETS.map(button_dips)) {
        assert_eq!(px(size, 96) % 4, 0);
    }
    assert_eq!((SEP_DIPS, GROUP_DIPS), (8, 8));
}

#[test]
fn a_widget_tile_is_as_wide_as_its_short_reading() {
    let dips = Button::WIDGETS.map(button_dips);
    assert_eq!(dips, [72, 124, 68, 76, BTN_DIPS, 88]);
    // The glyph-only System tile is a plain button; every reading tile has room for glyph and text.
    assert!(dips.iter().all(|&width| width >= BTN_DIPS));
    assert_eq!(button_width(Button::Weather, 192), 144);
}

#[test]
fn the_timer_tile_grows_from_nothing_to_its_reading_and_never_overshoots() {
    assert_eq!(timer_dips(false, 0.0), 0);
    assert_eq!(timer_dips(false, 1.0), TIMER_DIPS);
    assert_eq!(timer_dips(true, 1.0), TIMER_LONG_DIPS);
    assert_eq!(
        timer_dips(false, 1.06),
        TIMER_DIPS,
        "the pop's overshoot is clamped"
    );
    assert_eq!(timer_dips(false, -0.1), 0);
    assert!(timer_dips(true, 0.5) > timer_dips(false, 0.5));
    // The dock is as wide as its tile: each DIP the tile gains is a DIP the dock gains.
    for dpi in [96, 144] {
        let at = |dips| {
            let tile = Buttons {
                widgets: [false, false, false, false, false, true],
                timer_dips: dips,
                ..Buttons::NONE
            };
            width_px(tile, 1, dpi)
        };
        for dips in [TIMER_DIPS, TIMER_LONG_DIPS] {
            assert_eq!(at(dips) - at(0), px(i32::from(dips), dpi));
        }
    }
}

#[test]
fn a_dock_too_narrow_for_the_long_tile_never_admits_it() {
    let tile = Buttons {
        widgets: [false, false, false, false, false, true],
        timer_dips: 0,
        ..Buttons::NONE
    };
    // Room for the short tile, one DIP short of the long one: the fit counts the width it grows to.
    let room = width_px(
        Buttons {
            timer_dips: TIMER_DIPS,
            ..tile
        },
        1,
        96,
    );
    assert!(tile.fit_widgets(room, 96).widgets[5]);
    let long = Buttons {
        timer_full: TIMER_LONG_DIPS,
        ..tile
    };
    let fitted = long.fit_widgets(room, 96);
    assert!(
        !fitted.widgets[5],
        "dropped before it grows, so no slot is lost later"
    );
    assert_eq!(fitted.timer_dips, 0, "the animated width is kept");
    // Given the room it grows to, it stays through the whole growth.
    let wide = width_px(
        Buttons {
            timer_dips: TIMER_LONG_DIPS,
            ..tile
        },
        1,
        96,
    );
    for dips in [0, 40, TIMER_LONG_DIPS] {
        let step = Buttons {
            timer_dips: dips,
            ..long
        };
        assert!(step.fit_widgets(wide, 96).widgets[5]);
    }
}

#[test]
fn hit_testing_maps_buttons_slots_and_gaps() {
    // 96 dpi, Start + Search + hidden-icons chevron + strip, 2 slots: pad 8, buttons 52, room 4 (8 less the
    // button's inner 4), slots 56.
    let b = Buttons::of([true, true, false, true, false, false, true, false]);
    let width = width_px(b, 2, 96);
    let at = |x| hit_at(b, x, width, 96, 2);
    assert_eq!(at(7), None);
    assert_eq!(at(8), Some(Hit::Button(Button::Start)));
    assert_eq!(at(8 + 52), Some(Hit::Button(Button::Search)));
    assert_eq!(at(8 + 104), None); // the separator
    assert_eq!(at(8 + 104 + 3), None);
    assert_eq!(at(8 + 104 + 4), Some(Hit::Slot(0)));
    assert_eq!(at(8 + 104 + 4 + 56), Some(Hit::Slot(1)));
    assert_eq!(at(8 + 104 + 4 + 112), None); // the tail separator
    assert_eq!(at(8 + 104 + 4 + 112 + 4), Some(Hit::Button(Button::Tray)));
    assert_eq!(at(width - STRIP_DIPS - 52), Some(Hit::Button(Button::Tray)));
    assert_eq!(at(width - STRIP_DIPS), Some(Hit::Button(Button::Desktop)));
    assert_eq!(at(width - 1), Some(Hit::Button(Button::Desktop)));
    // Without a strip the chevron ends one pad from the edge.
    let b = only(Button::Tray);
    let width = width_px(b, 1, 96);
    assert_eq!(
        hit_at(b, width - 8 - 1, width, 96, 1),
        Some(Hit::Button(Button::Tray))
    );
    assert_eq!(hit_at(b, width - 1, width, 96, 1), None);
    // A narrow work area clips slots, never the buttons at either end.
    let b = ALL;
    let narrow = width_px(b, 1, 96) + 56;
    assert_eq!(visible_slots(b, narrow, 96, 5), 2);
    assert_eq!(
        hit_at(b, narrow - 1, narrow, 96, 5),
        Some(Hit::Button(Button::Desktop))
    );
    assert_eq!(
        hit_at(b, 8, narrow, 96, 5),
        Some(Hit::Button(Button::Start))
    );
}

#[test]
fn slot_centres_and_drops_follow_the_lead_buttons() {
    let b = Buttons::of([true, true, false, false, false, false, false, false]);
    // pad 8 + two buttons 104 + room 4 = 116; slot 1 centre = 116 + 56 + 28.
    let width = width_px(b, 6, 96);
    assert_eq!(
        center_x(1000, b, width, Hit::Slot(1), 96),
        1000 + 116 + 56 + 28
    );
    assert_eq!(center_x(1000, N, 0, Hit::Slot(0), 96), 1000 + 8 + 28);
    assert_eq!(drop_index(b, 116 + 56, width, 96, 6, 3), Some(1));
    assert_eq!(drop_index(b, 0, width, 96, 6, 3), Some(0));
    // A wide bar centres its slots: a drop reads the same shifted columns the icons are drawn in.
    let wide = Buttons { centre: 3, ..b };
    let room = width + 400;
    let shift = centre_px(wide, room, 96);
    assert!(shift > 0);
    assert_eq!(drop_index(wide, 116 + shift + 56, room, 96, 6, 3), Some(1));
}

#[test]
fn keys_follow_the_buttons() {
    assert_eq!(Button::Start.keys(), Some(&[VK_LWIN][..]));
    assert_eq!(Button::Search.keys(), Some(&[VK_LWIN, VK_S][..]));
    assert_eq!(Button::TaskView.keys(), Some(&[VK_LWIN, VK_TAB][..]));
    assert_eq!(Button::Desktop.keys(), Some(&[VK_LWIN, VK_D][..]));
    assert_eq!(Button::Quick.keys(), None);
    assert_eq!(Button::Tray.keys(), None);
    assert_eq!(Button::Notices.keys(), None, "opened through `anchored`");
    let keys: Vec<_> = Button::ALL.iter().map(|b| b.key()).collect();
    assert_eq!(
        keys,
        [
            "dbstart", "dbsearch", "dbtask", "dbdesk", "dbquick", "dbplaces", "dbtray", "dbnotify"
        ]
    );
}

fn mirrored(b: Buttons) -> Buttons {
    Buttons { rtl: true, ..b }
}

#[test]
fn a_mirrored_dock_is_the_exact_mirror_of_the_left_to_right_one() {
    for dpi in [96, 144, 192] {
        for mask in 0..256u32 {
            let ltr = Buttons::of(std::array::from_fn(|i| mask >> i & 1 == 1));
            let rtl = mirrored(ltr);
            let slots = 4;
            let width = width_px(ltr, slots, dpi);
            assert_eq!(width_px(rtl, slots, dpi), width);
            for index in 0..cell_count(ltr, slots) {
                let hit = cell(ltr, slots, index).unwrap();
                let (left, w) = span(ltr, width, dpi, hit);
                // The same cell sits at the opposite edge, and the first cell is now the rightmost.
                assert_eq!(span(rtl, width, dpi, hit), (width - left - w, w));
                assert_eq!(
                    hit_at(rtl, width - left - w / 2 - 1, width, dpi, slots),
                    Some(hit)
                );
            }
            for x in 0..width {
                assert_eq!(
                    hit_at(rtl, x, width, dpi, slots),
                    hit_at(ltr, width - 1 - x, width, dpi, slots),
                    "mask {mask} dpi {dpi} x {x}"
                );
                assert_eq!(
                    drop_index(rtl, x, width, dpi, slots, 3),
                    drop_index(ltr, width - 1 - x, width, dpi, slots, 3)
                );
            }
            let flipped = separators(ltr, width, dpi).map(|x| x.map(|x| width - x));
            assert_eq!(separators(rtl, width, dpi), flipped);
            assert_eq!(
                center_x(0, rtl, width, Hit::Slot(1), dpi),
                width - center_x(0, ltr, width, Hit::Slot(1), dpi)
            );
        }
    }
}

#[test]
fn a_hairline_marks_each_gap_between_tail_sets() {
    let mut shown = Buttons::default();
    shown.widgets[0] = true;
    let width = width_px(shown, 2, 96);
    let lines: Vec<i32> = group_lines(shown, width, 96).collect();
    let (quick, _) = span(shown, width, 96, Hit::Button(Button::Quick));
    assert_eq!(
        (lines.len(), lines[0]),
        (2, quick - (GROUP_DIPS - 2 * INNER_DIPS) / 2)
    );
}

#[test]
fn separators_sit_between_the_button_groups_and_the_slots() {
    let width = width_px(Buttons::default(), 2, 96);
    // Lead: pad 8 + two buttons 104 = 112; the last button reaches 4 into the 8 room, so the hairline is on its edge.
    let [lead, tail] = separators(Buttons::default(), width, 96);
    assert_eq!(lead, Some(8 + 104));
    // Tail: room 4, quick settings 52, hidden icons 52, notifications 52, the desktop control at the right edge.
    assert_eq!(tail, Some(width - (4 + 3 * 52 + STRIP_DIPS) + 4));
    // 12 from hairline to a centred 28 DIP glyph (52 cell) and to a 40 DIP icon (56 slot), on both sides.
    let (slot, _) = span(Buttons::default(), width, 96, Hit::Slot(0));
    let (quick, _) = span(Buttons::default(), width, 96, Hit::Button(Button::Quick));
    assert_eq!(lead.map(|x| slot + 8 - x), Some((BTN_DIPS - 28) / 2));
    assert_eq!(tail.map(|x| quick + (BTN_DIPS - 28) / 2 - x), Some(12));
    assert_eq!(separators(N, width, 96), [None, None]);
    assert_eq!(separators(only(Button::Start), width, 96)[1], None);
    assert_eq!(separators(only(Button::Desktop), width, 96)[0], None);
}

#[test]
fn a_narrow_bar_hides_the_last_slots() {
    let b = Buttons::default();
    let narrow = width_px(b, 4, 96) - 2 * px(SLOT_DIPS, 96);
    assert_eq!(visible_slots(b, narrow, 96, 4), 2);
}

#[test]
fn a_wide_bar_centres_its_slots_only_when_asked() {
    let b = Buttons::default();
    let wide = width_px(b, 3, 96) + 400;
    let left = span(b, wide, 96, Hit::Slot(0)).0;
    let centred = Buttons { centre: 3, ..b };
    let mid = span(centred, wide, 96, Hit::Slot(0)).0;
    assert_eq!(mid - left, 200);
    let (at, w) = span(centred, wide, 96, Hit::Slot(1));
    assert_eq!(hit_at(centred, at + w / 2, wide, 96, 3), Some(Hit::Slot(1)));
    // A dock exactly as wide as its slots does not move.
    let snug = width_px(b, 3, 96);
    assert_eq!(
        span(centred, snug, 96, Hit::Slot(0)).0,
        span(b, snug, 96, Hit::Slot(0)).0
    );
}

#[test]
fn keep_on_top_never_waits_for_a_window_that_hangs() {
    use std::{sync::mpsc::channel, time::Duration};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    let (made, window) = channel();
    let (release, held) = channel::<()>();
    let app = std::thread::spawn(move || {
        // SAFETY: a hidden window of a system class, destroyed on the thread that made it.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        made.send(window.0 as usize).unwrap();
        let _ = held.recv(); // no message is handled: the app hangs
        // SAFETY: see above.
        let _ = unsafe { DestroyWindow(window) };
    });
    let window = window.recv().unwrap();
    let (done, returned) = channel();
    let host = std::thread::spawn(move || {
        order(HWND(window as *mut _), true);
        done.send(()).unwrap();
    });
    let answered = returned.recv_timeout(Duration::from_secs(1));
    drop(release);
    app.join().unwrap();
    host.join().unwrap();
    assert!(answered.is_ok(), "the host waited for the hung window");
}

#[test]
fn saying_no_to_the_administrator_prompt_is_no_failure() {
    use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_FILE_NOT_FOUND};
    assert!(started(Ok(())));
    assert!(started(Err(ERROR_CANCELLED.into())));
    assert!(!started(Err(ERROR_FILE_NOT_FOUND.into())));
}
