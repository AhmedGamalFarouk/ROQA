//! The shelf's operating-system edges (M5 S6): the notch's `IDropTarget`, the standard file dialog and the
//! shell open/reveal and the share sheet. Nothing here opens, reads or stats a file; paths only travel from the shell to the pure
//! `shelf` model, and back to the shell when the user activates an entry.

use crate::{
    handed_os::{self, Handed},
    shelf::{MAX_DROP, MAX_PATH_CHARS},
};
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
        Foundation::{HGLOBAL, HWND, POINTL},
        Storage::FileSystem::GetDriveTypeW,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize, FORMATETC, IDataObject, TYMED_HGLOBAL,
            },
            DataExchange::RegisterClipboardFormatW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{
                CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE,
                DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
                RevokeDragDrop,
            },
            SystemServices::{MK_CONTROL, MODIFIERKEYS_FLAGS},
        },
        UI::Shell::{
            CFSTR_DROPDESCRIPTION, CLSID_DragDropHelper, DROPDESCRIPTION, DROPIMAGE_COPY,
            DROPIMAGE_INVALID, DROPIMAGE_MOVE, DROPIMAGE_NOIMAGE, DROPIMAGE_NONE, DragQueryFileW,
            FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            FileOpenDialog, HDROP, IDropTargetHelper, IFileOpenDialog, SIGDN_FILESYSPATH,
        },
    },
    core::{HSTRING, Interface, PCWSTR, Ref, Result, implement},
};
use windows_collections::IIterable;

/// What the drop targets tell the host; read once per host pass, so a drop adds no wake of its own.
pub enum DropEvent {
    /// A drag is over this window (a notch, a dock or a popup of the dock's) at a screen point, or (`None`) has left it.
    Over(HWND, Option<POINT>, Cargo),
    /// Files dropped on this window at a screen point.
    Files(HWND, POINT, Cargo, Vec<String>),
    /// Pictures and links from a browser, dropped on a notch at a screen point.
    Handed(HWND, POINT, Vec<Handed>),
    /// A file drag reached a tucked surface's edge strip (it gets no mouse moves during a drag): show the surface.
    Edge(HWND),
    /// A screenshot from the pill (its id, `shot_os`) dropped on the notch: the Shelf keeps it.
    Shot(u64),
}
pub type Drops = Rc<Queue>;

/// What a drag carries, read once as it enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    Files,
    /// Only programs and shortcuts: the dock can pin them.
    Programs,
    /// Only folders: the dock can pin them as stacks.
    Folders,
    /// A picture or a link from a browser: the notch keeps it.
    Handed,
    /// A screenshot from the pill.
    Shot,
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

/// A drag over ROQA: what it carries and what may be done with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cargo {
    pub carried: Carried,
    /// Its app lets the files go, and Ctrl is not held: a folder takes the files themselves, not copies.
    pub moves: bool,
    /// The Recycle Bin can hold them: files its app lets go, each on a fixed drive. Elsewhere Windows deletes for good.
    pub recycles: bool,
}

/// What Windows writes beside the file: `text`, with `name` where it says `%1`. No text is no badge either.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub text: &'static str,
    pub name: String,
    /// The file stays where it is and a copy is made.
    pub copies: bool,
}

