//! Draws the tab controls, page transitions and non-media pages.
//! The notch surface owns the fill and rim behind the tabs.

mod forecast;
mod prayer_log;
mod reading;
use super::*;
use crate::tabs::Tab;
use crate::theme::Stand;
use forecast::weather_page;
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN},
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
};
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING;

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

/// The tab row inside the page's top: still icons at the left, and at the right the shown tab's name, or the pointed
/// one's.
pub(super) fn rail(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    handle: &RailScene,
    body: &D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Ok(());
    }
    let g = &Page {
        context,
        body,
        scale: scene.dpi as f32 / 96.0,
        reveal,
        dpi: scene.dpi,
        p,
    };
    let rail = handle.layout;
    for (index, &tab) in handle.tabs.iter().enumerate() {
        let (x, y, w, h) = layout::rail_cell(index);
        let active = index == rail.active;
        let wash = handle
            .hover
            .filter(|&(at, _)| at == index)
            .map_or(0.0, |(_, wash)| wash);
        // High contrast has no lighter fill: the shown and the pointed tab are solid ink with the glyph cut out.
        let solid = p.high_contrast.is_some() && (active || wash >= 0.5);
        let squeeze = 1.5 * handle.press * wash;
        let disc = g.at(
            x + squeeze,
            y + squeeze,
            w - 2.0 * squeeze,
            h - 2.0 * squeeze,
        );
        if solid {
            g.fill(disc, None, g.ink(1.0))?;
        } else if wash > 0.0 {
            g.faded(wash).choice(disc, true, Stand::Hover)?;
        }
        let glyph = if tab == Tab::Media && scene.track.is_none() {
            Glyph::Clock
        } else {
            Glyph::tab(tab)
        };
        let ink = match (solid, active) {
            (true, _) => p.on_ink,
            (_, true) => p.accent_text_ink(),
            _ => p.ink,
        };
        let strength = if active {
            1.0
        } else {
            SECONDARY + (1.0 - SECONDARY) * wash
        };
        glyphs::draw(
            context,
            g.at(x + 6.0, y + 6.0, 18.0, 18.0),
            glyph,
            with_alpha(ink, p.ink_alpha(strength) * reveal),
        )?;
    }
    if p.high_contrast.is_none() {
        // The underline slides to the chosen tab; only it moves.
        let (first, ..) = layout::rail_cell(0);
        let (second, ..) = layout::rail_cell(1);
        let at = handle.ind.clamp(0.0, (rail.count - 1) as f32);
        let width = 12.0 * (1.06 - 0.06 * handle.pop);
        let middle = first + (second - first) * at + 15.0;
        g.fill(
            g.at(middle - width / 2.0, 36.0, width, 2.0),
            None,
            g.accent(1.0),
        )?;
    }
    let text = rail_label(scene, handle);
    let (x, y, w, h) = layout::RAIL_LABEL;
    let alpha = if handle.pointed.is_some() {
        1.0
    } else {
        STRONG
    };
    g.text(
        text,
        &g.fitted(text, g.font(LABEL, SEMI, TRAIL), w)?,
        g.at(x, y, w, h),
        g.text_ink(alpha, crate::theme::TextSurface::Body),
    )
}

/// What the tab row says: the pointed tab's name, else what the shown page is about. Nothing over a track, whose
/// clock travels there from the pill (`media_plan`).
fn rail_label<'a>(scene: &NotchScene<'a>, handle: &RailScene<'a>) -> &'a str {
    if let Some(&tab) = handle.pointed.and_then(|at| handle.tabs.get(at)) {
        return if tab == Tab::Media && scene.track.is_none() {
            crate::tabs::IDLE_NAME
        } else {
            tab.name()
        };
    }
    let own = match scene.tab {
        Tab::Media if scene.track.is_some() => return "",
        Tab::Media => crate::tabs::IDLE_NAME,
        Tab::Weather => scene.weather.map_or("", |view| view.title.as_str()),
        Tab::Prayer => scene
            .prayer
            .filter(|view| view.message.is_none())
            .map_or("", |view| view.hijri.as_str()),
        // The pointer on Focus asks what a round is; a finished countdown says so.
        Tab::Timer if scene.line_wash > 0.0 && scene.timer.is_none_or(|view| view.done) => {
            scene.focus_summary
        }
        Tab::Timer if scene.timer.is_some_and(|view| view.done) => "Done. Rest a little.",
        Tab::Shelf if scene.clips && scene.clips_paused => "Copying paused",
        _ => "",
    };
    if own.is_empty() {
        scene.tab.name()
    } else {
        own
    }
}

/// What a page draws with: the frame's context, the body's corner, the scale, the page's reveal and the palette.
/// Everything is placed in DIPs from the body's corner on the shared grid (`layout`), so no page measures its own
/// padding.
#[derive(Clone, Copy)]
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
const TRAIL: DWRITE_TEXT_ALIGNMENT = DWRITE_TEXT_ALIGNMENT_TRAILING;
const NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
const SEMI: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;
const BOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_BOLD;

