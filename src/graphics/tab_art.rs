//! Direct2D drawing for the notch tabs and the mascot (features tabs-eyes): the hanging handle with its five
//! icons, the pages other than Media, the opacity layer that fades the pill out as a page fades in, and the
//! squash-capsule eyes. The icons are `glyphs.rs`, drawn in the theme and accent colours. Nothing here runs unless the host puts a rail, a page or eyes in the scene.

use super::*;
use crate::{
    eyes::{self, Eye},
    layout::NotchBody,
    tabs::Tab,
};
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN},
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
};

/// Draws `draw` at `opacity` (a layer), or directly at full opacity. The layer exists only for the open and
/// close frames, where the pill and a page cross-fade.
pub(super) fn faded(
    context: &ID2D1DeviceContext,
    opacity: f32,
    draw: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if opacity >= 1.0 {
        return draw();
    }
    if opacity <= 0.0 {
        return Ok(());
    }
    let parameters = D2D1_LAYER_PARAMETERS1 {
        contentBounds: D2D_RECT_F {
            left: f32::MIN,
            top: f32::MIN,
            right: f32::MAX,
            bottom: f32::MAX,
        },
        geometricMask: ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity,
        opacityBrush: ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    };
    // SAFETY: context is live between surface BeginDraw/EndDraw; the layer is popped below on the same
    // context, whatever `draw` returns, and the parameters hold no COM references.
    unsafe { context.PushLayer(&parameters, None) };
    let drawn = draw();
    // SAFETY: balances the PushLayer above.
    unsafe { context.PopLayer() };
    drawn
}

/// The compact dot rail draws below the body, with the same capsule silhouette.
pub(super) fn rail(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    handle: &RailScene,
    surface: D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    let width = surface.right - surface.left;
    let media = scene.track.is_some();
    let Some(hang) = layout::rail_bounds(
        width as i32,
        scene.dpi,
        scene.progress,
        media,
        handle.layout,
    ) else {
        return Ok(());
    };
    let shape = D2D_RECT_F {
        left: surface.left + hang.x as f32,
        top: surface.top + hang.y as f32,
        right: surface.left + (hang.x + hang.width) as f32,
        bottom: surface.top + (hang.y + hang.height) as f32,
    };
    let ears = (layout::RAIL_EARS * scale).round().min(hang.height as f32);
    let radius = layout::rail_radius(
        NotchBody {
            left: hang.x,
            width: hang.width,
            height: hang.height,
            ears: ears as i32,
        },
        scene.dpi,
    );
    let outline = notch_outline(context, &shape, radius, ears)?;
    // SAFETY: context is live between surface BeginDraw/EndDraw; brushes and geometry are scoped to this draw.
    unsafe {
        // The names sit on this fill, so a glass theme backs it fully opaquely (no backdrop text doubles).
        let Rgba(red, green, blue, alpha) = p.body;
        let alpha = if p.rim.is_some() { 1.0 } else { alpha };
        let fill = context.CreateSolidColorBrush(&color(Rgba(red, green, blue, alpha)), None)?;
        context.FillGeometry(&outline, &fill, None);
        // While the handle grows out of the panel its items stay inside it.
        context.PushAxisAlignedClip(&shape, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
    let drawn = items(context, scene, handle, hang, surface, p);
    // SAFETY: balances the PushAxisAlignedClip above on the same live context.
    unsafe { context.PopAxisAlignedClip() };
    drawn
}

fn rail_font(scale: f32) -> Font {
    Font {
        family: TEXT_FONT,
        size: CAPTION * scale,
        weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    }
}

/// A cell scaled about its centre (the indicator's squash, the press).
fn squashed(cell: D2D_RECT_F, (sx, sy): (f32, f32)) -> D2D_RECT_F {
    let (mx, my) = (
        (cell.left + cell.right) / 2.0,
        (cell.top + cell.bottom) / 2.0,
    );
    let (hx, hy) = (
        (cell.right - cell.left) / 2.0 * sx,
        (cell.bottom - cell.top) / 2.0 * sy,
    );
    D2D_RECT_F {
        left: mx - hx,
        top: my - hy,
        right: mx + hx,
        bottom: my + hy,
    }
}

/// Quiet glyphs at rest, the selected one in selected ink; only the hovered one opens into glyph and name.
fn items(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    handle: &RailScene,
    hang: Bounds,
    surface: D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    let reveal = motion::reveal(scene.progress);
    let rect = |item: Bounds| D2D_RECT_F {
        left: surface.left + item.x as f32,
        top: surface.top + item.y as f32,
        right: surface.left + (item.x + item.width) as f32,
        bottom: surface.top + (item.y + item.height) as f32,
    };
    let capsule = |cell: D2D_RECT_F, colour: D2D1_COLOR_F| -> Result<()> {
        // SAFETY: the brush and rounded fill belong to the live frame context.
        unsafe {
            let brush = context.CreateSolidColorBrush(&colour, None)?;
            context.FillRoundedRectangle(&rounded(cell, (cell.bottom - cell.top) / 2.0), &brush);
        }
        Ok(())
    };
    for (index, &tab) in handle.tabs.iter().enumerate() {
        let cell = rect(layout::rail_item(hang, scene.dpi, handle.layout, index));
        let expansion = handle.layout.expansion[index].clamp(0.0, 1.0);
        let active = index == handle.layout.active;
        // With nothing playing the Media slot is the idle page "Now" with its clock (`cook/design/idle-page.md`).
        let (glyph, name) = if tab == Tab::Media && scene.track.is_none() {
            (Glyph::Clock, crate::tabs::IDLE_NAME)
        } else {
            (Glyph::tab(tab), tab.name())
        };
        // High contrast: ink alone cannot tell the selected tab from the rest, so it keeps the solid capsule at rest too.
        let marked = p.high_contrast.is_some() && active;
        capsule(
            cell,
            with_alpha(
                p.ink,
                p.ink_alpha(if marked {
                    reveal
                } else {
                    HOVER * expansion * reveal
                }),
            ),
        )?;
        // High contrast fills the open cell solid ink, so ink on it vanishes: flip to the body colour there.
        let flipped = marked || p.high_contrast.is_some() && expansion >= 0.5;
        if expansion <= 0.65 {
            // At rest the tab is its glyph, fading as the cell opens into glyph and name.
            let fade = 1.0 - motion::smooth(expansion / 0.65);
            let (rest_ink, strength) = if marked {
                (p.on_ink, 1.0)
            } else if active {
                (p.rail_selected_ink(), 1.0)
            } else {
                (p.ink, TERTIARY)
            };
            let middle = (cell.left + cell.right) / 2.0;
            glyphs::draw(
                context,
                pixel_square(
                    middle - 7.0 * scale,
                    (cell.top + cell.bottom) / 2.0 - 7.0 * scale,
                    14.0 * scale,
                ),
                glyph,
                with_alpha(rest_ink, p.ink_alpha(strength * fade * reveal)),
            )?;
            continue;
        }
        let alpha = motion::smooth((expansion - 0.65) / 0.35) * reveal;
        let ink = with_alpha(
            match (p.high_contrast.is_some(), flipped, active) {
                (false, _, true) => p.rail_selected_ink(),
                (true, true, _) => p.on_ink,
                _ => p.ink,
            },
            p.ink_alpha(alpha),
        );
        // A horizontal glyph/name pair keeps the expanded capsule only 24 DIP high.
        glyphs::draw(
            context,
            pixel_square(
                cell.left + 8.0 * scale,
                cell.top + (cell.bottom - cell.top - 16.0 * scale) / 2.0,
                16.0 * scale,
            ),
            glyph,
            ink,
        )?;
        draw_text(
            context,
            name,
            &rail_font(scale),
            D2D_RECT_F {
                left: cell.left + 28.0 * scale,
                right: cell.right - 6.0 * scale,
                ..cell
            },
            ink,
        )?;
    }
    // The accent indicator travels through the current moving centres on the existing slide clock.
    let mut indicator = rect(layout::rail_slot(
        hang,
        scene.dpi,
        handle.layout,
        handle.ind,
    ));
    // At rest the selected glyph's own ink marks it: a blob over the glyph would hide it.
    if indicator.bottom - indicator.top <= 9.0 * scale {
        return Ok(());
    }
    // A 14 x 3 dash, 1.5 DIPs above the rail's bottom edge: clear of its rounded corners.
    let middle = (indicator.left + indicator.right) / 2.0;
    indicator.bottom = surface.top + (hang.y + hang.height) as f32 - 1.5 * scale;
    indicator.top = indicator.bottom - 3.0 * scale;
    indicator.left = middle - 7.0 * scale;
    indicator.right = middle + 7.0 * scale;
    let press = 1.0 - 0.07 * handle.press;
    capsule(
        squashed(indicator, ((1.06 - 0.06 * handle.pop) * press, press)),
        with_alpha(p.accent, p.ink_alpha(reveal)),
    )
}

/// What a page draws with: the frame's context, the body's corner, the scale, the page's reveal and the palette.
/// Everything is placed in DIPs from the body's corner on the shared grid (`layout`: 16 margins, the header row, the
/// content from `BODY_Y`, 8 gutters, 24 high chips, 14 radius tiles), so no page measures its own padding.
struct Page<'a> {
    context: &'a ID2D1DeviceContext,
    body: &'a D2D_RECT_F,
    scale: f32,
    reveal: f32,
    dpi: u32,
    p: &'a Palette,
}

const LEAD: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_LEADING;
const MIDDLE: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_CENTER;
const NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
const SEMI: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;
const BOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_BOLD;

impl Page<'_> {
    fn ink(&self, alpha: f32) -> D2D1_COLOR_F {
        with_alpha(self.p.ink, self.p.ink_alpha(alpha * self.reveal))
    }
    fn text_ink(&self, alpha: f32, surface: crate::theme::TextSurface) -> TextPaint {
        text_ink(self.p, alpha, self.reveal, surface, false)
    }
    fn icon(&self, alpha: f32) -> D2D1_COLOR_F {
        tint(
            self.p
                .icon_ink(alpha, self.reveal, crate::theme::TextSurface::Raised, false),
        )
    }
    fn accent(&self, alpha: f32) -> D2D1_COLOR_F {
        with_alpha(self.p.accent, self.p.ink_alpha(alpha * self.reveal))
    }
    fn on_accent(&self) -> TextPaint {
        text_ink(
            self.p,
            1.0,
            self.reveal,
            crate::theme::TextSurface::Primary,
            false,
        )
    }
    /// A rect from DIPs off the body's corner.
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.body.left + x * self.scale,
            top: self.body.top + y * self.scale,
            right: self.body.left + (x + w) * self.scale,
            bottom: self.body.top + (y + h) * self.scale,
        }
    }
    /// A layout slot, already in pixels from the body's corner.
    fn slot(&self, slot: Bounds) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.body.left + slot.x as f32,
            top: self.body.top + slot.y as f32,
            right: self.body.left + (slot.x + slot.width) as f32,
            bottom: self.body.top + (slot.y + slot.height) as f32,
        }
    }
    fn font(&self, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT) -> Font {
        Font {
            family: TEXT_FONT,
            size: size * self.scale,
            weight,
            designator: 1.0,
            align,
        }
    }
    /// Display face, tabular digits first (the time's am/pm is smaller).
    fn display(&self, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT) -> Font {
        Font {
            family: DISPLAY_FONT,
            designator: TIME_DESIGNATOR,
            ..self.font(size, weight, align)
        }
    }
    fn text(
        &self,
        text: &str,
        font: &Font,
        rect: D2D_RECT_F,
        colour: impl Into<TextPaint>,
    ) -> Result<()> {
        draw_text(self.context, text, font, rect, colour)
    }
    /// A filled rounded rect, a capsule without a radius (in DIPs).
    fn fill(&self, rect: D2D_RECT_F, radius: Option<f32>, colour: D2D1_COLOR_F) -> Result<()> {
        let radius = radius.map_or((rect.bottom - rect.top) / 2.0, |dips| dips * self.scale);
        // SAFETY: a brush and a fill on the frame's own device context.
        unsafe {
            let brush = self.context.CreateSolidColorBrush(&colour, None)?;
            self.context
                .FillRoundedRectangle(&rounded(rect, radius), &brush);
        }
        Ok(())
    }
    /// A soft tile on the grid's 14 radius.
    fn tile(&self, rect: D2D_RECT_F) -> Result<()> {
        self.fill(rect, Some(layout::TILE_RADIUS), self.ink(RAISED))
    }
    /// A page button: a filled capsule. The one primary action of a page is a solid accent capsule with dark ink;
    /// the others are a faint ink fill with ink text.
    fn chip(&self, rect: D2D_RECT_F, label: &str) -> Result<()> {
        // Presets (Focus among them) are equal choices; only a running timer's Pause or Resume leads.
        let primary = matches!(label, "Pause" | "Resume");
        let (fill, ink) = if primary {
            (self.accent(1.0), self.on_accent())
        } else if matches!(label, "Focus" | "Remind" | "Stopwatch") {
            // The modes sit a step quieter than the plain times.
            (
                self.ink(RAISED),
                self.text_ink(STRONG, crate::theme::TextSurface::Raised),
            )
        } else {
            (
                self.ink(SELECTED),
                self.text_ink(STRONG, crate::theme::TextSurface::Selected),
            )
        };
        self.fill(rect, None, fill)?;
        self.text(label, &self.font(CAPTION, SEMI, MIDDLE), rect, ink)
    }
    /// A page's one-line message, with the chip under it its state asks for: "Set city" without a place,
    /// "Refresh" to retry a read (a dim "Updating..." that ignores the pointer while one runs).
    fn message(&self, text: &str, action: crate::weather::Action) -> Result<()> {
        use crate::weather::Action;
        self.text(
            text,
            &self.font(BODY, NORMAL, LEAD),
            self.at(layout::PAD, layout::BODY_Y, 328.0, 18.0),
            self.text_ink(STRONG, crate::theme::TextSurface::Body),
        )?;
        let slot = self.slot(layout::page_button(0, 0, self.dpi));
        match action {
            Action::None => {}
            Action::SetCity => self.chip(slot, "Set city")?,
            Action::Refresh(false) => self.chip(slot, "Refresh")?,
            Action::Refresh(true) => {
                self.fill(slot, None, self.ink(RAISED))?;
                self.text(
                    "Updating...",
                    &self.font(CAPTION, SEMI, MIDDLE),
                    slot,
                    text_ink(
                        self.p,
                        TERTIARY,
                        self.reveal,
                        crate::theme::TextSurface::Raised,
                        true,
                    ),
                )?;
            }
        }
        Ok(())
    }
    /// The footer line, unless the power notice has its row.
    fn footer(&self, scene: &NotchScene, text: &str, alpha: f32) -> Result<()> {
        if scene.notice.is_some() || text.is_empty() {
            return Ok(());
        }
        let (x, y, w, h) = layout::footer(scene.track.is_some());
        self.text(
            text,
            &self.font(FOOTER_SIZE, NORMAL, LEAD),
            self.at(x, y, w, h),
            self.text_ink(alpha, crate::theme::TextSurface::Body),
        )
    }
}

