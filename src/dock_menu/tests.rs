use super::*;

#[test]
fn a_week_row_click_names_its_day_and_skips_the_week_number() {
    let rect = Bounds {
        x: 26,
        y: 0,
        width: 252,
        height: 32,
    };
    let week = "\t\t1\t2\t3\t4\t5";
    assert_eq!(
        day_click(rect, 26 + 36 * 2 + 5, week, 96),
        Some(WidgetAction::Day(1))
    );
    assert_eq!(
        day_click(rect, 26 + 36 * 6 + 5, week, 96),
        Some(WidgetAction::Day(5))
    );
    assert_eq!(day_click(rect, 26 + 5, week, 96), None, "a blank cell");
    assert_eq!(day_click(rect, 30, "Mo\tTu\tWe\tTh\tFr\tSa\tSu", 96), None);
    // With week numbers the first 24 DIPs are the number; the seven days share 228.
    let numbered = "49\t30\t1\t2\t3\t4\t5\t6";
    assert_eq!(day_click(rect, 26 + 10, numbered, 96), None);
    assert_eq!(
        day_click(rect, 26 + 24 + 2, numbered, 96),
        Some(WidgetAction::Day(30))
    );
    assert_eq!(
        day_click(rect, 26 + 251, numbered, 96),
        Some(WidgetAction::Day(6))
    );
    assert_eq!(
        day_click(rect, 26 + 251, "\tMo\tTu\tWe\tTh\tFr\tSa\tSu", 96),
        None
    );
}

#[test]
fn a_month_change_mid_slide_keeps_the_slide_and_today_ends_it() {
    let rows = |text: &str| vec![(Item::CalendarWeek(None, 0, 0), text.to_owned())];
    let mut slide = WeekSlide::rest();
    let now = Instant::now();
    slide.start(|| rows("1\t2"), 1.0, now);
    assert!(slide.tween.running(now));
    // A second change: the in-between rows are never captured, the direction and the run stay.
    slide.start(
        || unreachable!("the running slide keeps its outgoing rows"),
        -1.0,
        now,
    );
    assert_eq!((&slide.rows, slide.dir), (&rows("1\t2"), 1.0));
    slide.cancel();
    assert!(!slide.tween.running(now));
    slide.start(|| rows("3\t4"), -1.0, now);
    assert_eq!((&slide.rows, slide.dir), (&rows("3\t4"), -1.0));
    assert!(slide.tween.running(now));
}

fn key_of(handle: usize) -> WindowKey {
    WindowKey {
        handle,
        process: handle as u32,
    }
}
fn exe(path: &str) -> Identity {
    Identity::Executable(path.into())
}
fn dock_item(identity: Identity, windows: &[usize]) -> DockItem {
    DockItem {
        members: Vec::new(),
        letter: None,
        executable: match &identity {
            Identity::Executable(path) => Some(path.clone()),
            _ => None,
        },
        identity,
        windows: windows.iter().map(|&h| key_of(h)).collect(),
        active: false,
        badge: crate::dock::Badge::None,
        recent: false,
    }
}
fn pinned(identity: &Identity) -> Pins {
    let mut pins = Pins::default();
    pins.add(identity.clone()).unwrap();
    pins
}

#[test]
fn windows_links_are_fixed_ordinary_shell_targets() {
    let rows: Vec<_> = WindowsLink::START
        .into_iter()
        .map(|link| (Item::WindowsLink(link).label(), link.details().1))
        .collect();
    assert_eq!(
        rows,
        [
            ("Windows settings", "ms-settings:"),
            ("Installed apps", "ms-settings:appsfeatures"),
            ("System", "ms-settings:about"),
            ("Network settings", "ms-settings:network"),
            ("Power and battery", "ms-settings:powersleep"),
            ("File Explorer", "explorer.exe"),
            ("Task Manager", "taskmgr.exe"),
            ("Copy text from screen", ""),
        ]
    );
}

#[test]
fn windows_links_stay_above_the_clicked_start_on_its_monitor() {
    for dpi in [96, 144, 192] {
        for rtl in [false, true] {
            for work in [
                Bounds {
                    x: -1920,
                    y: 80,
                    width: 1920,
                    height: 1080,
                },
                Bounds {
                    x: 1920,
                    y: -200,
                    width: 1920,
                    height: 1080,
                },
            ] {
                let buttons = dock::Buttons {
                    rtl,
                    charge: Some((82, true)),
                    ..dock::Buttons::default()
                };
                let width = dock::width_px(buttons, 3, dpi);
                for x in [
                    work.x,
                    work.x + (work.width - width) / 2,
                    work.x + work.width - width,
                ] {
                    let dock = Bounds {
                        x,
                        y: work.y + work.height - dock::px(64, dpi),
                        width,
                        height: dock::px(64, dpi),
                    };
                    let (left, cell) =
                        dock::span(buttons, width, dpi, dock::Hit::Button(dock::Button::Start));
                    let anchor = dock.x + left + cell / 2;
                    let size = (dock::px(266, dpi), dock::px(300, dpi));
                    let popup = place(anchor, dock, work, size);
                    assert_eq!(popup.y + popup.height, dock.y);
                    assert!(popup.x >= work.x && popup.x + popup.width <= work.x + work.width);
                    assert!(popup.y >= work.y);
                    if (work.x + size.0 / 2..=work.x + work.width - size.0 / 2).contains(&anchor) {
                        assert_eq!(popup.x + popup.width / 2, anchor);
                    }
                }
            }
        }
    }
}

