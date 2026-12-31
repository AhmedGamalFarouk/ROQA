//! Files dropped on a pinned folder, a drive or the Recycle Bin: Windows moves, copies or recycles them on a worker, with
//! its own progress window for a long one. Explorer's Undo takes each back. Nothing is ever replaced (a name that is
//! taken gets a number) and nothing is deleted for good without Windows asking first.

use crate::shelf_os::Sta;
use std::path::Path;
use windows::{
    Win32::{
        System::Com::{CLSCTX_ALL, CoCreateInstance},
        UI::Shell::{
            FILEOPERATION_FLAGS, FOF_ALLOWUNDO, FOF_NOCONFIRMMKDIR, FOF_NOERRORUI,
            FOF_RENAMEONCOLLISION, FOF_WANTNUKEWARNING, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE,
            FOFX_SHOWELEVATIONPROMPT, FileOperation, IFileOperation, IShellItem,
            SHCreateItemFromParsingName,
        },
    },
    core::{HSTRING, Result},
};

const SAFE: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(
    FOFX_RECYCLEONDELETE.0
        | FOF_WANTNUKEWARNING.0
        | FOF_RENAMEONCOLLISION.0
        | FOF_NOCONFIRMMKDIR.0
        | FOF_NOERRORUI.0
        | FOFX_SHOWELEVATIONPROMPT.0,
);
/// Explorer's Undo takes it back.
const UNDO: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(FOF_ALLOWUNDO.0 | FOFX_ADDUNDORECORD.0);

/// What happens to the files, and the folder they go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filing {
    Move(String),
    Copy(String),
    Recycle,
}

impl Filing {
    fn failure(&self) -> &'static str {
        match self {
            Self::Copy(_) => "Couldn't copy that.",
            Self::Move(_) | Self::Recycle => "Couldn't move that.",
        }
    }
    /// Whether there is anything to do for `file`: one moved to the folder it is in stays as it is.
    fn wants(&self, file: &str) -> bool {
        let Self::Move(folder) = self else {
            return true;
        };
        let same = |parent: &Path| {
            let (from, to) = (parent.to_string_lossy(), folder.trim_end_matches('\\'));
            from.trim_end_matches('\\').to_lowercase() == to.to_lowercase()
        };
        !Path::new(file).parent().is_some_and(same)
    }
}

/// Files `paths` on a worker; what could not be done is said on the notice row.
// shortcut: an app that lends copies and deletes them as soon as the drop returns (an archive) can win the race; read
// them before `Drop` returns if someone meets it.
pub fn send(mut paths: Vec<String>, filing: Filing) {
    paths.retain(|path| filing.wants(path));
    if paths.is_empty() {
        return;
    }
    crate::launch::work(filing.failure(), move || {
        Sta::enter()
            .and_then(|_sta| run(&paths, &filing, SAFE | UNDO))
            .unwrap_or_else(|error| {
                eprintln!("File operation: {error}");
                false
            })
    });
}

/// Runs the whole of it as one operation, so one Undo takes it back; false when any part was left undone.
fn run(paths: &[String], filing: &Filing, flags: FILEOPERATION_FLAGS) -> Result<bool> {
    // SAFETY: shell objects made, used and released on this worker's apartment.
    unsafe {
        let item = |path: &String| {
            SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None)
        };
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(flags)?;
        let folder = match filing {
            Filing::Move(folder) | Filing::Copy(folder) => Some(item(folder)?),
            Filing::Recycle => None,
        };
        for path in paths {
            let file = item(path)?;
            match filing {
                Filing::Move(_) => operation.MoveItem(&file, folder.as_ref(), None, None)?,
                Filing::Copy(_) => operation.CopyItem(&file, folder.as_ref(), None, None)?,
                Filing::Recycle => operation.DeleteItem(&file, None)?,
            }
        }
        operation.PerformOperations()?;
        Ok(!operation.GetAnyOperationsAborted()?.as_bool())
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "a test writes files in its own temp folder, never the store"
)]
mod tests {
    use super::*;
    use std::fs;

    // Without `UNDO`: a test must not land in the owner's Explorer.

    /// A folder of its own with `from\a.txt` and `to\a.txt`.
    fn folder(name: &str) -> (std::path::PathBuf, [String; 1], String) {
        let root = std::env::temp_dir().join(format!("roqa-filing-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (part, text) in [("from", "new"), ("to", "old")] {
            fs::create_dir_all(root.join(part)).unwrap();
            fs::write(root.join(part).join("a.txt"), text).unwrap();
        }
        let path = |part: &str| root.join(part).to_string_lossy().into_owned();
        let (file, to) = (path(r"from\a.txt"), path("to"));
        (root, [file], to)
    }

    #[test]
    fn a_moved_file_never_replaces_one_of_its_name() {
        let _sta = Sta::enter().unwrap();
        let (root, files, to) = folder("move");
        assert!(run(&files, &Filing::Move(to), SAFE).unwrap());
        assert!(!Path::new(&files[0]).exists());
        assert_eq!(fs::read_to_string(root.join(r"to\a.txt")).unwrap(), "old");
        let texts = fs::read_dir(root.join("to")).unwrap();
        let texts = texts.map(|file| fs::read_to_string(file.unwrap().path()).unwrap());
        assert_eq!(texts.filter(|text| text == "new").count(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_copied_file_stays_where_it_was() {
        let _sta = Sta::enter().unwrap();
        let (root, files, to) = folder("copy");
        assert!(run(&files, &Filing::Copy(to), SAFE).unwrap());
        assert!(Path::new(&files[0]).exists());
        assert_eq!(fs::read_dir(root.join("to")).unwrap().count(), 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_that_is_gone_moves_nothing() {
        let _sta = Sta::enter().unwrap();
        let (root, files, to) = folder("gone");
        assert!(run(&files, &Filing::Move(format!("{to}\\missing")), SAFE).is_err());
        assert!(Path::new(&files[0]).exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_in_use_is_told() {
        let _sta = Sta::enter().unwrap();
        let (root, files, to) = folder("busy");
        let held =
            std::os::windows::fs::OpenOptionsExt::share_mode(fs::OpenOptions::new().read(true), 0)
                .open(&files[0])
                .unwrap();
        assert!(!run(&files, &Filing::Move(to), SAFE).unwrap_or(false));
        drop(held);
        assert!(Path::new(&files[0]).exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_moved_to_its_own_folder_stays_as_it_is() {
        let into = |folder: &str| Filing::Move(folder.into());
        assert!(!into(r"C:\Photos").wants(r"c:\photos\a.jpg"));
        assert!(!into(r"C:\").wants(r"C:\a.jpg"));
        assert!(into(r"C:\Photos").wants(r"C:\Photos\old\a.jpg"));
        assert!(Filing::Copy(r"C:\Photos".into()).wants(r"C:\Photos\a.jpg"));
    }
}
