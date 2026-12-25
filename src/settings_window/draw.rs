//! How Settings draws its own parts (the rail, switches, drop-down boxes, buttons) and the two window procedures that route
//! the controls' messages: the dialog's (colours, custom draw) and the drop-down subclass.

use super::*;
use crate::tabs::Tab;

/// A rail row: a 38 high capsule (12 in from each side) with the destination's glyph and name; the selected one
/// is a lighter fill with its glyph in the accent.
fn draw_side(item: &DRAWITEMSTRUCT, p: &Paint) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let Some(route) = ROUTES.get(item.itemID as usize) else {
        return;
    };
    let (dc, row) = (item.hDC, item.rcItem);
    let cell = RECT {
        left: row.left + px(12),
        top: row.top + px(3),
        right: row.right - px(12),
        bottom: row.bottom - px(3),
    };
    let middle = (cell.top + cell.bottom) / 2;
    let tile = RECT {
        left: cell.left + px(14),
        top: middle - px(10),
        right: cell.left + px(34),
        bottom: middle + px(10),
    };
    let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
    let focused = selected && focus_ring(item.hwndItem);
    let ink = if selected && p.pal.contrast {
        p.pal.seltext
    } else if selected {
        p.pal.rail_icon()
    } else if p.pal.contrast {
        p.pal.text
    } else {
        p.pal.dim
    };
    // SAFETY: the DC and rectangle come from this owner-draw message.
    unsafe {
        fill(dc, row, p.pal.side);
        batch_gdi(dc, row, |b| {
            if selected {
                faced_in(b, cell, (p.pal.sel, p.pal.sel), focused, p);
            }
            b.glyph(tile, route.glyph, swap(ink));
        });
        SelectObject(dc, if selected { p.bold } else { p.font }.into());
        let name = RECT {
            left: tile.right + px(12),
            right: cell.right - px(6),
            ..cell
        };
        let colour = if selected { p.pal.seltext } else { p.pal.text };
        write(
            dc,
            route.name,
            name,
            colour,
            DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
    }
}

/// The ink of a row's label or caption static: its own colour, greyed (the row does nothing now) or the
/// secondary tier (a reason that replaced the caption).
#[derive(Clone, Copy)]
pub(super) enum Ink {
    Normal,
    Greyed,
    Reason,
}
const INK: PCWSTR = w!("roqa.ink");

/// Marks a static's ink (a null handle is absent) and repaints it.
pub(super) fn set_ink(h: HWND, ink: Ink) {
    if h.0.is_null() {
        return;
    }
    // SAFETY: a plain number stored as a property of our own live static, then a repaint of it.
    unsafe {
        let _ = SetPropW(h, INK, Some(HANDLE(ink as usize as *mut _)));
        let _ = InvalidateRect(Some(h), None, true);
    }
}

fn is_toggle(h: HWND) -> bool {
    // SAFETY: scalar query of a live child.
    (unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32) & 0xf == BS_AUTOCHECKBOX as u32
}

/// A checkbox drawn as a switch (the control stays a native checkbox for its state and clicks): the title on
/// the left, a pill with a thumb on the right.
fn draw_toggle(note: &NMCUSTOMDRAW, p: &Paint) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let (dc, r, h) = (note.hdc, note.rc, note.hdr.hwndFrom);
    // Only a row with a line under its name is higher than 46 (`place.rs`).
    let tall = r.bottom - r.top > px(48);
    let on = checked(h);
    // SAFETY: scalar query of a live child.
    let live = unsafe { IsWindowEnabled(h) }.as_bool();
    // A tall row's switch starts 6 below the row: the pill sits in the middle of the whole row.
    let mid = (r.top + r.bottom - if tall { px(6) } else { 0 }) / 2;
    let pill = switch_rect(r.right, mid, p.scale);
    let id = note.hdr.idFrom;
    let button = dock_button(id);
    let ink = if live { p.pal.text } else { p.pal.disabled };
    let title = RECT {
        left: r.left + if button.is_some() { px(30) } else { 0 },
        right: pill.left - px(8),
        bottom: if tall { r.top + px(28) } else { r.bottom },
        ..r
    };
    // SAFETY: the DC and rectangle come from this custom-draw notification.
    unsafe {
        fill(dc, r, p.pal.card);
        batch_gdi(dc, r, |b| {
            if let Some((_, glyph)) = button {
                let icon = RECT {
                    left: r.left,
                    top: mid - px(9),
                    right: r.left + px(18),
                    bottom: mid + px(9),
                };
                b.glyph(icon, glyph, swap(ink));
            }
            switch(b, pill, h, on, live, focus_ring(h), p);
        });
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, p.font.into());
        let words = button.map_or_else(|| text(h, 256), |(name, _)| name.to_owned());
        write(dc, &words, title, ink, DT_LEFT);
    }
}

