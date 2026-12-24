use super::*;
use windows::Win32::{
    Foundation::COLORREF,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    UI::WindowsAndMessaging::*,
};

/// Run explicitly with the centre of a secondary monitor in ROQA_GLASS_TEST_X/Y.
#[test]
#[ignore = "requires a secondary display and a DX12 or Vulkan device"]
fn live_glass_tracks_the_window_behind_it() -> Result<()> {
    let coordinate = |name| std::env::var(name).unwrap().parse::<i32>().unwrap();
    let x = coordinate("ROQA_GLASS_TEST_X") - 220;
    let y = coordinate("ROQA_GLASS_TEST_Y") - 90;
    let bounds = Bounds {
        x,
        y,
        width: 440,
        height: 180,
    };
    // SAFETY: two temporary non-activating windows on the secondary screen only.
    // Test pixels are inspected in memory and never saved.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info).ok()?;
        assert_eq!(info.dwFlags & 1, 0);
        assert!(x + bounds.width <= info.rcMonitor.right && y + 180 <= info.rcMonitor.bottom);
        let make = |style| {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | style,
                w!("STATIC"),
                None,
                WS_POPUP,
                x,
                y,
                bounds.width,
                bounds.height,
                None,
                None,
                None,
                None,
            )
        };
        let back = make(WINDOW_EX_STYLE(0))?;
        let window = make(WS_EX_NOREDIRECTIONBITMAP)?;
        let graphics = Graphics::create()?;
        let palette = crate::theme::Theme::Liquid
            .palette()
            .with_text_contrast(true);
        let canvas = Canvas::create(&graphics, window, bounds, palette)?;
        let paint = || canvas.draw(|ctx, rect| canvas.panel(ctx, rect, 32.0));
        paint()?;
        let _ = ShowWindow(back, SW_SHOWNOACTIVATE);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let feed = canvas.backdrop.feed.get().unwrap().as_ref().unwrap();
        let lens = Lens {
            bounds: Bounds {
                x: 0,
                y: 0,
                ..bounds
            },
            profile: Profile::Rounded(32.),
            dpi: GetDpiForWindow(window),
            hover: 0,
            frost: false,
        };
        for (color, dominant, other) in [(0x0000ff, 2, 0), (0xff0000, 0, 2)] {
            let start = Instant::now();
            loop {
                assert!(
                    start.elapsed().as_secs() < 12,
                    "no refracted frame for {color:x}"
                );
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                let dc = GetDC(Some(back));
                let brush = CreateSolidBrush(COLORREF(color));
                FillRect(
                    dc,
                    &RECT {
                        left: 0,
                        top: 0,
                        right: bounds.width,
                        bottom: 180,
                    },
                    brush,
                );
                let _ = DeleteObject(brush.into());
                ReleaseDC(Some(back), dc);
                DwmFlush()?;
                if let Some(Some(frame)) = feed.take(lens) {
                    let centre = (90 * 440 + 220) * 4;
                    if frame.pixels[centre + dominant].saturating_sub(frame.pixels[centre + other])
                        > 15
                    {
                        assert!(
                            frame.pixels[centre + dominant] > 180,
                            "the refracted desktop must stay bright, not smoked"
                        );
                        upload_light_for_test(&canvas, &frame)?;
                        break;
                    }
                }
            }
        }
        // Freeze the last blue frame and temporarily make this test window visible
        // to GDI so we can also check the final DirectComposition blend.
        SetWindowDisplayAffinity(window, WDA_NONE)?;
        DwmFlush()?;
        DwmFlush()?;
        let dc = GetDC(None);
        let blue = |dx| (GetPixel(dc, x + dx, y + 90).0 >> 16) & 255;
        let clear = blue(60);
        let darkest = (175..265).map(blue).min().unwrap();
        ReleaseDC(None, dc);
        assert!(
            (145..245).contains(&clear),
            "composited glass blue = {clear}"
        );
        assert!(
            darkest + 25 < clear,
            "missing text shadow on blue ({darkest}, {clear})"
        );
        check_hover_frames(&canvas, x, y)?;
        drop(canvas);
        DestroyWindow(window)?;
        DestroyWindow(back)?;
    }
    Ok(())
}

#[test]
fn fallback_is_see_through_while_the_gpu_starts() {
    for tint in crate::theme::Theme::Liquid.palette().fills() {
        let tint = fallback(tint);
        assert!(tint.a < 0.5);
        let white = (1.0 - tint.a) + tint.a * tint.r.max(tint.g).max(tint.b);
        assert!(white * 255.0 <= f32::from(crate::theme::GLASS_PEAK));
    }
}

