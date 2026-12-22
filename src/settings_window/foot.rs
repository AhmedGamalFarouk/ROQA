//! The footer's taskbar slot (`cook/design/desktop-safety.md`): the "Keep this desktop?" trial with Restore and
//! Keep, the way back a second launch offers, and their outcome lines. Also the "Hide Windows taskbar" caption
//! and the Displays note, which follows the host's `Bar`. Nothing here keeps time: the host
//! sends each new second.

use super::*;

pub(super) const RESTORE: usize = 93;
pub(super) const ACT: usize = 94;

/// What the footer carries besides its status line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Foot {
    #[default]
    Plain,
    /// A trial with this many whole seconds left.
    Trial(u64),
    /// A second launch while the taskbar is hidden.
    Hidden,
    /// A second launch while ROQA (and so the pause) hides itself.
    Paused,
    SaveFailed,
    /// Windows did not show the taskbar again.
    NotShown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootAction {
    Restore,
    Keep,
    ShowTaskbar,
    ShowRoqa,
    TryAgain,
    Quit,
}

/// The taskbar switch's state as the host sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bar {
    #[default]
    Normal,
    /// On, but back for now: ROQA has no screen or is hidden.
    Paused,
    /// The crash watcher would not start: Windows was left alone.
    Failed,
}

pub(super) const CAPTION: &str = "On every display while ROQA shows.";

impl Bar {
    pub(super) fn caption(self) -> &'static str {
        match self {
            Self::Normal => CAPTION,
            Self::Paused => "Back until ROQA shows again.",
            Self::Failed => "Couldn’t hide it safely. Taskbar stays.",
        }
    }
}

impl Foot {
    /// The two status lines, or `None` to leave the line as it is.
    fn status(self) -> Option<String> {
        Some(match self {
            Self::Plain => return None,
            Self::Trial(1) => "Keep this desktop?\nWindows returns in 1 second.".into(),
            Self::Trial(left) => format!("Keep this desktop?\nWindows returns in {left} seconds."),
            Self::Hidden => "Taskbar is hidden.\nBring it back any time.".into(),
            Self::Paused => "ROQA is hidden.\nYour taskbar is back for now.".into(),
            Self::SaveFailed => "Back for now.\nCouldn’t save the change.".into(),
            Self::NotShown => "Taskbar still hidden.\nQuitting ROQA brings it back.".into(),
        })
    }
    /// The rightmost button: its words and what it does.
    fn act(self) -> Option<(&'static str, FootAction)> {
        Some(match self {
            Self::Plain => return None,
            Self::Trial(_) => ("Keep", FootAction::Keep),
            Self::Hidden => ("Show taskbar", FootAction::ShowTaskbar),
            Self::Paused => ("Show ROQA", FootAction::ShowRoqa),
            Self::SaveFailed => ("Try again", FootAction::TryAgain),
            Self::NotShown => ("Quit ROQA", FootAction::Quit),
        })
    }
    fn trial(self) -> bool {
        matches!(self, Self::Trial(_))
    }
}

#[derive(Default)]
pub(super) struct Footer {
    foot: Foot,
    action: Option<FootAction>,
    pub restore: HWND,
    pub act: HWND,
    /// Saves fail, or there is no file to save to.
    unsaved: bool,
    pub bar: Bar,
    /// The taskbar state the page was last laid out for (bar, switch, displays off).
    laid: Option<(Bar, bool, Vec<String>)>,
}

impl Footer {
    /// The status line with nothing else to say.
    pub fn idle(&self) -> &'static str {
        if self.unsaved {
            "Changes aren't being saved."
        } else {
            DEFAULT_STATUS
        }
    }
}

impl SettingsWindow {
    /// Changes do not reach the disk: the line says so at once, and again whenever it has nothing else to say.
    pub fn set_unsaved(&mut self, unsaved: bool) {
        if self.footer.unsaved == unsaved {
            return;
        }
        let idle = text(self.status, 128) == self.footer.idle();
        self.footer.unsaved = unsaved;
        if (unsaved || idle) && self.footer.foot == Foot::Plain {
            let _ = self.say("");
        }
    }

