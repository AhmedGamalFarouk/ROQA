//! Painting for the Settings window: the fixed frame (rail strip, brand, heading, footer strip, scroll bar) on the
//! dialog, and the page (group headings, panels, field boxes) on the content window, in the content's own
//! coordinates, so scrolling never repaints either of them for position.

use super::*;

/// An off switch's track on Light, under its white thumb: the plain tile there is too pale.
const LIGHT_OFF: u32 = 0x868d98;

impl Pal {
    /// High contrast: only the system's own colours, `colour` being the reader of one.
    pub(super) fn system(colour: impl Fn(SYS_COLOR_INDEX) -> u32) -> Self {
        let (window, text) = (colour(COLOR_WINDOW), colour(COLOR_WINDOWTEXT));
        let (select, gray) = (colour(COLOR_HIGHLIGHT), colour(COLOR_GRAYTEXT));
        Self {
            side: window,
            content: window,
            card: window,
            line: text,
            field: text,
            well: window,
            search: window,
            sel: select,
            text,
            dim: gray,
            disabled: gray,
            accent: select,
            off: gray,
            thumb: window,
            on_accent: colour(COLOR_HIGHLIGHTTEXT),
            seltext: colour(COLOR_HIGHLIGHTTEXT),
            button: (colour(COLOR_BTNFACE), colour(COLOR_BTNTEXT)),
            dark: false,
            contrast: true,
        }
    }

    /// A button's fill, text and outline: in high contrast the system's own pairs, where `lit` is a hovered, pressed,
    /// primary or chosen one; else `theme` (its fill and text), with no outline.
    pub(super) fn face(&self, live: bool, lit: bool, theme: (u32, u32)) -> (u32, u32, u32) {
        match (self.contrast, live, lit) {
            (false, ..) => (theme.0, theme.1, theme.0),
            (_, false, _) => (self.card, self.disabled, self.disabled),
            (_, _, true) => (self.sel, self.seltext, self.sel),
            _ => (self.button.0, self.button.1, self.button.1),
        }
    }

    /// The selected rail row's icon: the accent, or the text colour when a Windows accent would sink into the row.
    pub(super) fn rail_icon(&self) -> u32 {
        let unpack = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
        if crate::theme::contrast(unpack(self.accent), unpack(self.sel)) >= 3.0 {
            self.accent
        } else {
            self.text
        }
    }

    /// A switch's track and thumb.
    pub(super) fn switch(&self, on: bool, live: bool) -> (u32, u32) {
        let light = !self.dark && !self.contrast;
        let track = match (live, on) {
            (true, true) => self.accent,
            (true, false) if light => LIGHT_OFF,
            _ => self.off,
        };
        let thumb = if !live && !self.contrast {
            // Light's off track is mid grey: a pale thumb shows on it.
            if light { self.card } else { self.disabled }
        } else if on && !self.contrast {
            self.on_accent
        } else {
            self.thumb
        };
        (track, thumb)
    }

    /// The Glance fills for every Settings page. Keep the live accent and
    /// Windows high contrast, and leave other themes' materials alone.
    pub(super) fn general(mut self, settings: &Settings) -> Self {
        if self.contrast {
            return self;
        }
        let (body, side, group, selected, text, dim, off) = match settings.theme {
            Theme::Classic => (
                0x000000, 0x111113, 0x171719, 0x29292d, 0xffffff, 0xb5b5bd, 0x484850,
            ),
            Theme::Light => (
                0xeceef2, 0xe1e5eb, 0xdde1e7, 0xcfd4dc, 0x14161a, 0x50545c, LIGHT_OFF,
            ),
            _ => return self,
        };
        self.content = body;
        self.side = side;
        self.card = group;
        self.line = group;
        self.sel = selected;
        // Search sits on the body; edits sit in groups, so they take the step above.
        self.search = group;
        self.well = selected;
        self.text = text;
        self.dim = dim;
        self.off = off;
        if !settings.match_accent {
            self.on_accent = if self.dark { group } else { 0xffffff };
        }
        if settings.text_contrast {
            let unpack = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
            let fills = [body, side, group, selected].map(unpack);
            let (r, g, b) = crate::theme::readable_text(unpack(dim), 1.0, &fills);
            self.dim = u32::from_be_bytes([0, r, g, b]);
        }
        self.seltext = text;
        self
    }
}