#[test]
fn actions_follow_what_the_slot_is() {
    let app = exe(r"c:\app.exe");
    let none = Pins::default();
    // Running (2 windows), unpinned: setup rows first, Close all windows last.
    let running2 = dock_item(app.clone(), &[1, 2]);
    assert_eq!(
        items(&running2, &none, true),
        [
            Item::NewInstance,
            Item::OpenFileLocation,
            Item::Pin,
            Item::Group,
            Item::Hide,
            Item::CloseAll,
        ]
    );
    // Running (1 window), unpinned: Close is still last.
    let running1 = dock_item(app.clone(), &[1]);
    assert_eq!(
        items(&running1, &none, true),
        [
            Item::NewInstance,
            Item::OpenFileLocation,
            Item::OnTop(key_of(1)),
            Item::Pin,
            Item::Group,
            Item::Hide,
            Item::Close(key_of(1)),
        ]
    );
    // Add to folder is left out when no other app can take it.
    assert!(!items(&running1, &none, false).contains(&Item::Group));
    // Running (2 windows) and pinned: Unpin replaces Pin, and there is no Hide.
    assert_eq!(
        items(&running2, &pinned(&app), true),
        [
            Item::NewInstance,
            Item::OpenFileLocation,
            Item::Unpin,
            Item::Group,
            Item::CloseAll,
        ]
    );
    // A pinned app that is not running has no window to close.
    let idle = dock_item(app.clone(), &[]);
    assert_eq!(
        items(&idle, &pinned(&app), true),
        [
            Item::NewInstance,
            Item::OpenFileLocation,
            Item::Unpin,
            Item::Group
        ]
    );
    // A packaged app launches through its AUMID; one with no usable identity can only close.
    let packaged = dock_item(Identity::Application("Contoso.Mail!App".into()), &[3]);
    assert_eq!(
        items(&packaged, &none, true),
        [
            Item::NewInstance,
            Item::OnTop(key_of(3)),
            Item::Pin,
            Item::Group,
            Item::Hide,
            Item::Close(key_of(3)),
        ]
    );
    let unknown = dock_item(Identity::Unavailable(9), &[9]);
    assert_eq!(
        items(&unknown, &none, true),
        [Item::OnTop(key_of(9)), Item::Close(key_of(9))]
    );
}

#[test]
fn a_window_offers_only_what_its_state_allows() {
    let key = key_of(1);
    let normal = dock::WindowState {
        can_minimize: true,
        can_maximize: true,
        can_move: true,
        ..Default::default()
    };
    assert_eq!(
        state_items(key, normal),
        [Item::Minimize(key), Item::Maximize(key), Item::MoveOn(key)]
    );
    let maximized = dock::WindowState {
        maximized: true,
        ..normal
    };
    assert_eq!(
        state_items(key, maximized),
        [Item::Minimize(key), Item::Restore(key), Item::MoveOn(key)]
    );
    let minimized = dock::WindowState {
        minimized: true,
        ..normal
    };
    assert_eq!(
        state_items(key, minimized),
        [Item::Restore(key), Item::MoveOn(key)]
    );
    // A fixed dialog on the only display.
    assert_eq!(state_items(key, dock::WindowState::default()), []);
    assert_eq!(
        preview_items(key),
        [Item::Title, Item::OnTop(key), Item::Close(key)]
    );
}

#[test]
fn file_location_only_for_absolute_local_looking_exes() {
    let yes = |identity: Identity| file_location(&identity).is_some();
    assert!(yes(exe(r"C:\Tools\Edit.EXE")));
    assert!(!yes(exe(r"\\server\share\a.exe")));
    assert!(!yes(exe(r"tools\a.exe")));
    assert!(!yes(exe(r"c:\tools\readme.txt")));
    assert!(!yes(Identity::Application("Contoso.Mail!App".into())));
    assert!(!yes(Identity::Unavailable(4)));
    // A folder member keeps the folder actions only: no file location.
    let first = exe(r"c:\first.exe");
    let mut pins = Pins::default();
    pins.group(&first, &exe(r"c:\second.exe"));
    let member = dock_item(first, &[1]);
    assert!(!items(&member, &pins, true).contains(&Item::OpenFileLocation));
}

#[test]
fn folder_and_member_menus_keep_their_own_targets() {
    let first = exe(r"c:\first.exe");
    let second = exe(r"c:\second.exe");
    let mut pins = Pins::default();
    pins.group(&first, &second);
    let member = dock_item(first.clone(), &[1]);
    let mut folder = member.clone();
    folder.members = vec![member.clone(), dock_item(second, &[])];
    assert_eq!(
        items(&folder, &pins, true),
        [Item::OpenFolder, Item::Rename, Item::Dissolve]
    );
    // A routine's page stays while its slot does, whatever its rows say.
    let mut routine = Pins::default();
    let night = routine.add_routine().unwrap();
    let tile = DockItem::idle(night.clone());
    let own = items(&tile, &routine, true);
    assert_eq!(own[0], Item::Routine(RoutineRow::Run));
    let page = [
        Item::Routine(RoutineRow::Back(Step::Volume)),
        Item::Level(4, false),
    ];
    for shown in [&own[..], &page[..]] {
        assert!(describes(&night, shown, &[], Some(&tile), &routine));
        assert!(!describes(&night, shown, &[], Some(&member), &routine));
    }
    let shown = items(&member, &pins, true);
    assert!(shown.contains(&Item::RemoveMember));
    assert!(describes(
        &first,
        &shown,
        &member.windows,
        Some(&folder),
        &pins
    ));
    assert!(describes(
        &first,
        &shown,
        &member.windows,
        Some(&member),
        &pins
    ));
    assert!(describes(
        &first,
        &[Item::Label, Item::SaveName],
        &[],
        Some(&folder),
        &pins
    ));
    assert!(!describes(
        &exe(r"c:\other.exe"),
        &shown,
        &member.windows,
        Some(&folder),
        &pins
    ));
}

