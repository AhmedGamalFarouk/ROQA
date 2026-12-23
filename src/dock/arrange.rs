//! What a menu can do to one window of another app: its state, and the move to the next display.

use super::valid_target;
use crate::{layout::Bounds, topology::Monitor, window_model::WindowKey};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect},
    UI::WindowsAndMessaging::{
        GWL_STYLE, GetSystemMetrics, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
        IsIconic, IsZoomed, SM_CMONITORS, SW_MAXIMIZE, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS,
        SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindowAsync,
        WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
    },
};

/// What decides which of a window's actions make sense now.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowState {
    pub minimized: bool,
    pub maximized: bool,
    pub can_minimize: bool,
    pub can_maximize: bool,
    /// Another display is connected.
    pub can_move: bool,
}

pub fn window_state(key: WindowKey) -> Option<WindowState> {
    if !valid_target(key) {
        return None;
    }
    let window = HWND(key.handle as *mut _);
    // SAFETY: scalar state reads on a revalidated foreign HWND; a stale one reads as nothing.
    let (style, minimized, maximized) = unsafe {
        (
            GetWindowLongPtrW(window, GWL_STYLE) as u32,
            IsIconic(window).as_bool(),
            IsZoomed(window).as_bool(),
        )
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "a count of displays, not the primary one's size"
    )]
    // SAFETY: scalar system query.
    let displays = unsafe { GetSystemMetrics(SM_CMONITORS) };
    Some(WindowState {
        minimized,
        maximized,
        can_minimize: style & WS_MINIMIZEBOX.0 != 0,
        can_maximize: style & WS_MAXIMIZEBOX.0 != 0,
        can_move: displays > 1,
    })
}