impl Page<'_> {
    fn ink(&self, alpha: f32) -> D2D1_COLOR_F {
        with_alpha(self.p.ink, self.p.ink_alpha(alpha) * self.reveal)
    }
    fn choice_fill(&self, selected: bool) -> D2D1_COLOR_F {
        // Neutral surfaces have their own Light tones, independent of the faint-ink contrast lift.
        let colours = match self.p.body {
            crate::theme::Rgba(236, 238, 242, _) if self.p.high_contrast.is_none() => {
                [(221, 225, 231), (207, 212, 220)]
            }
            crate::theme::Rgba(0, 0, 0, _) if self.p.high_contrast.is_none() => {
                [(23, 23, 25), (41, 41, 45)]
            }
            _ => {
                let (color, alpha) = self.p.fill(if selected { SELECTED } else { RAISED });
                return with_alpha(color, alpha * self.reveal);
            }
        };
        with_alpha(colours[usize::from(selected)], self.reveal)
    }
    /// The page for a part that fades: contrast holds up the strength of a colour, never its fade.
    fn faded(&self, fade: f32) -> Self {
        Self {
            reveal: self.reveal * fade,
            ..*self
        }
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
        with_alpha(self.p.accent, self.p.ink_alpha(alpha) * self.reveal)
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
    /// `font`, smaller when `text` would pass `room` DIPs: down to 0.7 of its size, past which the text trims.
    fn fitted(&self, text: &str, font: Font, room: f32) -> Result<Font> {
        let width = text_width(text, &font)? / self.scale;
        Ok(Font {
            size: font.size * (room / width.max(1.0)).clamp(0.7, 1.0),
            ..font
        })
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
        let radius = radius.map_or(round_end(&rect), |dips| dips * self.scale);
        // SAFETY: a brush and a fill on the frame's own device context.
        unsafe {
            let brush = self.context.CreateSolidColorBrush(&colour, None)?;
            self.context
                .FillRoundedRectangle(&rounded(rect, radius), &brush);
        }
        Ok(())
    }
    /// A control's surface (`face::surface`), a capsule without a radius (in DIPs).
    fn surface(
        &self,
        rect: D2D_RECT_F,
        radius: Option<f32>,
        strength: f32,
        stand: Stand,
    ) -> Result<()> {
        let radius = radius.map_or((rect.bottom - rect.top) / 2.0, |dips| dips * self.scale);
        face::surface(
            self.context,
            self.p,
            &rounded(rect, radius),
            (strength, stand),
            (self.reveal, self.scale),
        )
    }
    /// A choice's surface: `choice_fill`'s tone, or its state in high contrast.
    fn choice(&self, rect: D2D_RECT_F, strong: bool, stand: Stand) -> Result<()> {
        if self.p.high_contrast.is_some() {
            return self.surface(rect, None, RAISED, stand);
        }
        self.fill(rect, None, self.choice_fill(strong))
    }
    /// The empty part of a bar: `colour`, or in high contrast the system's track, so it never looks full.
    fn track(&self, rect: D2D_RECT_F, colour: D2D1_COLOR_F) -> Result<()> {
        if self.p.high_contrast.is_none() {
            return self.fill(rect, None, colour);
        }
        let shape = rounded(rect, round_end(&rect));
        draw_track(self.context, self.p, &shape, self.reveal)
    }
    /// A hairline or a waiting mark: faint ink, the grey text colour in high contrast.
    fn quiet(&self, alpha: f32) -> D2D1_COLOR_F {
        let (ink, alpha) = self.p.ink_dim(true, alpha);
        with_alpha(ink, alpha * self.reveal)
    }
    /// A soft tile on the grid's radius.
    fn tile(&self, rect: D2D_RECT_F) -> Result<()> {
        self.surface(rect, Some(layout::TILE_RADIUS), RAISED, Stand::Rest)
    }
    /// A page button: a filled capsule, its label by its height. The one primary action of a page is a solid accent
    /// capsule with dark ink; the others are a quiet fill with ink text.
    fn chip(&self, rect: D2D_RECT_F, label: &str) -> Result<()> {
        let ink = if matches!(label, "Pause" | "Resume") {
            self.fill(rect, None, self.accent(1.0))?;
            self.on_accent()
        } else {
            self.choice(rect, false, Stand::Rest)?;
            self.text_ink(1.0, crate::theme::TextSurface::Selected)
        };
        let size = if rect.bottom - rect.top > 33.0 * self.scale {
            LABEL
        } else {
            BODY
        };
        self.text(label, &self.font(size, SEMI, MIDDLE), rect, ink)
    }
    /// A button of an 18 icon and its label, centred together.
    fn icon_chip(&self, rect: D2D_RECT_F, glyph: Glyph, label: &str) -> Result<()> {
        self.choice(rect, false, Stand::Rest)?;
        let font = self.font(LABEL, SEMI, LEAD);
        let (side, gap) = (18.0 * self.scale, 8.0 * self.scale);
        let left = (rect.left + rect.right - side - gap - text_width(label, &font)?) / 2.0;
        let top = (rect.top + rect.bottom - side) / 2.0;
        glyphs::draw(
            self.context,
            pixel_square(left, top, side),
            glyph,
            self.icon(SECONDARY),
        )?;
        self.text(
            label,
            &font,
            D2D_RECT_F {
                left: left + side + gap,
                ..rect
            },
            self.text_ink(1.0, crate::theme::TextSurface::Raised),
        )
    }
    /// Two halves in one capsule, the chosen one filled; `at` slides that fill from the first (0) to the second (1).
    fn switch(&self, halves: [D2D_RECT_F; 2], labels: [&str; 2], at: f32) -> Result<()> {
        let [first, second] = halves;
        let both = D2D_RECT_F {
            right: second.right,
            ..first
        };
        self.choice(both, false, Stand::Rest)?;
        let shift = (second.left - first.left) * at;
        let chosen = D2D_RECT_F {
            left: first.left + shift,
            right: first.right + shift,
            ..first
        };
        self.choice(chosen, true, Stand::Selected)?;
        for (index, (rect, label)) in halves.into_iter().zip(labels).enumerate() {
            let on = (index == 1) == (at >= 0.5);
            let p = if on {
                self.p.on(Stand::Selected)
            } else {
                *self.p
            };
            let ink = Page { p: &p, ..*self }.text_ink(
                if on { 1.0 } else { STRONG },
                crate::theme::TextSurface::Stacked,
            );
            let font = self.font(BODY, if on { SEMI } else { NORMAL }, MIDDLE);
            self.text(label, &font, rect, ink)?;
        }
        Ok(())
    }
    /// A page's one-line message, with the chip under it its state asks for: "Set city" without a place,
    /// "Refresh" to retry a read (a dim "Updating..." that ignores the pointer while one runs).
    fn message(&self, text: &str, action: crate::weather::Action) -> Result<()> {
        use crate::weather::Action;
        self.text(
            text,
            &self.font(LABEL, NORMAL, LEAD),
            self.at(layout::PAD, layout::BODY_Y, 352.0, 40.0),
            self.text_ink(STRONG, crate::theme::TextSurface::Body),
        )?;
        let slot = self.slot(layout::recovery_button(self.dpi));
        match action {
            Action::None => {}
            Action::SetCity => self.chip(slot, "Set city")?,
            Action::Refresh(false) => self.chip(slot, "Refresh")?,
            Action::Refresh(true) => {
                self.surface(slot, None, RAISED, Stand::Disabled)?;
                self.text(
                    "Updating...",
                    &self.font(LABEL, SEMI, MIDDLE),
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
}

/// The radius of a capsule's ends, lying or standing (the lists' scroll bar stands).
fn round_end(rect: &D2D_RECT_F) -> f32 {
    (rect.bottom - rect.top).min(rect.right - rect.left) / 2.0
}

/// A page other than Media (`tab`, and whether it is the one leaving a switch), at `reveal` so it arrives as the pill's
/// content leaves. The tab row over it stays put (`rail`).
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
    // A tab switch slides the page in from the side it came from; the one that leaves slides out the other way.
    let t = motion::smooth(scene.fx.page.clamp(0.0, 1.0));
    let offset = scene.fx.dir * 18.0 * scale * if leaving { -t } else { 1.0 - t };
    // SAFETY: a transform on the frame's live context; the notch resets it after the page.
    unsafe { context.SetTransform(&Matrix3x2::translation(offset, 0.0)) };
    match tab {
        Tab::Timer => timer_page(&g, scene),
        Tab::Shelf => shelf_page(&g, scene),
        Tab::Weather => weather_page(&g, scene),
        Tab::Prayer => match scene.log {
            Some(log) => prayer_log::log_page(&g, log),
            None => prayer_page(&g, scene),
        },
        Tab::Widgets => today_page(&g, scene),
        Tab::Dhikr => match scene.reading {
            Some(read) => reading::reading_page(&g, read),
            None => dhikr_page(&g, scene),
        },
        _ => Ok(()),
    }
}

/// The Now page's own content under its clock (`media::media_page`): the date at the right, and the press row with the
/// one line that matters now, which opens its tab, or the media status.
pub(super) fn now_page(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    status: Option<Status>,
    p: &Palette,
) -> Result<()> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Ok(());
    }
    let g = &Page {
        context,
        body,
        scale: scene.dpi as f32 / 96.0,
        reveal,
        dpi: scene.dpi,
        p,
    };
    let plain = crate::theme::TextSurface::Body;
    for (text, font, y, alpha) in [
        (scene.date, g.font(LABEL, SEMI, TRAIL), 53.0, 1.0),
        (scene.hijri, g.font(BODY, NORMAL, TRAIL), 73.0, SECONDARY),
    ] {
        g.text(
            text,
            &g.fitted(text, font, 176.0)?,
            g.at(200.0, y, 176.0, 20.0),
            g.text_ink(alpha, plain),
        )?;
    }
    let (x, y, w, h) = layout::GLANCE;
    let row = g.at(x, y, w, h);
    g.choice(row, false, Stand::Rest)?;
    let status = status.unwrap_or(Status {
        text: "Nothing playing.",
        time: "",
        tab: Tab::Media,
    });
    if scene.line_wash > 0.0 && status.tab != Tab::Media {
        g.faded(scene.line_wash).choice(row, true, Stand::Hover)?;
    }
    glyphs::draw(
        context,
        g.at(x + 12.0, y + 9.0, 18.0, 18.0),
        Glyph::tab(status.tab),
        g.icon(SECONDARY),
    )?;
    let raised = crate::theme::TextSurface::Raised;
    g.text(
        status.text,
        &g.font(LABEL, SEMI, LEAD),
        g.at(x + 40.0, y, 236.0, h),
        g.text_ink(1.0, raised),
    )?;
    g.text(
        status.time,
        &g.font(LABEL, NORMAL, TRAIL),
        g.at(x + 278.0, y, 60.0, h),
        g.text_ink(SECONDARY, raised),
    )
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
    let [(wx, wy, ..), (cx, cy, cw, _), (sx, sy, ..)] = layout::TODAY_TILES;
    let water = format!("{}/{}", today.drank, today.goal);
    g.text(
        "Water",
        &g.font(BODY, NORMAL, LEAD),
        g.at(wx + 12.0, wy + 8.0, 60.0, 16.0),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
    )?;
    g.text(
        &water,
        &g.fitted(&water, g.display(HERO_M, BOLD, LEAD), 88.0)?,
        g.at(wx + 12.0, wy + 26.0, 90.0, 28.0),
        g.text_ink(1.0, crate::theme::TextSurface::Raised),
    )?;
    let bar = g.at(wx + 12.0, wy + 70.0, 40.0, 5.0);
    g.track(bar, g.ink(SELECTED))?;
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
    let date = format!("{}, {}", today.weekday, today.month);
    g.text(
        &today.day.to_string(),
        &g.display(DAY, BOLD, LEAD),
        g.at(cx + 12.0, cy + 6.0, cw - 24.0, 34.0),
        g.text_ink(1.0, crate::theme::TextSurface::Raised),
    )?;
    g.text(
        &date,
        &g.fitted(&date, g.font(BODY, NORMAL, LEAD), cw - 20.0)?,
        g.at(cx + 12.0, cy + 42.0, cw - 19.0, 16.0),
        g.text_ink(STRONG, crate::theme::TextSurface::Raised),
    )?;
    g.text(
        &today.hijri,
        &g.fitted(&today.hijri, g.font(BODY, NORMAL, LEAD), cw - 20.0)?,
        g.at(cx + 12.0, cy + 60.0, cw - 19.0, 16.0),
        g.text_ink(SECONDARY, crate::theme::TextSurface::Raised),
    )?;
    for (row, (label, meter)) in ["CPU", "Memory", "Disk"]
        .iter()
        .zip(today.meters)
        .enumerate()
    {
        let top = sy + 8.0 + 25.0 * row as f32;
        let raised = crate::theme::TextSurface::Raised;
        g.text(
            label,
            &g.font(BODY, NORMAL, LEAD),
            g.at(sx + 12.0, top, 60.0, 16.0),
            g.text_ink(SECONDARY, raised),
        )?;
        // No sample yet: an ellipsis and no track, which would read as 0%.
        let value = meter.map_or("\u{2026}".to_owned(), |percent| format!("{percent}%"));
        g.text(
            &value,
            &g.font(BODY, SEMI, TRAIL),
            g.at(sx + 56.0, top, 44.0, 16.0),
            g.text_ink(1.0, raised),
        )?;
        let bar = g.at(sx + 12.0, top + 17.0, 88.0, 4.0);
        let Some(width) = meter_width(meter, bar.right - bar.left, 4.0 * g.scale) else {
            continue;
        };
        g.track(bar, g.ink(SELECTED))?;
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

/// The date tile's day number.
const DAY: f32 = 30.0;
/// A Today meter's fill over a `track` wide bar: `None` before the first sample, 0 for a real 0% (the empty
/// track), else at least `min` so a low reading still shows.
fn meter_width(meter: Option<u8>, track: f32, min: f32) -> Option<f32> {
    meter.map(|percent| match percent {
        0 => 0.0,
        _ => (track * f32::from(percent.min(100)) / 100.0).max(min),
    })
}

/// The Timer page. Running or paused: the digits at the left, what they count and the progress right of them, the
/// controls across the press row. Idle or just finished: the presets, then Focus, Remind and Stopwatch, then any
/// reminders waiting.
fn timer_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let body = crate::theme::TextSurface::Body;
    let Some(view) = scene.timer.filter(|view| !view.done) else {
        let controls = crate::timer::controls(scene.timer);
        for (index, control) in controls[..4].iter().enumerate() {
            let rect = g.slot(layout::page_button(index, 0, scene.dpi));
            g.choice(rect, true, Stand::Rest)?;
            g.text(
                &control.label(),
                &g.font(14.0, SEMI, MIDDLE),
                rect,
                g.text_ink(1.0, crate::theme::TextSurface::Selected),
            )?;
        }
        let focus = layout::page_button(4, 0, scene.dpi);
        g.icon_chip(g.slot(focus), Glyph::Focus, "Focus")?;
        g.icon_chip(
            g.slot(layout::remind_button(scene.dpi)),
            Glyph::Bell,
            "Remind",
        )?;
        g.icon_chip(
            g.slot(layout::watch_button(scene.dpi)),
            Glyph::Timer,
            "Stopwatch",
        )?;
        return reminder_rows(g, scene);
    };
    g.text(
        &view.panel,
        &g.fitted(&view.panel, g.display(HERO_L, BOLD, LEAD), 132.0)?,
        g.at(layout::PAD, layout::BODY_Y, 134.0, 40.0),
        g.text_ink(if view.paused { SECONDARY } else { 1.0 }, body),
    )?;
    let cue = timer_cue(view);
    g.text(
        &cue,
        &g.fitted(&cue, g.font(LABEL, SEMI, TRAIL), BAR_W)?,
        g.at(BAR_X, 53.0, BAR_W, 18.0),
        g.text_ink(1.0, body),
    )?;
    if view.watch {
        g.text(
            &view.laps,
            &g.fitted(&view.laps, g.font(BODY, NORMAL, TRAIL), BAR_W)?,
            g.at(BAR_X, 73.0, BAR_W, 18.0),
            g.text_ink(SECONDARY, body),
        )?;
    } else {
        timer_bar(g, view)?;
    }
    let controls = crate::timer::controls(Some(view));
    for (index, control) in controls.iter().enumerate() {
        let slot = layout::page_button(index, controls.len(), scene.dpi);
        g.chip(g.slot(slot), &control.label())?;
    }
    Ok(())
}

/// The progress capsule beside the digits, under the line that says what they count.
const BAR_X: f32 = 164.0;
const BAR_W: f32 = 212.0;

/// What the running digits count: the round, the break, a plain timer's full length, or the stopwatch.
fn timer_cue(view: &crate::timer::View) -> String {
    match view.cycle {
        _ if view.watch => "Stopwatch".into(),
        Some((at, count)) if at % 2 == 0 => {
            format!("Focus, round {} of {}", at / 2 + 1, count.div_ceil(2))
        }
        _ if !view.label.is_empty() => view.label.clone(),
        _ if view.paused => "Paused".into(),
        _ if view.total < 60 => format!("of {} s", view.total),
        _ => format!("of {} min", view.total.div_ceil(60)),
    }
}

/// The waiting reminders under the buttons: a bell, the words, the time and a quiet cancel on each row.
fn reminder_rows(g: &Page, scene: &NotchScene) -> Result<()> {
    let body = crate::theme::TextSurface::Body;
    for (index, (time, words)) in scene.reminders.iter().enumerate() {
        let row = g.slot(layout::remind_row(index, scene.dpi));
        let across = |left: f32, right: f32| D2D_RECT_F {
            left: row.left + left * g.scale,
            right: row.left + right * g.scale,
            ..row
        };
        glyph_in(g, Glyph::Bell, across(12.0, 28.0), 16.0, g.icon(SECONDARY))?;
        g.text(
            words,
            &g.font(LABEL, NORMAL, LEAD),
            across(40.0, 244.0),
            g.text_ink(1.0, body),
        )?;
        g.text(
            time,
            &g.font(LABEL, NORMAL, TRAIL),
            across(248.0, 312.0),
            g.text_ink(SECONDARY, body),
        )?;
        let cancel = g.slot(layout::remind_cancel(index, scene.dpi));
        glyph_in(g, Glyph::Close, cancel, 14.0, g.icon(SECONDARY))?;
    }
    Ok(())
}

/// The countdown's capsule: one track with its fill, or for a Pomodoro the round's segments (focus 4 units, a
/// short break 2, the closing long break 3) where finished ones are full, the current one fills with the time
/// gone and the rest wait. Paused dims the fill.
fn timer_bar(g: &Page, view: &crate::timer::View) -> Result<()> {
    let (y, height, gap) = (80.0, 6.0, 4.0);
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
    let unit = (BAR_W - gap * (count - 1) as f32) / (0..count).map(weight).sum::<f32>();
    let lit = g.accent(if view.paused { 0.5 } else { 1.0 });
    let mut left = BAR_X;
    for index in 0..count {
        let segment = g.at(left, y, unit * weight(index), height);
        g.track(segment, g.ink(SELECTED))?;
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
                right: (segment.left + wide.max(height * g.scale)).min(segment.right),
                ..segment
            };
            g.fill(part, None, lit)?;
        }
        left += unit * weight(index) + gap;
    }
    Ok(())
}

