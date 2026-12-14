//! "Say when downloads finish": a change notification on the user's Downloads folder (`ReadDirectoryChangesW`, overlapped).
//! The thread pool waits on its event and, when it is set, reads the changes, queues the names of the files that got a
//! final name, and wakes the host; there is no ROQA-owned thread and no polling. The names live in RAM until the host
//! reads them. Off means no handle is open.

use std::{
    cell::UnsafeCell,
    ffi::c_void,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        GetFileAttributesW, OPEN_EXISTING, ReadDirectoryChangesW,
    },
    System::{
        IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
        Threading::{
            CloseThreadpoolWait, CreateEventW, CreateThreadpoolWait, PTP_CALLBACK_INSTANCE,
            PTP_WAIT, SetThreadpoolWait, WaitForThreadpoolWaitCallbacks,
        },
    },
};
use windows::core::HSTRING;

/// Posted to the host when files were saved; the host reads them on every pass.
pub const SAVED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 132;
/// File names a browser writes while it downloads; the file counts once it is renamed to a final name.
const TEMPORARY: [&str; 5] = [".crdownload", ".part", ".tmp", ".download", ".partial"];
/// `FILE_NOTIFY_INFORMATION::Action` values.
const ADDED: u32 = 1;
const RENAMED_TO: u32 = 5;
/// Names kept between host reads; a burst past this still counts.
const KEPT: usize = 16;
const NAME_CHARS: usize = 24;

/// What finished since the host last looked: the first file's name, and how many there were.
#[derive(Default)]
struct Queue {
    names: Vec<String>,
    count: usize,
}
static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    names: Vec::new(),
    count: 0,
});

/// The files saved since the last call: the first name and the count (0 when none).
pub fn saved() -> Option<(String, usize)> {
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    let first = queue.names.first().cloned()?;
    let count = queue.count;
    *queue = Queue::default();
    Some((first, count))
}

/// A pill's line, what a click on it opens, and whether that is one file to select in its folder.
type Target = (String, String, bool);
/// Pills that may still show: a queued one keeps its own target when a later download arrives.
/// The notice queue holds 3 plain lines, plus the one showing.
const TARGETS: usize = 4;
static TARGETS_KEPT: Mutex<Vec<Target>> = Mutex::new(Vec::new());

pub fn remember(text: &str, path: String, select: bool) {
    keep(
        &mut TARGETS_KEPT.lock().unwrap_or_else(PoisonError::into_inner),
        (text.to_owned(), path, select),
    );
}

/// Adds `entry`, replacing only one with the same line; past `TARGETS` the oldest goes.
fn keep(list: &mut Vec<Target>, entry: Target) {
    list.retain(|(shown, ..)| *shown != entry.0);
    if list.len() == TARGETS {
        list.remove(0);
    }
    list.push(entry);
}

/// What a click on the row showing `text` opens, when it is a pill `remember` made.
pub fn target(text: &str) -> Option<(String, bool)> {
    find(
        &TARGETS_KEPT.lock().unwrap_or_else(PoisonError::into_inner),
        text,
    )
}

fn find(list: &[Target], text: &str) -> Option<(String, bool)> {
    list.iter()
        .find(|(shown, ..)| shown == text)
        .map(|(_, path, select)| (path.clone(), *select))
}

/// The pill's line for `count` files, the first called `first`: `Report.pdf saved.` or `3 files saved.`.
pub fn line(first: &str, count: usize) -> String {
    if count > 1 {
        return format!("{count} files saved.");
    }
    let chars: Vec<char> = first.chars().collect();
    let name: String = if chars.len() > NAME_CHARS {
        // Middle-cut, so the extension stays: the start, an ellipsis, the end.
        let end = (NAME_CHARS - 1) / 2;
        let start = NAME_CHARS - 1 - end;
        chars[..start]
            .iter()
            .chain(&['\u{2026}'])
            .chain(&chars[chars.len() - end..])
            .collect()
    } else {
        first.to_owned()
    };
    format!("{name} saved.")
}