/// Where a window at `at` goes on another display: the same place between the edges and the same apparent size, cut to
/// the new work area only when the app lets its windows be resized.
fn moved(at: Bounds, from: &Monitor, to: &Monitor, sizable: bool) -> Bounds {
    let side = |start: i32, length: i32, from_at: i32, from_room: i32, to_at: i32, to_room: i32| {
        let scaled = (i64::from(length) * i64::from(to.dpi) / i64::from(from.dpi.max(1))) as i32;
        let new = if sizable { scaled.min(to_room) } else { scaled };
        let (free, room) = (i64::from(from_room - length), i64::from(to_room - new));
        let offset = if free > 0 && room > 0 {
            i64::from(start - from_at).clamp(0, free) * room / free
        } else {
            0
        };
        (to_at + offset as i32, new)
    };
    let (a, b) = (from.work, to.work);
    let (x, width) = side(at.x, at.width, a.x, a.width, b.x, b.width);
    let (y, height) = side(at.y, at.height, a.y, a.height, b.y, b.height);
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// Whether a display is still there, right now.
fn connected(display: &Monitor) -> bool {
    let at = display.rect;
    let area = RECT {
        left: at.x,
        top: at.y,
        right: at.x + at.width,
        bottom: at.y + at.height,
    };
    // SAFETY: scalar query over a live rectangle.
    !unsafe { MonitorFromRect(&area, MONITOR_DEFAULTTONULL) }.is_invalid()
}

/// Moves the window and brings it forward; a maximized one is maximized there. False when the window is gone or refuses
/// (elevated), or when `to` was unplugged since the displays were last read.
pub fn move_to(key: WindowKey, from: &Monitor, to: &Monitor) -> bool {
    if !connected(to) || !valid_target(key) {
        return false;
    }
    let window = HWND(key.handle as *mut _);
    let mut place = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    let mut rect = RECT::default();
    // SAFETY: `place` and `rect` are live out buffers; scalar reads on a revalidated foreign HWND.
    let (read, minimized, maximized, style) = unsafe {
        (
            GetWindowPlacement(window, &mut place).and(GetWindowRect(window, &mut rect)),
            IsIconic(window).as_bool(),
            IsZoomed(window).as_bool(),
            GetWindowLongPtrW(window, GWL_STYLE) as u32,
        )
    };
    if read.is_err() {
        return false;
    }
    if minimized || maximized {
        // A placement counts from its display's work area, not from the display's corner.
        let x = from.work.x - from.rect.x;
        let y = from.work.y - from.rect.y;
        rect = place.rcNormalPosition;
        rect.left += x;
        rect.right += x;
        rect.top += y;
        rect.bottom += y;
    }
    let at = Bounds {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    };
    let at = moved(at, from, to, style & WS_THICKFRAME.0 != 0);
    let maximize = maximized || minimized && place.flags.contains(WPF_RESTORETOMAXIMIZED);
    // SAFETY: scalar requests, all posted to the window's thread in this order, so an app that hangs never holds up the
    // host. A maximized window only moves once it is restored, and the second placement sets the size again after an app
    // resized itself for the new display's scale.
    unsafe {
        if minimized || maximized {
            let _ = ShowWindowAsync(window, SW_SHOWNORMAL);
        }
        for _ in 0..2 {
            let flags = SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOACTIVATE;
            if SetWindowPos(window, None, at.x, at.y, at.width, at.height, flags).is_err() {
                return false;
            }
        }
        if maximize {
            let _ = ShowWindowAsync(window, SW_MAXIMIZE);
        }
        let _ = SetForegroundWindow(window);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(x: i32, y: i32, width: i32, height: i32, dpi: u32) -> Monitor {
        let rect = Bounds {
            x,
            y,
            width,
            height,
        };
        Monitor {
            device: format!("{x}"),
            work: Bounds {
                height: height - 40,
                ..rect
            },
            rect,
            dpi,
            taskbar: 0,
        }
    }
    fn at(x: i32, y: i32, width: i32, height: i32) -> Bounds {
        Bounds {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_moved_window_keeps_its_place_and_apparent_size() {
        let left = display(-1920, 0, 1920, 1080, 96);
        let right = display(0, 0, 3840, 2160, 192);
        // Centred stays centred at twice the pixels, and comes back to where it was.
        let window = at(-1360, 270, 800, 500);
        let there = moved(window, &left, &right, true);
        assert_eq!(there, at(1120, 560, 1600, 1000));
        let back = moved(there, &right, &left, true);
        assert!((back.x - window.x).abs() <= 1 && (back.y - window.y).abs() <= 1);
        assert_eq!((back.width, back.height), (800, 500));
        // On the far edge it stays on the far edge.
        assert_eq!(
            moved(at(-800, 540, 800, 500), &left, &right, true),
            at(2240, 1120, 1600, 1000)
        );
    }

    #[test]
    fn a_display_that_is_gone_is_no_destination() {
        assert!(!connected(&display(1_000_000, 0, 1920, 1080, 96)));
        // Windows always has a display at its origin.
        assert!(connected(&display(0, 0, 1920, 1080, 96)));
    }

    #[test]
    fn a_moved_window_always_reaches_the_new_work_area() {
        let big = display(0, 0, 3840, 2160, 96);
        for small in [
            display(-1280, 200, 1280, 720, 96),
            display(3840, -400, 1366, 768, 144),
        ] {
            for window in [
                at(0, 0, 3840, 2120),
                at(3800, 2100, 900, 700),
                at(-500, -50, 900, 700),
            ] {
                let there = moved(window, &big, &small, true);
                let work = small.work;
                assert!(there.x >= work.x && there.y >= work.y, "{there:?}");
                assert!(there.x + there.width <= work.x + work.width, "{there:?}");
                assert!(there.y + there.height <= work.y + work.height, "{there:?}");
            }
            // One that cannot be resized keeps its size and its title bar in reach.
            let fixed = moved(at(100, 100, 3000, 2000), &big, &small, false);
            assert_eq!((fixed.x, fixed.y), (small.work.x, small.work.y));
            assert_eq!(fixed.width, 3000 * small.dpi as i32 / 96);
        }
    }
}