/// A page other than Media (`tab`, and whether it is the one leaving a switch): the shared header (title, the
/// mascot's resting eyes, the tune disc at the top right) and its content, all at `reveal` so they arrive as the
/// pill's content leaves.
pub(super) fn page(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    (tab, leaving): (Tab, bool),
    body: &D2D_RECT_F,
    scale: f32,
    reveal: f32,
    p: &Palette,
) -> Result<()> {
    if reveal <= 0.0 {
        return Ok(());
    }
    let g = Page {
        context,
        body,
        scale,
        reveal,
        dpi: scene.dpi,
        p,
    };
    // A tab switch slides the page in from the side it came from: the title and clock first, the content a
    // beat later (the stagger).
    let slide = |lag: f32| {
        let t = ((scene.fx.page - lag) / (1.0 - lag)).clamp(0.0, 1.0);
        // The page that leaves slides out the other way, as the new one comes in.
        let offset = if leaving {
            -scene.fx.dir * 18.0 * scale * motion::smooth(t)
        } else {
            scene.fx.dir * 18.0 * scale * (1.0 - motion::smooth(t))
        };
        // SAFETY: a transform on the frame's live context; the notch resets it after the page.
        unsafe { context.SetTransform(&Matrix3x2::translation(offset, 0.0)) };
    };
    slide(0.0);
    if tab == Tab::Dhikr
        && let Some(read) = scene.reading
    {
        return reading_page(&g, read);
    }
    let cue = focus_cue(scene.timer).filter(|_| tab == Tab::Timer);
    let title = match scene.weather.filter(|_| tab == Tab::Weather) {
        Some(view) => view.title.as_str(),
        None => match scene
            .timer
            .filter(|view| tab == Tab::Timer && !view.label.is_empty() && cue.is_none())
        {
            Some(view) => view.label.as_str(),
            None => tab.name(),
        },
    };
    if tab == Tab::Shelf {
        shelf_switch(&g, scene)?;
    } else {
        g.text(
            title,
            &g.font(LABEL, SEMI, LEAD),
            g.slot(layout::page_title(scene.dpi)),
            g.text_ink(1.0, crate::theme::TextSurface::Body),
        )?;
    }
    // The mascot keeps a small watch in the header's middle, leaning to a running countdown.
    // Without prayer times the Dhikr header's message takes the eyes' place (`dhikr_entry`).
    let said = tab == Tab::Dhikr
        && scene
            .dhikr
            .is_some_and(|view| matches!(view.entry, crate::dhikr::Entry::Message(..)));
    if let Some(frame) = scene.eyes.filter(|_| !said) {
        let toward =
            if tab == Tab::Timer && scene.timer.is_some_and(|view| !view.done && !view.paused) {
                -5.0
            } else {
                0.0
            };
        let middle = (body.right - body.left) / scale / 2.0;
        let eyes = (middle, layout::HEAD_Y + layout::HEAD_EYES.1 / 2.0, 0.55);
        panel_eyes(context, body, scale, reveal, frame, (eyes, toward), p)?;
    }
    if tab == Tab::Weather && scene.weather.is_some_and(|view| view.message.is_none()) {
        days_disc(&g, scene)?;
    }
    // The idle Timer's header names what Focus does (or that the last one finished): the chips ask "How long?".
    let idle = match scene.timer {
        _ if tab != Tab::Timer => None,
        Some(view) if view.done => Some("Done. Rest a little."),
        Some(_) => None,
        None => Some("25 min work, 5 min rest."),
    };
    if let Some(cue) = cue.as_deref().or(idle) {
        g.text(
            cue,
            &g.font(
                11.0,
                NORMAL,
                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
            ),
            g.slot(layout::header_cue(scene.dpi)),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )?;
    }
    slide(0.25);
    match tab {
        Tab::Timer => timer_page(&g, scene),
        Tab::Shelf => shelf_page(&g, scene),
        Tab::Weather => weather_page(&g, scene),
        Tab::Prayer => prayer_page(&g, scene),
        Tab::Widgets => today_page(&g, scene),
        Tab::Dhikr => dhikr_page(&g, scene),
        _ => Ok(()),
    }
}

/// The Today page: three soft tiles. Water shows the glasses against the goal and one `+1` Lamp capsule (the only
/// press on the page); the date tile shows the day, the weekday and the Hijri date; System shows three meters
/// (Lamp fills, read only while the page is open).
fn today_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(today) = scene.today else {
        return Ok(());
    };
    for (x, y, w, h) in layout::TODAY_TILES {
        g.tile(g.at(x, y, w, h))?;
    }
    let [(wx, wy, ..), (cx, cy, cw, _), (sx, sy, sw, _)] = layout::TODAY_TILES;
    g.text(
        "Water",
        &g.font(CAPTION, NORMAL, LEAD),
        g.at(wx + 12.0, wy + 8.0, 60.0, 14.0),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
    )?;
    g.text(
        &format!("{}/{}", today.drank, today.goal),
        &g.display(HERO_S, SEMI, LEAD),
        g.at(wx + 12.0, wy + 22.0, 52.0, 28.0),
        g.text_ink(1.0, crate::theme::TextSurface::Raised),
    )?;
    let bar = g.at(wx + 12.0, wy + 56.0, 40.0, 5.0);
    g.fill(bar, None, g.ink(SELECTED))?;
    let share = (f32::from(today.drank) / f32::from(today.goal.max(1))).min(1.0);
    if share > 0.0 {
        let width = ((bar.right - bar.left) * share).max(5.0 * g.scale);
        g.fill(
            D2D_RECT_F {
                right: bar.left + width,
                ..bar
            },
            None,
            g.accent(1.0),
        )?;
    }
    let (px, py, pw, ph) = layout::TODAY_PLUS;
    let plus = g.at(px, py, pw, ph);
    g.fill(plus, None, g.accent(1.0))?;
    g.text("+1", &g.font(BODY, SEMI, MIDDLE), plus, g.on_accent())?;
    g.text(
        &today.day.to_string(),
        &g.display(TIMER, SEMI, LEAD),
        g.at(cx + 12.0, cy + 6.0, cw - 24.0, 36.0),
        g.text_ink(1.0, crate::theme::TextSurface::Raised),
    )?;
    g.text(
        &format!("{}, {}", today.weekday, today.month),
        &g.font(CAPTION, NORMAL, LEAD),
        g.at(cx + 12.0, cy + 40.0, cw - 20.0, 14.0),
        g.text_ink(STRONG, crate::theme::TextSurface::Raised),
    )?;
    g.text(
        &today.hijri,
        &g.font(CAPTION, NORMAL, LEAD),
        g.at(cx + 12.0, cy + 55.0, cw - 20.0, 12.0),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
    )?;
    for (row, (label, meter)) in ["CPU", "Memory", "Disk"]
        .iter()
        .zip(today.meters)
        .enumerate()
    {
        let top = sy + 8.0 + 21.0 * row as f32;
        g.text(
            label,
            &g.font(CAPTION, NORMAL, LEAD),
            g.at(sx + 12.0, top, 40.0, 14.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
        )?;
        let bar = g.at(sx + 54.0, top + 5.0, sw - 54.0 - 12.0, 4.0);
        let Some(width) = meter_width(meter, bar.right - bar.left, 4.0 * g.scale) else {
            // No sample yet: an ellipsis, not an empty track that would read as 0%.
            g.text(
                MEASURING,
                &g.font(CAPTION, NORMAL, LEAD),
                g.at(sx + 54.0, top, sw - 54.0 - 12.0, 14.0),
                g.text_ink(TERTIARY, crate::theme::TextSurface::Raised),
            )?;
            continue;
        };
        g.fill(bar, None, g.ink(SELECTED))?;
        if width > 0.0 {
            g.fill(
                D2D_RECT_F {
                    right: bar.left + width,
                    ..bar
                },
                None,
                g.accent(1.0),
            )?;
        }
    }
    Ok(())
}

