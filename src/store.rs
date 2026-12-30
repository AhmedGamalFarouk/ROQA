//! Persistence store (M5 S2): one small versioned file, read once at startup and written only on change.
//!
//! Format is a hand-rolled `key=value` text file (no new crate): `version=N`, repeated `pin=`/`shelf=` lines,
//! the settings lines (`settings.rs`, version 2), and a closing `end` line that makes truncation detectable.
//! Unknown keys are skipped when reading and are dropped at the next save (only known fields are written); a
//! *newer version* is left alone and not saved over, so a downgrade never rewrites it.

use crate::settings::Settings;
use crate::weather::{Place, Report};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

pub mod kept;

const VERSION: u32 = 2;
/// Bigger files are never parsed (a newer build's head is still checked); saves refuse to exceed it.
pub const MAX_BYTES: u64 = 64 * 1024;
/// A burst of changes becomes one write this long after the last change (UNVERIFIED value; tune in S9).
pub const COALESCE: Duration = Duration::from_millis(1500);
/// A never-ending burst still writes this long after its first unwritten change (UNVERIFIED value).
const MAX_WAIT: Duration = Duration::from_secs(10);
/// A failed write is retried this long after it, so a full or locked disk costs one wake per 30 s at most.
pub const RETRY: Duration = Duration::from_secs(30);

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Store {
    /// Pinned apps (AUMID or executable path), in display order.
    pub pins: Vec<String>,
    pub folders: Vec<String>,
    /// The routines (`Routine::to_line`); each has its `routine:<id>` among the pins.
    pub routines: Vec<String>,
    /// Apps hidden from the dock (same keys as pins).
    pub hidden: Vec<String>,
    /// File-shelf references, in display order.
    pub shelf: Vec<String>,
    /// Running countdown timers: the absolute wall-clock expiry (Unix seconds) and the full length in seconds (0 from
    /// a file without `timertotal=`, which an older ROQA ignores), soonest first.
    pub timers: Vec<(u64, u64)>,
    /// A Pomodoro in progress: its phase, focus sessions done, the running phase's expiry (one of `timers`, 0 while
    /// paused) and a paused phase's seconds left (0 while running).
    pub pomo: Option<(u8, u16, u64, u64)>,
    /// A paused plain timer: seconds left and its full length.
    pub held: Option<(u64, u64)>,
    /// Reminders waiting (`remind.rs`): the Unix-second expiry and the label, soonest first.
    pub reminders: Vec<(u64, String)>,
    /// User settings; version 1 files had none, so they load as the defaults.
    pub settings: Settings,
    /// Local provenance marker, excluded from transferable settings.
    pub guide_seen: bool,
    /// "Open ROQA with Windows?" was asked, or needs no asking any more (`host/offers.rs`).
    pub startup_asked: bool,
    /// The person knows the wheel changes tabs: they did it, or ROQA said so.
    pub wheel_known: bool,
    /// The weather place and the last report (features W1): shown at once on the next start.
    pub place: Option<Place>,
    pub report: Option<Report>,
    /// Water progress: the local day (`prayer_tab::day_number`) and the glasses drunk on it.
    pub water: (i64, u8),
    /// The fasted days of one Hijri year (Ramadan mode's tick): a day and a flag, never any text.
    pub fasts: crate::prayer_tab::Ticks,
    /// The Hijri year whose first-day Ramadan nudge was shown (0: none yet).
    pub nudged: u32,
    /// The Dhikr counter's phrase and count: numbers only.
    pub dhikr: crate::dhikr::Count,
    /// Prayer tracking's record (`tracking.rs`), saved in its own file beside the store (`history_path`), before it.
    pub history: crate::tracking::History,
    /// That file could not be read (locked, or from a newer ROQA): this run never writes over it.
    pub history_hold: bool,
    /// That file was damaged and is kept under another name (or left where it is when none was free).
    pub history_damaged: bool,
    /// Local greeting day and capped familiarity. No pointer history.
    pub companion: crate::eyes::Memory,
    /// The monitor the mascot was left on and its place along the dock.
    pub home: Option<crate::companion::Spot>,
    /// Today's morning and evening adhkar counts: numbers only.
    pub adhkar: crate::dhikr::Progress,
    /// The adhkar reader's expanded-list counts, panels and the recordings the user chose.
    pub reader: crate::dhikr::Reader,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Load {
    Missing,
    Loaded,
    /// Corrupt, truncated or oversized: defaults used, the file renamed to `*.bad` (never over an earlier one).
    Quarantined,
    /// Present but unreadable (e.g. locked), from a newer version or not quarantinable: defaults used, the file left alone.
    Unreadable,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Flush {
    Idle,
    /// Not due yet; the host deadline is this instant.
    Wait(Instant),
    Now,
}

/// `%LOCALAPPDATA%\ROQA\store.roqa`.
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("ROQA").join("store.roqa"))
}

/// Pure: write once the last change is `COALESCE` old. At quit the host writes iff dirty, ignoring the delay.
fn flush_decision(dirty: bool, last_change: Instant, now: Instant) -> Flush {
    if !dirty {
        return Flush::Idle;
    }
    let due = last_change + COALESCE;
    if now >= due {
        Flush::Now
    } else {
        Flush::Wait(due)
    }
}

/// As `flush_decision`, but a burst cannot postpone the write past `MAX_WAIT` after its first change.
fn flush_decision_capped(first_change: Instant, last_change: Instant, now: Instant) -> Flush {
    match flush_decision(true, last_change, now) {
        Flush::Wait(_) if now >= first_change + MAX_WAIT => Flush::Now,
        Flush::Wait(due) => Flush::Wait(due.min(first_change + MAX_WAIT)),
        other => other,
    }
}

/// Unwritten changes: when the first and the latest happened (clean is `None`, which has no deadline), whether one
/// came since `take_changed` last asked, the revision of the latest change, and the revision a background write is
/// saving now. A run of failed writes is told once (`unsaid`), and `failing` lasts until a write lands.
#[derive(Debug, Default)]
pub struct Pending {
    span: Option<(Instant, Instant)>,
    changed: bool,
    rev: u64,
    flying: Option<u64>,
    failing: bool,
    told: bool,
}

impl Pending {
    pub fn mark(&mut self, now: Instant) {
        self.changed = true;
        self.rev += 1;
        self.span = Some((self.span.map_or(now, |(first, _)| first), now));
    }
    /// Idle while a write is out: its completion wakes the host, which then decides again.
    pub fn decision(&self, now: Instant) -> Flush {
        if self.flying.is_some() {
            return Flush::Idle;
        }
        self.span.map_or(Flush::Idle, |(first, last)| {
            flush_decision_capped(first, last, now)
        })
    }
    /// Write now? Quit writes anything unwritten at once; otherwise only a due flush does.
    pub fn should_write(&self, now: Instant, quit: bool) -> bool {
        (quit && self.span.is_some()) || self.decision(now) == Flush::Now
    }
    /// Everything is on disk (a quit write, or no place to save).
    pub fn written(&mut self) {
        self.span = None;
        self.flying = None;
        (self.failing, self.told) = (false, false);
    }
    pub fn failing(&self) -> bool {
        self.failing
    }
    /// This run of failures has not been told yet.
    pub fn unsaid(&self) -> bool {
        self.failing && !self.told
    }
    /// The notice shows or waits its turn.
    pub fn said(&mut self) {
        self.told = true;
    }
    pub fn dirty(&self) -> bool {
        self.span.is_some()
    }
    /// The revision the next write saves.
    pub fn rev(&self) -> u64 {
        self.rev
    }
    /// A background write of the current revision started.
    pub fn fly(&mut self) {
        self.flying = Some(self.rev);
    }
    /// A background write of `rev` finished. Only the revision that landed is clean: a change made while it ran
    /// stays pending, and a failed write is retried later.
    pub fn landed(&mut self, rev: u64, ok: bool, now: Instant) {
        self.flying = None;
        if !ok {
            return self.retry(now);
        }
        (self.failing, self.told) = (false, false);
        if rev == self.rev {
            self.span = None;
        } else if let Some((_, last)) = self.span {
            self.span = Some((last, last));
        }
    }
    pub fn flying(&self) -> bool {
        self.flying.is_some()
    }
    /// True once per change: the host rebuilds the sign-out copy (`keep_unsaved`) only then, not on every pass of a burst.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }
    /// A failed write stays pending and is next due `RETRY` after `now`.
    pub fn retry(&mut self, now: Instant) {
        let at = now + RETRY - COALESCE;
        self.span = Some((at, at));
        self.failing = true;
    }
}

/// Reads the file once and closes it. Never fails: any problem yields defaults. The prayer record is its own file, so
/// it is read whenever this run may save (the store loaded, missing or set aside): defaults never overwrite it.
pub fn load(path: &Path) -> (Store, Load) {
    let (mut store, load, clips) = load_store(path);
    if load != Load::Unreadable {
        load_history(path, &mut store);
    }
    // The Copied list is memory only now: copies an older build saved leave the file at once (record read first).
    if clips {
        let _ = store.save(path);
    }
    (store, load)
}

