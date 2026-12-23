//! What Windows shows on an app's taskbar right-click, for the dock's app menu: its recent files and its own tasks
//! ("New window", "New incognito window"). Read once per right-click on a short worker, never kept or polled.
//! Recent files come from `IApplicationDocumentLists`. Windows has no call that reads another app's tasks, so they come
//! from the file the shell keeps them in: a file that reads differently than expected just gives no tasks.

use crate::{shelf_os, window_model::Identity};
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicUsize, Ordering},
};
use windows::{
    Win32::{
        Storage::EnhancedStorage::{
            PKEY_AppUserModel_ID, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath, PKEY_Title,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistStream, IStream,
                StructuredStorage::{PropVariantClear, PropVariantToBSTR},
            },
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        UI::Shell::{
            ADLT_RECENT, ApplicationDocumentLists, Common::IObjectArray, FOLDERID_ProgramFilesX64,
            FOLDERID_ProgramFilesX86, FOLDERID_System, FOLDERID_SystemX86, FOLDERID_Windows,
            IApplicationDocumentLists, IShellItem, IShellItem2, IShellLinkDataList, IShellLinkW,
            PropertiesSystem::IPropertyStore, SHCreateItemFromParsingName, SHCreateMemStream,
            SHLoadIndirectString, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SLDF_RUNAS_USER,
            ShellLink,
        },
    },
    core::{GUID, HSTRING, Interface, PWSTR, w},
};

/// Rows of each kind, at most.
const ROWS: usize = 4;
/// Readers at once. shortcut: a reader stuck on a dead share holds its place, and at four the menus stay plain;
/// time them out if that is ever reported.
const READERS: usize = 4;
/// Posted to the host when a list is ready; it only wakes the loop.
const READY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 68;
/// The shell's own files are a few KB.
const FILE_MAX: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub title: String,
    pub program: String,
    pub arguments: String,
    pub admin: bool,
}

#[derive(Default)]
pub struct Jump {
    /// Name and path, newest first.
    pub files: Vec<(String, String)>,
    pub tasks: Vec<Task>,
    /// The app's own exe, when it has one that can be started directly (a packaged app has none).
    pub program: Option<String>,
}

static RUNNING: AtomicUsize = AtomicUsize::new(0);
static ANSWERS: Mutex<Vec<(isize, Jump)>> = Mutex::new(Vec::new());

