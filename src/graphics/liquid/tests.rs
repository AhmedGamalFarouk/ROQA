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
fn notch_glass_filters_the_flares_and_rail_together() {
    let mut renderer = render::Renderer::new().unwrap();
    let body = layout::notch_body(440, 96, layout::NOTCH_EXPANDED);
    let tabs = layout::Rail {
        count: 6,
        active: 0,
        expansion: [0.; 7],
    };
    let surface = notch_surface::NotchSurface::new(body.with_tabs(96, 1., Some(tabs)), 40.);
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
        assert_eq!((frame.width, frame.height), (388, 160));
        for (x, y) in [
            (10, 1),
            (376, 1),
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

/// Reuse the blue test backdrop. Sample the Weather glyph at the old
/// fade-out boundary and the panel either side of the former ledge.
fn check_hover_frames(canvas: &Canvas, x: i32, y: i32) -> Result<()> {
    let mut scene = NotchScene {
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
        shelf_hover: false,
        shelf_all: None,
        clips: false,
        clips_paused: false,
        low_battery: false,
        tab: Tab::Media,
        rail: None,
        ring: None,
        eyes: None,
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
        water: None,
    };
    let tabs = crate::tabs::DEFAULT_ORDER;
    for amount in [0., 0.35, 0.65, 0.85, 1.] {
        let mut rail = layout::Rail {
            count: tabs.len(),
            active: 0,
            expansion: [0.; 7],
        };
        rail.expansion[1] = amount;
        scene.rail = Some(RailScene {
            layout: rail,
            tabs: &tabs,
            ind: 0.,
            pop: 1.,
            press: 0.,
        });
        canvas.paint_notch(&scene, None)?;
        let row = layout::rail_bounds(440, 96, 1., false, rail).unwrap();
        let weather = layout::rail_item(row, 96, rail, 1);
        let icon = x + weather.x + 3 + (5. * amount).round() as i32;
        let mut peak = 0;
        // SAFETY: both windows still cover the test area on the secondary display.
        // The screen DC is released before any assertions.
        unsafe {
            DwmFlush()?;
            DwmFlush()?;
            let dc = GetDC(None);
            let red = |dx, dy| GetPixel(dc, dx, dy).0 & 255;
            let above = red(x + 88, y + row.y - 2);
            let below = red(x + 88, y + row.y + 2);
            for dx in icon..icon + 16 {
                for dy in y + row.y + 7..y + row.y + 23 {
                    peak = peak.max(red(dx, dy));
                }
            }
            ReleaseDC(None, dc);
            assert!(
                above.abs_diff(below) < 20,
                "step at join: {above} to {below}"
            );
        }
        assert!(peak > 100, "glyph disappeared at {amount}: {peak}");
    }
    Ok(())
}