#[test]
fn a_tall_card_shrinks_to_the_work_area_and_a_roomy_one_stays() {
    let mut items = vec![Item::Month(false)];
    items.extend([Item::CalendarWeek(None, 0, 0); 7]); // the weekday row and six weeks
    let work = |height| Bounds {
        x: 0,
        y: 0,
        width: 1280,
        height,
    };
    assert!(card::layout(192, &items).0.1 > 600); // 200% on a 600 px work area overflows
    let fit = fit_dpi(192, work(600), &items);
    assert!(fit < 192 && card::layout(fit, &items).0.1 <= 600);
    assert_eq!(fit_dpi(192, work(2000), &items), 192);
    assert_eq!(fit_dpi(192, work(10), &[Item::Label]), 192); // a plain list scrolls instead
}

#[test]
fn every_widget_card_and_the_moon_list_fit_a_short_or_a_narrow_work_area_at_each_scale() {
    use crate::weather::Icon;
    let weather = vec![
        Item::Hero(Icon::Clear),
        Item::Note,
        Item::Note,
        Item::Hours,
        Item::Refresh(false),
    ];
    // The tallest Calendar: the bar, the weeks, a picked day with five reminders and its button.
    let calendar = [
        vec![Item::Month(false)],
        vec![Item::CalendarWeek(None, 0, 0); 7],
        vec![Item::Head],
        vec![Item::Pair; 5],
        vec![
            Item::Widget(WidgetAction::RemindDay),
            Item::Widget(WidgetAction::CalendarDates),
        ],
    ]
    .concat();
    let prayer = [vec![Item::Head, Item::Wait(500)], vec![Item::Slot(1); 5]].concat();
    let water = vec![
        Item::Head,
        Item::Glass(3, 8),
        Item::Note,
        Item::Widget(WidgetAction::WaterAdd),
        Item::Widget(WidgetAction::WaterRemove),
    ];
    let system = [
        vec![Item::Head],
        vec![Item::Meter(Some(5)); 3],
        vec![Item::Pair],
    ]
    .concat();
    let timer = vec![
        Item::Head,
        Item::Ring(500, false),
        Item::Widget(WidgetAction::TimerPause),
        Item::Widget(WidgetAction::TimerExtend),
    ];
    let no_city = vec![Item::Head, Item::Note, Item::Widget(WidgetAction::SetCity)];
    let moon = [vec![Item::Moon(40, true)], vec![Item::Pair; 5]].concat();
    let works = [(1280, 600), (600, 1600), (600, 600)].map(|(width, height)| Bounds {
        x: 0,
        y: 0,
        width,
        height,
    });
    for items in [
        weather, calendar, prayer, water, system, timer, no_city, moon,
    ] {
        for dpi in [96, 120, 144, 192] {
            for work in works {
                let fit = fit_dpi(dpi, work, &items);
                let rows = visible_rows(fit, work, &items);
                let ((width, height), _) = popup_layout(fit, rows, &items);
                assert!(
                    width <= work.width && height <= work.height && rows == items.len(),
                    "{:?} at {dpi} in {}x{}",
                    items[0],
                    work.width,
                    work.height
                );
            }
        }
    }
}

#[test]
fn a_card_fits_the_space_above_its_dock_not_the_whole_work_area() {
    let work = Bounds {
        x: 0,
        y: 0,
        width: 1280,
        height: 600,
    };
    let items = [
        vec![Item::Month(false)],
        vec![Item::CalendarWeek(None, 0, 0); 7],
    ]
    .concat();
    for dpi in [96, 120, 144, 192] {
        // A dock 64 DIP tall on the bottom edge, and a taller one with room only for half the screen.
        for dock_top in [600 - dock::px(64, dpi), 300] {
            let dock = Bounds {
                y: dock_top,
                height: 600 - dock_top,
                ..work
            };
            let above = room(work, dock, None);
            assert_eq!(above.height, dock_top);
            let fit = fit_dpi(dpi, above, &items);
            let (size, _) = popup_layout(fit, items.len(), &items);
            assert!(size.1 <= dock_top, "{dpi} dpi, dock at {dock_top}");
            let bounds = place(640, dock, work, size);
            assert!(bounds.y >= work.y && bounds.y + bounds.height <= dock_top);
        }
    }
    // Below a notch, or with no room above, the whole work area stays the limit.
    assert_eq!(room(work, work, None).height, 600);
    assert_eq!(room(work, Bounds { y: 300, ..work }, Some(40)).height, 600);
}

