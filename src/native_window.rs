use crate::{
    dock,
    layout::{Bounds, SurfaceKind},
    topology::{self, Monitor},
    window_model::WindowKey,
};
use std::{
    mem::size_of,
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
};
use windows::Win32::{
    Foundation::{
        COLORREF, E_FAIL, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
    },
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BeginPaint,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DISPLAY_DEVICEW, DeleteDC,
        DeleteObject, EndPaint, EnumDisplayDevicesW, EnumDisplayMonitors, ExtCreateRegion, GetDC,
        GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY,
        MONITORINFO, MONITORINFOEXW, MonitorFromPoint, MonitorFromWindow, PAINTSTRUCT,
        RDH_RECTANGLES, RGNDATA, RGNDATAHEADER, ReleaseDC, SelectObject, SetBkColor, SetTextColor,
        SetWindowRgn,
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Power::{
            HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
            UnregisterPowerSettingNotification,
        },
        RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
            WTSUnRegisterSessionNotification,
        },
        SystemServices::{GUID_BATTERY_PERCENTAGE_REMAINING, GUID_CONSOLE_DISPLAY_STATE},
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{
            ABE_BOTTOM, ABM_GETSTATE, ABM_GETTASKBARPOS, ABN_POSCHANGED, ABS_AUTOHIDE, APPBARDATA,
            QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, SHAppBarMessage, SHQueryUserNotificationState,
        },
        WindowsAndMessaging::*,
    },
};
use windows::core::{BOOL, Error, GUID, HSTRING, Result, w};

pub const REPOSITION: u32 = WM_APP + 1;
pub const DOCK_SPACE_CHANGED: u32 = WM_APP + 141;
pub const CLOSE_SURFACE: u32 = WM_APP + 2;
#[cfg(debug_assertions)]
pub const PANIC_PROBE: u32 = WM_APP + 3;
/// Posted when a window loses the foreground; only an open menu (the one window that takes it) ever has it.
pub const DEACTIVATED: u32 = WM_APP + 6;
/// Posted when a surface is told to cancel its mouse mode or loses the capture: a press that began on it is over.
pub const PRESS_LOST: u32 = WM_APP + 140;
/// Posted on a power-status change (plugged in, unplugged, low battery); the host reads the status.
pub const POWER_STATUS: u32 = WM_APP + 7;
/// A `POWER_STATUS` post is queued and the host has not read the status yet.
static POWER_PENDING: AtomicBool = AtomicBool::new(false);

/// ROQA's windows are left out of screen recordings and shares (the Settings switch).
static HIDE_CAPTURE: AtomicBool = AtomicBool::new(false);
pub const GLASS_FRAME: u32 = WM_APP + 142;
const GLASS_PROP: windows::core::PCWSTR = w!("ROQA.LiveGlass");

/// Exclude only windows sampling their own backdrop. A regular capture of
/// these windows would feed yesterday's pixels back through the lens.
pub fn glass_capture(window: HWND, enabled: bool) -> Result<()> {
    // SAFETY: the property is a non-owning flag on our own window.
    unsafe {
        if enabled {
            SetPropW(window, GLASS_PROP, Some(HANDLE(1usize as _)))?;
            if let Err(error) = SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) {
                let _ = RemovePropW(window, GLASS_PROP);
                return Err(error);
            }
        } else if RemovePropW(window, GLASS_PROP).is_ok() {
            capture_affinity(window);
        }
    }
    Ok(())
}

/// Applies the capture choice to one window; every window made after the switch calls it too.
pub fn capture_affinity(window: HWND) {
    // SAFETY: reads our own flag without dereferencing the value.
    let glass = !unsafe { GetPropW(window, GLASS_PROP) }.is_invalid();
    let mode = if glass || HIDE_CAPTURE.load(Ordering::Relaxed) {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    // SAFETY: a scalar call on one of our own windows; older Windows refuses it and the window stays visible.
    let _ = unsafe { SetWindowDisplayAffinity(window, mode) };
}

unsafe extern "system" fn capture_one(window: HWND, _: LPARAM) -> BOOL {
    capture_affinity(window);
    BOOL(1)
}

/// Switches the choice for every open ROQA window (all live on the host thread) and each made later.
pub fn hide_from_capture(on: bool) {
    if HIDE_CAPTURE.swap(on, Ordering::Relaxed) != on {
        // SAFETY: the callback only reads the static and calls `capture_affinity` on the window it is given.
        let _ = unsafe {
            EnumThreadWindows(
                windows::Win32::System::Threading::GetCurrentThreadId(),
                Some(capture_one),
                LPARAM(0),
            )
        };
    }
}

/// Sets `flag`; true for the caller that found it clear (and so must post).
fn claim(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::AcqRel)
}

/// True once per power-status change: the host reads the status on every pass, so a dropped post (a modal
/// loop eats thread messages) costs nothing; the next broadcast posts again.
pub fn power_read() -> bool {
    POWER_PENDING.swap(false, Ordering::AcqRel)
}
/// Posted (once until read) when a drive, camera or audio output arrives; `device_read` says which.
pub const DEVICE: u32 = WM_APP + 13;
pub const DRIVE_BIT: u32 = 1;
pub const CAMERA_BIT: u32 = 2;
const SPEAKER_BIT: u32 = 4;
static DEVICE_BITS: AtomicU32 = AtomicU32::new(0);
/// The drive letters (bit 0 is A) of the arrivals since the last `drive_read`.
static DRIVE_MASK: AtomicU32 = AtomicU32::new(0);
/// The letter of the first drive that arrived since the last read, for the alert's Eject button.
pub fn drive_read() -> Option<char> {
    let mask = DRIVE_MASK.swap(0, Ordering::AcqRel);
    (mask != 0).then(|| char::from(b'A' + mask.trailing_zeros() as u8))
}
/// The drive letters (bit 0 is A) of the volumes removed since the last `removed_read`.
static REMOVED_MASK: AtomicU32 = AtomicU32::new(0);
/// The drive letters removed since the last read: an arrival alert's Eject for one of them is stale.
pub fn removed_read() -> u32 {
    REMOVED_MASK.swap(0, Ordering::AcqRel)
}
const CAMERA: GUID = GUID::from_u128(0xe5323777_f976_4f5b_9b55_b94699c46e44);
const SPEAKER: GUID = GUID::from_u128(0x65e8773e_8f56_11d0_a3b9_00a0c9223196);
/// The arrivals since the last read; the next arrival posts again.
pub fn device_read() -> u32 {
    DEVICE_BITS.swap(0, Ordering::AcqRel)
}
/// Which of the three alerts a device broadcast is, or 0: a drive (not a disc going in, not a network share
/// mapped at logon: `not_a_drive`), a camera, a speaker.
fn device_bit(kind: u32, interface: GUID, not_a_drive: bool) -> u32 {
    match kind {
        k if k == DBT_DEVTYP_VOLUME.0 && !not_a_drive => DRIVE_BIT,
        k if k == DBT_DEVTYP_DEVICEINTERFACE.0 && interface == CAMERA => CAMERA_BIT,
        k if k == DBT_DEVTYP_DEVICEINTERFACE.0 && interface == SPEAKER => SPEAKER_BIT,
        _ => 0,
    }
}
/// The line of the latest `roqa.exe notify` not yet read; a second one that comes first never replaces it.
static NOTIFY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// The notify line since the last read, read on every pass.
pub fn notify_take() -> Option<String> {
    NOTIFY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}