const MEASURING: &str = "\u{2026}"; // fits the 38 DIPs beside the label (tested)
/// A Today meter's fill over a `track` wide bar: `None` before the first sample, 0 for a real 0% (the empty
/// track), else at least `min` so a low reading still shows.
fn meter_width(meter: Option<u8>, track: f32, min: f32) -> Option<f32> {
    meter.map(|percent| match percent {
        0 => 0.0,
        _ => (track * f32::from(percent.min(100)) / 100.0).max(min),
    })
}

/// The Timer page. Running or paused: the digits at the left, the controls right of them, the progress capsule
/// across the grid (a Pomodoro draws its round as segments, focus long, breaks short, the last one the long
/// break) and the countdown's full length under it. Idle or just finished: one line and the presets as capsules.
fn timer_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(view) = scene.timer.filter(|view| !view.done) else {
        // Idle, or the last one just finished: the preset buttons start the next (the header says which).
        for (index, control) in crate::timer::controls(scene.timer).iter().enumerate() {
            let slot = layout::page_button(index, 0, scene.dpi);
            g.chip(g.slot(slot), &control.label())?;
        }
        g.chip(g.slot(layout::remind_button(scene.dpi)), "Remind")?;
        g.chip(g.slot(layout::watch_button(scene.dpi)), "Stopwatch")?;
        return reminder_rows(g, scene);
    };
    g.text(
        &view.panel,
        &g.display(TIMER, BOLD, LEAD),
        g.slot(layout::page_value(scene.dpi)),
        g.text_ink(
            if view.paused { SECONDARY } else { 1.0 },
            crate::theme::TextSurface::Body,
        ),
    )?;
    let controls = crate::timer::controls(Some(view));
    for (index, control) in controls.iter().enumerate() {
        let slot = layout::page_button(index, controls.len(), scene.dpi);
        g.chip(g.slot(slot), &control.label())?;
    }
    if view.watch {
        return g.text(
            &view.laps,
            &g.font(CAPTION, NORMAL, LEAD),
            g.at(layout::PAD, layout::MODE_ROW, 328.0, 14.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        );
    }
    // The word beside the digits (about 16 DIPs a glyph at this size), skipped when the controls need the room.
    let word_left = layout::PAD + 16.0 * view.panel.chars().count() as f32 + 6.0;
    let controls_left =
        layout::NOTCH_EXPANDED.width - layout::PAD - 56.0 - 64.0 * (controls.len() - 1) as f32;
    if word_left + 44.0 <= controls_left {
        g.text(
            if view.paused { "Paused" } else { "left" },
            &g.font(CAPTION, NORMAL, LEAD),
            g.at(word_left, 66.0, 44.0, 14.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )?;
    }
    timer_bar(g, view)?;
    if view.paused {
        g.text(
            &format!("Paused at {}", view.panel),
            &g.font(CAPTION, NORMAL, LEAD),
            g.at(layout::PAD, layout::MODE_ROW, 200.0, 14.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )?;
    }
    Ok(())
}

/// A Focus round's header cue, "Focus · 1 of 4": only while a focus segment (an even one) is the current one.
fn focus_cue(view: Option<&crate::timer::View>) -> Option<String> {
    let (at, count) = view.filter(|view| !view.done && !view.watch)?.cycle?;
    (at % 2 == 0).then(|| format!("Focus · {} of {}", at / 2 + 1, count.div_ceil(2)))
}

/// The waiting reminders under the presets: the time, the words and a quiet cancel on each row.
fn reminder_rows(g: &Page, scene: &NotchScene) -> Result<()> {
    for (index, (time, words)) in scene.reminders.iter().enumerate() {
        let row = g.slot(layout::remind_row(index, scene.dpi));
        let cancel = g.slot(layout::remind_cancel(index, scene.dpi));
        let time_end = row.left + 52.0 * g.scale;
        let font = g.font(CAPTION, NORMAL, LEAD);
        let across = D2D_RECT_F {
            right: time_end,
            ..row
        };
        g.text(
            time,
            &font,
            across,
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )?;
        let across = D2D_RECT_F {
            left: time_end + 4.0 * g.scale,
            right: cancel.left,
            ..row
        };
        g.text(
            words,
            &font,
            across,
            g.text_ink(STRONG, crate::theme::TextSurface::Body),
        )?;
        let side = 12.0 * g.scale;
        let square = pixel_square(
            cancel.left + (cancel.right - cancel.left - side) / 2.0,
            cancel.top + (cancel.bottom - cancel.top - side) / 2.0,
            side,
        );
        glyphs::draw(g.context, square, Glyph::Close, g.icon(TERTIARY))?;
    }
    Ok(())
}

/// The countdown's capsule: one track with its fill, or for a Pomodoro the round's segments (focus 4 units, a
/// short break 2, the closing long break 3) where finished ones are full, the current one fills with the time
/// gone and the rest wait. Paused dims the fill.
fn timer_bar(g: &Page, view: &crate::timer::View) -> Result<()> {
    let (y, height, gap) = (96.0, 6.0, 4.0);
    let width = layout::NOTCH_EXPANDED.width - 2.0 * layout::PAD;
    let elapsed = view.elapsed();
    let (current, count) = view
        .cycle
        .map_or((0, 1), |(at, count)| (usize::from(at), usize::from(count)));
    let weight = |index: usize| match (view.cycle, index) {
        (None, _) => 1.0,
        (_, index) if index % 2 == 0 => 4.0,
        (_, index) if index + 1 == count => 3.0,
        _ => 2.0,
    };
    let unit = (width - gap * (count - 1) as f32) / (0..count).map(weight).sum::<f32>();
    let lit = g.accent(if view.paused { 0.5 } else { 1.0 });
    let mut left = layout::PAD;
    for index in 0..count {
        let segment = g.at(left, y, unit * weight(index), height);
        g.fill(segment, None, g.ink(SELECTED))?;
        let share = match index.cmp(&current) {
            std::cmp::Ordering::Less => 1.0,
            std::cmp::Ordering::Equal => elapsed,
            std::cmp::Ordering::Greater => 0.0,
        };
        // The running segment shows its start at once, so a fresh countdown never reads unstarted.
        if share > 0.0 || index == current {
            // A started segment never draws narrower than a capsule's own height.
            let wide = (segment.right - segment.left) * share;
            let part = D2D_RECT_F {
                right: segment.left + wide.max(height * g.scale),
                ..segment
            };
            g.fill(part, None, lit)?;
        }
        left += unit * weight(index) + gap;
    }
    Ok(())
}

/// The Shelf page: empty, a soft dashed drop zone with its hint and an Add files capsule; otherwise Add files in
/// the header's action slot, the file capsules in a two column grid and, after a removal, Undo in the grid's
/// free cell.
fn shelf_page(g: &Page, scene: &NotchScene) -> Result<()> {
    if scene.clips {
        return copied_page(g, scene);
    }
    let empty = scene.shelf.first().is_some_and(|slot| slot.add);
    if empty {
        let zone = g.slot(layout::shelf_zone(scene.dpi));
        g.tile(zone)?;
        drop_zone(g.context, zone, g.scale, g.ink(SELECTED))?;
        glyphs::draw(
            g.context,
            g.at(layout::PAD + 20.0, 66.0, 20.0, 20.0),
            Glyph::Shelf,
            g.icon(SECONDARY),
        )?;
        g.text(
            "Drop a file here.",
            &g.font(LABEL, SEMI, LEAD),
            g.at(layout::PAD + 56.0, 58.0, 250.0, 20.0),
            g.text_ink(STRONG, crate::theme::TextSurface::Raised),
        )?;
        g.text(
            "It will wait.",
            &g.font(CAPTION, NORMAL, LEAD),
            g.at(layout::PAD + 56.0, 80.0, 250.0, 16.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
        )?;
    }
    shelf_tools(g, scene)?;
    shelf_row(g.context, scene, g.body, g.scale, g.p)
}

/// Secondary actions appear on page hover, away from the focal row.
fn shelf_tools(g: &Page, scene: &NotchScene) -> Result<()> {
    if scene.clips {
        // Pause holds the corner in every state; nothing copied yet has nothing to clear. Paused is the
        // held SELECTED fill at full ink, never Lamp: it is not the page's primary action.
        let (pause, ink, fill) = if scene.clips_paused {
            ("Resume", 1.0, SELECTED)
        } else {
            ("Pause", STRONG, HOVER)
        };
        let clear = (!scene.shelf.is_empty()).then_some(("Clear", false, STRONG, HOVER));
        for (label, at, ink, fill) in clear.into_iter().chain([(pause, true, ink, fill)]) {
            let slot = g.slot(layout::copied_button(scene.dpi, at));
            g.fill(slot, None, g.ink(fill))?;
            g.text(
                label,
                &g.font(CAPTION, NORMAL, MIDDLE),
                slot,
                g.text_ink(ink, crate::theme::TextSurface::Hover),
            )?;
        }
        if scene.clips_paused && !scene.shelf.is_empty() {
            g.text(
                "Paused. New copies stay out.",
                &g.font(CAPTION, NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING),
                g.at(layout::PAD + 192.0, 88.0, 136.0, 24.0),
                g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
            )?;
        }
    } else {
        // The add button is always there: a quiet disc with a plus.
        let slot = g.slot(layout::shelf_action(scene.dpi, false));
        g.fill(slot, None, g.ink(HOVER))?;
        let side = 16.0 * g.scale;
        glyphs::draw(
            g.context,
            pixel_square(
                (slot.left + slot.right - side) / 2.0,
                (slot.top + slot.bottom - side) / 2.0,
                side,
            ),
            Glyph::Add,
            g.icon(STRONG),
        )?;
    }
    if scene.shelf_undo {
        g.chip(g.slot(layout::shelf_action(scene.dpi, true)), "Undo")?;
    }
    if let Some(all) = scene.shelf_all.filter(|_| !scene.clips) {
        take_all_chip(g, scene, all)?;
    }
    Ok(())
}

/// The neutral "Drag all N" chip (never Lamp): a two-bar grip and the count. Hover (and its drag) deepens the
/// fill to 0.24, lifts the label to full ink and grows it 1.04.
fn take_all_chip(g: &Page, scene: &NotchScene, all: crate::graphics::ShelfAll) -> Result<()> {
    let hover = if all.dragging { 1.0 } else { all.hover };
    let rest = g.slot(layout::shelf_take_all(scene.dpi, false));
    let grow = 1.0 + 0.04 * hover;
    let (cx, cy) = (
        (rest.left + rest.right) / 2.0,
        (rest.top + rest.bottom) / 2.0,
    );
    let (hw, hh) = (
        (rest.right - rest.left) * grow / 2.0,
        (rest.bottom - rest.top) * grow / 2.0,
    );
    let rect = D2D_RECT_F {
        left: cx - hw,
        top: cy - hh,
        right: cx + hw,
        bottom: cy + hh,
    };
    g.fill(rect, None, g.ink(SELECTED + (0.24 - SELECTED) * hover))?;
    for dy in [-2.0, 2.0] {
        let top = cy + (dy - 0.875) * g.scale;
        let bar = D2D_RECT_F {
            left: rect.left + 12.0 * g.scale,
            top,
            right: rect.left + 20.0 * g.scale,
            bottom: top + 1.75 * g.scale,
        };
        g.fill(bar, None, g.ink(SECONDARY))?;
    }
    let label = D2D_RECT_F {
        left: rect.left + 26.0 * g.scale,
        ..rect
    };
    g.text(
        &format!("Drag all {}", all.count),
        &g.font(CAPTION, SEMI, LEAD),
        label,
        g.text_ink(
            STRONG + (1.0 - STRONG) * hover,
            crate::theme::TextSurface::Selected,
        ),
    )
}

/// The Files | Copied switch stays neutral so the focal row leads.
fn shelf_switch(g: &Page, scene: &NotchScene) -> Result<()> {
    let half = |index: usize| g.slot(layout::shelf_switch(scene.dpi, index));
    let (files, copied) = (half(0), half(1));
    g.fill(
        D2D_RECT_F {
            right: copied.right,
            ..files
        },
        None,
        g.ink(RAISED),
    )?;
    for (index, rect, label) in [(0, files, "Files"), (1, copied, "Copied")] {
        let on = (index == 1) == scene.clips;
        if on {
            g.fill(rect, None, g.ink(SELECTED))?;
        }
        let ink = g.text_ink(
            if on { 1.0 } else { STRONG },
            crate::theme::TextSurface::Stacked,
        );
        g.text(label, &g.font(CAPTION, NORMAL, MIDDLE), rect, ink)?;
    }
    Ok(())
}

/// The Copied list: secondary hover actions and two clips; empty is a soft
/// tile with a short line (no outline: only the drop zone has one).
fn copied_page(g: &Page, scene: &NotchScene) -> Result<()> {
    if scene.shelf.is_empty() {
        let zone = g.slot(layout::shelf_zone(scene.dpi));
        g.tile(zone)?;
        glyphs::draw(
            g.context,
            pixel_square(
                zone.left + 16.0 * g.scale,
                zone.top + 18.0 * g.scale,
                20.0 * g.scale,
            ),
            Glyph::File,
            g.icon(STRONG),
        )?;
        let at = |dy: f32, h: f32| g.at(layout::PAD + 48.0, layout::BODY_Y + dy, 270.0, h);
        let (title, line) = if scene.clips_paused {
            ("Copying paused.", "New copies stay out.")
        } else {
            ("Nothing copied yet.", "Copy some text. It waits here.")
        };
        g.text(
            title,
            &g.font(LABEL, SEMI, LEAD),
            at(9.0, 18.0),
            g.text_ink(STRONG, crate::theme::TextSurface::Raised),
        )?;
        g.text(
            line,
            &g.font(CAPTION, NORMAL, LEAD),
            at(28.0, 16.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
        )?;
        return shelf_tools(g, scene);
    }
    shelf_tools(g, scene)?;
    shelf_row(g.context, scene, g.body, g.scale, g.p)
}

/// The empty shelf's soft drop zone: a dashed r14 outline, the one outline in the grammar.
fn drop_zone(
    context: &ID2D1DeviceContext,
    zone: D2D_RECT_F,
    scale: f32,
    colour: D2D1_COLOR_F,
) -> Result<()> {
    use windows::Win32::Graphics::Direct2D::{
        D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM, D2D1_LINE_JOIN_ROUND,
        D2D1_STROKE_STYLE_PROPERTIES, ID2D1Factory,
    };
    // SAFETY: a factory, a stroke style and a brush local to this draw, on the frame's live context.
    unsafe {
        let factory: ID2D1Factory = context.GetFactory()?;
        let dashes = [0.1_f32, 2.4];
        let style = factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 1.0,
                dashStyle: D2D1_DASH_STYLE_CUSTOM,
                dashOffset: 0.0,
            },
            Some(&dashes),
        )?;
        let brush = context.CreateSolidColorBrush(&colour, None)?;
        context.DrawRoundedRectangle(
            &rounded(zone, layout::TILE_RADIUS * scale),
            &brush,
            1.5 * scale,
            &style,
        );
    }
    Ok(())
}

/// The Weather header's hours/days disc (`layout::days_button`): no fill on hours; on days the selected fill
/// and the accent glyph, both following the switch (`fx.days`).
fn days_disc(g: &Page, scene: &NotchScene) -> Result<()> {
    let days = scene.fx.days.clamp(0.0, 1.0);
    let disc = g.slot(layout::days_button(scene.dpi));
    g.fill(disc, None, g.ink(RAISED * days))?;
    let inset = ((disc.right - disc.left - 16.0 * g.scale) / 2.0).round();
    let square = D2D_RECT_F {
        left: disc.left + inset,
        top: disc.top + inset,
        right: disc.right - inset,
        bottom: disc.bottom - inset,
    };
    let (from, to) = (g.ink(STRONG), g.accent(1.0));
    let mix = |a: f32, b: f32| a + (b - a) * days;
    let colour = D2D1_COLOR_F {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    };
    glyphs::draw(g.context, square, Glyph::Ahead, colour)
}

/// Whether the range still fits after the condition on the 148 DIP left of the hours tile, 8 between them.
fn range_fits(cond: f32, range: f32) -> bool {
    cond + 8.0 + range <= 148.0
}

fn weather_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(view) = scene.weather else {
        return Ok(());
    };
    if let Some(message) = view.message {
        return g.message(message, view.action);
    }
    // A report 6 h old or more dims to the secondary ink.
    let hero = if view.stale { SECONDARY } else { 1.0 };
    glyphs::draw(
        g.context,
        g.at(layout::PAD, 40.0, 36.0, 36.0),
        Glyph::weather(view.icon),
        g.icon(hero),
    )?;
    g.text(
        &view.temp,
        &g.display(HERO_L, BOLD, LEAD),
        g.at(60.0, 36.0, 108.0, 42.0),
        g.text_ink(hero, crate::theme::TextSurface::Body),
    )?;
    // The hours (or the days) sit together on one soft tile filling the band, so the strip reads as a unit.
    const TILE_W: f32 = 168.0;
    let tile_x = layout::PAD + 328.0 - TILE_W;
    // The range shares the condition's line, ending 12 before the tile. A condition that leaves it no room (a long
    // rain line) keeps its whole text and the range hides: the days tile still has it.
    let cond_font = g.font(BODY, NORMAL, LEAD);
    let range_font = g.font(
        CAPTION,
        NORMAL,
        windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
    );
    let range_w = super::text_width(&view.range, &range_font)? / g.scale;
    let cond_w = super::text_width(&view.cond, &cond_font)? / g.scale;
    let range_shows = !view.range.is_empty() && range_fits(cond_w, range_w);
    let cond_end = tile_x - 12.0 - if range_shows { range_w + 8.0 } else { 0.0 };
    g.text(
        &view.cond,
        &cond_font,
        g.at(layout::PAD, 84.0, cond_end - layout::PAD, 16.0),
        g.text_ink(
            if view.rain { 1.0 } else { STRONG },
            crate::theme::TextSurface::Body,
        ),
    )?;
    if range_shows {
        g.text(
            &view.range,
            &range_font,
            g.at(tile_x - 12.0 - 60.0, 84.0, 60.0, 16.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )?;
    }
    g.tile(g.at(
        tile_x,
        layout::BODY_Y,
        TILE_W,
        layout::BODY_END - layout::BODY_Y,
    ))?;
    // The switch goes out then in: the hours fade and slide 8 left over its first half, the days fade in from
    // 8 right over the second (and back the other way). The tile stays.
    let t = scene.fx.days.clamp(0.0, 1.0);
    let (hours, days) = ((1.0 - 2.0 * t).max(0.0), (2.0 * t - 1.0).max(0.0));
    let shift = -8.0 * (1.0 - hours);
    // The cells share the tile: its width divided by the hours (or days) there are.
    let pitch = |count: usize| TILE_W / count.clamp(1, 4) as f32;
    let hour_pitch = pitch(view.hours.len());
    for (index, cell) in view
        .hours
        .iter()
        .take(4)
        .enumerate()
        .filter(|_| hours > 0.0)
    {
        let x = tile_x + hour_pitch * index as f32 + shift;
        g.text(
            &cell.label,
            &g.font(CAPTION, NORMAL, MIDDLE),
            g.at(x, 52.0, hour_pitch, 12.0),
            text_ink(
                g.p,
                SECONDARY,
                g.reveal * hours,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
        glyphs::draw(
            g.context,
            g.at(x + (hour_pitch - 14.0) / 2.0, 66.0, 14.0, 14.0),
            Glyph::weather(cell.icon),
            g.icon(STRONG * hours),
        )?;
        g.text(
            &cell.temp,
            &g.font(BODY, SEMI, MIDDLE),
            g.at(x, 83.0, hour_pitch, 14.0),
            text_ink(
                g.p,
                1.0,
                g.reveal * hours,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
    }
    // An empty side says why in the tile, in the side's own fade.
    for (shown, empty, x, line) in [
        (
            hours,
            view.hours.is_empty(),
            shift,
            "Hours return on next update",
        ),
        (
            days,
            view.days.is_empty(),
            8.0 * (1.0 - days),
            "Days arrive on next update",
        ),
    ] {
        if shown > 0.0 && empty {
            g.text(
                line,
                &g.font(CAPTION, NORMAL, MIDDLE),
                g.at(tile_x + x, 68.0, TILE_W, 16.0),
                text_ink(
                    g.p,
                    SECONDARY,
                    g.reveal * shown,
                    crate::theme::TextSurface::Raised,
                    false,
                ),
            )?;
        }
    }
    let shift = 8.0 * (1.0 - days);
    for (index, cell) in view.days.iter().take(4).enumerate().filter(|_| days > 0.0) {
        let x = tile_x + pitch(view.days.len()) * index as f32 + shift;
        let row = |y: f32, h: f32| g.at(x, y, pitch(view.days.len()), h);
        g.text(
            cell.label,
            &g.font(CAPTION, NORMAL, MIDDLE),
            row(51.0, 11.0),
            text_ink(
                g.p,
                SECONDARY,
                g.reveal * days,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
        glyphs::draw(
            g.context,
            g.at(x + (pitch(view.days.len()) - 14.0) / 2.0, 63.0, 14.0, 14.0),
            Glyph::weather(cell.icon),
            g.icon(STRONG * days),
        )?;
        g.text(
            &cell.hi,
            &g.font(BODY, SEMI, MIDDLE),
            row(78.0, 12.0),
            text_ink(
                g.p,
                1.0,
                g.reveal * days,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
        g.text(
            &cell.lo,
            &g.font(CAPTION, NORMAL, MIDDLE),
            row(91.0, 11.0),
            text_ink(
                g.p,
                SECONDARY,
                g.reveal * days,
                crate::theme::TextSurface::Raised,
                false,
            ),
        )?;
    }
    g.footer(scene, &view.footer, TERTIARY)
}

/// The footer line's size (DIPs): the CAPTION step of the type ladder, in a 13 DIP row (`layout::footer`).
const FOOTER_SIZE: f32 = CAPTION;

/// The Prayer page: the next prayer's name and the countdown as the hero at the left with the Hijri date under
/// them, the sun arc across its five stops at the right, and the five times as capsule chips along the bottom
/// (the next one in the accent wash, the current one brighter).
fn prayer_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(view) = scene.prayer else {
        return Ok(());
    };
    if let Some(message) = view.message {
        return g.message(message, view.action);
    }
    g.text(
        &view.next,
        &g.display(HERO_M, BOLD, LEAD),
        g.at(layout::PAD, 35.0, 176.0, 26.0),
        g.text_ink(1.0, crate::theme::TextSurface::Body),
    )?;
    g.text(
        &view.left,
        &g.display(LABEL, SEMI, LEAD),
        g.at(layout::PAD, 61.0, 176.0, 18.0),
        g.text_ink(STRONG, crate::theme::TextSurface::Body),
    )?;
    g.text(
        &view.hijri,
        &g.font(
            10.5,
            NORMAL,
            windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
        ),
        g.slot(layout::header_cue(scene.dpi)),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
    )?;
    match &view.fast {
        Some(fast) => fast_strip(g, scene.dpi, fast, scene.fx.fast)?,
        None => sun_arc(g, view)?,
    }
    for (index, row) in view.rows.iter().enumerate() {
        let chip = g.slot(layout::prayer_chip(index, scene.dpi));
        let next = view.chip == Some(index);
        let fill = if next {
            g.ink(SELECTED)
        } else if row.current {
            g.ink(HOVER)
        } else {
            g.ink(RAISED)
        };
        g.fill(chip, None, fill)?;
        if next {
            // The selected indicator: a 14 x 3 Lamp dash under the next chip.
            let middle = (chip.left + chip.right) / 2.0;
            let dash = D2D_RECT_F {
                left: middle - 7.0 * g.scale,
                top: chip.bottom + 1.0 * g.scale,
                right: middle + 7.0 * g.scale,
                bottom: chip.bottom + 4.0 * g.scale,
            };
            g.fill(dash, None, g.accent(1.0))?;
        }
        let alpha = if row.current || next { 1.0 } else { SECONDARY };
        let (left, top) = (chip.left, chip.top);
        let line = |dy: f32, h: f32| D2D_RECT_F {
            left,
            top: top + dy * g.scale,
            right: chip.right,
            bottom: top + (dy + h) * g.scale,
        };
        g.text(
            row.name,
            &g.font(CAPTION, NORMAL, MIDDLE),
            line(3.0, 12.0),
            g.text_ink(alpha, crate::theme::TextSurface::Selected),
        )?;
        let weight = if row.current { SEMI } else { NORMAL };
        g.text(
            &row.time,
            &g.font(CAPTION, weight, MIDDLE),
            line(13.0, 13.0),
            g.text_ink(
                if row.current { 1.0 } else { STRONG },
                crate::theme::TextSurface::Selected,
            ),
        )?;
        if let Some(mark) = row.mark {
            // Left of the centred time, on its line (the name above stays clear).
            let (x, y) = (
                (chip.left + chip.right) / 2.0 - 22.0 * g.scale,
                top + 19.5 * g.scale,
            );
            track_mark(
                g,
                mark,
                (x, y),
                if row.current || next { 1.0 } else { STRONG },
                if scene.fx.mark.0 == index {
                    scene.fx.mark.1
                } else {
                    1.0
                },
            )?;
        }
    }
    Ok(())
}

/// Prayer tracking's mark, ink only, about 7 DIPs: a hollow ring while the window is open, a check when done (with
/// a dot when late), a short dash when missed; nothing before its window.
fn track_mark(
    g: &Page,
    mark: crate::tracking::Mark,
    (x, y): (f32, f32),
    alpha: f32,
    pop: f32,
) -> Result<()> {
    use crate::tracking::Mark;
    if mark == Mark::Later {
        return Ok(());
    }
    // A changed mark grows in on the pop curve (1 at rest); the overshoot scales it, never its opacity.
    let alpha = (if mark == Mark::Missed { 0.42 } else { alpha }) * pop.clamp(0.0, 1.0);
    let grown = g.scale * pop.max(0.0);
    let point = |dx: f32, dy: f32| Vector2 {
        X: x + dx * grown,
        Y: y + dy * grown,
    };
    // SAFETY: brushes and shapes live for this draw on the frame's own device context.
    unsafe {
        let brush = g.context.CreateSolidColorBrush(&g.ink(alpha), None)?;
        let factory = g.context.GetFactory()?;
        let style = glyphs::stroke_style(&factory)?;
        let width = 1.5 * g.scale;
        match mark {
            Mark::Open => g.context.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: point(0.0, 0.0),
                    radiusX: 3.0 * grown,
                    radiusY: 3.0 * grown,
                },
                &brush,
                width,
                None,
            ),
            Mark::Done | Mark::Late => {
                for (from, to) in [((-3.5, 0.5), (-1.0, 3.0)), ((-1.0, 3.0), (3.5, -2.5))] {
                    g.context.DrawLine(
                        point(from.0, from.1),
                        point(to.0, to.1),
                        &brush,
                        width,
                        Some(&style),
                    );
                }
                if mark == Mark::Late {
                    g.context.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: point(4.5, 3.0),
                            radiusX: 1.2 * grown,
                            radiusY: 1.2 * grown,
                        },
                        &brush,
                    );
                }
            }
            _ => g.context.DrawLine(
                point(-3.0, 0.0),
                point(3.0, 0.0),
                &brush,
                width,
                Some(&style),
            ),
        }
    }
    Ok(())
}

/// A glyph `size` DIPs square centred in `slot`.
fn glyph_in(
    g: &Page,
    glyph: Glyph,
    slot: D2D_RECT_F,
    size: f32,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let side = size * g.scale;
    glyphs::draw(
        g.context,
        pixel_square(
            (slot.left + slot.right) / 2.0 - side / 2.0,
            (slot.top + slot.bottom) / 2.0 - side / 2.0,
            side,
        ),
        glyph,
        color,
    )
}

/// The adhkar reading page (`cook/design/adhkar-spec.md` section 5): one dhikr at a time on a large card, tapped
/// anywhere to count. Beads show the repeats (Lamp once counted, a capsule fill past ten); the chevrons are quiet and
/// not mirrored, and the Arabic is its own right-to-left line. Lamp is only ever a count's fill.
fn reading_page(g: &Page, view: &crate::dhikr::ReadView) -> Result<()> {
    use crate::layout::dhikr::{BACK, CARD, NEXT, PREV, RESET};
    let (body, raised) = (
        crate::theme::TextSurface::Body,
        crate::theme::TextSurface::Raised,
    );
    let at = |(x, y, w, h): (f32, f32, f32, f32)| g.at(x, y, w, h);
    g.fill(at(BACK), None, g.ink(RAISED))?;
    glyph_in(g, Glyph::Back, at(BACK), 16.0, g.ink(SECONDARY))?;
    g.text(
        view.title,
        &g.font(BODY, SEMI, LEAD),
        g.at(44.0, 10.0, 150.0, 18.0),
        g.text_ink(1.0, body),
    )?;
    if view.counting {
        let reset = at(RESET);
        g.fill(reset, None, g.ink(RAISED))?;
        g.text(
            "Reset",
            &g.font(CAPTION, NORMAL, MIDDLE),
            reset,
            g.text_ink(STRONG, raised),
        )?;
    }
    g.fill(
        at(CARD),
        Some(28.0),
        g.ink(RAISED + (SELECTED - RAISED) * view.press.clamp(0.0, 1.0)),
    )?;
    // An item change slides the card's content in from the side of the chevron.
    let settled = view.slide.clamp(0.0, 1.0);
    // SAFETY: reads and restores the frame's transform around the card's content.
    let base = unsafe {
        let mut base = Matrix3x2::identity();
        g.context.GetTransform(&mut base);
        base
    };
    // SAFETY: a transform on the live context, put back right after the content.
    unsafe {
        g.context.SetTransform(
            &(Matrix3x2::translation(view.dir * 18.0 * g.scale * (1.0 - settled), 0.0) * base),
        );
    }
    let drawn = card_content(g, view, settled);
    // SAFETY: restores what was read above.
    unsafe { g.context.SetTransform(&base) };
    drawn?;
    let dim = if view.first { SELECTED } else { TERTIARY };
    glyph_in(g, Glyph::Back, at(PREV), 16.0, g.ink(dim))?;
    let go = if view.done {
        SELECTED
    } else if view.n >= view.target {
        1.0
    } else {
        TERTIARY
    };
    glyph_in(g, Glyph::Forward, at(NEXT), 16.0, g.ink(go))?;
    g.text(
        &view.position,
        &g.font(CAPTION, NORMAL, MIDDLE),
        g.at(60.0, 178.0, 240.0, 16.0),
        g.text_ink(SECONDARY, body),
    )
}

/// The card's face: the Arabic, its meaning and the repeat count, or the calm Done card.
fn card_content(g: &Page, view: &crate::dhikr::ReadView, alpha: f32) -> Result<()> {
    let raised = crate::theme::TextSurface::Raised;
    let middle = g.scale * 180.0 + g.body.left;
    if view.done {
        let ring = g.at(144.0, 50.0, 72.0, 40.0);
        glyph_in(g, Glyph::Dhikr, ring, 36.0, g.ink(SECONDARY * alpha))?;
        let (said, back) = if view.evening {
            ("All done for this evening.", "Come back tomorrow.")
        } else {
            ("All done for this morning.", "Come back this evening.")
        };
        g.text(
            said,
            &g.display(15.0, SEMI, MIDDLE),
            g.at(16.0, 96.0, 328.0, 22.0),
            g.text_ink(alpha, raised),
        )?;
        return g.text(
            back,
            &g.font(BODY, NORMAL, MIDDLE),
            g.at(16.0, 120.0, 328.0, 16.0),
            g.text_ink(SECONDARY * alpha, raised),
        );
    }
    arabic::draw(
        g.context,
        view.arabic,
        g.at(32.0, 48.0, 296.0, 72.0),
        arabic::Size::Card,
        g.scale,
        g.text_ink(alpha, raised),
    )?;
    g.text(
        view.meaning,
        &g.font(BODY, NORMAL, MIDDLE),
        g.at(16.0, 122.0, 328.0, 16.0),
        g.text_ink(SECONDARY * alpha, raised),
    )?;
    let dot = |x: f32, size: f32, counted: bool| -> Result<()> {
        let slot = D2D_RECT_F {
            left: middle + x * g.scale,
            top: g.body.top + (150.0 - size / 2.0) * g.scale,
            right: middle + (x + size) * g.scale,
            bottom: g.body.top + (150.0 + size / 2.0) * g.scale,
        };
        if counted {
            g.fill(slot, None, g.accent(alpha))
        } else {
            g.fill(slot, None, g.ink(SELECTED * alpha))
        }
    };
    match view.target {
        1 if view.n >= 1 => dot(-6.0, 12.0, true),
        1 => {
            // The one repeat is a 12 ring that fills Lamp once said.
            let size = 12.0 * g.scale;
            let centre = (middle, g.body.top + 150.0 * g.scale);
            // SAFETY: a stroke on the frame's live context; the brush is local.
            unsafe {
                g.context.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: Vector2 {
                            X: centre.0,
                            Y: centre.1,
                        },
                        radiusX: size / 2.0 - 0.875 * g.scale,
                        radiusY: size / 2.0 - 0.875 * g.scale,
                    },
                    &g.context
                        .CreateSolidColorBrush(&g.ink(TERTIARY * alpha), None)?,
                    1.75 * g.scale,
                    None,
                );
            }
            Ok(())
        }
        2..=10 => {
            let count = view.target as f32;
            let first = -(count * 8.0 + (count - 1.0) * 6.0) / 2.0;
            (0..view.target).try_for_each(|i| dot(first + i as f32 * 14.0, 8.0, i < view.n))
        }
        _ => {
            // A long count: a 120 x 4 capsule track with the count at its right, `37/100`.
            let track = g.at(94.0, 148.0, 120.0, 4.0);
            g.fill(track, None, g.ink(SELECTED * alpha))?;
            let share = (view.n as f32 / view.target as f32).clamp(0.0, 1.0);
            if share > 0.0 {
                g.fill(
                    D2D_RECT_F {
                        right: track.left + (track.right - track.left) * share,
                        ..track
                    },
                    None,
                    g.accent(alpha),
                )?;
            }
            g.text(
                &format!("{}/{}", view.n, view.target),
                &g.font(CAPTION, NORMAL, LEAD),
                g.at(222.0, 142.0, 56.0, 16.0),
                g.text_ink(SECONDARY * alpha, raised),
            )
        }
    }
}

/// The Dhikr page: the count and its target at the left, one bead capsule (a tap counts; its fill lightens on the
/// press and a Lamp track inside its foot shows the target), Reset once counting, and the four phrase chips.
fn dhikr_page(g: &Page, scene: &NotchScene) -> Result<()> {
    use crate::layout::dhikr::{BEAD, RESET, chip};
    let Some(view) = scene.dhikr else {
        return Ok(());
    };
    let on = crate::theme::TextSurface::Body;
    // The count and the helper cross-fade on settle; at rest, or when the text did not change, only one is drawn.
    let swap = view.swap.clamp(0.0, 1.0);
    let fade = |old: &str, new: &str| {
        if swap >= 1.0 || old == new {
            vec![(new.to_owned(), 1.0)]
        } else {
            vec![(old.to_owned(), 1.0 - swap), (new.to_owned(), swap)]
        }
    };
    let big = g.display(34.0, SEMI, LEAD);
    for (text, alpha) in fade(&view.old_count, &view.count) {
        g.text(
            &text,
            &big,
            g.at(layout::PAD, 33.0, 112.0, 42.0),
            g.text_ink(alpha, on),
        )?;
    }
    // The unit beside the value, 8 after it, on its baseline (the 42 box puts the big baseline near 69).
    let after = super::text_width(&view.count, &big)? / g.scale + 8.0;
    g.text(
        &view.caption,
        &g.font(CAPTION, NORMAL, LEAD),
        g.at(layout::PAD + after, 58.0, 112.0 - after, 14.0),
        g.text_ink(SECONDARY, on),
    )?;
    let bead = g.at(BEAD.0, BEAD.1, BEAD.2, BEAD.3);
    g.fill(
        bead,
        None,
        g.ink(RAISED + (SELECTED - RAISED) * view.press.clamp(0.0, 1.0)),
    )?;
    let raised = crate::theme::TextSurface::Raised;
    g.text(
        view.name,
        &g.font(LABEL, SEMI, MIDDLE),
        g.at(BEAD.0, BEAD.1 + 4.0, BEAD.2, 18.0),
        g.text_ink(1.0, raised),
    )?;
    // The helper ("Done. Tap to go on.") takes the track's line while it shows.
    for (text, alpha) in fade(view.old_helper, view.helper) {
        g.text(
            &text,
            &g.font(CAPTION, NORMAL, MIDDLE),
            g.at(BEAD.0, BEAD.1 + BEAD.3 - 15.0, BEAD.2, 13.0),
            g.text_ink(SECONDARY * alpha, raised),
        )?;
    }
    if view.track && view.helper.is_empty() {
        let track = g.at(BEAD.0 + 36.0, BEAD.1 + BEAD.3 - 10.0, BEAD.2 - 72.0, 3.0);
        g.fill(track, None, g.ink(SELECTED))?;
        let width = (track.right - track.left) * view.fill.clamp(0.0, 1.0);
        if width > 0.0 {
            g.fill(
                D2D_RECT_F {
                    right: track.left + width.max(3.0 * g.scale),
                    ..track
                },
                None,
                g.accent(1.0),
            )?;
        }
    }
    if view.counting {
        let reset = g.at(RESET.0, RESET.1, RESET.2, RESET.3);
        g.fill(reset, None, g.ink(RAISED))?;
        g.text(
            "Reset",
            &g.font(CAPTION, NORMAL, MIDDLE),
            reset,
            g.text_ink(STRONG, raised),
        )?;
    }
    dhikr_entry(g, view.entry)?;
    for (index, (name, target)) in crate::dhikr::PHRASES.iter().enumerate() {
        let rect = g.at(chip(index).0, chip(index).1, chip(index).2, chip(index).3);
        let chosen = index == view.chosen;
        g.fill(rect, None, g.ink(if chosen { SELECTED } else { RAISED }))?;
        if chosen {
            // The selected indicator: the 14 x 3 Lamp dash under the chip.
            let middle = (rect.left + rect.right) / 2.0;
            g.fill(
                D2D_RECT_F {
                    left: middle - 7.0 * g.scale,
                    top: rect.bottom + 1.0 * g.scale,
                    right: middle + 7.0 * g.scale,
                    bottom: rect.bottom + 4.0 * g.scale,
                },
                None,
                g.accent(1.0),
            )?;
        }
        let alpha = if chosen { 1.0 } else { SECONDARY };
        let line = |dy: f32, h: f32| D2D_RECT_F {
            top: rect.top + dy * g.scale,
            bottom: rect.top + (dy + h) * g.scale,
            ..rect
        };
        let selected = crate::theme::TextSurface::Selected;
        g.text(
            name,
            &g.font(CAPTION, NORMAL, MIDDLE),
            line(3.0, 12.0),
            g.text_ink(alpha, selected),
        )?;
        let target = if *target == 0 {
            "any".to_owned()
        } else {
            target.to_string()
        };
        g.text(
            &target,
            &g.font(CAPTION, NORMAL, MIDDLE),
            line(13.0, 13.0),
            g.text_ink(alpha, selected),
        )?;
    }
    Ok(())
}

/// The header capsule beside Reset: Morning or Evening adhkar while the prayers say it is their time, or, without
/// prayer times, the Prayer tab's own message and its action (Set city, Refresh).
fn dhikr_entry(g: &Page, entry: crate::dhikr::Entry) -> Result<()> {
    use crate::dhikr::Entry;
    use crate::layout::dhikr::{ENTRY, MESSAGE};
    use crate::weather::Action;
    let raised = crate::theme::TextSurface::Raised;
    match entry {
        Entry::None => Ok(()),
        Entry::Open(evening) => {
            let slot = g.at(ENTRY.0, ENTRY.1, ENTRY.2, ENTRY.3);
            g.fill(slot, None, g.ink(RAISED))?;
            g.text(
                if evening {
                    "Evening adhkar"
                } else {
                    "Morning adhkar"
                },
                &g.font(CAPTION, NORMAL, LEAD),
                D2D_RECT_F {
                    left: slot.left + 10.0 * g.scale,
                    ..slot
                },
                g.text_ink(STRONG, raised),
            )?;
            glyph_in(
                g,
                Glyph::Forward,
                D2D_RECT_F {
                    left: slot.right - 20.0 * g.scale,
                    right: slot.right - 6.0 * g.scale,
                    ..slot
                },
                12.0,
                g.ink(SECONDARY),
            )
        }
        Entry::Message(text, action) => {
            let slot = g.at(MESSAGE.0, MESSAGE.1, MESSAGE.2, MESSAGE.3);
            let live = matches!(action, Action::SetCity | Action::Refresh(false));
            if live {
                g.fill(slot, None, g.ink(RAISED))?;
            }
            g.text(
                text,
                &g.font(CAPTION, NORMAL, MIDDLE),
                slot,
                g.text_ink(if live { STRONG } else { SECONDARY }, raised),
            )
        }
    }
}

/// Ramadan mode's strip in the sun arc's place: the Imsak and Iftar times over a track that fills with the fast
/// (Lamp, the progress fill), the sun setting at its end in the last minute, and the tick chip under it (ink only).
fn fast_strip(
    g: &Page,
    dpi: u32,
    fast: &crate::prayer_tab::Fasting,
    (share, pop): (f32, f32),
) -> Result<()> {
    let caption = |align, text: &str| {
        g.text(
            text,
            &g.font(10.5, NORMAL, align),
            g.at(206.0, 39.0, 130.0, 12.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )
    };
    if fast.began {
        caption(LEAD, &format!("Imsak {}", fast.imsak))?;
        caption(
            windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
            &format!("Iftar {}", fast.iftar),
        )?;
    } else {
        caption(LEAD, &format!("Suhoor until {}", fast.imsak))?;
    }
    g.fill(g.at(206.0, 50.0, 130.0, 6.0), None, g.ink(SELECTED))?;
    if share > 0.0 {
        let width = (130.0 * share).max(6.0);
        g.fill(g.at(206.0, 50.0, width, 6.0), None, g.accent(1.0))?;
    }
    if fast.sunset {
        // The one moment of the sun: it sets on the track's end at Iftar.
        // SAFETY: a brush and a shape on the frame's own device context.
        unsafe {
            let brush = g.context.CreateSolidColorBrush(&g.accent(1.0), None)?;
            g.context.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 {
                        X: g.body.left + 333.0 * g.scale,
                        Y: g.body.top + 53.0 * g.scale,
                    },
                    radiusX: 5.0 * g.scale,
                    radiusY: 5.0 * g.scale,
                },
                &brush,
            );
        }
    }
    let Some(ticked) = fast.tick else {
        return Ok(());
    };
    let chip = g.slot(layout::fast_tick(dpi));
    g.fill(
        chip,
        None,
        g.ink(RAISED + (SELECTED - RAISED) * pop.clamp(0.0, 1.0)),
    )?;
    let (label, weight, alpha) = if ticked {
        ("Fasted today", SEMI, 1.0)
    } else {
        ("Mark as fasted", NORMAL, 0.85)
    };
    let (mid, centre) = (
        (chip.left + chip.right) / 2.0,
        (chip.top + chip.bottom) / 2.0,
    );
    // The mark sits left of the centred label: a hollow ring that gives way to the check as the tick pops in.
    let (settled, grown) = (pop.clamp(0.0, 1.0), pop.max(0.0));
    let mark = mid - (38.0 - 5.0 * settled) * g.scale;
    // SAFETY: brushes and shapes live for this draw on the frame's own device context.
    unsafe {
        if settled > 0.0 {
            let brush = g
                .context
                .CreateSolidColorBrush(&g.ink(alpha * settled), None)?;
            let factory = g.context.GetFactory()?;
            let style = glyphs::stroke_style(&factory)?;
            let point = |x: f32, y: f32| Vector2 {
                X: mark + x * grown * g.scale,
                Y: centre + y * grown * g.scale,
            };
            for (from, to) in [((-4.0, 0.5), (-1.0, 3.5)), ((-1.0, 3.5), (4.5, -3.0))] {
                g.context.DrawLine(
                    point(from.0, from.1),
                    point(to.0, to.1),
                    &brush,
                    1.75 * g.scale,
                    Some(&style),
                );
            }
        }
        if settled < 1.0 {
            let brush = g
                .context
                .CreateSolidColorBrush(&g.ink(alpha * (1.0 - settled)), None)?;
            g.context.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: mark, Y: centre },
                    radiusX: 4.5 * g.scale,
                    radiusY: 4.5 * g.scale,
                },
                &brush,
                1.5 * g.scale,
                None,
            );
        }
    }
    let text = D2D_RECT_F {
        left: mark + 10.0 * g.scale,
        right: chip.right,
        ..chip
    };
    g.text(
        label,
        &g.font(CAPTION, weight, LEAD),
        text,
        g.text_ink(alpha, crate::theme::TextSurface::Selected),
    )
}

