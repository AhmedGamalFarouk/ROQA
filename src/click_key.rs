//! The click-through key: while it is held the dock and notch let clicks fall through to the window under them.
//! Windows hands the key's make and break to the host's hidden window as raw input (no hook, no timer); only the
//! one modifier is read, and every other key is ignored at once.
use std::{
    mem::size_of,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
        Input::{
            GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
            RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
        },
        WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, PostMessageW, SetLayeredWindowAttributes,
            SetWindowLongPtrW, WM_APP, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        },
    },
};

/// Posted to the host (not read) when the held state changes: the host reads `held` on every pass.
pub const CHANGED: u32 = WM_APP + 130;
/// `RAWKEYBOARD::Flags` bit for a key release.
const BREAK: u16 = 1;

static KEY: AtomicU32 = AtomicU32::new(VK_MENU.0 as u32);
static HELD: AtomicBool = AtomicBool::new(false);
static WATCHING: AtomicBool = AtomicBool::new(false);

/// The keys Settings offers. Win is not one: it opens Start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Key {
    #[default]
    Alt,
    Ctrl,
    Shift,
}

impl Key {
    pub const ALL: [Self; 3] = [Self::Alt, Self::Ctrl, Self::Shift];

    pub fn label(self) -> &'static str {
        match self {
            Self::Alt => "Alt",
            Self::Ctrl => "Ctrl",
            Self::Shift => "Shift",
        }
    }

    /// The store value, which is also the label in lower case.
    pub fn from_key(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|key| key.label().eq_ignore_ascii_case(value))
    }

    fn vk(self) -> u32 {
        u32::from(
            match self {
                Self::Alt => VK_MENU,
                Self::Ctrl => VK_CONTROL,
                Self::Shift => VK_SHIFT,
            }
            .0,
        )
    }
}

/// Chooses the key the raw input is read for.
pub fn choose(key: Key) {
    KEY.store(key.vk(), Ordering::Release);
}

/// Whether the chosen key is down, as of the last raw key event.
pub fn held() -> bool {
    HELD.load(Ordering::Acquire)
}

/// Forgets a key-up that may have been lost (the lock screen, a fast user switch, a display change).
pub fn clear() {
    if HELD.swap(false, Ordering::AcqRel) {
        wake();
    }
}

fn wake() {
    // SAFETY: a scalar thread post; a lost one is repaired because the host reads `held` on every pass.
    let _ = unsafe { PostMessageW(None, CHANGED, WPARAM(0), LPARAM(0)) };
}

/// Whether the held state after one raw key event differs from before: the chosen key's own flag decides, and any
/// other key only re-checks a key already believed held (a lost key-up is repaired by the next key of any kind).
fn next(held: bool, chosen: bool, released: bool, down_now: impl FnOnce() -> bool) -> bool {
    if chosen {
        !released
    } else if held {
        down_now()
    } else {
        false
    }
}

/// `WM_INPUT` for the host's wake window. The caller still hands the message to `DefWindowProc` afterwards.
pub fn raw(lparam: LPARAM) {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: `input` is a whole RAWINPUT and `size` says so; the handle is the one this message carries.
    let read = unsafe {
        GetRawInputData(
            HRAWINPUT(lparam.0 as *mut _),
            RID_INPUT,
            Some((&raw mut input).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if read == u32::MAX || input.header.dwType != RIM_TYPEKEYBOARD.0 {
        return;
    }
    // SAFETY: the header says this is keyboard input, so the keyboard member is the one that was written.
    let key = unsafe { input.data.keyboard };
    let wanted = KEY.load(Ordering::Acquire);
    let now = next(
        held(),
        u32::from(key.VKey) == wanted,
        key.Flags & BREAK != 0,
        // SAFETY: a scalar query.
        || unsafe { GetAsyncKeyState(wanted as i32) } < 0,
    );
    if HELD.swap(now, Ordering::AcqRel) != now {
        wake();
    }
}

/// Starts or stops the raw keyboard input for `window`; stopping also forgets a held key. Registered only while
/// something shows, so hidden costs nothing.
pub fn watch(on: bool, window: HWND) {
    if WATCHING.swap(on, Ordering::AcqRel) == on {
        return;
    }
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        hwndTarget: if on { window } else { HWND::default() },
    };
    // SAFETY: one fully initialised device entry; a refusal only leaves the key unread.
    let _ = unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) };
    if !on {
        clear();
    }
}

/// Lets clicks through `window` (layered and transparent, which also passes input to other processes) or takes
/// that away again.
pub fn pass_clicks(window: HWND, on: bool) {
    let both = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
    // SAFETY: our own live HWND on its own thread; a layered window shows nothing until its attributes are set.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let wanted = if on { style | both } else { style & !both };
        if wanted != style {
            SetWindowLongPtrW(window, GWL_EXSTYLE, wanted as isize);
            if on {
                let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_chosen_key_sets_the_state_and_another_key_repairs_a_stuck_one() {
        assert!(next(false, true, false, || unreachable!()), "down");
        assert!(!next(true, true, true, || unreachable!()), "up");
        assert!(
            !next(false, false, false, || unreachable!()),
            "typing is ignored"
        );
        assert!(
            !next(true, false, false, || false),
            "a lost key-up is repaired"
        );
        assert!(next(true, false, false, || true), "still down");
    }

    #[test]
    fn the_store_names_round_trip() {
        for key in Key::ALL {
            assert_eq!(Key::from_key(&key.label().to_lowercase()), Some(key));
        }
        assert_eq!(Key::from_key("win"), None);
    }
}
