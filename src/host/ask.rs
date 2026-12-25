//! The small box's host half (`ask_box.rs`): opening it with its question, and doing what it was told.

use super::*;
use crate::ask_box::{Answer, Ask};

impl Desktop {
    /// Opens the box with this question, in place of one still open. Asked from Settings, it opens where that is.
    pub(super) fn open_ask(&mut self, ask: Ask) {
        self.ask_box = None; // first: the two would draw with one look
        let settings = self.settings_window.as_ref();
        // SAFETY: a scalar query of the foreground window.
        let front = |window: &HWND| unsafe { GetForegroundWindow() } == *window;
        match self
            .dialog_work_area()
            .map(
                |work| match settings.map(SettingsWindow::owner_hwnd).filter(front) {
                    Some(window) => crate::dialog::home(window, true, work).0,
                    None => work,
                },
            )
            .and_then(|work| AskBox::create(work, ask, &self.settings))
        {
            Ok(window) => self.ask_box = Some(window),
            Err(error) => eprintln!("Ask box: {error}"),
        }
    }

    /// Hands the box its messages; true when `message` was its own.
    pub(super) fn ask_message(&mut self, message: &MSG) -> Result<bool> {
        let Some(window) = &mut self.ask_box else {
            return Ok(false);
        };
        if !window.message(message)? {
            return Ok(false);
        }
        let told = window.take();
        if window.closed() {
            self.ask_box = None;
        }
        match told {
            Some(Answer::Remind(delay, label)) => self.set_reminder(delay, label),
            Some(Answer::Timer(seconds)) => {
                let status = self.start_timer(seconds);
                if status != TIMER_STARTED {
                    self.show_notice(status, Instant::now());
                }
            }
            Some(Answer::City(place)) => self.choose_city(place)?,
            Some(Answer::Online(city)) => {
                self.find_place(|s| (s.city, s.detect) = (city, false))?
            }
            None => {}
        }
        Ok(true)
    }
}