#[test]
fn only_refresh_and_set_city_need_a_press_and_a_release_on_the_same_button() {
    assert!(recovery(Item::Refresh(false)) && recovery(Item::Widget(WidgetAction::SetCity)));
    assert!(
        !recovery(Item::Refresh(true)),
        "a busy Refresh is not a button"
    );
    assert!(!recovery(Item::Widget(WidgetAction::WaterAdd)) && !recovery(Item::Note));
}

#[test]
fn limits_keeps_refresh_visible_on_a_short_high_dpi_screen() {
    let mut items = vec![Item::Limit(50); 9];
    items.push(Item::Refresh(false));
    let work = Bounds {
        x: 0,
        y: 0,
        width: 1280,
        height: 600,
    };
    assert!(visible_rows(192, work, &items) < items.len());
    let fit = fit_dpi(192, work, &items);
    assert_eq!(visible_rows(fit, work, &items), items.len());
    let roomy = Bounds {
        height: 2000,
        ..work
    };
    assert_eq!(fit_dpi(192, roomy, &items), 192);
}

#[test]
fn a_short_card_shrinks_to_a_narrow_work_area() {
    let items = [Item::Head, Item::Widget(WidgetAction::WaterAdd)];
    let work = Bounds {
        x: 0,
        y: 0,
        width: 600,
        height: 1600,
    };
    assert!(card::layout(192, &items).0.0 > 600); // 200% on a 600 px wide portrait screen overflows
    let fit = fit_dpi(192, work, &items);
    assert!(fit < 192 && card::layout(fit, &items).0.0 <= 600);
}

#[test]
fn large_folders_fit_the_work_area_at_each_scale() {
    for dpi in [96, 120, 144, 192] {
        let work = Bounds {
            x: -1920,
            y: -100,
            width: 1920,
            height: 1080,
        };
        let files = vec![Item::Label; crate::pins::MAX_PINS + 1];
        let count = visible_rows(dpi, work, &files);
        let (size, _) = list_layout(dpi, count);
        assert!(count > 0 && count <= crate::pins::MAX_PINS + 1);
        assert!(size.1 <= work.height);
        let dock = Bounds {
            y: work.y + work.height - dock::px(64, dpi),
            ..work
        };
        let bounds = place(-100, dock, work, size);
        assert!(bounds.y >= work.y && bounds.y + bounds.height <= work.y + work.height);
    }
}

#[test]
fn the_menu_sits_above_the_slot_inside_the_work_area() {
    let work = Bounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };
    let dock = Bounds {
        x: 700,
        y: 950,
        width: 400,
        height: 64,
    };
    let size = (266, 120);
    let at = |slot_x| place(slot_x, dock, work, size);
    let middle = at(900);
    assert_eq!((middle.x, middle.y), (900 - 133, 950 - 120));
    assert_eq!((middle.width, middle.height), size);
    // Clamped to the work area at both ends, and to its top when the dock leaves no room.
    assert_eq!(at(5).x, 0);
    assert_eq!(at(1915).x, 1920 - 266);
    assert_eq!(place(900, Bounds { y: 60, ..dock }, work, size).y, 0);
    // A work area narrower than the menu pins it to the left edge.
    let narrow = Bounds { width: 100, ..work };
    assert_eq!(place(50, dock, narrow, size).x, 0);
}

#[test]
fn the_app_menu_opens_below_the_notch_inside_the_work_area() {
    let work = Bounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };
    let size = (266, 90);
    let at = |x, bottom| place_below(x, bottom, work, size);
    assert_eq!((at(960, 36).x, at(960, 36).y), (960 - 133, 36));
    assert_eq!(at(5, 36).x, 0);
    assert_eq!(at(1915, 36).x, 1920 - 266);
    assert_eq!(at(960, 1030).y, 1040 - 90, "kept on screen");
    assert_eq!(APP_ITEMS, [Item::Settings, Item::Quit]);
    assert!(APP_ITEMS.iter().all(|item| !item.label().is_empty()));
}

#[test]
fn the_qr_card_hangs_under_its_own_notch_on_its_own_monitor() {
    // A second monitor to the left of the primary, at 150%.
    let work = Bounds {
        x: -2560,
        y: 0,
        width: 2560,
        height: 1400,
    };
    let notch = Bounds {
        x: -1500,
        y: 0,
        width: 440,
        height: 300,
    };
    let owner = HWND(7 as _);
    let spec = qr_card(owner, notch, 45, work, 144, "a b\n1".into());
    assert_eq!(spec.dock, owner, "the right-clicked notch owns the card");
    assert_eq!(
        (spec.items.as_slice(), spec.slot),
        ([Item::Qr].as_slice(), APP)
    );
    assert_eq!(
        popup_layout(96, 1, &spec.items).1.height,
        294,
        "the QR spec's 278 card plus the list pad of 8 on each side"
    );
    let size = popup_layout(spec.dpi, 1, &spec.items).0;
    let at = place_below(spec.x, spec.below.unwrap_or_default(), spec.work, size);
    assert_eq!(
        at.x + at.width / 2,
        notch.x + notch.width / 2,
        "centred on the notch"
    );
    assert_eq!(at.y, 45, "its window top on the collapsed pill");
    assert!(at.x >= work.x && at.x + at.width <= work.x + work.width);
    let edge = qr_card(
        owner,
        Bounds {
            x: -2560,
            width: 40,
            ..notch
        },
        45,
        work,
        144,
        String::new(),
    );
    assert_eq!(
        place_below(edge.x, 45, work, size).x,
        work.x,
        "kept on its monitor"
    );
    // The card is read-only: no row lifts or chooses, and the menu row names its action.
    assert_eq!(Item::ShowQr.label(), "Show QR code");
    assert_eq!(Item::Qr.label(), "");
}

