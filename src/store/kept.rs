//! The kept copies of the prayer record: what Clear and Restore leave behind (`prayers-<stamp>.roqa-prayers`, beside
//! the live record), so one slip is undone by restoring that file. A copy never replaces another.

use super::{HISTORY_MAX, write_capped};
use crate::tracking::History;
use std::io;
use std::path::{Path, PathBuf};

/// The extension the Restore dialog lists.
pub const EXTENSION: &str = "roqa-prayers";
/// The newest copies kept; the one with the most recorded days stays on top of them.
const KEEP: usize = 5;

/// Keeps a copy of `history` in `folder`; false when no day is recorded, so there is nothing to lose.
pub fn keep(folder: &Path, history: &History, stamp: &str) -> io::Result<bool> {
    if history.recorded_days() == 0 {
        return Ok(false);
    }
    adopt(folder);
    let path = free(folder, &format!("prayers-{stamp}"))?;
    write_capped(&path, history.text(), HISTORY_MAX)?;
    prune(folder, &path, history.recorded_days());
    Ok(true)
}

/// The one copy an older ROQA wrote over each time (`prayers.prev.roqa`) takes a name of its own, which the Restore
/// dialog lists.
pub fn adopt(folder: &Path) {
    let old = folder.join("prayers.prev.roqa");
    if old.is_file()
        && let Ok(path) = free(folder, "prayers-prev")
    {
        #[expect(
            clippy::disallowed_methods,
            reason = "gives an existing copy a free name, never new data"
        )]
        let _ = std::fs::rename(old, path);
    }
}

/// The kept copies in `folder`, in no order.
pub fn copies(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension().is_some_and(|e| e == EXTENSION)
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("prayers-"))
        })
        .collect()
}

/// The files in `folder` beside the live record that hold prayers: kept copies, and records set aside as damaged.
fn others(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name != "prayers.roqa"
            && !name.ends_with(".tmp")
            && (name.starts_with("prayers.") || name.ends_with(".roqa-prayers"))
            && path.is_file()
        {
            found.push(path);
        }
    }
    Ok(found)
}

/// Whether removing `folder` would lose prayer history; a folder that cannot be listed might. `trusted` is false when this run could not read the live file.
pub fn any(folder: &Path, history: &History, trusted: bool) -> bool {
    history.recorded_days() > 0
        || (!trusted && folder.join("prayers.roqa").exists())
        || others(folder).map_or(true, |files| !files.is_empty())
}