/// A dock button's short name and picture, for its switch; the control keeps its full name.
fn dock_button(id: usize) -> Option<(&'static str, Glyph)> {
    let buttons = [
        ("Start", Glyph::Apps),
        ("Search", Glyph::Search),
        ("Task View", Glyph::TaskView),
        ("Show desktop", Glyph::Notch),
        ("Command center", Glyph::Sliders),
        ("Drives and Recycle Bin", Glyph::Drive),
        ("Hidden icons", Glyph::Chevron),
        ("Notifications", Glyph::Bell),
    ];
    match id {
        EDGE_VOLUME => Some(("Volume", Glyph::Speaker)),
        EDGE_BRIGHTNESS => Some(("Brightness", Glyph::Sun)),
        PMOON => Some(("Moon", Glyph::MoonTheme)),
        _ => buttons.get(id.checked_sub(DBTN)?).copied(),
    }
}

/// A reading as its tile pictures it: a value in ROQA's figures and how far along its line is.
const READINGS: [(&str, f32); 6] = [
    ("24\u{b0}", 0.62),
    ("5:15", 0.8),
    ("23", 0.7),
    ("5/8", 0.62),
    ("41%", 0.41),
    ("18:42", 0.35),
];

/// A strip's tile: its picture, its name and its switch. A dragged or hovered one is lifted.
fn draw_tile(note: &NMCUSTOMDRAW, p: &Paint, strip: strips::Strip) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let (dc, r, h) = (note.hdc, note.rc, note.hdr.hwndFrom);
    let id = note.hdr.idFrom;
    let on = checked(h);
    // SAFETY: scalar query of a live child.
    let live = unsafe { IsWindowEnabled(h) }.as_bool();
    let lifted = note.uItemState.0 & CDIS_HOT.0 != 0 || strips::dragged(h);
    let middle = (r.left + r.right) / 2;
    let ink = if on && live {
        p.pal.text
    } else {
        p.pal.disabled
    };
    let pill = switch_rect(middle + px(20), r.bottom - px(16), p.scale);
    // SAFETY: the DC and rectangle come from this custom-draw notification.
    unsafe {
        fill(dc, r, p.pal.card);
        batch_gdi(dc, r, |b| {
            if lifted {
                b.round(r, px(16), swap(p.pal.field), swap(p.pal.field));
            }
            match strip {
                strips::Strip::Tabs => {
                    let icon = RECT {
                        left: middle - px(10),
                        top: r.top + px(10),
                        right: middle + px(10),
                        bottom: r.top + px(30),
                    };
                    b.glyph(icon, Glyph::tab(Tab::ALL[id - TAB]), swap(ink));
                }
                strips::Strip::Readings => {
                    let (value, part) = READINGS[id - WIDGET_FIRST];
                    let at = RECT {
                        top: r.top + px(8),
                        ..r
                    };
                    let inks = (swap(ink), swap(p.pal.disabled));
                    b.reading(at, (value, part), p.scale as f32, inks);
                }
            }
            switch(b, pill, h, on, live, focus_ring(h), p);
        });
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, p.font.into());
        let name = RECT {
            left: r.left + px(2),
            top: r.top + px(40),
            right: r.right - px(2),
            bottom: r.top + px(60),
        };
        let words = match strip {
            strips::Strip::Tabs => Tab::ALL[id - TAB].name().to_owned(),
            strips::Strip::Readings => text(h, 64),
        };
        let flags = DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        write(dc, &words, name, ink, flags);
    }
}