/// Posted (once until read) when the session unlocks or the display turns on: the mascot wakes.
pub const WAKE: u32 = WM_APP + 8;
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);
/// True once per wake event, read on every pass; the next event posts again.
pub fn wake_read() -> bool {
    WAKE_PENDING.swap(false, Ordering::AcqRel)
}
/// The session is locked (`WM_WTSSESSION_CHANGE`): the system capsule stops reading until it unlocks.
pub static LOCKED: AtomicBool = AtomicBool::new(false);
/// `WM_WTSSESSION_CHANGE` unlock, or a console-display-state setting that reads "on" (1).
fn wakes(message: u32, wparam: usize, display: Option<(windows::core::GUID, u8)>) -> bool {
    match message {
        WM_WTSSESSION_CHANGE => wparam == WTS_SESSION_UNLOCK as usize,
        WM_POWERBROADCAST => {
            display.is_some_and(|(guid, on)| guid == GUID_CONSOLE_DISPLAY_STATE && on == 1)
        }
        _ => false,
    }
}
pub const CLASS: windows::core::PCWSTR = w!("ROQA.NativeSurface.1");
/// Explorer broadcasts this registered message to every top-level window when it (re)creates the
/// taskbar. 0 until registered, and stays 0 if registration fails.
/// Posted (once until read) when the clipboard changes; the host reads it if the Copied list is on.
pub const CLIPBOARD: u32 = WM_APP + 9;
static CLIP_PENDING: AtomicBool = AtomicBool::new(false);
/// True once per burst of clipboard changes, read on every pass; the next change posts again.
pub fn clip_read() -> bool {
    CLIP_PENDING.swap(false, Ordering::AcqRel)
}
/// Whether the busy clipboard of the latest change was already tried a second time.
static CLIP_RETRIED: AtomicBool = AtomicBool::new(false);
/// The clipboard was busy: the next pass reads it once more, and only once for this change (a writer that holds it
/// longer loses that copy; a new change gets its own retry).
pub fn clip_again() {
    if !CLIP_RETRIED.swap(true, Ordering::AcqRel) {
        CLIP_PENDING.store(true, Ordering::Release);
    }
}

/// The hidden window the workers' wakes and the Caps Lock hotkey go to. A message box or a menu runs its own message
/// loop that dispatches a window's messages to its procedure but drops a thread's; 0 until the host makes it.
static WAKE_WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Records the window `post_wake` posts to and the Caps Lock hotkey belongs to.
pub fn set_wake_window(window: HWND) {
    WAKE_WINDOW.store(window.0 as isize, Ordering::Release);
}

/// The wake window, once the host made it.
pub fn wake_window() -> Option<HWND> {
    let raw = WAKE_WINDOW.load(Ordering::Acquire);
    (raw != 0).then_some(HWND(raw as *mut _))
}

/// Wakes the host loop with `message`, from any thread: a post to the wake window, or to the host `thread` before
/// that window exists. The host reads every result on its next pass, so the message carries nothing.
pub fn post_wake(thread: u32, message: u32) -> bool {
    // SAFETY: scalar messages; the window handle is the host's own, and a closed one just fails the post.
    #[expect(
        clippy::disallowed_methods,
        reason = "the fallback for the moments before the wake window exists; every later wake is a window post"
    )]
    unsafe {
        match wake_window() {
            Some(window) => PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)),
            None => PostThreadMessageW(thread, message, WPARAM(0), LPARAM(0)),
        }
    }
    .is_ok()
}

/// Caps Lock was pressed while a modal loop (a message box) ran and was handed back there: the host says it after.
static CAPS_PENDING: AtomicBool = AtomicBool::new(false);
/// True once after such presses (the pill says the state now, not each press), read on every pass.
pub fn caps_read() -> bool {
    CAPS_PENDING.swap(false, Ordering::AcqRel)
}
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

pub struct WindowClass(HINSTANCE);
impl WindowClass {
    pub fn register() -> Result<Self> {
        // SAFETY: module and class definition are valid for this process; callback has static lifetime.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let descriptor = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: LoadIconW(Some(instance), w!("ROQA_ICON"))?,
                ..Default::default()
            };
            if RegisterClassW(&descriptor) == 0 {
                return Err(Error::from_thread());
            }
            // On failure (0) an Explorer restart is still seen through the work-area/display messages.
            TASKBAR_CREATED.store(
                RegisterWindowMessageW(w!("TaskbarCreated")),
                Ordering::Relaxed,
            );
            Ok(Self(instance))
        }
    }
}
impl Drop for WindowClass {
    fn drop(&mut self) {
        // SAFETY: run scopes ensure every surface is destroyed before unregistering its class.
        unsafe {
            if let Err(error) = UnregisterClassW(CLASS, Some(self.0)) {
                eprintln!("Class cleanup: {error}");
            }
        }
    }
}

