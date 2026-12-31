//! Reads the notch pages, the Command Center and the lists back from offscreen pixels: every label must stand out
//! from what is really drawn under it, in high contrast and on Light.
use super::stills::{Shot, offscreen};
use super::*;
use crate::dock_menu::Quick;
use crate::theme::{Rgb, Theme, contrast};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

/// Two of the high-contrast themes shipped with Windows 11, a dark and a light one.
fn system_palettes() -> [(&'static str, Palette); 2] {
    [
        (
            "night-sky",
            Palette::contrast((0, 0, 0), (255, 255, 255), (0, 0, 0), (166, 166, 166)),
        ),
        (
            "desert",
            Palette::contrast(
                (255, 250, 239),
                (61, 61, 61),
                (255, 250, 239),
                (103, 103, 103),
            ),
        ),
    ]
}

const SCALE: f32 = 2.0;
const DPI: u32 = 192;

pub(super) fn scene<'a>(tab: Tab) -> NotchScene<'a> {
    NotchScene {
        time: "9:50 pm",
        track: None,
        music: 0.0,
        status: None,
        art: None,
        progress: 1.0,
        dpi: DPI,
        played: None,
        volume: None,
        bars: [0; BARS],
        timer: None,
        focus_summary: "",
        reminders: &[],
        notice: None,
        extra: Extra::None,
        footer: None,
        shot: None,
        shelf: &[],
        shelf_undo: false,
        taking: None,
        list: ListPlace::default(),
        next: None,
        day: None,
        shelf_all: None,
        clips: false,
        clips_paused: false,
        low_battery: false,
        colon: Default::default(),
        tab,
        on: Default::default(),
        over: None,
        reminder: None,
        rail: None,
        ring: None,
        privacy: [0.0; 4],
        grip: Grip::default(),
        line_wash: 0.0,
        output: None,
        volume_fill: 0.0,
        weather: None,
        prayer: None,
        dhikr: None,
        reading: None,
        log: None,
        today: None,
        leaving: None,
        fx: Fx::REST,
        slim: 0.0,
        lyric: None,
        sysbar: None,
        timer_line: None,
        pulled: None,
        water: None,
    }
}

fn page(scene: &NotchScene, p: &Palette) -> Shot {
    let height = if scene.reading.is_some() {
        f32::from(layout::dhikr::READ_HEIGHT)
    } else if scene.log.is_some() {
        f32::from(layout::prayer_log::LOG_HEIGHT)
    } else {
        match scene.tab {
            Tab::Dhikr => f32::from(layout::THREE_ROWS),
            Tab::Shelf if scene.taking.is_some() => f32::from(layout::TAKING_HEIGHT),
            Tab::Shelf => f32::from(layout::list_height(scene.shelf.len())),
            Tab::Now => f32::from(layout::now::height(scene.on)),
            _ => layout::NOTCH_EXPANDED.height,
        }
    };
    offscreen(
        (
            (layout::NOTCH_EXPANDED.width * SCALE) as u32,
            (height * SCALE) as u32,
        ),
        p,
        |context, body| tab_art::page(context, scene, (scene.tab, false), &body, None, p),
    )
}

/// A slot in DIPs from the page's corner, in pixels.
fn dips(x: f32, y: f32, width: f32, height: f32) -> Bounds {
    let px = |v: f32| (v * SCALE) as i32;
    Bounds {
        x: px(x),
        y: px(y),
        width: px(width),
        height: px(height),
    }
}

/// The commonest colour in `area`: what lies under its label.
fn ground(shot: &Shot, area: Bounds) -> Rgb {
    let mut seen = std::collections::HashMap::new();
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            *seen.entry(shot.at(x as u32, y as u32)).or_insert(0u32) += 1;
        }
    }
    seen.into_iter().max_by_key(|&(_, count)| count).unwrap().0
}

/// The label in `area` stands out from its ground: enough of its pixels pass the text limit.
fn assert_reads(shot: &Shot, area: Bounds, what: &str) {
    let ground = ground(shot, area);
    let inked = (area.y..area.y + area.height)
        .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x as u32, y as u32)))
        .filter(|&(x, y)| contrast(shot.at(x, y), ground) >= 4.5)
        .count();
    assert!(inked > 30, "{what}: {inked} readable pixels on {ground:?}");
}

/// The middle of a control, clear of its rounded ends and its outline.
fn inside(slot: Bounds) -> Bounds {
    let (dx, dy) = (slot.height / 3, slot.height / 6);
    Bounds {
        x: slot.x + dx,
        y: slot.y + dy,
        width: slot.width - 2 * dx,
        height: slot.height - 2 * dy,
    }
}

fn weather() -> crate::weather::View {
    crate::weather::View {
        title: "Giza".into(),
        temp: "24°".into(),
        cond: "Clear".into(),
        range: "H 28°  L 18°".into(),
        footer: "Updated 9:40".into(),
        hours: ["9 PM", "10 PM", "11 PM", "12 AM", "1 AM", "2 AM"]
            .map(|label| crate::weather::Cell {
                label: label.into(),
                icon: Default::default(),
                temp: "23°".into(),
            })
            .into(),
        // The widest readings, in Fahrenheit.
        days: ["Wed", "Thu", "Fri", "Sat", "Sun", "Mon"]
            .map(|label| crate::weather::DayCell {
                label,
                icon: Default::default(),
                hi: "108°".into(),
                lo: "100°".into(),
            })
            .into(),
        ..Default::default()
    }
}

fn prayer() -> crate::prayer_tab::View {
    use crate::tracking::Mark;
    let row = |name, mark| crate::prayer_tab::Row {
        name,
        time: "5:12".into(),
        current: false,
        mark: Some(mark),
    };
    crate::prayer_tab::View {
        next: "Maghrib".into(),
        at: "5:01".into(),
        left: "in 1 h 20 min".into(),
        passed: 0.6,
        hijri: "13 Rajab 1448".into(),
        rows: vec![
            row("Fajr", Mark::Done),
            row("Dhuhr", Mark::Late),
            row("Asr", Mark::Open),
            row("Maghrib", Mark::Later),
            row("Isha", Mark::Later),
        ],
        sun: 0.6,
        chip: Some(3),
        ..Default::default()
    }
}

/// The adhkar reader on its first item.
fn reader(p: &Palette, options: bool) -> Shot {
    reader_with(p, |read| read.options = options)
}

