//! The shelf's operating-system edges (M5 S6): the notch's `IDropTarget`, the standard file dialog and the
//! shell open/reveal and the share sheet. Nothing here opens, reads or stats a file; paths only travel from the shell to the pure
//! `shelf` model, and back to the shell when the user activates an entry.

use crate::shelf::{MAX_DROP, MAX_PATH_CHARS};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};
use windows::{
    ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager},
    Foundation::TypedEventHandler,
    Storage::{IStorageItem, StorageFile},
    Win32::{
        Foundation::{COLORREF, POINT, RECT, S_OK},
        UI::{
            Shell::IDataTransferManagerInterop,
            WindowsAndMessaging::{
                CreateWindowExW, GetWindowRect, HWND_TOPMOST, LWA_ALPHA, SWP_SHOWWINDOW,
                SetForegroundWindow, SetLayeredWindowAttributes, SetWindowPos, WS_EX_LAYERED,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::w,
};
use windows::{
    Win32::{
        Foundation::{HWND, POINTL},
        Storage::FileSystem::GetDriveTypeW,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize, DVASPECT_CONTENT, FORMATETC, IDataObject,
                TYMED_HGLOBAL,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{
                CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
                IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::Shell::{
            CLSID_DragDropHelper, DragQueryFileW, FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT,
            FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, HDROP, IDropTargetHelper,
            IFileOpenDialog, SIGDN_FILESYSPATH,
        },
    },
    core::{HSTRING, Interface, PCWSTR, Ref, Result, implement},
};
use windows_collections::IIterable;
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

/// What the drop target tells the host; read once per host pass, so a drop adds no wake of its own.
pub enum DropEvent {
    /// A file drag is over the notch (true) or left it (false): the notch opens, or closes again.
    Hover(HWND, bool),
    Files(Vec<String>),
    /// Files dropped on a dock at this screen column: the app under it opens them.
    Dock(HWND, i32, Vec<String>),
    /// A file drag is over a dock at this screen column, or (`None`) has left it or dropped; and what it carries.
    DockOver(HWND, Option<i32>, Carried),
    /// A file drag reached a tucked surface's edge strip (it gets no mouse moves during a drag): show the surface.
    Edge(HWND),
    /// A screenshot from the pill (its id, `shot_os`) dropped on the notch: the Shelf keeps it.
    Shot(u64),
}
pub type Drops = Rc<Queue>;

/// What a file drag over a dock carries, read once as it enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    Files,
    /// Only programs and shortcuts: the dock can pin them.
    Programs,
    /// Only folders: the dock can pin them as stacks.
    Folders,
}
impl Carried {
    /// A share is not touched here (it may stall the host): its name decides, and its stack's worker reads it later.
    pub fn of(paths: &[String]) -> Self {
        let folder = |path: &String| {
            if is_network(path) {
                crate::places::may_be_folder(path)
            } else {
                std::path::Path::new(path).is_dir()
            }
        };
        if paths.is_empty() {
            Self::Files
        } else if paths.iter().all(|path| crate::pins::is_program(path)) {
            Self::Programs
        } else if paths.iter().all(folder) {
            Self::Folders
        } else {
            Self::Files
        }
    }
}

/// What the drop targets and the host share.
#[derive(Default)]
pub struct Queue {
    pub events: RefCell<Vec<DropEvent>>,
    /// The place under the drag takes what it carries, so the pointer tells the truth. The host answers each event on
    /// its next pass; a drag that just came in, or one of ROQA's own (no pass runs in its loop), counts as taken.
    pub takes: Cell<bool>,
    /// The Shelf's own files are being dragged out: the notch does not take them back.
    pub own: Cell<bool>,
    /// Windows' own drawer of the picture under the pointer, made on the first drag. Without it that picture vanishes
    /// over ROQA.
    picture: OnceCell<Option<IDropTargetHelper>>,
}
impl Queue {
    fn push(&self, event: DropEvent) {
        self.events.borrow_mut().push(event);
    }
    fn picture(&self, draw: impl FnOnce(&IDropTargetHelper) -> Result<()>) {
        let helper = self.picture.get_or_init(|| {
            // SAFETY: an in-process shell object on this OLE-initialised STA thread.
            unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok()
        });
        // A drag without its picture still drops.
        let _ = helper.as_ref().map(draw);
    }
}

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// The paths of a `CF_HDROP` drop, at most `MAX_DROP`. Reads names only: no file is opened or stat'ed,
/// so a UNC target cannot stall the host here.
fn dropped_files(data: &IDataObject) -> Vec<String> {
    // SAFETY: the medium is owned until `ReleaseStgMedium`; the HDROP is only read through
    // `DragQueryFileW`, with buffers sized from its own length answer.
    unsafe {
        let Ok(mut medium) = data.GetData(&hdrop_format()) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            let hdrop = HDROP(medium.u.hGlobal.0);
            let count = DragQueryFileW(hdrop, u32::MAX, None).min(MAX_DROP as u32);
            for index in 0..count {
                let length = DragQueryFileW(hdrop, index, None) as usize;
                if length == 0 || length > MAX_PATH_CHARS {
                    continue;
                }
                let mut buffer = vec![0u16; length + 1];
                let copied = DragQueryFileW(hdrop, index, Some(&mut buffer)) as usize;
                names.extend(String::from_utf16(&buffer[..copied.min(length)]).ok());
            }
        }
        ReleaseStgMedium(&mut medium);
        names
    }
}

/// The id of a screenshot dragged from the pill.
fn dropped_shot(data: &IDataObject) -> Option<u64> {
    // SAFETY: the medium is owned until `ReleaseStgMedium`; its global is read only while locked, and only
    // when it holds the id's eight bytes.
    unsafe {
        let mut medium = data
            .GetData(&crate::shot_os::format(crate::shot_os::shot_format(), -1))
            .ok()?;
        let mut id = None;
        if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            let global = medium.u.hGlobal;
            let start = GlobalLock(global).cast::<u8>();
            if !start.is_null() && GlobalSize(global) >= 8 {
                let bytes = std::slice::from_raw_parts(start, 8);
                id = bytes.try_into().ok().map(u64::from_le_bytes);
            }
            if !start.is_null() {
                let _ = GlobalUnlock(global);
            }
        }
        ReleaseStgMedium(&mut medium);
        id
    }
}