/// The window and, for a notch, its display-state notification (unlock is a session notification, released by Drop).
pub struct NativeWindow(pub HWND, Vec<HPOWERNOTIFY>, Vec<HDEVNOTIFY>);
impl NativeWindow {
    pub fn create(bounds: Bounds, kind: SurfaceKind) -> Result<Self> {
        let title = match kind {
            SurfaceKind::Notch => w!("ROQA Notch"),
            SurfaceKind::Dock => w!("ROQA Dock"),
        };
        let mut window = Self::create_hidden(bounds, title)?;
        if kind == SurfaceKind::Notch {
            window.watch_wake();
        }
        Ok(window)
    }
    /// Asks Windows to tell this window about a session unlock and the display coming on (no polling). A
    /// failed registration only loses the wake show.
    fn watch_wake(&mut self) {
        // SAFETY: our own live HWND; the registrations end in Drop, before the window is destroyed.
        unsafe {
            let _ = WTSRegisterSessionNotification(self.0, NOTIFY_FOR_THIS_SESSION);
            // The percent too: the broadcast alone can skip a few, and the dock shows the number.
            for setting in [
                GUID_CONSOLE_DISPLAY_STATE,
                GUID_BATTERY_PERCENTAGE_REMAINING,
            ] {
                if let Ok(handle) = RegisterPowerSettingNotification(
                    HANDLE(self.0.0),
                    &setting,
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                ) {
                    self.1.push(handle);
                }
            }
            // Camera and speaker interfaces arrive here; a drive letter arrives as a plain broadcast.
            for class in [CAMERA, SPEAKER] {
                let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
                    dbcc_size: size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
                    dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE.0,
                    dbcc_classguid: class,
                    ..Default::default()
                };
                if let Ok(handle) = RegisterDeviceNotificationW(
                    HANDLE(self.0.0),
                    (&raw const filter).cast(),
                    DEVICE_NOTIFY_WINDOW_HANDLE,
                ) {
                    self.2.push(handle);
                }
            }
        }
    }
    pub fn create_hidden(bounds: Bounds, title: windows::core::PCWSTR) -> Result<Self> {
        Self::create_styled(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            bounds,
            title,
        )
    }
    /// A hidden composited popup that can take the foreground (for the dock menu, which ends when it loses it).
    pub fn create_menu(bounds: Bounds, title: &str) -> Result<Self> {
        let title = HSTRING::from(title);
        Self::create_styled(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            bounds,
            windows::core::PCWSTR(title.as_ptr()),
        )
    }
    fn create_styled(
        style: WINDOW_EX_STYLE,
        bounds: Bounds,
        title: windows::core::PCWSTR,
    ) -> Result<Self> {
        // SAFETY: registered class; no retained user pointers; validated geometry and current module.
        unsafe {
            let hwnd = CreateWindowExW(
                style,
                CLASS,
                title,
                WS_POPUP,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                None,
                None,
                Some(HINSTANCE(GetModuleHandleW(None)?.0)),
                None,
            )?;
            capture_affinity(hwnd);
            Ok(Self(hwnd, Vec::new(), Vec::new()))
        }
    }
    /// A hidden topmost popup that never takes focus, for a DWM thumbnail.
    pub fn create_preview(title: &str, owner: Option<HWND>) -> Result<Self> {
        let title = HSTRING::from(title);
        // SAFETY: registered class; no retained user pointers; the title outlives the call.
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                CLASS,
                &title,
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                None,
                Some(HINSTANCE(GetModuleHandleW(None)?.0)),
                None,
            )?;
            capture_affinity(hwnd);
            Ok(Self(hwnd, Vec::new(), Vec::new()))
        }
    }
    /// A hidden topmost popup that never takes focus and shows a per-pixel-alpha picture (`present`): its
    /// edges are anti-aliased against whatever is behind it, unlike a window region, which cuts hard.
    pub fn create_overlay(title: &str, owner: Option<HWND>) -> Result<Self> {
        let window = Self::create_preview(title, owner)?;
        // SAFETY: our own hidden HWND; the style change precedes the first `present`.
        unsafe {
            let style = GetWindowLongPtrW(window.0, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(window.0, GWL_EXSTYLE, (style | WS_EX_LAYERED.0) as isize);
        }
        Ok(window)
    }
    /// Puts a picture of `at.width` x `at.height` pixels on an overlay at `at`. `draw` paints a fresh, fully
    /// transparent 32-bit DC with Direct2D (premultiplied alpha); what it leaves transparent also passes input.
    pub fn present(&self, at: Bounds, draw: impl FnOnce(HDC, RECT)) -> Result<()> {
        let panel = RECT {
            left: 0,
            top: 0,
            right: at.width,
            bottom: at.height,
        };
        self.present_with(at, 255, |dc, _| draw(dc, panel))
    }
    /// As `present`, for a picture made on the CPU: `draw` fills the premultiplied BGRA pixels, top row first, and
    /// `opacity` fades the whole of it.
    pub fn present_pixels(
        &self,
        at: Bounds,
        opacity: u8,
        draw: impl FnOnce(&mut [u8]),
    ) -> Result<()> {
        let bytes = at.width as usize * at.height as usize * 4;
        // SAFETY: the section is a top-down 32-bit picture of exactly this size, writable until the call returns,
        // and nothing else draws into it.
        self.present_with(at, opacity, |_, bits| unsafe {
            draw(std::slice::from_raw_parts_mut(bits, bytes));
        })
    }
    fn present_with(&self, at: Bounds, opacity: u8, draw: impl FnOnce(HDC, *mut u8)) -> Result<()> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: at.width,
                biHeight: -at.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the screen DC, memory DC and DIB are local and released on every path; the DIB is selected
        // only while `draw` and the update run, and UpdateLayeredWindow copies it before returning.
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let mut bits = std::ptr::null_mut();
            let picture = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            let result = picture.and_then(|picture| {
                let old = SelectObject(memory, picture.into());
                draw(memory, bits.cast());
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    SourceConstantAlpha: opacity,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                    ..Default::default()
                };
                let shown = UpdateLayeredWindow(
                    self.0,
                    Some(screen),
                    Some(&POINT { x: at.x, y: at.y }),
                    Some(&SIZE {
                        cx: at.width,
                        cy: at.height,
                    }),
                    Some(memory),
                    Some(&POINT::default()),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                SelectObject(memory, old);
                let _ = DeleteObject(picture.into());
                shown
            });
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            result
        }
    }
    /// A layered transparent HWND lets input reach windows in other processes, unlike HTTRANSPARENT.
    pub fn create_shadow(bounds: Bounds) -> Result<Self> {
        let window = Self::create_hidden(bounds, w!("ROQA Notch Shadow"))?;
        // SAFETY: owned hidden HWND; layered + transparent is Windows' cross-thread input bypass.
        unsafe {
            let style = GetWindowLongPtrW(window.0, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(
                window.0,
                GWL_EXSTYLE,
                (style | WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize,
            );
            SetLayeredWindowAttributes(window.0, Default::default(), 255, LWA_ALPHA)?;
        }
        Ok(window)
    }
    /// Moves/resizes in place without activation or z-order change.
    pub fn resize(&self, bounds: Bounds) -> Result<()> {
        // SAFETY: owned live HWND; positive validated layout; explicitly nonactivating.
        unsafe {
            SetWindowPos(
                self.0,
                None,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
    }
    pub fn show(&self) {
        // SAFETY: this owned HWND is live; explicitly avoids activation.
        unsafe {
            let _ = ShowWindow(self.0, SW_SHOWNOACTIVATE);
        }
    }
    pub fn hide(&self) {
        // SAFETY: this owned HWND is live; hiding keeps it and its canvas alive.
        unsafe {
            let _ = ShowWindow(self.0, SW_HIDE);
        }
    }
    /// Transfers a silhouette region to Windows in one GDI call, rather than unioning every row.
    pub fn set_notch_region(&self, rows: &[Bounds]) -> Result<()> {
        let bytes = size_of::<RGNDATAHEADER>() + rows.len() * size_of::<RECT>();
        let mut data = vec![0u32; bytes.max(size_of::<RGNDATA>()).div_ceil(size_of::<u32>())];
        let header = RGNDATAHEADER {
            dwSize: size_of::<RGNDATAHEADER>() as u32,
            iType: RDH_RECTANGLES,
            nCount: rows.len() as u32,
            nRgnSize: (rows.len() * size_of::<RECT>()) as u32,
            rcBound: RECT {
                left: rows.iter().map(|r| r.x).min().unwrap_or(0),
                top: rows.first().map_or(0, |r| r.y),
                right: rows.iter().map(|r| r.x + r.width).max().unwrap_or(0),
                bottom: rows.last().map_or(0, |r| r.y + r.height),
            },
        };
        // SAFETY: u32 storage has the alignment of these Win32 structs and room for the header
        // and all sorted, nonoverlapping RECTs. SetWindowRgn alone transfers region ownership.
        unsafe {
            data.as_mut_ptr().cast::<RGNDATAHEADER>().write(header);
            let rectangles = data
                .as_mut_ptr()
                .cast::<u8>()
                .add(size_of::<RGNDATAHEADER>())
                .cast::<RECT>();
            for (index, row) in rows.iter().enumerate() {
                rectangles.add(index).write(RECT {
                    left: row.x,
                    top: row.y,
                    right: row.x + row.width,
                    bottom: row.y + row.height,
                });
            }
            let region = ExtCreateRegion(None, bytes as u32, data.as_ptr().cast());
            if region.0.is_null() {
                return Err(Error::from_thread());
            }
            if SetWindowRgn(self.0, Some(region), false) == 0 {
                let failure = Error::from_thread();
                let _ = DeleteObject(region.into());
                return Err(failure);
            }
        }
        Ok(())
    }
}
impl Drop for NativeWindow {
    fn drop(&mut self) {
        // SAFETY: sole owner destroys its HWND on its creating thread, after composition teardown.
        unsafe {
            if !self.1.is_empty() {
                let _ = WTSUnRegisterSessionNotification(self.0);
            }
            for handle in self.1.drain(..) {
                let _ = UnregisterPowerSettingNotification(handle);
            }
            for handle in self.2.drain(..) {
                let _ = UnregisterDeviceNotification(handle);
            }
            if let Err(error) = DestroyWindow(self.0) {
                eprintln!("Window cleanup: {error}");
            }
        }
    }
}

pub(crate) fn bounds(rect: RECT) -> Bounds {
    Bounds {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

pub fn primary_work_area() -> Result<Bounds> {
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: MONITORINFO is initialized with the correct size; the primary monitor owns (0,0).
    unsafe {
        GetMonitorInfoW(
            MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            &mut monitor,
        )
        .ok()?;
    }
    Ok(bounds(monitor.rcWork))
}

/// Upper bound on monitors per snapshot; more are ignored rather than growing work per topology event.
const MAX_MONITORS: usize = 16;

/// One enumeration pass: device name, work area and current DPI of each monitor. HMONITORs are used
/// only inside this call. A monitor that disappears mid-pass fails the pass; the caller retries.
pub fn monitors(unreserved_work: impl Fn(&str, Bounds, Bounds) -> Bounds) -> Result<Vec<Monitor>> {
    let mut handles = Vec::<HMONITOR>::with_capacity(MAX_MONITORS);
    // SAFETY: synchronous enumeration; the callback writes only into `handles`, which outlives it.
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&raw mut handles as isize),
        )
        .ok()?;
    }
    let hides = taskbar_hides_at_bottom();
    handles
        .into_iter()
        .map(|handle| {
            let info = monitor_info(handle)?;
            let device = device_name(&info);
            let rect = bounds(info.monitorInfo.rcMonitor);
            let work = unreserved_work(&device, bounds(info.monitorInfo.rcWork), rect);
            let dpi = dpi_at(work)?;
            Ok(Monitor {
                device,
                work,
                rect,
                dpi,
                // The work area then reaches the screen's last row, and the taskbar (48 DIPs) slides over it.
                taskbar: if hides && work.y + work.height == rect.y + rect.height {
                    dock::px(48, dpi)
                } else {
                    0
                },
            })
        })
        .collect()
}

pub fn taskbar_created(message: u32) -> bool {
    message != 0 && message == TASKBAR_CREATED.load(Ordering::Relaxed)
}

/// True when the taskbar is set to hide and sits at the bottom edge.
fn taskbar_hides_at_bottom() -> bool {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        ..Default::default()
    };
    // SAFETY: `data` is a live, sized APPBARDATA for both queries; the shell fills it in place.
    unsafe {
        if crate::taskbar::hidden()
            || SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE == 0
        {
            return false;
        }
        SHAppBarMessage(ABM_GETTASKBARPOS, &mut data);
    }
    data.uEdge == ABE_BOTTOM
}

/// Geometry and device name of one monitor; fails once its HMONITOR no longer exists.
pub(crate) fn monitor_info(handle: HMONITOR) -> Result<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: cbSize selects the MONITORINFOEXW layout, which begins with MONITORINFO.
    unsafe { GetMonitorInfoW(handle, &raw mut info as *mut MONITORINFO).ok()? };
    Ok(info)
}

