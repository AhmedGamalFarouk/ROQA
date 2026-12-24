//! The Limits tab (features U1): plan-limit percentages for Claude, Codex and Antigravity. Pure rules only:
//! hand-rolled readers for the three sources, the stale and reset rules, the refresh policy and the page's
//! ready-made text. No file, process, clock or window is touched here; `limits_os.rs` supplies the facts.
//! Nothing about paths, projects or tokens is kept: a reading is two percentages and two reset times.

use crate::prayer_tab::day_number;

/// A reading older than this is dimmed and shows its age; the Claude and Codex sources re-read after it.
pub const STALE_SECS: i64 = 15 * 60;
/// The `agy` answer is kept this long (a spawn costs a backend call).
const AGY_SECS: i64 = 5 * 60;
/// Between two manual refreshes.
const COOLDOWN_SECS: i64 = 30;
const NO_CLAUDE: &str = "Open Claude Code once to begin";
pub const NO_CODEX: &str = "No Codex limits yet. Try Refresh";
pub const OFF_CODEX: &str = "Allow Codex in Settings";
pub const NO_AGY: &str = "Antigravity gave no limits";
pub const OFF_AGY: &str = "Allow Antigravity in Settings";
const ASK_AGY: &str = "Refresh to read Antigravity";
const WAITING: &str = "Reading...";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Claude,
    Codex,
    Agy,
}
impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Claude, Tool::Codex, Tool::Agy];
    pub fn name(self) -> &'static str {
        ["Claude", "Codex", "Antigravity"][self as usize]
    }
}

/// One limit window: percent used and the Unix second it resets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub used: u8,
    pub reset: i64,
}
/// What a source said: the five-hour and weekly windows (either may not exist) and when it was true.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snap {
    pub h5: Option<Win>,
    pub wk: Option<Win>,
    pub as_of: i64,
}
/// A reading, or the short reason there is none.
pub type Reading = Result<Snap, &'static str>;

fn pct(value: f64) -> Option<u8> {
    (value.is_finite() && (0.0..=100.0).contains(&value)).then(|| value.round() as u8)
}

// ---- A tiny JSON-ish scanner: keys are looked up by name, nothing else is kept. ----