fn upload_light_for_test(canvas: &Canvas, frame: &IconPixels) -> Result<()> {
    canvas.draw(|context, rect| {
        *canvas.backdrop.texture.borrow_mut() = Some(upload_light(context, frame)?);
        canvas.panel(context, rect, 32.0)?;
        draw_text(
            context,
            "Volume  70%",
            &Font {
                family: TEXT_FONT,
                size: 15.0,
                weight: DWRITE_FONT_WEIGHT_NORMAL,
                designator: 1.0,
                align: DWRITE_TEXT_ALIGNMENT_CENTER,
            },
            rect,
            text_ink(
                &canvas.palette,
                1.0,
                1.0,
                crate::theme::TextSurface::Quick,
                false,
            ),
        )
    })
}

#[test]
#[ignore = "requires a DX12 or Vulkan device"]
fn notch_glass_filters_the_flares_and_the_tab_row_together() {
    let mut renderer = render::Renderer::new().unwrap();
    let body = layout::notch_body(480, 96, layout::NOTCH_EXPANDED);
    let surface = notch_surface::NotchSurface::new(body, 40.);
    let bounds = surface.span();
    // Alternating stripes would stay black and white under a plain rounded
    // rectangle's missing corners. Frost must soften both tips and the tabs.
    let stripes: Vec<u8> = (0..bounds.height * bounds.width)
        .flat_map(|i| [if i % 2 == 0 { 0 } else { 255 }; 4])
        .collect();
    for frost in [false, true] {
        let lens = Lens {
            bounds,
            profile: Profile::Notch(surface),
            dpi: 96,
            hover: 0,
            frost,
        };
        let frame = renderer.render(lens, stripes.clone());
        let sample = |x: usize, y: usize| frame.pixels[(y * frame.width as usize + x) * 4];
        assert_eq!((frame.width, frame.height), (428, 164));
        for (x, y) in [
            (10, 1),
            (416, 1),
            (58, 127),
            (58, 140),
            (190, 127),
            (190, 140),
        ] {
            let contrast = sample(x, y).abs_diff(sample(x + 1, y));
            let limit = if frost { 60 } else { 150 };
            assert!(
                contrast < limit,
                "unfiltered at ({x}, {y}), frost={frost}: {contrast}"
            );
        }
    }
}

/// Reuse the blue test backdrop: the Weather tab's icon stays drawn while its disc fades in under it.
fn check_hover_frames(canvas: &Canvas, x: i32, y: i32) -> Result<()> {
    let mut scene = NotchScene {
        hour: 0,
        time: "9:50 pm",
        date: "Tuesday",
        hijri: "",
        track: None,
        art: None,
        progress: 1.0,
        dpi: 96,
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
        list: ListPlace::default(),
        next: None,
        shelf_all: None,
        clips: false,
        clips_paused: false,
        low_battery: false,
        colon: Default::default(),
        tab: Tab::Media,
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
    };
    let tabs = crate::tabs::DEFAULT_ORDER;
    for amount in [0., 0.35, 0.65, 0.85, 1.] {
        scene.rail = Some(RailScene {
            layout: layout::Rail {
                count: tabs.len(),
                active: 0,
            },
            tabs: &tabs,
            hover: Some((1, amount)),
            pointed: None,
            ind: 0.,
            pop: 1.,
            press: 0.,
        });
        canvas.paint_notch(&scene, None)?;
        let body = layout::notch_body(440, 96, layout::NOTCH_EXPANDED);
        let weather = layout::scaled_bounds(layout::rail_cell(1), 96);
        let (left, top) = (x + body.left + weather.x + 6, y + weather.y + 6);
        let mut peak = 0;
        // SAFETY: both windows still cover the test area on the secondary display.
        // The screen DC is released before any assertions.
        unsafe {
            DwmFlush()?;
            DwmFlush()?;
            let dc = GetDC(None);
            let red = |dx, dy| GetPixel(dc, dx, dy).0 & 255;
            for dx in left..left + 18 {
                for dy in top..top + 18 {
                    peak = peak.max(red(dx, dy));
                }
            }
            ReleaseDC(None, dc);
        }
        assert!(peak > 100, "glyph disappeared at {amount}: {peak}");
    }
    Ok(())
}

/// A picture behind the glass: BGRA at a pixel.
type Scenery<'a> = &'a dyn Fn(u32, u32) -> [u8; 4];

