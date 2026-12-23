//! The dock's pinned and hidden apps. The pins are pictured in their order (`design/two-dots`): a click chooses one
//! and a drag moves it. The list and the two move buttons under the pictures do the same from the keyboard.

use super::*;
use crate::icons::IconPixels;
use std::{cell::Cell, sync::Arc};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, IsWindowEnabled, ReleaseCapture, SetCapture,
};

/// Posted by the page to the dialog: a pin pressed at `wParam` was let go on `lParam`.
pub(super) const DRAG: u32 = WM_APP + 71;

/// DIPs: a pin's cell and the icon in it.
const CELL: i32 = 48;
const ICON: i32 = 32;

/// A pin as the window is told of it: its name and the dock's picture of it, if it has one yet.
pub type Pinned = (String, Option<Arc<IconPixels>>);

/// One pin's picture on the page.
pub(super) struct PinCell {
    pub rect: RECT,
    pub name: String,
    pub icon: Option<Arc<IconPixels>>,
    pub chosen: bool,
}

/// `count` cells in rows from `left` to `right`, from `y`.
fn cells(count: usize, (left, right): (i32, i32), y: i32, scale: f64) -> Vec<RECT> {
    let side = (f64::from(CELL) * scale).round() as i32;
    let across = ((right - left) / side.max(1)).max(1);
    (0..count as i32)
        .map(|index| {
            let (x, top) = (left + index % across * side, y + index / across * side);
            RECT {
                left: x,
                top,
                right: x + side,
                bottom: top + side,
            }
        })
        .collect()
}

/// The pictures of `pins`, the one at `chosen` ringed.
pub(super) fn place(
    pins: &[Pinned],
    chosen: Option<usize>,
    sides: (i32, i32),
    y: i32,
    scale: f64,
) -> Vec<PinCell> {
    cells(pins.len(), sides, y, scale)
        .into_iter()
        .zip(pins)
        .enumerate()
        .map(|(index, (rect, (name, icon)))| PinCell {
            rect,
            name: name.clone(),
            icon: icon.clone(),
            chosen: chosen == Some(index),
        })
        .collect()
}

/// The pin under (`x`, `y`) of the page.
pub(super) fn hit(cells: &[PinCell], x: i32, y: i32) -> Option<usize> {
    cells.iter().position(|cell| {
        (cell.rect.left..cell.rect.right).contains(&x)
            && (cell.rect.top..cell.rect.bottom).contains(&y)
    })
}