#[implement(IDropTarget)]
struct DropTarget {
    hwnd: HWND,
    drops: Drops,
    /// A dock takes the drop but never opens for the hover (the notch does, for the shelf).
    dock: bool,
    /// A tucked surface's edge strip: it only asks the surface to show, and takes no drop.
    edge: bool,
    /// The drag now over the notch carries files; set at enter, so over/drop need not ask again.
    accepts: Cell<bool>,
    /// The screen column last reported over a dock, so a drag resting still adds no events.
    column: Cell<i32>,
    /// What the drag now over a dock carries.
    carried: Cell<Carried>,
    /// The drag now over the notch is a screenshot from the pill.
    shot: Cell<bool>,
}

/// The effect for a source that allows `allowed`: a link where it may (the file stays where it is), else a copy. Windows
/// refuses a drop whose effect the source does not allow. Never a move: its source would then delete the file.
fn chosen(allowed: DROPEFFECT) -> DROPEFFECT {
    [DROPEFFECT_LINK, DROPEFFECT_COPY]
        .into_iter()
        .find(|effect| allowed.0 & effect.0 != 0)
        .unwrap_or(DROPEFFECT_NONE)
}

/// Turns the effects the source allows, in `effect`, into the answer, and returns it.
fn answer(effect: *mut DROPEFFECT, takes: bool) -> DROPEFFECT {
    if effect.is_null() {
        return DROPEFFECT_NONE;
    }
    // SAFETY: OLE passes a valid, writable effect for the call's duration; checked non-null above.
    unsafe {
        *effect = if takes {
            chosen(*effect)
        } else {
            DROPEFFECT_NONE
        };
        *effect
    }
}

/// Whether `data` holds `format`. The shell answers `S_FALSE`, a success code, for one it does not hold.
fn holds(data: &IDataObject, format: &FORMATETC) -> bool {
    // SAFETY: `data` is the live object OLE hands the calling method; the format is a plain value.
    unsafe { data.QueryGetData(format) == S_OK }
}

fn screen(point: &POINTL) -> POINT {
    POINT {
        x: point.x,
        y: point.y,
    }
}

