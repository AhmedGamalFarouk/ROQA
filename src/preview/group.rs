use super::{
    Placement, Thumbnail,
    close_button::{CloseButton, color},
    pointed_window, track_leave,
};
use crate::{
    dock,
    graphics::{Glyph, batch_gdi},
    layout::Bounds,
    native_window::NativeWindow,
    shelf_os::{Drops, Taker},
    theme::{Palette, Rgba},
    window_model::{WindowKey, WindowModel},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND, POINT, RECT},
        Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
        UI::{
            Controls::WM_MOUSELEAVE,
            Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                MSG, WM_CANCELMODE, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP,
                WindowFromPoint,
            },
        },
    },
    core::{Error, Result},
};

/// A strip's padding and its window tile (title over picture), in DIPs (`design/two-dots`).
const PAD: i32 = 12;
const TILE: (i32, i32) = (212, 160);

#[derive(Clone, Copy)]
struct Layout {
    bounds: Bounds,
    dpi: u32,
    rows: usize,
    overflow: bool,
    strip: bool,
}

impl Layout {
    fn strip(at: Placement, count: usize) -> Option<Self> {
        if !(1..=3).contains(&count) {
            return None;
        }
        let px = |dip| dock::px(dip, at.dpi);
        let n = count as i32;
        let width = 2 * px(PAD) + n * px(TILE.0) + (n - 1) * px(8);
        let height = 2 * px(PAD) + px(TILE.1);
        let above = at.dock.y - px(8);
        if width > at.work.width || above - height < at.work.y || above > at.work.y + at.work.height
        {
            return None;
        }
        Some(Self {
            bounds: anchored(at, width, height, above - height),
            dpi: at.dpi,
            rows: count,
            overflow: false,
            strip: true,
        })
    }

    fn list(at: Placement, count: usize) -> Option<Self> {
        let px = |dip| dock::px(dip, at.dpi);
        let bottom = at.work.y + at.work.height;
        let above = (at.dock.y - px(8)).min(bottom);
        let below = (at.dock.y + at.dock.height + px(8)).max(at.work.y);
        for (edge, space, is_above) in [
            (above, above - at.work.y, true),
            (below, bottom - below, false),
        ] {
            let rows = (((space - 2 * px(8)) / px(36)).clamp(0, 6) as usize).min(count);
            if rows == 0 {
                continue;
            }
            let overflow = rows < count;
            let rail = if !overflow {
                0
            } else if rows == 1 {
                2 * px(32)
            } else {
                px(32)
            };
            let width = px(288).min(at.work.width);
            if width < px(56) + px(32) + rail {
                continue;
            }
            let height = rows as i32 * px(36) + 2 * px(8);
            let y = if is_above { edge - height } else { edge };
            return Some(Self {
                bounds: anchored(at, width, height, y),
                dpi: at.dpi,
                rows,
                overflow,
                strip: false,
            });
        }
        None
    }

    fn px(self, dip: i32) -> i32 {
        dock::px(dip, self.dpi)
    }

    fn tile(self, slot: usize) -> Bounds {
        let pad = self.px(8);
        if self.strip {
            let width = self.px(TILE.0);
            return Bounds {
                x: self.px(PAD) + slot as i32 * (width + pad),
                y: self.px(PAD),
                width,
                height: self.px(TILE.1),
            };
        }
        let rail = if !self.overflow {
            0
        } else if self.rows == 1 {
            2 * self.px(32)
        } else {
            self.px(32)
        };
        let height = self.px(36);
        Bounds {
            x: pad,
            y: pad + slot as i32 * height,
            width: self.bounds.width - 2 * pad - rail,
            height,
        }
    }

    fn close(self, tile: Bounds) -> Bounds {
        let side = self.px(32);
        // In a strip it sits on the title's line, at the tile's right end.
        let (right, top) = if self.strip {
            (self.px(4), self.px(2))
        } else {
            let middle = (tile.height - side) / 2;
            (middle, middle)
        };
        Bounds {
            x: tile.x + tile.width - side - right,
            y: tile.y + top,
            width: side,
            height: side,
        }
    }

    /// Where a strip tile's picture of the window goes, under its title.
    fn well(self, tile: Bounds) -> Bounds {
        Bounds {
            x: tile.x + self.px(8),
            y: tile.y + self.px(36),
            width: tile.width - 2 * self.px(8),
            height: self.px(116),
        }
    }