fn reader_with(p: &Palette, change: impl FnOnce(&mut crate::dhikr::ReadView)) -> Shot {
    let (evening, more) = (false, false);
    let mut half = [0u8; 13];
    half[0] = 1;
    let mut read = crate::dhikr::Reading::open_in(evening, more, &half, false).view(
        &half,
        0.0,
        (1.0, 1.0),
        crate::dhikr::Side {
            other: &[0; 13],
            week: [3, 2],
            confirm: false,
            options: false,
            undo: true,
            show: crate::dhikr::SHOW_EN,
            scroll: 0.0,
            audio: crate::dhikr::Audio::None,
        },
    );
    change(&mut read);
    page(
        &NotchScene {
            reading: Some(&read),
            ..scene(Tab::Dhikr)
        },
        p,
    )
}

/// Every notch page with a fill under a label, each drawn in `p`, saved when asked and handed to `check` with the
/// label's place.
fn notch_pages(theme: &str, p: &Palette, check: &dyn Fn(&Shot, Bounds, &str)) {
    // Weather: the tile, then the message with its button.
    let view = weather();
    let shot = page(
        &NotchScene {
            weather: Some(&view),
            ..scene(Tab::Weather)
        },
        p,
    );
    shot.still(&format!("{theme}-weather"));
    check(&shot, dips(32.0, 106.0, 330.0, 32.0), "weather hours");
    let shot = page(
        &NotchScene {
            weather: Some(&view),
            fx: Fx {
                days: 1.0,
                ..Fx::REST
            },
            ..scene(Tab::Weather)
        },
        p,
    );
    shot.still(&format!("{theme}-weather-days"));
    check(&shot, dips(32.0, 106.0, 330.0, 32.0), "weather days");
    let empty = crate::weather::View {
        message: Some("Set a city to see the weather."),
        action: crate::weather::Action::SetCity,
        ..Default::default()
    };
    let shot = page(
        &NotchScene {
            weather: Some(&empty),
            ..scene(Tab::Weather)
        },
        p,
    );
    shot.still(&format!("{theme}-weather-empty"));
    for index in 0..2 {
        check(&shot, inside(layout::page_button(index, 2, DPI)), "a city");
    }

    let shot = page(&scene(Tab::Timer), p);
    shot.still(&format!("{theme}-timer"));
    for index in 0..4 {
        check(&shot, inside(layout::page_button(index, 0, DPI)), "preset");
    }
    let view = timer::View::paused(600, 1500, "Focus".into(), Some((2, 8)));
    let shot = page(
        &NotchScene {
            timer: Some(&view),
            ..scene(Tab::Timer)
        },
        p,
    );
    shot.still(&format!("{theme}-timer-paused"));
    let count = timer::controls(Some(&view)).len();
    for index in 0..count {
        check(
            &shot,
            inside(layout::page_button(index, count, DPI)),
            "timer control",
        );
    }

    let today = Today {
        drank: 3,
        goal: 8,
        date: "Wednesday, December 23".into(),
        under: "14 Rajab".into(),
        short: "Wed 23".into(),
    };
    let (temperature, times) = (weather(), prayer());
    let song = Track {
        title: "Weightless".into(),
        artist: "Marconi Union".into(),
        playing: true,
        controls: [true; 3],
        ..Track::default()
    };
    for (name, rows) in [
        ("now", [false; 3]),
        ("now-timer", [false, true, false]),
        ("now-all", [true; 3]),
    ] {
        let on = layout::now::On {
            weather: true,
            prayer: true,
            rows,
        };
        let shot = page(
            &NotchScene {
                today: Some(&today),
                weather: Some(&temperature),
                prayer: Some(&times),
                track: Some(&song),
                timer: Some(&view),
                reminder: Some("10:20"),
                on,
                over: Some(layout::now::Part::Weather),
                line_wash: 1.0,
                ..scene(Tab::Now)
            },
            p,
        );
        shot.still(&format!("{theme}-{name}"));
        for ((x, y, w, h), part) in layout::now::parts(on) {
            // Its two small buttons hold an icon, which is no text.
            if !matches!(part, layout::now::Part::Add | layout::now::Part::Press(..)) {
                check(&shot, inside(dips(x, y, w.min(200.0), h)), name);
            }
        }
    }

    let slot = |name, missing| ShelfSlot {
        name,
        missing,
        glyph: crate::handed::glyph(name),
        thumb: None,
    };
    let shelf = [slot("Report.pdf", false), slot("Gone.txt", true)];
    let copied = shelf.each_ref().map(|row| ShelfSlot {
        glyph: Glyph::Text,
        ..slot(row.name, row.missing)
    });
    for (name, clips, paused) in [
        ("files", false, false),
        ("copied", true, false),
        ("paused", true, true),
    ] {
        let shot = page(
            &NotchScene {
                shelf: if clips { &copied } else { &shelf },
                list: ListPlace {
                    hover: Some(0),
                    counts: [2, 2],
                    ..ListPlace::default()
                },
                shelf_undo: !clips,
                clips,
                clips_paused: paused,
                ..scene(Tab::Shelf)
            },
            p,
        );
        shot.still(&format!("{theme}-shelf-{name}"));
        for index in 0..2 {
            check(&shot, inside(layout::shelf_switch(DPI, index)), "switch");
        }
        // The second file is gone from its place: its row is dimmed on purpose.
        let row = inside(layout::list_row(0, 2, DPI));
        check(&shot, row, "shelf row");
        if clips {
            check(&shot, inside(layout::copied_button(DPI, true)), "pause");
        }
    }

    for (name, share) in [("keep", false), ("share", true)] {
        let shot = page(
            &NotchScene {
                taking: Some(share),
                ..scene(Tab::Shelf)
            },
            p,
        );
        shot.still(&format!("{theme}-shelf-{name}"));
        for share in [false, true] {
            check(&shot, inside(layout::shelf_place(DPI, share)), name);
        }
    }
    let kept = [
        "Harbour at dusk.jpg",
        "Garden plan, example.com.url",
        "Invoice March.pdf",
    ];
    let kept = kept.map(|path| {
        let entry = crate::shelf::validate(&format!(r"C:\{path}")).unwrap();
        (crate::handed::glyph(path), entry.name)
    });
    let shelf = kept.each_ref().map(|(glyph, name)| ShelfSlot {
        glyph: *glyph,
        ..slot(name, false)
    });
    let shot = page(
        &NotchScene {
            shelf: &shelf,
            list: ListPlace {
                hover: Some(0),
                counts: [3, 9],
                ..ListPlace::default()
            },
            ..scene(Tab::Shelf)
        },
        p,
    );
    shot.still(&format!("{theme}-shelf-browser"));

    let view = prayer();
    let shot = page(
        &NotchScene {
            prayer: Some(&view),
            ..scene(Tab::Prayer)
        },
        p,
    );
    shot.still(&format!("{theme}-prayer"));
    for index in 0..5 {
        check(&shot, inside(layout::prayer_chip(index, DPI)), "prayer");
    }

    let count = crate::dhikr::Count { phrase: 0, n: 12 };
    let view = count.view(0.0, 0.4, count, 1.0);
    let shot = page(
        &NotchScene {
            dhikr: Some(&view),
            ..scene(Tab::Dhikr)
        },
        p,
    );
    shot.still(&format!("{theme}-dhikr"));
    for index in 0..crate::dhikr::PHRASES.len() {
        let (x, y, w, h) = layout::dhikr::chip(index);
        check(&shot, inside(dips(x, y, w, h)), "dhikr chip");
    }
    let (x, y, w, h) = layout::dhikr::RESET;
    check(&shot, inside(dips(x, y, w, h)), "reset");

    for options in [false, true] {
        let shot = reader(p, options);
        shot.still(&format!("{theme}-reader-{options}"));
        if options {
            for (x, y, w, h) in layout::dhikr::panel_slots(false) {
                if w > 0.0 {
                    check(&shot, inside(dips(x, y, w, h)), "reader option");
                }
            }
        }
    }

    use crate::tracking::{CalendarView, Mark, Zoom};
    let marks = [
        [
            Mark::Done,
            Mark::Late,
            Mark::Missed,
            Mark::Excused,
            Mark::Unrecorded,
        ],
        [Mark::Done, Mark::Done, Mark::Open, Mark::Later, Mark::Later],
    ];
    for (zoom, days) in [(Zoom::Week, 7), (Zoom::Month, 31)] {
        let mut log = CalendarView {
            zoom,
            title: "December".into(),
            rows: std::array::from_fn(|_| "86%".into()),
            summary: "Prayed 86% (24 of 28)".into(),
            insight: "Fajr is steady.".into(),
            ..Default::default()
        };
        log.columns.resize(days, Default::default());
        for (day, column) in log.columns.iter_mut().enumerate() {
            if day % 7 == 0 || days == 7 {
                column.label = "Mo".into();
            }
            column.today = day == 3;
            column.marks = marks[usize::from(column.today)];
        }
        let shot = page(
            &NotchScene {
                log: Some(&log),
                ..scene(Tab::Prayer)
            },
            p,
        );
        shot.still(&format!("{theme}-log-{days}"));
        for (x, y, w, h) in layout::prayer_log::ZOOMS {
            check(&shot, inside(dips(x, y, w, h)), "zoom");
        }
    }

    let track = Track {
        title: "Song".into(),
        artist: "Artist".into(),
        playing: true,
        controls: [true, true, false],
        shuffle: Some(true),
        repeat: Some(0),
        players: vec!["Music".into(), "Web".into()],
        chosen: 1,
        ..Track::default()
    };
    let shot = panel(
        &NotchScene {
            track: Some(&track),
            volume: Some(Level {
                percent: 60,
                muted: false,
            }),
            volume_fill: 60.0,
            output: Some("Speakers"),
            line_wash: 1.0,
            ..scene(Tab::Media)
        },
        p,
    );
    shot.still(&format!("{theme}-media"));
    for index in 0..2 {
        let chip = layout::player_chip(DPI, 2, index);
        check(&shot, inside(chip), "player");
        check(&shot, inside(layout::mode_chip(DPI, index)), "mode");
    }
    check(&shot, layout::output_button(DPI), "output");
    let shot = panel(
        &NotchScene {
            volume: Some(Level {
                percent: 40,
                muted: false,
            }),
            volume_fill: 40.0,
            output: Some("Speakers"),
            ..scene(Tab::Media)
        },
        p,
    );
    shot.still(&format!("{theme}-media-silent"));
    check(&shot, dips(128.0, 58.0, 200.0, 40.0), "nothing playing");

    let shot = panel(
        &NotchScene {
            notice: Some("Bash: cargo test"),
            extra: Extra::Ask(1),
            ..scene(Tab::Media)
        },
        p,
    );
    shot.still(&format!("{theme}-ask"));
    for from_right in 0..2 {
        check(
            &shot,
            inside(layout::notice_button(false, DPI, from_right)),
            "ask button",
        );
    }
    closed_notices(theme, p, check);
    sound_popup(theme, p);

    let body = layout::notch_body(800, DPI, layout::NOTCH_EXPANDED);
    let adhkar = Extra::Adhkar {
        day: 0,
        evening: false,
    };
    for (name, extra, text, buttons, hover) in [
        (
            "snooze",
            Extra::Snooze,
            LONG_REMINDER,
            crate::power::SNOOZE_NOTICE_BUTTONS,
            Some(layout::Part::Quiet),
        ),
        ("progress", Extra::Progress(40), "Downloading", 0, None),
        (
            "taskbar",
            Extra::Offer(crate::power::Offer::Taskbar),
            crate::host::TASKBAR,
            crate::power::ANSWER_NOTICE_BUTTONS,
            None,
        ),
        (
            "wheel",
            Extra::Peek(crate::power::Mark::Mouse),
            "Scroll to change tabs",
            0,
            None,
        ),
        (
            "adhkar",
            adhkar,
            "سبحان الله\nGlory be to Allah",
            0,
            Some(layout::Part::Row),
        ),
        (
            "adhkar-name",
            adhkar,
            crate::prayer_tab::MORNING_LINE,
            0,
            None,
        ),
    ] {
        let tall = name.starts_with("adhkar");
        let mut footer = layout::NoticeFooter::new(body, 80.0, 800, DPI, 4.0, tall, buttons);
        footer.hover = hover;
        let notice = NotchScene {
            notice: Some(text),
            extra,
            footer: Some(footer),
            ..scene(Tab::Media)
        };
        let shot = offscreen((800, 104), p, |context, body| {
            // SAFETY: a rectangle of the test's own factory; the sink is closed before use.
            let outline = unsafe {
                let path = context.GetFactory()?.CreatePathGeometry()?;
                let sink = path.Open()?;
                let point = |x, y| Vector2 { X: x, Y: y };
                sink.BeginFigure(point(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(point(body.right, 0.0));
                sink.AddLine(point(body.right, body.bottom));
                sink.AddLine(point(0.0, body.bottom));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close()?;
                path
            };
            notice_footer::draw(context, &notice, &body, &outline, p)
        });
        shot.still(&format!("{theme}-notice-{name}"));
        check(&shot, inside(footer.text), name);
        for slot in [footer.button, footer.quiet].into_iter().flatten() {
            check(&shot, inside(slot), name);
        }
    }

    let tabs = crate::tabs::DEFAULT_ORDER;
    for count in [6, tabs.len()] {
        let rail = Some(RailScene {
            layout: layout::Rail { count, active: 1 },
            tabs: &tabs[..count],
            hover: Some((3, 1.0)),
            ind: 1.0,
            pop: 1.0,
            press: 0.0,
        });
        // The time and the marks at the row's end are drawn with it.
        let shot = panel(
            &NotchScene {
                rail,
                privacy: [1.0, 1.0, 0.0, 0.0],
                ..scene(Tab::Timer)
            },
            p,
        );
        shot.still(&format!("{theme}-rail-{count}"));
        for index in 0..count {
            let (x, _, w, _) = layout::rail_cell(count, index as f32);
            check(&shot, dips(x, 28.0, w, 14.0), "tab name");
        }
    }
}

/// The open panel's own text, controls and notice row, without the body behind them.
fn panel(scene: &NotchScene, p: &Palette) -> Shot {
    offscreen((800, 464), p, |context, body| {
        notch_text(context, scene, &body, SCALE, None, p).map(drop)
    })
}

fn command(row: ListRow, hover: bool, p: &Palette) -> Shot {
    offscreen(
        (row.rect.width as u32, row.rect.height as u32),
        p,
        |context, cell| dock_art::command_row(context, cell, &row, hover, SCALE, p),
    )
}

fn row(name: &str) -> ListRow<'_> {
    ListRow {
        name,
        command: true,
        ..ListRow::plain(dips(0.0, 0.0, 180.0, 48.0))
    }
}

/// The Command center's Volume row, as wide as the panel lets it be.
fn slider_row(level: (u8, bool)) -> ListRow<'static> {
    ListRow {
        rect: dips(0.0, 0.0, 288.0, 48.0),
        level: Some(level),
        ..row("Volume")
    }
}