/// The store alone, and whether it still holds an older build's Copied list.
fn load_store(path: &Path) -> (Store, Load, bool) {
    use std::io::Read;
    // At most `MAX_BYTES` + 1 are read: a bigger file is never held, but its head still names its version.
    let mut bytes = Vec::new();
    match std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
    {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return (Store::default(), Load::Missing, false);
        }
        Err(_) => return (Store::default(), Load::Unreadable, false),
    }
    let oversized = bytes.len() as u64 > MAX_BYTES;
    // Oversized text is only for the version check; it is never parsed.
    let text = if oversized {
        String::from_utf8_lossy(&bytes[..64.min(bytes.len())]).into_owned()
    } else {
        String::from_utf8(bytes).unwrap_or_default()
    };
    match (!oversized).then(|| parse(&text)).flatten() {
        Some(store) => {
            let clips = text.lines().any(|line| line.starts_with("clip="));
            (store, Load::Loaded, clips)
        }
        // A store from a newer build, of any size, is left alone, so going back to that build finds it whole.
        None if version(&text).is_some_and(|v| v > VERSION) => {
            (Store::default(), Load::Unreadable, false)
        }
        None => {
            // Keep the first bad copy for the user and set this one aside under the next free name (`.bad`,
            // `.1.bad`, ...), never replacing an earlier copy; when no name is free the file is left alone, as if
            // unreadable.
            let free = (0..9)
                .map(|n| match n {
                    0 => path.with_extension("roqa.bad"),
                    n => path.with_extension(format!("roqa.{n}.bad")),
                })
                .find(|bad| !bad.exists());
            #[expect(
                clippy::disallowed_methods,
                reason = "quarantine of a bad store file, never new data"
            )]
            let kept = free.is_some_and(|bad| std::fs::rename(path, bad).is_ok());
            let load = if kept {
                Load::Quarantined
            } else {
                Load::Unreadable
            };
            (Store::default(), load, false)
        }
    }
}

/// The store to start with and where to save it. A file that exists but cannot be read (locked for a moment by a
/// scanner or a backup) gives defaults and no save path, so this run never writes them over the real file.
#[cfg(test)]
pub fn open(path: Option<PathBuf>) -> (Store, Option<PathBuf>) {
    let (store, path, _) = open_with_provenance(path);
    (store, path)
}

/// What to say once at start when a file was damaged, set aside and started fresh, or the prayer record is held.
pub fn damaged(load: &Load, store: &Store) -> Option<&'static str> {
    if store.history_hold {
        return Some("Couldn't read prayer history.\nNew marks won't be saved.");
    }
    match (*load == Load::Quarantined, store.history_damaged) {
        (true, false) => Some("Settings were damaged. Started fresh.\nThe old file was kept."),
        (false, true) => Some("Prayer history was damaged.\nThe old file was kept."),
        (true, true) => Some("Settings and prayer history were damaged.\nThe old files were kept."),
        (false, false) => None,
    }
}

/// `open`, with how the store file was found (`Unreadable` with no place for one).
pub fn open_with_provenance(path: Option<PathBuf>) -> (Store, Option<PathBuf>, Load) {
    let Some(path) = path else {
        return (Store::default(), None, Load::Unreadable);
    };
    let (store, load) = load(&path);
    if load == Load::Unreadable {
        eprintln!("Store: could not be read; changes are not saved in this run.");
        return (store, None, load);
    }
    (store, Some(path), load)
}

fn version(text: &str) -> Option<u32> {
    text.lines()
        .next()?
        .strip_prefix("version=")?
        .trim()
        .parse()
        .ok()
}

/// What a saved file's settings start from. A file that does not mention the taskbar is from when ROQA hid it without
/// asking, so it stays hidden there; only a new install (`Settings::default`) keeps it until asked.
fn unsaid() -> Settings {
    Settings {
        hide_taskbar: true,
        ..Settings::default()
    }
}

fn parse(text: &str) -> Option<Store> {
    let version = version(text)?;
    if version == 0 || version > VERSION {
        return None;
    }
    let mut lines = text.lines();
    lines.next();
    let mut store = Store {
        settings: unsaid(),
        ..Store::default()
    };
    let mut ended = false;
    for line in lines {
        if line == "end" {
            ended = true;
            break;
        }
        match line.split_once('=') {
            Some(("guideseen", value)) => store.guide_seen = value == "1",
            Some(("startupasked", value)) => store.startup_asked = value == "1",
            Some(("wheelknown", value)) => store.wheel_known = value == "1",
            Some(("pin", value)) if !value.is_empty() => store.pins.push(value.into()),
            Some(("folder", value)) if !value.is_empty() => store.folders.push(value.into()),
            Some(("routine", value)) if !value.is_empty() => store.routines.push(value.into()),
            Some(("hide", value)) if !value.is_empty() => store.hidden.push(value.into()),
            Some(("shelf", value)) if !value.is_empty() => store.shelf.push(value.into()),
            Some(("timer", value)) => store.timers.extend(value.parse().map(|expiry| (expiry, 0))),
            Some(("timertotal", value)) => {
                let pair = value.split_once(',');
                let (expiry, total) = pair
                    .and_then(|(e, t)| Some((e.parse::<u64>().ok()?, t.parse().ok()?)))
                    .unwrap_or_default();
                if let Some(timer) = store.timers.iter_mut().find(|t| t.0 == expiry) {
                    timer.1 = total;
                }
            }
            Some(("pomo", value)) => {
                let n: Option<Vec<u64>> = value.split(',').map(|n| n.parse().ok()).collect();
                if let Some([phase, done, expiry, left]) = n.as_deref() {
                    let (phase, done, expiry, left) = (*phase, *done, *expiry, *left);
                    store.pomo = Some((phase as u8, done as u16, expiry, left));
                }
            }
            Some(("held", value)) => {
                store.held = value
                    .split_once(',')
                    .and_then(|(left, total)| Some((left.parse().ok()?, total.parse().ok()?)));
            }
            Some(("remind", value)) => {
                if let Some((expiry, label)) = value.split_once(',')
                    && let Ok(expiry) = expiry.parse()
                {
                    store
                        .reminders
                        .push((expiry, crate::clipboard::decode(label)));
                }
            }
            Some(("wdrank", value)) => {
                if let Some((day, n)) = value.split_once(',')
                    && let (Ok(day), Ok(n)) = (day.parse(), n.parse())
                {
                    store.water = (day, n);
                }
            }
            Some(("fast", value)) => {
                if let Some((year, mask)) = value.split_once(':')
                    && let (Ok(year), Ok(mask)) = (year.parse::<u32>(), mask.parse::<u32>())
                {
                    store.fasts = crate::prayer_tab::Ticks {
                        year,
                        mask: mask & ((1 << 30) - 1),
                    };
                }
            }
            Some(("fastnudge", value)) => store.nudged = value.parse().unwrap_or(0),
            Some(("dhikr", value)) => store.dhikr = crate::dhikr::Count::from_line(value),
            Some(("companion", value)) => store.companion = crate::eyes::Memory::parse(value),
            Some(("home", value)) => store.home = crate::companion::Spot::parse(value),
            Some(("adhkar", value)) => {
                let active = crate::dhikr::Progress::from_line(value);
                store.adhkar.day = active.day;
                store.adhkar.counts = active.counts;
            }
            Some(("adhkarprev", value)) => {
                let prev = crate::dhikr::Progress::from_line(value);
                store.adhkar.previous = (prev.day > 0).then_some((prev.day, prev.counts));
            }
            Some(("adhkarlog", value)) => store.adhkar.log = crate::dhikr::Log::from_line(value),
            Some(("adhkarmore", value)) => store.reader.more = crate::dhikr::More::from_line(value),
            Some(("adhkarshow", value)) => {
                store.reader.show = crate::dhikr::Reader::show_from(value)
            }
            Some(("adhkaraudio", value)) => store.reader.add_audio_line(value),
            // The seven days of ticks older builds kept here: the record starts from them when it has no file yet.
            Some(("pdays", value)) => store.history = crate::tracking::History::from_legacy(value),
            Some(("wxplace", value)) => store.place = Place::from_line(value),
            // Written right after `wxplace`.
            Some(("wxarea", value)) => {
                store.place = store.place.take().map(|place| place.with_area_line(value));
            }
            Some(("wxdata", value)) => store.report = Report::from_line(value),
            Some((key, value)) if store.settings.set(key, value) => {}
            _ => {} // Unknown keys and junk lines are ignored.
        }
    }
    if !ended {
        return None;
    }
    if crate::settings::had_level_button(text) {
        store.settings.set("dbquick", "1");
    }
    migrate(version, &mut store);
    Some(store)
}

/// Brings an older file's contents to the current schema; a bump adds an `if from < N { ... }` step.
fn migrate(from: u32, store: &mut Store) {
    if from < 2 {
        // v1 had no settings section: whatever a stray line said, a v1 file means the defaults.
        store.settings = unsaid();
    }
    store.settings = std::mem::take(&mut store.settings).clamped();
}