    fn scroll(self, down: bool) -> Bounds {
        let side = self.px(32);
        let pad = self.px(8);
        let mut x = self.bounds.width - pad - side;
        let mut y = pad;
        if self.rows == 1 {
            x -= if down { 0 } else { side };
            y += (self.px(36) - side) / 2;
        } else if down {
            y = self.bounds.height - pad - side;
        }
        Bounds {
            x,
            y,
            width: side,
            height: side,
        }
    }

    /// The title's box in `cell` and, for a window on another screen, its caption's box (`hint` px wide) at the
    /// title's right end, before the close circle.
    fn text(self, cell: Bounds, hint: Option<i32>) -> (RECT, Option<RECT>) {
        let mut title = rect(cell);
        title.left += self.px(if self.strip { 12 } else { 8 });
        if self.strip {
            title.top += self.px(8);
            title.bottom = title.top + self.px(20);
        }
        title.right = self.close(cell).x - self.px(if hint.is_some() { 8 } else { 4 });
        let caption = hint.map(|width| {
            let caption = RECT {
                left: title.right - width,
                ..title
            };
            title.right = caption.left - self.px(8);
            caption
        });
        (title, caption)
    }

    fn window_hit(self, slot: usize, key: WindowKey, point: POINT) -> Option<Hit> {
        let tile = self.tile(slot);
        contains(tile, point).then(|| {
            if inside_circle(self.close(tile), point) {
                Hit::Close(key)
            } else {
                Hit::Activate(key)
            }
        })
    }
}

fn anchored(at: Placement, width: i32, height: i32, y: i32) -> Bounds {
    Bounds {
        x: (at.slot_x - width / 2).clamp(at.work.x, at.work.x + at.work.width - width),
        y,
        width,
        height,
    }
}

fn rect(bounds: Bounds) -> RECT {
    RECT {
        left: bounds.x,
        top: bounds.y,
        right: bounds.x + bounds.width,
        bottom: bounds.y + bounds.height,
    }
}

fn contains(bounds: Bounds, point: POINT) -> bool {
    let area = rect(bounds);
    (area.left..area.right).contains(&point.x) && (area.top..area.bottom).contains(&point.y)
}

fn inside_circle(bounds: Bounds, point: POINT) -> bool {
    if !contains(bounds, point) {
        return false;
    }
    let side = bounds.width;
    let dx = 2 * (point.x - bounds.x) + 1 - side;
    let dy = 2 * (point.y - bounds.y) + 1 - side;
    dx * dx + dy * dy <= side * side
}

fn hover(tile: Rgba, ink: crate::theme::Rgb) -> Rgba {
    let mix = |base: u8, top: u8| ((u16::from(base) * 88 + u16::from(top) * 12 + 50) / 100) as u8;
    Rgba(
        mix(tile.0, ink.0),
        mix(tile.1, ink.1),
        mix(tile.2, ink.2),
        (tile.3 + 0.08).min(1.0),
    )
}

fn inset(bounds: Bounds, by: i32) -> Bounds {
    Bounds {
        x: bounds.x + by,
        y: bounds.y + by,
        width: bounds.width - 2 * by,
        height: bounds.height - 2 * by,
    }
}

fn within(bounds: Bounds, size: (i32, i32)) -> Option<Bounds> {
    let (width, height) = size;
    if width <= 0 || height <= 0 {
        return None;
    }
    let scale = (f64::from(bounds.width) / f64::from(width))
        .min(f64::from(bounds.height) / f64::from(height))
        .min(1.0);
    let width = (f64::from(width) * scale).round().max(1.0) as i32;
    let height = (f64::from(height) * scale).round().max(1.0) as i32;
    Some(Bounds {
        x: bounds.x + (bounds.width - width) / 2,
        y: bounds.y + (bounds.height - height) / 2,
        width,
        height,
    })
}

fn on_screen(mut bounds: Bounds, panel: Bounds) -> Bounds {
    bounds.x += panel.x;
    bounds.y += panel.y;
    bounds
}

struct Tile {
    close: CloseButton,
    image: Thumbnail,
}

struct Entry {
    key: WindowKey,
    title: String,
    tile: Option<Tile>,
    /// Mostly on another monitor than the origin dock's, read once at open.
    elsewhere: bool,
}

/// The caption of a window on another monitor than the dock's (`cook/design/preview-screen-hint.md`).
const ELSEWHERE: &str = "Other screen";

