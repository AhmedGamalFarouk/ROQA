//! Settings "Hide Windows taskbar": while ROQA runs, every taskbar (the main one and one per extra monitor) is hidden
//! and set to auto-hide, so its reserved space goes back to apps. Explorer show events re-hide the exact taskbar.
//! ROQA restores the owner's auto-hide choice when it quits, signs out or turns the switch off. If ROQA crashes
//! or is killed, the watcher (`--taskbar <pid> <state>`) restores it after the process exits, and after a crash opens
//! ROQA again (`crash.rs`); without a watcher nothing is hidden. A power cut takes both, and Explorer may be down when either puts it back, so the owner's
//! choice also waits in a small file until Windows confirms it: the watcher tries again, then the next start does.
//! `scripts/recovery.ps1` exercises each of these on the real desktop.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MonitorFromWindow},
    System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        GetCurrentProcess, INFINITE, InitializeProcThreadAttributeList,
        LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS,
        PROCESS_CREATE_PROCESS, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, STARTUPINFOEXW, STARTUPINFOW,
        SetProcessWorkingSetSize, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
    },
    UI::{
        Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage},
        WindowsAndMessaging::{
            FindWindowExW, GWL_EXSTYLE, GetClassNameW, GetShellWindow, GetWindowLongPtrW,
            GetWindowThreadProcessId, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindowAsync,
            WS_EX_TOPMOST,
        },
    },
};
use windows::core::{PCWSTR, PWSTR, w};

/// ROQA has the taskbar hidden now; the owner's appbar state to put back is `SAVED`.
static HIDDEN: AtomicBool = AtomicBool::new(false);
static SAVED: AtomicU32 = AtomicU32::new(0);
const TRAY_CLASSES: [PCWSTR; 2] = [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")];

fn appbar(message: u32, state: u32) -> u32 {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        lParam: LPARAM(state as isize),
        ..Default::default()
    };
    // SAFETY: `data` is a live, sized APPBARDATA; the shell reads or fills it in place.
    unsafe { SHAppBarMessage(message, &mut data) as u32 }
}

/// Shows or hides every taskbar window.
fn show_all(show: bool) {
    for class in TRAY_CLASSES {
        let mut after = None;
        // SAFETY: a top-level window search and show by class; a window that vanished meanwhile only fails the call.
        while let Ok(window) = unsafe { FindWindowExW(None, after, class, None) } {
            // SAFETY: as above; showing or hiding another process's window is a plain posted request.
            let _ =
                unsafe { ShowWindowAsync(window, if show { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
            after = Some(window);
        }
    }
}

/// The taskbar on the monitor `window` is on, while it shows (or waits past the screen's edge) and stays on top.
pub fn beside(window: HWND) -> Option<HWND> {
    // SAFETY: a scalar monitor query on this process's own window.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    TRAY_CLASSES.into_iter().find_map(|class| {
        let mut after = None;
        // SAFETY: a top-level window search by class and scalar queries; a window that vanished meanwhile fails them.
        unsafe {
            while let Ok(bar) = FindWindowExW(None, after, class, None) {
                if MonitorFromWindow(bar, MONITOR_DEFAULTTONULL) == monitor
                    && IsWindowVisible(bar).as_bool()
                    && GetWindowLongPtrW(bar, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0
                {
                    return Some(bar);
                }
                after = Some(bar);
            }
        }
        None
    })
}

pub(crate) fn explorer_window(window: HWND) -> bool {
    let (mut shell, mut candidate) = (0, 0);
    // SAFETY: scalar process-id queries; a missing shell cannot be a source.
    unsafe {
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell));
        GetWindowThreadProcessId(window, Some(&mut candidate));
    }
    shell != 0 && shell == candidate
}

fn is_taskbar_class(class: &[u16]) -> bool {
    // SAFETY: TRAY_CLASSES contains only static NUL-terminated strings.
    TRAY_CLASSES
        .iter()
        .any(|name| class == unsafe { name.as_wide() })
}