/// The dock's Sound popup, drawn for review beside its design.
fn sound_popup(theme: &str, p: &Palette) {
    use crate::dock_menu::{Item, levels as popup};
    let items = [
        Item::Level(62, false),
        Item::Level(80, false),
        Item::Level(35, false),
        Item::Device(0, false),
        Item::Device(1, true),
    ];
    let titles = [
        "Everything",
        "Music player",
        "Files",
        "Speakers",
        "Headphones",
    ]
    .map(String::from);
    let room = Bounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1000,
    };
    let layout = popup::layout(DPI, room, &items, 0, true);
    let (wide, high) = layout.size();
    let scene = levels::Scene {
        layout: &layout,
        origin: popup::Origin::Volume,
        items: &items,
        titles: &titles,
        icons: &[],
        offset: 0,
        selected: None,
        icon_hover: None,
        reveal: 1.0,
    };
    offscreen((wide as u32, high as u32), p, |context, body| {
        levels::rows(context, body, &scene, p)
    })
    .still(&format!("{theme}-popup-sound"));
}

/// The Command Center's rows and the plain list rows, as `notch_pages`.
fn rows(theme: &str, p: &Palette, check: &dyn Fn(&Shot, Bounds, &str)) {
    let text = dips(48.0, 6.0, 90.0, 36.0);
    for (state, on, hover) in [
        ("rest", false, false),
        ("hover", false, true),
        ("on", true, false),
        ("on-hover", true, true),
    ] {
        let tile = ListRow {
            quick: Some((Quick::Bluetooth, on, true)),
            ..row("Bluetooth\tConnected")
        };
        let shot = command(tile, hover, p);
        shot.still(&format!("{theme}-command-{state}"));
        check(&shot, text, state);
    }
    let shot = command(row("Hotspot isn't available"), false, p);
    shot.still(&format!("{theme}-command-note"));
    check(&shot, dips(18.0, 6.0, 120.0, 36.0), "note");

    for (percent, muted) in [(5, false), (60, false), (100, false), (80, true)] {
        let level = || ListRow {
            level: Some((percent, muted)),
            ..row("Volume")
        };
        for hover in [false, true] {
            let what = format!("{theme} {percent} {muted} {hover}");
            let shot = command(slider_row((percent, muted)), hover, p);
            shot.still(&format!("{theme}-slider-{percent}-{muted}-{hover}"));
            check(&shot, dips(16.0, 15.0, 18.0, 18.0), &what);
            check(&shot, dips(202.0, 10.0, 36.0, 28.0), &what);
            let shot = offscreen((360, 96), p, |context, cell| {
                list_row::draw(context, cell, &level(), hover, SCALE, p)
            });
            shot.still(&format!("{theme}-mixer-{percent}-{muted}-{hover}"));
            if hover && p.high_contrast.is_none() {
                continue; // no list shows a mixer row today; its hover wash would need its own limit
            }
            check(&shot, dips(40.0, 10.0, 50.0, 28.0), &what);
            check(&shot, dips(132.0, 10.0, 36.0, 28.0), &what);
        }
    }
    let shot = offscreen((360, 72), p, |context, cell| {
        list_row::draw(context, cell, &row("Speakers"), true, SCALE, p)
    });
    shot.still(&format!("{theme}-list-hover"));
    check(&shot, dips(10.0, 6.0, 100.0, 24.0), "hovered list row");
}