fn monitor(window: HWND) -> HMONITOR {
    // SAFETY: scalar query; a minimized window answers with the monitor it restores to.
    unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) }
}

fn title(model: &WindowModel, key: WindowKey) -> Option<&str> {
    let window = model.windows.iter().find(|window| window.key == key)?;
    Some(window.title.trim()).filter(|title| !title.is_empty())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Hit {
    Activate(WindowKey),
    Close(WindowKey),
    Scroll(bool),
}

pub(super) struct Panel {
    /// While a file is over the dock: every window here hears the drag. First, so it ends before they do.
    takers: Vec<Taker>,
    entries: Vec<Entry>,
    backdrop: crate::graphics::Backdrop,
    window: NativeWindow,
    layout: Layout,
    palette: Palette,
    pub(super) offset: usize,
    hovered: Option<Hit>,
    pressed: Option<(HWND, Hit)>,
    /// The window a middle press landed on: its release there closes it.
    middle: Option<WindowKey>,
    /// Why the last activation did not switch (`dock::action_failure`); the host says it, then clears it.
    pub(super) failure: Option<&'static str>,
    /// The window a right-click wants the menu of; the host takes it.
    pub(super) asked: Option<super::Asked>,
    wheel: i32,
    /// The caption's measured width in this panel's DPI.
    hint: i32,
}

impl Panel {
    pub(super) fn show(
        targets: Vec<WindowKey>,
        model: &WindowModel,
        executable: Option<&str>,
        palette: Palette,
        at: Placement,
    ) -> Result<Self> {
        let list = || {
            Layout::list(at, targets.len())
                .ok_or_else(|| Error::new(E_FAIL, "No room for a window list."))
        };
        let window = NativeWindow::create_overlay("ROQA Window Previews", Some(at.owner))?;
        let strip = Layout::strip(at, targets.len()).and_then(|layout| {
            let tiles: Result<Vec<_>> = targets
                .iter()
                .enumerate()
                .map(|(slot, &target)| {
                    let image = Thumbnail::create(window.0, target)?;
                    let tile = layout.tile(slot);
                    let bounds = within(layout.well(tile), image.size()?)
                        .ok_or_else(|| Error::new(E_FAIL, "No thumbnail image."))?;
                    image.place(on_screen(bounds, layout.bounds))?;
                    let close = CloseButton::create(image.window.0, at.dpi, palette)?;
                    close.place_at(on_screen(layout.close(tile), layout.bounds))?;
                    Ok(Tile { close, image })
                })
                .collect();
            tiles.ok().map(|tiles| (layout, tiles))
        });
        let (layout, tiles) = match strip {
            Some(strip) => strip,
            None => (list()?, Vec::new()),
        };
        let app = executable
            .and_then(|path| std::path::Path::new(path).file_stem())
            .and_then(std::ffi::OsStr::to_str)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Window");
        let mut tiles = tiles.into_iter();
        let origin = monitor(at.owner);
        let entries: Vec<_> = targets
            .into_iter()
            .map(|key| Entry {
                key,
                title: title(model, key).unwrap_or(app).to_owned(),
                tile: tiles.next(),
                elsewhere: monitor(HWND(key.handle as *mut _)) != origin,
            })
            .collect();
        let hint = if entries.iter().any(|entry| entry.elsewhere) {
            crate::graphics::caption_width(ELSEWHERE, 10.5 * at.dpi as f32 / 96.0)
        } else {
            0
        };
        window.resize(layout.bounds)?;
        let panel = Self {
            takers: Vec::new(),
            backdrop: crate::graphics::Backdrop::new(window.0, &palette),
            entries,
            window,
            layout,
            palette,
            offset: 0,
            hovered: None,
            pressed: None,
            middle: None,
            failure: None,
            asked: None,
            wheel: 0,
            hint,
        };
        panel.repaint()?;
        panel.window.show();
        for tile in panel.entries.iter().filter_map(|entry| entry.tile.as_ref()) {
            tile.image.window.show();
            tile.close.show();
        }
        Ok(panel)
    }

    /// The panel's window, and each picture's with its close button.
    fn windows(&self) -> impl Iterator<Item = HWND> {
        let tiles = self.entries.iter().filter_map(|entry| entry.tile.as_ref());
        std::iter::once(self.window.0)
            .chain(tiles.flat_map(|tile| [tile.image.window.0, tile.close.hwnd()]))
    }

    pub(super) fn owns(&self, hwnd: HWND) -> bool {
        self.windows().any(|window| window == hwnd)
    }

    pub(super) fn hear(&mut self, drops: &Drops) {
        if self.takers.is_empty() {
            self.takers = self
                .windows()
                .filter_map(|window| Taker::new(window, drops))
                .collect();
        }
    }

    pub(super) fn drag(&mut self, at: Option<POINT>) -> Option<super::Spot> {
        let hit = at.and_then(|at| self.hit(at)).map(|hit| match hit {
            Hit::Close(key) => Hit::Activate(key),
            hit => hit,
        });
        if hit != self.hovered {
            self.hovered = hit;
            let _ = self.repaint();
        }
        let on = match hit? {
            Hit::Activate(key) | Hit::Close(key) => key.handle,
            Hit::Scroll(down) => usize::from(down), // no window has such a handle
        };
        Some((self.window.0.0 as usize, on))
    }

    pub(super) fn rest(&mut self) -> bool {
        match self.hovered {
            Some(Hit::Activate(key)) => {
                let _ = dock::activate_unclicked(key);
                false
            }
            Some(hit @ Hit::Scroll(down)) => {
                self.scroll(if down { 1 } else { -1 });
                self.hovered = self.can_scroll(down).then_some(hit);
                let _ = self.repaint();
                self.hovered.is_some()
            }
            _ => false,
        }
    }

    pub(super) fn under_pointer(&self) -> bool {
        // SAFETY: queries the scalar capture HWND on the host thread.
        self.owns(pointed_window()) || self.owns(unsafe { GetCapture() })
    }

    /// Whether these are the windows on show, in any order.
    pub(super) fn shows<'a>(&self, mut windows: impl Iterator<Item = &'a WindowKey>) -> bool {
        let mut count = 0;
        windows.all(|key| {
            count += 1;
            self.entries.iter().any(|entry| entry.key == *key)
        }) && count == self.entries.len()
    }

    pub(super) fn retitle(&mut self, model: &WindowModel) {
        let mut changed = false;
        for entry in &mut self.entries {
            if let Some(title) = title(model, entry.key).filter(|title| *title != entry.title) {
                entry.title = title.to_owned();
                changed = true;
            }
        }
        if changed {
            let _ = self.repaint();
        }
    }

    fn can_scroll(&self, down: bool) -> bool {
        self.layout.overflow
            && if down {
                self.offset + self.layout.rows < self.entries.len()
            } else {
                self.offset > 0
            }
    }

    fn hit(&self, point: POINT) -> Option<Hit> {
        let point = POINT {
            x: point.x - self.layout.bounds.x,
            y: point.y - self.layout.bounds.y,
        };
        for down in [false, true] {
            if self.can_scroll(down) && contains(self.layout.scroll(down), point) {
                return Some(Hit::Scroll(down));
            }
        }
        self.entries[self.offset..][..self.layout.rows]
            .iter()
            .enumerate()
            .find_map(|(slot, entry)| self.layout.window_hit(slot, entry.key, point))
    }

    fn window_at(&self, point: POINT) -> Option<WindowKey> {
        match self.hit(point)? {
            Hit::Activate(window) | Hit::Close(window) => Some(window),
            Hit::Scroll(_) => None,
        }
    }

    fn cancel_press(&mut self) {
        if let Some((window, _)) = self.pressed.take() {
            // SAFETY: releases only this panel's own capture.
            unsafe {
                if GetCapture() == window {
                    let _ = ReleaseCapture();
                }
            }
        }
    }

    fn scroll(&mut self, steps: i32) {
        self.scroll_to(self.offset.saturating_add_signed(steps as isize));
    }

    pub(super) fn scroll_to(&mut self, offset: usize) {
        self.cancel_press();
        let offset = offset.min(self.entries.len() - self.layout.rows);
        if offset != self.offset {
            self.offset = offset;
            self.hovered = None;
            let _ = self.repaint();
        }
    }

    pub(super) fn message(&mut self, message: &MSG) -> bool {
        if !self.owns(message.hwnd) {
            return false;
        }
        if message.message == crate::native_window::GLASS_FRAME {
            // A new backdrop frame only repaints; `true` would tell the host to close the preview.
            let _ = self.repaint();
            return false;
        }
        let thumbnails = if self.layout.strip {
            self.layout.rows
        } else {
            0
        };
        for entry in self.entries.iter_mut().take(thumbnails) {
            if let Some(tile) = &mut entry.tile
                && message.hwnd == tile.close.hwnd()
            {
                if tile.close.message(message) {
                    dock::close(&[entry.key]);
                }
                return false;
            }
        }
        match message.message {
            WM_MOUSEMOVE => {
                if message.wParam.0 & 1 == 0 {
                    self.cancel_press();
                }
                track_leave(message.hwnd);
                let hovered = self.hit(message.pt);
                if hovered != self.hovered {
                    self.hovered = hovered;
                    let _ = self.repaint();
                }
            }
            WM_MOUSELEAVE => {
                self.middle = None;
                if !self.owns(pointed_window()) && self.hovered.take().is_some() {
                    let _ = self.repaint();
                }
            }
            WM_LBUTTONDOWN => {
                self.cancel_press();
                if let Some(hit) = self.hit(message.pt) {
                    // SAFETY: message HWND is one of this panel's live windows.
                    unsafe {
                        SetCapture(message.hwnd);
                    }
                    self.pressed = Some((message.hwnd, hit));
                }
            }
            WM_LBUTTONUP => {
                // SAFETY: scalar queries; an overlapping foreign window is not part of the panel.
                let (capture, over) = unsafe { (GetCapture(), WindowFromPoint(message.pt)) };
                let hit = self.owns(over).then(|| self.hit(message.pt)).flatten();
                let matched = self
                    .pressed
                    .is_some_and(|(window, action)| window == capture && Some(action) == hit);
                self.cancel_press();
                if matched {
                    match hit {
                        Some(Hit::Activate(key)) => {
                            self.failure = dock::action_failure(dock::Action::Activate(key));
                            return self.failure.is_none();
                        }
                        Some(Hit::Close(key)) => dock::close(&[key]),
                        Some(Hit::Scroll(down)) => self.scroll(if down { 1 } else { -1 }),
                        None => {}
                    }
                }
            }
            WM_MBUTTONDOWN => self.middle = self.window_at(message.pt),
            WM_MBUTTONUP => {
                let pressed = self.middle.take();
                if let Some(key) = pressed.filter(|_| pressed == self.window_at(message.pt)) {
                    dock::close(&[key]);
                }
            }
            WM_RBUTTONUP => {
                let Some(window) = self.window_at(message.pt) else {
                    return false;
                };
                let entry = self.entries.iter().find(|e| e.key == window);
                self.asked = entry.map(|entry| super::Asked {
                    window,
                    title: entry.title.clone(),
                    x: message.pt.x,
                });
                return self.asked.is_some();
            }
            WM_CANCELMODE | WM_CAPTURECHANGED => self.cancel_press(),
            WM_MOUSEWHEEL if self.layout.overflow => {
                self.wheel += (message.wParam.0 >> 16) as i16 as i32;
                let steps = self.wheel / 120;
                self.wheel %= 120;
                self.scroll(-steps);
            }
            _ => {}
        }
        false
    }

    fn repaint(&self) -> Result<()> {
        let layout = self.layout;
        let body = self.palette.body;
        let tile = self.palette.tile;
        let ink = color(self.palette.ink);
        let hover = hover(tile, self.palette.ink);
        let disabled = Rgba(
            self.palette.ink.0,
            self.palette.ink.1,
            self.palette.ink.2,
            0.36,
        );
        let size = 12.0 * layout.dpi as f32 / 96.0;
        self.window.present(layout.bounds, |dc, panel| {
            batch_gdi(dc, panel, |draw| {
                draw.surface(
                    panel,
                    layout.px(if layout.strip { 28 } else { 26 }),
                    layout.px(1),
                    &self.palette,
                    Some(&self.backdrop),
                );
                for (slot, entry) in self.entries[self.offset..][..layout.rows]
                    .iter()
                    .enumerate()
                {
                    let cell = layout.tile(slot);
                    let hovered = self.hovered == Some(Hit::Activate(entry.key));
                    // One window: the panel is the surface, so its tile shows only as the hover capsule.
                    if hovered || !(layout.strip && layout.rows == 1) {
                        draw.round_rgba(
                            rect(cell),
                            layout.px(18),
                            if hovered { hover } else { tile },
                        );
                    }
                    let (title, caption) = layout.text(cell, entry.elsewhere.then_some(self.hint));
                    if !layout.strip {
                        let close = layout.close(cell);
                        let active = self.hovered == Some(Hit::Close(entry.key));
                        let (fill, glyph) = if active {
                            (
                                Rgba(
                                    self.palette.ink.0,
                                    self.palette.ink.1,
                                    self.palette.ink.2,
                                    1.0,
                                ),
                                color(self.palette.on_ink),
                            )
                        } else {
                            (body, ink)
                        };
                        draw.round_rgba(rect(close), close.width / 2, fill);
                        draw.glyph(
                            rect(inset(close, (close.width - close.width * 20 / 32) / 2)),
                            Glyph::Close,
                            glyph,
                        );
                    }
                    if let Some(caption) = caption {
                        let ink = self.palette.ink;
                        let hint = Rgba(ink.0, ink.1, ink.2, 0.72);
                        draw.caption_rgba(
                            caption,
                            ELSEWHERE,
                            10.5 * layout.dpi as f32 / 96.0,
                            hint,
                        );
                    }
                    draw.title(title, &entry.title, size, ink);
                }
                if layout.overflow {
                    for down in [false, true] {
                        let control = layout.scroll(down);
                        let fill = if self.hovered == Some(Hit::Scroll(down)) {
                            hover
                        } else {
                            tile
                        };
                        let glyph = if self.can_scroll(down) {
                            Rgba(
                                self.palette.ink.0,
                                self.palette.ink.1,
                                self.palette.ink.2,
                                1.0,
                            )
                        } else {
                            disabled
                        };
                        draw.round_rgba(rect(control), control.width / 2, fill);
                        let label = inset(control, layout.px(10));
                        draw.title_rgba(rect(label), if down { "⌄" } else { "⌃" }, size, glyph);
                    }
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placement(dpi: u32) -> Placement {
        Placement {
            owner: HWND::default(),
            slot_x: -990,
            dpi,
            dock: Bounds {
                x: -990,
                y: 615,
                width: 360,
                height: 65,
            },
            work: Bounds {
                x: -1000,
                y: -120,
                width: 1000,
                height: 800,
            },
        }
    }

    fn centre(bounds: Bounds) -> POINT {
        POINT {
            x: bounds.x + bounds.width / 2,
            y: bounds.y + bounds.height / 2,
        }
    }

    #[test]
    fn hero_keeps_its_geometry_and_falls_back_to_a_capsule_when_short() {
        for dpi in [96, 144] {
            let at = placement(dpi);
            let hero = Layout::strip(at, 1).unwrap();
            let px = |dip| dock::px(dip, dpi);
            assert_eq!((hero.bounds.width, hero.bounds.height), (px(236), px(184)));
            let tile = hero.tile(0);
            assert_eq!(
                (tile.x, tile.y, tile.width, tile.height),
                (px(12), px(12), px(212), px(160))
            );
            let well = hero.well(tile);
            assert_eq!(
                (well.x, well.y, well.width, well.height),
                (tile.x + px(8), tile.y + px(36), px(196), px(116))
            );
            let image = within(well, (1920, 1080)).unwrap();
            assert_eq!(
                (image.width, image.height),
                if dpi == 96 { (196, 110) } else { (294, 165) }
            );
            let close = hero.close(tile);
            assert_eq!(
                (close.x + close.width, close.y),
                (tile.x + tile.width - px(4), tile.y + px(2))
            );
            assert_eq!(hero.bounds.y + hero.bounds.height, at.dock.y - px(8));
            let short = Placement {
                dock: Bounds {
                    y: at.work.y + px(100),
                    ..at.dock
                },
                ..at
            };
            assert!(Layout::strip(short, 1).is_none());
            let list = Layout::list(short, 1).unwrap();
            assert_eq!((list.bounds.width, list.bounds.height), (px(288), px(52)));
        }
    }

    #[test]
    fn the_other_screen_caption_ends_8_before_close_and_the_title_8_before_it() {
        for dpi in [96, 144] {
            let px = |dip| dock::px(dip, dpi);
            let list = Layout::list(placement(dpi), 4).unwrap();
            let row = list.tile(0);
            let close = list.close(row);
            // Without a window on another screen the title keeps its place.
            let plain = RECT {
                left: px(16),
                right: close.x - px(4),
                ..rect(row)
            };
            assert_eq!(list.text(row, None), (plain, None));
            let (title, caption) = list.text(row, Some(px(60)));
            let caption = caption.unwrap();
            assert_eq!(caption.right, close.x - px(8));
            assert_eq!(caption.right - caption.left, px(60));
            assert_eq!((title.left, title.right), (px(16), caption.left - px(8)));
            assert_eq!((caption.top, caption.bottom), (title.top, title.bottom));
            for count in [1, 3] {
                let mut wide = placement(dpi);
                wide.work.width = 1100;
                let strip = Layout::strip(wide, count).unwrap();
                let tile = strip.tile(0);
                let (title, caption) = strip.text(tile, Some(px(60)));
                let caption = caption.unwrap();
                assert_eq!(caption.right, strip.close(tile).x - px(8));
                assert_eq!(
                    (title.left, title.right),
                    (tile.x + px(12), caption.left - px(8))
                );
                assert_eq!((title.top, caption.top), (tile.y + px(8), tile.y + px(8)));
                assert!(title.bottom <= strip.well(tile).y);
            }
        }
    }

    #[test]
    fn hover_uses_each_themes_tile_rgb_and_alpha() {
        use crate::theme::Theme;
        let expected = [
            (Theme::Classic, Rgba(82, 82, 87, 1.0)),
            (Theme::Light, Rgba(177, 180, 187, 1.0)),
            (Theme::Midnight, Rgba(70, 81, 119, 1.0)),
            (Theme::Ember, Rgba(95, 74, 60, 1.0)),
            (Theme::Moss, Rgba(57, 94, 87, 1.0)),
            (Theme::Frosted, Rgba(255, 255, 255, 0.24)),
            (Theme::Liquid, Rgba(255, 255, 255, 0.24)),
        ];
        for (theme, expected) in expected {
            let palette = theme.palette();
            let actual = hover(palette.tile, palette.ink);
            assert_eq!(
                (actual.0, actual.1, actual.2),
                (expected.0, expected.1, expected.2)
            );
            assert!((actual.3 - expected.3).abs() < 0.00001);
        }
    }

    #[test]
    fn strip_keeps_each_preview_and_close_on_the_origin_monitor() {
        let mut at = placement(144);
        at.work.width = 1100;
        let layout = Layout::strip(at, 3).unwrap();
        assert_eq!(layout.bounds.x, at.work.x);
        assert_eq!(layout.bounds.width, 1014);
        assert_eq!(layout.bounds.y + layout.bounds.height, at.dock.y - 12);
        for slot in 0..3 {
            let key = WindowKey {
                handle: slot + 1,
                process: 3,
            };
            let tile = layout.tile(slot);
            assert_eq!(
                layout.window_hit(slot, key, centre(tile)),
                Some(Hit::Activate(key))
            );
            assert_eq!(
                layout.window_hit(slot, key, centre(layout.close(tile))),
                Some(Hit::Close(key))
            );
            assert_eq!(layout.window_hit((slot + 1) % 3, key, centre(tile)), None);
        }
    }

    #[test]
    fn one_row_overflow_fits_below_with_independent_scroll_controls() {
        let mut at = placement(96);
        at.work.width = 180;
        at.work.height = 140;
        at.dock.y = -105;
        at.dock.height = 60;
        assert!(Layout::strip(at, 2).is_none());
        let list = Layout::list(at, 12).unwrap();
        assert_eq!(list.rows, 1);
        assert!(list.overflow);
        assert_eq!(list.bounds.y, -37);
        let down = list.scroll(true);
        let up = list.scroll(false);
        assert_eq!(up.y, down.y);
        assert_eq!(up.x + up.width, down.x);
        let key = WindowKey {
            handle: 12,
            process: 2,
        };
        assert_eq!(
            list.window_hit(0, key, centre(list.close(list.tile(0)))),
            Some(Hit::Close(key))
        );
        assert_eq!(list.window_hit(0, key, centre(up)), None);
        assert_eq!(list.window_hit(0, key, centre(down)), None);
    }

    #[test]
    fn thumbnails_never_upscale_and_extreme_sources_keep_a_visible_pixel() {
        let well = Bounds {
            x: 8,
            y: 8,
            width: 160,
            height: 90,
        };
        assert_eq!(within(well, (4, 8)).unwrap().width, 4);
        assert_eq!(within(well, (1920, 1080)).unwrap(), well);
        assert_eq!(within(well, (2560, 2)).unwrap().height, 1);
        assert!(within(well, (0, 8)).is_none());
    }
}