pub(super) fn switch_rect(right: i32, mid: i32, scale: f64) -> RECT {
    let px = |dip| (f64::from(dip) * scale).round() as i32;
    let top = mid - px(23) / 2;
    RECT {
        left: right - px(40),
        right,
        top,
        bottom: top + px(23),
    }
}

pub(super) fn switch(
    b: &GdiBatch<'_>,
    pill: RECT,
    h: HWND,
    on: bool,
    live: bool,
    focused: bool,
    p: &Paint,
) {
    let px = |dip| (f64::from(dip) * p.scale).round() as i32;
    let knob_side = px(17);
    let inset = (pill.bottom - pill.top - knob_side) / 2;
    let (off_at, on_at) = (pill.left + inset, pill.right - inset - knob_side);
    // The thumb slides 150 ms when the state changes: the control remembers (state, start tick) in a window
    // property, and while it moves the toggle invalidates itself, so nothing runs once it settles.
    let thumb = {
        let key = w!("roqa.slide");
        // SAFETY: a property of this live child and the tick count; no pointers are involved.
        let (state, now) = (unsafe { GetPropW(h, key) }.0 as u64, unsafe {
            GetTickCount64()
        });
        let (first, raw) = (state == 0, state.wrapping_sub(2));
        let (mut since, flipped) = (raw >> 1, !first && (raw & 1 == 1) != on);
        if first || flipped {
            // First sight settles at once (since 0); a flip starts now. Stored plus 2 so it is never 0.
            since = if first { 0 } else { now };
            // SAFETY: the value is a plain number stored as the property handle.
            let _ = unsafe {
                SetPropW(
                    h,
                    key,
                    Some(HANDLE((((since << 1) | u64::from(on)) + 2) as *mut _)),
                )
            };
        }
        let t = (now.saturating_sub(since) as f32 / 150.0).min(1.0);
        if t < 1.0 {
            // SAFETY: the child repaints itself once more.
            let _ = unsafe { InvalidateRect(Some(h), None, false) };
        }
        let (from, to) = if on { (off_at, on_at) } else { (on_at, off_at) };
        from + ((to - from) as f32 * motion::smooth(t)).round() as i32
    };
    let (track, thumb_colour) = p.pal.switch(on, live);
    let knob = RECT {
        left: thumb,
        top: pill.top + inset,
        right: thumb + knob_side,
        bottom: pill.top + inset + knob_side,
    };
    ringed_in(b, pill, px(12), track, focused, p);
    let knob_colour = swap(thumb_colour);
    b.round(knob, (knob_side + 1) / 2, knob_colour, knob_colour);
}

/// A drop-down row, owner-drawn: the list rows on the raised tone (its own surface, as the list has no border),
/// the row under the pointer a solid accent capsule with dark ink.
fn draw_combo(item: &DRAWITEMSTRUCT, p: &Paint) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let (dc, row) = (item.hDC, item.rcItem);
    let field = item.itemState.0 & ODS_COMBOBOXEDIT.0 != 0;
    let lit = !field && item.itemState.0 & ODS_SELECTED.0 != 0;
    let mut buffer = [0u16; 128];
    // SAFETY: the combo copies one row's text into a local buffer of the length it is given.
    let length = unsafe {
        SendMessageW(
            item.hwndItem,
            CB_GETLBTEXT,
            Some(WPARAM(item.itemID as usize)),
            Some(LPARAM(buffer.as_mut_ptr() as isize)),
        )
    }
    .0
    .clamp(0, 127) as usize;
    let (back, ink) = if lit {
        (p.pal.accent, p.pal.on_accent)
    } else {
        (p.pal.card, p.pal.text)
    };
    // SAFETY: the DC and rectangle come from this owner-draw message.
    unsafe {
        fill(dc, row, list_fill(p));
        if lit {
            let cell = RECT {
                left: row.left + px(3),
                right: row.right - px(3),
                ..row
            };
            round(dc, cell, (cell.bottom - cell.top) / 2, back, back);
        }
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, p.font.into());
        let at = RECT {
            left: row.left + px(10),
            ..row
        };
        if item.itemID != u32::MAX {
            write(
                dc,
                &String::from_utf16_lossy(&buffer[..length]),
                at,
                ink,
                DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }
    }
}