fn temporary(name: &str) -> bool {
    let lower = name.to_lowercase();
    TEMPORARY.iter().any(|ending| lower.ends_with(ending))
}

/// The names in a `FILE_NOTIFY_INFORMATION` chain that arrived as a final name (a new file, or a rename to one).
fn finished(buffer: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = 0;
    while at + 12 <= buffer.len() {
        let word = |offset: usize| {
            u32::from_le_bytes(
                buffer[at + offset..at + offset + 4]
                    .try_into()
                    .unwrap_or([0; 4]),
            )
        };
        let (next, action, bytes) = (word(0) as usize, word(4), word(8) as usize);
        let Some(units) = buffer.get(at + 12..at + 12 + bytes) else {
            break;
        };
        if matches!(action, ADDED | RENAMED_TO) {
            let wide: Vec<u16> = units
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            let name = String::from_utf16_lossy(&wide);
            if !temporary(&name) {
                found.push(name);
            }
        }
        if next == 0 {
            break;
        }
        at += next;
    }
    found
}

struct Inner {
    folder: String,
    dir: HANDLE,
    event: HANDLE,
    wait: PTP_WAIT,
    host: u32,
    stopping: AtomicBool,
    overlapped: UnsafeCell<OVERLAPPED>,
    /// DWORD-aligned room for the change records.
    buffer: UnsafeCell<[u32; 1024]>,
}
// SAFETY: the pool callback and `Inner::drop` are the only users; the callback re-arms the single read only while
// `stopping` is clear, and `drop` waits for the callback and the read before anything is freed.
// SAFETY: see above.
unsafe impl Send for Inner {}
// SAFETY: see above.
unsafe impl Sync for Inner {}

impl Inner {
    /// Asks Windows for the next change; the event is set when it comes.
    fn arm(&self) -> bool {
        // SAFETY: the handle, the overlapped and the buffer live as long as `self`, and no other read is pending.
        unsafe {
            ReadDirectoryChangesW(
                self.dir,
                self.buffer.get().cast(),
                size_of::<[u32; 1024]>() as u32,
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME,
                None,
                Some(self.overlapped.get()),
                None,
            )
            .is_ok()
        }
    }

    /// Hidden and system files, and folders, are not downloads.
    fn counts(&self, name: &str) -> bool {
        let path = HSTRING::from(format!("{}\\{name}", self.folder));
        // SAFETY: a scalar query on a path that lives through the call.
        let attributes = unsafe { GetFileAttributesW(&path) };
        attributes != u32::MAX
            && attributes
                & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_DIRECTORY.0)
                == 0
    }

    /// The event was set: read what changed, queue it, wake the host, listen again.
    fn changed(&self) {
        let mut bytes = 0;
        // SAFETY: the read that signalled the event is complete; the buffer holds `bytes` of records.
        let done =
            unsafe { GetOverlappedResult(self.dir, self.overlapped.get(), &mut bytes, false) };
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        if done.is_ok() && bytes > 0 {
            // SAFETY: `bytes` of the buffer were just written by Windows, and the next read has not started.
            let records = unsafe {
                std::slice::from_raw_parts(self.buffer.get().cast::<u8>(), bytes as usize)
            };
            let names: Vec<String> = finished(records)
                .into_iter()
                .filter(|name| self.counts(name))
                .collect();
            if !names.is_empty() {
                let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
                queue.count += names.len();
                let room = KEPT.saturating_sub(queue.names.len());
                queue.names.extend(names.into_iter().take(room));
                drop(queue);
                crate::native_window::post_wake(self.host, SAVED);
            }
        }
        if self.arm() {
            // SAFETY: the same wait object and event, set again for the next change.
            unsafe { SetThreadpoolWait(self.wait, Some(self.event), None) };
        }
    }
}