    pub(super) fn build_foot(&mut self) -> Result<()> {
        let style = WS_CLIPSIBLINGS.0 | BS_OWNERDRAW as u32;
        let flat = WINDOW_EX_STYLE(0);
        self.footer.restore = control(self.window, w!("Button"), "Restore", RESTORE, style, flat)?;
        self.footer.act = control(self.window, w!("Button"), "", ACT, style, flat)?;
        Ok(())
    }

    pub(super) fn is_foot(&self, h: HWND) -> bool {
        h == self.footer.restore || h == self.footer.act
    }

    /// Places the status line and the footer's buttons: Close alone, or Restore and Keep, or Close and an
    /// action, the action rightmost.
    pub(super) fn place_foot(&self) -> Result<()> {
        let scale = self.font.as_ref().map_or(1.0, |font| font.scale);
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        let (frame, foot) = (&self.frame, self.footer.foot);
        let (mut status, mut close) = (frame.status, frame.close);
        let (mut restore, mut act) = (RECT::default(), RECT::default());
        if foot.act().is_some() {
            let wide = if foot.trial() { 84 } else { 112 };
            act = RECT {
                left: frame.close.right - px(wide),
                ..frame.close
            };
            let second = RECT {
                left: act.left - px(92),
                right: act.left - px(8),
                ..frame.close
            };
            if foot.trial() {
                restore = second;
            } else {
                close = second;
            }
            if frame.status.bottom > frame.close.top {
                status.right = status.right.min(second.left - px(8));
            }
        }
        if foot == Foot::Plain
            && status.right - status.left >= px(180)
            && text(self.status, 128) == self.footer.idle()
        {
            status.top = (status.top + status.bottom - px(20)) / 2;
        }
        // SAFETY: our own live children, moved and shown or hidden.
        unsafe {
            for (h, r) in [
                (self.status, status),
                (self.close, close),
                (self.footer.restore, restore),
                (self.footer.act, act),
            ] {
                let shown = r != RECT::default() && !(h == self.close && foot.trial());
                if shown {
                    SetWindowPos(
                        h,
                        None,
                        r.left,
                        r.top,
                        (r.right - r.left).max(1),
                        (r.bottom - r.top).max(1),
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )?;
                }
                let _ = ShowWindow(h, if shown { SW_SHOWNA } else { SW_HIDE });
            }
        }
        Ok(())
    }

    /// The host's footer state. A new trial takes the focus to Restore; leaving one returns it to the switch.
    pub fn set_foot(&mut self, foot: Foot) {
        let before = self.footer.foot;
        self.footer.foot = foot;
        match foot.status() {
            Some(status) if text(self.status, 128) != status => {
                let _ = set_text(self.status, &status);
            }
            None if before != Foot::Plain => {
                let _ = self.say("");
            }
            _ => {}
        }
        if before.act() == foot.act() && before.trial() == foot.trial() {
            return;
        }
        if let Some((words, _)) = foot.act() {
            let _ = set_text(self.footer.act, words);
        }
        let _ = self.place_foot();
        // SAFETY: focus moves within our own live window.
        unsafe {
            if foot.trial() && !before.trial() {
                let _ = SetFocus(Some(self.footer.restore));
            }
        }
        if before.trial() && !foot.trial() {
            self.focus_taskbar_row();
        }
    }

    /// A second launch: the footer's action takes the focus.
    pub fn focus_foot(&self) {
        // SAFETY: focus moves within our own live window.
        unsafe {
            let _ = SetForegroundWindow(self.window);
            let _ = SetFocus(Some(if self.footer.foot.trial() {
                self.footer.restore
            } else {
                self.footer.act
            }));
        }
    }

    pub fn focus_taskbar_row(&self) {
        if let Some(item) = self
            .items
            .iter()
            .find(|i| i.id == HIDE_TASKBAR && usize::from(i.page) == self.page)
        {
            // SAFETY: focus moves within our own live window.
            let _ = unsafe { SetFocus(Some(item.h)) };
        }
    }

