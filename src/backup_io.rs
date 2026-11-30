//! One user-requested backup job. The existing picker cancellation events own the native dialog.
use crate::{
    backup::{self, Document, Facts},
    shelf_os::{DialogEvents, DialogState, Sta},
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
}
pub enum Done {
    Saved,
    Read {
        path: String,
        doc: Document,
        facts: Facts,
    },
    Validated(Facts),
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
                    Task::Import => pick(&cancel, hwnd, false).and_then(|path| {
                        path.map(|path| {
                            let doc = backup::read(std::path::Path::new(&path))?;
                            let facts = Facts::check(&doc);
                            Ok(Done::Read { path, doc, facts })
                        })
                        .transpose()
                    }),
                    Task::Export(snapshot) => pick(&cancel, hwnd, true).and_then(|path| {
                        path.map(|path| {
                            // Saving over the live store would replace it with a backup file.
                            if crate::store::default_path()
                                .is_some_and(|live| live == std::path::Path::new(&path))
                            {
                                return Err(backup::Error::Io);
                            }
                            let doc = Document::export(&snapshot.0, &snapshot.1);
                            backup::write(std::path::Path::new(&path), &doc)?;
                            Ok(Done::Saved)
                        })
                        .transpose()
                    }),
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

fn pick(
    cancel: &Arc<Mutex<DialogState>>,
    owner: isize,
    save: bool,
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
            dialog.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC {
                pszName: w!("ROQA backup (*.roqa-backup)"),
                pszSpec: w!("*.roqa-backup"),
            }])?;
            dialog.SetDefaultExtension(w!("roqa-backup"))?;
            if save {
                let now = windows::Win32::System::SystemInformation::GetLocalTime();
                let filename = crate::dialog::wide(&format!(
                    "ROQA-{:04}-{:02}-{:02}-{:02}{:02}{:02}.roqa-backup",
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