/// The Shelf page's two lists: the Files | Copied switch and the list's tools, then its rows, or one tile that says why
/// it is empty (dashed on Files, where it takes drops).
fn shelf_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let halves = [0, 1].map(|half| g.slot(layout::shelf_switch(scene.dpi, half)));
    let [files, copied] = ["Files", "Copied"].map(str::to_owned);
    let labels = [
        (files, scene.list.counts[0]),
        (copied, scene.list.counts[1]),
    ]
    .map(|(name, count)| match count {
        0 => name,
        _ => format!("{name} {count}"),
    });
    let at = if scene.clips { 1.0 } else { 0.0 };
    g.switch(halves, [&labels[0], &labels[1]], at)?;
    shelf_tools(g, scene)?;
    if !scene.shelf.is_empty() {
        return shelf_rows(g, scene);
    }
    let zone = g.slot(layout::shelf_zone(scene.dpi));
    g.tile(zone)?;
    let (glyph, title, line) = match (scene.clips, scene.clips_paused) {
        (false, _) => (Glyph::Shelf, "Drop a file here.", "It will wait."),
        (true, true) => (Glyph::Text, "Copying paused.", "New copies stay out."),
        (true, false) => (
            Glyph::Text,
            "Nothing copied yet.",
            "Copy some text. It waits here.",
        ),
    };
    if !scene.clips {
        drop_zone(g.context, zone, g.scale, g.ink(SELECTED))?;
    }
    let raised = crate::theme::TextSurface::Raised;
    glyphs::draw(
        g.context,
        g.at(44.0, 127.0, 22.0, 22.0),
        glyph,
        g.icon(SECONDARY),
    )?;
    g.text(
        title,
        &g.font(LABEL, SEMI, LEAD),
        g.at(80.0, 118.0, 280.0, 20.0),
        g.text_ink(1.0, raised),
    )?;
    g.text(
        line,
        &g.font(BODY, NORMAL, LEAD),
        g.at(80.0, 138.0, 280.0, 17.0),
        g.text_ink(SECONDARY, raised),
    )
}