fn has_taskbar_class(window: HWND) -> bool {
    let mut class = [0u16; 32];
    // SAFETY: writes only into the supplied buffer; an invalid window returns zero.
    let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
    is_taskbar_class(&class[..length])
}

pub(crate) fn is_taskbar(window: HWND) -> bool {
    has_taskbar_class(window) && explorer_window(window)
}

pub(crate) fn shown(window: HWND) {
    // By class only, as `show_all`: a restarted Explorer shows its taskbar before it has a shell window to compare.
    if !hidden() || !has_taskbar_class(window) {
        return;
    }
    // SAFETY: visibility query and asynchronous hide work on foreign windows without waiting on Explorer.
    unsafe {
        if IsWindowVisible(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_HIDE);
        }
    }
}

/// The state with auto-hide on, which the shell then gives back to apps as work area.
fn hiding(state: u32) -> u32 {
    state | ABS_AUTOHIDE
}

/// The owner's state, kept here from before the hide until `put_back`; found later, nothing put it back.
fn mark() -> Option<PathBuf> {
    crate::store::default_path().map(|store| store.with_file_name("taskbar.roqa"))
}

/// The owner's state when Windows reports `now`. Auto-hide with a mark left behind is ROQA's own, from a run that a
/// power cut ended: the mark is the owner's choice. Without auto-hide the owner has chosen since.
fn original(mark: Option<&Path>, now: u32) -> u32 {
    mark.filter(|_| hiding(now) == now)
        .and_then(|mark| std::fs::read_to_string(mark).ok()?.trim().parse().ok())
        .unwrap_or(now)
}

/// Keeps the owner's `state` at `mark`. It is not flushed, so the host never waits on the disk; a torn mark reads as
/// none. A missing folder stays missing.
fn remember(mark: &Path, state: u32) {
    #[expect(
        clippy::disallowed_methods,
        reason = "one digit in ROQA's own file, never the store"
    )]
    if let Err(error) = std::fs::write(mark, state.to_string()) {
        eprintln!("Taskbar mark: {error}");
    }
}

/// True while ROQA suppresses the Windows taskbar, so nothing has to reserve space for it.
pub fn hidden() -> bool {
    HIDDEN.load(Relaxed)
}

/// Hides the taskbar again after Explorer made a new one (a restart, a new monitor); nothing when not hidden.
pub fn hide_again() {
    if hidden() {
        show_all(false);
    }
}

/// Puts the owner's taskbar back as it was; safe to call twice, and from the sign-out message. False when Windows
/// did not take it (Explorer is down).
pub fn restore() -> bool {
    !HIDDEN.swap(false, Relaxed) || put_back(SAVED.load(Relaxed))
}

/// Puts back what an earlier run could not: its mark is still there. Called once at start, before anything hides.
pub fn recover() {
    if let Some(mark) = mark().filter(|mark| mark.exists()) {
        put_back(original(Some(&mark), appbar(ABM_GETSTATE, 0)));
    }
}

/// The mark goes only once Explorer is up and reports `state`; until then this returns false.
fn put_back(state: u32) -> bool {
    appbar(ABM_SETSTATE, state);
    show_all(true);
    // SAFETY: scalar window queries; without a taskbar or a shell window Explorer is not up to hear the state.
    let up = unsafe {
        FindWindowExW(None, None, TRAY_CLASSES[0], None).is_ok() && !GetShellWindow().is_invalid()
    };
    let back = up && appbar(ABM_GETSTATE, 0) == state;
    if back && let Some(mark) = mark() {
        let _ = std::fs::remove_file(mark);
    }
    back
}

