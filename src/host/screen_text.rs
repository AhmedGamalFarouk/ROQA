//! Copy text from the screen (`ocr.rs`): the picker's start, mouse messages, frames and the worker's answer.
//! One `impl Desktop` block; the methods are `pub(super)` so the host reaches them.

use super::*;
use crate::ocr;
use windows::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_ESCAPE},
        WindowsAndMessaging::GetCursorPos,
    },
};

impl Desktop {
    /// Opens the picker over the monitor under the pointer, from the quick links (`owner` is the dock it was
    /// opened from) or the shortcut (`None`). The picture is taken before the overlay shows.
    pub(super) fn start_screen_text(&mut self, owner: Option<HWND>) {
        if self.snip.is_some() || ocr::busy() {
            return;
        }
        let mut pointer = POINT::default();
        // SAFETY: fills a local point.
        let _ = unsafe { GetCursorPos(&mut pointer) };
        let on = |m: &&Monitor| {
            let r = m.rect;
            (r.x..r.x + r.width).contains(&pointer.x) && (r.y..r.y + r.height).contains(&pointer.y)
        };
        let Some(monitor) = self.monitors.iter().find(on).or(self.monitors.first()) else {
            return;
        };
        let (rect, dpi) = (monitor.rect, monitor.dpi);
        let opened = ocr::capture(rect)
            .and_then(|still| ocr::Snip::open(rect, dpi, self.palette, owner, still).ok());
        match opened {
            Some(snip) => {
                // Esc has no window to go to (the overlay never takes focus): a hotkey for as long as it is open.
                // SAFETY: a thread-bound hotkey with scalar arguments, released in `close_screen_text`.
                let _ = unsafe { RegisterHotKey(None, ocr::ESC, MOD_NOREPEAT, VK_ESCAPE.0.into()) };
                self.snip = Some(snip);
            }
            None => self.say_screen_text(ocr::Outcome::Failed.line()),
        }
    }

    /// Closes the picker on every path: the still goes with it.
    pub(super) fn close_screen_text(&mut self) {
        if self.snip.take().is_some() {
            // SAFETY: releases the hotkey made in `start_screen_text`.
            let _ = unsafe { UnregisterHotKey(None, ocr::ESC) };
        }
    }

    fn say_screen_text(&mut self, text: String) {
        if self
            .power
            .announce(text, Instant::now(), ocr::HOLD, power::Extra::None)
        {
            self.open_notches();
            self.request_notches(Repaint::Full, |_| true);
        }
    }

    /// The picker's own mouse messages; true when one was.
    pub(super) fn screen_text_message(&mut self, message: &MSG) -> bool {
        let Some(snip) = &mut self.snip else {
            return false;
        };
        match snip.message(message) {
            None => false,
            Some(ocr::Event::None) => true,
            Some(ocr::Event::Cancel) => {
                self.close_screen_text();
                true
            }
            Some(ocr::Event::Read) => {
                // SAFETY: a scalar thread id query.
                let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
                if !snip.selected().is_some_and(|still| ocr::read(host, still)) {
                    self.close_screen_text();
                    self.say_screen_text(ocr::Outcome::Failed.line());
                }
                true
            }
        }
    }

    /// One pass: the picker's frame, then a finished read (put on the clipboard, said on the notches).
    pub(super) fn refresh_screen_text(&mut self, now: Instant) -> Result<bool> {
        let running = match &mut self.snip {
            Some(snip) => snip.frame(now)?,
            None => false,
        };
        if let Some(outcome) = ocr::answer() {
            // A read whose picker was cancelled meanwhile is dropped: nothing is copied and nothing is said.
            if self.snip.as_ref().is_some_and(ocr::Snip::reading) {
                self.close_screen_text();
                let said = match &outcome {
                    ocr::Outcome::Text(text) if !crate::clipboard_os::write(self.wake.0, text) => {
                        ocr::Outcome::Failed.line()
                    }
                    other => other.line(),
                };
                self.say_screen_text(said);
            }
        }
        Ok(running)
    }
}
