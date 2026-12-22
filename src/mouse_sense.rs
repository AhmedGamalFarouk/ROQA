//! Knowing that the mouse moved, over any app, without a hook or a poll: raw mouse input for exactly one event. The
//! first movement arrives at the host's hidden window, which stops listening at once; the host sets the sensor again
//! after a pause. A still mouse costs nothing. No position is read here, and none is ever stored or sent.
use crate::diagnostics::SENSOR_WAKES;
use std::{
    mem::size_of,
    sync::atomic::{AtomicBool, Ordering},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::Input::{
        GetRawInputData, HRAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_HEADER, RIDEV_INPUTSINK,
        RIDEV_REMOVE, RIM_TYPEMOUSE, RegisterRawInputDevices,
    },
};

static ARMED: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);

pub fn armed() -> bool {
    ARMED.load(Ordering::Acquire)
}

/// True once after the mouse moved while the sensor was set.
pub fn moved() -> bool {
    MOVED.swap(false, Ordering::AcqRel)
}

/// Sets the sensor for one event, which reaches `window`; false when Windows refuses.
pub fn arm(window: HWND) -> bool {
    if !armed() && listen(Some(window)) {
        ARMED.store(true, Ordering::Release);
    }
    armed()
}

/// Stops listening.
pub fn disarm() {
    if ARMED.swap(false, Ordering::AcqRel) {
        listen(None);
    }
}

fn listen(window: Option<HWND>) -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: if window.is_some() {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: window.unwrap_or_default(),
    };
    // SAFETY: one fully initialised device entry; the window is the host's own and outlives the registration.
    unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) }.is_ok()
}

/// `WM_INPUT` for the host's wake window; only whether it came from a mouse is read. Events already queued when the
/// sensor stopped are ignored.
pub fn raw(lparam: LPARAM) {
    if !armed() {
        return;
    }
    let mut header = RAWINPUTHEADER::default();
    let mut size = size_of::<RAWINPUTHEADER>() as u32;
    // SAFETY: `header` is a whole RAWINPUTHEADER and `size` says so; the handle is the one this message carries.
    let read = unsafe {
        GetRawInputData(
            HRAWINPUT(lparam.0 as *mut _),
            RID_HEADER,
            Some((&raw mut header).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if read != u32::MAX && header.dwType == RIM_TYPEMOUSE.0 {
        disarm();
        MOVED.store(true, Ordering::Release);
        SENSOR_WAKES.fetch_add(1, Ordering::Relaxed);
    }
}