/// The shown list's tools, at the switch's right.
fn shelf_tools(g: &Page, scene: &NotchScene) -> Result<()> {
    let dpi = scene.dpi;
    if scene.clips {
        // Pause holds the corner in every state; nothing copied yet has nothing to clear. Both stay neutral, never
        // Lamp: neither is the page's primary action.
        if !scene.shelf.is_empty() {
            g.chip(g.slot(layout::copied_button(dpi, false)), "Clear")?;
        }
        let slot = g.slot(layout::copied_button(dpi, true));
        let stand = if scene.clips_paused {
            Stand::Selected
        } else {
            Stand::Rest
        };
        g.choice(slot, scene.clips_paused, stand)?;
        let on = g.p.on(stand);
        return g.text(
            if scene.clips_paused {
                "Resume"
            } else {
                "Pause"
            },
            &g.font(BODY, SEMI, MIDDLE),
            slot,
            Page { p: &on, ..*g }.text_ink(1.0, crate::theme::TextSurface::Selected),
        );
    }
    let undo = scene.shelf_undo.then_some((true, Glyph::Undo));
    for (undo, glyph) in [(false, Glyph::Add)].into_iter().chain(undo) {
        let slot = g.slot(layout::shelf_action(dpi, undo));
        g.choice(slot, false, Stand::Rest)?;
        glyph_in(g, glyph, slot, 18.0, g.icon(STRONG))?;
    }
    match scene.shelf_all {
        Some(all) => take_all_chip(g, scene, all),
        None => Ok(()),
    }
}