fn device_name(info: &MONITORINFOEXW) -> String {
    let name = &info.szDevice;
    let length = name
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(name.len());
    String::from_utf16_lossy(&name[..length])
}

/// The device path of the monitor on `device` (its GDI name), which stays the same over restarts; empty if unknown.
pub fn monitor_path(device: &str) -> String {
    let mut display = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // SAFETY: `display` is a live, sized DISPLAY_DEVICEW; the name outlives the call.
    let found = unsafe {
        EnumDisplayDevicesW(
            &HSTRING::from(device),
            0,
            &mut display,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    let path = &display.DeviceID;
    let length = path.iter().position(|&unit| unit == 0).unwrap_or(0);
    if found.as_bool() {
        String::from_utf16_lossy(&path[..length])
    } else {
        String::new()
    }
}

/// A foreground candidate covers its monitor but still needs shell confirmation.
pub fn fullscreen_candidate() -> Option<(WindowKey, String)> {
    let key = dock::foreground_key()?;
    fullscreen_monitor(key).map(|device| (key, device))
}

/// Monitor of a foreign foreground window; ROQA focus must preserve remembered suppression.
pub fn foreground_monitor(key: WindowKey) -> Option<String> {
    if !dock::valid_target(key) {
        return None;
    }
    // SAFETY: scalar query on a revalidated transient foreign HWND.
    let monitor = unsafe { MonitorFromWindow(HWND(key.handle as *mut _), MONITOR_DEFAULTTONULL) };
    monitor_info(monitor).ok().map(|info| device_name(&info))
}

/// The monitor and frame of a visible, un-minimized, non-desktop foreign window; `None` otherwise.
pub fn window_frame(key: WindowKey) -> Option<(String, Bounds)> {
    if !dock::valid_target(key) {
        return None;
    }
    let window = HWND(key.handle as *mut _);
    let mut class = [0u16; 16];
    // SAFETY: bounded writable buffer; a stale HWND yields 0 characters.
    let length = usize::try_from(unsafe { GetClassNameW(window, &mut class) }).ok()?;
    let named = |name: &str| name.encode_utf16().eq(class[..length].iter().copied());
    let mut rect = RECT::default();
    // SAFETY: scalar geometry queries on a transient foreign HWND; a stale one fails cleanly.
    let (iconic, monitor) = unsafe {
        GetWindowRect(window, &mut rect).ok()?;
        (
            IsIconic(window).as_bool(),
            MonitorFromWindow(window, MONITOR_DEFAULTTONULL),
        )
    };
    // A window on another virtual desktop is cloaked: it covers nothing here.
    let mut cloaked = 0u32;
    // SAFETY: DWM writes one DWORD to this owned buffer; a failed read counts as not cloaked.
    let _ = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            &raw mut cloaked as *mut _,
            size_of::<u32>() as u32,
        )
    };
    if iconic || cloaked != 0 || length == 0 || named("Progman") || named("WorkerW") {
        return None;
    }
    let info = monitor_info(monitor).ok()?;
    Some((device_name(&info), bounds(rect)))
}