/// What the drop targets and the host share.
#[derive(Default)]
pub struct Queue {
    pub events: RefCell<Vec<DropEvent>>,
    /// The place under the drag takes what it carries, so the pointer tells the truth. The host answers each event on
    /// its next pass; a drag that just came in, or one of ROQA's own (no pass runs in its loop), counts as taken.
    pub takes: Cell<bool>,
    /// What a drop does there, for as long as it is taken.
    pub words: RefCell<Words>,
    /// The Shelf's own files are being dragged out: the notch does not take them back.
    pub own: Cell<bool>,
    /// Windows' own drawer of the picture under the pointer, made on the first drag. Without it that picture vanishes
    /// over ROQA.
    picture: OnceCell<Option<IDropTargetHelper>>,
}
impl Queue {
    fn push(&self, event: DropEvent) {
        let mut events = self.events.borrow_mut();
        // Only the last place matters: ROQA's own drags end before the host reads any.
        if let (Some(DropEvent::Over(last, Some(_), _)), DropEvent::Over(hwnd, Some(_), _)) =
            (events.last(), &event)
            && last == hwnd
        {
            events.pop();
        }
        events.push(event);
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
    crate::shot_os::format(CF_HDROP.0, -1)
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

/// The bytes `data` holds under `format`, unless there are more than `most`.
pub(crate) fn bytes(data: &IDataObject, format: &FORMATETC, most: usize) -> Option<Vec<u8>> {
    // SAFETY: the medium is owned until `ReleaseStgMedium`; its global is read only while locked, at its own size.
    unsafe {
        let mut medium = data.GetData(format).ok()?;
        let read = (medium.tymed == TYMED_HGLOBAL.0 as u32)
            .then(|| global_bytes(medium.u.hGlobal, most))
            .flatten();
        ReleaseStgMedium(&mut medium);
        read
    }
}

/// # Safety
/// `global` is a live global of the caller's medium.
pub(crate) unsafe fn global_bytes(global: HGLOBAL, most: usize) -> Option<Vec<u8>> {
    // SAFETY: as the caller promises; the bytes are copied while the global is locked.
    unsafe {
        let size = GlobalSize(global);
        let start = GlobalLock(global).cast::<u8>();
        if start.is_null() {
            return None;
        }
        let read = (size <= most).then(|| std::slice::from_raw_parts(start, size).to_vec());
        let _ = GlobalUnlock(global);
        read
    }
}

/// The id of a screenshot dragged from the pill.
fn dropped_shot(data: &IDataObject) -> Option<u64> {
    let format = crate::shot_os::format(crate::shot_os::shot_format(), -1);
    let id = bytes(data, &format, 64)?;
    Some(u64::from_le_bytes(id.get(..8)?.try_into().ok()?))
}

/// Where a drop target sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Notch,
    Dock,
    /// A popup of the dock's, opened by a file resting on its tile.
    Popup,
    /// A tucked surface's edge strip: it only asks the surface to show, and takes no drop.
    Edge,
}

#[implement(IDropTarget)]
struct DropTarget {
    hwnd: HWND,
    drops: Drops,
    place: Place,
    /// The drag now over this window, when it carries something taken here; set at enter, so over and drop need not ask
    /// again.
    cargo: Cell<Option<Cargo>>,
    /// What the host last heard, so a drag resting still adds no events.
    told: Cell<Option<(POINT, Cargo)>>,
    /// Whose drag it is, and what Windows was last told to write beside it.
    source: RefCell<Option<IDataObject>>,
    said: RefCell<Option<(bool, Words)>>,
}

/// The effect for a source that allows `allowed`: a link where it may (the file stays where it is), else a copy. Windows
/// refuses a drop whose effect the source does not allow. Never a move, also when ROQA moves the file itself: its source
/// would then delete it.
fn chosen(allowed: DROPEFFECT) -> DROPEFFECT {
    [DROPEFFECT_LINK, DROPEFFECT_COPY]
        .into_iter()
        .find(|effect| allowed.0 & effect.0 != 0)
        .unwrap_or(DROPEFFECT_NONE)
}

/// The effects the source allows.
fn allowed(effect: *mut DROPEFFECT) -> DROPEFFECT {
    // SAFETY: OLE passes a valid effect for the call's duration, or null.
    unsafe { effect.as_ref() }.map_or(DROPEFFECT_NONE, |effect| *effect)
}

/// Turns the effects the source allows, in `effect`, into the answer, and returns it.
fn answer(effect: *mut DROPEFFECT, takes: bool) -> DROPEFFECT {
    let answer = if takes {
        chosen(allowed(effect))
    } else {
        DROPEFFECT_NONE
    };
    // SAFETY: OLE passes a valid, writable effect for the call's duration, or null.
    if let Some(effect) = unsafe { effect.as_mut() } {
        *effect = answer;
    }
    answer
}

/// Whether `data` holds `format`. The shell answers `S_FALSE`, a success code, for one it does not hold.
pub(crate) fn holds(data: &IDataObject, format: &FORMATETC) -> bool {
    // SAFETY: `data` is the live object OLE hands the calling method; the format is a plain value.
    unsafe { data.QueryGetData(format) == S_OK }
}

/// Windows' own form of `words`; `None` gives its place back to Windows' words. A drop refused is Windows' "no" sign.
fn description(takes: Option<bool>, words: &Words) -> DROPDESCRIPTION {
    let mut said = DROPDESCRIPTION {
        r#type: match takes {
            None => DROPIMAGE_INVALID,
            Some(false) => DROPIMAGE_NONE,
            Some(true) if words.text.is_empty() => DROPIMAGE_NOIMAGE,
            Some(true) if words.copies => DROPIMAGE_COPY,
            Some(true) => DROPIMAGE_MOVE,
        },
        ..Default::default()
    };
    if takes == Some(true) {
        let wide = |text: &str| {
            let mut units = [0u16; 260];
            // The last one stays 0, whatever the length.
            (units[..259].iter_mut().zip(text.encode_utf16())).for_each(|(to, unit)| *to = unit);
            units
        };
        said.szMessage = wide(words.text);
        said.szInsert = wide(&words.name);
    }
    said
}