/// The text right after `"key":` (first match followed by a colon).
fn value_after<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let (mut depth, mut start, mut quoted, mut escaped) = (0usize, 0, false, false);
    for (at, byte) in s.bytes().enumerate() {
        if escaped {
            escaped = false;
        } else if quoted {
            match byte {
                b'\\' => escaped = true,
                b'"' => {
                    quoted = false;
                    if depth == 1
                        && &s[start..at] == key
                        && let Some(value) = s[at + 1..].trim_start().strip_prefix(':')
                    {
                        return Some(value.trim_start());
                    }
                }
                _ => {}
            }
        } else {
            match byte {
                b'"' => {
                    quoted = true;
                    start = at + 1;
                }
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    None
}
fn number(s: &str, key: &str) -> Option<f64> {
    let value = value_after(s, key)?;
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .unwrap_or(value.len());
    let parsed: f64 = value[..end].parse().ok()?;
    ((0.0..=253_402_300_799_000.0).contains(&parsed)
        && value[end..]
            .starts_with(|c: char| c.is_ascii_whitespace() || matches!(c, ',' | '}' | ']')))
    .then_some(parsed)
}
/// A string value without escapes (timestamps).
fn string<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let value = value_after(s, key)?.strip_prefix('"')?;
    let value = &value[..value.find('"')?];
    (!value.contains('\\')).then_some(value)
}
/// Length of the object at the start of `s`, braces inside strings ignored.
fn object_len(s: &str) -> Option<usize> {
    let (mut depth, mut text, mut escaped) = (0usize, false, false);
    for (at, byte) in s.bytes().enumerate() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if text => escaped = true,
            b'"' => text = !text,
            b'{' if !text => depth += 1,
            b'}' if !text => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
    }
    None
}
fn object<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let value = value_after(s, key)?;
    value
        .starts_with('{')
        .then(|| object_len(value))
        .flatten()
        .map(|len| &value[..len])
}
/// A JSON string value, unescaped. An unterminated one (output cut at a cap) gives what there is.
fn unescaped(s: &str, key: &str) -> Option<String> {
    let mut chars = value_after(s, key)?.strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(
                        u32::from_str_radix(&hex, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .unwrap_or('?'),
                    );
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Zoned ISO timestamps, optionally with fractional seconds, converted to Unix seconds.
fn parse_iso(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let n = |at: usize, len: usize| s.get(at..at + len)?.parse::<i64>().ok();
    if b.len() < 19
        || b[4] != b'-'
        || b[7] != b'-'
        || b[13] != b':'
        || b[16] != b':'
        || !matches!(b[10], b'T' | b' ')
    {
        return None;
    }
    let (y, mo, d) = (n(0, 4)?, n(5, 2)?, n(8, 2)?);
    let (h, mi, se) = (n(11, 2)?, n(14, 2)?, n(17, 2)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days_in_month = match mo {
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if y < 1970
        || !(1..=days_in_month).contains(&d)
        || !(0..=23).contains(&h)
        || !(0..=59).contains(&mi)
        || !(0..=59).contains(&se)
    {
        return None;
    }
    let mut at = 19;
    if b.get(at) == Some(&b'.') {
        at += 1;
        let start = at;
        while b.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if at == start {
            return None;
        }
    }
    let offset = match b.get(at) {
        Some(b'Z') if at + 1 == b.len() => 0,
        Some(&sign @ (b'+' | b'-')) => {
            if at + 6 != b.len() || b[at + 3] != b':' {
                return None;
            }
            let (oh, om) = (n(at + 1, 2)?, n(at + 4, 2)?);
            if !(0..=23).contains(&oh) || !(0..=59).contains(&om) {
                return None;
            }
            (oh * 3600 + om * 60) * if sign == b'-' { -1 } else { 1 }
        }
        _ => return None,
    };
    let days = day_number((y as i32, mo as u32, d as u32));
    Some(days * 86_400 + h * 3600 + mi * 60 + se - offset)
}

// ---- The sources ----

/// Claude Code's own cache in `~/.claude.json` (`cachedUsageUtilization`): four numbers and two strings.
pub fn claude_cache(text: &str) -> Option<Snap> {
    object_len(text.trim())?;
    let cache = object(text, "cachedUsageUtilization")?;
    let as_of = (number(cache, "fetchedAtMs")? / 1000.0) as i64;
    let usage = object(cache, "utilization")?;
    let window = |key: &str| {
        let o = object(usage, key)?;
        Some(Win {
            used: pct(number(o, "utilization")?)?,
            reset: parse_iso(string(o, "resets_at")?)?,
        })
    };
    let (h5, wk) = (window("five_hour"), window("seven_day"));
    (h5.is_some() || wk.is_some()).then_some(Snap { h5, wk, as_of })
}

/// The optional ROQA statusline file `{"at":..,"h5":..,"h5_reset":..,"wk":..,"wk_reset":..}` (epoch seconds).
pub fn claude_file(text: &str) -> Option<Snap> {
    object_len(text.trim())?;
    let window = |used: &str, reset: &str| {
        Some(Win {
            used: pct(number(text, used)?)?,
            reset: number(text, reset)? as i64,
        })
    };
    let (h5, wk) = (window("h5", "h5_reset"), window("wk", "wk_reset"));
    (h5.is_some() || wk.is_some()).then_some(Snap {
        h5,
        wk,
        as_of: number(text, "at")? as i64,
    })
}

/// The newer of the two Claude readings; the statusline file wins a tie.
pub fn claude_best(cache: Option<Snap>, file: Option<Snap>) -> Reading {
    match (cache, file) {
        (Some(c), Some(f)) if c.as_of > f.as_of => Ok(c),
        (_, Some(f)) => Ok(f),
        (Some(c), None) => Ok(c),
        (None, None) => Err(NO_CLAUDE),
    }
}

/// Files a window into the five-hour or weekly slot by its length in minutes (300 or 10080); with no length,
/// by position.
fn place(snap: &mut Snap, minutes: Option<f64>, second: bool, win: Win) {
    if minutes.is_some_and(|minutes| minutes != 300.0 && minutes != 10080.0) {
        return;
    }
    if minutes.map_or(second, |minutes| minutes == 10080.0) {
        snap.wk = Some(win);
    } else {
        snap.h5 = Some(win);
    }
}

/// The newest `token_count` line of a Codex session log tail decides: its limits, or none (null limits in a
/// newer Codex build are "no data", never an older snapshot).
pub fn codex_tail(tail: &str) -> Reading {
    let Some(line) = tail.lines().rev().find(|line| {
        object(line, "payload")
            .is_some_and(|payload| string(payload, "type") == Some("token_count"))
    }) else {
        return Err(NO_CODEX);
    };
    let Some(limits) = object(line, "payload").and_then(|payload| object(payload, "rate_limits"))
    else {
        return Err(NO_CODEX);
    };
    let mut snap = Snap {
        as_of: string(line, "timestamp").and_then(parse_iso).unwrap_or(0),
        ..Snap::default()
    };
    for (index, key) in ["primary", "secondary"].into_iter().enumerate() {
        let Some(o) = object(limits, key) else {
            continue;
        };
        if let (Some(used), Some(reset)) = (number(o, "used_percent"), number(o, "resets_at")) {
            let win = Win {
                used: pct(used).ok_or(NO_CODEX)?,
                reset: reset as i64,
            };
            place(&mut snap, number(o, "window_minutes"), index == 1, win);
        }
    }
    if snap.h5.is_none() && snap.wk.is_none() {
        return Err(NO_CODEX);
    }
    Ok(snap)
}

/// The line answering request id 1 among the lines `codex app-server` wrote.
pub fn rpc_reply(output: &str, id: u8) -> Option<&str> {
    output
        .lines()
        .find(|l| number(l, "id") == Some(f64::from(id)) && object_len(l).is_some())
}

/// The limits in the reply to `account/rateLimits/read`.
pub fn codex_rpc(output: &str, now: i64) -> Reading {
    let limits = rpc_reply(output, 1)
        .and_then(|line| object(line, "result"))
        .and_then(|l| object(l, "rateLimits"))
        .ok_or(NO_CODEX)?;
    let mut snap = Snap {
        as_of: now,
        ..Snap::default()
    };
    for (index, key) in ["primary", "secondary"].into_iter().enumerate() {
        let Some(o) = object(limits, key) else {
            continue;
        };
        if let (Some(used), Some(reset)) = (number(o, "usedPercent"), number(o, "resetsAt")) {
            let win = Win {
                used: pct(used).ok_or(NO_CODEX)?,
                reset: reset as i64,
            };
            place(&mut snap, number(o, "windowDurationMins"), index == 1, win);
        }
    }
    if snap.h5.is_none() && snap.wk.is_none() {
        return Err(NO_CODEX);
    }
    Ok(snap)
}

/// What `agy -p "/usage" --output-format json` printed: tab-separated lines
/// `<group>\t<Weekly|Five Hour> Limit Remaining\t<N>%\t<UTC ISO>` in the `response` text. `group` 0 is the
/// Gemini models, 1 the Claude and GPT models. Anything else is drift: no reading.
pub fn agy_text(output: &str, group: u8, now: i64) -> Reading {
    let text = unescaped(output, "response").unwrap_or_else(|| output.to_owned());
    let mut snap = Snap {
        as_of: now,
        ..Snap::default()
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        let [name, kind, left, reset] = fields[..] else {
            continue;
        };
        let name = name.to_ascii_lowercase();
        let selected = if group == 0 {
            name.contains("gemini")
        } else {
            name.contains("claude") && name.contains("gpt")
        };
        if !selected {
            continue;
        }
        let kind = kind.to_ascii_lowercase();
        let (Ok(left), Some(reset)) = (left.trim_end_matches('%').parse::<f64>(), parse_iso(reset))
        else {
            continue;
        };
        let win = Win {
            used: pct(100.0 - left).ok_or(NO_AGY)?,
            reset,
        };
        if kind.contains("five hour") {
            snap.h5 = Some(win);
        } else if kind.contains("weekly") {
            snap.wk = Some(win);
        }
    }
    if snap.h5.is_none() && snap.wk.is_none() {
        return Err(NO_AGY);
    }
    Ok(snap)
}

// ---- State and refresh policy ----

/// What a source looked like when last read (modified time in ms, size): unchanged means nothing to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub mtime: i64,
    pub size: u64,
}

/// One worker run: which sources to look at.
#[derive(Clone, Copy, Debug)]
pub struct Job {
    pub id: u64,
    pub now: i64,
    pub manual: bool,
    /// The cache aged out, so read even if the file's stamp is unchanged.
    pub due: [bool; 3],
    pub allow_codex: bool,
    pub codex_as_of: Option<i64>,
    pub allow_agy: bool,
    pub group: u8,
    pub prev: [Stamp; 2],
}
/// What a run found: per tool a reading and the source's stamp; `None` means untouched. A run publishes each
/// tool's answer as soon as it has it (`partial`), then one last outcome that ends the run, so a slow
/// Antigravity never holds back Claude or Codex. A `cancelled` run was cut short: it says nothing about any tool.
#[derive(Debug, Default)]
pub struct Outcome {
    pub id: u64,
    pub group: u8,
    pub got: [Option<(Reading, Stamp)>; 3],
    pub partial: bool,
    pub cancelled: bool,
}
/// Reasons shown as off when no reading is available.
fn is_off(why: &str) -> bool {
    why == OFF_CODEX || why == OFF_AGY
}

#[derive(Default)]
pub struct Limits {
    pub rows: [Option<Reading>; 3],
    fetched: [i64; 3],
    stamps: [Stamp; 2],
    seen: (bool, bool, u8),
    last_manual: i64,
    busy: Option<u64>,
    /// The running job is an explicit Refresh.
    manual_run: bool,
    /// A Refresh clicked while a passive read ran; it starts when that read ends (`take_queued`).
    queued: bool,
    /// A passive read wanted while the worker is busy (a reopen after a close, new settings); starts when it ends.
    pending: bool,
    /// Refresh was pressed inside its cooldown: the row answers that until the next read or a new popup.
    too_soon: bool,
    /// The running job started under other settings: its answers are void (the host also cancels it).
    stale: Option<u64>,
    /// Per tool: its last refresh failed and the reading shown is the last good one.
    pub failed: [bool; 3],
    /// Per tool: the running job may be asking it (Claude is a file read, never "reading").
    pub reading_now: [bool; 3],
    next: u64,
    /// Bumped when a row changes, so the page is rebuilt.
    pub rev: u32,
}
impl Limits {
    /// Takes the permissions and group; true when a running job was started under others, so the host must
    /// cancel it. That job's answers are void by id (through any off/on) and a fresh read follows its end.
    pub fn configure(&mut self, allow: (bool, bool), group: u8) -> bool {
        if (allow.0, allow.1, group) == self.seen {
            return false;
        }
        if allow.0 != self.seen.0 {
            self.fetched[1] = 0;
            self.failed[1] = false;
            if !allow.0 {
                self.rows[1] = Some(Err(OFF_CODEX));
            }
        }
        self.seen = (allow.0, allow.1, group);
        self.fetched[2] = 0;
        self.failed[2] = false;
        self.rows[2] = Some(Err(if allow.1 { ASK_AGY } else { OFF_AGY }));
        self.rev = self.rev.wrapping_add(1);
        self.stale = self.busy;
        self.pending |= self.busy.is_some();
        self.busy.is_some()
    }
    /// The Refresh row is working or waiting its turn.
    pub fn refresh_busy(&self) -> bool {
        self.manual_run || self.queued
    }
    /// What waited for the read that has just ended, once the worker is free: `Some(true)` a Refresh,
    /// `Some(false)` a passive read.
    pub fn take_waiting(&mut self) -> Option<bool> {
        if self.busy.is_some() {
            return None;
        }
        let manual = std::mem::take(&mut self.queued);
        (manual || std::mem::take(&mut self.pending)).then_some(manual)
    }
    /// The popup closed (or a new one opened): its waiting Refresh and passive read go with it, never to another.
    pub fn drop_queued(&mut self) {
        self.pending = false;
        if std::mem::take(&mut self.queued) | std::mem::take(&mut self.too_soon) {
            self.rev = self.rev.wrapping_add(1);
        }
    }
    /// A job for a tab open (`manual` false) or the Refresh button; `None` inside the manual cooldown or while
    /// one runs (an explicit Refresh then waits for it). Without permission the Codex RPC and `agy` are never
    /// asked for.
    pub fn start(&mut self, now: i64, manual: bool, allow: (bool, bool), group: u8) -> Option<Job> {
        if manual && now - self.last_manual < COOLDOWN_SECS {
            if !std::mem::replace(&mut self.too_soon, true) {
                self.rev = self.rev.wrapping_add(1);
            }
            return None;
        }
        if self.busy.is_some() {
            if !manual {
                self.pending = true;
            } else if !self.manual_run && !self.queued {
                self.queued = true;
                self.rev = self.rev.wrapping_add(1);
            }
            return None;
        }
        self.configure(allow, group);
        (self.pending, self.too_soon) = (false, false);
        if manual {
            self.last_manual = now;
        }
        self.next += 1;
        self.busy = Some(self.next);
        self.manual_run = manual;
        let age = |tool: usize| now - self.fetched[tool];
        // Codex is due by the age of its reading (`as_of`), not of the attempt: a 14 minute old log reading
        // goes stale a minute later. A failed attempt backs off for `STALE_SECS` so a popup never relaunches it.
        let codex_as_of = self.rows[1].and_then(Result::ok).map(|snap| snap.as_of);
        let codex_fresh =
            codex_as_of.is_some_and(|as_of| (0..=STALE_SECS).contains(&(now - as_of)));
        let codex_failed = self.failed[1] || codex_as_of.is_none();
        let due = [
            self.fetched[0] == 0 || age(0) > STALE_SECS,
            self.fetched[1] == 0 || (!codex_fresh && (!codex_failed || age(1) > STALE_SECS)),
            self.fetched[2] == 0 || age(2) > AGY_SECS,
        ];
        // Codex asks its app server on Refresh, or when a due read finds no fresh log answer; Antigravity on Refresh only.
        self.reading_now = [false, allow.0 && (manual || due[1]), allow.1 && manual];
        self.rev = self.rev.wrapping_add(1);
        Some(Job {
            id: self.next,
            now,
            manual,
            due,
            allow_codex: allow.0,
            codex_as_of,
            allow_agy: allow.1,
            group,
            prev: self.stamps,
        })
    }
    /// Takes the running job's answer: a tool's reading as it arrives, or the last outcome that ends the run.
    /// A failed read keeps a previous good reading and marks it `failed`. A cancelled run does not change readings.
    pub fn finish(&mut self, outcome: Outcome, now: i64) -> bool {
        if self.busy != Some(outcome.id) {
            return false;
        }
        let void = self.stale == Some(outcome.id);
        for (index, got) in outcome.got.into_iter().enumerate() {
            let Some((reading, stamp)) = got else {
                continue;
            };
            self.reading_now[index] = false;
            if void {
                continue;
            }
            if index == 2 && (outcome.group != self.seen.2 || (!self.seen.1 && reading.is_ok())) {
                continue;
            }
            if index < 2 {
                self.stamps[index] = stamp;
            }
            self.fetched[index] = now;
            match reading {
                Err(why) if why != OFF_AGY && matches!(self.rows[index], Some(Ok(_))) => {
                    self.failed[index] = true;
                }
                reading => {
                    self.failed[index] = false;
                    self.rows[index] = Some(reading);
                }
            }
        }
        if !outcome.partial {
            self.busy = None;
            self.stale = None;
            self.reading_now = [false; 3];
            if outcome.cancelled && self.manual_run {
                self.last_manual = 0; // the click got no answer: let the next one start
            }
            self.manual_run = false;
        }
        self.rev = self.rev.wrapping_add(1);
        true
    }
}

// ---- The page ----

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// The tool has no such window (no five-hour limit on some Codex plans).
    Hidden,
    Used {
        pct: u8,
        reset: String,
    },
    /// The reset time has passed: the old number is void and the new reading is not in yet. Never a percentage.
    Wait,
}
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    pub name: &'static str,
    pub h5: Line,
    pub wk: Line,
    /// The header's only state: "as of 4:56 pm", the age once stale ("23 min ago"), "Reading...",
    /// "Failed, 23 min ago", "No reading" or "Off".
    pub caption: String,
    /// Why there is no reading.
    pub why: Option<&'static str>,
}
#[derive(Default)]
pub struct View {
    pub rows: Vec<RowView>,
    /// The Refresh row is working or waiting its turn.
    pub busy: bool,
    /// It was pressed again right after a read.
    pub too_soon: bool,
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

fn time_label(hour: u8, minute: u8) -> String {
    let period = if hour < 12 { "am" } else { "pm" };
    let hour = (hour + 11) % 12 + 1;
    format!("{hour}:{minute:02} {period}")
}

/// Weekday (0 is Sunday), hour and minute at Unix second `t` for a UTC offset in minutes.
pub fn clock(offset_min: i32) -> impl Fn(i64) -> (u8, u8, u8) {
    move |t| {
        let local = t + i64::from(offset_min) * 60;
        let secs = local.rem_euclid(86_400);
        let day = (local.div_euclid(86_400) + 4).rem_euclid(7);
        (day as u8, (secs / 3600) as u8, (secs % 3600 / 60) as u8)
    }
}

/// The page's facts besides the readings (`Limits::failed`, `reading_now`, `refresh_busy`).
#[derive(Clone, Copy, Default)]
pub struct Marks {
    pub failed: [bool; 3],
    pub reading: [bool; 3],
    pub busy: bool,
    pub too_soon: bool,
}
impl Limits {
    pub fn marks(&self) -> Marks {
        Marks {
            failed: self.failed,
            reading: self.reading_now,
            busy: self.refresh_busy(),
            too_soon: self.too_soon,
        }
    }
}

/// `23 min ago` from a minute, `2 h ago` from an hour: the one age wording of Limits and the Weather card.
pub(crate) fn ago(age: u64) -> String {
    if age >= 3600 {
        format!("{} h ago", age / 3600)
    } else {
        format!("{} min ago", age.max(60) / 60)
    }
}

fn age_text(age: i64) -> String {
    ago(age.max(0) as u64)
}

pub fn view(
    rows: &[Option<Reading>; 3],
    marks: Marks,
    now: i64,
    clock: &dyn Fn(i64) -> (u8, u8, u8),
) -> View {
    let hm = |t| {
        let (_, h, m) = clock(t);
        time_label(h, m)
    };
    let day = |t| {
        let (d, h, m) = clock(t);
        format!("{} {}", DAYS[usize::from(d) % 7], time_label(h, m))
    };
    let line = |win: Option<Win>, weekly: bool| match win {
        None => Line::Hidden,
        Some(w) if w.reset <= now => Line::Wait,
        Some(w) => Line::Used {
            pct: w.used,
            reset: if weekly { day(w.reset) } else { hm(w.reset) },
        },
    };
    let mut view = View {
        busy: marks.busy,
        too_soon: marks.too_soon,
        ..View::default()
    };
    for (index, (tool, reading)) in Tool::ALL.into_iter().zip(rows).enumerate() {
        let (snap, why) = match reading {
            Some(Ok(snap)) => (Some(*snap), None),
            Some(Err(why)) => (None, Some(*why)),
            None => (None, Some(WAITING)),
        };
        let why = if snap.is_none() && marks.reading[index] {
            Some(WAITING)
        } else {
            why
        };
        let age = snap.map_or(0, |s| now - s.as_of);
        let caption = match (snap, why) {
            (Some(_), _) if marks.reading[index] => WAITING.to_owned(),
            (Some(s), _) if marks.failed[index] && s.as_of > 0 => {
                format!("Failed, {}", age_text(age))
            }
            (Some(_), _) if marks.failed[index] => "Failed".to_owned(),
            (Some(s), _) if s.as_of == 0 => String::new(),
            (Some(_), _) if age > STALE_SECS => age_text(age),
            (Some(s), _) => format!("as of {}", hm(s.as_of)),
            (None, Some(why)) if is_off(why) => "Off".to_owned(),
            (None, Some(WAITING)) | (None, None) => String::new(),
            (None, Some(_)) => "No reading".to_owned(),
        };
        view.rows.push(RowView {
            name: tool.name(),
            h5: line(snap.and_then(|s| s.h5), false),
            wk: line(snap.and_then(|s| s.wk), true),
            caption,
            why,
        });
    }
    view
}

/// What a dock popup row is.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// A tool's name and caption (name, a tab, caption).
    Head,
    /// A window's used percent, drawn as a thin bar.
    Bar(u8),
    /// A window whose reset has passed: a bare track, no percent.
    Wait,
    /// One quiet line (no reading, off).
    Note,
    /// The Refresh row; true while a read runs or waits.
    Refresh(bool),
}

/// The dock popup's rows, in order: per tool a header, then a bar per window or one quiet line saying why
/// there is no reading; the Refresh row last.
pub fn popup_rows(view: &View) -> Vec<(Row, String)> {
    let mut rows = Vec::new();
    for row in &view.rows {
        rows.push((Row::Head, format!("{}\t{}", row.name, row.caption)));
        if let Some(why) = row.why {
            rows.push((Row::Note, why.to_owned()));
            continue;
        }
        for (label, line) in [("5h", &row.h5), ("Week", &row.wk)] {
            match line {
                Line::Used { pct, reset } => {
                    rows.push((Row::Bar(*pct), format!("{label}, resets {reset}")));
                }
                Line::Wait => rows.push((Row::Wait, format!("{label}, awaiting update"))),
                Line::Hidden => {}
            }
        }
    }
    let text = match (view.busy, view.too_soon) {
        (true, _) => WAITING,
        (_, true) => "Checked just now",
        _ => "Refresh",
    };
    rows.push((Row::Refresh(view.busy), text.to_owned()));
    rows
}

/// The command Settings shows for Claude Code's `statusLine`: it writes the small file ROQA prefers
/// (`%LOCALAPPDATA%\ROQA\claude-limits.json`). ROQA never edits `settings.json` itself.
pub const SNIPPET: &str = r#"{"statusLine":{"type":"command","command":"powershell -NoProfile -Command \"$r=([Console]::In.ReadToEnd()|ConvertFrom-Json).rate_limits; if($r){$d=Join-Path $env:LOCALAPPDATA 'ROQA'; $null=New-Item -Force -ItemType Directory $d; $t=Join-Path $d 'claude-limits.tmp'; (@{at=[int][DateTimeOffset]::UtcNow.ToUnixTimeSeconds();h5=$r.five_hour.used_percentage;h5_reset=$r.five_hour.resets_at;wk=$r.seven_day.used_percentage;wk_reset=$r.seven_day.resets_at}|ConvertTo-Json -Compress)|Set-Content -Encoding ascii $t; Move-Item -Force $t (Join-Path $d 'claude-limits.json')}\""}}"#;

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_794_000_000; // 2026-11-06T20:00:00Z, only a base for relative times

    fn win(used: u8, reset: i64) -> Option<Win> {
        Some(Win { used, reset })
    }

    #[test]
    fn truncated_files_and_unknown_windows_are_not_readings() {
        assert!(claude_file(r#"{"at":1,"h5":5,"h5_reset":9,"#).is_none());
        assert!(claude_cache(r#"{"cachedUsageUtilization":{"fetchedAtMs":1000,"utilization":{"five_hour":{"utilization":5,"resets_at":"2026-11-12T16:50:00Z"}}},"#).is_none());
        assert!(codex_rpc(r#"{"id":1,"result":{"rateLimits":{"primary":{"usedPercent":5,"windowDurationMins":15,"resetsAt":9}}}}"#, 1).is_err());
    }

    #[test]
    fn automatic_reopen_keeps_agy_cache_until_explicit_refresh() {
        let mut limits = Limits::default();
        let job = limits.start(1000, true, (false, true), 0).unwrap();
        let snap = Snap {
            as_of: 1000,
            ..Snap::default()
        };
        limits.finish(
            Outcome {
                id: job.id,
                got: [None, None, Some((Ok(snap), Stamp::default()))],
                ..Outcome::default()
            },
            1000,
        );
        let job = limits.start(2000, false, (false, true), 0).unwrap();
        limits.finish(
            Outcome {
                id: job.id,
                ..Outcome::default()
            },
            2000,
        );
        assert_eq!(limits.rows[2], Some(Ok(snap)));
    }

    #[test]
    fn invalid_timestamps_and_percentages_are_unavailable() {
        for text in [
            "2026-02-29T01:02:03Z",
            "2026-01-01T01:02:03Zjunk",
            "2026-01-01T01:02:03+25:00",
            "2026-01-01T01:02:03",
            "2026-01-01T01:02:03.Z",
            "2026-01-01T01x02:03Z",
        ] {
            assert_eq!(parse_iso(text), None, "{text}");
        }
        for text in [
            r#"{"at":1,"h5":101,"h5_reset":5}"#,
            r#"{"at":1,"h5":-1,"h5_reset":5}"#,
            r#"{"at":1,"h5":1e999,"h5_reset":5}"#,
        ] {
            assert!(claude_file(text).is_none());
        }
        assert_eq!(rpc_reply(r#"{"id":1.5,"result":{}}"#, 1), None);
        assert_eq!(unescaped(r#"{"response":"cut"#, "response"), None);
    }

    #[test]
    fn nested_or_quoted_keys_do_not_supply_a_reading() {
        assert!(claude_file(r#"{"unrelated":{"at":1,"h5":99,"h5_reset":5}}"#).is_none());
        assert_eq!(
            codex_tail(
                r#"{"payload":{"type":"other","text":"token_count","rate_limits":{"primary":{"used_percent":99,"resets_at":5}}}}"#
            ),
            Err(NO_CODEX)
        );
        assert_eq!(
            agy_text(
                "Unknown\tWeekly Limit Remaining\t50%\t2026-11-16T20:09:00Z",
                1,
                1
            ),
            Err(NO_AGY)
        );
    }

    #[test]
    fn a_group_change_or_revoked_permission_discards_inflight_agy() {
        let mut limits = Limits::default();
        let job = limits.start(1000, true, (false, true), 0).unwrap();
        limits.configure((false, true), 1);
        limits.finish(
            Outcome {
                id: job.id,
                group: 0,
                got: [
                    None,
                    None,
                    Some((
                        Ok(Snap {
                            as_of: 1000,
                            h5: win(50, 9000),
                            wk: None,
                        }),
                        Stamp::default(),
                    )),
                ],
                ..Outcome::default()
            },
            1001,
        );
        assert_eq!(limits.rows[2], Some(Err(ASK_AGY)));
        limits.configure((false, false), 1);
        assert_eq!(limits.rows[2], Some(Err(OFF_AGY)));
    }

    #[test]
    fn null_codex_limits_keep_the_previous_good_reading_marked_failed() {
        let mut limits = Limits::default();
        let job = limits.start(1000, false, (false, false), 0).unwrap();
        limits.finish(
            Outcome {
                id: job.id,
                group: 0,
                got: [None, Some((Ok(Snap::default()), Stamp::default())), None],
                ..Outcome::default()
            },
            1000,
        );
        let job = limits.start(2000, false, (false, false), 0).unwrap();
        limits.finish(
            Outcome {
                id: job.id,
                group: 0,
                got: [None, Some((Err(NO_CODEX), Stamp::default())), None],
                ..Outcome::default()
            },
            2000,
        );
        assert_eq!(limits.rows[1], Some(Ok(Snap::default())));
        assert!(limits.failed[1]);
        // A local miss while permission remains off still keeps the reading.
        let job = limits.start(3000, false, (false, false), 0).unwrap();
        limits.finish(
            Outcome {
                id: job.id,
                got: [None, Some((Err(OFF_CODEX), Stamp::default())), None],
                ..Outcome::default()
            },
            3000,
        );
        assert_eq!(limits.rows[1], Some(Ok(Snap::default())));
        assert!(limits.failed[1]);
        // An explicit revocation clears the kept reading immediately.
        limits.configure((true, false), 0);
        limits.configure((false, false), 0);
        assert_eq!(limits.rows[1], Some(Err(OFF_CODEX)));
        assert!(!limits.failed[1]);
    }

    #[test]
    fn iso_times_with_zones_and_fractions() {
        assert_eq!(parse_iso("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso("1970-01-02T00:00:00+00:00"), Some(86_400));
        assert_eq!(parse_iso("1970-01-01T02:00:00.123+02:00"), Some(0));
        assert_eq!(parse_iso("1970-01-01T00:00:00-01:30"), Some(5400));
        assert_eq!(parse_iso("2026-11-12T16:50:00+00:00"), Some(1_794_502_200));
        assert_eq!(parse_iso("2026-13-12T16:50:00Z"), None);
        assert_eq!(parse_iso("garbage"), None);
    }

    #[test]
    fn the_claude_cache_is_found_among_other_keys() {
        let text = r#"{"a":{"utilization":7},"oauthAccount":"{x}","cachedUsageUtilization":{"fetchedAtMs":1794502000000,"accountUuid":"REDACTED","utilization":{"five_hour":{"utilization":48.4,"resets_at":"2026-11-12T16:50:00+00:00"},"seven_day":{"utilization":48,"resets_at":"2026-11-15T07:00:00+00:00"},"limits":[{"kind":"session","percent":48}]}},"z":1}"#;
        let snap = claude_cache(text).unwrap();
        assert_eq!(snap.as_of, 1_794_502_000);
        assert_eq!(snap.h5, win(48, 1_794_502_200));
        assert_eq!(
            snap.wk,
            win(48, 1_794_502_200 + 2 * 86_400 + 14 * 3600 + 10 * 60)
        );
        // A missing window is hidden; no cache key or a null window is no data.
        let one = r#"{"cachedUsageUtilization":{"fetchedAtMs":5000,"utilization":{"five_hour":null,"seven_day":{"utilization":3,"resets_at":"2026-11-15T07:00:00Z"}}}}"#;
        let snap = claude_cache(one).unwrap();
        assert!(snap.h5.is_none() && snap.wk.is_some());
        assert!(claude_cache(r#"{"other":1}"#).is_none());
        assert!(
            claude_cache(
                r#"{"cachedUsageUtilization":{"fetchedAtMs":1,"utilization":{"five_hour":null}}}"#
            )
            .is_none()
        );
        // A cut file does not parse.
        assert!(claude_cache(&text[..120]).is_none());
    }

    #[test]
    fn the_statusline_file_and_the_newer_reading_win() {
        let file = r#"{"at":2000,"h5":12.5,"h5_reset":9000,"wk":null,"wk_reset":null}"#;
        let from_file = claude_file(file).unwrap();
        assert_eq!(
            (from_file.h5, from_file.wk, from_file.as_of),
            (win(13, 9000), None, 2000)
        );
        let cache = Snap {
            as_of: 1000,
            ..Snap::default()
        };
        assert_eq!(claude_best(Some(cache), Some(from_file)), Ok(from_file));
        let newer = Snap {
            as_of: 3000,
            ..cache
        };
        assert_eq!(claude_best(Some(newer), Some(from_file)), Ok(newer));
        assert_eq!(claude_best(None, None), Err(NO_CLAUDE));
        assert!(claude_file(r#"{"at":1}"#).is_none());
    }

    #[test]
    fn codex_reads_the_newest_token_count_only() {
        let good = r#"{"timestamp":"2026-11-12T10:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":33.0,"window_minutes":300,"resets_at":1794502200},"secondary":{"used_percent":63.2,"window_minutes":10080,"resets_at":1794700000},"plan_type":"plus"}}}"#;
        let snap = codex_tail(good).unwrap();
        assert_eq!(snap.h5, win(33, 1_794_502_200));
        assert_eq!(snap.wk, win(63, 1_794_700_000));
        assert_eq!(snap.as_of, parse_iso("2026-11-12T10:00:00Z").unwrap());
        // Pro: only a weekly window arrives as the primary.
        let weekly = r#"{"timestamp":"2026-11-12T10:00:00Z","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":5,"window_minutes":10080,"resets_at":99}}}}"#;
        let snap = codex_tail(weekly).unwrap();
        assert!(snap.h5.is_none() && snap.wk == win(5, 99));
        // A newer line with null limits hides the older good one.
        let null = r#"{"timestamp":"2026-11-12T11:00:00Z","payload":{"type":"token_count","rate_limits":{"primary":null,"secondary":null,"plan_type":null}}}"#;
        assert_eq!(codex_tail(&format!("{good}\n{null}\n")), Err(NO_CODEX));
        // Other lines after it do not matter; a log with no token_count has no data.
        assert!(codex_tail(&format!("{null}\n{good}\n{{\"type\":\"response_item\"}}\n")).is_ok());
        assert_eq!(codex_tail("{\"type\":\"x\"}\n"), Err(NO_CODEX));
    }

    #[test]
    fn the_codex_rpc_reply_is_found_by_its_id() {
        let out = "{\"id\":0,\"result\":{\"userAgent\":\"x\"}}\n{\"method\":\"note\"}\n{\"id\":1,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":25,\"windowDurationMins\":300,\"resetsAt\":1730947200},\"secondary\":{\"usedPercent\":60,\"windowDurationMins\":10080,\"resetsAt\":1731500000},\"planType\":\"plus\"},\"rateLimitsByLimitId\":{\"codex\":{\"primary\":{\"usedPercent\":99,\"windowDurationMins\":300,\"resetsAt\":1}}}}}\n";
        let snap = codex_rpc(out, 77).unwrap();
        assert_eq!(
            (snap.h5, snap.wk, snap.as_of),
            (win(25, 1_730_947_200), win(60, 1_731_500_000), 77)
        );
        assert_eq!(
            codex_rpc("{\"id\":1,\"error\":{\"message\":\"x\"}}\n", 1),
            Err(NO_CODEX)
        );
        assert_eq!(
            codex_rpc("{\"id\":10,\"result\":{\"rateLimits\":{}}}\n", 1),
            Err(NO_CODEX)
        );
        assert_eq!(codex_rpc("", 1), Err(NO_CODEX));
    }

    #[test]
    fn agy_lines_become_used_percentages_for_the_chosen_group() {
        let raw = "{\"status\":\"SUCCESS\",\"response\":\"Gemini Models\\tWeekly Limit Remaining\\t94%\\t2026-11-16T20:09:00Z\\nGemini Models\\tFive Hour Limit Remaining\\t100%\\t2026-11-12T20:05:00Z\\nClaude and GPT models\\tWeekly Limit Remaining\\t40%\\t2026-11-19T15:05:00Z\\nnoise line\\n\",\"command\":{\"data\":{\"groups\":[]}}}";
        let gemini = agy_text(raw, 0, 5).unwrap();
        assert_eq!(
            gemini.wk,
            win(6, parse_iso("2026-11-16T20:09:00Z").unwrap())
        );
        assert_eq!(
            gemini.h5,
            win(0, parse_iso("2026-11-12T20:05:00Z").unwrap())
        );
        let other = agy_text(raw, 1, 5).unwrap();
        assert_eq!((other.wk.map(|w| w.used), other.h5), (Some(60), None));
        // Drift (no tabs, no response) is unavailable, never a guess.
        assert_eq!(
            agy_text("{\"response\":\"Usage: 5 of 10\"}", 0, 1),
            Err(NO_AGY)
        );
        assert_eq!(agy_text("", 0, 1), Err(NO_AGY));
        // Plain text (no JSON envelope) works too.
        assert!(
            agy_text(
                "Gemini\tWeekly Limit Remaining\t10%\t2026-11-16T20:09:00Z\n",
                0,
                1
            )
            .is_ok()
        );
    }

    #[test]
    fn a_passed_reset_awaits_its_update_and_old_readings_show_their_age() {
        let at = clock(0);
        let rows = [
            Some(Ok(Snap {
                h5: win(80, T0 - 60),
                wk: win(30, T0 + 3 * 86_400),
                as_of: T0 - 600,
            })),
            Some(Ok(Snap {
                h5: None,
                wk: win(5, T0 + 86_400),
                as_of: T0 - 4000,
            })),
            Some(Err(OFF_AGY)),
        ];
        let v = view(&rows, Marks::default(), T0, &at);
        assert_eq!(v.rows[0].h5, Line::Wait, "never the old 80%");
        assert!(matches!(v.rows[0].wk, Line::Used { pct: 30, .. }));
        assert!(v.rows[0].caption.starts_with("as of "));
        assert_eq!(v.rows[1].h5, Line::Hidden);
        assert_eq!(v.rows[1].caption, "1 h ago");
        assert_eq!(v.rows[2].why, Some(OFF_AGY));
        assert_eq!(v.rows[2].caption, "Off");

        let marks = Marks {
            reading: [true, false, false],
            ..Marks::default()
        };
        let v = view(&[Some(Err(NO_CLAUDE)), None, None], marks, T0, &at);
        assert!(v.rows[0].caption.is_empty());
        assert_eq!(v.rows[0].why, Some(WAITING));
    }

    #[test]
    fn a_row_carries_the_used_percent_and_the_reset_time_in_local_time() {
        let reset = parse_iso("2026-11-12T16:50:00Z").unwrap();
        let now = reset - 3600;
        let weekly = parse_iso("2026-11-15T05:00:00Z").unwrap();
        let rows = [
            Some(Ok(Snap {
                h5: win(48, reset),
                wk: win(10, weekly),
                as_of: now - 120,
            })),
            None,
            None,
        ];
        let v = view(&rows, Marks::default(), now, &clock(120));
        assert_eq!(v.rows[0].caption, "as of 5:48 pm");
        assert_eq!(v.rows[2].why, Some(WAITING));
        assert_eq!(
            v.rows[0].h5,
            Line::Used {
                pct: 48,
                reset: "6:50 pm".into()
            }
        );
        assert_eq!(
            v.rows[0].wk,
            Line::Used {
                pct: 10,
                reset: "Sun 7:00 am".into()
            }
        );
    }

    #[test]
    fn noon_and_midnight_both_use_hour_twelve() {
        assert_eq!(time_label(0, 5), "12:05 am");
        assert_eq!(time_label(12, 0), "12:00 pm");
    }

    #[test]
    fn refresh_policy_reads_on_change_or_age_and_respects_the_cooldown() {
        let mut l = Limits::default();
        let job = l.start(1000, false, (false, false), 0).unwrap();
        assert!(job.due == [true; 3] && !job.manual);
        assert!(
            l.start(1001, true, (false, false), 0).is_none(),
            "one worker at a time"
        );
        let ok = Snap {
            as_of: 1000,
            ..Snap::default()
        };
        let stamp = Stamp { mtime: 5, size: 9 };
        let outcome = Outcome {
            id: job.id,
            group: 0,
            got: [
                Some((Ok(ok), stamp)),
                Some((Err(NO_CODEX), Stamp::default())),
                None,
            ],
            ..Outcome::default()
        };
        assert!(l.finish(outcome, 1000));
        assert!(
            !l.finish(
                Outcome {
                    id: job.id,
                    group: 0,
                    got: Default::default(),
                    ..Outcome::default()
                },
                1000
            ),
            "stale answer"
        );
        // Soon after: nothing aged out (agy never fetched is due once, so that row asks).
        let job = l.start(1100, false, (false, false), 0).unwrap();
        assert_eq!(job.due, [false, false, true]);
        assert_eq!(job.prev[0], stamp);
        l.finish(
            Outcome {
                id: job.id,
                group: 0,
                got: [None, None, Some((Err(OFF_AGY), Stamp::default()))],
                ..Outcome::default()
            },
            1100,
        );
        // Fresh cache: agy is not due until five minutes pass or the permission changes.
        assert_eq!(
            l.start(1200, false, (false, false), 0).unwrap().due,
            [false; 3]
        );
        l.finish(
            Outcome {
                id: 3,
                group: 0,
                got: Default::default(),
                ..Outcome::default()
            },
            1200,
        );
        assert!(
            l.start(1200 + AGY_SECS + 1, false, (false, false), 0)
                .unwrap()
                .due[2]
        );
        l.finish(
            Outcome {
                id: 4,
                group: 0,
                got: Default::default(),
                ..Outcome::default()
            },
            1500,
        );
        assert!(
            l.start(1501, false, (false, true), 0).unwrap().due[2],
            "permission changed"
        );
        l.finish(
            Outcome {
                id: 5,
                group: 0,
                got: Default::default(),
                ..Outcome::default()
            },
            1501,
        );
        // Manual refresh waits out its cooldown.
        assert!(l.start(2000, true, (false, true), 0).is_some());
        l.finish(
            Outcome {
                id: 6,
                group: 0,
                got: Default::default(),
                ..Outcome::default()
            },
            2000,
        );
        assert!(
            l.start(2000 + COOLDOWN_SECS - 1, true, (false, true), 0)
                .is_none()
        );
        assert!(
            l.start(2000 + COOLDOWN_SECS, true, (false, true), 0)
                .is_some()
        );
    }

    #[test]
    fn a_failed_read_keeps_the_last_good_numbers() {
        let mut l = Limits::default();
        let job = l.start(10, false, (false, false), 0).unwrap();
        let ok = Snap {
            as_of: 10,
            h5: win(1, 99),
            wk: None,
        };
        l.finish(
            Outcome {
                id: job.id,
                group: 0,
                got: [Some((Ok(ok), Stamp::default())), None, None],
                ..Outcome::default()
            },
            10,
        );
        let job = l.start(5000, false, (false, false), 0).unwrap();
        l.finish(
            Outcome {
                id: job.id,
                group: 0,
                got: [Some((Err(NO_CLAUDE), Stamp::default())), None, None],
                ..Outcome::default()
            },
            5000,
        );
        assert_eq!(l.rows[0], Some(Ok(ok)));
        assert!(l.failed[0], "the caption says the refresh failed");
    }

    #[test]
    fn the_popup_lists_each_tool_then_its_windows_then_refresh() {
        let row = |name, h5, wk, why: Option<&'static str>| RowView {
            name,
            h5,
            wk,
            caption: if why.is_none() {
                "as of 4:56 pm".into()
            } else {
                "Off".into()
            },
            why,
        };
        let view = View {
            rows: vec![
                row(
                    "Claude",
                    Line::Used {
                        pct: 42,
                        reset: "6:00 pm".into(),
                    },
                    Line::Wait,
                    None,
                ),
                row("Codex", Line::Hidden, Line::Hidden, Some(OFF_CODEX)),
            ],
            busy: false,
            too_soon: false,
        };
        assert_eq!(
            popup_rows(&view),
            [
                (Row::Head, "Claude\tas of 4:56 pm".to_owned()),
                (Row::Bar(42), "5h, resets 6:00 pm".to_owned()),
                (Row::Wait, "Week, awaiting update".to_owned()),
                (Row::Head, "Codex\tOff".to_owned()),
                (Row::Note, OFF_CODEX.to_owned()),
                (Row::Refresh(false), "Refresh".to_owned()),
            ]
        );
        let busy = View { busy: true, ..view };
        assert_eq!(
            popup_rows(&busy).last(),
            Some(&(Row::Refresh(true), "Reading...".to_owned()))
        );
    }

    #[test]
    fn a_refresh_pressed_again_too_soon_is_answered_until_the_next_read() {
        let mut l = Limits::default();
        let says = |l: &Limits| {
            let view = view(&l.rows, l.marks(), 1000, &clock(0));
            popup_rows(&view).pop().unwrap().1
        };
        let job = l.start(1000, true, (true, true), 0).unwrap();
        answer(&mut l, job.id, false, [None, None, None], 1002);
        assert_eq!(says(&l), "Refresh");
        let rev = l.rev;
        assert!(l.start(1010, true, (true, true), 0).is_none());
        assert_eq!(says(&l), "Checked just now");
        assert_ne!(l.rev, rev, "the open card is redrawn");
        // It still works once the wait is over, and a card opened again starts afresh.
        l.start(1000 + COOLDOWN_SECS, true, (true, true), 0)
            .unwrap();
        assert_eq!(says(&l), WAITING);
        let mut l = Limits::default();
        let job = l.start(1000, true, (true, true), 0).unwrap();
        answer(&mut l, job.id, false, [None, None, None], 1002);
        l.start(1010, true, (true, true), 0);
        l.drop_queued();
        assert_eq!(says(&l), "Refresh");
    }

    fn ok(as_of: i64) -> Snap {
        Snap {
            as_of,
            h5: win(10, as_of + 9000),
            wk: None,
        }
    }
    fn answer(limits: &mut Limits, id: u64, partial: bool, got: [Option<Reading>; 3], now: i64) {
        let got = got.map(|r| r.map(|r| (r, Stamp::default())));
        limits.finish(
            Outcome {
                id,
                got,
                partial,
                ..Outcome::default()
            },
            now,
        );
    }

    #[test]
    fn captions_say_reading_failed_off_and_age_per_tool() {
        let at = clock(0);
        let rows = [
            Some(Ok(ok(T0 - 120))),
            Some(Ok(ok(T0 - 1380))),
            Some(Ok(ok(T0 - 60))),
        ];
        let marks = Marks {
            failed: [false, true, false],
            reading: [false, false, true],
            busy: true,
            ..Marks::default()
        };
        let v = view(&rows, marks, T0, &at);
        assert!(v.rows[0].caption.starts_with("as of "));
        assert_eq!(v.rows[1].caption, "Failed, 23 min ago");
        assert_eq!(v.rows[2].caption, "Reading...");
        // Numbers are untouched in every state.
        assert!(matches!(v.rows[1].h5, Line::Used { pct: 10, .. }));
        let none = [Some(Err(NO_CODEX)), None, Some(Err(OFF_AGY))];
        let v = view(&none, Marks::default(), T0, &at);
        assert_eq!(v.rows[0].caption, "No reading");
        assert_eq!(v.rows[1].caption, "");
        assert_eq!(v.rows[2].caption, "Off");
    }

    #[test]
    fn per_tool_reading_follows_who_may_be_asked() {
        let mut l = Limits::default();
        l.start(1000, true, (true, true), 0).unwrap();
        assert_eq!(l.reading_now, [false, true, true]);
        let mut l = Limits::default();
        l.start(1000, true, (false, false), 0).unwrap();
        assert_eq!(l.reading_now, [false; 3], "never what Settings forbid");
        // A due passive read may ask Codex (the log can have nothing fresh), never Antigravity.
        let mut l = Limits::default();
        l.start(1000, false, (true, true), 0).unwrap();
        assert_eq!(l.reading_now, [false, true, false]);
    }

    #[test]
    fn each_tool_is_published_as_it_arrives() {
        let mut l = Limits::default();
        let job = l.start(1000, true, (true, true), 0).unwrap();
        answer(&mut l, job.id, true, [Some(Ok(ok(1000))), None, None], 1000);
        assert_eq!(l.rows[0], Some(Ok(ok(1000))));
        assert!(l.busy.is_some() && l.reading_now == [false, true, true]);
        answer(&mut l, job.id, true, [None, Some(Ok(ok(990))), None], 1001);
        assert_eq!(
            l.reading_now,
            [false, false, true],
            "only Antigravity still reads"
        );
        answer(&mut l, job.id, false, [None, None, Some(Err(NO_AGY))], 1008);
        assert!(l.busy.is_none() && !l.refresh_busy());
        assert_eq!(l.reading_now, [false; 3]);
        assert_eq!(l.rows[2], Some(Err(NO_AGY)));
    }

    #[test]
    fn a_cancelled_run_changes_nothing_and_frees_the_refresh() {
        let mut l = Limits::default();
        let job = l.start(1000, true, (true, false), 0).unwrap();
        answer(
            &mut l,
            job.id,
            false,
            [Some(Ok(ok(900))), Some(Ok(ok(900))), None],
            1000,
        );
        let job = l.start(2000, true, (true, false), 0).unwrap();
        let rev = l.rev;
        l.finish(
            Outcome {
                id: job.id,
                cancelled: true,
                ..Outcome::default()
            },
            2001,
        );
        assert_ne!(l.rev, rev);
        assert_eq!(l.failed, [false; 3], "cancelled is not failed");
        assert_eq!(l.rows[1], Some(Ok(ok(900))));
        assert!(l.busy.is_none() && !l.refresh_busy());
        assert!(
            l.start(2002, true, (true, false), 0).is_some(),
            "the cancelled click does not cost its cooldown"
        );
    }

    #[test]
    fn a_stale_run_is_ignored() {
        let mut l = Limits::default();
        let first = l.start(1000, false, (false, false), 0).unwrap();
        answer(&mut l, first.id, false, [None, None, None], 1000);
        let second = l.start(1001, false, (false, false), 0).unwrap();
        let late = Outcome {
            id: first.id,
            got: [Some((Ok(ok(5)), Stamp::default())), None, None],
            ..Outcome::default()
        };
        assert!(!l.finish(late, 1002));
        assert_eq!(l.rows[0], None);
        assert!(l.busy.is_some() && second.id != first.id);
    }

    #[test]
    fn a_refresh_during_a_passive_read_waits_for_it_once() {
        let mut l = Limits::default();
        let passive = l.start(1000, false, (true, true), 0).unwrap();
        assert!(l.start(1100, true, (true, true), 0).is_none());
        assert!(l.refresh_busy(), "the row shows it is waiting");
        assert!(l.start(1101, true, (true, true), 0).is_none());
        answer(&mut l, passive.id, false, [None, None, None], 1102);
        assert_eq!(l.take_waiting(), Some(true), "queued once");
        assert_eq!(l.take_waiting(), None);
        let manual = l.start(1103, true, (true, true), 0).unwrap();
        assert!(manual.manual && l.refresh_busy());
        // Inside the cooldown of a manual read nothing is queued.
        assert!(l.start(1110, true, (true, true), 0).is_none() && l.take_waiting().is_none());
    }

    #[test]
    fn a_closed_popup_drops_a_waiting_refresh_and_read() {
        let mut l = Limits::default();
        let job = l.start(1000, false, (false, false), 0).unwrap();
        l.start(1100, true, (false, false), 0);
        l.start(1101, false, (false, false), 0);
        l.drop_queued();
        assert!(!l.refresh_busy());
        answer(&mut l, job.id, false, [None, None, None], 1102);
        assert_eq!(l.take_waiting(), None, "nothing carries over");
    }

    #[test]
    fn a_reopen_waits_for_the_old_read_and_never_inherits_a_click() {
        let mut l = Limits::default();
        let old = l.start(1000, false, (true, true), 0).unwrap();
        l.start(1001, true, (true, true), 0); // a Refresh clicked in the popup that now closes
        l.drop_queued(); // the host drops it when the next popup opens
        assert!(
            l.start(1002, false, (true, true), 0).is_none(),
            "the old worker is still winding down"
        );
        assert!(!l.refresh_busy());
        assert_eq!(l.take_waiting(), None, "not while it runs");
        l.finish(
            Outcome {
                id: old.id,
                cancelled: true,
                ..Outcome::default()
            },
            1003,
        );
        assert_eq!(
            l.take_waiting(),
            Some(false),
            "the reopen's passive read, not a Refresh"
        );
        assert_eq!(l.take_waiting(), None);
        assert!(!l.start(1004, false, (true, true), 0).unwrap().manual);
    }

    #[test]
    fn new_settings_void_the_running_job_even_through_off_and_on_and_group_changes() {
        let mut l = Limits::default();
        let job = l.start(1000, false, (true, true), 0).unwrap();
        assert!(!l.configure((true, true), 0), "nothing changed");
        assert!(
            l.configure((true, false), 0),
            "Antigravity off: the host cancels the run"
        );
        assert!(l.configure((true, true), 0), "and on again");
        assert!(
            l.start(1001, false, (true, true), 0).is_none(),
            "one worker at a time"
        );
        answer(
            &mut l,
            job.id,
            true,
            [Some(Ok(ok(1000))), Some(Ok(ok(1000))), Some(Ok(ok(1000)))],
            1002,
        );
        assert_eq!(l.rows[..2], [None, None], "the old publications are void");
        assert_eq!(l.rows[2], Some(Err(ASK_AGY)));
        assert!(l.busy.is_some() && l.take_waiting().is_none());
        answer(&mut l, job.id, false, [None, None, None], 1003);
        assert_eq!(
            l.take_waiting(),
            Some(false),
            "a fresh read under the new settings"
        );
        let next = l.start(1004, false, (true, true), 0).unwrap();
        // A group change voids it too, even when the permissions come back unchanged.
        assert!(l.configure((true, true), 1));
        answer(
            &mut l,
            next.id,
            true,
            [Some(Ok(ok(1004))), None, None],
            1005,
        );
        assert_eq!(l.rows[0], None);
        answer(&mut l, next.id, false, [None, None, None], 1006);
        let last = l.start(1007, false, (true, true), 1).unwrap();
        answer(
            &mut l,
            last.id,
            false,
            [Some(Ok(ok(1007))), None, None],
            1007,
        );
        assert_eq!(
            l.rows[0],
            Some(Ok(ok(1007))),
            "a job started under the new settings counts"
        );
    }

    #[test]
    fn codex_is_due_by_its_reading_age_and_a_failed_attempt_backs_off() {
        let mut l = Limits::default();
        let read = |l: &mut Limits, now: i64, codex: Option<Reading>| {
            let job = l.start(now, false, (true, true), 0).unwrap();
            answer(l, job.id, false, [None, codex, None], now);
            job.due[1]
        };
        assert!(
            read(&mut l, 1000, Some(Ok(ok(160)))),
            "the first read; the log was 14 minutes old"
        );
        assert!(!read(&mut l, 1030, None), "14.5 minutes old is still fresh");
        assert!(
            read(&mut l, 1100, Some(Err(NO_CODEX))),
            "16 minutes old is due though it was fetched 100 s ago"
        );
        assert!(l.failed[1] && l.rows[1] == Some(Ok(ok(160))));
        assert!(!read(&mut l, 1200, None), "a failed attempt backs off");
        assert!(!read(&mut l, 1100 + STALE_SECS, None));
        let later = 1100 + STALE_SECS + 1;
        assert!(
            read(&mut l, later, Some(Ok(ok(later)))),
            "the backoff is over"
        );
        assert!(!read(&mut l, later + 60, None), "fresh again");
    }

    #[test]
    fn the_snippet_is_one_json_line_without_credentials() {
        assert!(
            !SNIPPET.contains('\n')
                && SNIPPET.contains("rate_limits")
                && SNIPPET.contains("claude-limits.json")
        );
        assert!(
            !SNIPPET.to_ascii_lowercase().contains("token") && !SNIPPET.contains(".credentials")
        );
    }
}