/// Starts the watcher: this exe with `--taskbar <pid> <state>`, inheriting no handle. It is parented to Explorer
/// so "end process tree" on ROQA cannot take it down too; if that fails it runs as a plain child.
fn start_watcher(state: u32) -> Option<crate::ipc::OwnedHandle> {
    let exe = std::env::current_exe().ok()?;
    let line = format!(
        "\"{}\" --taskbar {} {state}{}",
        exe.display(),
        std::process::id(),
        if crate::crash::returned() {
            " --returned"
        } else {
            ""
        }
    );
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let mut process = PROCESS_INFORMATION::default();
    let mut shell = 0;
    // SAFETY: a scalar process-id query on the shell window.
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell)) };
    // SAFETY: the parent handle is closed below; the attribute list lives in `list` until deleted, and `parent`
    // outlives CreateProcessW, which copies what it needs. The thread handle is closed here and the process
    // handle is owned by the result.
    unsafe {
        let parent = OpenProcess(PROCESS_CREATE_PROCESS, false, shell).ok();
        let mut created = false;
        if let Some(parent) = parent {
            let mut size = 0;
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
            let mut list = vec![0u8; size];
            let attributes = LPPROC_THREAD_ATTRIBUTE_LIST(list.as_mut_ptr().cast());
            if InitializeProcThreadAttributeList(Some(attributes), 1, None, &mut size).is_ok() {
                if UpdateProcThreadAttribute(
                    attributes,
                    0,
                    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                    Some(std::ptr::from_ref(&parent).cast()),
                    size_of_val(&parent),
                    None,
                    None,
                )
                .is_ok()
                {
                    let startup = STARTUPINFOEXW {
                        StartupInfo: STARTUPINFOW {
                            cb: size_of::<STARTUPINFOEXW>() as u32,
                            ..Default::default()
                        },
                        lpAttributeList: attributes,
                    };
                    created = CreateProcessW(
                        PCWSTR::null(),
                        Some(PWSTR(line.as_mut_ptr())),
                        None,
                        None,
                        false,
                        EXTENDED_STARTUPINFO_PRESENT,
                        None,
                        PCWSTR::null(),
                        &startup.StartupInfo,
                        &mut process,
                    )
                    .is_ok();
                }
                DeleteProcThreadAttributeList(attributes);
            }
            let _ = CloseHandle(parent);
        }
        if !created {
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                ..Default::default()
            };
            CreateProcessW(
                PCWSTR::null(),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                PROCESS_CREATION_FLAGS(0),
                None,
                PCWSTR::null(),
                &startup,
                &mut process,
            )
            .ok()?;
        }
        let _ = CloseHandle(process.hThread);
    }
    Some(crate::ipc::OwnedHandle(process.hProcess))
}

/// The taskbar hidden for as long as this lives, with its watcher.
pub struct Taskbar {
    watcher: crate::ipc::OwnedHandle,
}

/// Runs `hide` only once a watcher exists: no way back, no change to Windows.
fn guarded<W>(watcher: Option<W>, hide: impl FnOnce()) -> Option<W> {
    let watcher = watcher?;
    hide();
    Some(watcher)
}

/// True when Windows shows a main taskbar window (an auto-hidden one counts: it is still there to reveal).
pub fn visible() -> bool {
    // SAFETY: a top-level window search and a visibility query; a missing window is just false.
    unsafe {
        FindWindowExW(None, None, TRAY_CLASSES[0], None)
            .is_ok_and(|window| IsWindowVisible(window).as_bool())
    }
}

impl Taskbar {
    /// Hides the taskbar, or leaves Windows alone and returns `None` when the crash watcher will not start.
    pub fn hide() -> Option<Self> {
        let (now, mark) = (appbar(ABM_GETSTATE, 0), mark());
        let state = original(mark.as_deref(), now);
        let watcher = guarded(start_watcher(state), || {
            SAVED.store(state, Relaxed);
            HIDDEN.store(true, Relaxed);
            if hiding(now) != now {
                if let Some(mark) = &mark {
                    remember(mark, state);
                }
                appbar(ABM_SETSTATE, hiding(state));
            }
            show_all(false);
        })?;
        Some(Self { watcher })
    }
}

impl Drop for Taskbar {
    fn drop(&mut self) {
        // Not back yet: the watcher stays, and tries again once ROQA has ended.
        if restore() {
            // SAFETY: the watcher's own process handle, closed by its owner after this.
            let _ = unsafe { TerminateProcess(self.watcher.0, 0) };
        }
    }
}

