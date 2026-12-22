//! "Say when downloads finish": a change notification on the user's Downloads folder (`ReadDirectoryChangesW`, overlapped).
//! The thread pool waits on its event and, when it is set, reads the changes, queues the names of the files that got a
//! final name, and wakes the host; ROQA keeps no thread of its own for it and never polls. The names live in RAM until the host
//! reads them. Off means no handle is open.

use std::{
    cell::UnsafeCell,
    ffi::c_void,
    mem::ManuallyDrop,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        GetFileAttributesExW, GetFileExInfoStandard, OPEN_EXISTING, ReadDirectoryChangesW,
        WIN32_FILE_ATTRIBUTE_DATA,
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
const TEMPORARY: [&str; 6] = [
    ".crdownload",
    ".opdownload",
    ".part",
    ".tmp",
    ".download",
    ".partial",
];
/// `FILE_NOTIFY_INFORMATION::Action` values.
const ADDED: u32 = 1;
const RENAMED_FROM: u32 = 4;
const RENAMED_TO: u32 = 5;
/// Names kept between host reads; a burst past this still counts.
const KEPT: usize = 16;
const NAME_CHARS: usize = 24;

/// What finished since the host last looked: the first file's folder and name, and how many there were.
#[derive(Default)]
struct Queue {
    folder: String,
    names: Vec<String>,
    count: usize,
}
static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    folder: String::new(),
    names: Vec::new(),
    count: 0,
});

/// The files saved since the last call: the folder and name of the first, and the count.
pub fn saved() -> Option<(String, String, usize)> {
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    let first = queue.names.first().cloned()?;
    let Queue { folder, count, .. } = std::mem::take(&mut *queue);
    Some((folder, first, count))
}

