//! File shelf (M5 S6): a pure, ordered list of file references. An entry is a path and its display name;
//! ROQA never reads, copies or thumbnails the file, and this module does no I/O, so a UNC path is only ever
//! marked "not checked" here. Whether a target still exists is learned at activation (`mark_missing`).

use crate::{layout::ROWS_SHOWN, shots::Shot, store::Store};
use std::rc::Rc;

/// Hard ceiling and default of the entries kept (UNVERIFIED default from m5-preparation.md section 4). A new
/// one evicts the oldest beyond the shelf's cap.
pub const MAX: usize = 12;
/// The rows of a list `len` long that show when `top` is asked to be the first: never past the last full page.
pub fn shown_rows(top: usize, len: usize) -> std::ops::Range<usize> {
    let first = top.min(len.saturating_sub(ROWS_SHOWN));
    first..(first + ROWS_SHOWN).min(len)
}
/// `top` moved by `by` rows (positive is down) and kept in the list; none when it is already at that end.
pub fn scrolled(top: usize, len: usize, by: i32) -> Option<usize> {
    let now = shown_rows(top, len).start;
    let wanted = now.saturating_add_signed(by as isize);
    let next = shown_rows(wanted, len).start;
    (next != now).then_some(next)
}

/// Longest accepted path, in chars; keeps a hostile drop from filling the store.
pub const MAX_PATH_CHARS: usize = 1024;
/// A drop reads at most this many items.
pub const MAX_DROP: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    /// Empty, too long, or holding characters no file name has (or the store line format cannot keep).
    Invalid,
    /// `\\.\`, `\\?\`, `\??\` namespaces and reserved device names such as `NUL`.
    Device,
    /// Not a drive-letter or UNC path.
    Relative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// Existence is unknown until the user activates the entry.
    Unknown,
    /// A UNC path: never touched by the host thread, so never checked.
    NotChecked,
    /// The last activation found nothing there. Kept, and retried on the next activation.
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub check: Check,
    /// A screenshot dropped from the pill: held in memory, never written to the store.
    pub shot: Option<Kept>,
}

/// A kept screenshot, compared by its id.
#[derive(Clone)]
pub struct Kept(pub Rc<Shot>);
impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}
impl Eq for Kept {}
impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kept({})", self.0.id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    entries: Vec<Entry>,
    /// Entries kept, `1..=MAX` (the settings' shelf size).
    cap: usize,
    /// The first row the list shows (`shown_rows`).
    top: usize,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            cap: MAX,
            top: 0,
        }
    }
}

const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// `GetDriveType` value of a mapped network drive (`DRIVE_REMOTE`).
pub const DRIVE_REMOTE: u32 = 4;

/// Case-insensitive key two spellings of one path share (no file system access, so no canonicalisation).
fn key(path: &str) -> String {
    path.to_lowercase()
}

/// Checks and normalises one path: `/` becomes `\` and a trailing `\` goes (except a root's).
pub fn validate(path: &str) -> Result<Entry, Reject> {
    if path.is_empty() || path.chars().count() > MAX_PATH_CHARS {
        return Err(Reject::Invalid);
    }
    let path = path.replace('/', "\\");
    // Before the character check: `\\?\` itself holds a `?`.
    if ["\\\\.\\", "\\\\?\\", "\\??\\"]
        .iter()
        .any(|prefix| path.starts_with(prefix))
    {
        return Err(Reject::Device);
    }
    if path.contains(|c: char| c.is_control() || "*?<>|\"".contains(c)) {
        return Err(Reject::Invalid);
    }
    let unc = path.starts_with("\\\\");
    let bytes = path.as_bytes();
    let drive =
        bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    if !unc && !drive {
        return Err(Reject::Relative);
    }
    // After a drive's `X:`, any other colon names an alternate data stream.
    if path[if drive { 2 } else { 0 }..].contains(':') {
        return Err(Reject::Invalid);
    }
    let root = if drive { 3 } else { 0 };
    let trimmed = path[root..].trim_end_matches('\\');
    let path = format!("{}{trimmed}", &path[..root]);
    let parts: Vec<&str> = path[root..].split('\\').collect();
    if unc && (parts.len() < 4 || parts[2].is_empty() || parts[3].is_empty()) {
        return Err(Reject::Invalid); // needs `\\server\share`
    }
    let last = parts.last().copied().unwrap_or("");
    let stem = last.trim_end_matches([' ', '.']);
    let stem = stem.split('.').next().unwrap_or(stem).to_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(Reject::Device);
    }
    // A link reads as its title: "Garden plan, example.com".
    let name = match crate::handed::link_title(last) {
        Some(title) if !title.is_empty() => title,
        _ if last.is_empty() => &path,
        _ => last,
    };
    Ok(Entry {
        name: name.to_owned(),
        check: if unc {
            Check::NotChecked
        } else {
            Check::Unknown
        },
        path,
        shot: None,
    })
}