/// The neutral "Drag all N" chip (never Lamp): a two-bar grip and the count. Hover (and its drag) deepens the
/// fill to 0.24, lifts the label to full ink and grows it 1.04.
fn take_all_chip(g: &Page, scene: &NotchScene, all: crate::graphics::ShelfAll) -> Result<()> {
    let hover = if all.dragging { 1.0 } else { all.hover };
    let rest = g.slot(layout::shelf_take_all(scene.dpi));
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
    let stand = if hover >= 0.5 {
        Stand::Hover
    } else {
        Stand::Rest
    };
    g.surface(rect, None, RAISED + (0.24 - RAISED) * hover, stand)?;
    for dy in [-2.0, 2.0] {
        let top = cy + (dy - 0.875) * g.scale;
        let bar = D2D_RECT_F {
            left: rect.left + 11.0 * g.scale,
            top,
            right: rect.left + 19.0 * g.scale,
            bottom: top + 1.75 * g.scale,
        };
        g.fill(bar, None, g.ink(SECONDARY))?;
    }
    let label = D2D_RECT_F {
        left: rect.left + 25.0 * g.scale,
        ..rect
    };
    g.text(
        &format!("Drag all {}", all.count),
        &g.font(BODY, SEMI, LEAD),
        label,
        g.text_ink(
            STRONG + (1.0 - STRONG) * hover,
            crate::theme::TextSurface::Selected,
        ),
    )
}

/// The empty shelf's soft drop zone: a dashed outline, the one outline in the grammar.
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

/// Prayer and Dhikr share these two-line choices. The chip's content draws with the returned palette.
fn choice_chip(g: &Page, rect: D2D_RECT_F, selected: bool) -> Result<Palette> {
    let stand = if selected {
        Stand::Selected
    } else {
        Stand::Rest
    };
    g.choice(rect, selected, stand)?;
    Ok(g.p.on(stand))
}