/// A stale, hidden, cloaked or minimized window cannot keep a monitor suppressed. Revalidate its PID too,
/// so an HWND reused by another process cannot inherit suppression.
pub fn fullscreen_monitor(key: WindowKey) -> Option<String> {
    if !dock::valid_target(key) {
        return None;
    }
    let window = HWND(key.handle as *mut _);
    // SAFETY: scalar query on a revalidated transient foreign HWND.
    let mut cloaked = 0u32;
    // SAFETY: DWM writes one DWORD to this owned buffer; unknown visibility cannot suppress ROQA.
    let visible = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            &raw mut cloaked as *mut _,
            size_of::<u32>() as u32,
        )
    };
    // SAFETY: scalar query on the revalidated transient foreign HWND.
    if visible.is_err() || cloaked != 0 || unsafe { IsIconic(window) }.as_bool() {
        return None;
    }
    // The desktop spans every monitor; under Presentation Settings (also QUNS_BUSY) it would read
    // as full screen.
    let mut class = [0u16; 16];
    // SAFETY: bounded writable buffer; a stale HWND yields 0 characters.
    let length = usize::try_from(unsafe { GetClassNameW(window, &mut class) }).ok()?;
    let class = &class[..length];
    let named = |name: &str| name.encode_utf16().eq(class.iter().copied());
    if length == 0 || named("Progman") || named("WorkerW") {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: scalar geometry queries on a transient foreign HWND; a stale one fails cleanly.
    let (monitor, maximized) = unsafe {
        GetWindowRect(window, &mut rect).ok()?;
        (
            MonitorFromWindow(window, MONITOR_DEFAULTTONULL),
            IsZoomed(window).as_bool(),
        )
    };
    let info = monitor_info(monitor).ok()?;
    let area = bounds(info.monitorInfo.rcMonitor);
    let shell_confirmed = maximized && shell_fullscreen_window(key.handle);
    topology::covers(bounds(rect), area, maximized, shell_confirmed).then(|| device_name(&info))
}