impl Shelf {
    /// Loads the store's references; invalid, duplicate and over-cap lines are dropped, order is kept.
    pub fn from_store(store: &Store) -> Self {
        let mut shelf = Shelf::default();
        for entry in store.shelf.iter().filter_map(|path| validate(path).ok()) {
            if shelf.entries.len() < MAX && !shelf.has(&entry.path) {
                shelf.entries.push(entry);
            }
        }
        shelf
    }

    /// Replaces the store's shelf section; true when it changed, so the caller marks the store dirty.
    pub fn write_to(&self, store: &mut Store) -> bool {
        let paths: Vec<String> = self
            .entries
            .iter()
            .filter(|e| e.shot.is_none())
            .map(|e| e.path.clone())
            .collect();
        let changed = store.shelf != paths;
        store.shelf = paths;
        changed
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    /// The first row that shows.
    pub fn top(&self) -> usize {
        shown_rows(self.top, self.entries.len()).start
    }
    /// The entries that show.
    pub fn visible(&self) -> &[Entry] {
        &self.entries[shown_rows(self.top, self.entries.len())]
    }
    /// The entry's place behind row `slot`.
    pub fn absolute(&self, slot: usize) -> Option<usize> {
        (slot < self.visible().len()).then(|| self.top() + slot)
    }
    /// The list moves by `by` rows; false when it is already at that end.
    pub fn scroll(&mut self, by: i32) -> bool {
        let next = scrolled(self.top, self.entries.len(), by);
        self.top = next.unwrap_or(self.top);
        next.is_some()
    }
    /// What a drag from the file at `pressed` takes out: that file, or with `all` every file on the Shelf (every
    /// page). Shots (they drag their own way) and files already marked missing stay behind; no path is checked here.
    pub fn drag_paths(&self, pressed: &str, all: bool) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| (all || e.path == pressed) && travels(e))
            .map(|e| e.path.clone())
            .collect()
    }
    /// How many files a take-all drag carries; the "Drag all N" chip shows from 2.
    pub fn travel_count(&self) -> usize {
        self.entries.iter().filter(|e| travels(e)).count()
    }
    /// What a take-all drag leaves behind: (screenshots, files marked missing).
    pub fn left_out(&self) -> (usize, usize) {
        let shots = self.entries.iter().filter(|e| e.shot.is_some()).count();
        let missing = self.entries.len() - shots - self.travel_count();
        (shots, missing)
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn has(&self, path: &str) -> bool {
        self.entries.iter().any(|e| key(&e.path) == key(path))
    }

    /// Adds a dropped or chosen list: the valid items go to the front in list order (at most `MAX`), evicting the oldest
    /// beyond the cap. One already here comes to the front too, no longer marked missing, so a drop is always seen.
    /// Returns how many are new.
    pub fn add_all<S: AsRef<str>>(&mut self, paths: &[S]) -> usize {
        let mut fresh: Vec<Entry> = Vec::new();
        for entry in paths
            .iter()
            .take(MAX_DROP)
            .filter_map(|p| validate(p.as_ref()).ok())
        {
            if fresh.len() < self.cap && !fresh.iter().any(|f| key(&f.path) == key(&entry.path)) {
                fresh.push(entry);
            }
        }
        let before = self.entries.len();
        self.entries
            .retain(|e| !fresh.iter().any(|f| key(&f.path) == key(&e.path)));
        let added = fresh.len() - (before - self.entries.len());
        if !fresh.is_empty() {
            fresh.append(&mut self.entries);
            fresh.truncate(self.cap);
            self.entries = fresh;
            self.top = 0;
        }
        added
    }

    /// Keeps a screenshot dropped from the pill at the front, evicting the oldest beyond the cap; false when
    /// it is already here.
    pub fn add_shot(&mut self, shot: Rc<Shot>) -> bool {
        let path = format!("shot:{}", shot.id);
        if self.has(&path) {
            return false;
        }
        // The capsule reads "10:24 until quit": the thumbnail already says it is a screenshot.
        let name = shot.time.replace('-', ":");
        self.entries.insert(
            0,
            Entry {
                path,
                name,
                check: Check::NotChecked,
                shot: Some(Kept(shot)),
            },
        );
        self.entries.truncate(self.cap);
        self.top = 0;
        true
    }

    /// Sets the cap within `1..=MAX`; true when entries beyond it were dropped (the oldest go first).
    pub fn set_cap(&mut self, cap: usize) -> bool {
        self.cap = cap.clamp(1, MAX);
        let cut = self.entries.len() > self.cap;
        if cut {
            self.entries.truncate(self.cap);
        }
        cut
    }

    /// Removes an entry; false for an index past the end.
    pub fn remove(&mut self, index: usize) -> bool {
        let found = index < self.entries.len();
        if found {
            self.entries.remove(index);
        }
        found
    }

    pub fn restore(&mut self, index: usize, entry: Entry) -> bool {
        if self.entries.len() >= self.cap || self.has(&entry.path) {
            return false;
        }
        self.entries.insert(index.min(self.entries.len()), entry);
        true
    }

    /// An activation found the target gone (or present again): true when the shown state changed.
    pub fn set_missing(&mut self, index: usize, missing: bool) -> bool {
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        let check = match (missing, entry.check) {
            (_, Check::NotChecked) => return false,
            (true, _) => Check::Missing,
            (false, _) => Check::Unknown,
        };
        let changed = entry.check != check;
        entry.check = check;
        changed
    }
}