fn prayer_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let Some(view) = scene.prayer else {
        return Ok(());
    };
    if let Some(message) = view.message {
        return g.message(message, view.action);
    }
    let body = crate::theme::TextSurface::Body;
    g.text(
        &view.next,
        &g.display(HERO_M, BOLD, LEAD),
        g.at(layout::PAD, 46.0, 170.0, 32.0),
        g.text_ink(1.0, body),
    )?;
    g.text(
        &view.left,
        &g.font(LABEL, NORMAL, LEAD),
        g.at(layout::PAD, 75.0, 170.0, 17.0),
        g.text_ink(STRONG, body),
    )?;
    match &view.fast {
        Some(fast) => fast_strip(g, scene.dpi, fast, scene.fx.fast)?,
        None => sun_arc(g, view)?,
    }
    for (index, row) in view.rows.iter().enumerate() {
        let chip = g.slot(layout::prayer_chip(index, scene.dpi));
        let next = view.chip == Some(index);
        let on = choice_chip(g, chip, next)?;
        let g = &Page { p: &on, ..*g };
        let alpha = if next { 1.0 } else { SECONDARY };
        let (left, top) = (chip.left, chip.top);
        let line = |dy: f32, h: f32| D2D_RECT_F {
            left,
            top: top + dy * g.scale,
            right: chip.right,
            bottom: top + (dy + h) * g.scale,
        };
        g.text(
            row.name,
            &g.font(11.0, if next { SEMI } else { NORMAL }, MIDDLE),
            line(3.0, 15.0),
            g.text_ink(alpha, crate::theme::TextSurface::Selected),
        )?;
        g.text(
            &row.time,
            &g.display(LABEL, if next { BOLD } else { SEMI }, MIDDLE),
            line(17.0, 16.0),
            g.text_ink(
                if next || row.current { 1.0 } else { SECONDARY },
                crate::theme::TextSurface::Selected,
            ),
        )?;
        if let Some(mark) = row.mark {
            // Left of the centred time, on its line (the name above stays clear).
            let (x, y) = (
                (chip.left + chip.right) / 2.0 - 23.0 * g.scale,
                top + 25.0 * g.scale,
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
/// a dot when late), a short dash when missed, a short slash when excused and a faint dot when nothing was recorded
/// (never the missed dash); nothing before its window.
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
    let alpha = match mark {
        Mark::Missed => 0.42,
        Mark::Unrecorded => 0.3,
        Mark::Excused => 0.5,
        _ => alpha,
    } * pop.clamp(0.0, 1.0);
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
            Mark::Excused => g.context.DrawLine(
                point(-2.5, 3.0),
                point(2.5, -3.0),
                &brush,
                width,
                Some(&style),
            ),
            Mark::Unrecorded => g.context.FillEllipse(
                &D2D1_ELLIPSE {
                    point: point(0.0, 0.0),
                    radiusX: 1.3 * grown,
                    radiusY: 1.3 * grown,
                },
                &brush,
            ),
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

/// The Dhikr page: the count and its target at the left, one bead capsule (a tap counts; its fill lightens on the
/// press and a Lamp track inside its foot shows the target), Reset once counting (Undo after it), and the four phrase chips.
fn dhikr_page(g: &Page, scene: &NotchScene) -> Result<()> {
    use crate::layout::dhikr::{BEAD, RESET, chip};
    let Some(view) = scene.dhikr else {
        return Ok(());
    };
    let on = crate::theme::TextSurface::Body;
    let swap = view.swap.clamp(0.0, 1.0);
    let fade = |same| {
        if same || swap >= 1.0 {
            [0.0, 1.0]
        } else {
            [1.0 - swap, swap]
        }
    };
    let counts = [&view.old_count, &view.count];
    for (text, alpha) in counts.into_iter().zip(fade(view.old_count == view.count)) {
        if alpha == 0.0 {
            continue;
        }
        // Long counts (up to 99,999) put the goal below the number, clear of the bead.
        let stacked = text.len() >= 4 || (!view.track && text.len() == 3);
        let big = g.display(if stacked { HERO_M } else { HERO_L }, BOLD, LEAD);
        let (number, goal) = if stacked {
            (g.at(24.0, 48.0, 94.0, 28.0), g.at(24.0, 75.0, 94.0, 17.0))
        } else {
            let after = super::text_width(text, &big)? / g.scale + 6.0;
            (
                g.at(24.0, 52.0, 94.0, 40.0),
                g.at(24.0 + after, 63.0, 94.0 - after, 20.0),
            )
        };
        let g = &g.faded(alpha);
        g.text(text, &big, number, g.text_ink(1.0, on))?;
        g.text(
            &view.caption,
            &g.font(LABEL, NORMAL, LEAD),
            goal,
            g.text_ink(SECONDARY, on),
        )?;
    }
    let bead = g.at(BEAD.0, BEAD.1, BEAD.2, BEAD.3);
    let pressed = g.p.high_contrast.is_some() && view.press > 0.0;
    g.choice(
        bead,
        false,
        if pressed { Stand::Hover } else { Stand::Rest },
    )?;
    if view.press > 0.0 && !pressed {
        let mut pressed = g.choice_fill(true);
        pressed.a *= view.press.min(1.0);
        g.fill(bead, None, pressed)?;
    }
    let raised = crate::theme::TextSurface::Raised;
    let helper_visible = !view.helper.is_empty() || (!view.old_helper.is_empty() && swap < 1.0);
    g.text(
        view.name,
        &g.font(14.0, SEMI, MIDDLE),
        if view.track || helper_visible {
            g.at(
                BEAD.0,
                BEAD.1 + 2.0,
                BEAD.2,
                if helper_visible { 20.0 } else { 26.0 },
            )
        } else {
            bead
        },
        g.text_ink(1.0, raised),
    )?;
    let helpers = [view.old_helper, view.helper];
    for (text, alpha) in helpers
        .into_iter()
        .zip(fade(view.old_helper == view.helper))
    {
        if !text.is_empty() && alpha > 0.0 {
            g.text(
                text,
                &g.font(CAPTION, NORMAL, MIDDLE),
                g.at(BEAD.0, BEAD.1 + 22.0, BEAD.2, 14.0),
                g.faded(alpha).text_ink(SECONDARY, raised),
            )?;
        }
    }
    if view.track && !helper_visible {
        let track = g.at(BEAD.0 + 36.0, BEAD.1 + 29.0, BEAD.2 - 72.0, 3.0);
        g.track(track, g.choice_fill(true))?;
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
    if view.counting || view.undo {
        let reset = g.at(RESET.0, RESET.1, RESET.2, RESET.3);
        g.choice(reset, false, Stand::Rest)?;
        g.text(
            if view.undo { "Undo" } else { "Reset" },
            &g.font(BODY, SEMI, MIDDLE),
            reset,
            g.text_ink(STRONG, raised),
        )?;
    }
    reading::dhikr_entry(g, &view.entry)?;
    for (index, (name, target)) in crate::dhikr::PHRASES.iter().enumerate() {
        let (x, y, w, h) = chip(index);
        let chosen = index == view.chosen;
        let on = choice_chip(g, g.at(x, y, w, h), chosen)?;
        let g = &Page { p: &on, ..*g };
        let selected = crate::theme::TextSurface::Selected;
        g.text(
            name,
            &g.fitted(
                name,
                g.font(11.0, if chosen { SEMI } else { NORMAL }, MIDDLE),
                w - 8.0,
            )?,
            g.at(x, y + 3.0, w, 15.0),
            g.text_ink(1.0, selected),
        )?;
        let target = if *target == 0 {
            "Any".to_owned()
        } else {
            target.to_string()
        };
        g.text(
            &target,
            &g.font(LABEL, SEMI, MIDDLE),
            g.at(x, y + 17.0, w, 16.0),
            g.text_ink(if chosen { 1.0 } else { STRONG }, selected),
        )?;
    }
    Ok(())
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
            &g.font(BODY, NORMAL, align),
            g.at(216.0, 53.0, 160.0, 16.0),
            g.text_ink(SECONDARY, crate::theme::TextSurface::Body),
        )
    };
    if fast.began {
        caption(LEAD, &format!("Imsak {}", fast.imsak))?;
        caption(TRAIL, &format!("Iftar {}", fast.iftar))?;
    } else {
        caption(LEAD, &format!("Suhoor until {}", fast.imsak))?;
    }
    g.track(g.at(216.0, 78.0, 160.0, 6.0), g.choice_fill(true))?;
    if share > 0.0 {
        let width = (160.0 * share).max(6.0);
        g.fill(g.at(216.0, 78.0, width, 6.0), None, g.accent(1.0))?;
    }
    if fast.sunset {
        // The one moment of the sun: it sets on the track's end at Iftar.
        // SAFETY: a brush and a shape on the frame's own device context.
        unsafe {
            let brush = g.context.CreateSolidColorBrush(&g.accent(1.0), None)?;
            g.context.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 {
                        X: g.body.left + 373.0 * g.scale,
                        Y: g.body.top + 81.0 * g.scale,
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
    let stand = if ticked { Stand::Selected } else { Stand::Rest };
    let tone = RAISED + (SELECTED - RAISED) * pop.clamp(0.0, 1.0);
    g.surface(chip, None, tone, stand)?;
    let on = g.p.on(stand);
    let g = &Page { p: &on, ..*g };
    let (label, weight, alpha) = if ticked {
        ("Fasted today", SEMI, 1.0)
    } else {
        ("Mark today as fasted", SEMI, 1.0)
    };
    let (mid, centre) = (
        (chip.left + chip.right) / 2.0,
        (chip.top + chip.bottom) / 2.0,
    );
    // The mark sits left of the centred label: a hollow ring that gives way to the check as the tick pops in.
    let (settled, grown) = (pop.clamp(0.0, 1.0), pop.max(0.0));
    let mark = mid - (72.0 - 23.0 * settled) * g.scale;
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
        left: mark + 12.0 * g.scale,
        right: chip.right,
        ..chip
    };
    g.text(
        label,
        &g.font(LABEL, weight, LEAD),
        text,
        g.text_ink(alpha, crate::theme::TextSurface::Selected),
    )
}

/// The sun follows the five prayer times across a shallow arc.
fn sun_arc(g: &Page, view: &crate::prayer_tab::View) -> Result<()> {
    let point = |u: f32| Vector2 {
        X: g.body.left + (222.0 + u * 148.0) * g.scale,
        Y: g.body.top + (86.0 - 30.0 * (1.0 - (2.0 * u - 1.0).powi(2))) * g.scale,
    };
    let sun = view.sun.clamp(0.0, 1.0);
    let waiting = if g.p.high_contrast.is_some() {
        g.quiet(1.0)
    } else {
        g.choice_fill(true)
    };
    // SAFETY: brushes and shapes live for this draw on the frame's own device context.
    unsafe {
        let (passed, ahead) = (
            g.context.CreateSolidColorBrush(&g.accent(1.0), None)?,
            g.context.CreateSolidColorBrush(&waiting, None)?,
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
        g.context.FillEllipse(
            &D2D1_ELLIPSE {
                point: point(sun),
                radiusX: 6.0 * g.scale,
                radiusY: 6.0 * g.scale,
            },
            &passed,
        );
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
    let (outer, inner, middle) = crate::privacy::dot_place(
        scene.progress,
        layout::notch_shape(scene.progress, scene.track.is_some()).height,
    );
    let (r, y) = (3.0 * scale, body.top + middle * scale);
    // Amber for the microphone, green for the camera: signal colours, a deeper pair on a light body. A muted mic is a
    // ring in the theme's accent in the mic's place (`privacy::mic_dot`), so it differs by shape too.
    let (green, amber) = if p.ink.0 < 128 {
        ((21, 128, 61), (180, 83, 9))
    } else {
        ((34, 197, 94), (245, 158, 11))
    };
    let muted = scene.privacy[2];
    for (inset, alpha, colour, ring) in [
        (outer, scene.privacy[1], green, false),
        (inner, scene.privacy[0] * (1.0 - muted), amber, false),
        (inner, p.ink_alpha(muted), p.accent, true),
    ] {
        if alpha <= 0.0 {
            continue;
        }
        let x = body.right - inset * scale;
        let width = 1.5 * scale;
        let r = if ring { r - width / 2.0 } else { r };
        let dot = D2D_RECT_F {
            left: x - r,
            top: y - r,
            right: x + r,
            bottom: y + r,
        };
        // SAFETY: context is live between surface BeginDraw/EndDraw; the brush lives for this draw.
        unsafe {
            let brush = context.CreateSolidColorBrush(&with_alpha(colour, alpha), None)?;
            if ring {
                context.DrawRoundedRectangle(&rounded(dot, r), &brush, width, None);
            } else {
                context.FillRoundedRectangle(&rounded(dot, r), &brush);
            }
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

/// The list's rows: an icon and its name; the pointed (or focused) one is filled and shows Share and Remove. A list
/// longer than the page has a thumb at the right.
fn shelf_rows(g: &Page, scene: &NotchScene) -> Result<()> {
    let count = scene.list.counts[usize::from(scene.clips)];
    // The "Drag all" chip previews what goes: hovered, files lift and what stays fades; mid-drag, what left dims.
    let all = scene.shelf_all.filter(|_| !scene.clips);
    let (preview, dragging) = all.map_or((0.0, false), |all| (all.hover, all.dragging));
    let raised = crate::theme::TextSurface::Raised;
    for (index, item) in scene.shelf.iter().enumerate() {
        let row = g.slot(layout::list_row(index, count, scene.dpi));
        let stays = item.missing || item.thumb.is_some();
        // The tools hide while the "Drag all" chip is hovered.
        let tools = scene.list.hover == Some(index) && preview <= 0.0 && !dragging;
        let lift = match (tools, stays) {
            (true, _) => 1.0,
            (_, true) => 0.0,
            _ => preview,
        };
        if lift > 0.0 {
            g.faded(lift).choice(row, true, Stand::Hover)?;
        }
        let tone = match (stays, dragging) {
            (false, true) => TERTIARY,
            (true, false) => 1.0 - (1.0 - DISABLED) * preview,
            _ => 1.0,
        } * if item.missing { DISABLED } else { 1.0 };
        let p = if item.missing {
            g.p.on(Stand::Disabled)
        } else {
            *g.p
        };
        let g = &Page { p: &p, ..*g };
        let side = 16.0 * g.scale;
        let square = pixel_square(
            row.left + 12.0 * g.scale,
            (row.top + row.bottom - side) / 2.0,
            side,
        );
        match item.thumb {
            Some(pixels) => {
                super::shot::small(g.context, square, g.scale, pixels, tone * g.reveal)?;
            }
            None => {
                let glyph = if scene.clips {
                    Glyph::Text
                } else {
                    Glyph::File
                };
                glyphs::draw(g.context, square, glyph, g.icon(SECONDARY * tone))?;
            }
        }
        let share = !scene.clips && !stays;
        let target = |share| g.slot(layout::list_remove(index, scene.dpi, share));
        let right = if tools {
            target(share).left
        } else {
            row.right - 12.0 * g.scale
        };
        let font = g.font(LABEL, NORMAL, LEAD);
        let line = D2D_RECT_F {
            left: row.left + 40.0 * g.scale,
            right,
            ..row
        };
        let ink = |alpha| text_ink(g.p, alpha * tone, g.reveal, raised, item.missing);
        g.text(item.name, &font, line, ink(1.0))?;
        // A kept shot reads "10:24 until quit": the time, then the quieter promise 4 DIP on.
        if item.thumb.is_some() {
            let rest = D2D_RECT_F {
                left: line.left + text_width(item.name, &font)? + 4.0 * g.scale,
                ..line
            };
            g.text("until quit", &font, rest, ink(SECONDARY))?;
        }
        if tools {
            glyph_in(g, Glyph::Close, target(false), 16.0, g.icon(STRONG))?;
            if share {
                glyph_in(g, Glyph::Share, target(true), 16.0, g.icon(STRONG))?;
            }
        }
    }
    if let Some((x, y, w, h)) = layout::list_thumb(scene.list.top, count) {
        let (tx, ty, tw, th) = layout::LIST_TRACK;
        g.track(g.at(tx, ty, tw, th), g.choice_fill(false))?;
        g.fill(g.at(x, y, w, h), None, g.ink(TERTIARY))?;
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
    fn a_capsules_ends_follow_its_short_side_lying_or_standing() {
        let rect = |right, bottom| D2D_RECT_F {
            right,
            bottom,
            ..Default::default()
        };
        assert_eq!(super::round_end(&rect(160.0, 6.0)), 3.0);
        assert_eq!(super::round_end(&rect(4.0, 208.0)), 2.0);
    }

    #[test]
    fn a_meter_reads_measuring_until_sampled_and_zero_is_an_empty_track() {
        assert_eq!(super::meter_width(None, 100.0, 4.0), None);
        assert_eq!(super::meter_width(Some(0), 100.0, 4.0), Some(0.0));
        assert_eq!(super::meter_width(Some(1), 100.0, 4.0), Some(4.0));
        assert_eq!(super::meter_width(Some(150), 100.0, 4.0), Some(100.0));
    }

    use super::*;

    #[test]
    fn the_running_timer_says_what_it_counts_and_a_paused_round_keeps_its_cue() {
        use crate::timer::{Ctl, View, controls};
        let paused = |label: &str, cycle| View::paused(768, 1500, label.into(), cycle);
        let round = paused("Focus", Some((0, 8)));
        assert_eq!(timer_cue(&round), "Focus, round 1 of 4");
        assert_eq!(controls(Some(&round))[0], Ctl::Resume);
        assert_eq!(
            timer_cue(&paused("Focus", Some((4, 8)))),
            "Focus, round 3 of 4"
        );
        assert_eq!(
            timer_cue(&paused("Short break", Some((1, 8)))),
            "Short break"
        );
        assert_eq!(timer_cue(&paused("", None)), "Paused");
        let running = View {
            paused: false,
            ..paused("", None)
        };
        assert_eq!(timer_cue(&running), "of 25 min");
    }

    #[test]
    fn every_tab_name_fits_the_row_and_the_longest_page_label_only_shrinks() {
        for scale in [1.0, 1.25, 1.5, 2.0, 4.5] {
            let font = Font {
                family: TEXT_FONT,
                size: LABEL * scale,
                weight: SEMI,
                designator: 1.0,
                align: TRAIL,
            };
            let room = layout::RAIL_LABEL.2 * scale;
            for tab in crate::tabs::DEFAULT_ORDER {
                assert!(text_width(tab.name(), &font).unwrap() <= room, "{tab:?}");
            }
            let focus = crate::pomo::focus_summary([120, 60, 90, 3]);
            for text in [focus.as_str(), "29 Jumada al-Akhirah 1448 AH"] {
                assert!(
                    text_width(text, &font).unwrap() * 0.7 <= room,
                    "{text} at {scale}"
                );
            }
        }
    }
}