impl DropTarget {
    fn over(&self, x: i32) {
        self.column.set(x);
        self.drops
            .push(DropEvent::DockOver(self.hwnd, Some(x), self.carried.get()));
    }
    /// A drag came in: whether it is taken here for now (the host's `Queue::takes` refines that).
    fn enter(&self, data: &IDataObject, x: i32) -> bool {
        // A screenshot from the pill is for the Shelf only, never a dock. It is asked first: the shell's data
        // object it travels in may also answer for files.
        let shot = !self.dock
            && holds(
                data,
                &crate::shot_os::format(crate::shot_os::shot_format(), -1),
            );
        if !shot && !holds(data, &hdrop_format()) {
            return false;
        }
        if self.edge {
            self.drops.push(DropEvent::Edge(self.hwnd));
            return false;
        }
        if !self.dock && self.drops.own.get() {
            return false;
        }
        self.shot.set(shot);
        self.drops.takes.set(true);
        if self.dock {
            self.carried.set(Carried::of(&dropped_files(data)));
            self.over(x);
        } else {
            self.drops.push(DropEvent::Hover(self.hwnd, true));
        }
        true
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let Some(source) = data.as_ref() else {
            answer(effect, false);
            return Ok(());
        };
        self.accepts.set(self.enter(source, point.x));
        let effect = answer(effect, self.accepts.get());
        // SAFETY: our own window and the live data object of this call; the point outlives it.
        self.drops.picture(|picture| unsafe {
            picture.DragEnter(self.hwnd, source, &screen(point), effect)
        });
        Ok(())
    }
    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        if self.dock && self.accepts.get() && point.x != self.column.get() {
            self.over(point.x);
        }
        let effect = answer(effect, self.accepts.get() && self.drops.takes.get());
        // SAFETY: the point outlives the call.
        self.drops
            .picture(|picture| unsafe { picture.DragOver(&screen(point), effect) });
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        // SAFETY: ends the picture `DragEnter` began.
        self.drops.picture(|picture| unsafe { picture.DragLeave() });
        if self.accepts.replace(false) {
            self.drops.push(if self.dock {
                DropEvent::DockOver(self.hwnd, None, Carried::Files)
            } else {
                DropEvent::Hover(self.hwnd, false)
            });
        }
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let accepted = self.accepts.replace(false);
        let source = data.as_ref().filter(|_| accepted);
        if accepted && self.dock {
            self.drops
                .push(DropEvent::DockOver(self.hwnd, None, Carried::Files));
        }
        let shot = accepted && self.shot.replace(false);
        let event = if shot {
            source.and_then(dropped_shot).map(DropEvent::Shot)
        } else {
            let files = source.map(dropped_files).unwrap_or_default();
            (!files.is_empty()).then(|| {
                if self.dock {
                    DropEvent::Dock(self.hwnd, point.x, files)
                } else {
                    DropEvent::Files(files)
                }
            })
        };
        let effect = answer(effect, event.is_some());
        if let Some(source) = data.as_ref() {
            // SAFETY: the live data object of this call; the point outlives it.
            self.drops
                .picture(|picture| unsafe { picture.Drop(source, &screen(point), effect) });
        }
        // With files the pointer is still over the notch: it stays open until the pointer leaves.
        if event.is_none() && !self.dock && !shot {
            self.drops.push(DropEvent::Hover(self.hwnd, false));
        }
        if let Some(event) = event {
            self.drops.push(event);
        }
        Ok(())
    }
}

/// Makes `hwnd` (a notch, or with `dock` a dock) accept file drops. OLE holds its own reference until `revoke`.
pub fn register(hwnd: HWND, drops: &Drops, dock: bool) -> Result<()> {
    register_as(hwnd, drops, dock, false)
}

/// Makes a tucked surface's edge strip hear a file drag, so the surface can show.
pub fn register_edge(hwnd: HWND, drops: &Drops) -> Result<()> {
    register_as(hwnd, drops, false, true)
}

fn target(hwnd: HWND, drops: &Drops, dock: bool, edge: bool) -> IDropTarget {
    DropTarget {
        hwnd,
        drops: Rc::clone(drops),
        dock,
        edge,
        accepts: Cell::new(false),
        column: Cell::new(i32::MIN),
        carried: Cell::new(Carried::Files),
        shot: Cell::new(false),
    }
    .into()
}