/// Before `folder` is removed: copies `history` (what ROQA knows now, not the file, which may be older) and the
/// fullest kept copy into `to`, and every file that does not read as a record byte for byte. Any failure is an error,
/// so nothing is removed on half a copy. A copy an earlier try made is used again.
pub fn rescue(
    folder: &Path,
    history: &History,
    trusted: bool,
    to: &Path,
    day: &str,
) -> io::Result<Vec<PathBuf>> {
    let mut sources = Vec::new();
    if history.recorded_days() > 0 {
        sources.push(history.text().into_bytes());
    }
    let live = folder.join("prayers.roqa");
    if !trusted && live.try_exists()? {
        sources.push(std::fs::read(live)?);
    }
    let mut fullest = (0, Vec::new());
    for path in others(folder)? {
        let bytes = std::fs::read(path)?;
        match std::str::from_utf8(&bytes).ok().and_then(History::parse) {
            Some(copy) if copy.recorded_days() > fullest.0 => {
                fullest = (copy.recorded_days(), bytes);
            }
            Some(_) => {}
            None => sources.push(bytes),
        }
    }
    if fullest.0 > 0 {
        sources.push(fullest.1);
    }
    let mut made: Vec<PathBuf> = Vec::new();
    for bytes in sources {
        let path = (1..1000)
            .map(|n| match n {
                1 => to.join(format!("ROQA-prayers-{day}.{EXTENSION}")),
                n => to.join(format!("ROQA-prayers-{day}-{n}.{EXTENSION}")),
            })
            .find(|path| !path.exists() || std::fs::read(path).is_ok_and(|old| old == bytes))
            .ok_or(io::ErrorKind::AlreadyExists)?;
        if !path.exists() {
            write_capped(&path, &bytes, u64::MAX)?;
        }
        // The only copy left after the delete: it is read back before anything goes.
        if std::fs::read(&path)? != bytes {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if !made.contains(&path) {
            made.push(path);
        }
    }
    Ok(made)
}

/// A name in `folder` that no file has: `stem`, then `stem-2` and on.
fn free(folder: &Path, stem: &str) -> io::Result<PathBuf> {
    (1..1000)
        .map(|n| match n {
            1 => folder.join(format!("{stem}.{EXTENSION}")),
            n => folder.join(format!("{stem}-{n}.{EXTENSION}")),
        })
        .find(|path| !path.exists())
        .ok_or_else(|| io::ErrorKind::AlreadyExists.into())
}

/// A copy read back whole, or none for a damaged one.
fn read(path: &Path) -> Option<History> {
    use std::io::Read;
    let mut text = String::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(HISTORY_MAX).read_to_string(&mut text).ok()?;
    History::parse(&text)
}

/// Drops the oldest copies past `KEEP`, by file time: never the one just written (`new`, with `days` recorded), the
/// one with the most recorded days, or one that cannot be read.
fn prune(folder: &Path, new: &Path, days: usize) {
    let mut old: Vec<_> = copies(folder)
        .into_iter()
        .filter(|path| path != new)
        .filter_map(|path| {
            let at = std::fs::metadata(&path).ok()?.modified().ok()?;
            Some((at, read(&path)?.recorded_days(), path))
        })
        .collect();
    old.sort_by_key(|copy| std::cmp::Reverse(copy.0));
    let most = old.iter().map(|copy| copy.1).max().filter(|&n| n > days);
    let fullest = old.iter().position(|copy| Some(copy.1) == most);
    for (at, (_, _, path)) in old.iter().enumerate().skip(KEEP - 1) {
        if Some(at) != fullest {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "a test writes temp files, never the store"
)]
mod tests {
    use super::*;
    use crate::tracking::State;
    use std::time::{Duration, SystemTime};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("roqa-kept-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// A record with `days` recorded days.
    fn record(days: i64) -> History {
        let mut history = History::default();
        history.start(20_000);
        for day in 0..days {
            history.set(20_000 + day, 0, State::OnTime);
        }
        history
    }
    /// The recorded days of every copy in `dir`, fewest first.
    fn days(dir: &Path) -> Vec<usize> {
        let mut days: Vec<_> = copies(dir)
            .iter()
            .map(|path| read(path).unwrap().recorded_days())
            .collect();
        days.sort();
        days
    }

    #[test]
    fn a_removal_copies_what_roqa_knows_the_fullest_copy_and_unreadable_files() {
        let (dir, to) = (folder("rescue"), folder("rescue-to"));
        // The file still holds one day; the third was marked a moment ago.
        std::fs::write(dir.join("prayers.roqa"), record(1).text()).unwrap();
        std::fs::write(dir.join("prayers-a.roqa-prayers"), record(9).text()).unwrap();
        std::fs::write(dir.join("prayers-b.roqa-prayers"), record(4).text()).unwrap();
        std::fs::write(dir.join("prayers.roqa.bad"), b"\xff\x00torn").unwrap();
        std::fs::write(dir.join("prayers.roqa-1-2.tmp"), "half").unwrap();
        std::fs::write(dir.join("store.roqa"), "x").unwrap();
        let made = rescue(&dir, &record(3), true, &to, "2026-12-22").unwrap();
        let mut held: Vec<_> = made.iter().map(|p| std::fs::read(p).unwrap()).collect();
        held.sort();
        let mut want = vec![
            record(3).text().into_bytes(),
            record(9).text().into_bytes(),
            b"\xff\x00torn".to_vec(),
        ];
        want.sort();
        assert_eq!(held, want);
        // Trying again makes no second set, and someone else's file of that name is never replaced.
        assert_eq!(
            rescue(&dir, &record(3), true, &to, "2026-12-22").unwrap(),
            made
        );
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 3);
        std::fs::write(&made[0], "mine").unwrap();
        let again = rescue(&dir, &record(3), true, &to, "2026-12-22").unwrap();
        assert!(!again.contains(&made[0]));
        assert_eq!(std::fs::read_to_string(&made[0]).unwrap(), "mine");
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(to));
    }

    #[test]
    fn a_record_this_run_could_not_read_is_copied_as_it_is() {
        let (dir, to) = (folder("held"), folder("held-to"));
        let none = History::default();
        assert!(!any(&dir, &none, true) && !any(&dir, &none, false));
        assert_eq!(rescue(&dir, &none, false, &to, "d").unwrap().len(), 0);
        std::fs::write(dir.join("prayers.roqa"), "roqa-prayers=2\nnew\n").unwrap();
        assert!(any(&dir, &none, false));
        let made = rescue(&dir, &none, false, &to, "d").unwrap();
        assert_eq!(
            std::fs::read_to_string(&made[0]).unwrap(),
            "roqa-prayers=2\nnew\n"
        );
        // A folder that is not there holds nothing; a place that takes no file is an error.
        assert!(
            rescue(&dir.join("no"), &none, true, &to, "d")
                .unwrap()
                .is_empty()
        );
        let file = dir.join("prayers.roqa");
        assert!(rescue(&dir, &record(2), true, &file, "d").is_err());
        assert!(any(&file, &none, true), "one that cannot be listed might");
        assert!(any(&dir, &record(1), true));
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(to));
    }

    #[test]
    fn a_second_change_leaves_the_first_copy_readable() {
        let dir = folder("twice");
        // Clear or Restore twice within one second: the same stamp.
        assert!(keep(&dir, &record(9), "20261222-101500").unwrap());
        assert!(keep(&dir, &record(2), "20261222-101500").unwrap());
        assert_eq!(days(&dir), [2, 9]);
        assert!(
            copies(&dir)
                .iter()
                .all(|p| p.extension().is_some_and(|e| e == "roqa-prayers")),
            "the Restore dialog lists them"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_record_without_days_makes_no_copy() {
        let dir = folder("blank");
        // Cleared with tracking on: a period is open and nothing is recorded.
        assert!(!keep(&dir, &record(0), "s").unwrap());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_newest_five_and_the_fullest_copy_stay() {
        let dir = folder("prune");
        let now = SystemTime::now();
        // Oldest first: the fullest is the oldest of all. One file that cannot be read is left alone.
        for (n, count) in [40, 1, 2, 3, 4, 5, 6].into_iter().enumerate() {
            let path = dir.join(format!("prayers-{n}.roqa-prayers"));
            std::fs::write(&path, record(count).text()).unwrap();
            std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(now + Duration::from_secs(3600 + n as u64))
                .unwrap();
        }
        std::fs::write(dir.join("prayers-odd.roqa-prayers"), "roqa-prayers=2\n").unwrap();
        // The person's own files, older than all of them.
        let own = ["prayers-notes.txt", "mine.roqa-prayers"].map(|name| dir.join(name));
        for path in &own {
            std::fs::write(path, record(1).text()).unwrap();
        }
        // The clock went back since: the copy just written is the oldest by its time, and still stays.
        assert!(keep(&dir, &record(7), "new").unwrap());
        assert!(dir.join("prayers-odd.roqa-prayers").exists());
        assert!(own.iter().all(|path| path.exists()));
        std::fs::remove_file(dir.join("prayers-odd.roqa-prayers")).unwrap();
        assert_eq!(days(&dir), [3, 4, 5, 6, 7, 40]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_copy_of_an_older_roqa_joins_the_others_and_replaces_none() {
        let dir = folder("adopt");
        let old = dir.join("prayers.prev.roqa");
        for count in [8, 9] {
            std::fs::write(&old, record(count).text()).unwrap();
            adopt(&dir);
            assert!(!old.exists());
        }
        assert_eq!(days(&dir), [8, 9]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
