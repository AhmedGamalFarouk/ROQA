//! The Windows side of `handed`: reads a browser's picture or link from a drag, and saves it in Downloads on a worker,
//! since a browser may still be fetching the picture. The Shelf then keeps that file like any other.

use crate::{
    handed,
    shelf::MAX_DROP,
    shelf_os::{Sta, bytes, global_bytes, holds},
    shot_os::format,
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};
use windows::{
    Win32::{
        Foundation::HWND,
        System::{
            Com::{FORMATETC, IDataObject, IStream, TYMED_HGLOBAL, TYMED_ISTREAM},
            DataExchange::RegisterClipboardFormatW,
            Ole::ReleaseStgMedium,
        },
        UI::Shell::{CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, CFSTR_INETURLW, FILEDESCRIPTORW},
    },
    core::{AgileReference, PCWSTR},
};

/// The most a picture may weigh.
const MOST: usize = 100 << 20;
/// Tells the host that `saved` has something.
const SAVED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 133;
const COULD_NOT: &str = "Couldn't keep that.";

/// One thing from a browser: the name its file gets, and what is in it.
pub struct Handed {
    name: String,
    content: Content,
}
enum Content {
    Bytes(Vec<u8>),
    /// The browser hands this one over as it is read.
    Stream(AgileReference<IStream>),
}

fn named(name: PCWSTR, lindex: i32) -> FORMATETC {
    // SAFETY: registers (or finds) a named format; `name` is one of the shell's own constants.
    format(unsafe { RegisterClipboardFormatW(name) } as u16, lindex)
}

/// The names of the files a drag offers without them being on the disk.
fn names(data: &IDataObject) -> Vec<String> {
    let wanted = named(CFSTR_FILEDESCRIPTORW, -1);
    if !holds(data, &wanted) {
        return Vec::new();
    }
    let read = bytes(data, &wanted, 1 << 20).unwrap_or_default();
    // A count, then one descriptor for each.
    let Some((count, files)) = read.split_first_chunk::<4>() else {
        return Vec::new();
    };
    files
        .chunks_exact(size_of::<FILEDESCRIPTORW>())
        .take((u32::from_le_bytes(*count) as usize).min(MAX_DROP))
        .map(|file| {
            // SAFETY: the chunk is exactly one descriptor, plain data that any bytes make.
            let file = unsafe { file.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() };
            let name = file.cFileName;
            let end = name
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(name.len());
            String::from_utf16_lossy(&name[..end])
        })
        .collect()
}

fn address(data: &IDataObject) -> Option<String> {
    let units: Vec<u16> = bytes(data, &named(CFSTR_INETURLW, -1), 1 << 16)?
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    handed::address(&String::from_utf16(&units).ok()?)
}

/// Whether the drag offers a picture or a link of its own. One with real `files` does so only for a browser's picture,
/// which comes with its address: a browser may delete the file it lends once the drop is over.
pub fn offers(data: &IDataObject, files: bool) -> bool {
    let link = holds(data, &named(CFSTR_INETURLW, -1));
    ((link || !files) && names(data).iter().any(|name| handed::is_picture(name)))
        || (link && !files && address(data).is_some())
}

/// What the drag offers, in the order it does: its pictures, or else its link. Read before the drop returns, since the
/// drag's data ends with it.
pub fn take(data: &IDataObject) -> Vec<Handed> {
    let names = names(data);
    let pictures: Vec<_> = names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            Some(Handed {
                name: handed::picture_name(name)?,
                content: content(data, index as i32)?,
            })
        })
        .collect();
    if !pictures.is_empty() {
        return pictures;
    }
    let link = || {
        let address = address(data)?;
        let title = names.iter().find_map(|name| handed::link_title(name));
        Some(Handed {
            name: handed::link_name(title.unwrap_or_default(), &address)?,
            content: Content::Bytes(handed::link_file(&address).into_bytes()),
        })
    };
    link().into_iter().collect()
}

fn content(data: &IDataObject, index: i32) -> Option<Content> {
    let wanted = FORMATETC {
        tymed: (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32,
        ..named(CFSTR_FILECONTENTS, index)
    };
    // SAFETY: the medium is owned until `ReleaseStgMedium`, and read as the kind it says it is.
    unsafe {
        let mut medium = data.GetData(&wanted).ok()?;
        let content = if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            global_bytes(medium.u.hGlobal, MOST).map(Content::Bytes)
        } else if medium.tymed == TYMED_ISTREAM.0 as u32 {
            medium
                .u
                .pstm
                .as_ref()
                .and_then(|stream| AgileReference::new(stream).ok())
                .map(Content::Stream)
        } else {
            None
        };
        ReleaseStgMedium(&mut medium);
        content
    }
}