#[test]
fn every_label_reads_on_its_own_fill_in_high_contrast() {
    for (theme, p) in system_palettes() {
        notch_pages(theme, &p, &assert_reads);
        rows(theme, &p, &assert_reads);
    }
}

/// The Shelf's card is the soft tint a resting button uses, not a mid grey.
#[test]
fn light_cards_share_one_soft_tint() {
    let p = Theme::Light.palette().with_text_contrast(true);
    assert_eq!(tile_and_chip(&p), [(220, 223, 227); 2]);
    notch_pages("light", &p, &|shot, area, what| {
        // The lit mode icon is the accent: it answers to the 3.0 limit for icons, not to the text limit.
        if what != "mode" {
            assert_reads(shot, area, what);
        }
    });
    rows("light", &p, &|_, _, _| {});
}

/// Mixer labels lie partly on the filled level. Classic is left out: its fixed look keeps white on its own level, at
/// 4.2 (`Palette::level`). The level must still stand out from its track, on the slider's line too.
#[test]
fn slider_labels_read_over_the_filled_part() {
    for theme in Theme::ALL.into_iter().filter(|&t| t != Theme::Classic) {
        let p = theme.palette().with_text_contrast(true);
        rows(theme.key(), &p, &assert_reads);
        let level = ListRow {
            level: Some((60, false)),
            ..row("Volume")
        };
        let mixer = offscreen((360, 96), &p, |context, cell| {
            list_row::draw(context, cell, &level, false, SCALE, &p)
        });
        let slider = command(slider_row((60, false)), false, &p);
        // The mixer is filled from its top; the slider is the line across its middle.
        for (shot, y, rest) in [(slider, 48, 330), (mixer, 6, 210)] {
            let seen = contrast(shot.at(120, y), shot.at(rest, y));
            assert!(seen >= 1.4, "{}: the level at {seen:.2}", theme.key());
        }
    }
}