impl Store {
    fn serialize(&self) -> String {
        let mut out = format!("version={VERSION}\n");
        for (key, list) in [
            ("pin", &self.pins),
            ("folder", &self.folders),
            ("routine", &self.routines),
            ("hide", &self.hidden),
            ("shelf", &self.shelf),
        ] {
            // Newlines cannot be represented in this line format (and cannot occur in Windows paths or AUMIDs).
            for value in list
                .iter()
                .filter(|v| !v.is_empty() && !v.contains(['\n', '\r']))
            {
                out.push_str(key);
                out.push('=');
                out.push_str(value);
                out.push('\n');
            }
        }
        for (expiry, _) in &self.timers {
            out.push_str(&format!("timer={expiry}\n"));
        }
        // Its own line, after the `timer=` it names: an older ROQA skips it and reads the expiry as before.
        for (expiry, total) in self.timers.iter().filter(|t| t.1 > 0) {
            out.push_str(&format!("timertotal={expiry},{total}\n"));
        }
        if let Some((phase, done, expiry, left)) = self.pomo {
            out.push_str(&format!("pomo={phase},{done},{expiry},{left}\n"));
        }
        if let Some((left, total)) = self.held {
            out.push_str(&format!("held={left},{total}\n"));
        }
        for (expiry, label) in &self.reminders {
            out.push_str(&format!(
                "remind={expiry},{}\n",
                crate::clipboard::encode(label)
            ));
        }
        if self.water.1 > 0 {
            out.push_str(&format!("wdrank={},{}\n", self.water.0, self.water.1));
        }
        if self.fasts.mask != 0 {
            out.push_str(&format!("fast={}:{}\n", self.fasts.year, self.fasts.mask));
        }
        if self.nudged != 0 {
            out.push_str(&format!("fastnudge={}\n", self.nudged));
        }
        if let Some(line) = self.dhikr.line() {
            out.push_str(&format!("dhikr={line}\n"));
        }
        if self.companion != Default::default() {
            out.push_str(&format!(
                "companion={},{}\n",
                self.companion.day, self.companion.bond
            ));
        }
        if let Some(home) = &self.home {
            let line = format!("home={},{},{}\n", home.along, home.hang, home.monitor);
            out.push_str(&line);
        }
        if let Some(line) = self.adhkar.line() {
            out.push_str(&format!("adhkar={line}\n"));
        }
        if let Some(line) = self.adhkar.previous_line() {
            out.push_str(&format!("adhkarprev={line}\n"));
        }
        if let Some(line) = self.adhkar.log.line() {
            out.push_str(&format!("adhkarlog={line}\n"));
        }
        if let Some(line) = self.reader.more.line() {
            out.push_str(&format!("adhkarmore={line}\n"));
        }
        if self.reader.show != 0 {
            out.push_str(&format!("adhkarshow={}\n", self.reader.show));
        }
        for line in self.reader.audio_lines() {
            out.push_str(&format!("adhkaraudio={line}\n"));
        }
        // A report goes with its place only: a stray one would be shown under the wrong name.
        if let Some(place) = &self.place {
            out.push_str(&format!("wxplace={}\n", place.to_line()));
            if let Some(line) = place.area_line() {
                out.push_str(&format!("wxarea={line}\n"));
            }
            if let Some(report) = &self.report {
                out.push_str(&format!("wxdata={}\n", report.to_line()));
            }
        }
        for (key, said) in [
            ("guideseen", self.guide_seen),
            ("startupasked", self.startup_asked),
            ("wheelknown", self.wheel_known),
        ] {
            out.push_str(&format!("{key}={}\n", u8::from(said)));
        }
        self.settings.write_lines(&mut out);
        out.push_str("end\n");
        out
    }

    /// Atomic temp-and-rename write, same pattern as the opt-in diagnostics. A stale temp file from a crashed
    /// process (a different pid) is ignored by `load` and left in place: at most one tiny file per crash.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_pair(path, &self.serialize(), self.history_text().as_deref())
    }
    /// The prayer record's file text, none while that file must be left alone.
    fn history_text(&self) -> Option<String> {
        (!self.history_hold).then(|| self.history.text())
    }
}

/// The prayer record's file beside the store at `store`: its own file, so a long record never crowds the store's cap,
/// and an older ROQA (which knows only the store) never rewrites or drops it.
pub fn history_path(store: &Path) -> PathBuf {
    store.with_file_name("prayers.roqa")
}
/// Decades of daily records fit well inside this; a bigger file is not read (`load_history`) or written.
pub const HISTORY_MAX: u64 = 1024 * 1024;
/// The prayer text last read from or written to its file: an unchanged record is not written again.
static HISTORY_ON_DISK: std::sync::Mutex<Option<(PathBuf, String)>> = std::sync::Mutex::new(None);

/// Reads the record beside the store at `path` into `store`. No file keeps what the store had (the older ticks, or
/// nothing). A file that cannot be read, or from a newer ROQA, is held: never written this run. A damaged one is set
/// aside as `prayers.roqa.bad` (never over an earlier copy), and held when it cannot be.
fn load_history(path: &Path, store: &mut Store) {
    use std::io::Read;
    let file = history_path(path);
    let mut bytes = Vec::new();
    match std::fs::File::open(&file).and_then(|f| f.take(HISTORY_MAX + 1).read_to_end(&mut bytes)) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(_) => {
            hold_history(store, "could not be read");
            return;
        }
    }
    let text = (bytes.len() as u64 <= HISTORY_MAX)
        .then(|| String::from_utf8(bytes).ok())
        .flatten();
    if let Some(history) = text.as_deref().and_then(crate::tracking::History::parse) {
        store.history = history;
        if let (Ok(mut disk), Some(text)) = (HISTORY_ON_DISK.lock(), text) {
            *disk = Some((file, text));
        }
        return;
    }
    let newer = text
        .as_deref()
        .and_then(|t| {
            t.lines()
                .next()?
                .strip_prefix("roqa-prayers=")?
                .parse::<u32>()
                .ok()
        })
        .is_some_and(|v| v > 1);
    let free = (0..9)
        .map(|n| match n {
            0 => file.with_extension("roqa.bad"),
            n => file.with_extension(format!("roqa.{n}.bad")),
        })
        .find(|bad| !bad.exists());
    store.history_damaged = !newer;
    #[expect(
        clippy::disallowed_methods,
        reason = "quarantine of a bad prayer record, never new data"
    )]
    let kept = !newer && free.is_some_and(|bad| std::fs::rename(&file, bad).is_ok());
    if !kept {
        hold_history(
            store,
            if newer {
                "is from a newer ROQA"
            } else {
                "could not be set aside"
            },
        );
    }
}

fn hold_history(store: &mut Store, why: &str) {
    eprintln!("Prayer record: {why}; changes are not saved in this run.");
    store.history = crate::tracking::History::default();
    store.history_hold = true;
}

/// Writes the prayer record beside the store at `store` unless the file already holds `text`. An empty record makes
/// no file where none is.
fn write_history(store: &Path, text: &str) -> io::Result<()> {
    let file = history_path(store);
    let mut disk = HISTORY_ON_DISK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let empty = text == crate::tracking::History::default().text();
    if disk.as_ref().is_some_and(|(p, t)| *p == file && t == text) || (empty && !file.exists()) {
        return Ok(());
    }
    write_capped(&file, text, HISTORY_MAX)?;
    *disk = Some((file, text.to_owned()));
    Ok(())
}

/// The prayer record, then the store. A store over its cap fails before the record is touched, so a refused save
/// changes nothing on disk.
fn write_pair(path: &Path, text: &str, history: Option<&str>) -> io::Result<()> {
    if let Some(history) = history.filter(|_| text.len() as u64 <= MAX_BYTES) {
        write_history(path, history)?;
    }
    write_text(path, text)
}

/// Keeps a copy of the prayer record beside the store at `path` before it is cleared or replaced (`kept::keep`).
pub fn keep_copy(path: &Path, history: &crate::tracking::History, stamp: &str) -> io::Result<bool> {
    let writes = NEWEST.lock().unwrap_or_else(PoisonError::into_inner);
    if *writes == SHUT {
        return Err(io::ErrorKind::NotFound.into());
    }
    let folder = path.parent().ok_or(io::ErrorKind::NotFound)?;
    kept::keep(folder, history, stamp)
}

/// The licences of the work ROQA is built from (`scripts/third-party-notices.ps1`).
const NOTICES: &str = include_str!("../assets/THIRD-PARTY-NOTICES.txt");

/// Writes the notices beside the store at `path`, for the person to read in their own editor.
pub fn write_notices(path: &Path) -> io::Result<PathBuf> {
    write_beside(path, "Licences.txt", NOTICES.as_bytes())
}

/// The takbeer for a copy of ROQA with no `assets` folder: Windows plays an mp3 from a file only.
const TAKBEER: &[u8] = include_bytes!("../assets/takbeer1.mp3");

/// The takbeer's file beside the store at `path`, written when it is not there whole.
pub fn write_takbeer(path: &Path) -> io::Result<PathBuf> {
    let file = path.with_file_name("takbeer1.mp3");
    if std::fs::metadata(&file).is_ok_and(|found| found.len() == TAKBEER.len() as u64) {
        return Ok(file);
    }
    write_beside(path, "takbeer1.mp3", TAKBEER)
}

/// Writes a file the exe carries beside the store at `path`, never into a folder the person removed.
fn write_beside(path: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let writes = NEWEST.lock().unwrap_or_else(PoisonError::into_inner);
    if *writes == SHUT {
        return Err(io::ErrorKind::NotFound.into());
    }
    let file = path.with_file_name(name);
    write_capped(&file, bytes, bytes.len() as u64)?;
    Ok(file)
}

/// The atomic writer for store saves and explicitly selected backups; flush before rename so a power cut cannot leave an
/// empty store in place of the old one.
pub(crate) fn write_text(path: &Path, text: &str) -> io::Result<()> {
    write_capped(path, text, MAX_BYTES)
}