#[test]
fn the_menu_ends_when_its_slot_no_longer_matches() {
    let app = exe(r"c:\app.exe");
    let pins = Pins::default();
    let shown = items(&dock_item(app.clone(), &[1]), &pins, true);
    let same = dock_item(app.clone(), &[1]);
    let expanded = dock_item(app.clone(), &[1, 7]);
    let replaced = dock_item(app.clone(), &[7]);
    assert!(!describes(
        &app,
        &shown,
        &[key_of(1)],
        Some(&expanded),
        &pins
    ));
    assert!(!describes(
        &app,
        &shown,
        &[key_of(1)],
        Some(&replaced),
        &pins
    ));
    assert!(describes(&app, &shown, &[key_of(1)], Some(&same), &pins));
    assert!(!describes(&app, &shown, &[key_of(1)], None, &pins));
    // The app's jump list above the actions neither ends the menu nor keeps it.
    let rows = jump_rows(&crate::jump::Jump {
        files: vec![("a.txt".into(), r"c:\a.txt".into())],
        tasks: vec![crate::jump::Task {
            title: "New tab".into(),
            program: r"c:\app.exe".into(),
            arguments: "--new".into(),
            admin: false,
        }],
        program: Some(r"c:\app.exe".into()),
    });
    let mut listed: Vec<_> = rows.iter().map(|(item, _)| *item).collect();
    assert_eq!(listed, [Item::File(0), Item::Task(0), Item::RunAdmin]);
    listed.extend_from_slice(&shown);
    assert!(describes(&app, &listed, &[key_of(1)], Some(&same), &pins));
    assert!(!describes(
        &app,
        &listed,
        &[key_of(1)],
        Some(&replaced),
        &pins
    ));
    let other = dock_item(exe(r"c:\other.exe"), &[1]);
    assert!(!describes(&app, &shown, &[key_of(1)], Some(&other), &pins));
    let closed = dock_item(app.clone(), &[]);
    assert!(!describes(&app, &shown, &[key_of(1)], Some(&closed), &pins));
    assert!(!describes(
        &app,
        &shown,
        &[key_of(1)],
        Some(&same),
        &pinned(&app)
    ));
}

#[test]
fn a_close_all_menu_expires_when_the_group_changes_but_keeps_multiple_windows() {
    let app = exe(r"c:\app.exe");
    let pins = Pins::default();
    let original = dock_item(app.clone(), &[1, 2]);
    let shown = items(&original, &pins, true);
    let expanded = dock_item(app.clone(), &[1, 2, 3]);
    let replaced = dock_item(app.clone(), &[1, 3]);
    for changed in [&expanded, &replaced] {
        assert_eq!(shown, items(changed, &pins, true));
        assert!(!describes(
            &app,
            &shown,
            &original.windows,
            Some(changed),
            &pins
        ));
    }
    assert!(describes(
        &app,
        &shown,
        &original.windows,
        Some(&original),
        &pins
    ));
}

#[test]
fn command_rows_fit_the_panel_without_overlapping() {
    let items = [
        Item::QuickTile(Quick::WiFi, true, true),
        Item::QuickTile(Quick::Bluetooth, false, false),
        Item::QuickTile(Quick::Airplane, false, false),
        Item::Level(40, false),
        Item::Quick(Quick::Sleep),
    ];
    for dpi in [96, 144, 192] {
        let (_, panel) = popup_layout(dpi, items.len(), &items);
        let [left, right, next, level, last] = command::rects(dpi, panel, &items, false)
            .try_into()
            .expect("one rectangle per row");
        assert!(left.x + left.width < right.x);
        assert_eq!(left.y, right.y);
        assert!(left.y + left.height < next.y);
        assert!(next.y + next.height < level.y);
        assert!(level.y + level.height < last.y);
        assert!(last.y + last.height <= panel.y + panel.height);
    }
}

#[test]
fn rows_show_their_title_and_other_rows_their_label() {
    let items = [Item::File(0), Item::Close(key_of(4))];
    let titles = vec!["Report".to_string()];
    assert_eq!(row_label(&items, &titles, 0), "Report");
    // No title for the row (a fixed-label menu): the action's own label.
    assert_eq!(row_label(&items, &titles, 1), "Close window");
    assert_eq!(row_label(&items, &[], 0), "File");
}

#[test]
fn an_action_menu_parts_its_groups_and_heads_its_recent_files() {
    let items = [
        Item::Title,
        Item::File(0),
        Item::NewInstance,
        Item::OpenFileLocation,
        Item::Unpin,
        Item::Group,
    ];
    assert_eq!(drops(96, &items, items.len()), [0, 26, 34, 34, 42, 42]);
    // A menu that has to scroll, and a list of files, keep their rows together.
    assert_eq!(drops(96, &items, 3), [0; 3]);
    assert_eq!(drops(96, &[Item::File(0), Item::Member(1)], 2), [0; 2]);
}

