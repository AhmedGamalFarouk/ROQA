use crate::{layout::Bounds, native_window::bounds};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, Result, w},
};

pub(crate) const ACTION: u32 = WM_APP + 40;
pub(crate) const RELAYOUT: u32 = WM_APP + 41;
pub(crate) const SCROLL: u32 = WM_APP + 64;
pub(crate) const CLOSE: usize = 2;
/// The `SCROLL` code of a wheel turn (its units ride in `lParam`).
pub(crate) const WHEEL: usize = 0;
pub(crate) const DIALOG_STYLE: u32 = WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_BORDER.0;

#[repr(C, align(4))]
struct EmptyDialog {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

/// A visible child control of `parent` (standard classes only); the settings window shares it.
pub(crate) fn control(
    parent: HWND,
    class: PCWSTR,
    title: &str,
    id: usize,
    style: u32,
    extended: WINDOW_EX_STYLE,
) -> Result<HWND> {
    let title = wide(title);
    // SAFETY: parent lives throughout synchronous creation; class/title strings are terminated and not retained.
    unsafe {
        CreateWindowExW(
            extended,
            class,
            PCWSTR(title.as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
            0,
            0,
            1,
            1,
            Some(parent),
            Some(HMENU(id as *mut _)),
            Some(HINSTANCE(GetModuleHandleW(None)?.0)),
            None,
        )
    }
}
/// An empty standard dialog (caption and close box) whose commands `dialog_proc` posts to the host loop.
/// The settings window reuses it; `ex` is set at creation (WS_EX_COMPOSITED is ignored when added later).
pub(crate) fn empty_dialog(cx: i16, cy: i16, proc: DLGPROC, ex: WINDOW_EX_STYLE) -> Result<HWND> {
    // SAFETY: initialize standard themed classes before creating this process's first interactive controls.
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        })
        .ok()?;
    }
    let template = EmptyDialog {
        header: DLGTEMPLATE {
            style: DIALOG_STYLE,
            dwExtendedStyle: ex.0,
            cx,
            cy,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    // SAFETY: a scalar query; the program's own module is never unloaded.
    let module = HINSTANCE(unsafe { GetModuleHandleW(None) }?.0);
    // SAFETY: properly aligned, zero-child standard template remains live throughout synchronous creation.
    let dialog = unsafe {
        CreateDialogIndirectParamW(Some(module), &template.header, None, proc, LPARAM(0))
    }?;
    // SAFETY: the program's shared icon, never destroyed, on our live dialog. The test program carries none.
    unsafe {
        if let Ok(icon) = LoadIconW(Some(module), w!("ROQA_ICON")) {
            let (which, icon) = (WPARAM(ICON_BIG as usize), LPARAM(icon.0 as isize));
            SendMessageW(dialog, WM_SETICON, Some(which), Some(icon));
        }
    }
    crate::native_window::capture_affinity(dialog);
    Ok(dialog)
}
/// The work area a dialog is laid out in, and twice the point it is centred on: `open`'s middle the first time, then its
/// own middle on the monitor it is on or nearest to now. Minimized it goes back to `open`.
pub(crate) fn home(window: HWND, placed: bool, open: Bounds) -> (Bounds, (i32, i32)) {
    let middle = |b: Bounds| (2 * b.x + b.width, 2 * b.y + b.height);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut at = RECT::default();
    // SAFETY: scalar queries of our own live window and its monitor, into correctly sized local structs.
    let known = placed
        && unsafe {
            !IsIconic(window).as_bool()
                && GetWindowRect(window, &mut at).is_ok()
                && GetMonitorInfoW(
                    MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                    &mut info,
                )
                .as_bool()
        };
    if known {
        (bounds(info.rcWork), middle(bounds(at)))
    } else {
        (open, middle(open))
    }
}

/// The corner of a dialog of `size` centred on `middle` (see `home`), kept inside `work`.
pub(crate) fn corner(work: Bounds, middle: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let along = |twice: i32, size: i32, start: i32, room: i32| {
        (twice - size)
            .div_euclid(2)
            .clamp(start, start + (room - size).max(0))
    };
    (
        along(middle.0, size.0, work.x, work.width),
        along(middle.1, size.1, work.y, work.height),
    )
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
thread_local! {
    /// A relayout that a title bar drag's own message loop handed to `dialog_proc`, past the window's `message`.
    static MISSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub(crate) unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    _: LPARAM,
) -> isize {
    let (kind, argument, extra) = match message {
        WM_COMMAND => (ACTION, wparam, 0),
        WM_CLOSE => (ACTION, WPARAM(CLOSE), 0),
        WM_DPICHANGED | WM_SETTINGCHANGE => (RELAYOUT, WPARAM(0), 0),
        RELAYOUT => {
            MISSED.set(true);
            return 0;
        }
        WM_EXITSIZEMOVE if MISSED.take() => (RELAYOUT, WPARAM(0), 0),
        // The wheel's turn in units (120 a notch, negative is down): a fine wheel scrolls in proportion.
        WM_MOUSEWHEEL => (SCROLL, WPARAM(WHEEL), (wparam.0 >> 16) as i16 as isize),
        _ => return 0,
    };
    // SAFETY: no Rust pointers/callback state. All mutation happens later in the outer loop, never reentrantly.
    if unsafe { PostMessageW(Some(hwnd), kind, argument, LPARAM(extra)) }.is_err() {
        // SAFETY: orderly failure on the owning UI thread.
        unsafe {
            PostQuitMessage(71);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dragged to a monitor with another scale: the drag's own loop takes the relayout, so its end asks again.
    #[test]
    fn a_relayout_lost_to_a_drag_comes_after_it() {
        let dialog = empty_dialog(10, 10, Some(dialog_proc), WINDOW_EX_STYLE(0)).unwrap();
        // SAFETY: our own hidden window and this thread's queue.
        unsafe {
            let ended = |found: bool| {
                SendMessageW(dialog, WM_EXITSIZEMOVE, None, None);
                let mut message = MSG::default();
                let posted =
                    PeekMessageW(&mut message, Some(dialog), RELAYOUT, RELAYOUT, PM_REMOVE);
                assert_eq!(posted.as_bool(), found);
            };
            ended(false);
            SendMessageW(dialog, RELAYOUT, None, None);
            ended(true);
            ended(false);
            DestroyWindow(dialog).unwrap();
        }
    }

    #[test]
    fn a_dialog_stays_round_its_middle_and_inside_the_work_area() {
        let work = Bounds {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        };
        // Centred the first time, on a monitor left of the main one.
        assert_eq!(corner(work, (-1920, 1040), (880, 680)), (-1400, 180));
        // Grown where it stood, then pushed back inside at the right and the bottom.
        assert_eq!(corner(work, (-2400, 1000), (400, 200)), (-1400, 400));
        assert_eq!(corner(work, (-100, 2000), (400, 200)), (-400, 840));
        // Larger than the area: the title bar's corner stays in reach.
        assert_eq!(corner(work, (-1920, 1040), (2400, 1200)), (-1920, 0));
    }
}