/// `write_text` with its own size cap (the prayer record's is larger), and for bytes of any kind.
pub(crate) fn write_capped(path: &Path, text: impl AsRef<[u8]>, cap: u64) -> io::Result<()> {
    use std::io::Write;
    let text = text.as_ref();
    if text.len() as u64 > cap {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "store exceeds its size cap",
        ));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Store and backup writes can overlap, including destinations with the same stem.
    static WRITE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = WRITE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporary = path.with_extension(format!("roqa-{}-{serial}.tmp", std::process::id()));
    #[expect(clippy::disallowed_methods, reason = "this is the store's atomic save")]
    let mut file = std::fs::File::create_new(&temporary)?;
    let written = file.write_all(text).and_then(|()| file.sync_all());
    drop(file);
    #[expect(clippy::disallowed_methods, reason = "this is the store's atomic save")]
    written
        .and_then(|()| std::fs::rename(&temporary, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
}

/// The unwritten store as text and its revision: what a debounced write saves (on a worker, so the host never waits
/// on the disk) and what a sign-out writes before the debounce, since the window procedure cannot reach the host's
/// store. The host keeps it current while changes wait.
static UNSAVED: std::sync::Mutex<Option<Unsaved>> = std::sync::Mutex::new(None);
/// The store's path, its text, its revision and the prayer record's text (none while that file is held).
type Unsaved = (PathBuf, String, u64, Option<String>);
/// The newest revision on disk. Every write holds this lock, so writes never overlap and an older snapshot that
/// arrives late never replaces a newer one.
static NEWEST: std::sync::Mutex<u64> = std::sync::Mutex::new(0);
/// The finished background write: its revision and whether it worked. Read once by `take_done`.
static DONE: std::sync::Mutex<Option<(u64, bool)>> = std::sync::Mutex::new(None);
/// Posted to the host when a background write finished; it only wakes the loop, `take_done` carries the answer.
const SAVED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 66;

/// Keeps `store` for the next write while `dirty`, and forgets it once written.
pub fn keep_unsaved(path: &Path, store: &Store, dirty: bool, rev: u64) {
    if let Ok(mut unsaved) = UNSAVED.lock() {
        *unsaved = dirty.then(|| {
            (
                path.to_owned(),
                store.serialize(),
                rev,
                store.history_text(),
            )
        });
    }
}

/// Writes `text` unless a revision at least as new already landed; `newest` is held for the whole write. The prayer
/// record goes first: a store that no longer carries older ticks never lands before the record that took them.
fn write_rev(
    newest: &std::sync::Mutex<u64>,
    path: &Path,
    text: &str,
    rev: u64,
    history: Option<&str>,
) -> io::Result<()> {
    let mut newest = newest.lock().unwrap_or_else(PoisonError::into_inner);
    if rev <= *newest {
        return Ok(());
    }
    write_pair(path, text, history)?;
    *newest = rev;
    crate::diagnostics::note_store_write();
    Ok(())
}

/// Writes what `keep_unsaved` holds, at once and durably, on this thread: a sign-out (`WM_ENDSESSION`) or quit.
/// It waits for a background write still out, then skips what that already saved. A failed write keeps the copy
/// (unless a newer one arrived meanwhile), so nothing is lost while ROQA still runs.
pub fn save_unsaved() -> io::Result<()> {
    let held = UNSAVED.lock().ok().and_then(|mut unsaved| unsaved.take());
    let Some((path, text, rev, history)) = held else {
        return Ok(());
    };
    write_rev(&NEWEST, &path, &text, rev, history.as_deref()).inspect_err(|error| {
        eprintln!("Store: write failed: {error}");
        if let Ok(mut unsaved) = UNSAVED.lock() {
            unsaved.get_or_insert((path, text, rev, history));
        }
    })
}

/// `NEWEST` once ROQA's folder was removed: no revision is newer, so nothing writes the folder back.
const SHUT: u64 = u64::MAX;

/// Removes ROQA's folder `dir`: true once it is gone, and from then on nothing writes it back (a held copy, a save
/// that waits on this lock, a later change). When only part of it went, what is known to be on disk is forgotten, so
/// the next save writes the prayer record again, and the held copy stays for a sign-out before that.
pub fn delete_folder(dir: &Path) -> bool {
    let mut newest = NEWEST.lock().unwrap_or_else(PoisonError::into_inner);
    let gone = std::fs::remove_dir_all(dir).is_ok() || matches!(dir.try_exists(), Ok(false));
    if gone {
        *newest = SHUT;
        *UNSAVED.lock().unwrap_or_else(PoisonError::into_inner) = None;
    } else {
        *HISTORY_ON_DISK
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }
    gone
}

/// Why a save failed, in plain words.
pub fn reason(error: &io::Error) -> &'static str {
    match error.raw_os_error() {
        Some(39 | 112) => "The disk is full.",
        Some(5) => "Windows refused access to the file.",
        Some(32 | 33) => "Another app is using the file.",
        Some(19) => "The disk is read-only.",
        _ if error.kind() == io::ErrorKind::InvalidInput => "There is too much to save.",
        _ => "Windows couldn't write the file.",
    }
}

/// Saves until it works, or until `ask` (told why it failed) gives up.
pub fn save_or_ask(
    mut save: impl FnMut() -> io::Result<()>,
    mut ask: impl FnMut(&io::Error) -> bool,
) {
    while let Err(error) = save() {
        if !ask(&error) {
            return;
        }
    }
}

/// Starts the debounced write of what `keep_unsaved` holds on one short-lived worker; false when nothing is held
/// or no worker could start. The held copy stays until the host sees the write land.
pub fn save_in_background() -> bool {
    let Some((path, text, rev, history)) = UNSAVED.lock().ok().and_then(|unsaved| unsaved.clone())
    else {
        return false;
    };
    // SAFETY: a scalar thread id query.
    let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    std::thread::Builder::new()
        .name("roqa-store".into())
        .spawn(move || {
            let result = write_rev(&NEWEST, &path, &text, rev, history.as_deref());
            if let Err(error) = &result {
                eprintln!("Store: write failed: {error}");
            }
            *DONE.lock().unwrap_or_else(PoisonError::into_inner) = Some((rev, result.is_ok()));
            // A failed post is picked up on the host's next pass.
            let _ = crate::native_window::post_wake(host, SAVED);
        })
        .is_ok()
}

/// The finished background write's revision and success, once.
pub fn take_done() -> Option<(u64, bool)> {
    DONE.lock().unwrap_or_else(PoisonError::into_inner).take()
}

#[cfg(test)]
pub(crate) use tests::Writes;

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "a test writes a temp file, never the store"
)]
mod tests {
    use super::*;
    use crate::weather::Hour;