/// A file that can go out in a drag: not a kept shot, not marked missing.
fn travels(entry: &Entry) -> bool {
    entry.shot.is_none() && entry.check != Check::Missing
}

/// The notice after a take-all drop that left something behind (`left_out`); `None` when all went.
pub fn left_out_notice((shots, missing): (usize, usize)) -> Option<String> {
    Some(match (shots, missing) {
        (0, 0) => return None,
        (1, 0) => "Screenshot stayed. Drag it alone.".into(),
        (n, 0) => format!("{n} screenshots stayed. Drag them alone."),
        (0, 1) => "Left out 1 missing file.".into(),
        (0, n) => format!("Left out {n} missing files."),
        _ => "Left out screenshots and missing files.".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(shelf: &Shelf) -> Vec<&str> {
        shelf.entries().iter().map(|e| e.path.as_str()).collect()
    }

    #[test]
    fn the_list_scrolls_to_every_entry_stops_at_both_ends_and_shows_a_new_one_first() {
        let mut shelf = Shelf::default();
        shelf.add_all(&(0..12).map(|n| format!(r"C:\f{n}")).collect::<Vec<_>>());
        assert!(!shelf.scroll(-1), "already at the top");
        assert_eq!((shelf.top(), shelf.visible().len()), (0, ROWS_SHOWN));
        assert!(shelf.scroll(4));
        assert_eq!(shelf.absolute(0), Some(4));
        assert!(shelf.scroll(9), "a long flick lands on the end");
        assert_eq!(shelf.absolute(ROWS_SHOWN - 1), Some(11));
        assert_eq!(shelf.absolute(ROWS_SHOWN), None);
        assert!(!shelf.scroll(1));
        // Removing from the end keeps full rows in view.
        shelf.remove(11);
        assert_eq!((shelf.top(), shelf.visible().len()), (5, ROWS_SHOWN));
        shelf.add_all(&[r"C:\new"]);
        assert_eq!(shelf.visible()[0].name, "new");
        shelf.set_cap(1);
        assert_eq!((shelf.absolute(0), shelf.scroll(1)), (Some(0), false));
    }

    #[test]
    fn validation_accepts_drive_and_unc_paths_and_normalises_them() {
        let entry = validate("C:/Users/me/notes.txt").unwrap();
        assert_eq!(
            (entry.path.as_str(), entry.name.as_str(), entry.check),
            (r"C:\Users\me\notes.txt", "notes.txt", Check::Unknown)
        );
        assert_eq!(validate(r"D:\Photos\").unwrap().path, r"D:\Photos");
        assert_eq!(validate(r"D:\Photos\").unwrap().name, "Photos");
        let root = validate(r"C:\").unwrap();
        assert_eq!((root.path.as_str(), root.name.as_str()), (r"C:\", r"C:\"));
        // A dotted name that merely starts like a device name is a file name.
        assert!(validate(r"C:\data\console.log").is_ok());
        assert!(validate(r"C:\data\a.b.txt").is_ok());
    }

    #[test]
    fn unc_paths_are_marked_not_checked() {
        let entry = validate(r"\\server\share\docs\a.pdf").unwrap();
        assert_eq!(entry.check, Check::NotChecked);
        assert_eq!(entry.name, "a.pdf");
        assert_eq!(validate(r"\\server\share").unwrap().name, "share");
        assert_eq!(validate(r"\\server"), Err(Reject::Invalid));
        assert_eq!(validate(r"\\server\"), Err(Reject::Invalid));
    }

    #[test]
    fn device_relative_and_malformed_paths_are_rejected() {
        for device in [
            r"\\.\PhysicalDrive0",
            r"\\?\GLOBALROOT\Device\x",
            r"\\?\C:\x",
            r"\??\C:\x",
            r"C:\dir\NUL",
            r"C:\dir\nul.txt",
            r"C:\dir\Com1",
            r"C:\dir\con ",
        ] {
            assert_eq!(validate(device), Err(Reject::Device), "{device}");
        }
        for relative in [
            r"notes.txt",
            r"..\x",
            r"\rooted",
            r"C:x",
            r"C:",
            "file:///C:/x",
        ] {
            assert_eq!(validate(relative), Err(Reject::Relative), "{relative}");
        }
        for bad in [
            "",
            "C:\\a\nb",
            r"C:\a*b",
            r"C:\a:stream",
            r"C:\a|b",
            "C:\\a\0b",
        ] {
            assert_eq!(validate(bad), Err(Reject::Invalid), "{bad:?}");
        }
        assert_eq!(
            validate(&format!(r"C:\{}", "x".repeat(MAX_PATH_CHARS))),
            Err(Reject::Invalid)
        );
    }

    #[test]
    fn dedupe_ignores_case_slashes_and_a_trailing_separator() {
        let mut shelf = Shelf::default();
        assert_eq!(shelf.add_all(&[r"C:\A\b.txt"]), 1);
        assert_eq!(shelf.add_all(&["c:/a/B.TXT", r"C:\A\b.txt\"]), 0);
        assert_eq!(shelf.entries().len(), 1);
    }

    #[test]
    fn a_drop_list_adds_valid_new_items_in_list_order_at_the_front() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\old.txt"]);
        let added = shelf.add_all(&[
            r"C:\one.txt",
            r"relative.txt",       // rejected
            r"\\.\PhysicalDrive0", // rejected
            r"C:\two.txt",
            r"C:\ONE.txt", // duplicate inside the list
            r"C:\three.txt",
        ]);
        assert_eq!(added, 3);
        assert_eq!(
            paths(&shelf),
            [r"C:\one.txt", r"C:\two.txt", r"C:\three.txt", r"C:\old.txt"]
        );
        // One already on the Shelf comes to the front, and is there again.
        assert!(shelf.set_missing(3, true));
        assert_eq!(shelf.add_all(&[r"C:\OLD.txt"]), 0);
        assert_eq!(shelf.entries().len(), 4);
        assert_eq!(paths(&shelf)[..2], [r"C:\OLD.txt", r"C:\one.txt"]);
        assert_eq!(shelf.entries()[0].check, Check::Unknown);
        // Nothing valid: nothing changes, so nothing is repainted or written.
        assert_eq!(shelf.add_all::<&str>(&[]), 0);
        assert_eq!(shelf.add_all(&["x", ""]), 0);
    }

    #[test]
    fn the_cap_evicts_the_oldest_and_a_drop_reads_a_bounded_list() {
        let mut shelf = Shelf::default();
        for n in 0..MAX {
            shelf.add_all(&[format!(r"C:\f{n}.txt")]);
        }
        assert_eq!(shelf.entries().len(), MAX);
        assert_eq!(shelf.entries()[0].path, r"C:\f11.txt");
        shelf.add_all(&[r"C:\new.txt"]);
        assert_eq!(shelf.entries().len(), MAX);
        assert_eq!(shelf.entries()[0].path, r"C:\new.txt");
        assert!(!paths(&shelf).contains(&r"C:\f0.txt")); // the oldest went
        // A huge drop keeps the first MAX of the list and ignores items past MAX_DROP.
        let mut shelf = Shelf::default();
        let many: Vec<String> = (0..MAX_DROP + 10)
            .map(|n| format!(r"C:\d{n}.txt"))
            .collect();
        assert_eq!(shelf.add_all(&many), MAX);
        assert_eq!(paths(&shelf)[0], r"C:\d0.txt");
        assert_eq!(shelf.visible().len(), ROWS_SHOWN);
    }

    #[test]
    fn remove_and_missing_transitions_report_only_a_real_change() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\a.txt", r"\\srv\share\b.txt"]);
        assert!(shelf.set_missing(0, true));
        assert_eq!(shelf.entries()[0].check, Check::Missing);
        assert!(!shelf.set_missing(0, true)); // already known
        assert!(shelf.set_missing(0, false)); // present again at the next activation
        assert_eq!(shelf.entries()[0].check, Check::Unknown);
        // A UNC entry stays "not checked" whatever an activation reports.
        assert!(!shelf.set_missing(1, true));
        assert_eq!(shelf.entries()[1].check, Check::NotChecked);
        assert!(!shelf.set_missing(9, true));
        assert!(!shelf.remove(5));
        assert!(shelf.remove(0));
        assert_eq!(paths(&shelf), [r"\\srv\share\b.txt"]);
    }

    #[test]
    fn undo_restores_the_entry_in_order_without_displacing_or_duplicating_other_entries() {
        let mut shelf = Shelf::default();
        shelf.set_cap(3);
        shelf.add_all(&[r"C:\a.txt", r"C:\b.txt", r"C:\c.txt"]);
        let removed = shelf.entries()[1].clone();
        assert!(shelf.remove(1));
        shelf.add_all(&[r"C:\new.txt"]);
        assert!(!shelf.restore(1, removed.clone()));
        assert_eq!(paths(&shelf), [r"C:\new.txt", r"C:\a.txt", r"C:\c.txt"]);

        assert!(shelf.remove(0));
        assert!(shelf.restore(1, removed.clone()));
        assert_eq!(paths(&shelf), [r"C:\a.txt", r"C:\b.txt", r"C:\c.txt"]);

        assert!(shelf.remove(0));
        assert!(!shelf.restore(1, removed));
        assert_eq!(paths(&shelf), [r"C:\b.txt", r"C:\c.txt"]);
    }

    #[test]
    fn the_store_round_trip_keeps_order_and_drops_bad_lines() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\a.txt", r"\\srv\share\b.txt", r"C:\c.txt"]);
        let mut store = Store::default();
        assert!(shelf.write_to(&mut store));
        assert!(
            !shelf.write_to(&mut store),
            "an unchanged shelf must not mark the store dirty"
        );
        let dir = std::env::temp_dir().join(format!("roqa-shelf-test-{}", std::process::id()));
        let file = dir.join("store.roqa");
        store.save(&file).unwrap();
        let (loaded, _) = crate::store::load(&file);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Shelf::from_store(&loaded).entries(), shelf.entries());
        // A hand-edited or corrupt store: junk, device paths, duplicates and the cap are filtered.
        let hostile = Store {
            shelf: [r"C:\ok.txt", "junk", r"\\.\C:", r"c:\OK.txt"]
                .into_iter()
                .map(String::from)
                .chain((0..30).map(|n| format!(r"C:\x{n}")))
                .collect(),
            ..Store::default()
        };
        let loaded = Shelf::from_store(&hostile);
        assert_eq!(loaded.entries().len(), MAX);
        assert_eq!(loaded.entries()[0].path, r"C:\ok.txt");
    }

    #[test]
    fn a_lower_cap_drops_the_oldest_and_a_mapped_drive_counts_as_network() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\a", r"C:\b", r"C:\c", r"C:\d"]);
        assert!(!shelf.set_cap(99), "clamped to the ceiling: nothing cut");
        assert!(shelf.set_cap(2));
        assert_eq!(paths(&shelf), [r"C:\a", r"C:\b"]);
        assert_eq!(shelf.add_all(&[r"C:\e"]), 1);
        assert_eq!(
            paths(&shelf),
            [r"C:\e", r"C:\a"],
            "new entries obey the cap"
        );
        assert!(shelf.set_cap(0), "0 clamps to 1");
        assert_eq!(shelf.entries().len(), 1);
    }

    #[test]
    fn a_drag_takes_the_pressed_file_or_with_all_every_file_on_every_page_but_missing_ones() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\a.txt", r"C:\b.txt", r"C:\c.txt"]);
        assert_eq!(shelf.drag_paths(r"C:\b.txt", false), [r"C:\b.txt"]);
        assert_eq!(
            shelf.drag_paths(r"C:\b.txt", true),
            [r"C:\a.txt", r"C:\b.txt", r"C:\c.txt"],
            "the third file is on page 2 and still goes"
        );
        assert!(shelf.set_missing(0, true));
        assert_eq!(shelf.drag_paths(r"C:\a.txt", false), Vec::<String>::new());
        assert_eq!(
            shelf.drag_paths(r"C:\a.txt", true),
            [r"C:\b.txt", r"C:\c.txt"]
        );
    }

    fn shot(id: u64) -> Rc<Shot> {
        Rc::new(Shot {
            id,
            dib: Vec::new(),
            thumb: crate::icons::IconPixels {
                width: 1,
                height: 1,
                pixels: vec![0; 4],
                mono: None,
            },
            time: "10-24".into(),
        })
    }

    #[test]
    fn take_all_carries_every_eligible_file_and_counts_what_stays() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\1", r"C:\2", r"C:\3", r"C:\4", r"C:\5", r"C:\6"]);
        assert!(shelf.add_shot(shot(1)));
        assert!(shelf.set_missing(6, true));
        assert_eq!(shelf.visible().len(), ROWS_SHOWN, "one is out of view");
        assert_eq!(shelf.drag_paths("", true).len(), 5);
        assert_eq!(shelf.travel_count(), 5);
        assert_eq!(shelf.left_out(), (1, 1));
        assert_eq!(
            shelf.entries()[0].name,
            "10:24",
            "the capsule adds \"until quit\""
        );
    }

    #[test]
    fn the_chip_needs_two_travelable_files() {
        let mut shelf = Shelf::default();
        shelf.add_all(&[r"C:\a"]);
        shelf.add_shot(shot(1));
        assert_eq!(shelf.travel_count(), 1, "one file and a shot: no chip");
        shelf.add_all(&[r"C:\b"]);
        assert_eq!(shelf.travel_count(), 2);
    }

    #[test]
    fn the_left_out_notice_names_what_stayed() {
        assert_eq!(left_out_notice((0, 0)), None);
        let say = |counts| left_out_notice(counts).unwrap();
        assert_eq!(say((1, 0)), "Screenshot stayed. Drag it alone.");
        assert_eq!(say((2, 0)), "2 screenshots stayed. Drag them alone.");
        assert_eq!(say((0, 1)), "Left out 1 missing file.");
        assert_eq!(say((0, 2)), "Left out 2 missing files.");
        assert_eq!(say((1, 3)), "Left out screenshots and missing files.");
    }
}