fn privacy(p: &Palette, privacy: [f32; 4]) -> Shot {
    offscreen((160, 40), p, |context, body| {
        let scene = NotchScene {
            privacy,
            progress: 0.0,
            ..scene(Tab::Weather)
        };
        tab_art::draw_privacy(context, &scene, &body, 1.0, p)
    })
}

/// On the closed pill the camera's dot is centred 14 in from the right, the microphone's 23, both 15 down.
#[test]
fn privacy_dots_read_and_a_muted_microphone_is_a_ring() {
    for (theme, camera, live) in [
        (Theme::Classic, (91, 217, 138), (255, 145, 66)),
        (Theme::Light, (23, 117, 63), (174, 70, 0)),
    ] {
        let p = theme.palette();
        let Rgba(r, g, b, _) = p.body;
        let body = (r, g, b);
        let on = privacy(&p, [1.0, 1.0, 0.0, 0.0]);
        on.still(&format!("{}-privacy-live", theme.key()));
        assert_eq!([on.at(146, 15), on.at(137, 15)], [camera, live]);
        assert!(contrast(camera, body) >= 3.0 && contrast(live, body) >= 3.0);
        let muted = privacy(&p, [1.0, 1.0, 1.0, 0.0]);
        muted.still(&format!("{}-privacy-muted", theme.key()));
        assert_eq!(muted.at(137, 15), body, "the ring is hollow");
        assert!(contrast(muted.at(139, 15), body) >= 3.0, "the ring shows");
    }
}

/// The closed clock's colon is the accent only while Nuqta is home in it, and gone while its dots fly. The clock says
/// where those dots are.
#[test]
fn the_clock_colon_lights_when_nuqta_is_home() {
    let p = Theme::Classic.palette();
    let pill = |lit, hidden| {
        let scene = NotchScene {
            progress: 0.0,
            dpi: 96,
            colon: Colon {
                lit,
                hidden,
                dots: None,
            },
            ..scene(Tab::Media)
        };
        let place = Cell::new(None);
        let shot = offscreen((150, 30), &p, |context, body| {
            place.set(notch_text(context, &scene, &body, 1.0, None, &p)?);
            Ok(())
        });
        let (r, _, b) = p.accent;
        // Antialiased amber: much more red than blue, which no grey text has.
        assert!(r > b);
        let lamp = shot.pixels.chunks(4);
        let lamp = lamp.filter(|c| i16::from(c[2]) - i16::from(c[0]) > 80);
        // The pixels at the two dots.
        let dots = place.get().unwrap().map(|(x, y)| {
            let at = (y as usize * 150 + x as usize) * 4;
            shot.pixels[at + 2]
        });
        (lamp.count(), dots)
    };
    let (ink, lit, gone) = (pill(false, 0.0), pill(true, 0.0), pill(false, 1.0));
    assert_eq!((ink.0, gone.0), (0, 0));
    assert!(lit.0 > 0);
    assert!(ink.1.iter().chain(&lit.1).all(|&red| red > 150), "{ink:?}");
    assert!(gone.1.iter().all(|&red| red < 20), "{gone:?}");
}

/// One state of the closed notch: what is on, the next prayer when it is asked for, and a level just pulled.
#[derive(Default)]
struct Closed {
    name: &'static str,
    music: bool,
    timer: Option<TimerLine>,
    prayer: Option<&'static str>,
    pulled: Option<Pulled>,
    privacy: [f32; 4],
    /// Where the line's dot is, in DIPs; none while nothing moves.
    head: Option<f32>,
}

/// Every state is drawn as wide as `host::closed_pill` makes it. The dot of its line is where its part is, and lit only
/// while it moves.
#[test]
fn the_closed_line_s_head_is_where_its_part_is_and_lit_only_while_it_moves() {
    const K: f32 = 3.0;
    let timer = |paused| timer::View {
        paused,
        ..timer::View::paused(1122, 1800, String::new(), None)
    };
    let watch = timer::View {
        watch: true,
        ..timer(false)
    };
    let line = |view: &timer::View| TimerLine::of(view);
    let running = line(&timer(false));
    // From the margin past the figures, along a line of 34.
    let head = 16.0 + left_width(false, running.as_ref()) - 34.0 * 1122.0 / 1800.0;
    let state = |name, music, timer: Option<TimerLine>, prayer| Closed {
        name,
        music,
        timer,
        prayer,
        ..Closed::default()
    };
    let level = |name, pulled, head| Closed {
        name,
        pulled: Some(pulled),
        head,
        ..Closed::default()
    };
    let sound = |percent, muted| Pulled::Sound(crate::audio::Level { percent, muted });
    let asr = Some("Asr 3:12");
    let states = [
        state("rest", false, None, None),
        state("prayer", false, None, asr),
        state("music", true, None, None),
        state("music-prayer", true, None, Some("Maghrib in 24 min")),
        Closed {
            head: Some(head),
            ..state("timer", false, running.clone(), None)
        },
        state("timer-paused", false, line(&timer(true)), None),
        Closed {
            privacy: [1.0, 1.0, 0.0, 1.0],
            ..state("timer-marks", false, running.clone(), None)
        },
        state("stopwatch", false, line(&watch), None),
        state("both", true, running.clone(), None),
        state("both-prayer", true, running, asr),
        level("sound", sound(62, false), Some(140.0)),
        level("sound-full", sound(100, false), Some(197.0)),
        level("sound-muted", sound(62, true), None),
        level("light", Pulled::Light(80), Some(167.0)),
    ];
    let song = Track {
        title: "Song".into(),
        playing: true,
        ..Track::default()
    };
    let day = "Wed 23";
    for theme in [Theme::Classic, Theme::Light] {
        let p = theme.palette().with_text_contrast(true);
        for state in &states {
            let left = left_width(state.music, state.timer.as_ref());
            let next = state.prayer.map(|text| NextPrayer {
                text,
                widest: text,
                shown: 1.0,
            });
            let dated = (left > 0.0) != next.is_some();
            let wide = |text: &str| words_width(text).unwrap();
            let date = if dated { wide(day) } else { 0.0 };
            let sides = state
                .prayer
                .map_or((left, date), |text| (left.max(date), wide(text)));
            let width = match state.pulled {
                Some(_) => PULLED_WIDTH,
                None => pill_width("3:27 am", sides, state.privacy, false).unwrap(),
            };
            let scene = NotchScene {
                time: "3:27 am",
                progress: 0.0,
                dpi: (96.0 * K) as u32,
                track: state.music.then_some(&song),
                music: if state.music { 1.0 } else { 0.0 },
                bars: [8, 30, 20, 12, 25],
                timer_line: state.timer.as_ref().map(|line| (line, 1.0)),
                next,
                day: dated.then_some((day, state.prayer.is_some(), 1.0)),
                pulled: state.pulled.map(|pulled| (pulled, 1.0)),
                volume_fill: match state.pulled {
                    Some(Pulled::Sound(level)) => f32::from(level.percent),
                    _ => 0.0,
                },
                privacy: state.privacy,
                ..scene(Tab::Now)
            };
            let size = ((width * K) as u32, (30.0 * K) as u32);
            let shot = offscreen(size, &p, |context, body| {
                notch_text(context, &scene, &body, K, None, &p).map(drop)
            });
            let name = state.name;
            shot.still(&format!("closed-{theme:?}-{name}").to_lowercase());
            let row = 15 * K as u32;
            let accent: Vec<u32> = (0..size.0)
                .filter(|&x| furthest_channel(shot.at(x, row), p.accent) < 12)
                .collect();
            let Some(head) = state.head else {
                let moves = name == "timer-marks";
                assert_eq!(!accent.is_empty(), moves, "{theme:?} {name}");
                continue;
            };
            let middle = (accent[0] + accent[accent.len() - 1]) as f32 / 2.0 / K;
            assert!((middle - head).abs() < 1.5, "{theme:?} {name}: {middle}");
        }
    }
}

