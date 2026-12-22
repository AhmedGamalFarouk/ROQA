//! The OS side of the Shelf's Copied list: the clipboard-update listener on a notch window (event driven, no
//! polling), reading and writing Unicode text. Text the source marks as private (password managers) is skipped.
//! An app may promise data and make it only when asked, so every read, the screenshot pill's too, runs on one short
//! worker: the host never waits for the app that copied. Nothing here logs clipboard contents.

use std::sync::{Mutex, PoisonError};
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
                RemoveClipboardFormatListener, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
            Threading::GetCurrentThreadId,
        },
    },
    core::w,
};

/// `CF_UNICODETEXT`.
const TEXT: u32 = 13;
/// Longest text read, in UTF-16 units: one past `clipboard::MAX_UNITS`, so `Clips::add` sees a longer copy as
/// cut and a huge copy is never scanned.
const READ_UNITS: usize = crate::clipboard::MAX_UNITS + 1;

/// Starts (or stops) `WM_CLIPBOARDUPDATE` for `hwnd`. Repeating either is harmless.
pub fn watch(hwnd: HWND, on: bool) {
    // SAFETY: our own live window handle.
    let _ = unsafe {
        if on {
            AddClipboardFormatListener(hwnd)
        } else {
            RemoveClipboardFormatListener(hwnd)
        }
    };
}

/// The clipboard may be held by its writer: one try, never a wait; a busy clipboard skips the copy.
fn open(hwnd: Option<HWND>) -> bool {
    // SAFETY: our own live window handle, or none.
    unsafe { OpenClipboard(hwnd) }.is_ok()
}

/// What one clipboard change is read for.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Ask {
    text: bool,
    image: bool,
}

/// The one reader: two would keep the clipboard from each other.
#[derive(Default)]
struct Reader(Mutex<Work>);
#[derive(Default)]
struct Work {
    running: bool,
    /// The newest change while a read runs.
    next: Option<Ask>,
}

impl Reader {
    fn work(&self) -> std::sync::MutexGuard<'_, Work> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `read` for `ask` on a worker and returns at once. While one runs only the newest change is kept, also one
    /// that asks for nothing, so a copy made while paused is not read later.
    fn ask(&'static self, ask: Ask, read: impl Fn(Ask) + Send + 'static) {
        {
            let mut work = self.work();
            if work.running {
                work.next = Some(ask);
                return;
            }
            if ask == Ask::default() {
                return;
            }
            work.running = true;
        }
        let spawned = std::thread::Builder::new()
            .name("roqa-clipboard".into())
            .spawn(move || {
                let mut ask = ask;
                loop {
                    read(ask);
                    let mut work = self.work();
                    match work.next.take().filter(|next| *next != Ask::default()) {
                        Some(next) => ask = next,
                        None => {
                            work.running = false;
                            return;
                        }
                    }
                }
            });
        if spawned.is_err() {
            *self.work() = Work::default();
        }
    }
}

static READER: Reader = Reader(Mutex::new(Work {
    running: false,
    next: None,
}));
/// Texts the worker read since the host last looked, in memory only.
static TEXTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The clipboard changed: a screenshot's image is read for the pill, and its text when `text` (capture is on). The
/// formats are checked first, which opens nothing. The worker wakes the host when it has something.
pub fn check(text: bool) {
    // SAFETY: plain format queries and the calling thread's id; none opens the clipboard.
    let (ask, host) = unsafe {
        let shared = !excluded();
        (
            Ask {
                text: shared && text && IsClipboardFormatAvailable(TEXT).is_ok(),
                image: shared && crate::shot_os::waiting(),
            },
            GetCurrentThreadId(),
        )
    };
    READER.ask(ask, move |ask| {
        let mut found = ask.image && crate::shot_os::check();
        if ask.text {
            match read() {
                Read::Text(text) => {
                    TEXTS
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(text);
                    found = true;
                }
                Read::Busy => {
                    crate::native_window::clip_again();
                    found = true;
                }
                Read::Nothing => {}
            }
        }
        if found {
            crate::native_window::post_wake(host, crate::native_window::CLIPBOARD);
        }
    });
}

/// The texts read since the last pass, oldest first.
pub fn take() -> Vec<String> {
    std::mem::take(&mut *TEXTS.lock().unwrap_or_else(PoisonError::into_inner))
}

/// What `read` found.
enum Read {
    Text(String),
    /// No text, or a private source.
    Nothing,
    /// Its writer held it: the host asks again once (`native_window::clip_again`).
    Busy,
}

/// The current clipboard text, if any. Only on the worker: it waits for the app that copied.
fn read() -> Read {
    if !open(None) {
        return Read::Busy;
    }
    // SAFETY: the clipboard is open until the close below.
    let text = unsafe { read_open() };
    // SAFETY: balances the successful open above.
    let _ = unsafe { CloseClipboard() };
    text.map_or(Read::Nothing, Read::Text)
}