/// Reads `identity`'s list for the menu window `menu`; `answers` has it later. With every reader busy the menu stays
/// as it is.
pub fn ask(menu: isize, identity: &Identity) {
    let identity = identity.clone();
    if matches!(identity, Identity::Unavailable(_))
        || RUNNING.fetch_add(1, Ordering::AcqRel) >= READERS
    {
        RUNNING.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    // SAFETY: a scalar thread id query.
    let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    let spawned = std::thread::Builder::new()
        .name("roqa-jump".into())
        .spawn(move || {
            if let Ok(_sta) = shelf_os::Sta::enter() {
                let jump = read(&identity);
                ANSWERS
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((menu, jump));
                crate::native_window::post_wake(host, READY);
            }
            RUNNING.fetch_sub(1, Ordering::AcqRel);
        });
    if spawned.is_err() {
        RUNNING.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The lists read since the last call, each with the menu that asked.
pub fn answers() -> Vec<(isize, Jump)> {
    std::mem::take(&mut *ANSWERS.lock().unwrap_or_else(PoisonError::into_inner))
}

fn read(identity: &Identity) -> Jump {
    let id = match identity {
        Identity::Application(id) => id.clone(),
        Identity::Executable(path) => {
            let known = [
                FOLDERID_SystemX86,
                FOLDERID_System,
                FOLDERID_Windows,
                FOLDERID_ProgramFilesX86,
                FOLDERID_ProgramFilesX64,
            ]
            .iter()
            .filter_map(|folder| {
                let path = crate::system_os::known_folder(folder)?;
                Some((path.to_string_lossy().into_owned(), *folder))
            })
            .collect::<Vec<_>>();
            path_id(path, &known)
        }
        Identity::Routine(_) | Identity::Unavailable(_) => return Jump::default(),
    };
    Jump {
        files: if tracked() { files(&id) } else { Vec::new() },
        tasks: tasks_file(&id)
            .map(|bytes| tasks(&bytes))
            .unwrap_or_default(),
        program: program(identity),
    }
}

/// The ID the shell gives an app that sets none: its path, with a known folder written as its GUID.
fn path_id(path: &str, known: &[(String, GUID)]) -> String {
    known
        .iter()
        .find_map(|(folder, id)| {
            let (head, tail) = path.split_at_checked(folder.len())?;
            (head.eq_ignore_ascii_case(folder) && tail.starts_with('\\'))
                .then(|| format!("{{{id:?}}}{tail}"))
        })
        .unwrap_or_else(|| path.to_owned())
}

/// The shell's file name for an app ID: a CRC-64 of its upper-case UTF-16 text.
fn file_name(id: &str) -> String {
    let hash = id
        .to_uppercase()
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .fold(u64::MAX, |hash, byte| {
            (0..8).fold(hash ^ u64::from(byte), |hash, _| {
                (hash >> 1) ^ (0x92C6_4265_D321_39A4 * (hash & 1))
            })
        });
    format!("{hash:x}.customDestinations-ms")
}

fn tasks_file(id: &str) -> Option<Vec<u8>> {
    let path = std::path::PathBuf::from(std::env::var_os("APPDATA")?)
        .join(r"Microsoft\Windows\Recent\CustomDestinations")
        .join(file_name(id));
    (std::fs::metadata(&path).ok()?.len() <= FILE_MAX)
        .then(|| std::fs::read(path).ok())
        .flatten()
}

/// Windows Settings > Start > "Show recommended files ... and items in Jump Lists"; on unless turned off.
fn tracked() -> bool {
    let (mut value, mut size) = (1u32, 4u32);
    // SAFETY: terminated names; the DWORD and its size outlive the call, and a missing value leaves the default.
    let _ = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            w!("Start_TrackDocs"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    value != 0
}

/// The app's recent files that are still there; one on a network drive is left out, as looking at it can hang.
fn files(id: &str) -> Vec<(String, String)> {
    // SAFETY: COM calls on this worker's apartment; the ID string outlives them.
    let list = unsafe {
        CoCreateInstance::<_, IApplicationDocumentLists>(
            &ApplicationDocumentLists,
            None,
            CLSCTX_INPROC_SERVER,
        )
        .and_then(|lists| {
            lists.SetAppID(&HSTRING::from(id))?;
            lists.GetList::<IObjectArray>(ADLT_RECENT, 20)
        })
    };
    let Ok(list) = list else {
        return Vec::new();
    };
    // SAFETY: as above; `text` frees each shell string.
    unsafe {
        (0..list.GetCount().unwrap_or(0))
            .filter_map(|index| {
                let item: IShellItem = list.GetAt(index).ok()?;
                let path = text(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?);
                let name = text(item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?);
                shelf_os::is_local_file(&path).then_some((name, path))
            })
            .take(ROWS)
            .collect()
    }
}

/// Copies and frees a string the shell allocated.
///
/// # Safety
/// `value` is a terminated COM string this caller owns.
unsafe fn text(value: PWSTR) -> String {
    // SAFETY: per the contract; freed once, after the copy.
    unsafe {
        let text = value.to_string().unwrap_or_default();
        CoTaskMemFree(Some(value.0.cast()));
        text
    }
}

/// A shortcut file's app ID (only one the shell can start), its target and its arguments, each when it has one.
pub fn shortcut(path: &str) -> (Option<String>, Option<String>, Option<String>) {
    // SAFETY: shell metadata reads for a file the user dropped; `text` frees each string.
    let read = |item: &IShellItem2, key| unsafe {
        item.GetString(key)
            .ok()
            .map(|value| text(value))
            .filter(|value| !value.trim().is_empty())
    };
    // SAFETY: as above; the names outlive the calls.
    let item = |name: &str| unsafe {
        SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(name), None).ok()
    };
    let Some(link) = item(path) else {
        return (None, None, None);
    };
    (
        read(&link, &PKEY_AppUserModel_ID)
            .filter(|id| item(&format!(r"shell:AppsFolder\{id}")).is_some()),
        read(&link, &PKEY_Link_TargetParsingPath),
        read(&link, &PKEY_Link_Arguments),
    )
}

/// The exe Run as administrator and a recent file start. A packaged app's exe cannot be started directly.
pub fn program(identity: &Identity) -> Option<String> {
    let path = match identity {
        Identity::Executable(path) => path.clone(),
        Identity::Application(id) => {
            let target = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
            // SAFETY: shell metadata read on this worker; `text` frees the string.
            unsafe {
                SHCreateItemFromParsingName::<_, _, IShellItem2>(&target, None)
                    .and_then(|item| item.GetString(&PKEY_Link_TargetParsingPath))
                    .map(|path| text(path))
                    .ok()?
            }
        }
        Identity::Routine(_) | Identity::Unavailable(_) => return None,
    };
    (path.to_lowercase().ends_with(".exe") && shelf_os::is_local_file(&path)).then_some(path)
}

/// The Tasks group of a `customDestinations-ms` file: version, group count, 0; then per group its kind (0 named, 1 one
/// of the shell's own, 2 tasks), its links as the shell saves them, and a footer.
fn tasks(bytes: &[u8]) -> Vec<Task> {
    let mut found = Vec::new();
    // SAFETY: the stream copies `bytes`.
    if let Some(stream) = unsafe { SHCreateMemStream(Some(bytes)) } {
        // What was read before a surprise is still good.
        let _ = read_tasks(&stream, &mut found);
    }
    found.truncate(ROWS);
    found
}

fn read_tasks(stream: &IStream, found: &mut Vec<Task>) -> Option<()> {
    let [version, groups, _] = [number(stream)?, number(stream)?, number(stream)?];
    if version != 2 {
        return None;
    }
    for _ in 0..groups {
        let kind = number(stream)?;
        let links = match kind {
            0 => {
                let [low, high] = take::<2>(stream)?;
                for _ in 0..u16::from_le_bytes([low, high]) {
                    take::<2>(stream)?;
                }
                number(stream)?
            }
            1 => {
                number(stream)?;
                0
            }
            2 => number(stream)?,
            _ => return None,
        };
        for _ in 0..links {
            if GUID::from_u128(u128::from_be_bytes(take(stream)?)) != stored(ShellLink) {
                return None;
            }
            // SAFETY: a link object on this worker's apartment, loaded from a live stream it leaves at the next link.
            let link: IShellLinkW = unsafe {
                let link: IPersistStream =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
                link.Load(stream).ok()?;
                link.cast().ok()?
            };
            if kind == 2 {
                found.extend(task(&link));
            }
        }
        number(stream)?; // the footer
    }
    Some(())
}

/// A GUID as `from_u128` reads its stored bytes: the first three fields are little-endian on disk.
fn stored(id: GUID) -> GUID {
    GUID {
        data1: id.data1.swap_bytes(),
        data2: id.data2.swap_bytes(),
        data3: id.data3.swap_bytes(),
        data4: id.data4,
    }
}

fn take<const N: usize>(stream: &IStream) -> Option<[u8; N]> {
    let (mut bytes, mut read) = ([0; N], 0);
    // SAFETY: writes at most N bytes into `bytes`.
    let done = unsafe { stream.Read(bytes.as_mut_ptr().cast(), N as u32, Some(&mut read)) };
    (done.is_ok() && read as usize == N).then_some(bytes)
}

fn number(stream: &IStream) -> Option<u32> {
    take(stream).map(u32::from_le_bytes)
}

/// A saved link as a task; `None` for a separator. shortcut: a packaged app's task names its app ID as the path, so it
/// is left out; start it through `IApplicationActivationManager` if people ask for one.
fn task(link: &IShellLinkW) -> Option<Task> {
    // SAFETY: property and string reads from a live link into sized buffers; the PROPVARIANT is cleared.
    unsafe {
        let store: IPropertyStore = link.cast().ok()?;
        let mut value = store.GetValue(&PKEY_Title).ok()?;
        let title = PropVariantToBSTR(&value).map(|title| title.to_string());
        let _ = PropVariantClear(&mut value);
        let mut title = title.ok()?;
        if title.starts_with('@') {
            let mut loaded = [0u16; 256];
            SHLoadIndirectString(&HSTRING::from(&title), &mut loaded, None).ok()?;
            title = until_nul(&loaded);
        }
        let mut buffer = vec![0u16; 32768];
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
        let program = until_nul(&buffer);
        buffer.fill(0);
        link.GetArguments(&mut buffer).ok()?;
        let flags = link
            .cast::<IShellLinkDataList>()
            .and_then(|link| link.GetFlags())
            .unwrap_or(0);
        let runs = std::path::Path::new(&program).is_absolute()
            && program.to_lowercase().ends_with(".exe");
        (!title.is_empty() && runs).then(|| Task {
            title,
            program,
            arguments: until_nul(&buffer),
            admin: flags & SLDF_RUNAS_USER.0 as u32 != 0,
        })
    }
}

fn until_nul(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{STREAM_SEEK_CUR, STREAM_SEEK_SET};

    #[test]
    fn an_app_id_names_the_shells_file() {
        assert_eq!(file_name("chrome"), file_name("Chrome"));
        assert_eq!(
            file_name("Microsoft.Windows.Explorer"),
            "f01b4d95cf55d32a.customDestinations-ms"
        );
    }

    #[test]
    fn a_plain_exe_is_named_by_its_known_folder() {
        let known = [
            (r"C:\Windows\System32".to_owned(), FOLDERID_System),
            (r"C:\Windows".to_owned(), FOLDERID_Windows),
        ];
        let id = |path| path_id(path, &known);
        assert_eq!(
            id(r"c:\windows\system32\cmd.exe"),
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe"
        );
        assert_eq!(
            id(r"c:\windows\regedit.exe"),
            r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\regedit.exe"
        );
        assert_eq!(id(r"c:\windowsold\a.exe"), r"c:\windowsold\a.exe");
        assert_eq!(id(r"g:\vlc.exe"), r"g:\vlc.exe");
    }

    const NOTEPAD: &str = r"C:\Windows\notepad.exe";

    /// A link as the shell saves it in the file, its class first.
    fn saved(title: &str, path: &str, arguments: &str) -> Vec<u8> {
        // SAFETY: a link built and saved to a memory stream on this thread's apartment.
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(path)).unwrap();
            link.SetArguments(&HSTRING::from(arguments)).unwrap();
            let store: IPropertyStore = link.cast().unwrap();
            store.SetValue(&PKEY_Title, &title.into()).unwrap();
            store.Commit().unwrap();
            let stream = SHCreateMemStream(None).unwrap();
            let file: IPersistStream = link.cast().unwrap();
            file.Save(&stream, true).unwrap();
            let mut size = 0;
            stream.Seek(0, STREAM_SEEK_CUR, Some(&mut size)).unwrap();
            stream.Seek(0, STREAM_SEEK_SET, None).unwrap();
            let mut bytes = vec![0; size as usize];
            let room = bytes.len() as u32;
            stream
                .Read(bytes.as_mut_ptr().cast(), room, None)
                .ok()
                .unwrap();
            let class = stored(ShellLink).to_u128().to_be_bytes();
            [class.to_vec(), bytes].concat()
        }
    }

    fn list(groups: &[&[u8]]) -> Vec<u8> {
        let mut bytes = [2u32, groups.len() as u32, 0]
            .map(u32::to_le_bytes)
            .concat();
        for group in groups {
            bytes.extend_from_slice(group);
            bytes.extend_from_slice(&0xBABF_FBAB_u32.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn only_the_tasks_group_is_read_and_a_broken_file_gives_what_came_before() {
        let _sta = shelf_os::Sta::enter().unwrap();
        let number = |value: u32| value.to_le_bytes().to_vec();
        let named = [
            number(0),
            vec![2, 0, b'H', 0, b'i', 0],
            number(1),
            saved("A page", NOTEPAD, "--page"),
        ]
        .concat();
        let shells = [number(1), number(2)].concat();
        let own = [
            number(2),
            number(3),
            saved("New window", NOTEPAD, "--new"),
            saved("Packaged", r"C:\Contoso.Mail_1!App", ""),
            saved("Private", NOTEPAD, "--private"),
        ]
        .concat();
        let whole = list(&[&named, &shells, &own]);
        let found = tasks(&whole);
        let titles: Vec<_> = found.iter().map(|task| task.title.as_str()).collect();
        assert_eq!(titles, ["New window", "Private"]);
        assert_eq!(found[0].arguments, "--new");
        assert!(found[0].program.eq_ignore_ascii_case(NOTEPAD));
        assert!(!found[0].admin);

        assert_eq!(tasks(&whole[..whole.len() - 40]), found[..1]);
        for junk in [&b""[..], b"\x02\0\0\0", &[0xFF; 64]] {
            assert!(tasks(junk).is_empty());
        }
        let mut endless = list(&[&own]);
        endless[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(tasks(&endless), found);
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a test shortcut in the temp folder, not app data"
    )]
    fn a_dropped_shortcut_pins_its_program_once_and_one_with_arguments_itself() {
        use crate::pins::{Pins, dropped};
        let _sta = shelf_os::Sta::enter().unwrap();
        let folder = std::env::temp_dir().join(format!("roqa-drop-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let link = |name: &str, arguments: &str| {
            let path = folder.join(name);
            // The file is the saved link without the class in front.
            std::fs::write(&path, &saved("", NOTEPAD, arguments)[16..]).unwrap();
            path.to_string_lossy().into_owned()
        };
        let (plain, page) = (link("Plain.lnk", ""), link("Page.lnk", "--page"));
        let mut pins = Pins::default();
        let own = dropped(&plain, &pins).unwrap();
        assert!(matches!(&own, Identity::Executable(path) if path.eq_ignore_ascii_case(NOTEPAD)));
        pins.insert(own, None).unwrap();
        assert_eq!(dropped(&plain, &pins), None);
        assert_eq!(dropped(NOTEPAD, &pins), None);
        assert_eq!(
            dropped(&page, &pins),
            Some(Identity::Executable(page.clone()))
        );
        std::fs::remove_dir_all(folder).unwrap();
        // An app pinned under its app ID is the same app as its exe.
        let shell = r"WindowsPowerShell\v1.0\powershell.exe";
        let id = format!(r"{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\{shell}");
        let mut pins = Pins::default();
        pins.insert(Identity::Application(id), None).unwrap();
        assert_eq!(
            dropped(&format!(r"C:\Windows\System32\{shell}"), &pins),
            None
        );
    }

    /// Prints counts only: the names are the user's own files.
    #[test]
    #[ignore = "reads this PC's jump lists"]
    fn this_pcs_lists() {
        let _sta = shelf_os::Sta::enter().unwrap();
        for id in std::env::var("ROQA_JUMP_IDS").unwrap().split(';') {
            let identity = if id.contains(r":\") {
                Identity::Executable(id.to_owned())
            } else {
                Identity::Application(id.to_owned())
            };
            let start = std::time::Instant::now();
            let jump = read(&identity);
            for task in &jump.tasks {
                if std::env::var_os("ROQA_JUMP_SHOW").is_some() {
                    println!("{task:?}");
                }
            }
            println!(
                "{id}: {} files, {} tasks, exe {}, {:?}",
                jump.files.len(),
                jump.tasks.len(),
                jump.program.is_some(),
                start.elapsed()
            );
        }
    }
}