/// The pool's callback: `context` is the `Inner` that `Watch` keeps alive until the callback is done.
unsafe extern "system" fn ready(
    _: PTP_CALLBACK_INSTANCE,
    context: *mut c_void,
    _: PTP_WAIT,
    _: u32,
) {
    // SAFETY: `context` is the pointer `Watch::start` made from its boxed `Inner`, which `Drop` keeps until this returns.
    unsafe { &*(context as *const Inner) }.changed();
}

/// An open watch on the Downloads folder; dropping it closes the handle.
pub struct Watch {
    /// Held for its `Drop`, which closes the watch.
    _inner: Box<Inner>,
}

impl Watch {
    /// Starts watching `folder`; `host` is the thread the wake goes to.
    pub fn start(folder: &str, host: u32) -> Option<Self> {
        let path = HSTRING::from(folder);
        // SAFETY: a plain directory open; the handles made here are owned by the `Inner` that closes them.
        let dir = unsafe {
            CreateFileW(
                &path,
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
        }
        .ok()
        .filter(|dir| *dir != INVALID_HANDLE_VALUE)?;
        // SAFETY: a manual-reset event, closed with the watch.
        let Ok(event) = (unsafe { CreateEventW(None, true, false, None) }) else {
            // SAFETY: the directory handle made above.
            let _ = unsafe { CloseHandle(dir) };
            return None;
        };
        let mut inner = Box::new(Inner {
            folder: folder.to_owned(),
            dir,
            event,
            wait: PTP_WAIT::default(),
            host,
            stopping: AtomicBool::new(false),
            overlapped: UnsafeCell::new(OVERLAPPED {
                hEvent: event,
                ..Default::default()
            }),
            buffer: UnsafeCell::new([0; 1024]),
        });
        let context = (&raw const *inner).cast_mut().cast();
        // SAFETY: the context outlives the wait object: `Inner::drop` stops the wait and waits for its callback first.
        let wait = unsafe { CreateThreadpoolWait(Some(ready), Some(context), None) }.ok()?;
        inner.wait = wait; // on an early return `Inner::drop` closes both handles
        if !inner.arm() {
            return None;
        }
        // SAFETY: the wait object and event were just made.
        unsafe { SetThreadpoolWait(wait, Some(event), None) };
        Some(Self { _inner: inner })
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        // SAFETY: no new callback is queued and a running one is waited for (it may have re-armed the wait, so it is
        // cleared again); then the pending read is cancelled and waited for (it finishes at once); only then is
        // anything closed or freed.
        unsafe {
            if !self.wait.is_invalid() {
                SetThreadpoolWait(self.wait, None, None);
                WaitForThreadpoolWaitCallbacks(self.wait, true);
                SetThreadpoolWait(self.wait, None, None);
            }
            let _ = CancelIoEx(self.dir, Some(self.overlapped.get()));
            let mut bytes = 0;
            let _ = GetOverlappedResult(self.dir, self.overlapped.get(), &mut bytes, true);
            if !self.wait.is_invalid() {
                CloseThreadpoolWait(self.wait);
            }
            let _ = CloseHandle(self.event);
            let _ = CloseHandle(self.dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str, path: &str) -> Target {
        (text.to_owned(), path.to_owned(), true)
    }

    #[test]
    fn a_later_download_keeps_the_earlier_target() {
        let mut list = Vec::new();
        keep(&mut list, entry("A.pdf saved.", "C:\\A.pdf"));
        keep(&mut list, entry("B.pdf saved.", "C:\\B.pdf"));
        assert_eq!(
            find(&list, "A.pdf saved."),
            Some(("C:\\A.pdf".into(), true))
        );
        assert_eq!(
            find(&list, "B.pdf saved."),
            Some(("C:\\B.pdf".into(), true))
        );
        // The same line again replaces its own entry only.
        keep(&mut list, entry("A.pdf saved.", "C:\\A2.pdf"));
        assert_eq!(list.len(), 2);
        assert_eq!(
            find(&list, "A.pdf saved."),
            Some(("C:\\A2.pdf".into(), true))
        );
    }

    #[test]
    fn past_the_bound_the_oldest_target_goes() {
        let mut list = Vec::new();
        for n in 0..=TARGETS {
            keep(
                &mut list,
                entry(&format!("{n} saved."), &format!("C:\\{n}")),
            );
        }
        assert_eq!(list.len(), TARGETS);
        assert_eq!(find(&list, "0 saved."), None);
        assert!(find(&list, &format!("{TARGETS} saved.")).is_some());
    }

    fn record(action: u32, name: &str, last: bool) -> Vec<u8> {
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let size = 12 + wide.len();
        let next = if last { 0 } else { size as u32 };
        [
            next.to_le_bytes(),
            action.to_le_bytes(),
            (wide.len() as u32).to_le_bytes(),
        ]
        .concat()
        .into_iter()
        .chain(wide)
        .collect()
    }

    #[test]
    fn a_browser_temp_name_counts_only_once_it_is_renamed() {
        let buffer = [
            record(ADDED, "Report.pdf.crdownload", false),
            record(ADDED, "movie.mp4.part", false),
            record(3, "Report.pdf.crdownload", false), // modified: never counts
            record(RENAMED_TO, "Report.pdf", false),
            record(ADDED, "notes.txt", true),
        ]
        .concat();
        assert_eq!(finished(&buffer), ["Report.pdf", "notes.txt"]);
        assert!(finished(&[0; 5]).is_empty(), "a short buffer is nothing");
    }

    #[test]
    fn one_file_is_named_a_burst_is_counted_and_a_long_name_is_cut_in_the_middle() {
        assert_eq!(line("Report.pdf", 1), "Report.pdf saved.");
        assert_eq!(line("Report.pdf", 3), "3 files saved.");
        let cut = line("a-very-long-quarterly-report-final.pdf", 1);
        assert_eq!(cut, "a-very-long-\u{2026}t-final.pdf saved.");
    }

    #[test]
    fn the_queue_merges_a_burst_and_reads_once() {
        let mut queue = QUEUE.lock().unwrap();
        *queue = Queue::default();
        queue.names.extend(["a.txt".to_owned(), "b.txt".to_owned()]);
        queue.count = 2;
        drop(queue);
        assert_eq!(saved(), Some(("a.txt".to_owned(), 2)));
        assert_eq!(saved(), None);
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test makes and renames files in its own temporary folder"
    )]
    fn a_real_folder_reports_a_renamed_file_and_closing_the_watch_releases_it() {
        use windows::Win32::{
            System::Threading::GetCurrentThreadId,
            UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, QS_POSTMESSAGE},
        };
        let dir = std::env::temp_dir().join(format!("roqa-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let folder = dir.to_string_lossy().into_owned();
        *QUEUE.lock().unwrap() = Queue::default();
        // SAFETY: a scalar thread id query; the watch posts its wake to this thread.
        let host = unsafe { GetCurrentThreadId() };
        let watch = Watch::start(&folder, host).expect("a watch");
        std::fs::write(dir.join("a.zip.crdownload"), b"x").unwrap();
        std::fs::rename(dir.join("a.zip.crdownload"), dir.join("a.zip")).unwrap();
        // Waits on the wake the watch posts, not on a timer.
        let mut seen = None;
        for _ in 0..10 {
            // SAFETY: waits on this thread's own queue and takes one message of the wake's id.
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::MsgWaitForMultipleObjects(
                    None,
                    false,
                    3000,
                    QS_POSTMESSAGE,
                );
                let _ = PeekMessageW(&mut MSG::default(), None, SAVED, SAVED, PM_REMOVE);
            }
            seen = saved();
            if seen.is_some() {
                break;
            }
        }
        assert_eq!(seen, Some(("a.zip".to_owned(), 1)));
        drop(watch);
        // The directory handle is closed: the folder can go.
        std::fs::remove_dir_all(&dir).expect("the folder is released");
    }
}