/// The clip box of `dc` limited to `client`, or all of `client` when the box is unusable.
fn dirty_in(dc: HDC, client: RECT) -> RECT {
    let mut dirty = RECT::default();
    // SAFETY: the DC Windows gave this message.
    let kind = unsafe { GetClipBox(dc, &mut dirty) };
    if kind == GDI_REGION_TYPE(GDI_ERROR)
        || kind == NULLREGION
        || dirty.right <= dirty.left
        || dirty.bottom <= dirty.top
    {
        return client;
    }
    RECT {
        left: dirty.left.max(client.left),
        top: dirty.top.max(client.top),
        right: dirty.right.min(client.right),
        bottom: dirty.bottom.min(client.bottom),
    }
}

fn touches(r: RECT, dirty: RECT) -> bool {
    r.right > dirty.left && r.left < dirty.right && r.bottom > dirty.top && r.top < dirty.bottom
}

/// The dialog's own parts: the page behind the viewport, the rail strip with the brand, the heading and its
/// caption, the footer strip and the scroll bar.
pub(super) fn paint(dc: HDC, window: HWND, p: &Paint) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let mut client = RECT::default();
    // SAFETY: our own live window and the DC Windows gave this message.
    unsafe {
        let _ = GetClientRect(window, &mut client);
        let dirty = dirty_in(dc, client);
        fill(dc, dirty, p.pal.content);
        let f = &p.frame;
        // The rail strip is the full height; the footer strip runs from its edge to the window's.
        if !f.compact && dirty.left < f.rail.right {
            fill(
                dc,
                RECT {
                    right: f.rail.right.min(dirty.right),
                    ..dirty
                },
                p.pal.side,
            );
        }
        if touches(f.foot, dirty) {
            fill(dc, f.foot, p.pal.side);
        }
        SetBkMode(dc, TRANSPARENT);
        if !f.compact
            && touches(
                RECT {
                    top: 0,
                    bottom: f.rail.top,
                    ..f.rail
                },
                dirty,
            )
        {
            // The name, in the rail's top.
            let at = RECT {
                left: px(24),
                top: px(21),
                right: f.rail.right,
                bottom: f.rail.top,
            };
            batch_gdi(dc, dirty, |b| {
                b.wordmark(
                    at,
                    (17.0 * p.scale) as f32,
                    swap(p.pal.text),
                    swap(p.pal.accent),
                );
            });
        }
        if touches(f.title, dirty) && !f.compact {
            SelectObject(dc, p.title_font.into());
            write(dc, p.title, f.title, p.pal.text, DT_LEFT | DT_NOPREFIX);
        }
        if touches(f.caption, dirty) {
            SelectObject(dc, p.font.into());
            write(dc, p.caption, f.caption, p.pal.dim, DT_LEFT | DT_NOPREFIX);
        }
        if touches(f.search, dirty) {
            let focused = GetDlgItem(Some(window), search::EDIT as i32).is_ok_and(focus_ring);
            batch_gdi(dc, dirty, |batch| {
                boxed_in(batch, f.search, px(17), p.pal.search, focused, p);
                let left = f.search.left + px(12);
                let top = f.search.top + px(7);
                batch.glyph(
                    RECT {
                        left,
                        top,
                        right: left + px(20),
                        bottom: top + px(20),
                    },
                    Glyph::Search,
                    swap(p.pal.dim),
                );
            });
        }
        if p.bar.scrolls() && touches(p.bar.track, dirty) {
            batch_gdi(dc, dirty, |b| {
                if !p.pal.contrast {
                    scroll::draw_bar(b, &p.bar, p.pal.content, p.pal.sel);
                } else {
                    scroll::draw_bar(b, &p.bar, p.pal.card, p.pal.off);
                }
            });
        }
    }
}