/// Draws one label the way a glass panel does (the lens, then the ink with its shadow) and returns the contrast of
/// its strokes with the pixels touching them: the typical stroke pixel and the weakest tenth.
fn stroke_contrast(
    p: &Palette,
    lens: Scenery,
    size: f32,
    alpha: f32,
    surface: crate::theme::TextSurface,
) -> (f32, f32, stills::Shot) {
    const SIZE: (u32, u32) = (200, 40);
    let label = |context: &ID2D1DeviceContext, rect, ink: TextPaint| {
        draw_text(
            context,
            "Maghrib in 25 min",
            &Font {
                family: TEXT_FONT,
                size,
                weight: DWRITE_FONT_WEIGHT_NORMAL,
                designator: 1.0,
                align: DWRITE_TEXT_ALIGNMENT_CENTER,
            },
            rect,
            ink,
        )
    };
    let mask = stills::offscreen(
        SIZE,
        &crate::theme::Theme::Classic.palette(),
        |ctx, rect| label(ctx, rect, rgba(255, 255, 255, 1.0).into()),
    );
    let shot = stills::offscreen(SIZE, p, |ctx, rect| {
        let pixels = (0..SIZE.1)
            .flat_map(|y| (0..SIZE.0).flat_map(move |x| lens(x, y)))
            .collect();
        let frame = IconPixels {
            width: SIZE.0,
            height: SIZE.1,
            pixels,
            mono: None,
        };
        let (brush, ..) = upload_light(ctx, &frame)?;
        // SAFETY: the context is between BeginDraw and EndDraw; the brush is its own.
        unsafe { ctx.FillRectangle(&rect, &brush) };
        let backdrop = Backdrop::new(HWND::default(), p);
        backdrop.see(Some(&frame));
        backdrop.begin_foreground(ctx)?;
        label(ctx, rect, text_ink(p, alpha, 1.0, surface, false))?;
        backdrop.finish_foreground(ctx)
    });
    let covered = |x: u32, y: u32| mask.at(x, y).0;
    let mut seen = Vec::new();
    for y in 1..SIZE.1 - 1 {
        for x in 1..SIZE.0 - 1 {
            if covered(x, y) < 160 {
                continue;
            }
            // The brightest neighbour off the stroke is the one that can swallow a light letter.
            let ground = (y - 1..=y + 1)
                .flat_map(|ny| (x - 1..=x + 1).map(move |nx| (nx, ny)))
                .filter(|&(nx, ny)| covered(nx, ny) < 24)
                .map(|(nx, ny)| shot.at(nx, ny))
                .max_by_key(|&(r, g, b)| u32::from(r) + u32::from(g) + u32::from(b));
            if let Some(ground) = ground {
                seen.push(crate::theme::contrast(shot.at(x, y), ground));
            }
        }
    }
    seen.sort_by(f32::total_cmp);
    assert!(seen.len() > 40, "{} stroke pixels", seen.len());
    (seen[seen.len() / 2], seen[seen.len() / 10], shot)
}

#[test]
fn labels_read_over_light_dark_and_busy_backdrops() {
    use crate::theme::{SECONDARY, TextSurface, Theme};
    let flat = |v: u8| move |_: u32, _: u32| [v, v, v, 255];
    let white = flat(255);
    let black = flat(0);
    let middle = flat(128);
    let page = |x: u32, y: u32| {
        if y % 9 < 5 && x % 5 < 3 {
            [40, 40, 40, 255]
        } else {
            [255; 4]
        }
    };
    let backdrops: [(&str, Scenery); 4] = [
        ("white", &white),
        ("black", &black),
        ("grey", &middle),
        ("busy", &page),
    ];
    for theme in [Theme::Liquid, Theme::Frosted] {
        let p = theme.palette().with_text_contrast(true);
        for (name, backdrop) in backdrops {
            let lens = |x, y| match theme {
                Theme::Frosted => render::frost_pixel(backdrop(x, y)),
                _ => render::glass_pixel(backdrop(x, y)),
            };
            for size in [11.0, 12.0, 15.0, 22.0] {
                for alpha in [1.0, SECONDARY, crate::theme::TERTIARY] {
                    let (typical, weak, shot) =
                        stroke_contrast(&p, &lens, size, alpha, TextSurface::Body);
                    assert!(
                        typical >= 4.5,
                        "{theme:?} over {name}, {size} DIP at {alpha}: {typical:.1}, weakest {weak:.1}"
                    );
                    shot.still(&format!("{theme:?}-{name}-{size}-{alpha}"));
                }
            }
        }
    }
}