fn is_push(h: HWND) -> bool {
    // SAFETY: scalar query of a live child.
    let kind = (unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32) & 0xf;
    kind == BS_PUSHBUTTON as u32 || kind == BS_DEFPUSHBUTTON as u32
}

/// A push button as a capsule: the few starting actions are solid ink, the rest a quiet fill;
/// lighter under the pointer, an ink ring while focused, dim text when disabled.
fn draw_push(note: &NMCUSTOMDRAW, p: &Paint) {
    let h = note.hdr.hwndFrom;
    // SAFETY: scalar query of this live child control.
    let id = unsafe { GetDlgCtrlID(h) } as usize;
    if (KEYS..=KEYS_END).contains(&id) {
        return shortcuts::draw(note, p);
    }
    if is_link(id) {
        return draw_link(note, p);
    }
    if id == DISMISS {
        let (dc, rect) = (note.hdc, note.rc);
        let size = (24.0 * p.scale).round() as i32;
        let left = (rect.left + rect.right - size) / 2;
        let top = (rect.top + rect.bottom - size) / 2;
        let icon = RECT {
            left,
            top,
            right: left + size,
            bottom: top + size,
        };
        // SAFETY: the owner-draw message supplies this button's live DC.
        unsafe { fill(dc, rect, p.pal.content) };
        batch_gdi(dc, rect, |b| {
            if note.uItemState.0 & (CDIS_HOT.0 | CDIS_SELECTED.0) != 0 {
                b.round(
                    rect,
                    (rect.bottom - rect.top) / 2,
                    swap(p.pal.sel),
                    swap(p.pal.sel),
                );
            }
            b.glyph(icon, Glyph::Close, swap(p.pal.text));
        });
        return;
    }
    let primary = id == BACKUP_APPLY
        || (id == foot::ACT && text(h, 64) == "Keep")
        || (id == UPD_BTN && matches!(text(h, 64).as_str(), "Update" | "Restart" | "Try again"));
    let back = if matches!(id, CLOSE | foot::RESTORE | foot::ACT) {
        p.pal.side
    } else {
        p.pal.card
    };
    push_face(note, p, primary, back);
}

/// A row's way to another page: that page's name and an arrow, in full ink under the pointer.
fn draw_link(note: &NMCUSTOMDRAW, p: &Paint) {
    let px = |v: i32| (f64::from(v) * p.scale).round() as i32;
    let (dc, r, h) = (note.hdc, note.rc, note.hdr.hwndFrom);
    let over = note.uItemState.0 & (CDIS_HOT.0 | CDIS_SELECTED.0) != 0;
    let ink = if over || p.pal.contrast {
        p.pal.text
    } else {
        p.pal.dim
    };
    let middle = (r.top + r.bottom) / 2;
    let arrow = RECT {
        left: r.right - px(24),
        top: middle - px(7),
        right: r.right - px(10),
        bottom: middle + px(7),
    };
    let name = RECT {
        right: arrow.left - px(2),
        ..r
    };
    // SAFETY: the DC and rectangle come from this custom-draw notification.
    unsafe {
        fill(dc, r, p.pal.card);
        batch_gdi(dc, r, |b| {
            if focus_ring(h) {
                ringed_in(b, r, (r.bottom - r.top) / 2, p.pal.card, true, p);
            }
            b.glyph(arrow, Glyph::Forward, swap(ink));
        });
        SelectObject(dc, p.font.into());
        write(dc, &text(h, 64), name, ink, DT_RIGHT | DT_NOPREFIX);
    }
}

