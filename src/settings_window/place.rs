//! Laying out one page: the group headings, the filled panels and each row's controls, in the page's own
//! coordinates (its content window's). Run when a page is shown or the size, font or text changes, never to scroll.

use super::*;

/// What the page paints for itself: group headings, panels and the boxes round edits (content coordinates).
#[derive(Default)]
pub(super) struct Geometry {
    pub labels: Vec<(RECT, &'static str)>,
    pub inner_labels: Vec<(RECT, &'static str)>,
    pub cards: Vec<RECT>,
    pub fields: Vec<RECT>,
    pub displays: Vec<displays::Face>,
    /// The dim line under a card's name.
    pub hint: Option<(RECT, &'static str)>,
    pub display_empty: Option<RECT>,
    pub display_note: Option<(RECT, &'static str)>,
    /// Where the focus session's line goes, and the numbers it is drawn from.
    pub rounds: Option<(RECT, crate::pomo::Config)>,
    /// Where the About page draws ROQA's name.
    pub brand: Option<RECT>,
    /// The choices drawn as pictures.
    pub picks: Vec<pictures::Pick>,
    /// This month's prayers as dots.
    pub month: Option<prayers::Month>,
    /// The dock's pins as pictures.
    pub pins: Vec<pins::PinCell>,
}

/// DIPs: a closed drop-down's height, the edit boxes' and the buttons', and a list row's.
const BOX: i32 = 32;
const LIST_ROW: i32 = 36;

/// How wide a row's value control is, in DIPs: numbers 80, the timer 128, the usual pickers 216, long pickers
/// and path fields 260.
fn control_width(kind: Kind) -> i32 {
    match kind {
        Kind::Combo(w) if w >= 230 => 260,
        Kind::Combo(_) => 216,
        Kind::Edit(w) if w <= 70 => 80,
        Kind::Edit(w) if w <= 120 => 128,
        Kind::Edit(_) => 260,
        _ => 0,
    }
}

/// Sizes a drop-down: its closed box exactly `box_px` high (the control adds its own borders to the field's
/// height, so the first try is corrected by what it came to), list rows `LIST_ROW` high, and at most eight rows
/// shown before the list scrolls (the default is thirty).
pub(super) fn size_combo(h: HWND, box_px: i32, row_px: i32) {
    // SAFETY: messages and a rectangle query on our own live combo box.
    unsafe {
        let set = |which: usize, height: i32| {
            SendMessageW(
                h,
                CB_SETITEMHEIGHT,
                Some(WPARAM(which)),
                Some(LPARAM(height as isize)),
            )
        };
        SendMessageW(h, CB_SETMINVISIBLE, Some(WPARAM(8)), None);
        set(0, row_px);
        set(usize::MAX, box_px - 6);
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_ok() && r.bottom - r.top != box_px {
            set(usize::MAX, box_px - 6 + box_px - (r.bottom - r.top));
        }
    }
}

fn heading_height(dc: HDC, title: &str, width: i32, scale: f64) -> i32 {
    let font = PAINT.with(|paint| paint.borrow().as_ref().map(|p| (p.bold, p.scale)));
    let ratio = font.map_or(1.0, |(_, old)| old / scale);
    let mut r = RECT {
        right: (f64::from(width) * ratio).round().max(1.0) as i32,
        ..Default::default()
    };
    let mut words: Vec<_> = title.encode_utf16().collect();
    // SAFETY: borrow the frame-owned font only for measuring, then restore the caller's selection.
    unsafe {
        let previous = font.map(|(font, _)| SelectObject(dc, font.into()));
        DrawTextW(dc, &mut words, &mut r, DT_CALCRECT | DT_WORDBREAK);
        if let Some(previous) = previous {
            SelectObject(dc, previous);
        }
    }
    (f64::from(r.bottom) / ratio).ceil() as i32
}

impl SettingsWindow {
    /// Moves page `page`'s controls to their places in a content window `width` pixels wide and returns what
    /// the page paints and its height. Captions are measured with `font` on a DC of the window, so a wrapped
    /// caption gets its lines.
    pub(super) fn place(
        &self,
        page: usize,
        scale: f64,
        width: i32,
        font: HFONT,
    ) -> Result<(Geometry, i32)> {
        // SAFETY: a common DC of our own live window, given the live font and released before returning.
        let dc = unsafe {
            let dc = GetDC(Some(self.window));
            SelectObject(dc, font.into());
            dc
        };
        let placed = self.place_at(page, scale, width, dc);
        // SAFETY: the DC taken above.
        unsafe { ReleaseDC(Some(self.window), dc) };
        placed
    }

    fn place_at(&self, page: usize, scale: f64, width: i32, dc: HDC) -> Result<(Geometry, i32)> {
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        let mut geometry = Geometry::default();
        let mut y = px(6);
        for (index, card) in PAGES[page].cards.iter().enumerate() {
            geometry.labels.push((
                RECT {
                    left: 0,
                    top: y,
                    right: width,
                    bottom: y + px(20),
                },
                card.label,
            ));
            y += px(30);
            let displays = page == 0 && index == DISPLAYS_CARD;
            let first = card.rows.first().map(|row| row.id);
            let hint = displays
                .then_some(displays::HINT)
                .or((first == Some(HOTKEY)).then_some(shortcuts::HINT));
            if let Some(hint) = hint {
                let line = RECT {
                    left: 0,
                    top: y - px(4),
                    right: width,
                    bottom: y + px(16),
                };
                geometry.hint = Some((line, hint));
                y += px(27);
            }
            if displays {
                let top = y;
                y = self.place_displays(width, y, scale, dc, &mut geometry)?;
                geometry.cards.push(RECT {
                    left: 0,
                    top,
                    right: width,
                    bottom: y,
                });
                y += px(24);
                continue;
            }
            let top = y;
            let rows = self
                .items
                .iter()
                .filter(|i| usize::from(i.page) == page && usize::from(i.card) == index);
            for item in rows {
                if !self.extras.visible(item.id) {
                    item.row.set((0, 0));
                    continue;
                }
                if matches!(
                    item.id,
                    BACKUP_KEEP | BACKUP_APPLY | BACKUP_REFRESH | RESET_YES | REMOVE_YES | LATER
                ) {
                    continue; // These share the preceding navigation/action row.
                }
                if matches!(item.id, KEYS..=KEYS_END | GO_SOUND | GO_PAUSE) {
                    continue; // They stand on their switch's row, which comes next.
                }
                // Import's caption, what it would change, is read before the Cancel | Import line.
                let caption = self
                    .items
                    .iter()
                    .find(|i| i.id == BACKUP_APPLY)
                    .map(|i| (i.label, text(i.label, 128)))
                    .filter(|(_, words)| !words.is_empty());
                if item.id == BACKUP_CANCEL
                    && let Some((label, words)) = caption
                {
                    let (a, b) = (px(18), width - px(18));
                    // Never an empty buffer: DrawTextW would read through its dangling pointer.
                    let mut words: Vec<u16> = words.encode_utf16().collect();
                    let mut r = RECT {
                        right: b - a,
                        ..Default::default()
                    };
                    // SAFETY: measures a local buffer on the caller's live DC, then moves our own static.
                    unsafe {
                        DrawTextW(dc, &mut words, &mut r, DT_CALCRECT | DT_WORDBREAK);
                        SetWindowPos(
                            label,
                            None,
                            a,
                            y + px(10),
                            b - a,
                            r.bottom,
                            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                        )?;
                    }
                    y += r.bottom + px(10);
                }
                if matches!(item.id, BACKUP_CANCEL | BACKUP_UNDO) {
                    let ids: &[usize] = match item.id {
                        BACKUP_CANCEL => &[BACKUP_CANCEL, BACKUP_REFRESH, BACKUP_APPLY],
                        _ => &[BACKUP_UNDO, BACKUP_KEEP],
                    };
                    y += self.place_actions(ids, y, width, scale, dc)?;
                    continue;
                }
                if item.id == BACKUP_TEXT && (self.extras.backup.preview || self.extras.backup.undo)
                {
                    let title = if self.extras.backup.preview {
                        "Review backup"
                    } else {
                        "Backup imported"
                    };
                    let title_width = width - px(36);
                    let heading_height = heading_height(dc, title, title_width, scale).max(px(22));
                    let heading = RECT {
                        left: px(18),
                        top: y + px(8),
                        right: px(18) + title_width,
                        bottom: y + px(8) + heading_height,
                    };
                    geometry.inner_labels.push((heading, title));
                    y += heading_height + px(10);
                }
                if item.id == PNAME {
                    geometry.brand = Some(RECT {
                        left: px(18),
                        top: y + px(14),
                        right: width - px(18),
                        bottom: y + px(84),
                    });
                    y += px(84);
                    // Nothing to read in this row: its empty static must not paint over the name.
                    // SAFETY: our own static, sized away without activating anything.
                    unsafe {
                        SetWindowPos(item.label, None, 0, 0, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE)?;
                    }
                    item.row.set((0, 0));
                    continue;
                }
                if let Some(strip) = strips::of(item.id) {
                    // The first of them lays the whole strip out, in its own order.
                    if matches!(item.id, TAB | WIDGET_FIRST) {
                        let before = self.items.iter().position(|i| i.id == item.id);
                        let previous = before
                            .and_then(|at| self.items[..at].last())
                            .filter(|i| usize::from(i.page) == page)
                            .map_or(HWND_TOP, |i| i.h);
                        let sides = (px(18), width - px(18));
                        y += self.place_strip(strip, (sides, y + px(8), scale), previous)? + px(12);
                    }
                    continue;
                }
                if prayers::shift_of(item.id).is_some() {
                    // The first of them lays all five out.
                    if item.id == PSHIFT {
                        let sides = (px(18), width - px(18));
                        y += self.place_shifts(sides, y + px(8), scale, &mut geometry)? + px(8);
                    }
                    continue;
                }
                if item.id == PTRACK {
                    let sides = (px(18), width - px(18));
                    let days = &self.extras.log.month;
                    geometry.month = prayers::month(days, sides, y + px(14), scale);
                    if let Some(month) = &geometry.month {
                        y = month.rect.bottom + px(8);
                    }
                }
                if is_dock_button(item.id) {
                    // Two across, in their order; the first lays them all out.
                    if item.id == DBTN {
                        let (first, half) = (y, (width - px(36) - px(24)) / 2);
                        let all = self.items.iter().filter(|i| is_dock_button(i.id));
                        for (at, button) in all.enumerate() {
                            let x = px(18) + (at as i32 % 2) * (half + px(24));
                            let top = first + at as i32 / 2 * px(44);
                            // SAFETY: our own live child controls; their order stays the order Tab visits them.
                            unsafe {
                                SetWindowPos(
                                    button.h,
                                    None,
                                    x,
                                    top,
                                    half,
                                    px(44),
                                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                                )?;
                            }
                            y = top + px(44);
                            button.row.set((top, y));
                        }
                    }
                    continue;
                }
                if item.id == PIN {
                    let chosen = chosen_row(item.h);
                    let sides = (px(18), width - px(18));
                    let pinned = self.pinned.borrow();
                    geometry.pins = pins::place(&pinned, chosen, sides, y + px(10), scale);
                    if let Some(last) = geometry.pins.last() {
                        y = last.rect.bottom + px(6);
                    }
                }
                if let Some((height, _)) = pictures::room(item.id) {
                    let sides = (px(18), width - px(18));
                    // SAFETY: a scalar query of our own child.
                    let live = unsafe { IsWindowEnabled(item.h) }.as_bool();
                    let look = (&self.current, live);
                    geometry
                        .picks
                        .extend(pictures::place(item.id, sides, y, scale, look));
                    y += px(height);
                }
                if item.id == PLINE {
                    let config = self.current.pomo_cfg;
                    set_text(item.label, &crate::pomo::session_summary(config))?;
                    let line = RECT {
                        left: px(18),
                        top: y + px(18),
                        right: width - px(18),
                        bottom: y + px(32),
                    };
                    geometry.rounds = Some((line, config));
                    y += px(28);
                }
                let (height, field) = self.row(item, scale, (px(18), width - px(18)), y, dc)?;
                item.row.set((y, y + height));
                // The button that stands on this row with it.
                let beside = match item.id {
                    RESET_KEEP => RESET_YES,
                    REMOVE_KEEP => REMOVE_YES,
                    EARLIER => LATER,
                    SOUND => GO_SOUND,
                    PPAUSE => GO_PAUSE,
                    HOTKEY..=227 => KEYS + (item.id - HOTKEY),
                    _ => 0,
                };
                if let Some(button) = self.items.iter().find(|i| i.id == beside) {
                    button.row.set((y, y + height));
                }
                geometry.fields.extend(field);
                y += height;
            }
            // A switch fills its row, so the outline that high contrast draws stands just outside the rows.
            geometry.cards.push(RECT {
                left: 0,
                top: top - px(1),
                right: width,
                bottom: y + px(1),
            });
            y += px(22);
        }
        Ok((geometry, y - px(10)))
    }

    fn place_actions(&self, ids: &[usize], y: i32, width: i32, scale: f64, dc: HDC) -> Result<i32> {
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        let (a, b, gap) = (px(18), width - px(18), px(6));
        let actions: Vec<_> = ids
            .iter()
            .filter(|&&id| self.extras.visible(id))
            .filter_map(|id| self.items.iter().find(|i| i.id == *id))
            .map(|item| {
                let mut words: Vec<_> = text(item.h, 256).encode_utf16().collect();
                let mut r = RECT::default();
                // SAFETY: local text/rectangle measured on the caller's live DC.
                unsafe {
                    DrawTextW(dc, &mut words, &mut r, DT_CALCRECT | DT_SINGLELINE);
                }
                (item, (r.right + px(32)).max(px(112)).min(b - a))
            })
            .collect();
        let total = actions.iter().map(|(_, w)| w).sum::<i32>()
            + gap * actions.len().saturating_sub(1) as i32;
        let stacked = width < px(320) || total > b - a;
        let mut x = b - total;
        for (i, (item, w)) in actions.iter().enumerate() {
            let top = y
                + px(6)
                + if stacked {
                    i as i32 * (px(BOX) + gap)
                } else {
                    0
                };
            let left = if stacked { a } else { x };
            // SAFETY: owned live pushbutton, no activation or z-order change.
            unsafe {
                SetWindowPos(
                    item.h,
                    None,
                    left,
                    top,
                    if stacked { b - a } else { *w },
                    px(BOX),
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                )?;
            }
            item.row.set((top, top + px(BOX)));
            x += *w + gap;
        }
        Ok(if stacked {
            actions.len() as i32 * (px(BOX) + gap) + px(6)
        } else {
            px(44)
        })
    }

    /// Places one row from `y` and returns its height: a label or caption that wraps makes the row taller.
    fn row(
        &self,
        item: &Item,
        scale: f64,
        (a, b): (i32, i32),
        y: i32,
        dc: HDC,
    ) -> Result<(i32, Option<RECT>)> {
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        // The wrapped height of a static's text at width `w` (0 when there is none).
        let lines = |h: HWND, w: i32| {
            if h.0.is_null() {
                return 0;
            }
            // Backup details may exceed the source size because they include before and proposed values, and the removal
            // results name whole paths; all other rows retain their small bound.
            let limit = if matches!(item.id, BACKUP_TEXT | REMOVE_TEXT) {
                // SAFETY: our live static, length only.
                unsafe { GetWindowTextLengthW(h) }.max(0) as usize
            } else {
                512
            };
            let mut words: Vec<u16> = text(h, limit).encode_utf16().collect();
            if words.is_empty() {
                return 0; // DrawTextW would read through the empty buffer's dangling pointer.
            }
            let mut r = RECT {
                right: w.max(1),
                ..Default::default()
            };
            // SAFETY: measures a local buffer on the caller's live DC.
            unsafe { DrawTextW(dc, &mut words, &mut r, DT_CALCRECT | DT_WORDBREAK) };
            r.bottom
        };
        // How wide a button's words are on one line.
        let words = |h: HWND| {
            let mut words: Vec<u16> = text(h, 256).encode_utf16().collect();
            let mut r = RECT::default();
            // SAFETY: measures a local buffer on the caller's live DC.
            unsafe { DrawTextW(dc, &mut words, &mut r, DT_CALCRECT | DT_SINGLELINE) };
            r.right
        };
        let put = |h: HWND, x: i32, y: i32, w: i32, ht: i32| -> Result<()> {
            if h.0.is_null() {
                return Ok(());
            }
            // SAFETY: our own live child. NOCOPYBITS: a moved control repaints itself.
            unsafe {
                SetWindowPos(
                    h,
                    None,
                    x,
                    y,
                    w.max(1),
                    ht,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                )?;
            }
            Ok(())
        };
        match item.kind {
            Kind::Check => {
                // A shortcut's keys stand between its words and its switch, a greyed switch's link in its place.
                let keys = self.keys_width(item.id, scale, dc);
                let link = beside_switch(item.id)
                    .map(|(link, _)| link)
                    .filter(|&link| self.extras.visible(link));
                let link_width = link.map_or(0, |link| words(self.h(link)) + px(26));
                let w = b - a - px(8) - (px(50) + keys).max(link_width);
                let cap = lines(item.cap, w);
                let top = if cap > 0 { px(6) } else { 0 };
                let height = if cap > 0 {
                    (px(32) + cap).max(px(56))
                } else if matches!(item.id, DOCK | NOTCH) {
                    px(46)
                } else {
                    px(44)
                };
                put(item.h, a, y + top, b - a, height - top)?;
                put(item.cap, a, y + px(30), w, cap)?;
                if keys > 0 {
                    let keys_item = KEYS + (item.id - HOTKEY);
                    let middle = y + (height - px(BOX)) / 2;
                    put(self.h(keys_item), b - px(50) - keys, middle, keys, px(BOX))?;
                }
                if let Some(link) = link {
                    let middle = y + (height - px(BOX)) / 2;
                    let wide = link_width + px(10);
                    put(self.h(link), b - link_width, middle, wide, px(BOX))?;
                }
                if !item.cap.0.is_null() {
                    // The switch spans the caption's line; above it the caption shows (it was hidden under it).
                    // SAFETY: our own live child; only its place in the stacking order changes.
                    let _ = unsafe {
                        SetWindowPos(
                            item.cap,
                            Some(HWND_TOP),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        )
                    };
                }
                Ok((height, None))
            }
            Kind::Combo(_) | Kind::Edit(_) => {
                let w = px(control_width(item.kind)).min(b - a);
                let side = b - a - w - px(8);
                // Under 160 DIPs left for the label, the value goes under it instead of beside it.
                let stacked = side < px(160);
                let wide = if stacked { b - a } else { side };
                let (l, c) = (lines(item.label, wide).max(px(20)), lines(item.cap, wide));
                let height = match (stacked, c > 0) {
                    (true, _) => px(8) + l + c + px(6) + px(BOX) + px(8),
                    (false, true) => (px(12) + l + c).max(px(56)),
                    (false, false) => (l + px(24)).max(px(44)),
                };
                let boxed = if stacked {
                    let top = y + height - px(8) - px(BOX);
                    RECT {
                        left: a,
                        top,
                        right: a + w,
                        bottom: top + px(BOX),
                    }
                } else {
                    let top = y + (height - px(BOX)) / 2;
                    RECT {
                        left: b - w,
                        top,
                        right: b,
                        bottom: top + px(BOX),
                    }
                };
                let field = if matches!(item.kind, Kind::Edit(_)) {
                    put(
                        item.h,
                        boxed.left + px(14),
                        boxed.top + px(7),
                        w - px(28),
                        px(18),
                    )?;
                    Some(boxed)
                } else {
                    size_combo(item.h, px(BOX), px(LIST_ROW));
                    put(item.h, boxed.left, boxed.top, w, px(BOX))?;
                    None
                };
                let top = if stacked || c > 0 {
                    y + px(8)
                } else {
                    y + (height - l) / 2
                };
                put(item.label, a, top, wide, l)?;
                put(item.cap, a, top + l, wide, c)?;
                Ok((height, field))
            }
            Kind::Btn(_) => {
                // The button is as wide as its text plus margins (never narrower than 96 DIP), so no label clips.
                let measured = words(item.h);
                // The button that shares this one's place: two equal halves, each its text plus 32, never under 84,
                // and 8 apart.
                let pair = match item.id {
                    RESET_KEEP => Some(RESET_YES),
                    REMOVE_KEEP => Some(REMOVE_YES).filter(|&id| self.extras.visible(id)),
                    EARLIER => Some(LATER),
                    _ => None,
                };
                // A link's arrow ends where the switches do, its ring 10 further.
                let past = if is_link(item.id) { px(10) } else { 0 };
                let width = if let Some(other) = pair {
                    let half = (measured.max(words(self.h(other))) + px(32)).max(px(84));
                    half * 2 + px(8)
                } else if is_link(item.id) {
                    measured + px(26)
                } else {
                    (measured + px(32)).max(px(if item.id >= 0x200 { 112 } else { 96 }))
                }
                .min(b - a);
                let side = b - a - width - px(8);
                let stacked = side < px(160) && !item.label.0.is_null();
                let wide = if stacked { b - a } else { side };
                let (l, c) = (lines(item.label, wide), lines(item.cap, wide));
                let height = match (stacked, c > 0) {
                    (true, _) => l + c + px(BOX + 22),
                    (false, true) => (px(12) + l + c).max(px(56)),
                    (false, false) => (l + px(24)).max(px(44)),
                };
                let (x, top, w) = (
                    if stacked { a } else { b - width },
                    if stacked {
                        y + l + c + px(14)
                    } else {
                        y + (height - px(BOX)) / 2
                    },
                    if stacked { b - a } else { width },
                );
                if let Some(other) = pair {
                    let half = (w - px(8)) / 2;
                    put(item.h, x, top, half, px(BOX))?;
                    let rest = w - half - px(8);
                    put(self.h(other), x + half + px(8), top, rest, px(BOX))?;
                } else {
                    put(item.h, x, top, w + past, px(BOX))?;
                }
                let top = match (stacked, c > 0) {
                    (true, _) => y + px(6),
                    (false, true) => y + px(8),
                    (false, false) => y + (height - l) / 2,
                };
                put(item.label, a, top, wide, l)?;
                put(item.cap, a, top + l, wide, c)?;
                Ok((height, None))
            }
            Kind::Note if !item.cap.is_invalid() => {
                // At the row's end, or under the words where both do not fit on one line.
                let end = words(item.cap);
                let side = b - a - end - px(12);
                let stacked = side < words(item.label);
                let l = lines(item.label, b - a).max(px(20));
                let c = lines(item.cap, b - a).max(px(20));
                let (x, top, w) = if stacked {
                    (a, y + px(12) + l, b - a)
                } else {
                    (b - end, y + px(12), end)
                };
                put(
                    item.label,
                    a,
                    y + px(12),
                    if stacked { b - a } else { side },
                    l,
                )?;
                put(item.cap, x, top, w, c)?;
                Ok((top + c + px(12) - y, None))
            }
            Kind::Note => {
                let l = lines(item.label, b - a).max(px(20));
                put(item.label, a, y + px(12), b - a, l)?;
                Ok(((l + px(24)).max(px(44)), None))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_controls_have_the_specified_widths() {
        assert_eq!(control_width(Kind::Edit(70)), 80, "numbers");
        assert_eq!(control_width(Kind::Edit(120)), 128, "the timer");
        assert_eq!(control_width(Kind::Edit(200)), 260, "paths");
        assert_eq!(control_width(Kind::Edit(220)), 260);
        assert_eq!(control_width(Kind::Combo(120)), 216, "the usual pickers");
        assert_eq!(control_width(Kind::Combo(170)), 216);
        assert_eq!(control_width(Kind::Combo(240)), 260, "long pickers");
        assert_eq!(control_width(Kind::Check), 0);
    }
}
