//! Native shell popups share the host's WinEvent stream; only requested, identified windows hold a surface.
mod chevron;
use crate::{dock, layout::Bounds, taskbar, window_model::WindowKey, window_source};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
const OPEN_WAIT: Duration = Duration::from_secs(2);
const PRESS_DELAY: Duration = Duration::from_millis(250);

use windows::Win32::{
    Foundation::{HWND, RECT},
    System::SystemInformation::GetTickCount,
    UI::{
        Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_B, VK_ESCAPE, VK_LWIN, VK_N, VK_S},
        WindowsAndMessaging::*,
    },
};

/// An anchored interaction cannot be opened without its originating surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner(pub HWND);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Start,
    Tray,
    Search,
    /// The notification panel.
    Notices,
}
impl Kind {
    fn keys(self) -> &'static [VIRTUAL_KEY] {
        match self {
            Self::Start => &[VK_LWIN],
            Self::Tray => &[VK_LWIN, VK_B],
            Self::Search => &[VK_LWIN, VK_S],
            Self::Notices => &[VK_LWIN, VK_N],
        }
    }
    /// Whether `event` can be the panel appearing. Windows shows the notification panel's window once and from then on
    /// only uncloaks it (seen on Windows 11).
    fn appears(self, event: u32) -> bool {
        event == EVENT_OBJECT_SHOW || (self == Self::Notices && event == EVENT_OBJECT_UNCLOAKED)
    }
    fn class(self) -> &'static str {
        match self {
            Self::Tray => "TopLevelWindowForOverflowXamlIsland",
            Self::Start | Self::Search | Self::Notices => "Windows.UI.Core.CoreWindow",
        }
    }
    fn matches(self, class: &str, executable: &str) -> bool {
        let name = executable.rsplit('\\').next().unwrap_or(executable);
        class == self.class()
            && name
                == match self {
                    Self::Tray => "explorer.exe",
                    Self::Start => "startmenuexperiencehost.exe",
                    Self::Search => "searchhost.exe",
                    Self::Notices => "shellexperiencehost.exe",
                }
    }
}
#[derive(Clone, Copy)]
struct Event {
    kind: u32,
    window: HWND,
    time: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Capture {
    Off,
    Listening,
    OpeningTray,
}
thread_local! {
    static CAPTURE: Cell<Capture> = const { Cell::new(Capture::Off) };
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static OVERFLOW: Cell<bool> = const { Cell::new(false) };
}
/// Called by the existing catalog hook on the UI thread. No window queries inside the callback.
pub fn event(kind: u32, window: HWND, time: u32) {
    if CAPTURE.get() != Capture::Off {
        EVENTS.with_borrow_mut(|events| {
            if events.len() < 256 {
                events.push(Event { kind, window, time });
            } else {
                OVERFLOW.set(true);
            }
        });
    }
}

pub(crate) fn tray_opening() -> bool {
    CAPTURE.get() == Capture::OpeningTray
}

fn set_capture(next: Capture) {
    if CAPTURE.replace(next) == Capture::OpeningTray && next != Capture::OpeningTray {
        taskbar::hide_again();
    }
}

struct Request {
    owner: Owner,
    kind: Kind,
    since: u32,
    due: Option<Instant>,
    window: Option<WindowKey>,
    tray_entered: bool,
    /// When to press the arrow: a beat after the taskbar gets focus, so it has settled.
    press_at: Option<Instant>,
    anchor: (i32, i32),
    work: Bounds,
}
#[derive(Debug, PartialEq, Eq)]
enum Transition {
    None,
    Focus,
    Visible,
    Moved,
    Closed,
}
impl Request {
    fn current(&self, event: Event) -> bool {
        let elapsed = event.time.wrapping_sub(self.since);
        elapsed <= i32::MAX as u32
            && (self.window.is_some() || elapsed <= OPEN_WAIT.as_millis() as u32)
    }
    fn observe(&mut self, event: Event, candidate: Option<WindowKey>) -> Transition {
        if !self.current(event) {
            return Transition::None;
        }
        if event.kind == EVENT_SYSTEM_FOREGROUND {
            return Transition::Focus;
        }
        if let Some(key) = self.window {
            if event.window.0 as usize == key.handle && event.kind == EVENT_OBJECT_LOCATIONCHANGE {
                return Transition::Moved;
            }
            return if event.window.0 as usize == key.handle
                && matches!(
                    event.kind,
                    EVENT_OBJECT_HIDE
                        | EVENT_OBJECT_DESTROY
                        | EVENT_OBJECT_CLOAKED
                        | EVENT_SYSTEM_MENUPOPUPEND
                ) {
                Transition::Closed
            } else {
                Transition::None
            };
        }
        if self.kind.appears(event.kind)
            && let Some(key) = candidate
        {
            self.window = Some(key);
            self.due = None;
            return Transition::Visible;
        }
        Transition::None
    }
}
#[derive(Default)]
pub struct Native {
    request: Option<Request>,
    location: Option<crate::window_catalog::Hook>,
}
impl Native {
    pub fn open(&mut self, owner: Owner, kind: Kind, anchor: (i32, i32), work: Bounds) -> bool {
        // SAFETY: scalar monotonic tick query, same time base as WinEvent's timestamp.
        let since = unsafe { GetTickCount() };
        if !self.begin(Request {
            owner,
            kind,
            since,
            due: Some(Instant::now() + OPEN_WAIT),
            window: None,
            tray_entered: false,
            press_at: None,
            anchor,
            work,
        }) {
            return false;
        }
        if !dock::send_keys(kind.keys()) {
            self.cancel();
            return false;
        }
        // Win+B may have completed synchronously; otherwise its foreground event advances the request.
        self.tray_focus();
        true
    }
    fn begin(&mut self, request: Request) -> bool {
        // Keep the first interaction; a concurrent click must not steal its owner or events.
        if self.request.is_some() {
            return false;
        }
        EVENTS.with_borrow_mut(Vec::clear);
        OVERFLOW.set(false);
        set_capture(if request.kind == Kind::Tray {
            Capture::OpeningTray
        } else {
            Capture::Listening
        });
        self.request = Some(request);
        true
    }
    pub fn owner(&self) -> Option<Owner> {
        self.request.as_ref().map(|r| r.owner)
    }
    /// The panel `owner` opened as `kind`, once it shows (not while it is still opening).
    fn shown(&self, owner: Owner, kind: Kind) -> Option<WindowKey> {
        self.request
            .as_ref()
            .filter(|r| r.owner == owner && r.kind == kind)
            .and_then(|r| r.window)
    }
    /// A second click on the button whose panel shows: true when it does, and Esc closes it if it holds the
    /// foreground, the panel's own close. Its hide event then releases the request like any dismissal.
    pub fn close_shown(&self, owner: Owner, kind: Kind) -> bool {
        let Some(window) = self.shown(owner, kind) else {
            return false;
        };
        // SAFETY: scalar foreground query; the key goes only to the panel that is in front.
        if unsafe { GetForegroundWindow() }.0 as usize == window.handle
            && !dock::send_keys(&[VK_ESCAPE])
        {
            eprintln!("Shell popup: Windows refused the Esc key");
        }
        true
    }
    pub fn cancel(&mut self) {
        self.request = None;
        self.location = None;
        EVENTS.with_borrow_mut(Vec::clear);
        set_capture(Capture::Off);
    }
    pub fn refresh(&mut self, now: Instant) -> Option<Instant> {
        let events = EVENTS.with_borrow_mut(std::mem::take);
        if OVERFLOW.replace(false) {
            eprintln!("Shell popup: event queue overflow; releasing owner");
            self.cancel();
        }
        for event in events {
            self.observe(event);
        }
        if self
            .request
            .as_ref()
            .is_some_and(|r| r.due.is_some_and(|due| now >= due))
        {
            eprintln!("Shell popup: did not appear; releasing owner");
            self.cancel();
        }
        if let Some(r) = self.request.as_mut()
            && r.press_at.is_some_and(|at| now >= at)
        {
            r.press_at = None;
            // SAFETY: scalar foreground query; the arrow is pressed only if the real taskbar still holds focus.
            if taskbar::is_taskbar(unsafe { GetForegroundWindow() }) {
                chevron::press();
            }
        }
        self.request
            .as_ref()
            .and_then(|r| [r.due, r.press_at].into_iter().flatten().min())
    }
    /// True once when the taskbar had no hidden-icons arrow: the request ends and Windows' focus leaves the taskbar.
    pub fn no_hidden_icons(&mut self) -> bool {
        if !chevron::failed() || self.request.as_ref().is_none_or(|r| r.kind != Kind::Tray) {
            return false;
        }
        // SAFETY: scalar foreground query; Esc goes only to the taskbar this request focused.
        if taskbar::is_taskbar(unsafe { GetForegroundWindow() }) && !dock::send_keys(&[VK_ESCAPE]) {
            eprintln!("Shell popup: Windows refused the Esc key");
        }
        self.cancel();
        true
    }
    fn tray_focus(&mut self) {
        let Some(r) = self
            .request
            .as_mut()
            .filter(|r| r.kind == Kind::Tray && !r.tray_entered)
        else {
            return;
        };
        // SAFETY: scalar foreground query; the press waits only while the real taskbar owns focus.
        let foreground = unsafe { GetForegroundWindow() };
        if taskbar::is_taskbar(foreground) {
            r.tray_entered = true;
            r.press_at = Some(Instant::now() + PRESS_DELAY);
        }
    }
    // Retain tray positioning only after identifying the exact requested Explorer window.
    fn observe(&mut self, event: Event) {
        let Some(r) = self.request.as_mut() else {
            return;
        };
        let candidate = (r.kind.appears(event.kind) && r.window.is_none() && r.current(event))
            .then(|| identify(event.window, r.kind))
            .flatten();
        match r.observe(event, candidate) {
            Transition::Closed => self.cancel(),
            Transition::Focus => self.tray_focus(),
            Transition::Visible if r.kind == Kind::Tray => {
                if let Some(key) = r.window {
                    match crate::window_catalog::popup_locations(key) {
                        Ok(hook) => self.location = Some(hook),
                        Err(error) => eprintln!("Tray placement hook: {error}"),
                    }
                }
                if let Some(key) = r.window {
                    place_tray(key, r.anchor, r.work);
                }
                set_capture(Capture::Listening);
            }
            Transition::Moved if r.kind == Kind::Tray => {
                if let Some(key) = r.window {
                    place_tray(key, r.anchor, r.work);
                }
            }
            _ => {}
        }
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        self.cancel();
    }
}
fn class_of(window: HWND) -> String {
    let mut class = [0u16; 64];
    // SAFETY: writes only into the supplied local buffer.
    let len = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
    String::from_utf16_lossy(&class[..len])
}
fn identify(window: HWND, kind: Kind) -> Option<WindowKey> {
    if class_of(window) != kind.class() {
        return None;
    }
    let mut process = 0;
    // SAFETY: scalar queries of a candidate from a show event, validated before use.
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return None;
        }
        GetWindowThreadProcessId(window, Some(&mut process));
    }
    if kind == Kind::Tray && !taskbar::explorer_window(window) {
        return None;
    }
    let executable = window_source::process_executable(process)?;
    kind.matches(&class_of(window), &executable)
        .then_some(WindowKey {
            handle: window.0 as usize,
            process,
        })
}
fn place_tray(key: WindowKey, anchor: (i32, i32), work: Bounds) {
    let window = HWND(key.handle as *mut _);
    let mut rect = RECT::default();
    let mut process = 0;
    // SAFETY: the exact source identity is revalidated; the foreign move is asynchronous and never activates it.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut process));
        if process != key.process || class_of(window) != Kind::Tray.class() {
            return;
        }
        if GetWindowRect(window, &mut rect).is_err() {
            return;
        }
        let (x, y) = tray_at(rect, anchor, work);
        if (rect.left, rect.top) == (x, y) {
            return;
        }
        let _ = SetWindowPos(
            window,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

fn tray_at(rect: RECT, anchor: (i32, i32), work: Bounds) -> (i32, i32) {
    let width = rect.right - rect.left;
    (
        (anchor.0 - width / 2).clamp(work.x, (work.x + work.width - width).max(work.x)),
        (anchor.1 - (rect.bottom - rect.top)).max(work.y),
    )
}
#[cfg(test)]
mod tests;