/// What a click on the pill opens: the one file, selected in `folder`, or the folder itself for several and on a
/// network drive, where a file is never selected (`launch`).
pub fn opens(folder: String, first: &str, count: usize) -> (String, bool) {
    if count > 1 || crate::shelf_os::is_network(&folder) {
        (folder, false)
    } else {
        (format!("{folder}\\{first}"), true)
    }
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

/// The names in a `FILE_NOTIFY_INFORMATION` chain that arrived as a final name: a new file, or a rename from a
/// temporary one. A rename whose old name went with an earlier read counts too.
fn finished(buffer: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    let mut old = None;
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
        if matches!(action, ADDED | RENAMED_FROM | RENAMED_TO) {
            let wide: Vec<u16> = units
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            let name = String::from_utf16_lossy(&wide);
            if action == RENAMED_FROM {
                old = Some(name);
            } else if !temporary(&name)
                && (action == ADDED || old.take().is_none_or(|old| temporary(&old)))
            {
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
    /// A read is pending: `drop` waits only then, since a read that was refused never ends.
    armed: AtomicBool,
    /// Set when the next read was refused: the folder is gone, and this watch hears nothing more.
    dead: Arc<AtomicBool>,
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
        let armed = unsafe {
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
        };
        self.armed.store(armed, Ordering::Release);
        armed
    }

    /// Hidden and system files, and folders, are not downloads, nor is an empty file: Firefox holds the final name
    /// with one while it downloads.
    fn counts(&self, name: &str) -> bool {
        let path = HSTRING::from(format!("{}\\{name}", self.folder));
        let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
        // SAFETY: a plain query; the path and `data`, of the type the level asks for, live through the call.
        let found =
            unsafe { GetFileAttributesExW(&path, GetFileExInfoStandard, (&raw mut data).cast()) };
        found.is_ok()
            && data.nFileSizeHigh | data.nFileSizeLow != 0
            && data.dwFileAttributes
                & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_DIRECTORY.0)
                == 0
    }

    /// The event was set: read what changed, queue it, wake the host, listen again.
    fn changed(&self) {
        let mut bytes = 0;
        // SAFETY: the read that signalled the event is complete; the buffer holds `bytes` of records.
        #[expect(clippy::disallowed_methods, reason = "it asks without waiting")]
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
                if queue.names.is_empty() {
                    queue.folder.clone_from(&self.folder);
                }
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
        } else {
            self.dead.store(true, Ordering::Release);
            crate::native_window::post_wake(self.host, SAVED);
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

/// A watch on the Downloads folder. A worker opens and closes it: a folder on a dead share can hold either up.
pub struct Watch {
    folder: String,
    dead: Arc<AtomicBool>,
    open: Arc<Mutex<Open>>,
}

#[derive(Default)]
struct Open {
    inner: Option<Box<Inner>>,
    /// The watch was dropped: one that opens after that is closed at once.
    closed: bool,
}

impl Watch {
    /// Starts watching `folder`; `host` is the thread the wake goes to.
    pub fn start(folder: String, host: u32) -> Self {
        let dead = Arc::new(AtomicBool::new(false));
        let open = Arc::new(Mutex::new(Open::default()));
        let watch = Self {
            folder: folder.clone(),
            dead: dead.clone(),
            open: open.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("roqa-downloads".into())
            .spawn(move || match Inner::open(folder, host, dead.clone()) {
                Some(inner) => {
                    let mut open = open.lock().unwrap_or_else(PoisonError::into_inner);
                    if open.closed {
                        drop(open);
                        drop(inner);
                    } else {
                        open.inner = Some(inner);
                    }
                }
                None => dead.store(true, Ordering::Release),
            });
        if spawned.is_err() {
            watch.dead.store(true, Ordering::Release);
        }
        watch
    }

    /// The folder could not be watched, or is gone.
    pub fn dead(&self) -> bool {
        self.dead.load(Ordering::Acquire)
    }

    /// Whether the Downloads folder, now `current`, is another one than this watch's.
    pub fn moved(&self, current: &str) -> bool {
        self.folder != current
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let inner = {
            let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            open.closed = true;
            open.inner.take()
        };
        let Some(inner) = inner else {
            return;
        };
        inner.stopping.store(true, Ordering::Release);
        // Without a thread the closure is dropped here: the watch then leaks rather than hold up the host.
        let inner = ManuallyDrop::new(inner);
        let _ = std::thread::Builder::new()
            .name("roqa-downloads".into())
            .spawn(move || drop(ManuallyDrop::into_inner(inner)));
    }
}

impl Inner {
    /// Opens `folder` and asks for its first change.
    fn open(folder: String, host: u32, dead: Arc<AtomicBool>) -> Option<Box<Self>> {
        let path = HSTRING::from(&folder);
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
        let mut inner = Box::new(Self {
            folder,
            dir,
            event,
            wait: PTP_WAIT::default(),
            host,
            stopping: AtomicBool::new(false),
            overlapped: UnsafeCell::new(OVERLAPPED {
                hEvent: event,
                ..Default::default()
            }),
            armed: AtomicBool::new(false),
            dead,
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
        Some(inner)
    }
}

impl Drop for Inner {
    #[expect(
        clippy::disallowed_methods,
        reason = "waits only for a read that is pending, on the worker that closes the watch"
    )]
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        // SAFETY: no new callback is queued and a running one is waited for. It may have re-armed the wait, so both are
        // done again (`stopping` keeps a second one from arming); then a pending read is cancelled and waited for; only then is anything closed or freed.
        unsafe {
            if !self.wait.is_invalid() {
                SetThreadpoolWait(self.wait, None, None);
                WaitForThreadpoolWaitCallbacks(self.wait, true);
                SetThreadpoolWait(self.wait, None, None);
                WaitForThreadpoolWaitCallbacks(self.wait, true);
            }
            if self.armed.load(Ordering::Acquire) {
                let _ = CancelIoEx(self.dir, Some(self.overlapped.get()));
                let mut bytes = 0;
                let _ = GetOverlappedResult(self.dir, self.overlapped.get(), &mut bytes, true);
            }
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

    /// The tests that use the one queue take turns.
    static ALONE: Mutex<()> = Mutex::new(());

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
            record(RENAMED_FROM, "Report.pdf.crdownload", false),
            record(RENAMED_TO, "Report.pdf", false),
            record(ADDED, "notes.txt", true),
        ]
        .concat();
        assert_eq!(finished(&buffer), ["Report.pdf", "notes.txt"]);
        assert!(finished(&[0; 5]).is_empty(), "a short buffer is nothing");
    }

    #[test]
    fn a_plain_rename_is_not_a_download() {
        let buffer = [
            record(RENAMED_FROM, "a.pdf", false),
            record(RENAMED_TO, "b.pdf", false),
            record(RENAMED_FROM, "c.pdf.crdownload", false),
            record(RENAMED_TO, "c.pdf", true),
        ]
        .concat();
        assert_eq!(finished(&buffer), ["c.pdf"]);
        let split = record(RENAMED_TO, "d.pdf", true);
        assert_eq!(finished(&split), ["d.pdf"], "the old name is unknown");
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test writes files in its own temporary folder"
    )]
    fn an_empty_file_is_a_browsers_placeholder() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = scratch("downloads-empty");
        let folder = dir.to_string_lossy().into_owned();
        let watch = Inner::open(folder, 0, Arc::default()).expect("a watch");
        std::fs::write(dir.join("a.zip"), b"").unwrap();
        assert!(!watch.counts("a.zip"));
        std::fs::write(dir.join("a.zip"), b"x").unwrap();
        assert!(watch.counts("a.zip"));
        assert!(!watch.counts("missing.zip"));
        drop(watch);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_click_selects_one_local_file_and_opens_the_folder_otherwise() {
        let opens = |folder: &str, count| opens(folder.to_owned(), "a.pdf", count);
        assert_eq!(opens(r"C:\D", 1), (r"C:\D\a.pdf".to_owned(), true));
        assert_eq!(opens(r"C:\D", 2), (r"C:\D".to_owned(), false));
        assert_eq!(opens(r"\\srv\d", 1), (r"\\srv\d".to_owned(), false));
    }

    #[test]
    fn a_moved_downloads_folder_is_noticed_and_a_missing_one_ends_the_watch() {
        let dir = scratch("downloads-moved");
        std::fs::remove_dir_all(&dir).unwrap();
        let folder = dir.to_string_lossy().into_owned();
        let watch = Watch::start(folder.clone(), 0);
        assert!(!watch.moved(&folder));
        assert!(watch.moved(r"D:\Downloads"));
        let start = std::time::Instant::now();
        while !watch.dead() {
            assert!(start.elapsed().as_secs() < 5, "nothing to watch");
            std::thread::yield_now();
        }
    }

    #[test]
    fn one_file_is_named_a_burst_is_counted_and_a_long_name_is_cut_in_the_middle() {
        assert_eq!(line("Report.pdf", 1), "Report.pdf saved.");
        assert_eq!(line("Report.pdf", 3), "3 files saved.");
        let cut = line("a-very-long-quarterly-report-final.pdf", 1);
        assert_eq!(cut, "a-very-long-\u{2026}t-final.pdf saved.");
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("roqa-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_watch_whose_folder_was_deleted_says_so_and_closes() {
        let dir = scratch("downloads-gone");
        let dead = Arc::new(AtomicBool::new(false));
        let folder = dir.to_string_lossy().into_owned();
        let watch = Inner::open(folder, 0, dead.clone()).expect("a watch");
        std::fs::remove_dir_all(&dir).unwrap();
        let start = std::time::Instant::now();
        while !dead.load(Ordering::Acquire) {
            assert!(start.elapsed().as_secs() < 5, "the refused read is noticed");
            std::thread::yield_now();
        }
        let (done, closed) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(watch);
            done.send(()).unwrap();
        });
        assert!(
            closed
                .recv_timeout(std::time::Duration::from_secs(2))
                .is_ok(),
            "closing never waits for a read that was refused"
        );
    }

    #[test]
    fn the_queue_merges_a_burst_and_reads_once() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let mut queue = QUEUE.lock().unwrap();
        *queue = Queue::default();
        queue.names.extend(["a.txt".to_owned(), "b.txt".to_owned()]);
        queue.count = 2;
        drop(queue);
        assert_eq!(saved(), Some((String::new(), "a.txt".to_owned(), 2)));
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
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = scratch("downloads");
        let folder = dir.to_string_lossy().into_owned();
        *QUEUE.lock().unwrap() = Queue::default();
        // SAFETY: a scalar thread id query; the watch posts its wake to this thread.
        let host = unsafe { GetCurrentThreadId() };
        let watch = Inner::open(folder.clone(), host, Arc::default()).expect("a watch");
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
        assert_eq!(seen, Some((folder, "a.zip".to_owned(), 1)));
        drop(watch);
        // The directory handle is closed: the folder can go.
        std::fs::remove_dir_all(&dir).expect("the folder is released");
    }
}