/// Files saved for a notch, and whether they were dropped on Share.
pub struct Saved {
    pub notch: isize,
    pub share: bool,
    pub paths: Vec<String>,
}
static DONE: Mutex<Vec<Saved>> = Mutex::new(Vec::new());

/// What was saved since the last call.
pub fn saved() -> Vec<Saved> {
    std::mem::take(&mut *DONE.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Saves `things` in Downloads on a worker; `saved` has them when it is done. The Shelf only points at files, so they
/// stay there after they leave it.
pub fn save(notch: HWND, share: bool, things: Vec<Handed>) {
    // SAFETY: a scalar thread id query.
    let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    let notch = notch.0 as isize;
    crate::launch::work(COULD_NOT, move || {
        let (Ok(_sta), Some(folder)) = (Sta::enter(), crate::places::downloads()) else {
            return false;
        };
        let paths: Vec<_> = things
            .iter()
            .filter_map(|thing| store(Path::new(&folder), thing))
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        let all = paths.len() == things.len();
        if !paths.is_empty() {
            DONE.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Saved {
                    notch,
                    share,
                    paths,
                });
            crate::native_window::post_wake(host, SAVED);
        }
        all
    });
}

/// Writes `thing` into `folder` under a name nothing there has; a picture that ends early leaves nothing behind.
fn store(folder: &Path, thing: &Handed) -> Option<PathBuf> {
    let (path, mut file) = (1..1000).find_map(|nth| {
        let path = folder.join(handed::numbered(&thing.name, nth));
        #[expect(
            clippy::disallowed_methods,
            reason = "a new file the user dropped, in Downloads; it never replaces one"
        )]
        let file = std::fs::File::create_new(&path).ok()?;
        Some((path, file))
    })?;
    let written = match &thing.content {
        Content::Bytes(bytes) => file.write_all(bytes).is_ok(),
        Content::Stream(stream) => stream
            .resolve()
            .is_ok_and(|stream| pour(&stream, &mut file).is_some()),
    };
    drop(file);
    if !written {
        let _ = std::fs::remove_file(&path);
    }
    written.then_some(path)
}

/// Copies all of `stream` into `file`; none when it breaks, is empty or weighs too much.
fn pour(stream: &IStream, file: &mut std::fs::File) -> Option<()> {
    let mut buffer = vec![0u8; 1 << 16];
    let mut total = 0;
    loop {
        let mut read = 0;
        // SAFETY: the buffer and the count outlive the call, which writes at most the buffer's own size.
        unsafe {
            stream.Read(
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                Some(&mut read),
            )
        }
        .ok()
        .ok()?;
        if read == 0 {
            return (total > 0).then_some(());
        }
        total += read as usize;
        if total > MOST {
            return None;
        }
        file.write_all(&buffer[..read as usize]).ok()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Shell::SHCreateMemStream;

    fn thing(content: Content) -> Handed {
        Handed {
            name: "a.png".into(),
            content,
        }
    }

    #[test]
    fn a_picture_is_saved_beside_one_of_its_name_and_a_broken_one_leaves_nothing() {
        let _sta = Sta::enter().unwrap();
        let folder = std::env::temp_dir().join(format!("roqa-handed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let stream = |bytes: &[u8]| {
            // SAFETY: the shell copies the bytes into the stream.
            let stream = unsafe { SHCreateMemStream(Some(bytes)) }.unwrap();
            thing(Content::Stream(AgileReference::new(&stream).unwrap()))
        };
        let long = vec![7u8; 200_000];
        let first = store(&folder, &thing(Content::Bytes(b"one".to_vec()))).unwrap();
        let second = store(&folder, &stream(&long)).unwrap();
        assert!(first.ends_with("a.png") && second.ends_with("a (2).png"));
        assert_eq!(std::fs::read(&first).unwrap(), b"one");
        assert_eq!(std::fs::read(&second).unwrap(), long);
        assert!(store(&folder, &stream(&[])).is_none());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