fn furthest_channel(a: Rgb, b: Rgb) -> u8 {
    a.0.abs_diff(b.0)
        .max(a.1.abs_diff(b.1))
        .max(a.2.abs_diff(b.2))
}

/// With Match accent on, a heading takes the accent only where it reads.
#[test]
fn reader_headings_read_with_a_dark_windows_accent() {
    let mut p = Theme::Classic.palette();
    p.accent = (0, 103, 192);
    let shot = reader(&p.with_text_contrast(true), false);
    shot.still("classic-0067c0-reader");
    assert_reads(&shot, dips(16.0, 210.0, 60.0, 18.0), "Translation");
    // The Arabic headings, scrolled to the top.
    let shot = reader_with(&p.with_text_contrast(true), |read| {
        read.show = crate::dhikr::SHOW_FADL | crate::dhikr::SHOW_SOURCE;
        read.scroll = reading_extent(read).1[1].unwrap();
        read.options = true;
    });
    shot.still("classic-0067c0-reader-names");
    let (x, y, w, _) = layout::dhikr::TEXT;
    let heading = dips(x + w - 70.0, y + 10.0, 60.0, 26.0);
    assert_reads(&shot, heading, "the virtue's name");
}

/// The largest change of any channel between two shots.
fn furthest(a: &Shot, b: &Shot) -> u8 {
    let pairs = a.pixels.iter().zip(&b.pixels);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

/// The contrast floor of a text never holds up its fade: one step from the end, the frame is all but the last one.
#[test]
fn text_that_fades_is_gone_at_the_end_of_its_fade() {
    let mut palettes = vec![("light", Theme::Light.palette().with_text_contrast(true))];
    palettes.extend(system_palettes());
    for (theme, p) in palettes {
        let dhikr = |swap| {
            let count = crate::dhikr::Count { phrase: 0, n: 12 };
            let mut view = count.view(0.0, 0.4, count, 1.0);
            (view.old_helper, view.helper) = ("Tap to count", "Tap for next");
            view.swap = swap;
            page(
                &NotchScene {
                    dhikr: Some(&view),
                    ..scene(Tab::Dhikr)
                },
                &p,
            )
        };
        let left = furthest(&dhikr(0.99), &dhikr(1.0));
        assert!(left < 8, "{theme} dhikr: {left}");
        for done in [false, true] {
            let read = |slide| {
                reader_with(&p, |read| {
                    (read.done, read.slide, read.dir) = (done, slide, 0.0);
                })
            };
            let left = furthest(&read(0.01), &read(0.0));
            assert!(left < 8, "{theme} reader, done {done}: {left}");
            assert!(
                furthest(&read(0.0), &read(1.0)) > 60,
                "{theme} reader rests"
            );
        }
    }
}

/// One count, frame by frame (`ROQA_STILLS`): only the figure that changes moves, and the lit bead slides.
#[test]
fn a_count_rolls_only_the_figures_that_change() {
    let p = Theme::Classic.palette().with_text_contrast(true);
    let frame = |phrase, n: u32, part: f32| {
        let count = |n| crate::dhikr::Count { phrase, n };
        let (from, to) = (count(n), count(n + 1));
        let fill = from.share() + (to.share() - from.share()) * part;
        let mut view = to.view(1.0 - part, fill, from, part);
        view.shown = n as f32 + part;
        let shot = page(
            &NotchScene {
                dhikr: Some(&view),
                ..scene(Tab::Dhikr)
            },
            &p,
        );
        let step = (part * 100.0) as u32;
        shot.still(&format!("count-{phrase}-{n:03}-{step:03}"));
        shot
    };
    for (phrase, n) in [(0, 19), (0, 32), (3, 9), (3, 129)] {
        for part in [0.0, 0.25, 0.5, 0.75, 1.0] {
            frame(phrase, n, part);
        }
    }
    let [rest, half, next] = [0.0, 0.5, 1.0].map(|part| frame(0, 12, part));
    let changed = |a: &Shot, b: &Shot, x: std::ops::Range<f32>, y: std::ops::Range<f32>| {
        let scale = DPI as f32 / 96.0;
        let [x, y] = [x, y].map(|r| (r.start * scale) as u32..(r.end * scale) as u32);
        y.flat_map(|y| x.clone().map(move |x| (x, y)))
            .any(|(x, y)| a.at(x, y) != b.at(x, y))
    };
    let (tens, units) = (24.0..34.0, 38.0..52.0);
    assert!(!changed(&rest, &half, tens, 46.0..100.0), "1 stays");
    assert!(changed(&rest, &half, units.clone(), 46.0..100.0));
    assert!(changed(&half, &next, units, 46.0..100.0));
    // At its end no figure is left behind: only edges move, by less than a pixel.
    let left = furthest(&frame(0, 12, 0.9999), &next);
    assert!(left < 32, "left behind: {left}");
    // Half way, the lit bead is on neither of its two places.
    let string = || (180.0..216.0, 78.0..84.0);
    let ((x, y), (x2, y2)) = (string(), string());
    assert!(changed(&rest, &half, x, y) && changed(&half, &next, x2, y2));
}

/// The black look is fixed: a card and a resting button are the same neutral grey.
#[test]
fn classic_keeps_its_greys() {
    let p = Theme::Classic.palette().with_text_contrast(true);
    assert_eq!(tile_and_chip(&p), [(23, 23, 23); 2]);
    notch_pages("classic", &p, &|_, _, _| {});
    rows("classic", &p, &|_, _, _| {});
}

/// The empty Shelf card's ground and that of a resting Timer length.
fn tile_and_chip(p: &Palette) -> [Rgb; 2] {
    let tile = page(&scene(Tab::Shelf), p);
    let chip = page(&scene(Tab::Timer), p);
    [
        ground(&tile, dips(300.0, 120.0, 60.0, 30.0)),
        ground(&chip, inside(layout::page_button(0, 0, DPI))),
    ]
}

/// The dock's readings, one cell each: the number over its line, on the bar's own fill.
#[test]
fn dock_readings_are_drawn_over_their_lines() {
    use crate::{dock::Button, graphics::Under};
    let dots = |count, done, now, water| {
        Some(Under::Dots {
            count,
            done,
            now,
            water,
        })
    };
    let readings = [
        (Button::Weather, "24°", Some(Under::Track(600))),
        (Button::Prayer, "5:15", dots(5, 0, Some(0), false)),
        (Button::Calendar, "23", dots(7, 3, Some(3), false)),
        (Button::Water, "5/8", dots(8, 5, None, true)),
        (Button::Timer, "18:42", Some(Under::Track(250))),
    ];
    let mut read = Readings::default();
    for (index, (button, figure, under)) in readings.iter().enumerate() {
        assert_eq!(button.widget(), Some([0, 1, 2, 3, 5][index]));
        let at = button.widget().unwrap_or_default();
        (read.figure[at], read.under[at]) = ((*figure).to_owned(), *under);
    }
    for theme in [Theme::Classic, Theme::Light] {
        let p = theme.palette();
        let shot = offscreen((320, 48), &p, |context, _| {
            for (slot, (button, ..)) in readings.iter().enumerate() {
                let at = (32.0 + 64.0 * slot as f32, 24.0);
                let index = button.widget().unwrap_or_default();
                let cell = (at, (index, *button), (0.0, 1.0));
                dock_figure(context, cell, (&read, 96, 0.1), &p)?;
            }
            Ok(())
        });
        shot.still(&format!("{}-dock-readings", theme.key()));
        for slot in 0..5 {
            let area = Bounds {
                x: 64 * slot + 8,
                y: 12,
                width: 48,
                height: 14,
            };
            assert_reads(&shot, area, "a dock number");
        }
    }
}

/// Classic, Light and the two high-contrast themes, each with its name.
fn dock_palettes() -> impl Iterator<Item = (&'static str, Palette)> {
    let own = [Theme::Classic, Theme::Light].map(|theme| (theme.key(), theme.palette()));
    own.into_iter().chain(system_palettes())
}

/// The status button in each state: on battery, offline and muted, full, pointed at, and on a PC without a battery.
#[test]
fn the_dock_status_button_reads_in_every_state() {
    use crate::dock::{Button, Buttons, Hit};
    let state = |online, muted, charge, hover| {
        let buttons = Buttons {
            online,
            muted,
            charge,
            ..Buttons::of([true; 8])
        };
        (buttons, hover)
    };
    let states = [
        state(true, false, Some((82, false)), 0.0),
        state(false, true, Some((9, true)), 0.0),
        state(true, false, Some((100, true)), 0.0),
        state(true, false, Some((82, false)), 1.0),
        state(true, false, None, 0.0),
    ];
    let high = 64 * SCALE as i32;
    for (name, p) in dock_palettes() {
        let size = (330, (high * states.len() as i32) as u32);
        let shot = offscreen(size, &p, |context, _| {
            for (row, (buttons, hover)) in states.iter().enumerate() {
                let wide = crate::dock::span(*buttons, 0, DPI, Hit::Button(Button::Quick)).1;
                let top = (high * row as i32) as f32;
                let cell = D2D_RECT_F {
                    left: 0.0,
                    top,
                    right: wide as f32,
                    bottom: top + high as f32,
                };
                dock_art::status(context, (&cell, DPI), *hover, buttons, &p)?;
            }
            Ok(())
        });
        shot.still(&format!("{name}-dock-status"));
        for row in 0..4 {
            let number = dips(112.0, 64.0 * row as f32 + 20.0, 34.0, 24.0);
            assert_reads(&shot, number, "the battery's percent");
        }
    }
}

/// `design/one-place/4-dock.png`: a whole attached bar, its apps in the middle and its readings at the end.
#[test]
fn a_whole_dock_is_drawn() {
    use crate::dock::{Button, Buttons, Hit};
    let read = Readings::default();
    let slots = || {
        let letters = "FTNPMS".chars().enumerate();
        letters.map(|(index, letter)| DockSlot {
            icon: None,
            mini: Vec::new(),
            letter: Some(letter),
            running: index < 5,
            faded: false,
            windows: usize::from(index < 5),
            active: index == 1,
            badge: crate::dock::Badge::None,
            hover: 0.0,
            dx: 0.0,
            held: false,
        })
    };
    let layout = Buttons {
        online: true,
        charge: Some((82, false)),
        limits: true,
        moon: Some((98, true)),
        group: Some(Button::Weather),
        centre: slots().count(),
        ..Buttons::of([true; 8])
    };
    let on = Button::ALL.into_iter().chain(Button::EXTRA);
    let (width, px) = (1296 * SCALE as i32, |dips: i32| dips as f32 * SCALE);
    let scene = DockScene {
        marker: None,
        slots: slots().collect(),
        layout,
        buttons: on
            .chain(Button::WIDGETS)
            .filter(|button| layout.on(*button))
            .map(|button| (button, 0.0))
            .collect(),
        widget_readings: &read,
        inside: 0.0,
        dpi: DPI,
        attached: true,
        slide: 0,
        magnify: false,
        group: 0.0,
    };
    for (name, p) in dock_palettes() {
        let shot = offscreen((width as u32, 64 * SCALE as u32), &p, |context, rect| {
            paint_slots(context, &rect, width, &scene, &px, &p)
        });
        shot.still(&format!("{name}-dock"));
        let (left, wide) = crate::dock::span(layout, width, DPI, Hit::Button(Button::Quick));
        let status = Bounds {
            x: left,
            y: 0,
            width: wide,
            height: shot.height as i32,
        };
        assert_reads(&shot, inside(status), "the status button");
    }
}

/// Every block of the dock's hover cards, drawn on the card's body in the lamp and paper themes.
#[test]
fn the_hover_cards_are_drawn() {
    use crate::dock_menu::{Item, WidgetAction, card};
    let cards: [(&str, Vec<(Item, &str)>); 5] = [
        (
            "weather",
            vec![
                (Item::Head, "Weather\tUpdated now"),
                (
                    Item::Hero(crate::weather::Icon::PartlyCloudy),
                    "24\u{b0}\tCairo\tPartly cloudy",
                ),
                (
                    Item::Hours,
                    "4 am\t24\u{b0}\t1\n5 am\t23\u{b0}\t1\n6 am\t24\u{b0}\t0",
                ),
                (Item::Widget(WidgetAction::SetCity), "Set city"),
            ],
        ),
        (
            "prayer",
            vec![
                (Item::Wait(820), "5:15 am\tFajr in 1 h 48 min\t14 Rajab"),
                (Item::Slot(1), "Fajr\t5:15"),
                (Item::Slot(2), "Dhuhr\t11:55"),
                (
                    Item::Widget(WidgetAction::PrayerLog),
                    "This week 12 of 16 prayed",
                ),
            ],
        ),
        (
            "water",
            vec![
                (Item::Head, "Water\t250 ml"),
                (Item::Glass(5, 8), "Next glass at 4:30"),
                (Item::Note, "Three to go"),
                (Item::Widget(WidgetAction::WaterAdd), "Add a glass"),
                (Item::Widget(WidgetAction::WaterRemove), "Remove one"),
            ],
        ),
        (
            "timer",
            vec![
                (Item::Head, "Timer\tFocus"),
                (Item::Ring(250, false), "18:42"),
                (Item::Widget(WidgetAction::TimerPause), "Pause"),
                (Item::Widget(WidgetAction::TimerExtend), "Add 5 min"),
            ],
        ),
        (
            "system",
            vec![
                (Item::Head, "System\tAt rest"),
                (Item::Meter(Some(12)), "Processor\t12%"),
                (Item::Meter(Some(86)), "Memory\t86% \u{b7} 13.7 of 16 GB"),
                (Item::Meter(None), "Disk\tUnavailable"),
                (Item::Pair, "Network\tDown 1.2 MB/s, up 0.3 MB/s"),
            ],
        ),
    ];
    for theme in [Theme::Classic, Theme::Light] {
        let p = theme.palette();
        for (name, rows) in &cards {
            let items: Vec<Item> = rows.iter().map(|&(item, _)| item).collect();
            let (size, _, rects) = card::layout(DPI, &items);
            let shot = offscreen((size.0 as u32, size.1 as u32), &p, |context, _| {
                for (&(item, text), rect) in rows.iter().zip(&rects) {
                    let cell = D2D_RECT_F {
                        left: rect.x as f32,
                        top: rect.y as f32,
                        right: (rect.x + rect.width) as f32,
                        bottom: (rect.y + rect.height) as f32,
                    };
                    super::card::draw(context, cell, (item, text), false, 0.625, SCALE, &p)?;
                }
                Ok(())
            });
            shot.still(&format!("{}-card-{name}", theme.key()));
            assert_reads(&shot, rects[0], name);
        }
    }
}

/// Wider than its row: it must end in dots before the buttons.
const LONG_REMINDER: &str = "Call the garage about the winter tyres\nReminder";

/// The closed notch holding a notice (`design/two-dots`, "Notices"): each words and buttons read on the panel.
fn closed_notices(theme: &str, p: &Palette, check: &dyn Fn(&Shot, Bounds, &str)) {
    const K: f32 = 2.0;
    for (name, extra, text, buttons, width) in [
        (
            "reminder",
            Extra::Snooze,
            LONG_REMINDER,
            crate::power::SNOOZE_NOTICE_BUTTONS,
            420.0,
        ),
        (
            "prayer",
            Extra::Peek(crate::power::Mark::Prayer),
            "Maghrib\n5:01",
            crate::power::STOP_NOTICE_BUTTON,
            376.0,
        ),
        (
            "water",
            Extra::Water,
            "Time for water\n2 of 8 glasses",
            2,
            376.0,
        ),
        (
            "agent",
            Extra::Peek(crate::power::Mark::Eyes),
            "Claude needs you in roqa\nRun the tests?",
            0,
            320.0,
        ),
        ("hint", Extra::Hello(true), "Hover here to open", 1, 376.0),
        (
            "city",
            Extra::Offer(crate::power::Offer::City),
            "Al Mansurah, Egypt\nEgyptian prayer method",
            crate::power::CHANGE_NOTICE_BUTTON,
            376.0,
        ),
        (
            "updated",
            Extra::Offer(crate::power::Offer::Updated),
            "ROQA was updated\nVersion 0.2.0",
            crate::power::STOP_NOTICE_BUTTON,
            376.0,
        ),
        (
            "crashed",
            Extra::Offer(crate::power::Offer::Crashed),
            crate::crash::NOTICE,
            crate::power::ANSWER_NOTICE_BUTTONS,
            376.0,
        ),
        (
            "taskbar",
            Extra::Offer(crate::power::Offer::Taskbar),
            crate::host::TASKBAR,
            crate::power::ANSWER_NOTICE_BUTTONS,
            376.0,
        ),
        (
            "startup",
            Extra::Offer(crate::power::Offer::Startup),
            "Open ROQA with Windows?\nIt starts when you sign in",
            crate::power::ANSWER_NOTICE_BUTTONS,
            376.0,
        ),
        (
            "catch-up",
            Extra::Catch(0),
            "Welcome back\n10 prayers to record",
            2,
            376.0,
        ),
    ] {
        let dpi = (96.0 * K) as u32;
        let (wide, high) = ((width * K) as u32, (60.0 * K) as u32);
        let shape = layout::NotchShape {
            width,
            height: 60.0,
            radius: 30.0,
            ..layout::NOTCH
        };
        let body = layout::notch_body(wide as i32, dpi, shape);
        let footer = layout::NoticeFooter::new(body, 60.0, wide as i32, dpi, 8.0, true, buttons);
        let notice = NotchScene {
            notice: Some(text),
            extra,
            footer: Some(footer),
            dpi,
            progress: 0.0,
            ..scene(Tab::Media)
        };
        let shot = offscreen((wide, high), p, |context, body| {
            // SAFETY: a rectangle of the test's own factory; the sink is closed before use.
            let outline = unsafe {
                let path = context.GetFactory()?.CreatePathGeometry()?;
                let sink = path.Open()?;
                let point = |x, y| Vector2 { X: x, Y: y };
                sink.BeginFigure(point(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(point(body.right, 0.0));
                sink.AddLine(point(body.right, body.bottom));
                sink.AddLine(point(0.0, body.bottom));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close()?;
                path
            };
            notice_footer::draw(context, &notice, &body, &outline, p)
        });
        shot.still(&format!("{theme}-closed-notice-{name}"));
        for slot in [footer.button, footer.quiet].into_iter().flatten() {
            check(&shot, inside(slot), name);
        }
    }
}