/// The push capsule itself, on `back` (the surface round its corners).
fn push_face(note: &NMCUSTOMDRAW, p: &Paint, primary: bool, back: u32) {
    let (dc, r, h) = (note.hdc, note.rc, note.hdr.hwndFrom);
    let state = note.uItemState.0;
    let live = state & CDIS_DISABLED.0 == 0;
    let over = state & (CDIS_HOT.0 | CDIS_SELECTED.0) != 0;
    let theme = if !live {
        (p.pal.sel, p.pal.disabled)
    } else if primary {
        (p.pal.text, p.pal.content)
    } else if over {
        (p.pal.field, p.pal.text)
    } else {
        (p.pal.sel, p.pal.text)
    };
    let (face, ink, line) = p.pal.face(live, primary || over, theme);
    // SAFETY: the DC and rectangle come from this custom-draw notification.
    unsafe {
        fill(dc, r, back);
        batch_gdi(dc, r, |b| {
            faced_in(b, r, (face, line), focus_ring(h), p);
        });
        SetBkMode(dc, TRANSPARENT);
        let close = GetDlgCtrlID(h) as usize == CLOSE;
        SelectObject(dc, if close { p.bold } else { p.font }.into());
        write(
            dc,
            &text(h, 256),
            r,
            ink,
            DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
    }
}

fn is_tab(h: HWND) -> bool {
    // SAFETY: scalar query of a live child.
    (unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32) & 0xf == BS_AUTORADIOBUTTON as u32
}

/// A local tab (a native push-like radio underneath, for arrows, focus and its one Tab stop): a 32 high capsule
/// in a neutral fill, the current one lighter.
fn draw_tab(note: &NMCUSTOMDRAW, p: &Paint) {
    let px = |v: i32| (v as f64 * p.scale).round() as i32;
    let (dc, r, h) = (note.hdc, note.rc, note.hdr.hwndFrom);
    let on = checked(h);
    let hot = note.uItemState.0 & CDIS_HOT.0 != 0;
    let theme = if on {
        (p.pal.sel, p.pal.seltext)
    } else if hot {
        (p.pal.field, p.pal.text)
    } else {
        (p.pal.card, p.pal.text)
    };
    let (face, ink, line) = p.pal.face(true, on || hot, theme);
    // SAFETY: the DC and rectangle come from this custom-draw notification.
    unsafe {
        fill(dc, r, p.pal.content);
        batch_gdi(dc, r, |b| {
            faced_in(b, r, (face, line), focus_ring(h), p);
        });
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, p.font.into());
        let name = RECT {
            left: r.left + px(14),
            right: r.right - px(14),
            ..r
        };
        write(dc, &text(h, 64), name, ink, DT_LEFT | DT_NOPREFIX);
    }
}