    pub fn take_foot(&mut self) -> Option<FootAction> {
        self.footer.action.take()
    }

    pub(super) fn foot_click(&mut self, id: usize) {
        self.footer.action = if id == RESTORE {
            Some(FootAction::Restore)
        } else {
            self.footer.foot.act().map(|(_, action)| action)
        };
    }

    /// Escape during a trial is Restore, never Close.
    pub(super) fn foot_escape(&mut self) -> bool {
        let trial = self.footer.foot.trial();
        if trial {
            self.footer.action = Some(FootAction::Restore);
        }
        trial
    }

    /// The host put the switch back (a trial ended, or "Show taskbar").
    pub fn set_hide_taskbar(&mut self, on: bool) {
        self.current.hide_taskbar = on;
        self.show(&self.current);
    }

    /// The switch's caption and the Displays note follow the taskbar state.
    pub fn set_bar(&mut self, bar: Bar) {
        self.footer.bar = bar;
        let laid = (
            bar,
            self.current.hide_taskbar,
            self.current.off_monitors.clone(),
        );
        if self.footer.laid.as_ref() == Some(&laid) {
            return;
        }
        self.footer.laid = Some(laid);
        if let Some(item) = self.items.iter().find(|i| i.id == HIDE_TASKBAR) {
            let _ = set_text(item.cap, bar.caption());
        }
        let _ = self.layout();
    }

    /// Windows hides the taskbar now: on, and neither paused nor refused.
    pub(super) fn taskbar_hidden(&self) -> bool {
        self.current.hide_taskbar && self.footer.bar == Bar::Normal
    }

    /// The display Settings shows on, or `None` while it is hidden, minimized or off every display.
    pub fn shown_on(&self, monitors: &[Monitor]) -> Option<String> {
        let mut r = RECT::default();
        // SAFETY: scalar queries of our own live window.
        unsafe {
            if !IsWindowVisible(self.window).as_bool() || IsIconic(self.window).as_bool() {
                return None;
            }
            GetWindowRect(self.window, &mut r).ok()?;
        }
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        monitors
            .iter()
            .find(|m| {
                (m.rect.x..m.rect.x + m.rect.width).contains(&x)
                    && (m.rect.y..m.rect.y + m.rect.height).contains(&y)
            })
            .map(|m| m.device.clone())
    }

    /// An open window left off every display moves into `work`, same size, clamped to fit.
    pub(super) fn bring_into(&self, work: Bounds) {
        if self.shown_on(&self.monitors).is_some() {
            return;
        }
        let mut r = RECT::default();
        // SAFETY: our own live window, moved without activation.
        unsafe {
            if GetWindowRect(self.window, &mut r).is_err() {
                return;
            }
            let width = (r.right - r.left).min(work.width);
            let height = (r.bottom - r.top).min(work.height);
            let _ = SetWindowPos(
                self.window,
                None,
                work.x + (work.width - width) / 2,
                work.y + (work.height - height) / 2,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_footer_copy_is_brief_and_the_last_second_is_singular() {
        assert_eq!(
            Foot::Trial(15).status().unwrap(),
            "Keep this desktop?\nWindows returns in 15 seconds."
        );
        assert!(Foot::Trial(1).status().unwrap().ends_with("in 1 second."));
        assert_eq!(Foot::Trial(3).act().unwrap().1, FootAction::Keep);
        assert_eq!(Foot::Hidden.act().unwrap().0, "Show taskbar");
        assert!(Foot::Plain.status().is_none() && Foot::Plain.act().is_none());
        let lines = [
            Foot::Hidden,
            Foot::Paused,
            Foot::SaveFailed,
            Foot::NotShown,
            Foot::Trial(15),
        ]
        .into_iter()
        .flat_map(|foot| {
            foot.status()
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .chain([Bar::Normal, Bar::Paused, Bar::Failed].map(|bar| bar.caption().to_owned()));
        for line in lines {
            assert!(line.split_whitespace().count() <= 7, "{line}");
            assert!(!line.contains('!') && !line.contains('—'), "{line}");
        }
    }
}