fn register_as(hwnd: HWND, drops: &Drops, dock: bool, edge: bool) -> Result<()> {
    // SAFETY: `hwnd` is our own live window on this OLE-initialised STA thread.
    unsafe { RegisterDragDrop(hwnd, &target(hwnd, drops, dock, edge)) }
}

/// Undoes `register`; call before destroying the window. A window that never registered just errors.
pub fn revoke(hwnd: HWND) {
    // SAFETY: scalar window handle of our own live window.
    let _ = unsafe { RevokeDragDrop(hwnd) };
}

/// Multi-select file-system dialog. Cancellation is empty; other failures are reported without paths.
fn pick_files(cancel: &std::sync::Arc<std::sync::Mutex<DialogState>>, one: bool) -> Vec<String> {
    let picked = || -> Result<Vec<String>> {
        // SAFETY: the dialog and its result objects are used and released on this thread; each returned
        // name is freed with `CoTaskMemFree` after it is copied.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(
                dialog.GetOptions()?
                    | if one {
                        Default::default()
                    } else {
                        FOS_ALLOWMULTISELECT
                    }
                    | FOS_FORCEFILESYSTEM
                    | FOS_FILEMUSTEXIST
                    | FOS_DONTADDTORECENT,
            )?;
            let events: windows::Win32::UI::Shell::IFileDialogEvents = DialogEvents {
                state: cancel.clone(),
            }
            .into();
            let cookie = dialog.Advise(&events)?;
            let shown = if cancel.lock().map_or(true, |state| state.cancelled) {
                Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x800704C7u32 as i32,
                )))
            } else {
                dialog.Show(None)
            };
            if let Ok(mut state) = cancel.lock() {
                state.hwnd = 0;
            }
            if let Err(error) = dialog.Unadvise(cookie) {
                eprintln!("Shelf dialog event cleanup: {error}");
            }
            shown?;
            let items = dialog.GetResults()?;
            let count = items.GetCount()?.min(MAX_DROP as u32);
            let mut paths = Vec::new();
            for index in 0..count {
                let name = items.GetItemAt(index)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                paths.extend(name.to_string().ok());
                CoTaskMemFree(Some(name.0.cast()));
            }
            Ok(paths)
        }
    };
    match picked() {
        Ok(paths) => paths,
        Err(error) => {
            if error.code().0 != 0x800704C7u32 as i32 {
                eprintln!("Shelf file picker: {error}");
            }
            Vec::new()
        }
    }
}