/// The watcher: waits for ROQA (`pid`) to end however it ends, then puts the taskbar back to `state`. After a crash
/// it opens ROQA again; `returned`: a crash had already opened this one.
pub fn watch(pid: &str, state: &str, returned: bool) -> windows::core::Result<()> {
    let (Ok(pid), Ok(state)) = (pid.parse::<u32>(), state.parse::<u32>()) else {
        return Err(windows::core::Error::new(
            windows::Win32::Foundation::E_INVALIDARG,
            "Use: --taskbar <pid> <state>.",
        ));
    };
    let mut crashed = false;
    let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
    // SAFETY: a wait-and-query handle, used and closed here. ROQA already gone fails the open: restore now.
    unsafe {
        if let Ok(process) = OpenProcess(rights, false, pid) {
            // Asleep for hours: hand back the pages start-up touched.
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            #[expect(
                clippy::disallowed_methods,
                reason = "the watcher process has no UI thread; waiting for ROQA to end is its only job"
            )]
            let _ = WaitForSingleObject(process, INFINITE);
            crashed = crate::crash::ended_badly(process, returned);
            let _ = CloseHandle(process);
        }
    }
    // Explorer can be down or starting. shortcut: two minutes of tries, then the mark waits for ROQA's next start.
    for _ in 0..240 {
        if put_back(state) {
            break;
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "the watcher process has no UI thread or message loop to hear a new taskbar on"
        )]
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    // Only now: the new ROQA hides the taskbar again.
    if crashed {
        crate::crash::reopen(None);
    }
    Ok(())
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "a test writes temp files")]
mod tests {
    use super::*;

    #[test]
    fn only_primary_and_secondary_taskbar_classes_are_suppressed() {
        for (name, expected) in [
            ("Shell_TrayWnd", true),
            ("Shell_SecondaryTrayWnd", true),
            ("NotifyIconOverflowWindow", false),
            ("Shell_TrayWndExtra", false),
            ("", false),
        ] {
            assert_eq!(
                is_taskbar_class(&name.encode_utf16().collect::<Vec<_>>()),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn hiding_adds_auto_hide_and_keeps_the_rest() {
        const ALWAYS_ON_TOP: u32 = 2;
        assert_eq!(hiding(0), ABS_AUTOHIDE);
        assert_eq!(hiding(ALWAYS_ON_TOP), ALWAYS_ON_TOP | ABS_AUTOHIDE);
        assert_eq!(
            hiding(ABS_AUTOHIDE),
            ABS_AUTOHIDE,
            "already auto-hide: no change"
        );
    }

    #[test]
    fn a_power_cut_never_makes_roqas_auto_hide_the_owners_choice() {
        let dir = std::env::temp_dir().join(format!("roqa-taskbar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("taskbar.roqa");
        remember(&file, 2);
        assert!(!dir.exists(), "a removed folder is not made again");
        std::fs::create_dir_all(&dir).unwrap();
        let mark = Some(file.as_path());
        assert_eq!(original(mark, hiding(2)), hiding(2), "the owner's own");
        remember(&file, 2);
        assert_eq!(original(mark, hiding(2)), 2, "left by a power cut");
        assert_eq!(original(mark, 0), 0, "the owner chose since");
        // Quit put it back: from then on auto-hide is the owner's.
        std::fs::remove_file(&file).unwrap();
        assert_eq!(original(mark, hiding(0)), hiding(0));
        std::fs::File::create(&file).unwrap();
        assert_eq!(original(mark, hiding(0)), hiding(0), "a torn mark");
        assert_eq!(original(None, hiding(0)), hiding(0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_watcher_that_cannot_start_leaves_windows_alone() {
        let mut hidden = 0;
        assert!(guarded(None::<()>, || hidden += 1).is_none());
        assert_eq!(hidden, 0);
        assert!(guarded(Some(()), || hidden += 1).is_some());
        assert_eq!(hidden, 1);
    }

    #[test]
    fn a_bad_watcher_line_is_refused_before_anything_runs() {
        assert!(watch("x", "0", false).is_err() && watch("1", "", true).is_err());
    }
}
