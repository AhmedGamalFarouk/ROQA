//! The reminder box: one line of plain words ("in 20 min stretch", "at 17:30 call mum") in a small modeless
//! dialog like the window picker, because the notch never takes keyboard focus. Enter or Set sets it. It wears the
//! Settings look: a filled capsule field and capsule buttons, Cancel then Set at the right.

use crate::{
    dialog::{ACTION, CLOSE, RELAYOUT, control, dialog_proc, empty_dialog, wide},
    layout::Bounds,
    picker_font::PickerFont,
    prayer_os, remind,
    settings::Settings,
    settings_window::Look,
};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{HDC, InvalidateRect},
        UI::{
            Controls::{
                CDDS_PREPAINT, CDRF_SKIPDEFAULT, EM_SETLIMITTEXT, NM_CUSTOMDRAW, NMCUSTOMDRAW,
                NMHDR,
            },
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetFocus, SetFocus, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

const LINE: usize = 100;
const STATUS: usize = 102;
const SET: usize = 1;

thread_local! {
    /// The open box's look and its field capsule (client pixels), for its dialog procedure.
    static LOOK: RefCell<Option<(Look, RECT)>> = const { RefCell::new(None) };
}

/// Where each part goes in a `width` x `height` client, in pixels from `px` (DIPs): label, field capsule, status,
/// Cancel, Set. 16 round the edge, 8 between the field and the hint, the buttons right-aligned 8 apart.
fn places(width: i32, height: i32, px: impl Fn(f64) -> i32) -> [RECT; 5] {
    let rect = |left, top, w, h| RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    };
    let (margin, line, button) = (px(16.0), px(32.0), px(100.0));
    let inner = (width - margin * 2).max(1);
    let field = margin + px(28.0);
    let buttons = height - margin - line;
    let set = width - margin - button;
    [
        rect(margin, margin, inner, px(20.0)),
        rect(margin, field, inner, line),
        rect(margin, field + line + px(8.0), inner, px(20.0)),
        rect(set - px(8.0) - button, buttons, button, line),
        rect(set, buttons, button, line),
    ]
}

/// The box's dialog procedure: the Settings surface, field, inks and buttons; everything else is the shared one.
unsafe extern "system" fn remind_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let handled = LOOK.with(|cell| {
        let guard = cell.try_borrow().ok()?;
        let (look, field) = guard.as_ref()?;
        match message {
            WM_ERASEBKGND => {
                let mut client = RECT::default();
                // SAFETY: our own live dialog; the DC is the one this message carries.
                unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
                // SAFETY: scalar queries of our own field's edit.
                let focused = unsafe {
                    let edit = GetDlgItem(Some(hwnd), LINE as i32).ok()?;
                    GetFocus() == edit
                        && SendMessageW(edit, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS
                            == 0
                };
                look.back(HDC(wparam.0 as *mut _), client, *field, focused);
                Some(1)
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
                // SAFETY: scalar query of the child this message names.
                let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut _)) } as usize;
                let edit = message == WM_CTLCOLOREDIT;
                Some(look.ink(HDC(wparam.0 as *mut _), edit, id == STATUS))
            }
            WM_NOTIFY => {
                // SAFETY: for WM_NOTIFY lparam is an NMHDR that lives through this call; only a custom-draw
                // notification (checked first) is an NMCUSTOMDRAW, and only buttons send one here.
                if unsafe { (*(lparam.0 as *const NMHDR)).code } != NM_CUSTOMDRAW {
                    return None;
                }
                // SAFETY: the code says this is an NMCUSTOMDRAW.
                let note = unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) };
                if note.dwDrawStage != CDDS_PREPAINT {
                    return None;
                }
                look.push(note, note.hdr.idFrom == SET);
                // SAFETY: the result of this notification (DWLP_MSGRESULT, offset 0), on our own dialog.
                unsafe {
                    SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(0), CDRF_SKIPDEFAULT as isize)
                };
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

pub struct RemindBox {
    window: HWND,
    label: HWND,
    line: HWND,
    status: HWND,
    close: HWND,
    set: HWND,
    font: Option<PickerFont>,
    /// The work area of the monitor it centres on.
    work: Bounds,
    closed: bool,
    /// The Unix day number the reminder is for (the Calendar's Remind me); none is the plain box. Kept as a day, not
    /// a count from today, so a box left open past midnight still lands on the day it was opened for.
    day: Option<i64>,
    /// The reminder just set: seconds from now and its label; the host takes it once.
    made: Option<(u64, String)>,
}

impl RemindBox {
    pub fn create(work: Bounds, day: Option<i64>, settings: &Settings) -> Result<Self> {
        let (prompt, hint) = if day.is_none() {
            (
                "Say when, then what",
                "In 20 min stretch. At 17:30 call mum.",
            )
        } else {
            ("What time, then what", "At 9:00 call mum.")
        };
        // The look's font and scale are set by the first layout.
        let look = Look::new(settings, Default::default(), 1.0);
        LOOK.with(|cell| cell.replace(Some((look, RECT::default()))));
        let window = empty_dialog(300, 120, Some(remind_proc), WINDOW_EX_STYLE(0))?;
        let text =
            |class, title, id, style, extended| control(window, class, title, id, style, extended);
        let none = WINDOW_EX_STYLE(0);
        let mut made = Self {
            window,
            label: text(w!("Static"), prompt, 99, 0, none)?,
            line: text(w!("Edit"), "", LINE, ES_AUTOHSCROLL as u32, none)?,
            status: text(w!("Static"), hint, STATUS, 0, none)?,
            close: text(w!("Button"), "Cancel", CLOSE, 0, none)?,
            set: text(w!("Button"), "Set", SET, BS_DEFPUSHBUTTON as u32, none)?,
            font: None,
            work,
            closed: false,
            day,
            made: None,
        };
        made.relayout()?;
        // SAFETY: an explicit user click; Windows keeps its normal foreground rules, so focus is only
        // moved when the foreground was granted.
        unsafe {
            SetWindowTextW(window, w!("ROQA reminder"))?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            if SetForegroundWindow(window).as_bool() {
                SetFocus(Some(made.line))?;
            }
        }
        Ok(made)
    }