/// Dialog procedure: the settings colours, background and sidebar rows; everything else is the shared one.
pub(super) unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let handled = PAINT.with(|cell| {
        let guard = cell.try_borrow().ok()?;
        let p = guard.as_ref()?;
        match message {
            WM_NCHITTEST if !p.pal.contrast => {
                let mut at = windows::Win32::Foundation::POINT {
                    x: i32::from(lparam.0 as i16),
                    y: i32::from((lparam.0 >> 16) as i16),
                };
                // SAFETY: convert screen coordinates on this live dialog and return
                // its hit code in DWLP_MSGRESULT. Leave all child targets to Windows.
                unsafe {
                    if !ScreenToClient(hwnd, &mut at).as_bool() || !p.frame.draggable(at.x, at.y) {
                        return None;
                    }
                    SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(0), HTCAPTION as isize);
                }
                Some(1)
            }
            WM_ERASEBKGND => {
                paint(HDC(wparam.0 as *mut _), hwnd, p);
                Some(1)
            }
            WM_LBUTTONDOWN
                if (p.frame.search.left..p.frame.search.right)
                    .contains(&i32::from(lparam.0 as i16))
                    && (p.frame.search.top..p.frame.search.bottom)
                        .contains(&i32::from((lparam.0 >> 16) as i16)) =>
            {
                // SAFETY: the search icon and padding share the live edit's focus target.
                unsafe {
                    let _ = SetFocus(Some(GetDlgItem(Some(hwnd), search::EDIT as i32).ok()?));
                }
                Some(1)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MOUSEMOVE | WM_LBUTTONUP | WM_CANCELMODE
            | WM_CAPTURECHANGED => scroll::mouse(hwnd, message, lparam, &p.bar).then_some(1),
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let edit = message == WM_CTLCOLOREDIT;
                let dc = HDC(wparam.0 as *mut _);
                // SAFETY: the DC is the one this message carries; the child is live.
                unsafe {
                    let child = HWND(lparam.0 as *mut _);
                    let marked = GetPropW(child, INK).0 as usize;
                    let (text, back) = match GetDlgCtrlID(child) as usize {
                        _ if marked == Ink::Greyed as usize => (p.pal.disabled, p.pal.card),
                        _ if marked == Ink::Reason as usize => (p.pal.dim, p.pal.card),
                        STATUS => (p.pal.dim, p.pal.side),
                        SIDE => (p.pal.text, p.pal.side),
                        CAPTION => (p.pal.dim, p.pal.card),
                        // An edit sits in its box, which is the control fill.
                        search::EDIT if edit => (p.pal.text, p.pal.search),
                        _ if edit => (p.pal.text, p.pal.well),
                        // A read-only or disabled edit asks as a static does, but still sits in its box.
                        LIMSNIP => (p.pal.text, p.pal.well),
                        WCFG..=186 => (p.pal.disabled, p.pal.well),
                        _ if message == WM_CTLCOLORLISTBOX => (p.pal.text, list_fill(p)),
                        _ => (p.pal.text, p.pal.card),
                    };
                    SetTextColor(dc, rgb(text));
                    SetBkColor(dc, rgb(back));
                    SetDCBrushColor(dc, rgb(back));
                    Some(GetStockObject(DC_BRUSH).0 as isize)
                }
            }
            WM_NOTIFY => {
                // SAFETY: for WM_NOTIFY lparam is an NMHDR that lives through this call; only a custom-draw
                // notification (checked first) is an NMCUSTOMDRAW.
                if unsafe { (*(lparam.0 as *const NMHDR)).code } != NM_CUSTOMDRAW {
                    return None;
                }
                // SAFETY: the code says this is an NMCUSTOMDRAW.
                let note = unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) };
                let from = note.hdr.hwndFrom;
                if note.dwDrawStage != CDDS_PREPAINT
                    || !(is_toggle(from) || is_push(from) || is_tab(from))
                {
                    return None;
                }
                if is_push(from) {
                    draw_push(note, p);
                } else if is_tab(from) {
                    draw_tab(note, p);
                } else if let Some(strip) = strips::of(note.hdr.idFrom) {
                    draw_tile(note, p, strip);
                } else if let Some(face) = p
                    .geometry
                    .displays
                    .get(note.hdr.idFrom.wrapping_sub(MONITOR))
                {
                    displays::draw(note, p, face);
                } else {
                    draw_toggle(note, p);
                }
                // SAFETY: the result of this notification (DWLP_MSGRESULT, offset 0), on our own dialog.
                unsafe {
                    SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(0), CDRF_SKIPDEFAULT as isize)
                };
                Some(1)
            }
            WM_DRAWITEM => {
                // SAFETY: for WM_DRAWITEM lparam is a DRAWITEMSTRUCT that lives through this call.
                let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                if item.CtlType == ODT_COMBOBOX {
                    draw_combo(item, p);
                } else if item.CtlType == ODT_BUTTON {
                    let note = NMCUSTOMDRAW {
                        hdr: NMHDR {
                            hwndFrom: item.hwndItem,
                            ..Default::default()
                        },
                        hdc: item.hDC,
                        rc: item.rcItem,
                        uItemState: if item.itemState.0 & ODS_SELECTED.0 != 0 {
                            CDIS_SELECTED
                        } else {
                            Default::default()
                        },
                        ..Default::default()
                    };
                    draw_push(&note, p);
                } else {
                    draw_side(item, p);
                }
                Some(1)
            }
            _ => None,
        }
    });
    match handled {
        Some(result) => result,
        // SAFETY: forwards the same arguments to the shared dialog procedure.
        None => unsafe { dialog_proc(hwnd, message, wparam, lparam) },
    }
}

/// The open list's surface: the raised tone, so a borderless list reads against the card (high contrast keeps the window colour).
fn list_fill(p: &Paint) -> u32 {
    if p.pal.contrast {
        p.pal.card
    } else {
        p.pal.sel
    }
}