/// `design/ease`, picture 7: the title is 32 high over rows of 36, and what is about the whole dock stands apart.
#[test]
fn a_buttons_menu_says_what_it_is_over_its_page_and_hide() {
    use WindowsLink as W;
    let search = [
        Item::Title,
        Item::WindowsLink(W::Search),
        Item::HideButton(Button::Search),
        Item::HideDock,
        Item::Settings,
        Item::Quit,
    ];
    assert_eq!(button_items(Button::Search, true), search);
    let (_, panel) = popup_layout(96, search.len(), &search);
    let titles = search.map(|item| match item {
        Item::Title => "Search".to_owned(),
        Item::HideDock => "Hide dock\tCtrl+Alt+D".to_owned(),
        _ => item.label().to_owned(),
    });
    let rows = list_rows(&Shown {
        items: &search,
        titles: &titles,
        icons: &[],
        offset: 0,
        visible: search.len(),
        dpi: 96,
        panel,
        cards: None,
        flow: None,
    });
    let place = |row: &ListRow| (row.rect.y - panel.y, row.rect.height);
    let places: Vec<_> = rows.iter().map(place).collect();
    assert_eq!(places[..3], [(8, 32), (40, 36), (76, 36)]);
    assert_eq!(places[3..], [(120, 36), (156, 36), (192, 36)]);
    assert_eq!(panel.height, 236);
    assert_eq!((rows[0].name, rows[0].detail), ("Search", None));
    assert_eq!((rows[2].name, rows[2].detail), ("Hide this button", None));
    assert_eq!(
        (rows[3].name, rows[3].detail),
        ("Hide dock", Some("Ctrl+Alt+D"))
    );
    // The status button leads to Windows' page for each thing it shows.
    let status = button_items(Button::Quick, true);
    let pages = [W::Network, W::Sound, W::Display, W::Power].map(Item::WindowsLink);
    assert_eq!(status[1..5], pages);
    // One without a switch in Settings or a page of Windows, and one without only the page.
    let limits = button_items(Button::Limits, false);
    assert_eq!(limits[1..], search[3..]);
    let water = button_items(Button::Water, true);
    assert_eq!(water[1..2], [Item::HideButton(Button::Water)]);
    // Start lists the Windows tools instead.
    let start = button_items(Button::Start, true);
    assert_eq!(start.len(), 1 + W::START.len());
    assert_eq!(start[1], Item::WindowsLink(W::Settings));
}

/// The menus, drawn for review beside their design (`ROQA_STILLS`).
#[test]
fn the_action_menus_are_drawn() {
    use crate::{graphics, theme::Theme};
    const DPI: u32 = 192;
    let app = [
        (Item::Title, "Notepad"),
        (Item::File(0), "Shopping list.txt"),
        (Item::File(1), "Meeting notes.txt"),
        (Item::NewInstance, ""),
        (Item::RunAdmin, ""),
        (Item::OpenFileLocation, ""),
        (Item::Pin, ""),
        (Item::Group, ""),
        (Item::Hide, ""),
    ];
    const HIDE_DOCK: &str = "Hide dock\tCtrl+Alt+D";
    let button = |button: Button, title: &'static str| -> Vec<(Item, &str)> {
        let words = |item| match item {
            Item::Title => title,
            Item::HideDock => HIDE_DOCK,
            _ => "",
        };
        let rows = button_items(button, true).into_iter();
        rows.map(|item| (item, words(item))).collect()
    };
    let start = button(Button::Start, "Start");
    let status = button(Button::Quick, Button::Quick.name());
    let bell = button(Button::Notices, "Notifications");
    let ledger = [
        (Item::Title, "Ledger"),
        (Item::NewInstance, ""),
        (Item::Pin, ""),
        (Item::Hide, ""),
    ];
    let dock = [
        (Item::PinDownloads, ""),
        (Item::Routine(RoutineRow::New), ""),
        (Item::HideDock, HIDE_DOCK),
        (Item::Settings, ""),
        (Item::Quit, ""),
    ];
    for (name, rows) in [
        ("app", &app[..]),
        ("start", &start),
        ("dock", &dock),
        ("status", &status),
        ("notifications", &bell),
        ("ledger", &ledger),
    ] {
        let items: Vec<Item> = rows.iter().map(|row| row.0).collect();
        let titles: Vec<String> = rows
            .iter()
            .map(|&(item, title)| {
                if title.is_empty() {
                    item.label().into()
                } else {
                    title.into()
                }
            })
            .collect();
        let (size, panel) = popup_layout(DPI, items.len(), &items);
        let rows = list_rows(&Shown {
            items: &items,
            titles: &titles,
            icons: &[],
            offset: 0,
            visible: items.len(),
            dpi: DPI,
            panel,
            cards: None,
            flow: None,
        });
        let scene = graphics::ListScene {
            card: false,
            command: false,
            reveal: 1.0,
            dpi: DPI,
            panel,
            rows: &rows,
            hover: Some(2),
            water: (
                0.0,
                crate::graphics::Readings::default().wave(Instant::now()),
            ),
            weeks: None,
        };
        for theme in [Theme::Classic, Theme::Light] {
            let p = theme.palette();
            graphics::stills::offscreen((size.0 as u32, size.1 as u32), &p, |context, body| {
                graphics::list_rows(context, body, &scene, &p)
            })
            .still(&format!("{}-menu-{name}", theme.key()));
        }
    }
}