/// Asks Windows to write `said` beside the file. A source that draws no words of its own refuses it.
fn describe(data: &IDataObject, said: &DROPDESCRIPTION) {
    // SAFETY: registers (or finds) a named format; the packed value is read as its own bytes.
    let _ = unsafe {
        let format = RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16;
        let bytes = std::slice::from_raw_parts((&raw const *said).cast::<u8>(), size_of_val(said));
        crate::shot_os::put(data, format, -1, bytes)
    };
}

impl DropTarget {
    /// What a drag that just came in carries, when this place takes it.
    fn read(&self, data: &IDataObject) -> Option<Cargo> {
        let cargo = |carried| Cargo {
            carried,
            moves: false,
            recycles: false,
        };
        let files = holds(data, &hdrop_format());
        // A screenshot from the pill and a browser's things are for the Shelf only, never a dock. They are asked first:
        // the data object they travel in may also answer for files.
        if matches!(self.place, Place::Notch | Place::Edge) {
            let shot = crate::shot_os::format(crate::shot_os::shot_format(), -1);
            if holds(data, &shot) {
                return Some(cargo(Carried::Shot));
            }
            if handed_os::offers(data, files) {
                return Some(cargo(Carried::Handed));
            }
        }
        if !files {
            return None;
        }
        if self.place == Place::Edge {
            return Some(cargo(Carried::Files));
        }
        let paths = dropped_files(data);
        Some(Cargo {
            recycles: !paths.is_empty() && paths.iter().all(|path| drive_type(path) == DRIVE_FIXED),
            ..cargo(Carried::of(&paths))
        })
    }
    /// Tells the host where the drag is, if that or what it may do changed.
    fn over(&self, cargo: Cargo, keys: MODIFIERKEYS_FLAGS, point: &POINTL, allowed: DROPEFFECT) {
        let cargo = given(cargo, keys, allowed);
        let at = (screen(point), cargo);
        if self.told.replace(Some(at)) != Some(at) {
            self.drops
                .push(DropEvent::Over(self.hwnd, Some(at.0), cargo));
        }
    }
    /// Has Windows write what a drop here does, when that changed.
    fn say(&self, takes: bool) {
        let words = self.drops.words.borrow();
        let mut said = self.said.borrow_mut();
        let same = |(was, text): &(bool, Words)| *was == takes && *text == *words;
        if !said.as_ref().is_some_and(same)
            && let Some(source) = &*self.source.borrow()
        {
            describe(source, &description(Some(takes), &words));
            *said = Some((takes, words.clone()));
        }
    }
}