pub(crate) struct Sta;
impl Sta {
    pub(crate) fn enter() -> Result<Self> {
        // SAFETY: each caller is a newly created worker, and this guard never crosses threads.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Sta {
    fn drop(&mut self) {
        // SAFETY: balances successful initialization on this same thread, after its COM objects drop.
        unsafe {
            CoUninitialize();
        }
    }
}
/// A regular file (not a link) on a fixed or removable drive; anything else, including an unknown drive, fails closed.
pub fn is_local_file(path: &str) -> bool {
    matches!(
        drive_type(path),
        2 | 3 /* DRIVE_REMOVABLE, DRIVE_FIXED */
    ) && !path.contains('"')
        && std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
}

/// `GetDriveType` of the path's drive letter, 0 (unknown) for anything else. It asks the mount manager, not
/// the network, so a mapped drive is classified (`shelf::DRIVE_REMOTE`) without touching its share.
fn drive_type(path: &str) -> u32 {
    let bytes = path.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return 0;
    }
    let root = [u16::from(bytes[0]), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: `root` is a NUL-terminated `X:\` that outlives the call.
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) }
}

/// A UNC path or a mapped drive: nothing may touch it on the host thread (`launch`).
pub fn is_network(path: &str) -> bool {
    path.starts_with("\\\\") || drive_type(path) == crate::shelf::DRIVE_REMOTE
}

pub const PICKED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 60;

thread_local! {
    /// The share sheet's owner window, request handler and its token. Windows shows the sheet only for a visible
    /// window that can be activated, which the notch never is: a 1 px, see-through, click-through popup at the
    /// notch stands in. It is made once and reused; a new share replaces the handler, so none pile up.
    static SHARING: RefCell<Option<(HWND, DataTransferManager, i64)>> = const { RefCell::new(None) };
}

/// Opens the Windows share sheet for one file at `notch` (works without app packaging). The sheet asks for the
/// file later; it is resolved on a WinRT worker, never on the host thread.
pub fn share(notch: HWND, path: &str) -> Result<()> {
    let mut rect = RECT::default();
    // SAFETY: `notch` is a live window of this thread; `rect` outlives the call.
    unsafe { GetWindowRect(notch, &mut rect)? };
    let owner = match SHARING.with_borrow(|slot| slot.as_ref().map(|slot| slot.0)) {
        Some(owner) => owner,
        // SAFETY: a system class, no parent and no retained pointers; the layered alpha is set before it shows.
        None => unsafe {
            let owner = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!("ROQA Share"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )?;
            SetLayeredWindowAttributes(owner, COLORREF(0), 1, LWA_ALPHA)?;
            owner
        },
    };
    // SAFETY: our own popup; the click that asked for the share gives this process the foreground.
    unsafe {
        let centre = (rect.left + rect.right) / 2;
        SetWindowPos(
            owner,
            Some(HWND_TOPMOST),
            centre,
            rect.top,
            1,
            1,
            SWP_SHOWWINDOW,
        )?;
        let _ = SetForegroundWindow(owner);
    }
    let interop = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    // SAFETY: `owner` is a live top-level window of this thread.
    let manager: DataTransferManager = unsafe { interop.GetForWindow(owner)? };
    let title = HSTRING::from(path.rsplit('\\').next().unwrap_or(path));
    let path = HSTRING::from(path);
    let handler =
        TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let request = args.Request()?;
            let data = request.Data()?;
            data.Properties()?.SetTitle(&title)?;
            let deferral = request.GetDeferral()?;
            StorageFile::GetFileFromPathAsync(&path)?.SetCompleted(
                &AsyncOperationCompletedHandler::new(move |file, _| {
                    // A file gone since it was shelved leaves the sheet empty; Windows says so itself.
                    let file = file.as_ref();
                    if let Some(file) =
                        file.and_then(|file: &IAsyncOperation<StorageFile>| file.GetResults().ok())
                    {
                        let items: IIterable<IStorageItem> = vec![Some(file.cast()?)].into();
                        data.SetStorageItemsReadOnly(&items)?;
                    }
                    deferral.Complete()
                }),
            )
        });
    let token = manager.DataRequested(&handler)?;
    let old = SHARING.with_borrow_mut(|slot| slot.replace((owner, manager, token)));
    if let Some((_, old, token)) = old {
        old.RemoveDataRequested(token)?;
    }
    // SAFETY: as above.
    unsafe { interop.ShowShareUIForWindow(owner) }
}

// A single on-demand STA owns the dialog and all of its COM results. Completion posts one host wake.
// Cancellation carries only a window handle under a lock, never an apartment-bound COM interface.
#[derive(Default)]
pub(crate) struct DialogState {
    pub(crate) cancelled: bool,
    pub(crate) hwnd: isize,
    pub(crate) thread: u32,
}
#[implement(windows::Win32::UI::Shell::IFileDialogEvents)]
pub(crate) struct DialogEvents {
    pub(crate) state: std::sync::Arc<std::sync::Mutex<DialogState>>,
}
impl DialogEvents_Impl {
    fn ready(&self, dialog: Ref<'_, windows::Win32::UI::Shell::IFileDialog>) -> Result<()> {
        let Some(dialog) = dialog.as_ref() else {
            return Ok(());
        };
        let mut state = self
            .state
            .lock()
            .map_err(|_| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
        // SAFETY: this callback runs on the dialog's STA. IOleWindow supplies its live HWND.
        unsafe {
            if let Ok(window) = dialog
                .cast::<windows::Win32::System::Ole::IOleWindow>()
                .and_then(|window| window.GetWindow())
            {
                state.hwnd = window.0 as isize;
            }
            let cancelled = state.cancelled;
            drop(state); // Close may synchronously call a dialog event again.
            if cancelled {
                let _ = dialog.Close(windows::core::HRESULT(0x800704C7u32 as i32));
            }
        }
        Ok(())
    }
}
impl windows::Win32::UI::Shell::IFileDialogEvents_Impl for DialogEvents_Impl {
    fn OnFileOk(&self, dialog: Ref<'_, windows::Win32::UI::Shell::IFileDialog>) -> Result<()> {
        self.ready(dialog)
    }
    fn OnFolderChanging(
        &self,
        dialog: Ref<'_, windows::Win32::UI::Shell::IFileDialog>,
        _: Ref<'_, windows::Win32::UI::Shell::IShellItem>,
    ) -> Result<()> {
        self.ready(dialog)
    }
    fn OnFolderChange(
        &self,
        dialog: Ref<'_, windows::Win32::UI::Shell::IFileDialog>,
    ) -> Result<()> {
        self.ready(dialog)
    }
    fn OnSelectionChange(
        &self,
        dialog: Ref<'_, windows::Win32::UI::Shell::IFileDialog>,
    ) -> Result<()> {
        self.ready(dialog)
    }
    fn OnShareViolation(
        &self,
        _: Ref<'_, windows::Win32::UI::Shell::IFileDialog>,
        _: Ref<'_, windows::Win32::UI::Shell::IShellItem>,
    ) -> Result<windows::Win32::UI::Shell::FDE_SHAREVIOLATION_RESPONSE> {
        Ok(windows::Win32::UI::Shell::FDESVR_DEFAULT)
    }
    fn OnTypeChange(&self, dialog: Ref<'_, windows::Win32::UI::Shell::IFileDialog>) -> Result<()> {
        self.ready(dialog)
    }
    fn OnOverwrite(
        &self,
        _: Ref<'_, windows::Win32::UI::Shell::IFileDialog>,
        _: Ref<'_, windows::Win32::UI::Shell::IShellItem>,
    ) -> Result<windows::Win32::UI::Shell::FDE_OVERWRITE_RESPONSE> {
        Ok(windows::Win32::UI::Shell::FDEOR_DEFAULT)
    }
}
#[derive(Default)]
pub struct FilePicker {
    /// The open or last dialog chooses the prayer sound (one file) instead of shelf files.
    pub for_sound: bool,
    /// The open dialog chooses the recording of this adhkar reading (its Seen Arabic record), set by the host.
    pub for_reading: Option<u8>,
    worker: Option<std::thread::JoinHandle<()>>,
    result: Option<crate::chan::Receiver<Vec<String>>>,
    state: std::sync::Arc<std::sync::Mutex<DialogState>>,
}
impl FilePicker {
    /// Starts the dialog. With one already open this does nothing; if it finished but its wake was lost
    /// (a failed `PostThreadMessageW`), the result is returned here so the picker never stays dead.
    pub fn start(&mut self) -> Option<Vec<String>> {
        self.start_with(false)
    }
    pub fn start_with(&mut self, sound: bool) -> Option<Vec<String>> {
        if self.worker.is_some() {
            return self.take();
        }
        self.for_sound = sound;
        self.for_reading = None;
        self.state = Default::default();
        let state = self.state.clone();
        let (sender, receiver) = crate::chan::channel(1);
        // SAFETY: host thread id; its queue is already created by the native surfaces.
        let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        match std::thread::Builder::new()
            .name("roqa-file-picker".into())
            .spawn(move || {
                // `pick_files` reports every failure as an empty result; it has no panic path.
                let paths = match Sta::enter() {
                    Ok(_sta) => {
                        if let Ok(mut state) = state.lock() {
                            // SAFETY: scalar identity for cancellation validation on this owned worker.
                            state.thread =
                                unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
                        }
                        pick_files(&state, sound)
                    }
                    Err(error) => {
                        eprintln!("Shelf picker COM initialization: {error}");
                        Vec::new()
                    }
                };
                // Retire the HWND before a completion can release this worker's ownership.
                if let Ok(mut state) = state.lock() {
                    state.hwnd = 0;
                }
                let _ = sender.send(paths);
                if !crate::native_window::post_wake(host, PICKED) {
                    eprintln!("Shelf picker completion wake failed");
                }
            }) {
            Ok(worker) => {
                self.worker = Some(worker);
                self.result = Some(receiver);
            }
            Err(_) => eprintln!("Shelf file picker worker unavailable"),
        }
        None
    }
    /// A dialog is open (its result is still to come).
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn take(&mut self) -> Option<Vec<String>> {
        let result = self.result.as_ref()?.try_recv();
        match result {
            Ok(paths) => {
                self.result = None;
                self.worker.take();
                Some(paths)
            }
            Err(crate::chan::TryRecvError::Disconnected) => {
                self.result = None;
                self.worker.take();
                Some(Vec::new())
            }
            Err(crate::chan::TryRecvError::Empty) => None,
        }
    }
}
impl Drop for FilePicker {
    fn drop(&mut self) {
        cancel_dialog(&self.state);
    }
}
pub(crate) fn cancel_dialog(state: &std::sync::Arc<std::sync::Mutex<DialogState>>) {
    if let Ok(mut state) = state.lock() {
        state.cancelled = true;
        // SAFETY: scalar query, used only to reject a retired/recycled window handle.
        let owned = state.hwnd != 0
            && unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                    HWND(state.hwnd as *mut _),
                    None,
                )
            } == state.thread;
        if owned {
            // SAFETY: only our live dialog, under the same lock used to retire its HWND.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(HWND(state.hwnd as *mut _)),
                    windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
    }
    // Never join a shell dialog on the host thread.
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A drag of `paths` from another app that allows `allowed`, entering a target and then moving on it: both answers,
    /// and the target for what comes next.
    fn drag(paths: &[&str], allowed: DROPEFFECT, dock: bool, edge: bool) -> Dragged {
        // SAFETY: OLE on this test's own thread; the thread ends with the test.
        unsafe { windows::Win32::System::Ole::OleInitialize(None).unwrap() };
        let paths: Vec<_> = paths.iter().map(|&path| path.to_owned()).collect();
        let data = crate::shot_os::file_data(&paths).unwrap();
        let drops = Drops::default();
        let target = target(HWND::default(), &drops, dock, edge);
        let (mut entered, mut moved) = (allowed, allowed);
        let (none, at) = (MODIFIERKEYS_FLAGS(0), POINTL::default());
        // SAFETY: a live target and data object; each effect outlives its call.
        unsafe {
            target.DragEnter(&data, none, at, &mut entered).unwrap();
            target.DragOver(none, at, &mut moved).unwrap();
        }
        Dragged {
            answers: (entered, moved),
            target,
            data,
            drops,
        }
    }
    struct Dragged {
        answers: (DROPEFFECT, DROPEFFECT),
        target: IDropTarget,
        data: IDataObject,
        drops: Drops,
    }

    #[test]
    fn a_source_that_allows_only_a_copy_can_drop() {
        // An effect the source does not allow makes Windows refuse the drop.
        for dock in [false, true] {
            let answers = drag(&[r"C:\a.txt"], DROPEFFECT_COPY, dock, false).answers;
            assert_eq!(answers, (DROPEFFECT_COPY, DROPEFFECT_COPY), "dock {dock}");
        }
    }

    #[test]
    fn a_file_dropped_on_the_notch_reaches_the_shelf() {
        let drag = drag(&[r"C:\a.txt"], DROPEFFECT_LINK, false, false);
        let mut effect = DROPEFFECT_LINK;
        // SAFETY: a live target and data object; the effect outlives the call.
        unsafe {
            let (none, at) = (MODIFIERKEYS_FLAGS(0), POINTL::default());
            drag.target.Drop(&drag.data, none, at, &mut effect).unwrap();
        }
        assert_eq!(effect, DROPEFFECT_LINK);
        let events = drag.drops.events.borrow();
        assert!(matches!(events.last(), Some(DropEvent::Files(paths)) if paths == &[r"C:\a.txt"]));
    }

    #[test]
    fn an_edge_strip_takes_no_drop() {
        let drag = drag(&[r"C:\a.txt"], DROPEFFECT_LINK, false, true);
        assert_eq!(drag.answers, (DROPEFFECT_NONE, DROPEFFECT_NONE));
    }

    #[test]
    fn a_share_is_known_without_touching_it() {
        assert!(is_network(r"\\server\share\docs"));
        assert!(!is_network("shell:RecycleBinFolder") && !is_network("notepad.exe"));
        assert!(!is_network(r"C:\Windows"), "a fixed drive is local");
    }
}