/// Draws one pin: its icon, or its first letter while the dock has none.
pub(super) fn paint(dc: HDC, dirty: RECT, cell: &PinCell, p: &Paint) {
    let px = |v: i32| (f64::from(v) * p.scale).round() as i32;
    let r = cell.rect;
    let inset = (r.right - r.left - px(ICON)) / 2;
    let icon = RECT {
        left: r.left + inset,
        top: r.top + inset,
        right: r.right - inset,
        bottom: r.bottom - inset,
    };
    batch_gdi(dc, dirty, |b| {
        if cell.chosen {
            b.round(r, px(14), swap(p.pal.field), swap(p.pal.accent));
        }
        if let Some(pixels) = &cell.icon {
            b.picture(icon, pixels);
        } else if !cell.chosen {
            b.round(icon, px(10), swap(p.pal.field), swap(p.pal.field));
        }
    });
    if cell.icon.is_none() {
        let letter: String = cell.name.chars().take(1).collect();
        // SAFETY: the caller's live page DC and the window's own font.
        unsafe {
            SelectObject(dc, p.bold.into());
            write(
                dc,
                &letter.to_uppercase(),
                icon,
                p.pal.text,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
    }
}

thread_local! {
    static PRESSED: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The capture went elsewhere (Alt+Tab): the press is over, and the next click is not its end.
pub(super) fn lost() {
    PRESSED.set(None);
}

/// The page's left button over the pins; `true` when the message was one of theirs.
pub(super) fn mouse(page: HWND, message: u32, at: Option<usize>) -> bool {
    match (message, PRESSED.get(), at) {
        (WM_LBUTTONDOWN, _, Some(from)) => {
            PRESSED.set(Some(from));
            // SAFETY: our own live page takes the mouse until the button comes up.
            unsafe { SetCapture(page) };
            true
        }
        (WM_LBUTTONUP, Some(from), to) => {
            PRESSED.set(None);
            // SAFETY: releases this thread's capture and posts two scalars to our own dialog.
            unsafe {
                let _ = ReleaseCapture();
                // Let go off the pins: nothing moves.
                let to = to.unwrap_or(from);
                let _ = PostMessageW(
                    Some(view::dialog_of(page)),
                    DRAG,
                    WPARAM(from),
                    LPARAM(to as isize),
                );
            }
            true
        }
        _ => false,
    }
}

impl SettingsWindow {
    pub fn set_pins(&self, pinned: Vec<Pinned>, selected: usize) {
        let pins = self.h(PIN);
        // SAFETY: synchronous string copies to our own native combo box.
        unsafe {
            SendMessageW(pins, CB_RESETCONTENT, None, None);
        }
        for (name, _) in &pinned {
            add_row(pins, name);
        }
        if pinned.is_empty() {
            add_row(pins, "Nothing pinned yet");
        }
        select(pins, Some(clamp_selection(selected as isize, pinned.len())));
        // Nothing to reorder until something is pinned.
        // SAFETY: our own live child control.
        let _ = unsafe { EnableWindow(pins, !pinned.is_empty()) };
        *self.pinned.borrow_mut() = pinned;
        self.pin_buttons();
        // The pictures are laid out again once this message is done.
        // SAFETY: a scalar message to our own window.
        let _ = unsafe { PostMessageW(Some(self.window), RELAYOUT, WPARAM(0), LPARAM(0)) };
    }
    /// Each move button is on only when the chosen pin can go that way (none, with no pins).
    pub(super) fn pin_buttons(&self) {
        let pins = self.h(PIN);
        // SAFETY: scalar queries and enables on our own live controls.
        unsafe {
            let count = SendMessageW(pins, CB_GETCOUNT, None, None).0.max(0) as usize;
            let at = chosen_row(pins).filter(|_| IsWindowEnabled(pins).as_bool());
            for (id, on) in [
                (EARLIER, at.is_some_and(|row| row > 0)),
                (LATER, at.is_some_and(|row| row + 1 < count)),
            ] {
                let _ = EnableWindow(self.h(id), on);
                // A button that just went off cannot keep the focus.
                if !on && GetFocus() == self.h(id) {
                    let _ = SetFocus(Some(pins));
                }
            }
        }
    }
    /// The pin combo's current row (0 when none), so a refresh keeps the user's place.
    pub fn pin_selection(&self) -> usize {
        clamp_selection(
            chosen_row(self.h(PIN)).map_or(-1, |r| r as isize),
            usize::MAX,
        )
    }
    /// Selects pin row `row` (kept inside the list), so the next refresh keeps it.
    pub fn select_pin(&self, row: usize) {
        let pins = self.h(PIN);
        // SAFETY: synchronous query of our own combo box.
        let count = unsafe { SendMessageW(pins, CB_GETCOUNT, None, None) }.0;
        select(
            pins,
            Some(clamp_selection(row as isize, count.max(0) as usize)),
        );
        self.pin_buttons();
    }
    /// A pin to move: from where, to where.
    pub fn take_move(&mut self) -> Option<(usize, usize)> {
        self.move_pin.take()
    }
    /// A move button: the chosen pin one place on.
    pub(super) fn step_pin(&mut self, later: bool) {
        if let Some(from) = chosen_row(self.h(PIN)) {
            let to = if later {
                from + 1
            } else {
                from.saturating_sub(1)
            };
            self.move_pin = Some((from, to));
        }
    }
    /// A pin's picture was let go: on itself it is chosen, elsewhere it moves there.
    pub(super) fn drag_pin(&mut self, from: usize, to: usize) -> Result<()> {
        // SAFETY: a scalar query of our own child.
        if !unsafe { IsWindowEnabled(self.h(PIN)) }.as_bool() {
            return Ok(());
        }
        self.select_pin(from);
        if from != to {
            self.move_pin = Some((from, to));
        }
        self.layout()
    }
    /// Fills the hidden-apps list; nothing to show until an app is hidden.
    pub fn set_hidden(&self, names: &[String]) {
        let list = self.h(HIDDEN);
        // SAFETY: synchronous string copies to our own native combo box.
        unsafe {
            SendMessageW(list, CB_RESETCONTENT, None, None);
        }
        for name in names {
            add_row(list, name);
        }
        if names.is_empty() {
            add_row(list, "Nothing hidden");
        }
        select(list, Some(0));
        for id in [HIDDEN, SHOW] {
            // SAFETY: our own live child controls.
            let _ = unsafe { EnableWindow(self.h(id), !names.is_empty()) };
        }
    }
    pub fn take_show(&mut self) -> Option<usize> {
        self.show_hidden.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_picture_moves_that_pin_and_a_click_chooses_it() {
        let cells = cells(9, (0, 400), 0, 1.0);
        assert_eq!((cells[7].left, cells[7].top), (7 * 48, 0));
        assert_eq!((cells[8].left, cells[8].top), (0, 48), "the next row");

        let mut window = window_tests::sample(880, 900);
        let names = ["Files", "Paint", "Notes"].map(|name| (name.to_owned(), None));
        window.set_pins(names.to_vec(), 0);
        window.drag_pin(2, 0).expect("moves");
        assert_eq!(window.take_move(), Some((2, 0)));
        window.drag_pin(1, 1).expect("chooses");
        assert_eq!(window.take_move(), None);
        assert_eq!(window.pin_selection(), 1);
        window.step_pin(true);
        assert_eq!(window.take_move(), Some((1, 2)));
    }
}