/// `cargo` with what the source and the keys allow now.
fn given(cargo: Cargo, keys: MODIFIERKEYS_FLAGS, allowed: DROPEFFECT) -> Cargo {
    let free = allowed.0 & DROPEFFECT_MOVE.0 != 0;
    Cargo {
        moves: free && keys.0 & MK_CONTROL.0 == 0,
        recycles: free && cargo.recycles,
        ..cargo
    }
}

fn screen(point: &POINTL) -> POINT {
    POINT {
        x: point.x,
        y: point.y,
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let Some(source) = data.as_ref() else {
            answer(effect, false);
            return Ok(());
        };
        let cargo = self.read(source).filter(|_| {
            if self.place == Place::Edge {
                self.drops.push(DropEvent::Edge(self.hwnd));
            }
            self.place != Place::Edge && !(self.place == Place::Notch && self.drops.own.get())
        });
        self.cargo.set(cargo);
        self.told.set(None);
        self.said.replace(None);
        self.source.replace(cargo.map(|_| source.clone()));
        if let Some(cargo) = cargo {
            self.drops.takes.set(true);
            self.drops.words.take();
            self.over(cargo, keys, point, allowed(effect));
            self.say(true);
        }
        let effect = answer(effect, cargo.is_some());
        // SAFETY: our own window and the live data object of this call; the point outlives it.
        self.drops.picture(|picture| unsafe {
            picture.DragEnter(self.hwnd, source, &screen(point), effect)
        });
        Ok(())
    }
    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let takes = self.cargo.get().is_some_and(|cargo| {
            self.over(cargo, keys, point, allowed(effect));
            self.say(self.drops.takes.get());
            self.drops.takes.get()
        });
        let effect = answer(effect, takes);
        // SAFETY: the point outlives the call.
        self.drops
            .picture(|picture| unsafe { picture.DragOver(&screen(point), effect) });
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        // SAFETY: ends the picture `DragEnter` began.
        self.drops.picture(|picture| unsafe { picture.DragLeave() });
        if let Some(source) = self.source.take() {
            describe(&source, &description(None, &Words::default()));
        }
        if let Some(cargo) = self.cargo.take() {
            self.drops.push(DropEvent::Over(self.hwnd, None, cargo));
        }
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.source.take();
        let cargo = self.cargo.take();
        let event = cargo.zip(data.as_ref()).and_then(|(cargo, source)| {
            let at = screen(point);
            match cargo.carried {
                Carried::Shot => dropped_shot(source).map(DropEvent::Shot),
                Carried::Handed => {
                    let handed = handed_os::take(source);
                    (!handed.is_empty()).then(|| DropEvent::Handed(self.hwnd, at, handed))
                }
                _ => {
                    let files = dropped_files(source);
                    let cargo = given(cargo, keys, allowed(effect));
                    (!files.is_empty()).then(|| DropEvent::Files(self.hwnd, at, cargo, files))
                }
            }
        });
        let effect = answer(effect, event.is_some());
        if let Some(source) = data.as_ref() {
            // SAFETY: the live data object of this call; the point outlives it.
            self.drops
                .picture(|picture| unsafe { picture.Drop(source, &screen(point), effect) });
        }
        // With files the pointer is still over the notch: it stays open until the pointer leaves.
        let left = cargo.map(|cargo| DropEvent::Over(self.hwnd, None, cargo));
        if let Some(event) = event.or(left) {
            self.drops.push(event);
        }
        Ok(())
    }
}

/// Makes `hwnd` take drops. OLE holds its own reference until `revoke`.
pub fn register(hwnd: HWND, drops: &Drops, place: Place) -> Result<()> {
    // SAFETY: `hwnd` is our own live window on this OLE-initialised STA thread.
    unsafe { RegisterDragDrop(hwnd, &target(hwnd, drops, place)) }
}