/// The page, in content coordinates: group headings, panels and the boxes round edits. Only what the dirty
/// strip touches is drawn (a scroll uncovers a strip, not the page).
pub(super) fn page(dc: HDC, window: HWND, p: &Paint) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let mut client = RECT::default();
    // SAFETY: our own live window and the DC Windows gave this message.
    unsafe {
        let _ = GetClientRect(window, &mut client);
        let dirty = dirty_in(dc, client);
        fill(dc, dirty, p.pal.content);
        SetBkMode(dc, TRANSPARENT);
        if let Some(results) = p
            .results
            .as_ref()
            .filter(|results| results.window == window)
        {
            results.paint(dc, client.right, dirty, p);
            return;
        }
        SelectObject(dc, p.bold.into());
        for (rect, text) in &p.geometry.labels {
            if touches(*rect, dirty) {
                write(dc, text, *rect, p.pal.text, DT_LEFT | DT_NOPREFIX);
            }
        }
        if let Some(hint) = p.geometry.display_hint.filter(|rect| touches(*rect, dirty)) {
            SelectObject(dc, p.font.into());
            write(dc, displays::HINT, hint, p.pal.dim, DT_LEFT | DT_NOPREFIX);
        }
        let line = if p.pal.dark { p.pal.card } else { p.pal.line };
        let radius = px(18);
        batch_gdi(dc, dirty, |b| {
            for rect in &p.geometry.cards {
                if touches(*rect, dirty) {
                    b.round(*rect, radius, swap(p.pal.card), swap(line));
                }
            }
            for field in &p.geometry.fields {
                if touches(*field, dirty) {
                    b.round(
                        *field,
                        (field.bottom - field.top) / 2,
                        swap(p.pal.well),
                        swap(p.pal.field),
                    );
                }
            }
        });
        SelectObject(dc, p.bold.into());
        for (rect, text) in &p.geometry.inner_labels {
            if touches(*rect, dirty) {
                write(
                    dc,
                    text,
                    *rect,
                    p.pal.text,
                    DT_LEFT | DT_NOPREFIX | DT_WORDBREAK,
                );
            }
        }
        for pick in p.geometry.picks.iter().filter(|x| touches(x.rect, dirty)) {
            pictures::paint(dc, dirty, pick, p, p.theme);
        }
        if let Some(month) = p.geometry.month.as_ref().filter(|m| touches(m.rect, dirty)) {
            prayers::paint_month(dc, dirty, month, p);
        }
        if let Some((line, today, goal)) = p.geometry.water
            && touches(line, dirty)
        {
            let px = |v: i32| (f64::from(v) * p.scale).round() as i32;
            let palette = p.theme.palette();
            let pitch = ((line.right - line.left) / i32::from(goal)).min(px(24));
            let side = (pitch - px(4)).min(px(18));
            batch_gdi(dc, dirty, |b| {
                for glass in 0..goal {
                    let left = line.left + pitch * i32::from(glass);
                    let drop = RECT {
                        left,
                        top: line.top,
                        right: left + side,
                        bottom: line.top + side,
                    };
                    let rest = (glass >= today).then_some(swap(p.pal.field));
                    b.water_dot(drop, &palette, rest);
                }
            });
        }
        for cell in p.geometry.pins.iter().filter(|x| touches(x.rect, dirty)) {
            pins::paint(dc, dirty, cell, p);
        }
        if let Some(at) = p.geometry.brand.filter(|at| touches(*at, dirty)) {
            batch_gdi(dc, dirty, |b| {
                b.wordmark(
                    at,
                    (32.0 * p.scale) as f32,
                    swap(p.pal.text),
                    swap(p.pal.accent),
                );
            });
        }
        if let Some((line, config)) = p.geometry.rounds.filter(|(line, _)| touches(*line, dirty)) {
            // To scale: each part is as wide as its minutes, with 6 between them.
            let parts: Vec<_> = crate::pomo::session(config).collect();
            let minutes: i32 = parts.iter().map(|&(m, _)| i32::from(m)).sum();
            let gap = px(6);
            let room = line.right - line.left - gap * (parts.len() as i32 - 1);
            batch_gdi(dc, dirty, |b| {
                let mut done = 0;
                for (index, &(length, rest)) in parts.iter().enumerate() {
                    let left = line.left + gap * index as i32 + room * done / minutes.max(1);
                    done += i32::from(length);
                    let right = line.left + gap * index as i32 + room * done / minutes.max(1);
                    let (ink, high) = if rest {
                        (p.pal.dim, px(5))
                    } else {
                        (p.pal.text, px(8))
                    };
                    let top = (line.top + line.bottom - high) / 2;
                    let part = RECT {
                        left,
                        top,
                        right: right.max(left + px(2)),
                        bottom: top + high,
                    };
                    b.round(part, high / 2, swap(ink), swap(ink));
                }
            });
        }
        if let Some((mut rect, note)) = p.geometry.display_note {
            let icon = RECT {
                left: rect.left - px(28),
                right: rect.left - px(10),
                top: rect.top + px(2),
                bottom: rect.top + px(20),
            };
            if touches(icon, dirty) {
                batch_gdi(dc, dirty, |b| b.glyph(icon, Glyph::Info, swap(p.pal.dim)));
            }
            if touches(rect, dirty) {
                SelectObject(dc, p.font.into());
                let mut words: Vec<_> = note.encode_utf16().collect();
                SetTextColor(dc, rgb(p.pal.text));
                DrawTextW(
                    dc,
                    &mut words,
                    &mut rect,
                    DT_LEFT | DT_NOPREFIX | DT_WORDBREAK,
                );
            }
        }
        if let Some(empty) = p
            .geometry
            .display_empty
            .filter(|rect| touches(*rect, dirty))
        {
            SelectObject(dc, p.font.into());
            write(
                dc,
                "No displays found.",
                empty,
                p.pal.dim,
                DT_LEFT | DT_NOPREFIX,
            );
        }
    }
}
