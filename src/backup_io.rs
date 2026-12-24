//! One user-requested file job: a settings backup, a prayer record or a problem report. The existing picker cancellation events own the native dialog.
use crate::{
    backup::{self, Document, Facts},
    shelf_os::{DialogEvents, DialogState, Sta},
    store::kept,
};
use std::sync::{Arc, Mutex};
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::*,
    },
    core::{Interface, PCWSTR, w},
};

pub enum Task {
    Export(Box<(crate::settings::Settings, crate::pins::Pins)>),
    Import,
    Validate(Document),
    /// The prayer record: save this text where the person picks, or read the record they pick.
    PrayerExport(String),
    PrayerImport,
    /// Save this problem report where the person picks.
    Report(String),
    /// Keep a copy of this prayer record beside the store at this path, under this stamp. No dialog.
    PrayerKeep(std::path::PathBuf, crate::tracking::History, String),
}
pub enum Done {
    /// The file is written; what a backup had to leave out (`backup::left_out`).
    Saved(Vec<String>),
    Read {
        path: String,
        doc: Document,
        facts: Facts,
    },
    Validated(Facts),
    /// A prayer record read and checked whole: the file's name and its record.
    Prayers(String, crate::tracking::History),
    /// The prayer record may change now; whether a copy was made (none without recorded days).
    Kept(bool),
}
pub struct Job {
    pub id: u64,
    pub owner: u64,
    receiver: crate::chan::Receiver<Result<Option<Done>, backup::Error>>,
    state: Arc<Mutex<DialogState>>,
}
impl Job {
    pub fn accepts(&self, serial: u64, owner: Option<u64>, export: bool) -> bool {
        self.id == serial && (export || owner == Some(self.owner))
    }
    pub fn start(id: u64, owner: u64, hwnd: HWND, task: Task) -> std::io::Result<Self> {
        let state = Arc::new(Mutex::new(DialogState::default()));
        let cancel = state.clone();
        let (sender, receiver) = crate::chan::channel(1);
        let hwnd = hwnd.0 as isize;
        // SAFETY: scalar identity of the host, which has a message queue.
        let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        std::thread::Builder::new()
            .name("roqa-backup".into())
            .spawn(move || {
                let result = match task {
                    Task::Validate(doc) => Ok(Some(Done::Validated(Facts::check(&doc)))),
                    Task::PrayerKeep(store, history, stamp) => {
                        crate::store::keep_copy(&store, &history, &stamp)
                            .map(|kept| Some(Done::Kept(kept)))
                            .map_err(|error| {
                                eprintln!("Prayer history copy: {error}");
                                backup::Error::Io
                            })
                    }
                    Task::PrayerImport => {
                        pick(&cancel, hwnd, false, File::Prayers).and_then(|path| {
                            path.map(|path| {
                                let history = read_prayers(std::path::Path::new(&path))?;
                                let name = std::path::Path::new(&path)
                                    .file_name()
                                    .map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                                Ok(Done::Prayers(name, history))
                            })
                            .transpose()
                        })
                    }
                    Task::PrayerExport(text) => {
                        pick(&cancel, hwnd, true, File::Prayers).and_then(|path| {
                            path.map(|path| {
                                let path = std::path::Path::new(&path);
                                // Saving over the live record would replace it with this copy.
                                let live = crate::store::default_path().is_some_and(|store| {
                                    crate::store::history_path(&store) == path
                                });
                                if live || !backup::local_file(path) {
                                    return Err(backup::Error::Io);
                                }
                                crate::store::write_capped(path, &text, crate::store::HISTORY_MAX)
                                    .map_err(|_| backup::Error::Io)?;
                                Ok(Done::Saved(Vec::new()))
                            })
                            .transpose()
                        })
                    }
                    Task::Import => pick(&cancel, hwnd, false, File::Backup).and_then(|path| {
                        path.map(|path| {
                            let doc = backup::read(std::path::Path::new(&path))?;
                            let facts = Facts::check(&doc);
                            Ok(Done::Read { path, doc, facts })
                        })
                        .transpose()
                    }),
                    Task::Report(text) => {
                        pick(&cancel, hwnd, true, File::Report).and_then(|path| {
                            path.map(|path| {
                                crate::diagnostics::write(std::path::Path::new(&path), text)
                                    .map(|()| Done::Saved(Vec::new()))
                                    .map_err(|_| backup::Error::Io)
                            })
                            .transpose()
                        })
                    }
                    Task::Export(snapshot) => {
                        pick(&cancel, hwnd, true, File::Backup).and_then(|path| {
                            path.map(|path| {
                                // Saving over the live store would replace it with a backup file.
                                if crate::store::default_path()
                                    .is_some_and(|live| live == std::path::Path::new(&path))
                                {
                                    return Err(backup::Error::Io);
                                }
                                let (doc, left) = Document::export(&snapshot.0, &snapshot.1);
                                backup::write(std::path::Path::new(&path), &doc)?;
                                Ok(Done::Saved(left))
                            })
                            .transpose()
                        })
                    }
                };
                if let Ok(mut state) = cancel.lock() {
                    state.hwnd = 0;
                }
                let _ = sender.send(result);
                if !crate::native_window::post_wake(host, crate::shelf_os::PICKED) {
                    eprintln!("Backup completion wake failed");
                }
            })?;
        Ok(Self {
            id,
            owner,
            receiver,
            state,
        })
    }
    pub fn take(&self) -> Option<Result<Option<Done>, backup::Error>> {
        match self.receiver.try_recv() {
            Ok(done) => Some(done),
            Err(crate::chan::TryRecvError::Empty) => None,
            Err(crate::chan::TryRecvError::Disconnected) => Some(Err(backup::Error::Io)),
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        crate::shelf_os::cancel_dialog(&self.state);
    }
}

/// Reads a prayer record file the person picked: a local file, within the size cap, checked whole (nothing is
/// repaired; a record from a newer ROQA says so).
fn read_prayers(path: &std::path::Path) -> Result<crate::tracking::History, backup::Error> {
    use std::io::Read;
    if !backup::local_file(path) {
        return Err(backup::Error::Invalid);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| {
            f.take(crate::store::HISTORY_MAX + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|_| backup::Error::Io)?;
    if bytes.len() as u64 > crate::store::HISTORY_MAX {
        return Err(backup::Error::TooLarge);
    }
    let text = String::from_utf8(bytes).map_err(|_| backup::Error::Invalid)?;
    crate::tracking::History::parse(&text).ok_or_else(|| {
        let newer = text
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("roqa-prayers=")?.parse::<u32>().ok())
            .is_some_and(|v| v > 1);
        if newer {
            backup::Error::Newer
        } else {
            backup::Error::Invalid
        }
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum File {
    Backup,
    Prayers,
    Report,
}

/// The native Open or Save dialog for one kind of file.
fn pick(
    cancel: &Arc<Mutex<DialogState>>,
    owner: isize,
    save: bool,
    kind: File,
) -> Result<Option<String>, backup::Error> {
    let run = || -> windows::core::Result<Option<String>> {
        let _sta = Sta::enter()?;
        if let Ok(mut state) = cancel.lock() {
            // SAFETY: worker thread identity, paired with the callback's live dialog HWND.
            state.thread = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
            if state.cancelled {
                return Ok(None);
            }
        }
        // SAFETY: all COM interfaces and returned strings stay on this STA. Owner is never dereferenced.
        unsafe {
            let dialog: IFileDialog = if save {
                let dialog: IFileSaveDialog =
                    CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
                dialog.cast()?
            } else {
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                dialog.cast()?
            };
            dialog.SetOptions(
                dialog.GetOptions()?
                    | FOS_FORCEFILESYSTEM
                    | FOS_DONTADDTORECENT
                    | FOS_PATHMUSTEXIST
                    | if save {
                        FOS_OVERWRITEPROMPT
                    } else {
                        FOS_FILEMUSTEXIST
                    },
            )?;
            let (name, spec, extension, stem, ext) = match kind {
                File::Prayers => (
                    w!("ROQA prayer history (*.roqa-prayers)"),
                    w!("*.roqa-prayers"),
                    w!("roqa-prayers"),
                    "ROQA-prayers",
                    "roqa-prayers",
                ),
                File::Backup => (
                    w!("ROQA backup (*.roqa-backup)"),
                    w!("*.roqa-backup"),
                    w!("roqa-backup"),
                    "ROQA",
                    "roqa-backup",
                ),
                // Plain text, so it opens in Notepad and any mail or web form takes it.
                File::Report => (
                    w!("ROQA report (*.txt)"),
                    w!("*.txt"),
                    w!("txt"),
                    "ROQA-report",
                    "txt",
                ),
            };
            dialog.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC {
                pszName: name,
                pszSpec: spec,
            }])?;
            dialog.SetDefaultExtension(extension)?;
            // Restore opens where the kept copies are, when there is one.
            if kind == File::Prayers
                && !save
                && let Some(store) = crate::store::default_path()
                && let Some(folder) = store.parent()
            {
                kept::adopt(folder);
                if !kept::copies(folder).is_empty() {
                    let folder = windows::core::HSTRING::from(folder);
                    if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&folder, None)
                    {
                        let _ = dialog.SetFolder(&item);
                    }
                }
            }
            if save {
                let now = windows::Win32::System::SystemInformation::GetLocalTime();
                let filename = crate::dialog::wide(&format!(
                    "{stem}-{:04}-{:02}-{:02}-{:02}{:02}{:02}.{ext}",
                    now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond
                ));
                dialog.SetFileName(PCWSTR(filename.as_ptr()))?;
            }
            let events: IFileDialogEvents = DialogEvents {
                state: cancel.clone(),
            }
            .into();
            let cookie = dialog.Advise(&events)?;
            let shown = if cancel.lock().map_or(true, |s| s.cancelled) {
                Ok(())
            } else {
                dialog.Show(Some(HWND(owner as *mut _)))
            };
            if let Ok(mut state) = cancel.lock() {
                state.hwnd = 0;
            }
            if let Err(e) = dialog.Unadvise(cookie) {
                eprintln!("Backup dialog event cleanup: {e}");
            }
            if let Err(error) = shown {
                if error.code().0 == 0x800704C7u32 as i32 {
                    return Ok(None);
                }
                return Err(error);
            }
            if cancel.lock().map_or(true, |s| s.cancelled) {
                return Ok(None);
            }
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            Ok(Some(path?))
        }
    };
    run().map_err(|error| {
        eprintln!("Backup dialog: {error}");
        backup::Error::Io
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a test writes temp files, never the store"
    )]
    fn a_prayer_record_file_is_read_whole_or_refused() {
        let dir = std::env::temp_dir().join(format!("roqa-prayers-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut history = crate::tracking::History::default();
        history.start(20_000);
        history.set(20_001, 2, crate::tracking::State::Late);
        let good = dir.join("good.roqa-prayers");
        std::fs::write(&good, history.text()).unwrap();
        assert_eq!(read_prayers(&good).unwrap(), history);
        for (name, text, error) in [
            (
                "junk",
                "roqa-prayers=1\nd=1:zz\nend\n",
                backup::Error::Invalid,
            ),
            ("newer", "roqa-prayers=2\nend\n", backup::Error::Newer),
            (
                "settings",
                "roqa-backup=1\n[settings]\nend\n",
                backup::Error::Invalid,
            ),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            assert_eq!(read_prayers(&path).unwrap_err(), error, "{name}");
        }
        assert_eq!(
            read_prayers(std::path::Path::new(r"\\server\share\x.roqa-prayers")).unwrap_err(),
            backup::Error::Invalid,
            "never from a network share"
        );
        // What Clear and Restore keep is a file Restore takes back.
        let kept_in = dir.join("ROQA");
        assert!(kept::keep(&kept_in, &history, "s").unwrap());
        assert_eq!(read_prayers(&kept::copies(&kept_in)[0]).unwrap(), history);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn late_and_recycled_owner_results_cannot_be_consumed_as_a_new_request() {
        let (sender, receiver) = crate::chan::channel(1);
        let job = Job {
            id: 7,
            owner: 10,
            receiver,
            state: Arc::default(),
        };
        assert!(job.accepts(7, Some(10), false));
        assert!(!job.accepts(8, Some(10), false));
        assert!(!job.accepts(7, Some(11), false));
        assert!(!job.accepts(7, None, false));
        assert!(
            job.accepts(7, None, true),
            "an export may finish without reopening its owner"
        );
        drop(job);
        assert!(sender.send(Ok(None)).is_err());
    }
}