thread_local! {
    /// Windows the shell hook reported entering full screen and not yet leaving it (UI thread only).
    static SHELL_FULLSCREEN: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes the shell hook's full-screen enter or leave (a destroyed window leaves). Returns whether the set
/// changed. Bounded: past 16 windows a new one is ignored rather than replacing one still full screen.
pub fn note_fullscreen(window: usize, entered: bool) -> bool {
    SHELL_FULLSCREEN.with_borrow_mut(|windows| {
        let known = windows.contains(&window);
        match (entered, known) {
            (true, false) if windows.len() < 16 => windows.push(window),
            (false, true) => windows.retain(|w| *w != window),
            _ => return false,
        }
        true
    })
}

pub fn shell_fullscreen_window(handle: usize) -> bool {
    SHELL_FULLSCREEN.with_borrow(|windows| windows.contains(&handle))
}

/// Whether Windows reports `key` as a full-screen app. The system-wide state (also exclusive Direct3D)
/// only sees the main monitor; the shell hook names a full-screen window on any monitor, but only
/// one that enters full screen while ROQA runs. A failed query reads as false.
pub fn shell_fullscreen(key: WindowKey) -> bool {
    shell_fullscreen_window(key.handle)
        // SAFETY: shell state query with an out value owned by the binding.
        || unsafe { SHQueryUserNotificationState() }
            .is_ok_and(|state| state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN)
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    handles: LPARAM,
) -> BOOL {
    // SAFETY: `monitors` passes its exclusively borrowed Vec for the duration of the enumeration.
    let handles = unsafe { &mut *(handles.0 as *mut Vec<HMONITOR>) };
    // Pushing within the reserved capacity never reallocates, so nothing here can unwind.
    if handles.len() < handles.capacity() {
        handles.push(monitor);
    }
    BOOL::from(true)
}

fn dpi_at(work: Bounds) -> Result<u32> {
    // A hidden HWND on the monitor observes its current DPI after scale changes since sign-in.
    // It is never shown or composed, and RAII destroys it on this same thread.
    let probe = NativeWindow::create_hidden(
        Bounds {
            x: work.x,
            y: work.y,
            width: 1,
            height: 1,
        },
        w!("ROQA DPI Probe"),
    )?;
    // SAFETY: the embedded PerMonitorV2 manifest applies to this owned live HWND.
    let dpi = unsafe { GetDpiForWindow(probe.0) };
    if dpi == 0 {
        return Err(Error::new(E_FAIL, "Cannot read current monitor DPI."));
    }
    Ok(dpi)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // A panic here never unwinds: release is `panic = "abort"` and the hook exits 70 first.
    dispatch(hwnd, message, wparam, lparam)
}

fn dispatch(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: callback HWND/parameters come from Windows; no pointer parameters are dereferenced here.
    unsafe {
        let percent = message == WM_POWERBROADCAST
            && wparam.0 == PBT_POWERSETTINGCHANGE as usize
            && lparam.0 != 0
            && (*(lparam.0 as *const POWERBROADCAST_SETTING)).PowerSetting
                == GUID_BATTERY_PERCENTAGE_REMAINING;
        if percent || message == WM_POWERBROADCAST && wparam.0 == PBT_APMPOWERSTATUSCHANGE as usize
        {
            // Every window gets the broadcast: one thread post until the host has read the status.
            if claim(&POWER_PENDING)
                && PostMessageW(None, POWER_STATUS, WPARAM(0), LPARAM(0)).is_err()
            {
                POWER_PENDING.store(false, Ordering::Release);
            }
            return LRESULT(1); // TRUE grants the broadcast
        }
        if message == WM_DEVICECHANGE && wparam.0 == DBT_DEVICEARRIVAL as usize && lparam.0 != 0 {
            let header = &*(lparam.0 as *const DEV_BROADCAST_HDR);
            let kind = header.dbch_devicetype.0;
            let interface = if kind == DBT_DEVTYP_DEVICEINTERFACE.0 {
                (*(lparam.0 as *const DEV_BROADCAST_DEVICEINTERFACE_W)).dbcc_classguid
            } else {
                GUID::zeroed()
            };
            let not_a_drive = kind == DBT_DEVTYP_VOLUME.0
                && (*(lparam.0 as *const DEV_BROADCAST_VOLUME)).dbcv_flags.0
                    & (DBTF_MEDIA.0 | DBTF_NET.0)
                    != 0;
            let bit = device_bit(kind, interface, not_a_drive);
            if bit == DRIVE_BIT {
                let volume = &*(lparam.0 as *const DEV_BROADCAST_VOLUME);
                DRIVE_MASK.fetch_or(volume.dbcv_unitmask & 0x03FF_FFFF, Ordering::AcqRel);
            }
            if bit != 0
                && DEVICE_BITS.fetch_or(bit, Ordering::AcqRel) == 0
                && PostMessageW(None, DEVICE, WPARAM(0), LPARAM(0)).is_err()
            {
                DEVICE_BITS.store(0, Ordering::Release);
            }
            return LRESULT(1);
        }
        if message == WM_DEVICECHANGE
            && wparam.0 == DBT_DEVICEREMOVECOMPLETE as usize
            && lparam.0 != 0
        {
            let header = &*(lparam.0 as *const DEV_BROADCAST_HDR);
            if header.dbch_devicetype.0 == DBT_DEVTYP_VOLUME.0 {
                let volume = &*(lparam.0 as *const DEV_BROADCAST_VOLUME);
                // One post wakes the host; the mask is read on every pass, so a failed post loses nothing.
                if REMOVED_MASK.fetch_or(volume.dbcv_unitmask & 0x03FF_FFFF, Ordering::AcqRel) == 0
                {
                    let _ = PostMessageW(None, DEVICE, WPARAM(0), LPARAM(0));
                }
            }
            return LRESULT(1);
        }
        if message == WM_HOTKEY && crate::keys::Keys::is_caps(wparam.0) {
            // Only a modal loop (a message box, a menu) dispatches it here; the host loop takes the hotkey before dispatch.
            // The key goes back at once so it toggles now, however many presses; only its pill waits for the host.
            if crate::keys::hand_back() {
                CAPS_PENDING.store(true, Ordering::Release);
            }
            return LRESULT(0);
        }
        if message == WM_INPUT {
            crate::click_key::raw(lparam);
            crate::mouse_sense::raw(lparam);
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        if message == WM_WTSSESSION_CHANGE {
            // A key-up can be lost across the lock screen or a user switch.
            crate::click_key::clear();
        }
        if message == WM_COPYDATA && lparam.0 != 0 {
            let data = &*(lparam.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
            // Bounded before reading: a notify line is at most `NOTIFY_CHARS` (two units each for safety).
            let cap = match data.dwData {
                crate::agent::NOTIFY_TAG => crate::agent::NOTIFY_CHARS * 4,
                crate::agent::ASK_TAG => crate::agent::ASK_BYTES,
                crate::agent::PROJECT_TAG
                    if data.cbData as usize <= crate::agent::PROJECT_BYTES =>
                {
                    crate::agent::PROJECT_BYTES
                }
                _ => return LRESULT(0),
            };
            if data.lpData.is_null() {
                return LRESULT(0);
            }
            let bytes = std::slice::from_raw_parts(
                data.lpData as *const u8,
                (data.cbData as usize).min(cap),
            );
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            let text = String::from_utf16_lossy(&units);
            if data.dwData != crate::agent::NOTIFY_TAG {
                return LRESULT(crate::agent::receive_message(data.dwData, &text).into());
            }
            if let Some(line) = crate::agent::notify_text(&text) {
                NOTIFY
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get_or_insert(line);
            }
            return LRESULT(1);
        }
        if message == crate::tray::CALLBACK {
            // The shell may send this past the host loop: post it there, where the menu can reach the host.
            if crate::tray::wants_menu(lparam) {
                let _ = PostMessageW(Some(hwnd), crate::tray::MENU, WPARAM(0), LPARAM(0));
            } else if crate::tray::wants_show(lparam) {
                let _ = PostMessageW(Some(hwnd), crate::tray::SHOW, WPARAM(0), LPARAM(0));
            }
            return LRESULT(0);
        }
        if message == WM_ENDSESSION && wparam.0 != 0 {
            // Signing out or shutting down: the process may end as soon as this returns.
            let _ = crate::store::save_unsaved();
            crate::taskbar::restore();
            return LRESULT(0);
        }
        if message == WM_CLIPBOARDUPDATE {
            CLIP_RETRIED.store(false, Ordering::Release);
            if claim(&CLIP_PENDING) && PostMessageW(None, CLIPBOARD, WPARAM(0), LPARAM(0)).is_err()
            {
                CLIP_PENDING.store(false, Ordering::Release);
            }
            return LRESULT(0);
        }
        let display = (message == WM_POWERBROADCAST
            && wparam.0 == PBT_POWERSETTINGCHANGE as usize
            && lparam.0 != 0)
            .then(|| {
                let setting = &*(lparam.0 as *const POWERBROADCAST_SETTING);
                (setting.PowerSetting, setting.Data[0])
            });
        if message == WM_WTSSESSION_CHANGE
            && matches!(wparam.0 as u32, WTS_SESSION_LOCK | WTS_SESSION_UNLOCK)
        {
            LOCKED.store(wparam.0 as u32 == WTS_SESSION_LOCK, Ordering::Relaxed);
        }
        if wakes(message, wparam.0, display) {
            if claim(&WAKE_PENDING) && PostMessageW(None, WAKE, WPARAM(0), LPARAM(0)).is_err() {
                WAKE_PENDING.store(false, Ordering::Release);
            }
            return LRESULT(isize::from(message == WM_POWERBROADCAST));
        }
        if message == WM_DPICHANGED && layered(hwnd) {
            return LRESULT(0); // it only follows a surface or the pointer to another monitor
        }
        if let Some(reconnect) =
            repositions(message, wparam, TASKBAR_CREATED.load(Ordering::Relaxed))
        {
            if message != DOCK_SPACE_CHANGED {
                crate::click_key::clear(); // a display change can lose a key-up too
            }
            let _ = PostMessageW(
                Some(hwnd),
                REPOSITION,
                WPARAM(reconnect.into()),
                LPARAM(message as isize),
            );
            // WM_POWERBROADCAST is handled by returning TRUE; the others by returning 0.
            return LRESULT(isize::from(message == WM_POWERBROADCAST));
        }
        match message {
            WM_CTLCOLOREDIT => {
                let brush = GetPropW(hwnd, w!("ROQA.EditBrush"));
                if !brush.is_invalid() {
                    let context = HDC(wparam.0 as *mut _);
                    SetTextColor(
                        context,
                        COLORREF(GetPropW(hwnd, w!("ROQA.EditInk")).0 as usize as u32),
                    );
                    SetBkColor(
                        context,
                        COLORREF(GetPropW(hwnd, w!("ROQA.EditFill")).0 as usize as u32),
                    );
                    LRESULT(brush.0 as isize)
                } else {
                    DefWindowProcW(hwnd, message, wparam, lparam)
                }
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                // BeginPaint, not ValidateRect: only it clears the region a hidden layered window (the notch shadow,
                // made hidden) keeps; otherwise WM_PAINT comes back forever and the host thread never idles.
                let mut paint = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut paint);
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = PostMessageW(Some(hwnd), CLOSE_SURFACE, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if wparam.0 & 0xffff == WA_INACTIVE as usize {
                    let _ = PostMessageW(Some(hwnd), DEACTIVATED, WPARAM(0), LPARAM(0));
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_CANCELMODE | WM_CAPTURECHANGED => {
                let _ = PostMessageW(Some(hwnd), PRESS_LOST, WPARAM(0), LPARAM(0));
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            #[cfg(debug_assertions)]
            PANIC_PROBE => panic!("Intentional callback-boundary probe"),
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

/// A window that only follows another one or the pointer: an overlay picture or the notch's shadow.
fn layered(window: HWND) -> bool {
    // SAFETY: scalar style query on the window this message is for.
    unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 }
}

/// Puts `window` right behind `front`; nothing when it is already there.
pub fn put_behind(window: HWND, front: HWND) {
    // SAFETY: scalar order query and a move in the order alone, on this process's own window; never activates.
    unsafe {
        if GetWindow(front, GW_HWNDNEXT).ok() != Some(window) {
            put(window, front);
        }
    }
}

/// Puts `window` above every other one that stays on top, unless none of `under` is in front of it.
pub fn put_in_front(window: HWND, under: &[HWND]) {
    let mut above = window;
    // SAFETY: scalar order queries, then a move in the order alone; never activates.
    unsafe {
        while let Ok(next) = GetWindow(above, GW_HWNDPREV) {
            if under.contains(&next) {
                return put(window, HWND_TOPMOST);
            }
            above = next;
        }
    }
}

fn put(window: HWND, after: HWND) {
    // SAFETY: a move in the window order alone, on this process's own window; a refusal leaves the old order.
    let _ = unsafe {
        SetWindowPos(
            window,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    };
}

/// Messages after which the host re-reads the topology and the clock: display, DPI, settings and
/// time changes; resume, which re-arms the clock whether or not the monotonic clock counted the
/// sleep (wait timeouts do not) and re-reads monitors changed while asleep; and a recreated
/// taskbar (Explorer restart), which can change the work area. Every surface receives these
/// broadcasts; the host coalesces the posts. `Some(true)` for resume and a new taskbar, after which
/// media and audio may have missed events and reconnect.
fn repositions(message: u32, wparam: WPARAM, taskbar_created: u32) -> Option<bool> {
    match message {
        DOCK_SPACE_CHANGED => (wparam.0 == ABN_POSCHANGED as usize).then_some(false),
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_TIMECHANGE => {
            Some(false)
        }
        // Sent on every resume, with or without a user present; suspend changes nothing visible.
        WM_POWERBROADCAST => (wparam.0 == PBT_APMRESUMEAUTOMATIC as usize).then_some(true),
        _ => (taskbar_created != 0 && message == taskbar_created).then_some(true),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shell_full_screen_windows_are_kept_until_they_leave_and_bounded() {
        use super::{note_fullscreen, shell_fullscreen_window};
        assert!(note_fullscreen(7, true));
        assert!(!note_fullscreen(7, true));
        assert!(
            note_fullscreen(8, true),
            "a second monitor's app does not replace the first"
        );
        assert!(shell_fullscreen_window(7) && shell_fullscreen_window(8));
        assert!(!note_fullscreen(9, false));
        assert!(note_fullscreen(7, false));
        assert!(!shell_fullscreen_window(7) && shell_fullscreen_window(8));
        for window in 100..120 {
            note_fullscreen(window, true);
        }
        assert!(!shell_fullscreen_window(119) && shell_fullscreen_window(8));
    }

    /// Every private message id is `WM_APP` plus a number, spread over many files: no two may share one.
    #[test]
    fn every_wm_app_id_is_distinct() {
        fn scan(dir: &std::path::Path, seen: &mut Vec<(u32, String)>) {
            let needle = format!("{} + ", "WM_APP");
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    scan(&path, seen);
                    continue;
                }
                for line in std::fs::read_to_string(&path).unwrap_or_default().lines() {
                    let code = line.trim_start();
                    if code.starts_with("//") {
                        continue;
                    }
                    if let Some((_, tail)) = code.split_once(needle.as_str()) {
                        let digits: String =
                            tail.chars().take_while(char::is_ascii_digit).collect();
                        seen.push((digits.parse().unwrap(), path.display().to_string()));
                    }
                }
            }
        }
        let mut seen = Vec::new();
        scan(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut seen,
        );
        assert!(seen.len() > 20, "the scan found the ids");
        for (at, (id, file)) in seen.iter().enumerate() {
            let twin = seen[..at].iter().find(|(other, _)| other == id);
            assert!(
                twin.is_none(),
                "message id {id} is used in {file} and in {}",
                twin.unwrap().1
            );
        }
    }

    #[test]
    fn device_arrivals_map_to_one_alert_each() {
        use super::*;
        let none = GUID::zeroed();
        assert_eq!(device_bit(DBT_DEVTYP_VOLUME.0, none, false), DRIVE_BIT);
        assert_eq!(device_bit(DBT_DEVTYP_VOLUME.0, none, true), 0); // a disc going in
        assert_eq!(
            device_bit(DBT_DEVTYP_DEVICEINTERFACE.0, CAMERA, false),
            CAMERA_BIT
        );
        assert_eq!(
            device_bit(DBT_DEVTYP_DEVICEINTERFACE.0, SPEAKER, false),
            SPEAKER_BIT
        );
        assert_eq!(device_bit(DBT_DEVTYP_DEVICEINTERFACE.0, none, false), 0);
    }
    use super::*;

    /// The class can be registered once: tests that make a window take turns.
    static CLASS_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A notch shadow made and kept hidden (a full-screen app on its monitor) paints once, not in a loop that kept
    /// the host thread busy and its wait unreached.
    #[test]
    fn a_hidden_shadow_paints_once_not_forever() {
        let _turn = CLASS_TURN.lock();
        let _class = WindowClass::register().unwrap();
        let shadow = NativeWindow::create_shadow(Bounds {
            x: 0,
            y: 0,
            width: 40,
            height: 20,
        })
        .unwrap();
        let mut paints = 0;
        let mut message = MSG::default();
        // SAFETY: this thread's own queue; every message is dispatched to the window made above.
        unsafe {
            while paints < 50 && PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                paints += usize::from(message.message == WM_PAINT);
                DispatchMessageW(&message);
            }
        }
        drop(shadow);
        assert!(paints <= 1, "{paints} paints");
    }

    /// The creature's place: right behind its home, or in front of both; asking again changes nothing. A layered
    /// window that meets another scale does not report a new desktop.
    #[test]
    fn an_overlay_goes_behind_one_window_or_in_front_of_all() {
        let _turn = CLASS_TURN.lock();
        let _class = WindowClass::register().unwrap();
        let [notch, dock, creature] =
            ["Notch", "Dock", "Creature"].map(|n| NativeWindow::create_overlay(n, None).unwrap());
        let above = |a: HWND, b: HWND| {
            let mut at = a;
            // SAFETY: scalar order queries.
            while let Ok(next) = unsafe { GetWindow(at, GW_HWNDNEXT) } {
                if next == b {
                    return true;
                }
                at = next;
            }
            false
        };
        for home in [notch.0, dock.0] {
            for _ in 0..2 {
                put_behind(creature.0, home);
                // SAFETY: scalar order query.
                let next = unsafe { GetWindow(home, GW_HWNDNEXT) }.ok();
                assert_eq!(next, Some(creature.0));
            }
            for _ in 0..2 {
                put_in_front(creature.0, &[notch.0, dock.0]);
                assert!(above(creature.0, notch.0) && above(creature.0, dock.0));
            }
        }
        let mut message = MSG::default();
        let rect = RECT::default();
        // SAFETY: this thread's own live windows and queue; the rectangle outlives the send.
        unsafe {
            let at = LPARAM(&raw const rect as isize);
            SendMessageW(
                creature.0,
                WM_DPICHANGED,
                Some(WPARAM(144 << 16 | 144)),
                Some(at),
            );
            let posted = PeekMessageW(
                &mut message,
                Some(creature.0),
                REPOSITION,
                REPOSITION,
                PM_REMOVE,
            );
            assert!(!posted.as_bool());
        }
    }

    #[test]
    fn one_power_post_serves_every_window_until_the_host_reads() {
        let pending = AtomicBool::new(false);
        // Many windows get the same broadcast: only the first posts.
        let posts = (0..6).filter(|_| claim(&pending)).count();
        assert_eq!(posts, 1);
        // After the host reads, the next change posts again, once.
        pending.store(false, Ordering::Release);
        assert!(claim(&pending) && !claim(&pending));
    }

    #[test]
    fn a_flag_whose_post_was_dropped_is_still_read_once_by_the_pass() {
        // The post was lost (a modal loop): the flag stays set, no later change posts, and the pass reads it.
        assert!(claim(&CLIP_PENDING) && !claim(&CLIP_PENDING));
        assert!(clip_read() && !clip_read(), "read once");
        assert!(claim(&CLIP_PENDING), "the next change posts again");
        assert!(clip_read());
    }

    #[test]
    fn unlock_and_display_on_wake_and_nothing_else_does() {
        let on = |v| Some((GUID_CONSOLE_DISPLAY_STATE, v));
        assert!(wakes(
            WM_WTSSESSION_CHANGE,
            WTS_SESSION_UNLOCK as usize,
            None
        ));
        assert!(!wakes(WM_WTSSESSION_CHANGE, 7, None)); // lock
        assert!(wakes(WM_POWERBROADCAST, 0, on(1)));
        assert!(!wakes(WM_POWERBROADCAST, 0, on(0)) && !wakes(WM_POWERBROADCAST, 0, on(2)));
        assert!(!wakes(
            WM_POWERBROADCAST,
            0,
            Some((windows::core::GUID::zeroed(), 1))
        ));
        assert!(!wakes(WM_NULL, 0, None));
    }

    #[test]
    fn repositions_on_display_resume_and_taskbar_recreation_and_only_the_last_two_reconnect() {
        let taskbar = 0xC123;
        for message in [
            WM_DPICHANGED,
            WM_DISPLAYCHANGE,
            WM_SETTINGCHANGE,
            WM_SYSCOLORCHANGE,
            WM_TIMECHANGE,
        ] {
            assert_eq!(repositions(message, WPARAM(0), taskbar), Some(false));
        }
        // Only resume and a new taskbar also reconnect media and audio.
        let resume = WPARAM(PBT_APMRESUMEAUTOMATIC as usize);
        assert_eq!(repositions(WM_POWERBROADCAST, resume, taskbar), Some(true));
        for event in [PBT_APMSUSPEND, PBT_APMRESUMESUSPEND, PBT_POWERSETTINGCHANGE] {
            let event = WPARAM(event as usize);
            assert_eq!(repositions(WM_POWERBROADCAST, event, taskbar), None);
        }
        assert_eq!(repositions(taskbar, WPARAM(0), taskbar), Some(true));
        // An unregistered message (0) must never match WM_NULL.
        assert_eq!(repositions(WM_NULL, WPARAM(0), 0), None);
        assert_eq!(repositions(WM_MOUSEMOVE, WPARAM(0), taskbar), None);
    }
}