    /// Handles this box's messages; true when `message` was its own.
    pub fn message(&mut self, message: &MSG) -> Result<bool> {
        if message.hwnd == self.line && message.message == WM_KEYDOWN {
            match VIRTUAL_KEY(message.wParam.0 as u16) {
                VK_RETURN => self.submit(),
                VK_ESCAPE => self.closed = true,
                _ => return Ok(false),
            }
            return Ok(true);
        }
        if message.hwnd != self.window {
            return Ok(false);
        }
        match message.message {
            ACTION => match message.wParam.0 & 0xffff {
                SET => self.submit(),
                CLOSE => self.closed = true,
                // The field's capsule wears the focus ring: repaint it when the edit gains or loses focus.
                LINE => {
                    // SAFETY: a repaint of our own live dialog.
                    let _ = unsafe { InvalidateRect(Some(self.window), None, true) };
                }
                _ => {}
            },
            RELAYOUT => self.relayout()?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn submit(&mut self) {
        let mut text = [0u16; 129];
        // SAFETY: our own edit control; Windows writes at most the slice's length.
        let length = unsafe { GetWindowTextW(self.line, &mut text) }.max(0) as usize;
        let line = String::from_utf16_lossy(&text[..length]);
        let secs = prayer_os::local_now().secs as u32;
        let made = match self.day {
            None => remind::parse(&line, secs),
            Some(day) => {
                let today = crate::prayer_tab::day_number(prayer_os::local_now().ymd);
                u64::try_from(day - today)
                    .ok()
                    .and_then(|days| remind::on_day(&line, secs, days))
            }
        };
        match made {
            Some(made) => {
                self.made = Some(made);
                self.closed = true;
            }
            None => {
                let hint = wide(if self.day.is_none() {
                    "Try: in 20 min stretch"
                } else {
                    "Try: at 9:00 call mum"
                });
                // SAFETY: our own static control; the terminated text is copied by the call.
                unsafe {
                    let _ = SetWindowTextW(self.status, PCWSTR(hint.as_ptr()));
                }
            }
        }
    }

    /// The reminder the box made, once.
    pub fn take(&mut self) -> Option<(u64, String)> {
        self.made.take()
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    fn relayout(&mut self) -> Result<()> {
        let work = self.work;
        // SAFETY: the owned dialog is live.
        let dpi = unsafe { GetDpiForWindow(self.window) }.max(96);
        let font = PickerFont::create(dpi, 1.0)?;
        let px = |value: f64| (value * font.scale).round() as i32;
        let (width, height) = (px(400.0).min(work.width), px(200.0).min(work.height));
        let children = [self.label, self.line, self.status, self.close, self.set];
        // SAFETY: only the owned dialog and its children are touched; resizing never activates.
        unsafe {
            for child in children {
                SendMessageW(
                    child,
                    WM_SETFONT,
                    Some(WPARAM(font.handle.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            SetWindowPos(
                self.window,
                None,
                work.x + (work.width - width) / 2,
                work.y + (work.height - height) / 2,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
            let mut client = RECT::default();
            GetClientRect(self.window, &mut client)?;
            let [label, field, status, close, set] = places(client.right, client.bottom, px);
            // The edit sits inside its capsule, inset as Settings' search box is.
            let line = RECT {
                left: field.left + px(10.0),
                top: field.top + px(6.0),
                right: field.right - px(10.0),
                bottom: field.bottom - px(5.0),
            };
            for (child, r) in [
                (self.label, label),
                (self.line, line),
                (self.status, status),
                (self.close, close),
                (self.set, set),
            ] {
                SetWindowPos(
                    child,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )?;
            }
            LOOK.with(|cell| {
                if let Some((look, place)) = cell.borrow_mut().as_mut() {
                    look.resize(font.handle, font.scale);
                    *place = field;
                }
            });
            let _ = InvalidateRect(Some(self.window), None, true);
            SendMessageW(
                self.line,
                EM_SETLIMITTEXT,
                Some(WPARAM(128)),
                Some(LPARAM(0)),
            );
        }
        self.font = Some(font);
        Ok(())
    }
}

impl Drop for RemindBox {
    fn drop(&mut self) {
        // SAFETY: sole owner; destroying the parent destroys the children before the font drops.
        unsafe {
            if let Err(error) = DestroyWindow(self.window) {
                eprintln!("Reminder box cleanup: {error}");
            }
        }
        LOOK.with(|cell| cell.replace(None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_sit_on_the_spacing_grid() {
        let [label, field, status, close, set] = places(384, 161, |v| v as i32);
        assert_eq!((label.left, label.top, label.bottom), (16, 16, 36));
        assert_eq!((field.top, field.bottom, field.right), (44, 76, 368));
        // The hint is one line, 8 under the field.
        assert_eq!((status.top, status.bottom), (84, 104));
        // Cancel then Set, right-aligned on the 16 margin, 8 apart, both 32 high.
        assert_eq!(set.right, 384 - 16);
        assert_eq!(set.left - close.right, 8);
        assert_eq!(
            (close.bottom - close.top, set.bottom, set.top),
            (32, 145, 113)
        );
        assert!(status.bottom <= set.top);
    }
}