    /// A fresh directory under the system temp dir, removed on drop. Never touches `%LOCALAPPDATA%`.
    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("roqa-store-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
        fn file(&self) -> PathBuf {
            self.0.join("store.roqa")
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The held copy and the write lock are the process's: one test at a time, and each leaves them as at the start.
    pub(crate) struct Writes(
        #[expect(dead_code, reason = "held")] std::sync::MutexGuard<'static, ()>,
    );
    impl Writes {
        pub(crate) fn alone() -> Self {
            static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
            Self(ONE.lock().unwrap_or_else(PoisonError::into_inner))
        }
    }
    impl Drop for Writes {
        fn drop(&mut self) {
            *UNSAVED.lock().unwrap_or_else(PoisonError::into_inner) = None;
            *NEWEST.lock().unwrap_or_else(PoisonError::into_inner) = 0;
        }
    }

    fn sample() -> Store {
        Store {
            guide_seen: true,
            startup_asked: true,
            wheel_known: true,
            folders: vec!["Together\tapp:One\tapp:Two".into()],
            routines: vec!["1\tNight\tvolume:20".into()],
            pins: vec![
                "Microsoft.Edge_8wekyb3d8bbwe!App".into(),
                r"C:\Apps\a=b.exe".into(),
            ],
            hidden: vec!["app:Hidden.One".into(), r"exe:c:\apps\h.exe".into()],
            shelf: vec![r"C:\Users\me\doc.txt".into()],
            timers: vec![(1_800_000_000, 600), (1_800_000_060, 0)],
            pomo: Some((1, 2, 1_800_000_060, 0)),
            held: Some((754, 1500)),
            reminders: vec![(1_800_000_300, "call mum, 17:30".into())],
            settings: Settings {
                dock: false,
                off_monitors: vec![r"\\.\DISPLAY2".into()],
                timer_sound: false,
                shelf_cap: 6,
                // A tab switched off and the mascot off survive a restart.
                tabs: [true, true, true, false, true, true, true, false],
                eyes: false,
                water: true,
                water_cfg: [6, 300, 8, 20, 45],
                pomo_cfg: [50, 10, 30, 3],
                ramadan: 1,
                imsak: 15,
                suhoor: 45,
                iftar_sound: r"D:\a\iftar.mp3".into(),
                fast_tick: false,
                prayer_track: true,
                ..Settings::default()
            },
            place: Some(Place {
                lat: 300_444,
                lon: -12_005,
                detected: false,
                name: "Cairo, Egypt".into(),
                area: "Egypt".into(),
                zone: "Africa/Cairo".into(),
                foreign: true,
            }),
            report: Some(Report {
                at: 1_800_000_000,
                tenths: 243,
                code: 2,
                hi: 291,
                lo: 180,
                hours: vec![Hour {
                    hour: 15,
                    tenths: 251,
                    code: 1,
                    at: 0,
                }],
                days: vec![],
                night: false,
            }),
            water: (20_400, 3),
            fasts: crate::prayer_tab::Ticks {
                year: 1448,
                mask: 0b1010_0001,
            },
            nudged: 1448,
            dhikr: crate::dhikr::Count { phrase: 2, n: 17 },
            history: {
                let mut history = crate::tracking::History::default();
                history.start(20_790);
                history.set(20_797, 0, crate::tracking::State::OnTime);
                history.set(20_796, 4, crate::tracking::State::Late);
                history
            },
            history_hold: false,
            history_damaged: false,
            companion: Default::default(),
            home: None,
            adhkar: crate::dhikr::Progress {
                day: 20_800,
                previous: None,
                counts: [
                    [1, 3, 0, 0, 0, 0, 0, 0, 0, 40, 0, 0, 0],
                    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2],
                ],
                log: {
                    let mut log = crate::dhikr::Log::default();
                    log.mark(20_799, crate::dhikr::DONE_AM | crate::dhikr::TOLD_PM);
                    log.mark(20_800, crate::dhikr::TOLD_AM);
                    log
                },
            },
            reader: crate::dhikr::Reader {
                more: crate::dhikr::More {
                    day: 20_800,
                    counts: [
                        [0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0],
                        [1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    ],
                },
                show: crate::dhikr::SHOW_EN | crate::dhikr::SHOW_SOURCE,
                audio: vec![(2, r"D:\Recitations\kursi, one=two.mp3".into())],
            },
        }
    }

    #[test]
    fn first_steps_require_a_real_missing_store_at_an_available_path() {
        assert!(default_path().unwrap().ends_with(r"ROQA\store.roqa"));
        assert_eq!(open_with_provenance(None).2, Load::Unreadable);
        let dir = Dir::new("guide-provenance");
        assert_eq!(open_with_provenance(Some(dir.file())).2, Load::Missing);
        std::fs::write(dir.file(), "version=2\nend\n").unwrap();
        assert_eq!(
            open_with_provenance(Some(dir.file())).2,
            Load::Loaded,
            "upgrade without a marker"
        );
        std::fs::write(dir.file(), "bad").unwrap();
        assert_eq!(
            open_with_provenance(Some(dir.file())).2,
            Load::Quarantined,
            "quarantine is recovery"
        );
        std::fs::write(dir.file(), "version=999\nend\n").unwrap();
        let (_, path, load) = open_with_provenance(Some(dir.file()));
        assert!(load == Load::Unreadable && path.is_none());
        assert_eq!(
            std::fs::read_to_string(dir.file()).unwrap(),
            "version=999\nend\n"
        );
    }
    #[test]
    fn guide_seen_and_page_order_persist_without_a_session_step() {
        let store = Store {
            guide_seen: true,
            settings: Settings {
                page_order: crate::tabs::normalize_order("shelf,timer"),
                ..Default::default()
            },
            ..Default::default()
        };
        let text = store.serialize();
        assert_eq!(parse(&text), Some(store));
        assert!(!text.contains("step="));
    }

    #[test]
    fn round_trip_and_missing() {
        let dir = Dir::new("round");
        assert_eq!(load(&dir.file()), (Store::default(), Load::Missing));
        sample().save(&dir.file()).unwrap();
        assert_eq!(load(&dir.file()), (sample(), Load::Loaded));
        // Order and an empty store both survive.
        Store::default().save(&dir.file()).unwrap();
        assert_eq!(load(&dir.file()), (Store::default(), Load::Loaded));
    }

    #[test]
    fn adhkar_survives_a_date_rollback_and_restart_without_mixing_days() {
        let mut store = sample();
        let original = store.adhkar.counts;
        store.adhkar = store.adhkar.on(20_799);
        store.adhkar.counts[1][9] = 11;
        let back = parse(&store.serialize()).unwrap().adhkar;
        let today = back.on(20_800);
        assert_eq!(today.counts, original);
        assert_eq!(today.on(20_799).counts[1][9], 11);
    }

    #[test]
    fn an_older_adhkar_line_still_reads_and_the_log_survives_either_line_order() {
        let dir = Dir::new("adhkar");
        // An older store: the day's counts, no log.
        let old =
            "version=2\nadhkar=20800;1,3,0,0,0,0,0,0,0,40,0,0;0,0,0,0,0,0,0,0,0,0,0,0,2\nend\n";
        std::fs::write(dir.file(), old).unwrap();
        let (store, _) = load(&dir.file());
        assert_eq!((store.adhkar.day, store.adhkar.counts[0][9]), (20_800, 40));
        assert_eq!(store.adhkar.log, crate::dhikr::Log::default());
        // The log line before or after the counts line: both kept.
        for text in [
            "version=2\nadhkarlog=20799:5\nadhkar=20800;1,0,0,0,0,0,0,0,0,0,0,0;0\nend\n",
            "version=2\nadhkar=20800;1,0,0,0,0,0,0,0,0,0,0,0;0,0,0,0,0,0,0,0,0,0,0,0,0\nadhkarlog=20799:5\nend\n",
        ] {
            std::fs::write(dir.file(), text).unwrap();
            let (store, _) = load(&dir.file());
            assert_eq!(store.adhkar.log.get(20_799), 5, "{text}");
        }
    }

    #[test]
    fn the_prayer_record_lives_in_its_own_file_and_the_older_ticks_move_into_it() {
        let dir = Dir::new("prayers");
        let record = history_path(&dir.file());
        // An older store with seven days of ticks and no record file: the record starts from them.
        std::fs::write(
            dir.file(),
            "version=2\nptrack=1\npdays=20797:201,000,000,000,000,000,000\nend\n",
        )
        .unwrap();
        let (store, _) = load(&dir.file());
        assert_eq!(store.history.get(20_797, 0), crate::tracking::State::OnTime);
        assert!(!record.exists(), "nothing written by reading");
        store.save(&dir.file()).unwrap();
        let text = std::fs::read_to_string(&record).unwrap();
        assert!(
            text.starts_with("roqa-prayers=1\n") && text.contains("d=20797:2001"),
            "{text}"
        );
        assert!(
            !std::fs::read_to_string(dir.file())
                .unwrap()
                .contains("pdays")
        );
        // Turning tracking off keeps the record on disk; the store never carries it.
        let mut off = load(&dir.file()).0;
        off.settings.prayer_track = false;
        off.save(&dir.file()).unwrap();
        assert_eq!(load(&dir.file()).0.history, store.history);
        assert!(!off.serialize().contains("d=20797"));
        // An empty record makes no file where none was.
        let fresh = Dir::new("prayers-fresh");
        Store::default().save(&fresh.file()).unwrap();
        assert!(!history_path(&fresh.file()).exists());
    }

    #[test]
    fn a_missing_or_damaged_store_still_reads_the_record_and_defaults_never_save_over_it() {
        let kept = sample().history;
        for (name, store_bytes) in [("gone", None), ("bad", Some(&b"garbage\x00"[..]))] {
            let dir = Dir::new(&format!("record-{name}"));
            sample().save(&dir.file()).unwrap();
            match store_bytes {
                Some(bytes) => std::fs::write(dir.file(), bytes).unwrap(),
                None => std::fs::remove_file(dir.file()).unwrap(),
            }
            let (store, state) = load(&dir.file());
            let expected = if store_bytes.is_some() {
                Load::Quarantined
            } else {
                Load::Missing
            };
            assert_eq!(state, expected, "{name}");
            assert_eq!(store.history, kept, "{name}: the record is recovered");
            assert_eq!(
                store.settings,
                Store::default().settings,
                "{name}: settings are defaults"
            );
            store.save(&dir.file()).unwrap();
            let again = load(&dir.file());
            assert_eq!(
                (again.0.history, again.1),
                (kept.clone(), Load::Loaded),
                "{name}"
            );
        }
        // A newer record beside a missing store is held: shown as nothing, never written.
        let dir = Dir::new("record-newer");
        let record = history_path(&dir.file());
        std::fs::write(&record, "roqa-prayers=2\nwhatever\nend\n").unwrap();
        let (store, state) = load(&dir.file());
        assert!(state == Load::Missing && store.history_hold);
        store.save(&dir.file()).unwrap();
        assert!(
            std::fs::read_to_string(&record)
                .unwrap()
                .contains("whatever")
        );
        // A store that cannot be read never touches the record either (this run saves nothing).
        let locked = Dir::new("record-locked");
        std::fs::create_dir(locked.file()).unwrap();
        std::fs::write(
            history_path(&locked.file()),
            "roqa-prayers=1\nd=5:zz\nend\n",
        )
        .unwrap();
        assert_eq!(load(&locked.file()).1, Load::Unreadable);
        assert!(history_path(&locked.file()).exists(), "not set aside");
    }

    #[test]
    fn a_damaged_record_is_set_aside_and_a_newer_or_locked_one_is_never_written() {
        let dir = Dir::new("prayers-bad");
        let record = history_path(&dir.file());
        sample().save(&dir.file()).unwrap();
        std::fs::write(&record, "roqa-prayers=1\nd=5:zz\nend\n").unwrap();
        let (store, load_state) = load(&dir.file());
        assert_eq!(load_state, Load::Loaded, "the store itself is fine");
        assert!(store.history.is_empty() && !store.history_hold);
        assert!(!record.exists() && record.with_extension("roqa.bad").exists());
        // A record from a newer ROQA stays put and is never saved over.
        std::fs::write(&record, "roqa-prayers=2\nwhatever\nend\n").unwrap();
        let (store, _) = load(&dir.file());
        assert!(store.history_hold);
        store.save(&dir.file()).unwrap();
        assert!(
            std::fs::read_to_string(&record)
                .unwrap()
                .contains("whatever")
        );
        let text = store.serialize();
        write_rev(
            &std::sync::Mutex::new(0),
            &dir.file(),
            &text,
            1,
            store.history_text().as_deref(),
        )
        .unwrap();
        assert!(
            std::fs::read_to_string(&record)
                .unwrap()
                .contains("whatever")
        );
        // A record that cannot be written stops the store write too, so the two never part.
        let blocked = Dir::new("prayers-blocked");
        std::fs::create_dir(history_path(&blocked.file())).unwrap();
        assert!(sample().save(&blocked.file()).is_err());
        assert!(!blocked.file().exists());
        // One that is there but cannot be read is held, not taken for a first start.
        assert!(load(&blocked.file()).0.history_hold);
    }

    #[test]
    fn every_new_mark_reaches_the_record_and_decades_of_them_fit() {
        let dir = Dir::new("marks");
        let mut store = Store::default();
        store.history.start(20_000);
        for year in 0..30 {
            for day in 0..365 {
                let day = 20_000 + year * 365 + day;
                store.history.set(day, 0, crate::tracking::State::OnTime);
            }
            store.save(&dir.file()).unwrap();
            assert_eq!(load(&dir.file()).0.history, store.history, "year {year}");
        }
    }

    #[test]
    fn a_damaged_file_is_said_once_and_a_newer_record_each_time() {
        let dir = Dir::new("said");
        let (path, record) = (dir.file(), history_path(&dir.file()));
        let said = || {
            let (store, _, load) = open_with_provenance(Some(path.clone()));
            damaged(&load, &store)
        };
        assert_eq!(said(), None, "a first start");
        std::fs::write(&path, "bad").unwrap();
        assert_eq!(
            said(),
            Some("Settings were damaged. Started fresh.\nThe old file was kept.")
        );
        assert_eq!(said(), None, "once");
        std::fs::write(&record, "bad").unwrap();
        assert_eq!(
            said(),
            Some("Prayer history was damaged.\nThe old file was kept.")
        );
        assert_eq!(said(), None, "once");
        std::fs::write(&record, "roqa-prayers=2\nend\n").unwrap();
        assert_eq!(
            said(),
            Some("Couldn't read prayer history.\nNew marks won't be saved."),
            "a newer record is held, not damaged"
        );
        std::fs::write(&path, "bad").unwrap();
        std::fs::write(&record, "bad").unwrap();
        assert_eq!(
            said(),
            Some("Settings and prayer history were damaged.\nThe old files were kept.")
        );
    }

    #[test]
    fn a_report_is_kept_only_with_its_place_and_junk_weather_lines_are_ignored() {
        let mut orphan = sample();
        orphan.place = None;
        let text = orphan.serialize();
        assert!(!text.contains("wxdata") && !text.contains("wxplace"));
        let parsed = parse("version=2\nwxplace=1,2\nwxdata=x\nend\n").unwrap();
        assert!(parsed.place.is_none() && parsed.report.is_none());
        let lines = sample().serialize();
        assert!(lines.contains("wxplace=300444,-12005,0,Cairo, Egypt\n"));
        assert!(lines.contains("wxarea=Africa/Cairo,1,Egypt\n"));
        // A stray one names nothing.
        assert!(
            parse("version=2\nwxarea=Africa/Cairo,1,Egypt\nend\n")
                .unwrap()
                .place
                .is_none()
        );
        assert!(lines.contains("wxdata=1800000000,243,2,291,180,15:251:1\n"));
    }

    #[test]
    fn unrepresentable_values_are_dropped_not_corrupting() {
        let dir = Dir::new("newline");
        let store = Store {
            pins: vec!["a\nb".into(), "ok".into(), String::new()],
            ..Store::default()
        };
        store.save(&dir.file()).unwrap();
        assert_eq!(load(&dir.file()).0.pins, vec!["ok".to_string()]);
    }

    #[test]
    fn mascot_memory_round_trips_and_old_stores_start_fresh() {
        let mut store = Store::default();
        assert_eq!(
            parse(&store.serialize()).unwrap().companion,
            store.companion
        );
        store.companion = crate::eyes::Memory {
            day: 20700,
            bond: 3,
        };
        assert_eq!(
            parse(&store.serialize()).unwrap().companion,
            store.companion
        );
        assert_eq!(
            parse(&store.serialize().replace("20700,3", "bad"))
                .unwrap()
                .companion,
            Default::default()
        );
    }

    #[test]
    fn the_mascot_home_round_trips_and_a_bad_line_means_none() {
        let mut store = Store::default();
        assert_eq!(parse(&store.serialize()).unwrap().home, None);
        store.home = Some(crate::companion::Spot {
            monitor: r"\\?\DISPLAY#ABC,1#5&2".into(),
            along: 0.25,
            hang: 0.75,
        });
        let text = store.serialize();
        assert_eq!(parse(&text).unwrap().home, store.home);
        // A file from before it could move along the notch: it hangs from the middle.
        let old = parse(&text.replace("0.25,0.75,", "0.25,")).unwrap();
        let (was, is) = (store.home.unwrap(), old.home.unwrap());
        assert_eq!((is.along, is.hang), (0.25, 0.5));
        assert_eq!(is.monitor, was.monitor);
        for bad in [
            "NaN,x",
            "inf,x",
            "-0.1,x",
            "1.5,x",
            "0.5,",
            "0.5",
            "",
            "x,y",
            "0.5,NaN,x",
            "0.5,1.5,x",
            "0.5,0.5,",
        ] {
            let text = text.replace(r"0.25,0.75,\\?\DISPLAY#ABC,1#5&2", bad);
            assert_eq!(parse(&text).unwrap().home, None, "{bad}");
        }
    }

    #[test]
    fn unknown_fields_and_junk_lines_are_ignored() {
        let text = "version=1\nfuture=1\npin=a\nno equals here\nshelf=b\ntimer=77\ntimer=x\ntimer=-1\ntimertotal=77,300\ntimertotal=78,5\ntimertotal=x\npomo=1,x,2,3\nheld=5\nadhkarprev=x\npin=\nfolder=\nroutine=\nhide=\nshelf=\nfuture2=x=y\nend\nafter end=ignored\n";
        assert_eq!(
            parse(text),
            Some(Store {
                guide_seen: false,
                startup_asked: false,
                wheel_known: false,
                folders: Vec::new(),
                routines: Vec::new(),
                hidden: Vec::new(),
                pins: vec!["a".into()],
                shelf: vec!["b".into()],
                timers: vec![(77, 300)], // unparsable timer values and totals of no timer are skipped
                pomo: None,              // as are junk Pomodoro and paused lines
                held: None,
                reminders: Vec::new(),
                settings: unsaid(),
                place: None,
                report: None,
                water: (0, 0), // junk progress lines are skipped
                fasts: crate::prayer_tab::Ticks::default(),
                nudged: 0,
                dhikr: crate::dhikr::Count::default(),
                history: crate::tracking::History::default(),
                history_hold: false,
                history_damaged: false,
                companion: Default::default(),
                home: None,
                adhkar: crate::dhikr::Progress::default(),
                reader: crate::dhikr::Reader::default(),
            })
        );
        assert_eq!(
            parse("version=1\r\npin=a\r\nend\r\n").unwrap().pins,
            vec!["a".to_string()]
        );
    }

    #[test]
    fn version_handling() {
        assert!(parse("version=1\nend\n").is_some());
        assert!(parse("version=0\nend\n").is_none());
        assert!(parse(&format!("version={}\nend\n", VERSION + 1)).is_none());
        assert!(parse("version=abc\nend\n").is_none());
        assert!(parse("pin=a\nversion=1\nend\n").is_none()); // version must be first
        let dir = Dir::new("newer");
        std::fs::write(
            dir.file(),
            format!("version={}\npin=keep\nend\n", VERSION + 1),
        )
        .unwrap();
        // The newer file stays where it is and this run does not save over it.
        assert_eq!(load(&dir.file()), (Store::default(), Load::Unreadable));
        assert!(
            std::fs::read_to_string(dir.file())
                .unwrap()
                .contains("pin=keep")
        );
        assert!(!dir.0.join("store.roqa.bad").exists());
        let mut store = sample();
        migrate(1, &mut store);
        // Only the settings differ: version 1 had none, so they reset to what an old file means.
        assert_eq!(
            store,
            Store {
                settings: unsaid(),
                ..sample()
            }
        );
        migrate(2, &mut store);
        assert_eq!(
            store,
            Store {
                settings: unsaid(),
                ..sample()
            }
        );
        let mut v2 = sample();
        migrate(2, &mut v2);
        assert_eq!(v2, sample(), "a current-version file keeps its settings");
    }

    #[test]
    fn a_new_install_keeps_the_taskbar_and_no_answer_is_kept_for_good() {
        let dir = Dir::new("taskbar-new");
        let (mut store, _, state) = open_with_provenance(Some(dir.file()));
        assert_eq!((state, store.settings.hide_taskbar), (Load::Missing, false));
        // The question was shown and nobody answered: the next start keeps the taskbar and finds no new install.
        store.guide_seen = true;
        store.save(&dir.file()).unwrap();
        let (store, _, state) = open_with_provenance(Some(dir.file()));
        assert_eq!((state, store.settings.hide_taskbar), (Load::Loaded, false));
    }

    #[test]
    fn saved_settings_keep_their_taskbar_choice_and_a_file_without_one_still_hides_it() {
        for (text, hidden) in [
            ("version=2\nguideseen=1\nhidetaskbar=1\nend\n", true),
            ("version=2\nguideseen=1\nhidetaskbar=0\nend\n", false),
            ("version=2\nguideseen=1\nend\n", true),
            ("version=2\nhidetaskbar=x\nend\n", true),
            ("version=1\npin=a\nend\n", true),
        ] {
            let store = parse(text).unwrap();
            assert_eq!(store.settings.hide_taskbar, hidden, "{text}");
            let again = parse(&store.serialize()).unwrap();
            assert_eq!(again.settings.hide_taskbar, hidden, "saved again: {text}");
        }
    }

    #[test]
    fn an_older_volume_or_brightness_button_leaves_the_status_button_on() {
        let shown = |lines: &str| {
            let store = parse(&format!("version={VERSION}\n{lines}dbquick=0\nend\n")).unwrap();
            store.settings.dock_buttons.shown[crate::dock::Button::Quick.index()]
        };
        assert!(shown("edgevol=1\nedgebri=0\n") && shown("edgevol=0\nedgebri=1\n"));
        assert!(!shown("edgevol=0\nedgebri=0\n") && !shown(""));
    }

    #[test]
    fn a_version_1_file_migrates_to_default_settings_and_a_v2_one_is_clamped() {
        let v1 = parse("version=1\npin=a\ndock=0\nshelfcap=2\nend\n").unwrap();
        assert_eq!((v1.pins, v1.settings), (vec!["a".to_string()], unsaid()));
        let v2 = parse("version=2\ndock=0\nnotch=0\nshelfcap=999\nsound=0\noff=D2\nend\n").unwrap();
        assert_eq!(
            v2.settings,
            Settings {
                dock: false,
                notch: true, // at least one kind stays on
                timer_sound: false,
                shelf_cap: crate::shelf::MAX,
                off_monitors: vec!["D2".into()],
                ..unsaid()
            }
        );
        // No settings lines in a v2 file means the defaults too.
        assert_eq!(parse("version=2\nend\n").unwrap().settings, unsaid());
        let dir = Dir::new("v1");
        std::fs::write(dir.file(), "version=1\nshelf=C:\\a\nend\n").unwrap();
        let (loaded, state) = load(&dir.file());
        assert_eq!((state, loaded.settings.clone()), (Load::Loaded, unsaid()));
        loaded.save(&dir.file()).unwrap();
        assert!(
            std::fs::read_to_string(dir.file())
                .unwrap()
                .starts_with("version=2\n")
        );
    }

    #[test]
    fn corrupt_empty_truncated_and_non_utf8_load_defaults_and_move_aside() {
        let cases: [&[u8]; 5] = [
            b"",
            b"garbage\x00\x01",
            b"version=1\npin=C:\\half\\writ",
            b"version=2\npin=C:\\half\\writ",
            b"version=1\npin=\xff\xfe\nend\n",
        ];
        for (index, bytes) in cases.iter().enumerate() {
            let dir = Dir::new(&format!("bad{index}"));
            std::fs::write(dir.file(), bytes).unwrap();
            assert_eq!(
                load(&dir.file()),
                (Store::default(), Load::Quarantined),
                "case {index}"
            );
            assert!(
                !dir.file().exists() && dir.0.join("store.roqa.bad").exists(),
                "case {index}"
            );
            // The next save works normally.
            sample().save(&dir.file()).unwrap();
            assert_eq!(load(&dir.file()).1, Load::Loaded);
        }
    }

    #[test]
    fn oversized_file_is_not_read_and_moved_aside() {
        let dir = Dir::new("big");
        let body = format!("version=1\npin={}\nend\n", "x".repeat(MAX_BYTES as usize));
        std::fs::write(dir.file(), body).unwrap();
        assert_eq!(load(&dir.file()), (Store::default(), Load::Quarantined));
        assert!(dir.0.join("store.roqa.bad").exists());
        // The cap itself still loads. One byte more is not even looked through, however early its `end` comes.
        let start = "version=2\npin=a\nend\n";
        for (size, expected) in [
            (MAX_BYTES, Load::Loaded),
            (MAX_BYTES + 1, Load::Quarantined),
        ] {
            let body = start.to_owned() + &"x".repeat(size as usize - start.len());
            std::fs::write(dir.file(), body).unwrap();
            assert_eq!(load(&dir.file()).1, expected, "{size} bytes");
        }
    }

    #[test]
    fn a_newer_store_is_left_alone_even_when_over_the_cap() {
        let dir = Dir::new("bignewer");
        let body = format!(
            "version={}
pin={}
end
",
            VERSION + 1,
            "x".repeat(MAX_BYTES as usize)
        );
        std::fs::write(dir.file(), &body).unwrap();
        assert_eq!(open(Some(dir.file())), (Store::default(), None));
        assert_eq!(std::fs::read_to_string(dir.file()).unwrap(), body);
        assert!(!dir.0.join("store.roqa.bad").exists());
    }

    #[test]
    fn a_change_is_reported_once_for_the_unsaved_copy() {
        let (mut pending, now) = (Pending::default(), Instant::now());
        assert!(!pending.take_changed());
        pending.mark(now);
        assert!(pending.dirty() && pending.take_changed());
        assert!(
            pending.dirty() && !pending.take_changed(),
            "still unwritten, nothing new"
        );
        pending.retry(now);
        assert!(
            !pending.take_changed(),
            "a failed write is not a new change"
        );
        pending.mark(now);
        pending.written();
        pending.mark(now);
        assert!(pending.take_changed());
    }

    #[test]
    fn a_store_that_cannot_be_set_aside_is_never_saved_over() {
        let dir = Dir::new("stuck");
        std::fs::write(dir.file(), "garbage").unwrap();
        // A folder on every name the bad copy could take leaves no place for it.
        std::fs::create_dir(dir.0.join("store.roqa.bad")).unwrap();
        for n in 1..9 {
            std::fs::create_dir(dir.0.join(format!("store.roqa.{n}.bad"))).unwrap();
        }
        assert_eq!(open(Some(dir.file())), (Store::default(), None));
        assert_eq!(std::fs::read_to_string(dir.file()).unwrap(), "garbage");
    }

    #[test]
    fn an_earlier_bad_copy_is_never_replaced_and_the_next_one_still_moves_aside() {
        let dir = Dir::new("keepfirst");
        let bad = dir.0.join("store.roqa.bad");
        std::fs::write(
            &bad,
            "version=1
pin=original
end
",
        )
        .unwrap();
        for (n, text) in ["garbage", "more garbage"].into_iter().enumerate() {
            std::fs::write(dir.file(), text).unwrap();
            assert_eq!(open(Some(dir.file())), (Store::default(), Some(dir.file())));
            assert!(!dir.file().exists());
            assert!(std::fs::read_to_string(&bad).unwrap().contains("original"));
            let kept = dir.0.join(format!("store.roqa.{}.bad", n + 1));
            assert_eq!(std::fs::read_to_string(kept).unwrap(), text);
        }
    }

    #[test]
    fn an_unreadable_store_is_never_saved_over() {
        let dir = Dir::new("unreadable");
        // A folder where the file should be cannot be read: defaults, and nowhere to save them.
        assert_eq!(load(&dir.0).1, Load::Unreadable);
        assert_eq!(open(Some(dir.0.clone())), (Store::default(), None));
        // A missing file starts fresh and saves there; a readable one loads and saves back.
        assert_eq!(open(Some(dir.file())), (Store::default(), Some(dir.file())));
        sample().save(&dir.file()).unwrap();
        assert_eq!(open(Some(dir.file())), (sample(), Some(dir.file())));
        assert_eq!(open(None), (Store::default(), None));
    }

    #[test]
    fn save_refuses_over_the_cap_and_leaves_the_old_file() {
        let dir = Dir::new("cap");
        sample().save(&dir.file()).unwrap();
        let huge = Store {
            pins: vec!["y".repeat(MAX_BYTES as usize)],
            ..Store::default()
        };
        let error = huge.save(&dir.file()).unwrap_err();
        assert_eq!(reason(&error), "There is too much to save.");
        assert_eq!(load(&dir.file()), (sample(), Load::Loaded));
    }

    #[test]
    fn atomic_write_leaves_no_temp_and_ignores_a_stale_one() {
        let dir = Dir::new("atomic");
        // A leftover temp file from a crashed writer must not affect loading or saving.
        let stale = dir.0.join("store.roqa-99999.tmp");
        std::fs::write(&stale, "version=1\npin=stale\n").unwrap();
        assert_eq!(load(&dir.file()).1, Load::Missing);
        sample().save(&dir.file()).unwrap();
        let mut names: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        // Our own temps were renamed away; the prayer record has its own file.
        assert_eq!(
            names,
            ["prayers.roqa", "store.roqa", "store.roqa-99999.tmp"]
        );
        assert_eq!(load(&dir.file()).0, sample());
        // A failed rename (target is a directory) cleans up its temp file and reports the error.
        let blocked = Dir::new("blocked");
        std::fs::create_dir(blocked.file()).unwrap();
        assert!(sample().save(&blocked.file()).is_err());
        // Only the blocking directory and the prayer record (whole on its own) remain.
        assert_eq!(std::fs::read_dir(&blocked.0).unwrap().count(), 2);
    }

    #[test]
    fn concurrent_store_and_backup_writes_keep_their_own_contents() {
        let dir = Dir::new("concurrent-backup");
        let store = dir.file();
        let backup = store.with_extension("roqa-backup");
        let ready = std::sync::Barrier::new(2);
        let first = "store".repeat(800);
        let second = "backup".repeat(800);
        let writes = std::thread::scope(|scope| {
            let store_writes = scope.spawn(|| {
                (0..16)
                    .map(|_| {
                        ready.wait();
                        write_text(&store, &first)
                    })
                    .collect::<Vec<_>>()
            });
            let backup_writes = scope.spawn(|| {
                (0..16)
                    .map(|_| {
                        ready.wait();
                        write_text(&backup, &second)
                    })
                    .collect::<Vec<_>>()
            });
            [store_writes.join().unwrap(), backup_writes.join().unwrap()]
        });
        for result in writes.into_iter().flatten() {
            result.unwrap();
        }
        assert_eq!(std::fs::read_to_string(store).unwrap(), first);
        assert_eq!(std::fs::read_to_string(backup).unwrap(), second);
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn copies_an_older_build_saved_leave_the_file_when_it_loads() {
        let dir = Dir::new("clips");
        let path = dir.file();
        std::fs::write(
            &path,
            "version=2
pin=a
clip=secret token
end
",
        )
        .unwrap();
        assert_eq!(load(&path).0.pins, ["a"]);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("secret"));
    }

    #[test]
    fn save_creates_the_directory() {
        let dir = Dir::new("mkdir");
        let nested = dir.0.join("ROQA").join("store.roqa");
        sample().save(&nested).unwrap();
        assert_eq!(load(&nested).0, sample());
    }

    #[test]
    fn a_sign_out_writes_what_the_host_kept_and_a_failed_write_keeps_it() {
        let _writes = Writes::alone();
        let dir = Dir::new("signout");
        let path = dir.file();
        keep_unsaved(&path, &sample(), true, 1);
        save_unsaved().unwrap();
        assert_eq!(load(&path).0, sample());
        let _ = std::fs::remove_file(&path);
        keep_unsaved(&path, &sample(), false, 2);
        save_unsaved().unwrap();
        assert!(!path.exists(), "clean: nothing to write");
        // A failed final write (a folder where the file goes) keeps the copy for the next try.
        std::fs::create_dir(&path).unwrap();
        keep_unsaved(&path, &sample(), true, 3);
        assert!(save_unsaved().is_err());
        std::fs::remove_dir(&path).unwrap();
        save_unsaved().unwrap();
        assert_eq!(load(&path).0, sample());
    }

    #[test]
    fn a_background_write_lands_and_says_so_once() {
        let _writes = Writes::alone();
        let dir = Dir::new("background");
        assert!(!save_in_background(), "nothing is held");
        keep_unsaved(&dir.file(), &sample(), true, 1);
        assert!(save_in_background());
        let done = (0..1000).find_map(|_| {
            std::thread::sleep(Duration::from_millis(10));
            take_done()
        });
        assert_eq!((done, take_done()), (Some((1, true)), None));
        assert_eq!(load(&dir.file()).0, sample());
    }

    #[test]
    fn a_run_of_failed_saves_is_told_once_and_the_next_run_again() {
        let t0 = Instant::now();
        let mut pending = Pending::default();
        let write = |pending: &mut Pending, ok| {
            pending.mark(t0);
            pending.fly();
            pending.landed(pending.rev(), ok, t0);
        };
        write(&mut pending, false);
        assert!(pending.failing() && pending.unsaid());
        // The row was taken and the queue full: it is still to be said.
        write(&mut pending, false);
        assert!(pending.unsaid());
        pending.said();
        write(&mut pending, false);
        assert!(pending.failing() && !pending.unsaid());
        write(&mut pending, true);
        assert!(!pending.failing() && !pending.unsaid());
        write(&mut pending, false);
        assert!(pending.unsaid());
        // A save on the spot that works ends the run as well.
        pending.said();
        pending.written();
        pending.retry(t0);
        assert!(pending.unsaid());
    }

    #[test]
    fn quitting_asks_with_the_reason_until_the_save_works_or_the_person_gives_up() {
        for (code, words) in [
            (112, "The disk is full."),
            (5, "Windows refused access to the file."),
            (32, "Another app is using the file."),
            (19, "The disk is read-only."),
            (1, "Windows couldn't write the file."),
        ] {
            assert_eq!(reason(&io::Error::from_raw_os_error(code)), words);
        }
        for (failures, patience, tries, asked) in [(0, 9, 1, 0), (2, 9, 3, 2), (9, 2, 3, 3)] {
            let (mut saves, mut asks) = (0, 0);
            save_or_ask(
                || {
                    saves += 1;
                    if saves > failures {
                        Ok(())
                    } else {
                        Err(io::Error::from_raw_os_error(112))
                    }
                },
                |_| {
                    asks += 1;
                    asks <= patience
                },
            );
            assert_eq!((saves, asks), (tries, asked));
        }
    }

    #[test]
    fn the_notices_are_written_whole_beside_the_store() {
        let _writes = Writes::alone();
        let dir = Dir::new("notices");
        for _ in 0..2 {
            let file = write_notices(&dir.file()).unwrap();
            assert_eq!(std::fs::read_to_string(file).unwrap(), NOTICES);
        }
        assert!(NOTICES.contains("Apache License"));
    }

    #[test]
    fn the_takbeer_is_written_whole_and_a_cut_file_is_mended() {
        let _writes = Writes::alone();
        let dir = Dir::new("takbeer");
        let file = write_takbeer(&dir.file()).unwrap();
        std::fs::write(&file, b"cut").unwrap();
        assert_eq!(write_takbeer(&dir.file()).unwrap(), file);
        assert!(std::fs::read(file).unwrap() == TAKBEER);
    }

    #[test]
    fn a_removed_folder_is_not_written_back_by_a_held_copy_or_a_running_save() {
        let _writes = Writes::alone();
        let dir = Dir::new("removed");
        let path = dir.file();
        keep_unsaved(&path, &sample(), true, 1);
        save_unsaved().unwrap();
        // A change waits for its write, and a background save of it is out, when the folder goes.
        keep_unsaved(&path, &sample(), true, 2);
        assert!(delete_folder(&dir.0));
        assert!(delete_folder(&dir.0), "gone already");
        save_unsaved().unwrap();
        assert!(!dir.0.exists(), "a sign-out wrote the held copy back");
        write_rev(&NEWEST, &path, &sample().serialize(), 3, Some("x")).unwrap();
        assert!(!dir.0.exists(), "a running save wrote it back");
        // ROQA still runs on the results page: a later change and a kept copy write nothing either.
        keep_unsaved(&path, &sample(), true, 4);
        save_unsaved().unwrap();
        assert!(keep_copy(&path, &sample().history, "s").is_err());
        assert!(write_notices(&path).is_err());
        assert!(write_takbeer(&path).is_err());
        assert!(!dir.0.exists(), "a later change wrote it back");
    }

    #[test]
    fn a_half_failed_removal_writes_the_record_again() {
        use std::os::windows::fs::OpenOptionsExt;
        let _writes = Writes::alone();
        let dir = Dir::new("half-removed");
        let path = dir.file();
        keep_unsaved(&path, &sample(), true, 1);
        save_unsaved().unwrap();
        let record = history_path(&path);
        // Another program holds the store open without delete sharing, so the record goes and the folder stays.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        keep_unsaved(&path, &sample(), true, 2);
        assert!(!delete_folder(&dir.0));
        assert!(!record.exists(), "the test needs the record gone");
        drop(held);
        save_unsaved().unwrap();
        assert_eq!(load(&path).0, sample(), "nothing was lost");
    }

    #[test]
    fn flush_decision_is_pure_and_coalesces() {
        let t0 = Instant::now();
        assert_eq!(flush_decision(false, t0, t0 + COALESCE * 9), Flush::Idle);
        assert_eq!(flush_decision(true, t0, t0), Flush::Wait(t0 + COALESCE));
        // N changes inside the delay: each restarts the wait and none is due, so no write happens until it passes.
        for step in 1..5u32 {
            let last = t0 + Duration::from_millis(100) * step;
            let now = last + COALESCE - Duration::from_millis(1);
            assert_eq!(
                flush_decision(true, last, now),
                Flush::Wait(last + COALESCE)
            );
        }
        let last = t0 + Duration::from_millis(400);
        assert_eq!(flush_decision(true, last, last + COALESCE), Flush::Now);
        assert_eq!(flush_decision(true, last, last + COALESCE * 3), Flush::Now);
    }

    #[test]
    fn a_never_ending_burst_still_writes_by_the_max_wait() {
        let t0 = Instant::now();
        let mut pending = Pending::default();
        assert_eq!(pending.decision(t0), Flush::Idle);
        assert!(!pending.should_write(t0, true)); // clean: nothing to write at quit either
        // A change every second for a minute: each restarts the coalesce wait, so only the cap fires.
        let mut writes = Vec::new();
        for second in 0..60u64 {
            let now = t0 + Duration::from_secs(second);
            pending.mark(now);
            if pending.should_write(now, false) {
                writes.push(second);
                pending.written();
            }
        }
        assert_eq!(writes, [10, 21, 32, 43, 54]); // first change after a write starts a new cap window
        assert_eq!(
            flush_decision_capped(t0, t0 + Duration::from_secs(9), t0 + Duration::from_secs(9)),
            Flush::Wait(t0 + MAX_WAIT)
        );
        assert_eq!(
            flush_decision_capped(t0, t0, t0),
            Flush::Wait(t0 + COALESCE)
        );
    }

    #[test]
    fn pending_flushes_once_quit_writes_dirty_and_failure_retries_later() {
        let t0 = Instant::now();
        let mut pending = Pending::default();
        pending.mark(t0);
        pending.mark(t0 + Duration::from_millis(500));
        assert_eq!(
            pending.decision(t0 + Duration::from_millis(600)),
            Flush::Wait(t0 + Duration::from_millis(2000))
        );
        assert!(!pending.should_write(t0 + Duration::from_millis(1999), false));
        assert!(pending.should_write(t0 + Duration::from_millis(1999), true)); // quit ignores the delay
        assert!(pending.should_write(t0 + Duration::from_millis(2000), false));
        // A failed write leaves it pending and due RETRY later, not at the next coalesce tick.
        let failed = t0 + Duration::from_secs(5);
        pending.retry(failed);
        assert_eq!(pending.decision(failed), Flush::Wait(failed + RETRY));
        assert!(pending.should_write(failed + RETRY, false));
        pending.written();
        assert_eq!(pending.decision(failed + RETRY * 9), Flush::Idle);
    }

    #[test]
    fn a_change_made_during_a_background_write_stays_pending_and_an_older_snapshot_never_wins() {
        let t0 = Instant::now();
        let mut pending = Pending::default();
        pending.mark(t0);
        let first = pending.rev();
        pending.fly();
        assert!(pending.flying());
        assert_eq!(
            pending.decision(t0 + MAX_WAIT * 9),
            Flush::Idle,
            "one write at a time"
        );
        pending.mark(t0 + Duration::from_secs(1));
        pending.landed(first, true, t0 + Duration::from_secs(2));
        assert!(
            pending.dirty() && !pending.flying(),
            "the newer change is still unwritten"
        );
        assert!(pending.should_write(t0 + Duration::from_secs(5), false));
        let second = pending.rev();
        pending.fly();
        pending.landed(second, true, t0 + Duration::from_secs(6));
        assert!(!pending.dirty());
        pending.mark(t0 + Duration::from_secs(7));
        pending.fly();
        pending.landed(pending.rev(), false, t0 + Duration::from_secs(8));
        assert!(pending.dirty(), "a failed write stays pending");

        // The disk side: the newer revision lands first, the older arrives late and is skipped.
        let dir = Dir::new("revision");
        let gate = std::sync::Mutex::new(0);
        write_rev(
            &gate,
            &dir.file(),
            "version=2
newer
",
            2,
            None,
        )
        .unwrap();
        write_rev(
            &gate,
            &dir.file(),
            "version=2
older
",
            1,
            None,
        )
        .unwrap();
        assert!(
            std::fs::read_to_string(dir.file())
                .unwrap()
                .contains("newer")
        );
        // A failed write does not advance the revision, so the same one can be retried.
        let blocked = Dir::new("revision-blocked");
        std::fs::create_dir(blocked.file()).unwrap();
        assert!(write_rev(&gate, &blocked.file(), "x", 3, None).is_err());
        assert_eq!(*gate.lock().unwrap(), 2);
    }
}