#[test]
fn the_arrow_keys_light_only_rows_that_do_something_and_go_around() {
    let menu = [
        Item::Title,
        Item::NewInstance,
        Item::Label,
        Item::Pin,
        Item::Hide,
    ];
    let next = |at, down| next_row(&menu, at, down);
    // Nothing lit yet: down starts at the top, up at the bottom.
    assert_eq!((next(None, true), next(None, false)), (Some(1), Some(4)));
    // Words between the actions are stepped over, and the ends meet.
    assert_eq!(
        (next(Some(1), true), next(Some(3), false)),
        (Some(3), Some(1))
    );
    assert_eq!(
        (next(Some(4), true), next(Some(1), false)),
        (Some(1), Some(4))
    );
    assert_eq!(next_row(&[Item::Title], None, true), None);
    assert_eq!(next_row(&[], None, true), None);
}

/// The app's own "New window" task is the menu's first action already, and the next one keeps its own words.
#[test]
fn a_jump_task_named_new_window_is_left_out() {
    let task = |title: &str| crate::jump::Task {
        title: title.into(),
        program: r"c:\app.exe".into(),
        arguments: "--new".into(),
        admin: false,
    };
    let jump = crate::jump::Jump {
        tasks: ["New window", "Open new window", "New private window"]
            .map(task)
            .to_vec(),
        ..Default::default()
    };
    let private = (Item::Task(2), "New private window".to_owned());
    assert_eq!(jump_rows(&jump), [private]);
}

/// The control panel and its Wi-Fi page, drawn for review beside their design (`ROQA_STILLS`).
#[test]
fn the_control_panel_is_drawn() {
    use crate::{graphics, theme::Theme};
    const DPI: u32 = 192;
    let tile = |action, on, details| Item::QuickTile(action, on, details);
    let main = [
        (tile(Quick::WiFi, true, true), "Wi-Fi\tHome"),
        (tile(Quick::Bluetooth, true, true), "Bluetooth\tHeadphones"),
        (tile(Quick::Airplane, false, false), "Airplane\tOff"),
        (tile(Quick::Hotspot, false, false), "Hotspot\tOff"),
        (tile(Quick::KeepAwake, false, false), "Keep awake\tOff"),
        (tile(Quick::Theme, false, true), "Theme\tLampblack"),
        (Item::Level(62, false), "Volume"),
        (Item::Quick(Quick::Sound), ""),
        (Item::Level(80, false), "Brightness"),
        (Item::Quick(Quick::Screens), ""),
        (
            Item::Quick(Quick::Power(Some((82, false)))),
            "82%, about 4 hours",
        ),
        (Item::Quick(Quick::Devices), ""),
        (tile(Quick::Choice(0), false, false), "Save"),
        (tile(Quick::Choice(1), true, false), "Balanced"),
        (tile(Quick::Choice(2), false, false), "Fast"),
        (Item::Quick(Quick::Lock), "Lock"),
        (Item::Quick(Quick::Sleep), "Sleep"),
        (Item::Quick(Quick::Settings), "Settings"),
    ];
    let wifi = [
        (Item::Quick(Quick::Back), "Wi-Fi"),
        (tile(Quick::WiFi, true, false), "Wi-Fi"),
        (tile(Quick::Row(true), true, false), "Home\tConnected"),
        (tile(Quick::Connect(1), false, false), "Roof garden"),
        (tile(Quick::Connect(2), false, false), "Nile Coffee"),
        (tile(Quick::Connect(3), false, false), "Printer 4F2A"),
        (Item::Quick(Quick::WifiSettings), "Network settings"),
    ];
    let mut themes = vec![(Item::Quick(Quick::Back), "Theme")];
    themes.extend(Theme::ALL.map(|theme| {
        let chosen = theme == Theme::Classic;
        (tile(Quick::PickTheme(theme), chosen, false), theme.label())
    }));
    themes.push((Item::Quick(Quick::ThemeNote), ""));
    for (name, rows) in [("control", &main[..]), ("wifi", &wifi), ("themes", &themes)] {
        let items: Vec<Item> = rows.iter().map(|row| row.0).collect();
        let titles: Vec<String> = rows.iter().map(|row| row.1.into()).collect();
        let (size, panel) = popup_layout(DPI, items.len(), &items);
        let flow = command::rects(DPI, panel, &items, command::page(&items));
        let rows = list_rows(&Shown {
            items: &items,
            titles: &titles,
            icons: &[],
            offset: 0,
            visible: items.len(),
            dpi: DPI,
            panel,
            cards: None,
            flow: Some(&flow),
        });
        let scene = graphics::ListScene {
            card: false,
            command: true,
            reveal: 1.0,
            dpi: DPI,
            panel,
            rows: &rows,
            hover: None,
            water: (
                0.0,
                crate::graphics::Readings::default().wave(Instant::now()),
            ),
            weeks: None,
        };
        for theme in [Theme::Classic, Theme::Light] {
            let p = theme.palette();
            graphics::stills::offscreen((size.0 as u32, size.1 as u32), &p, |context, body| {
                graphics::list_rows(context, body, &scene, &p)
            })
            .still(&format!("{}-{name}", theme.key()));
        }
    }
}