fn target(hwnd: HWND, drops: &Drops, place: Place) -> IDropTarget {
    DropTarget {
        hwnd,
        drops: Rc::clone(drops),
        place,
        cargo: Cell::new(None),
        told: Cell::new(None),
        source: RefCell::new(None),
        said: RefCell::new(None),
    }
    .into()
}

/// Undoes `register`; call before destroying the window. A window that never registered just errors.
pub fn revoke(hwnd: HWND) {
    // SAFETY: scalar window handle of our own live window.
    let _ = unsafe { RevokeDragDrop(hwnd) };
}

/// A popup's window that takes drops for as long as this lives; drop it before the window.
pub struct Taker(HWND);
impl Taker {
    pub fn new(hwnd: HWND, drops: &Drops) -> Option<Self> {
        register(hwnd, drops, Place::Popup)
            .inspect_err(|error| eprintln!("Popup drop target: {error}"))
            .ok()
            .map(|()| Self(hwnd))
    }
}
impl Drop for Taker {
    fn drop(&mut self) {
        revoke(self.0);
    }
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
/// `GetDriveType` of a drive that stays in the computer (or an outside disk that says it does).
const DRIVE_FIXED: u32 = 3;

/// A regular file (not a link) on a fixed or removable drive; anything else, including an unknown drive, fails closed.
pub fn is_local_file(path: &str) -> bool {
    matches!(drive_type(path), 2 /* DRIVE_REMOVABLE */ | DRIVE_FIXED)
        && !path.contains('"')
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

/// Opens the Windows share sheet for `paths` at `notch` (works without app packaging). The sheet asks for the
/// files later; a short worker resolves them, never the host thread.
pub fn share(notch: HWND, paths: &[String]) -> Result<()> {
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
    let title = HSTRING::from(match paths {
        [one] => one.rsplit('\\').next().unwrap_or(one).to_owned(),
        _ => format!("{} files", paths.len()),
    });
    let paths = paths.to_vec();
    let handler =
        TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let request = args.Request()?;
            let data = request.Data()?;
            data.Properties()?.SetTitle(&title)?;
            let deferral = request.GetDeferral()?;
            let paths = paths.clone();
            std::thread::spawn(move || -> Result<()> {
                // A file gone since it was shelved is left out; with none the sheet is empty, and Windows says so itself.
                let file = |path: &String| -> Result<IStorageItem> {
                    StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?
                        .join()?
                        .cast()
                };
                let items: Vec<_> = paths
                    .iter()
                    .filter_map(|path| file(path).ok())
                    .map(Some)
                    .collect();
                if !items.is_empty() {
                    data.SetStorageItemsReadOnly(&IIterable::from(items))?;
                }
                deferral.Complete()
            });
            Ok(())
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
    const NONE: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(0);

    /// A drag of `data` from another app that allows `allowed`, entering `place` and then moving on it: both answers,
    /// and the target for what comes next.
    fn drag(data: IDataObject, allowed: DROPEFFECT, place: Place) -> Dragged {
        let drops = Drops::default();
        let target = target(HWND::default(), &drops, place);
        let (mut entered, mut moved) = (allowed, allowed);
        let at = POINTL::default();
        // SAFETY: a live target and data object; each effect outlives its call.
        unsafe {
            target.DragEnter(&data, NONE, at, &mut entered).unwrap();
            target.DragOver(NONE, at, &mut moved).unwrap();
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
    impl Dragged {
        fn drop(&self, allowed: DROPEFFECT) -> DROPEFFECT {
            let mut effect = allowed;
            // SAFETY: a live target and data object; the effect outlives the call.
            unsafe {
                let at = POINTL::default();
                self.target.Drop(&self.data, NONE, at, &mut effect).unwrap();
            }
            effect
        }
        /// Windows' words as they now stand in the drag: the badge, the text and the name.
        fn said(&self) -> Option<(i32, String, String)> {
            // SAFETY: finds a named format; the bytes are exactly one plain value.
            let said = unsafe {
                let format = RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16;
                let bytes = bytes(&self.data, &crate::shot_os::format(format, -1), 4096)?;
                assert!(bytes.len() >= size_of::<DROPDESCRIPTION>());
                bytes.as_ptr().cast::<DROPDESCRIPTION>().read_unaligned()
            };
            let text = |units: [u16; 260]| {
                let end = units.iter().position(|&unit| unit == 0).unwrap();
                String::from_utf16_lossy(&units[..end])
            };
            Some((said.r#type.0, text(said.szMessage), text(said.szInsert)))
        }
    }
    fn ole() {
        // SAFETY: OLE on this test's own thread; the thread ends with the test.
        unsafe { windows::Win32::System::Ole::OleInitialize(None).unwrap() };
    }
    fn files(paths: &[&str]) -> IDataObject {
        ole();
        let paths: Vec<_> = paths.iter().map(|&path| path.to_owned()).collect();
        crate::shot_os::file_data(&paths).unwrap()
    }
    /// What a browser drags: a file it only names, with `content`, and the address it came from.
    fn browser(name: &str, content: &[u8], address: &str) -> IDataObject {
        use windows::Win32::UI::Shell::{
            CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, CFSTR_INETURLW, FILEDESCRIPTORW,
            SHCreateDataObject,
        };
        ole();
        let wide = |text: &str| -> Vec<u8> {
            let units = text.encode_utf16().chain([0]);
            units.flat_map(u16::to_le_bytes).collect()
        };
        let mut file = 1u32.to_le_bytes().to_vec();
        file.resize(4 + size_of::<FILEDESCRIPTORW>() - 520, 0);
        file.extend(wide(name));
        file.resize(4 + size_of::<FILEDESCRIPTORW>(), 0);
        // SAFETY: a shell object on this thread; every format is copied into it.
        unsafe {
            let data: IDataObject = SHCreateDataObject(None, None, None).unwrap();
            for (format, index, bytes) in [
                (CFSTR_FILEDESCRIPTORW, -1, &file[..]),
                (CFSTR_FILECONTENTS, 0, content),
                (CFSTR_INETURLW, -1, &wide(address)[..]),
            ] {
                let format = RegisterClipboardFormatW(format) as u16;
                crate::shot_os::put(&data, format, index, bytes).unwrap();
            }
            data
        }
    }

    #[test]
    fn a_source_that_allows_only_a_copy_can_drop() {
        // An effect the source does not allow makes Windows refuse the drop.
        for place in [Place::Notch, Place::Dock, Place::Popup] {
            let answers = drag(files(&[r"C:\a.txt"]), DROPEFFECT_COPY, place).answers;
            assert_eq!(answers, (DROPEFFECT_COPY, DROPEFFECT_COPY), "{place:?}");
        }
    }

    #[test]
    fn a_file_dropped_on_the_notch_reaches_the_shelf() {
        let drag = drag(files(&[r"C:\a.txt"]), DROPEFFECT_LINK, Place::Notch);
        assert_eq!(drag.drop(DROPEFFECT_LINK), DROPEFFECT_LINK);
        let events = drag.drops.events.borrow();
        assert!(
            matches!(events.last(), Some(DropEvent::Files(_, _, _, paths)) if paths == &[r"C:\a.txt"])
        );
    }

    #[test]
    fn an_edge_strip_takes_no_drop() {
        let drag = drag(files(&[r"C:\a.txt"]), DROPEFFECT_LINK, Place::Edge);
        assert_eq!(drag.answers, (DROPEFFECT_NONE, DROPEFFECT_NONE));
        let events = drag.drops.events.borrow();
        assert!(matches!(events[..], [DropEvent::Edge(_)]));
    }

    #[test]
    fn a_file_may_move_only_when_its_app_lets_go_and_ctrl_is_up() {
        let free = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
        let base = Cargo {
            carried: Carried::Files,
            moves: false,
            recycles: true,
        };
        let may = |keys, allowed| {
            let cargo = given(base, keys, allowed);
            (cargo.moves, cargo.recycles)
        };
        assert_eq!(may(NONE, free), (true, true));
        assert_eq!(may(MK_CONTROL, free), (false, true));
        assert_eq!(may(NONE, DROPEFFECT_COPY), (false, false));
        // ROQA moves the file itself, so its app is never told to delete it.
        assert_eq!(chosen(free), DROPEFFECT_COPY);
        assert_eq!(chosen(DROPEFFECT_MOVE), DROPEFFECT_NONE);
    }

    #[test]
    fn windows_writes_what_a_drop_does_and_stops_when_the_file_leaves() {
        let drag = drag(files(&[r"C:\a.txt"]), DROPEFFECT_COPY, Place::Dock);
        let over = || {
            let mut effect = DROPEFFECT_COPY;
            // SAFETY: a live target; the effect outlives the call.
            unsafe { drag.target.DragOver(NONE, POINTL::default(), &mut effect) }.unwrap();
        };
        let said = |badge, text: &str, name: &str| Some((badge, text.into(), name.into()));
        assert_eq!(drag.said(), said(DROPIMAGE_NOIMAGE.0, "", ""));
        let words = |copies| Words {
            text: "Copy to %1",
            name: "Photos".into(),
            copies,
        };
        drag.drops.words.replace(words(true));
        over();
        assert_eq!(drag.said(), said(DROPIMAGE_COPY.0, "Copy to %1", "Photos"));
        drag.drops.words.replace(words(false));
        over();
        assert_eq!(drag.said(), said(DROPIMAGE_MOVE.0, "Copy to %1", "Photos"));
        drag.drops.takes.set(false);
        over();
        assert_eq!(drag.said(), said(DROPIMAGE_NONE.0, "", ""));
        // SAFETY: a live target.
        unsafe { drag.target.DragLeave() }.unwrap();
        assert_eq!(drag.said(), said(DROPIMAGE_INVALID.0, "", ""));
    }

    #[test]
    fn the_notch_takes_a_browsers_picture_and_link_and_the_dock_neither() {
        let picture = || browser("Harbour.jpg", b"picture", "https://example.com/h.jpg");
        let link = || browser("Garden plan.url", b"", "https://example.com/plan");
        for data in [picture, link as fn() -> IDataObject] {
            let taken = |place| drag(data(), DROPEFFECT_COPY, place).answers.1;
            assert_eq!(taken(Place::Notch), DROPEFFECT_COPY);
            assert_eq!(taken(Place::Dock), DROPEFFECT_NONE);
            let drag = drag(data(), DROPEFFECT_COPY, Place::Notch);
            assert_eq!(drag.drop(DROPEFFECT_COPY), DROPEFFECT_COPY);
            let events = drag.drops.events.borrow();
            assert!(
                matches!(events.last(), Some(DropEvent::Handed(_, _, things)) if things.len() == 1)
            );
        }
        // A program from a page, and an address that is no page, are not.
        for data in [
            browser("setup.exe", b"MZ", "javascript:alert(1)"),
            browser("a.url", b"", "file:///C:/a.exe"),
        ] {
            let answers = drag(data, DROPEFFECT_COPY, Place::Notch).answers;
            assert_eq!(answers.0, DROPEFFECT_NONE);
        }
    }

    #[test]
    fn a_share_is_known_without_touching_it() {
        assert!(is_network(r"\\server\share\docs"));
        assert!(!is_network("shell:RecycleBinFolder") && !is_network("notepad.exe"));
        assert!(!is_network(r"C:\Windows"), "a fixed drive is local");
    }
}