/// The five prayer stops on a shallow arc beside the hero, with the sun on it: the part it has passed in the
/// accent, the rest faint. The sun is the one glow in the system (a halo under the disc).
fn sun_arc(g: &Page, view: &crate::prayer_tab::View) -> Result<()> {
    // Stop `u` (0 to 1) along the arc: x from 206 to 336, y a parabola 22 DIP high over a base at 72.
    let point = |u: f32| Vector2 {
        X: g.body.left + (206.0 + u * 130.0) * g.scale,
        Y: g.body.top + (72.0 - 22.0 * (1.0 - (2.0 * u - 1.0).powi(2))) * g.scale,
    };
    let sun = view.sun.clamp(0.0, 1.0);
    // SAFETY: brushes and shapes live for this draw on the frame's own device context.
    unsafe {
        let (passed, ahead) = (
            g.context.CreateSolidColorBrush(&g.accent(0.6), None)?,
            g.context.CreateSolidColorBrush(&g.ink(SELECTED), None)?,
        );
        // One round-capped stroke per part: separate flat-capped lines notch every bend of the curve.
        let factory = g.context.GetFactory()?;
        let style = glyphs::stroke_style(&factory)?;
        for (from, to, brush) in [(0.0, sun, &passed), (sun, 1.0, &ahead)] {
            if to <= from {
                continue;
            }
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            const STEPS: usize = 24;
            sink.BeginFigure(point(from), D2D1_FIGURE_BEGIN_HOLLOW);
            for step in 1..=STEPS {
                sink.AddLine(point(from + (to - from) * step as f32 / STEPS as f32));
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            g.context
                .DrawGeometry(&path, brush, 2.0 * g.scale, Some(&style));
        }
        for stop in 0..5 {
            let u = stop as f32 / 4.0;
            g.context.FillEllipse(
                &D2D1_ELLIPSE {
                    point: point(u),
                    radiusX: 3.0 * g.scale,
                    radiusY: 3.0 * g.scale,
                },
                if u <= sun { &passed } else { &ahead },
            );
        }
        let at = point(sun);
        for (radius, alpha) in [(9.0, 0.18), (4.0, 1.0)] {
            let brush = g.context.CreateSolidColorBrush(&g.accent(alpha), None)?;
            g.context.FillEllipse(
                &D2D1_ELLIPSE {
                    point: at,
                    radiusX: radius * g.scale,
                    radiusY: radius * g.scale,
                },
                &brush,
            );
        }
    }
    Ok(())
}

/// Where the eye pair is centred in the pill, in DIPs from the body's left: the middle of the media pill's
/// title lane (design: 91 + 40), or the plain pill's middle, where the clock fades out for them.
fn eye_centre(media: bool, body_width: f32) -> f32 {
    if media { 131.0 } else { body_width / 2.0 }
}

/// How visible the eyes are at an open `progress`: fully until the hover swell, gone as the body opens.
fn eye_alpha(progress: f32) -> f32 {
    1.0 - motion::smooth((progress - 0.08) / 0.15)
}

/// How much of the pill's time (plain) or title (media) the eyes have replaced right now, 0 to 1.
fn eyes_shown(scene: &NotchScene) -> f32 {
    scene
        .eyes
        .map_or(0.0, |frame| frame.alpha * eye_alpha(scene.progress))
}

/// Fade through a clear midpoint: clock and eyes never share visible pixels.
pub(super) fn clock_shown(scene: &NotchScene) -> f32 {
    (1.0 - 2.0 * eyes_shown(scene)).max(0.0)
}

/// The two capsules for the scene's mood and pose, at the pill's middle. Lids are flat cuts of the capsule
/// (a clip), not body-coloured overpaint, so they hold on every theme.
pub(super) fn draw_eyes(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    frame: eyes::Frame,
    body: &D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let alpha = (2.0 * eyes_shown(scene) - 1.0).max(0.0);
    if alpha <= 0.0 {
        return Ok(());
    }
    let media = scene.track.is_some();
    // The close spring's undershoot briefly makes the pill shorter than 30: keep the row centred.
    let middle = (layout::notch_shape(scene.progress, media).height / 2.0).min(15.0);
    let Eye {
        w,
        h,
        dy,
        top,
        bottom,
    } = eyes::eye(frame.mood, frame.pose);
    let (w, h) = (w * scale, h * scale);
    let centre_y = body.top + (middle + dy) * scale;
    // SAFETY: context is live between surface BeginDraw/EndDraw; the brush is scoped to this draw and
    // every clip pushed below is popped in the same iteration.
    unsafe {
        let brush =
            context.CreateSolidColorBrush(&with_alpha(p.accent, p.ink_alpha(alpha)), None)?;
        for side in [-1.0f32, 1.0] {
            let middle_x = body.left + eye_centre(media, (body.right - body.left) / scale) * scale;
            let centre_x = middle_x + (side * eyes::GAP / 2.0 + frame.look) * scale;
            // Wave: the right eye hops 5 DIPs and tilts 22 degrees about its centre.
            let wave = frame.pose == eyes::Pose::Wave && side > 0.0;
            let centre_y = if wave {
                centre_y - 5.0 * scale
            } else {
                centre_y
            };
            let capsule = D2D_RECT_F {
                left: centre_x - w / 2.0,
                top: centre_y - h / 2.0,
                right: centre_x + w / 2.0,
                bottom: centre_y + h / 2.0,
            };

            let lids = D2D_RECT_F {
                top: capsule.top + top * h,
                bottom: capsule.bottom - bottom * h,
                ..capsule
            };
            if lids.bottom <= lids.top {
                continue;
            }
            context.PushAxisAlignedClip(&lids, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            if wave {
                context.SetTransform(&Matrix3x2::rotation_around(
                    22.0,
                    Vector2 {
                        X: centre_x,
                        Y: centre_y,
                    },
                ));
            }
            context.FillRoundedRectangle(&rounded(capsule, w.min(h) / 2.0), &brush);
            if wave {
                context.SetTransform(&Matrix3x2::identity());
            }
            context.PopAxisAlignedClip();
        }
    }
    Ok(())
}

/// Resting eyes in the open panel, in the accent at the page's reveal: static, so they cost nothing. `spot` is
/// the pair's centre (DIPs from the body's corner) and its size factor on the base capsule; `toward` shifts them
/// (DIPs) to look at the page's content.
pub(super) fn panel_eyes(
    context: &ID2D1DeviceContext,
    body: &D2D_RECT_F,
    scale: f32,
    alpha: f32,
    frame: eyes::Frame,
    ((cx, cy, k), toward): ((f32, f32, f32), f32),
    p: &Palette,
) -> Result<()> {
    if alpha <= 0.0 {
        return Ok(());
    }
    let Eye {
        w,
        h,
        dy,
        top,
        bottom,
    } = eyes::eye(frame.mood, eyes::Pose::Rest);
    let (w, h) = (w * k * scale, h * k * scale);
    let y = body.top + (cy + dy * k) * scale;
    // SAFETY: a brush and fills on the frame's own device context; each clip is popped in its iteration.
    unsafe {
        let brush =
            context.CreateSolidColorBrush(&with_alpha(p.accent, p.ink_alpha(alpha)), None)?;
        for side in [-1.0f32, 1.0] {
            let x = body.left + (cx + side * eyes::GAP * k / 2.0 + toward) * scale;
            let capsule = D2D_RECT_F {
                left: x - w / 2.0,
                top: y - h / 2.0,
                right: x + w / 2.0,
                bottom: y + h / 2.0,
            };
            let lids = D2D_RECT_F {
                top: capsule.top + top * h,
                bottom: capsule.bottom - bottom * h,
                ..capsule
            };
            context.PushAxisAlignedClip(&lids, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            context.FillRoundedRectangle(&rounded(capsule, w.min(h) / 2.0), &brush);
            context.PopAxisAlignedClip();
        }
    }
    Ok(())
}

/// The low-battery bolt: a 10 DIP glyph inset 14 from the closed pill's left edge, fading out as the pill opens.
/// Drawn only while the battery is low and the Widgets setting for it is on (`Glance::low`).
pub(super) fn draw_low(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let alpha = 1.0 - scene.progress * 4.0;
    if !scene.low_battery || alpha <= 0.0 {
        return Ok(());
    }
    let middle =
        (layout::notch_shape(scene.progress, scene.track.is_some()).height / 2.0).min(15.0);
    let side = 10.0 * scale;
    let (x, y) = (
        body.left + 14.0 * scale,
        body.top + middle * scale - side / 2.0,
    );
    let rect = D2D_RECT_F {
        left: x,
        top: y,
        right: x + side,
        bottom: y + side,
    };
    glyphs::draw(context, rect, Glyph::Charging, with_alpha(p.glyph, alpha))
}

/// The privacy dots (features B5): 6 DIP circles inset 14 from the body's right edge, on the pill's middle line,
/// the camera one nearest the edge. Only a dot with some opacity is drawn.
pub(super) fn draw_privacy(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let middle =
        (layout::notch_shape(scene.progress, scene.track.is_some()).height / 2.0).min(15.0);
    let (r, y) = (3.0 * scale, body.top + middle * scale);
    // Orange for the microphone, green for the camera: fixed signal colours on every theme. A muted mic's dot
    // takes the mic's place in the theme's accent (`privacy::mic_dot` is that place).
    let muted = scene.privacy[2];
    for (slot, (alpha, colour)) in [
        (scene.privacy[1], (34, 197, 94)),
        (scene.privacy[0] * (1.0 - muted), (245, 158, 11)),
        (p.ink_alpha(muted), p.accent),
    ]
    .into_iter()
    .enumerate()
    {
        if alpha <= 0.0 {
            continue;
        }
        let x = body.right - (14.0 + 9.0 * slot.min(1) as f32) * scale;
        let dot = D2D_RECT_F {
            left: x - r,
            top: y - r,
            right: x + r,
            bottom: y + r,
        };
        // SAFETY: context is live between surface BeginDraw/EndDraw; the brush lives for this draw.
        unsafe {
            let brush = context.CreateSolidColorBrush(&with_alpha(colour, alpha), None)?;
            context.FillRoundedRectangle(&rounded(dot, r), &brush);
        }
    }
    Ok(())
}

/// The Keep awake mark: the tile's 16 DIP sun centred 18 from the closed pill's left, on the privacy dots' middle
/// line, in secondary ink (never Lamp: the eyes own it). Only on the plain or readings pill: media, a notice, the
/// screenshot pill, the low-battery bolt (same slot), the open panel and the full-screen strip hide it.
pub(super) fn draw_awake(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let alpha = scene.privacy[3] * (1.0 - scene.progress * 4.0).max(0.0) * (1.0 - scene.slim);
    if alpha <= 0.0
        || scene.track.is_some()
        || scene.notice.is_some()
        || scene.shot.is_some()
        || scene.low_battery
    {
        return Ok(());
    }
    let middle = (layout::notch_shape(scene.progress, false).height / 2.0).min(15.0);
    let (x, y, r) = (
        body.left + 18.0 * scale,
        body.top + middle * scale,
        8.0 * scale,
    );
    let rect = D2D_RECT_F {
        left: x - r,
        top: y - r,
        right: x + r,
        bottom: y + r,
    };
    glyphs::draw(
        context,
        rect,
        Glyph::Sun,
        with_alpha(p.ink, p.ink_alpha(SECONDARY * alpha)),
    )
}

/// Side of a shelf icon inside its capsule, in DIPs.
const SHELF_ICON: f32 = 16.0;

/// Outline file capsules share one focal row; the separate footer pager stays neutral.
fn shelf_row(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Ok(());
    }
    let media = scene.track.is_some();
    let ink = |alpha: f32| with_alpha(p.ink, p.ink_alpha(alpha));
    // The "Drag all" chip previews what goes: hovered, files lift and what stays fades; mid-drag, what left dims.
    let all = scene.shelf_all.filter(|_| !scene.clips);
    let (preview, dragging) = all.map_or((0.0, false), |all| (all.hover, all.dragging));
    for (index, slot) in scene.shelf.iter().enumerate().filter(|(_, slot)| !slot.add) {
        let cell = layout::shelf_slot(
            media,
            if slot.more {
                crate::shelf::VISIBLE - 1
            } else {
                index
            },
            scene.dpi,
        );
        let (left, top) = (body.left + cell.x as f32, body.top + cell.y as f32);
        let rect = D2D_RECT_F {
            left,
            top,
            right: left + cell.width as f32,
            bottom: top + cell.height as f32,
        };
        let stays = slot.missing || slot.thumb.is_some();
        let tone = match (slot.more, stays, dragging) {
            (true, ..) => 1.0,
            (_, false, true) => TERTIARY,
            (_, true, false) => 1.0 - (1.0 - DISABLED) * preview,
            _ => 1.0,
        };
        let lift = if slot.more || stays { 0.0 } else { preview };
        let alpha = reveal * tone * if slot.missing { DISABLED } else { 1.0 };
        // SAFETY: a brush and a fill on the frame's own device context.
        unsafe {
            let fill = (RAISED + (HOVER - RAISED) * lift) * reveal;
            let brush = context.CreateSolidColorBrush(&ink(fill), None)?;
            context.FillRoundedRectangle(&rounded(rect, cell.height as f32 / 2.0), &brush);
        }
        let side = (SHELF_ICON * scale).round();
        let square = pixel_square(
            left + 10.0 * scale,
            top + ((cell.height as f32 - side) / 2.0).round(),
            side,
        );
        let name = if slot.more { "Next" } else { slot.name };
        let font = Font {
            family: TEXT_FONT,
            size: CAPTION * scale,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        // A file capsule shows Share beside the cross while hovered: the name gives up that room. Both hide while
        // the "Drag all" chip is hovered.
        let tools = scene.shelf_hover && preview <= 0.0 && !dragging;
        let share = tools && !scene.clips && !slot.missing && slot.thumb.is_none();
        let line = D2D_RECT_F {
            left: left + 32.0 * scale,
            right: rect.right
                - if slot.more {
                    12.0
                } else if share {
                    52.0
                } else {
                    28.0
                } * scale,
            ..rect
        };
        let strong = STRONG * tone * if slot.missing { DISABLED } else { 1.0 };
        let paint = |alpha| {
            text_ink(
                p,
                alpha,
                reveal,
                crate::theme::TextSurface::Raised,
                slot.missing,
            )
        };
        draw_text(context, name, &font, line, paint(strong))?;
        // A kept shot reads "10:24 until quit": the time, then the quieter promise 4 DIP on.
        if slot.thumb.is_some() {
            let after = super::text_width(name, &font)? + 4.0 * scale;
            let rest = D2D_RECT_F {
                left: line.left + after,
                ..line
            };
            draw_text(context, "until quit", &font, rest, paint(SECONDARY * tone))?;
        }
        if slot.more {
            glyphs::draw(context, square, Glyph::More, ink(reveal))?;
            continue;
        }
        match slot.thumb {
            Some(pixels) => super::shot::small(context, square, scale, pixels, alpha)?,
            None => glyphs::draw(context, square, Glyph::File, ink(SECONDARY * alpha))?,
        }
        if !tools {
            continue;
        }
        // The remove cross and Share, centred in their targets (`layout::shelf_remove`).
        let buttons = [(false, Glyph::Close), (true, Glyph::Share)];
        for (is_share, glyph) in buttons.into_iter().filter(|&(s, _)| share || !s) {
            let target = layout::shelf_remove(index, scene.dpi, is_share);
            glyphs::draw(
                context,
                pixel_square(
                    body.left + target.x as f32 + (target.width as f32 - 16.0 * scale) / 2.0,
                    body.top + target.y as f32 + (target.height as f32 - 16.0 * scale) / 2.0,
                    16.0 * scale,
                ),
                glyph,
                ink(SECONDARY * reveal),
            )?;
        }
    }
    Ok(())
}

/// The full-screen strip's one mark, at `scene.slim`: a running timer's remaining share as an accent fill
/// inset 2 DIP, otherwise a faint centred ink dash so the strip can be found.
pub(super) fn strip_mark(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    scale: f32,
    p: &Palette,
) -> Result<()> {
    let centre = (
        (body.left + body.right) / 2.0,
        (body.top + body.bottom) / 2.0,
    );
    let timer = scene
        .timer
        .filter(|t| !t.done && !t.watch && t.total > 0)
        .map(|t| t.left as f32 / t.total as f32);
    let (mark, fill) = match timer {
        Some(share) => {
            let inset = 2.0 * scale;
            let left = body.left + inset;
            let rect = D2D_RECT_F {
                left,
                top: body.top + inset,
                right: left + (body.right - body.left - 2.0 * inset) * share.clamp(0.0, 1.0),
                bottom: body.bottom - inset,
            };
            (rect, tint((p.accent, scene.slim)))
        }
        None => {
            let (half_w, half_h) = (10.0 * scale, 1.0 * scale);
            let rect = D2D_RECT_F {
                left: centre.0 - half_w,
                top: centre.1 - half_h,
                right: centre.0 + half_w,
                bottom: centre.1 + half_h,
            };
            (rect, tint((p.ink, DISABLED * scene.slim)))
        }
    };
    let radius = (mark.bottom - mark.top) / 2.0;
    // SAFETY: context is live between surface BeginDraw/EndDraw; the brush is scoped to this draw.
    unsafe {
        let brush = context.CreateSolidColorBrush(&fill, None)?;
        context.FillRoundedRectangle(&rounded(mark, radius), &brush);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_meter_reads_measuring_until_sampled_and_zero_is_an_empty_track() {
        assert_eq!(super::meter_width(None, 100.0, 4.0), None);
        assert_eq!(super::meter_width(Some(0), 100.0, 4.0), Some(0.0));
        assert_eq!(super::meter_width(Some(1), 100.0, 4.0), Some(4.0));
        assert_eq!(super::meter_width(Some(150), 100.0, 4.0), Some(100.0));
        let font = super::Font {
            family: super::TEXT_FONT,
            size: super::CAPTION,
            weight: super::DWRITE_FONT_WEIGHT_NORMAL,
            designator: 1.0,
            align: super::DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let room = super::layout::TODAY_TILES[2].2 - 54.0 - 12.0;
        let width = super::text_width(super::MEASURING, &font).unwrap();
        assert!(width <= room, "{width} > {room}");
    }

    use super::*;

    #[test]
    fn a_long_rain_line_hides_the_range_rather_than_trim() {
        // Widths measured in Segoe UI Variable (cook/design/rain-chance.md).
        assert!(range_fits(86.0, 51.0), "Rain from 12 pm and H 31°  L 19°");
        assert!(!range_fits(86.0, 61.0), "and H -12°  L -20°");
    }

    #[test]
    fn a_paused_focus_round_keeps_its_cue_and_offers_resume_first() {
        use crate::timer::{Ctl, View, controls};
        let paused = |at| View::paused(768, 1500, "Focus".into(), Some((at, 8)));
        let view = paused(0);
        assert_eq!(focus_cue(Some(&view)).as_deref(), Some("Focus · 1 of 4"));
        assert_eq!(controls(Some(&view))[0], Ctl::Resume);
        assert_eq!(
            focus_cue(Some(&paused(4))).as_deref(),
            Some("Focus · 3 of 4")
        );
        assert_eq!(focus_cue(Some(&paused(1))), None, "a rest has no round cue");
        assert_eq!(focus_cue(None), None);
    }

    #[test]
    fn seven_rail_labels_fit_at_enlarged_effective_dpi() {
        for dpi in [96, 144, 192, 240, 288, 336, 432] {
            let mut rail = layout::Rail {
                count: crate::tabs::DEFAULT_ORDER.len(),
                active: 0,
                expansion: [0.0; 7],
            };
            let window = (layout::NOTCH_WINDOW.0 as f32 * dpi as f32 / 96.0).round() as i32;
            let font = rail_font(dpi as f32 / 96.0);
            for (index, tab) in crate::tabs::DEFAULT_ORDER.into_iter().enumerate() {
                rail.expansion.fill(0.0);
                rail.expansion[index] = 1.0;
                let bounds = layout::rail_bounds(window, dpi, 1.0, false, rail).unwrap();
                let cell = layout::rail_item(bounds, dpi, rail, index);
                let label = super::super::text_width(tab.name(), &font).unwrap();
                assert!(
                    label + 34.0 * dpi as f32 / 96.0 <= cell.width as f32,
                    "{tab:?} at {dpi}: {label}"
                );
                assert!(cell.x + cell.width <= window);
            }
        }
    }
}