/// A folder's popup, drawn with plain squares for its apps' icons (`ROQA_STILLS`).
#[test]
fn the_folder_popup_is_drawn() {
    use crate::{graphics, theme::Theme};
    const DPI: u32 = 192;
    let mut items = vec![Item::Label];
    items.extend((0..5).map(Item::Member));
    items.push(Item::Rename);
    let titles: Vec<String> = ["Work", "a", "b", "c", "d", "e", "Rename"]
        .map(String::from)
        .into();
    let square = Arc::new(IconPixels {
        width: 32,
        height: 32,
        pixels: [200, 160, 90, 255].repeat(32 * 32),
        mono: None,
    });
    let mut icons = vec![None];
    icons.extend((0..5).map(|_| Some(square.clone())));
    icons.push(None);
    let (size, panel) = popup_layout(DPI, items.len(), &items);
    let flow = folder::rects(DPI, panel, &items);
    let rows = list_rows(&Shown {
        items: &items,
        titles: &titles,
        icons: &icons,
        offset: 0,
        visible: items.len(),
        dpi: DPI,
        panel,
        cards: None,
        flow: Some(&flow),
    });
    let scene = graphics::ListScene {
        card: false,
        command: true,
        reveal: 1.0,
        dpi: DPI,
        panel,
        rows: &rows,
        hover: None,
        water: (
            0.0,
            crate::graphics::Readings::default().wave(Instant::now()),
        ),
        weeks: None,
    };
    let p = Theme::Classic.palette();
    graphics::stills::offscreen((size.0 as u32, size.1 as u32), &p, |context, body| {
        graphics::list_rows(context, body, &scene, &p)
    })
    .still("classic-folder");
}

/// The Drives and Device batteries popups, drawn for review beside their design (`ROQA_STILLS`).
#[test]
fn the_gauge_popups_are_drawn() {
    use crate::{graphics, theme::Theme};
    const DPI: u32 = 192;
    let drives = [
        (Item::Place(0), "Windows (C:)\t312 GB free\t63"),
        (Item::Place(1), "Data (D:)\t1.2 TB free\t38"),
        (Item::Place(2), "USB stick (E:)\t12 GB free\t81"),
        (Item::Eject(2), "Eject E:"),
        (Item::Place(3), "Recycle Bin\t3 items"),
    ];
    let devices = [
        (Item::Battery, "Headphones  \u{b7}  64%"),
        (Item::Battery, "Mouse  \u{b7}  15%"),
        (Item::Battery, "Keyboard  \u{b7}  92%"),
    ];
    for (name, popup) in [("drives", &drives[..]), ("devices", &devices)] {
        let items: Vec<Item> = popup.iter().map(|row| row.0).collect();
        let titles: Vec<String> = popup.iter().map(|row| row.1.into()).collect();
        let (size, panel) = popup_layout(DPI, items.len(), &items);
        let flow = gauges::rects(DPI, panel, &items);
        let rows = list_rows(&Shown {
            items: &items,
            titles: &titles,
            icons: &[],
            offset: 0,
            visible: items.len(),
            dpi: DPI,
            panel,
            cards: None,
            flow: Some(&flow),
        });
        let scene = graphics::ListScene {
            card: false,
            command: false,
            reveal: 1.0,
            dpi: DPI,
            panel,
            rows: &rows,
            hover: None,
            water: (
                0.0,
                crate::graphics::Readings::default().wave(Instant::now()),
            ),
            weeks: None,
        };
        let p = Theme::Classic.palette();
        graphics::stills::offscreen((size.0 as u32, size.1 as u32), &p, |context, body| {
            graphics::list_rows(context, body, &scene, &p)
        })
        .still(&format!("classic-{name}"));
    }
}

/// A routine's hover card, drawn for review beside its design (`ROQA_STILLS`).
#[test]
fn the_routine_card_is_drawn() {
    use crate::{graphics, routine::Step, theme::Theme};
    const DPI: u32 = 192;
    let step = |step, text| (Item::Routine(RoutineRow::Shown(step)), text);
    let popup = [
        (Item::Routine(RoutineRow::Count(5)), "steps in Morning work"),
        step(Step::Apps, "Open apps\t4"),
        step(Step::Output, "Sound output\tHeadphones"),
        step(Step::Volume, "Volume\t40%"),
        step(Step::Awake, "Keep awake\tOn"),
        step(Step::Timer, "Start a timer\t25 min"),
        (Item::Routine(RoutineRow::Run), "Run"),
        (Item::Routine(RoutineRow::Edit), "Edit steps"),
    ];
    let items: Vec<Item> = popup.iter().map(|row| row.0).collect();
    let titles: Vec<String> = popup.iter().map(|row| row.1.into()).collect();
    let (size, panel) = popup_layout(DPI, items.len(), &items);
    let flow = routine_card::rects(DPI, panel, &items);
    let rows = list_rows(&Shown {
        items: &items,
        titles: &titles,
        icons: &[],
        offset: 0,
        visible: items.len(),
        dpi: DPI,
        panel,
        cards: None,
        flow: Some(&flow),
    });
    let scene = graphics::ListScene {
        card: false,
        command: false,
        reveal: 1.0,
        dpi: DPI,
        panel,
        rows: &rows,
        hover: None,
        water: (
            0.0,
            crate::graphics::Readings::default().wave(Instant::now()),
        ),
        weeks: None,
    };
    let p = Theme::Classic.palette();
    graphics::stills::offscreen((size.0 as u32, size.1 as u32), &p, |context, body| {
        graphics::list_rows(context, body, &scene, &p)
    })
    .still("classic-routine");
}