/// # Safety
/// The clipboard must be open on this thread.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the clipboard worker alone"
)]
unsafe fn read_open() -> Option<String> {
    // SAFETY: the clipboard is open (caller contract); handles are used only while it is.
    unsafe {
        IsClipboardFormatAvailable(TEXT).ok()?;
        if private() {
            return None;
        }
        let global = HGLOBAL(GetClipboardData(TEXT).ok()?.0);
        let units = GlobalLock(global).cast::<u16>();
        if units.is_null() {
            return None;
        }
        let room = (GlobalSize(global) / 2).min(READ_UNITS);
        let mut len = 0;
        while len < room && *units.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(units, len));
        let _ = GlobalUnlock(global);
        Some(text)
    }
}

/// The copy source asked to stay out of monitors (`ExcludeClipboardContentFromMonitorProcessing`).
fn excluded() -> bool {
    // SAFETY: registers (or finds) a named format and asks whether it is there; neither opens the clipboard.
    unsafe {
        IsClipboardFormatAvailable(RegisterClipboardFormatW(w!(
            "ExcludeClipboardContentFromMonitorProcessing"
        )))
        .is_ok()
    }
}

/// The copy source asked to stay out of monitors (`excluded`) or history (`CanIncludeInClipboardHistory` = 0; one that
/// cannot be read counts as 0).
///
/// # Safety
/// The clipboard must be open on this thread, the clipboard worker.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the clipboard worker alone"
)]
pub unsafe fn private() -> bool {
    if excluded() {
        return true;
    }
    // SAFETY: the clipboard is open (caller contract).
    unsafe {
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if IsClipboardFormatAvailable(history).is_err() {
            return false;
        }
        let Ok(data) = GetClipboardData(history) else {
            return true;
        };
        let global = HGLOBAL(data.0);
        let value = GlobalLock(global).cast::<u32>();
        if value.is_null() {
            return true;
        }
        let allowed = GlobalSize(global) >= size_of::<u32>() && value.read_unaligned() != 0;
        let _ = GlobalUnlock(global);
        !allowed
    }
}

/// Puts `text` on the clipboard as Unicode text; false when it could not.
pub fn write(hwnd: HWND, text: &str) -> bool {
    if !open(Some(hwnd)) {
        return false;
    }
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the clipboard is open until the close below; the block is ours until SetClipboardData takes it.
    let done = unsafe {
        let _ = EmptyClipboard();
        match GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            Ok(global) => {
                let target = GlobalLock(global).cast::<u16>();
                if target.is_null() {
                    let _ = GlobalFree(Some(global));
                    false
                } else {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
                    let _ = GlobalUnlock(global);
                    let set = SetClipboardData(TEXT, Some(HANDLE(global.0))).is_ok();
                    if !set {
                        let _ = GlobalFree(Some(global));
                    }
                    set
                }
            }
            Err(_) => false,
        }
    };
    // SAFETY: balances the successful open above.
    let _ = unsafe { CloseClipboard() };
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc::channel,
        time::{Duration, Instant},
    };

    const TEXT_ONLY: Ask = Ask {
        text: true,
        image: false,
    };
    const IMAGE_ONLY: Ask = Ask {
        text: false,
        image: true,
    };

    #[test]
    fn a_slow_source_never_holds_the_host_and_the_newest_change_is_read_after_it() {
        let reader: &'static Reader = Box::leak(Box::default());
        let (began, begins) = channel();
        let (answer, answers) = channel::<()>();
        // The first source answers only when told to; nothing here touches the clipboard.
        let start = Instant::now();
        reader.ask(TEXT_ONLY, move |ask| {
            began.send(ask == IMAGE_ONLY).unwrap();
            answers.recv().unwrap();
        });
        let wait = Duration::from_secs(5);
        assert_eq!(begins.recv_timeout(wait), Ok(false));
        let second = |_| panic!("one reader at a time");
        reader.ask(TEXT_ONLY, second);
        reader.ask(IMAGE_ONLY, second);
        assert!(start.elapsed() < wait, "asking returned while a read ran");
        assert!(begins.try_recv().is_err(), "the second waits for the first");
        answer.send(()).unwrap();
        assert_eq!(begins.recv_timeout(wait), Ok(true), "only the newest");
        answer.send(()).unwrap();
        let idle = Instant::now();
        while reader.work().running {
            assert!(idle.elapsed() < wait, "the worker ends");
            std::thread::yield_now();
        }
        assert!(begins.try_recv().is_err());
    }

    #[test]
    fn a_copy_made_while_paused_drops_the_one_that_waited() {
        let reader: &'static Reader = Box::leak(Box::default());
        let (began, begins) = channel();
        let (answer, answers) = channel::<()>();
        reader.ask(TEXT_ONLY, move |_| {
            began.send(()).unwrap();
            answers.recv().unwrap();
        });
        begins.recv().unwrap();
        reader.ask(TEXT_ONLY, |_| {});
        reader.ask(Ask::default(), |_| {});
        answer.send(()).unwrap();
        assert!(
            begins.recv().is_err(),
            "the worker ended without a second read"
        );
    }
}