/// Subclasses a native drop-down to paint its closed face, and rounds its open list and drops the list's border
/// (Windows 11; older Windows ignores both attributes; high contrast keeps the system list).
pub(super) fn subclass_combo(combo: HWND) {
    use windows::Win32::Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    // SAFETY: owned native control, the subclass lasts exactly as long as the HWND; the attributes are scalars
    // set on its own live list window, read back through a local struct of the size it declares.
    unsafe {
        let _ = SetWindowSubclass(combo, Some(combo_proc), 1, 0);
        let mut info = COMBOBOXINFO {
            cbSize: size_of::<COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        if high_contrast() || GetComboBoxInfo(combo, &mut info).is_err() {
            return;
        }
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            info.hwndList,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            size_of_val(&corner) as u32,
        );
        let none = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            info.hwndList,
            DWMWA_BORDER_COLOR,
            (&none as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        // The thin blue line is the list's own frame: take it off and let the frame recompute.
        let style = GetWindowLongPtrW(info.hwndList, GWL_STYLE);
        SetWindowLongPtrW(info.hwndList, GWL_STYLE, style & !(WS_BORDER.0 as isize));
        let _ = SetWindowPos(
            info.hwndList,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Paint only the closed native combo; Windows retains its list, selection and mouse behavior.
pub(super) unsafe extern "system" fn combo_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if matches!(message, WM_PAINT | WM_PRINTCLIENT | WM_ERASEBKGND) {
        let handled = PAINT.with(|cell| {
            let guard = cell.try_borrow().ok()?;
            let p = guard.as_ref()?;
            if message == WM_ERASEBKGND {
                return Some(LRESULT(1));
            }
            // SAFETY: BeginPaint/EndPaint bracket this owned control's live DC.
            unsafe {
                let mut paint = PAINTSTRUCT::default();
                let dc = if message == WM_PRINTCLIENT {
                    HDC(wparam.0 as *mut _)
                } else {
                    BeginPaint(hwnd, &mut paint)
                };
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                paint_combo_buffered(dc, rect, |dc| {
                    fill(dc, rect, p.pal.card);
                    let px = |v: i32| (v as f64 * p.scale).round() as i32;
                    let glyph = RECT {
                        left: rect.right - px(22),
                        top: (rect.bottom - px(16)) / 2,
                        right: rect.right - px(6),
                        bottom: (rect.bottom + px(16)) / 2,
                    };
                    let focused = focus_ring(hwnd);
                    let live = IsWindowEnabled(hwnd).as_bool();
                    let theme = if live {
                        (p.pal.sel, p.pal.text)
                    } else {
                        (p.pal.sel, p.pal.disabled)
                    };
                    let (face, ink, line) = p.pal.face(live, false, theme);
                    batch_gdi(dc, rect, |b| {
                        faced_in(b, rect, (face, line), focused, p);
                        if !p.pal.contrast {
                            let radius = (rect.bottom - rect.top) / 2;
                            b.round(rect, radius, u32::MAX, swap(p.pal.field));
                        }
                        b.glyph(glyph, Glyph::Expand, swap(ink));
                    });
                    let name = RECT {
                        left: rect.left + px(10),
                        right: rect.right - px(24),
                        ..rect
                    };
                    let previous = SelectObject(dc, p.font.into());
                    write(
                        dc,
                        &text(hwnd, 128),
                        name,
                        ink,
                        DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    SelectObject(dc, previous);
                });
                if message == WM_PAINT {
                    let _ = EndPaint(hwnd, &paint);
                }
            }
            Some(LRESULT(0))
        });
        if let Some(result) = handled {
            return result;
        }
    }
    // SAFETY: the native subclass chain owns all other combo messages.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

fn paint_combo_buffered(dc: HDC, rect: RECT, draw: impl FnOnce(HDC)) {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, SRCCOPY,
    };

    let (width, height) = (rect.right, rect.bottom);
    if dc.0.is_null() || width <= 0 || height <= 0 {
        return;
    }
    // SAFETY: the complete face is composed offscreen, then copied once with the destination clip intact.
    unsafe {
        let buffer = CreateCompatibleDC(Some(dc));
        if buffer.0.is_null() {
            draw(dc);
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        if bitmap.0.is_null() {
            draw(dc);
        } else {
            let previous = SelectObject(buffer, bitmap.into());
            draw(buffer);
            let _ = BitBlt(dc, 0, 0, width, height, Some(buffer), 0, 0, SRCCOPY);
            SelectObject(buffer, previous);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(buffer);
    }
}

/// Settings' own look lent to another ROQA dialog (`ask_box.rs`): the window's palette, its push capsule, the filled
/// capsule an edit sits in and a listed city.
pub(crate) struct Look(Paint);

impl Look {
    pub(crate) fn new(settings: &Settings, font: HFONT, scale: f64) -> Self {
        Self(Paint {
            pal: palette(settings),
            theme: settings.theme,
            scale,
            font,
            title_font: font,
            bold: font,
            display_meta: font,
            title: "",
            caption: "",
            frame: Default::default(),
            geometry: Default::default(),
            results: None,
            bar: Default::default(),
        })
    }

    /// The same palette at a new DPI's font and scale.
    pub(crate) fn resize(&mut self, font: HFONT, scale: f64) {
        (self.0.font, self.0.scale) = (font, scale);
    }

    /// The dialog's surface, with `field` as a filled capsule (ringed while `focused` shows keyboard cues).
    pub(crate) fn back(&self, dc: HDC, client: RECT, field: RECT, focused: bool) {
        let p = &self.0;
        // SAFETY: the caller's live DC of its own dialog.
        unsafe {
            fill(dc, client, p.pal.card);
            let radius = (field.bottom - field.top) / 2;
            batch_gdi(dc, field, |b| {
                boxed_in(b, field, radius, p.pal.well, focused, p)
            });
        }
    }

    /// A push button drawn as Settings draws it; `primary` is the one Lamp action.
    pub(crate) fn push(&self, note: &NMCUSTOMDRAW, primary: bool) {
        push_face(note, &self.0, primary, self.0.pal.card);
    }

    /// A city in its list: a pin, its name and, dim at the right, its country. The chosen one sits in a capsule.
    pub(crate) fn city(&self, item: &DRAWITEMSTRUCT, name: &str, area: &str) {
        let p = &self.0;
        let px = |v: i32| (v as f64 * p.scale).round() as i32;
        let (dc, row) = (item.hDC, item.rcItem);
        let chosen = item.itemState.0 & ODS_SELECTED.0 != 0;
        let (ink, dim) = if chosen && p.pal.contrast {
            (p.pal.seltext, p.pal.seltext)
        } else {
            (p.pal.text, p.pal.dim)
        };
        let middle = (row.top + row.bottom) / 2;
        let pin = RECT {
            left: row.left + px(14),
            top: middle - px(8),
            right: row.left + px(30),
            bottom: middle + px(8),
        };
        let words = RECT {
            left: pin.right + px(10),
            right: row.right - px(18),
            ..row
        };
        // SAFETY: the DC and rectangle come from this owner-draw message.
        unsafe {
            fill(dc, row, p.pal.card);
            batch_gdi(dc, row, |b| {
                if chosen {
                    let focused = focus_ring(item.hwndItem);
                    faced_in(b, row, (p.pal.sel, p.pal.sel), focused, p);
                }
                b.glyph(pin, Glyph::Pin, swap(dim));
            });
            SelectObject(dc, p.font.into());
            let flags = DT_NOPREFIX | DT_END_ELLIPSIS;
            // The name comes first: a long country gives way to it.
            let mut wide = words;
            let mut letters: Vec<u16> = name.encode_utf16().collect();
            DrawTextW(
                dc,
                &mut letters,
                &mut wide,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            write(dc, name, words, ink, DT_LEFT | flags);
            let country = RECT {
                left: (wide.right + px(12)).min(words.right),
                ..words
            };
            write(dc, area, country, dim, DT_RIGHT | flags);
        }
    }

    /// Colours a static (`dim` for the secondary tier) or the edit in its field; returns the background brush.
    pub(crate) fn ink(&self, dc: HDC, edit: bool, dim: bool) -> isize {
        let pal = &self.0.pal;
        let (text, back) = match (edit, dim) {
            (true, _) => (pal.text, pal.well),
            (false, true) => (pal.dim, pal.card),
            (false, false) => (pal.text, pal.card),
        };
        // SAFETY: the DC is the one a WM_CTLCOLOR message carries.
        unsafe {
            SetTextColor(dc, rgb(text));
            SetBkColor(dc, rgb(back));
            SetDCBrushColor(dc, rgb(back));
            GetStockObject(DC_BRUSH).0 as isize
        }
    }
}
