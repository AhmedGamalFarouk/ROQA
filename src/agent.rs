//! AI agent status: what a coding agent reported with `roqa.exe agent <name> <state>` (working, needs you, done),
//! and the progress any script reports with `roqa.exe progress <name> <0-100|done>`. `roqa.exe notify "text"` shows one
//! line on the same pill; it, project reports and permission questions go to ROQA in memory.
//! The client drops one small file per remaining report in a spool folder and signals the resident process, which reads and
//! removes each (a name cannot travel in a named event). The tracker is pure: the host asks it for the pill text, the
//! eyes' state and the one deadline it must wake for.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Working,
    Needs,
    Done,
}
impl State {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "working" => Some(Self::Working),
            "needs" => Some(Self::Needs),
            "done" => Some(Self::Done),
            _ => None,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Needs => "needs",
            Self::Done => "done",
        }
    }
}

/// One line of the spool: an agent's state, or a script's progress in percent (100 is done).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// A state, and the project folder the agent runs in when its hook said.
    State(State, Option<String>),
    Percent(u8),
    /// A permission question: the hook's process id and the line to show.
    Ask(u32, String),
}

/// How long a permission question waits for a click, in seconds, before the agent's own prompt takes over.
pub const ASK_SECS: u64 = 30;

/// "0-100" or "done" as `roqa.exe progress` takes it.
pub fn percent(word: &str) -> Option<u8> {
    match word {
        "done" => Some(100),
        _ => word.parse().ok().filter(|p| *p <= 100),
    }
}

/// The progress pill's words: "Build 42%", "Build done".
pub fn progress_text(name: &str, percent: u8) -> String {
    let shown = title(name);
    if percent >= 100 {
        format!("{shown} done")
    } else {
        format!("{shown} {percent}%")
    }
}

/// How long a "needs you" or "done" shows on the eyes (the pill's notice lasts as long).
const SHOWN: Duration = Duration::from_secs(8);
/// A "working" report holds until the agent says otherwise; this ends one that never did (an interrupted run).
const STALE: Duration = Duration::from_secs(10 * 60);
/// Agents tracked at once; the least recent is dropped for a new one.
const MAX: usize = 8;
/// The longest agent name kept.
const NAME: usize = 24;
/// A spool file is one short line; a bigger one is not read.
const SPOOL_CAP: u64 = 4096;
/// Spool files read at once; the rest wait for the next call.
const SPOOL_FILES: usize = 64;

/// A name as typed: letters, digits, `-`, `_` and `.`, at most `NAME` characters.
pub fn clean(name: &str) -> Option<&str> {
    let ok = !name.is_empty()
        && name.len() <= NAME
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    ok.then_some(name)
}

/// The longest project folder name shown, in characters; a longer one is cut with an ellipsis.
const PROJECT: usize = 16;

/// Characters that can make a line read differently from what it is: control, hidden or bidirectional.
pub fn disguised(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

/// The project's name from a hook's working folder: its last folder, disguised characters left out, spaces
/// squeezed, at most `PROJECT` characters. The flag is false when something was left out. `None` when nothing is left.
pub fn folder(path: &str) -> Option<(String, bool)> {
    let last = path
        .split(['\\', '/'])
        .rfind(|part| !part.trim().is_empty())?;
    let kept: String = last.chars().filter(|c| !disguised(*c)).collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = kept == last;
    if kept.is_empty() {
        return None;
    }
    if kept.chars().count() <= PROJECT {
        return Some((kept, whole));
    }
    let cut: String = kept.chars().take(PROJECT - 1).collect();
    Some((format!("{}\u{2026}", cut.trim_end()), whole))
}

/// Who asks: "Claude", or "Claude in roqa" when the hook said its project.
pub fn who(name: &str, project: Option<&str>) -> String {
    match project {
        Some(project) => format!("{} in {project}", title(name)),
        None => title(name),
    }
}

/// The words the pill shows: "Codex needs you", "Gemini is done", "Claude needs you in roqa".
pub fn text(name: &str, project: Option<&str>, state: State) -> String {
    let shown = title(name);
    let said = match state {
        State::Working => format!("{shown} is working"),
        State::Needs => format!("{shown} needs you"),
        State::Done => format!("{shown} is done"),
    };
    match project {
        Some(project) => format!("{said} in {project}"),
        None => said,
    }
}

pub fn title(name: &str) -> String {
    // opencode spells its own name in lower case.
    if name == "opencode" {
        return name.to_owned();
    }
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

struct Entry {
    name: String,
    project: Option<String>,
    state: State,
    until: Instant,
}

#[derive(Default)]
pub struct Agents {
    /// Least recent first.
    list: Vec<Entry>,
}
impl Agents {
    /// Records a report, one entry per agent and project. Returns the pill text, or `None` for a repeated
    /// "working" (it only extends the hold).
    pub fn set(
        &mut self,
        name: &str,
        project: Option<&str>,
        state: State,
        now: Instant,
    ) -> Option<String> {
        let same = |e: &Entry| {
            e.name == name
                && match (e.project.as_deref(), project) {
                    (Some(old), Some(new)) => old.eq_ignore_ascii_case(new),
                    (None, None) => true,
                    _ => false,
                }
        };
        let quiet = self
            .list
            .iter()
            .any(|e| same(e) && e.state == state && state == State::Working && now < e.until);
        self.list.retain(|e| !same(e));
        if self.list.len() == MAX {
            self.list.remove(0);
        }
        let hold = if state == State::Working {
            STALE
        } else {
            SHOWN
        };
        self.list.push(Entry {
            name: name.to_owned(),
            project: project.map(str::to_owned),
            state,
            until: now + hold,
        });
        (!quiet).then(|| {
            let label = project.and_then(folder);
            text(name, label.as_ref().map(|(name, _)| name.as_str()), state)
        })
    }
    pub fn clear(&mut self) {
        self.list.clear();
    }
    /// Drops what ran out.
    pub fn prune(&mut self, now: Instant) {
        self.list.retain(|e| now < e.until);
    }
    /// What the eyes show: the most recent "needs you" or "done" still on show, else "working" while any agent
    /// works.
    pub fn state(&self, now: Instant) -> Option<State> {
        let live = || self.list.iter().filter(|e| now < e.until);
        live()
            .filter(|e| e.state != State::Working)
            .next_back()
            .or_else(|| live().find(|e| e.state == State::Working))
            .map(|e| e.state)
    }
    /// The one instant the host must wake for.
    pub fn deadline(&self) -> Option<Instant> {
        self.list.iter().map(|e| e.until).min()
    }
}

fn spool() -> Option<PathBuf> {
    let mut path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    path.push("ROQA");
    path.push("agent");
    Some(path)
}

/// Marks the `WM_COPYDATA` of `roqa.exe notify "text"`: the line travels in memory to the notch, never through a file.
pub const NOTIFY_TAG: usize = 0x524F_514E;
/// The longest notify line, in characters; a longer one is cut with an ellipsis.
pub const NOTIFY_CHARS: usize = 40;

/// The pill line of `roqa.exe notify "text"`: one line, control characters as spaces, at most `NOTIFY_CHARS`; none if
/// nothing is left.
pub fn notify_text(text: &str) -> Option<String> {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    if line.chars().count() <= NOTIFY_CHARS {
        return Some(line);
    }
    let cut: String = line.chars().take(NOTIFY_CHARS - 1).collect();
    Some(format!("{}\u{2026}", cut.trim_end()))
}

/// Marks the `WM_COPYDATA` of a permission question `id name text` from `roqa.exe agent ask`.
pub const ASK_TAG: usize = 0x524F_5141;
/// The longest question message read, in bytes.
pub const ASK_BYTES: usize = SPOOL_CAP as usize;

/// The client's half of `roqa.exe notify`: hands the line to the running ROQA in memory. Not running is not an error.
pub fn notify(text: &str) {
    if let Some(line) = notify_text(text) {
        send(NOTIFY_TAG, &line);
    }
}

/// Hands `line` to the running ROQA as `WM_COPYDATA`; true when it took it.
fn send(tag: usize, line: &str) -> bool {
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        System::DataExchange::COPYDATASTRUCT,
        UI::WindowsAndMessaging::{
            FindWindowW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
        },
    };
    let units: Vec<u16> = line.encode_utf16().collect();
    let data = COPYDATASTRUCT {
        dwData: tag,
        cbData: (units.len() * 2) as u32,
        lpData: units.as_ptr() as *mut _,
    };
    let mut taken = 0;
    // SAFETY: `data` and `units` outlive the synchronous send; Windows copies them into ROQA's process.
    unsafe {
        let Ok(surface) = FindWindowW(crate::native_window::CLASS, None) else {
            return false;
        };
        SendMessageTimeoutW(
            surface,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&data as *const COPYDATASTRUCT as isize),
            SMTO_ABORTIFHUNG,
            1000,
            Some(&mut taken),
        )
        .0 != 0
            && taken == 1
    }
}

/// Project reports travel only in memory. Allow the bounded hook input plus the name and state.
pub const PROJECT_TAG: usize = 0x524F_5150;
pub const PROJECT_BYTES: usize = 2 * (64 * 1024 + NAME + 16);

/// Questions and project reports received in memory and not yet read, oldest first (at most `MAX`; a later one is refused, never dropped).
static INBOX: Mutex<Vec<(String, Report)>> = Mutex::new(Vec::new());

/// The resident's half of a question or project report: queued for `take`; false when malformed or full.
pub fn receive_message(tag: usize, message: &str) -> bool {
    let mut inbox = INBOX.lock().unwrap_or_else(PoisonError::into_inner);
    let report = match tag {
        ASK_TAG => parse_ask(message),
        PROJECT_TAG => parse(message).filter(|(_, r)| matches!(r, Report::State(_, Some(_)))),
        _ => None,
    };
    match report {
        Some(item) if inbox.len() < MAX => {
            inbox.push(item);
            true
        }
        _ => false,
    }
}

/// The client's half: appends `name state` (or `name 42%`) for the resident process. Called
/// only after its event opened.
pub fn write(name: &str, report: Report) -> std::io::Result<()> {
    let word = match report {
        Report::State(state, None) => state.word().to_owned(),
        Report::State(state, Some(project)) => {
            send(PROJECT_TAG, &format!("{name} {} {project}", state.word()));
            return Ok(());
        }
        Report::Percent(percent) => format!("{percent}%"),
        // A question goes in memory (`send`), never to disk.
        Report::Ask(..) => return Ok(()),
    };
    append(&format!("{name} {word}\n"))
}

fn append(line: &str) -> std::io::Result<()> {
    append_in(&spool().ok_or(std::io::ErrorKind::NotFound)?, line)
}

/// One file per report, written under a `.tmp` name and then renamed, so the resident never reads half a report and
/// never deletes one that arrived while it was reading: a file it has listed is complete and is its alone.
// shortcut: a `.tmp` left by a hook killed mid-write stays (a few bytes); sweep old ones if that ever shows up.
#[expect(
    clippy::disallowed_methods,
    reason = "the spool is the agent hook's own one-file-per-report drop box, not the store"
)]
fn append_in(dir: &Path, line: &str) -> std::io::Result<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let name = format!(
        "{stamp:020}-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    );
    let tmp = dir.join(format!("{name}.tmp"));
    fs::write(&tmp, line)?;
    fs::rename(&tmp, dir.join(format!("{name}.txt")))
}

/// The resident half: the reports since the last call, oldest first. Anything unreadable is dropped. A batch is
/// bounded (`SPOOL_FILES`); when files are left it signals the Agent event again, so the next pass reads them.
pub fn take() -> Vec<(String, Report)> {
    let inbox = std::mem::take(&mut *INBOX.lock().unwrap_or_else(PoisonError::into_inner));
    let Some(dir) = spool() else {
        return inbox;
    };
    static STUCK: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    let mut stuck = STUCK.lock().unwrap_or_else(PoisonError::into_inner);
    let (reports, more) = take_in(&dir, &mut stuck);
    if more {
        let _ = crate::ipc::Command::Agent.signal();
    }
    inbox.into_iter().chain(reports).collect()
}

/// The reports of up to `SPOOL_FILES` files, and whether more files are waiting. Only that many names are listed.
/// A file that cannot be removed is read once and remembered in `stuck`: later drains skip it, so it neither
/// blocks the files behind it nor reports twice.
// shortcut: `stuck` grows with undeletable files until ROQA restarts; retry their removal if that ever matters.
fn take_in(dir: &Path, stuck: &mut BTreeSet<PathBuf>) -> (Vec<(String, Report)>, bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (Vec::new(), false);
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt") && !stuck.contains(path))
        .take(SPOOL_FILES + 1)
        .collect();
    // The names start with the time, so this is the order they were written in.
    // shortcut: the listing is the file system's order (NTFS lists by name); sort the whole spool if that changes.
    files.sort();
    // Every file taken now leaves the listing (removed or stuck), so each drain makes progress.
    let over = files.len() > SPOOL_FILES;
    let reports = files
        .into_iter()
        .take(SPOOL_FILES)
        .filter_map(|path| {
            let text = fs::metadata(&path)
                .ok()
                .filter(|meta| meta.len() <= SPOOL_CAP)
                .and_then(|_| fs::read_to_string(&path).ok());
            if fs::remove_file(&path).is_err() {
                stuck.insert(path);
            }
            text
        })
        .flat_map(|text| text.lines().filter_map(parse).collect::<Vec<_>>())
        .collect();
    (reports, over)
}

/// A question message `id name text`: `id` is the hook process, whose answer events the click will set.
fn parse_ask(message: &str) -> Option<(String, Report)> {
    let mut parts = message.trim_end().splitn(3, ' ');
    let id = parts.next()?.parse().ok()?;
    let name = clean(parts.next()?)?;
    let text = parts.next().filter(|text| !text.is_empty())?;
    Some((name.to_owned(), Report::Ask(id, text.to_owned())))
}

fn parse(line: &str) -> Option<(String, Report)> {
    let mut parts = line.trim().splitn(3, ' ');
    let (name, word, project) = (parts.next()?, parts.next()?, parts.next());
    let report = match word.strip_suffix('%') {
        Some(number) if project.is_none() => Report::Percent(percent(number)?),
        Some(_) => return None,
        None => Report::State(State::parse(word)?, project.map(str::to_owned)),
    };
    Some((clean(name)?.to_owned(), report))
}

/// The hook's stdin when an agent piped its JSON in (at most 64 KB), else empty. The read gives up after a second,
/// so a pipe its writer keeps open never holds the hook or its agent.
pub fn piped_input() -> String {
    use std::{io::Read, os::windows::io::AsRawHandle};
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{FILE_TYPE_PIPE, GetFileType},
    };
    // SAFETY: the process's own stdin handle, only asked for its type.
    if unsafe { GetFileType(HANDLE(std::io::stdin().as_raw_handle())) } != FILE_TYPE_PIPE {
        return String::new();
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut input = String::new();
        let _ = std::io::stdin().take(64 * 1024).read_to_string(&mut input);
        let _ = sender.send(input);
    });
    receiver
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default()
}

/// A question's shown line, from the hook's JSON: "Claude in roqa: Bash: git push" (or "Claude: Bash: git push"
/// without a `cwd`), whether Allow may show for it, and the project. A folder name with hidden characters makes it
/// not whole.
fn question(name: &str, input: &str) -> Option<(String, bool, Option<String>)> {
    let (line, whole) = crate::agent_hooks::permission_line(input)?;
    let project = crate::agent_hooks::project(input);
    let named = project.as_ref().is_none_or(|(_, whole)| *whole);
    let project = project.map(|(project, _)| project);
    let shown = format!("{}: {line}", who(name, project.as_deref()));
    Some((shown, whole && named, project))
}

/// The hook `roqa.exe agent ask <name>`: reads the permission question from stdin, shows it in the notch and waits
/// for the click, then prints Allow or Deny as the hook's answer. It prints nothing, so the agent asks as usual,
/// when ROQA is not running, the input is not a tool question or no click comes within `ASK_SECS`.
pub fn ask(name: &str) {
    use std::io::Read;
    use windows::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForMultipleObjects};
    let mut input = String::new();
    let _ = std::io::stdin().take(64 * 1024).read_to_string(&mut input);
    let Some(name) = clean(name) else {
        return;
    };
    let Some((line, whole, project)) = question(name, &input) else {
        return;
    };
    // Answer in the terminal: say so on the pill, and print nothing so the agent asks at once.
    let needs_you = || {
        let _ = crate::ipc::Command::Agent.signal_after(|| {
            let _ = write(name, Report::State(State::Needs, project.clone()));
        });
    };
    if !whole || !crate::graphics::ask_fits(&line) {
        needs_you();
        return;
    }
    let id = std::process::id();
    let Ok(events) = crate::ipc::answer_events(id) else {
        return needs_you();
    };
    let mut sent = false;
    let shown = crate::ipc::Command::Agent
        .signal_after(|| sent = send(ASK_TAG, &format!("{id} {name} {line}")));
    // A question ROQA never took cannot be answered: back to the terminal, and the pill says so.
    if shown.is_err() || !sent {
        return needs_you();
    }
    let handles = [events[0].0, events[1].0, events[2].0];
    // SAFETY: the handles stay open until this function returns.
    #[expect(
        clippy::disallowed_methods,
        reason = "the ask is a bounded wait on a worker for the user's answer"
    )]
    let woke = unsafe { WaitForMultipleObjects(&handles, false, (ASK_SECS * 1000) as u32) };
    let decision = match woke.0.wrapping_sub(WAIT_OBJECT_0.0) {
        0 => r#"{"behavior":"allow"}"#,
        1 => r#"{"behavior":"deny","message":"Denied from ROQA"}"#,
        // 2 is ROQA saying it cannot show the question: the terminal asks, and the pill says so.
        2 => return needs_you(),
        // Anything else is the wait running out.
        _ => return,
    };
    println!(
        r#"{{"hookSpecificOutput":{{"hookEventName":"PermissionRequest","decision":{decision}}}}}"#
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_use_the_agent_name() {
        assert_eq!(text("codex", None, State::Needs), "Codex needs you");
        assert_eq!(text("gemini", None, State::Done), "Gemini is done");
        assert_eq!(text("aider", None, State::Working), "Aider is working");
        assert_eq!(
            text("claude", Some("roqa"), State::Needs),
            "Claude needs you in roqa"
        );
    }

    #[test]
    fn a_question_names_its_project_when_the_hook_says() {
        let ask = |cwd: &str| {
            question(
                "claude",
                &format!(r#"{{{cwd}"tool_name":"Bash","tool_input":{{"command":"git push"}}}}"#),
            )
        };
        assert_eq!(
            ask(r#""cwd":"C:\\code\\roqa\\","#),
            Some((
                "Claude in roqa: Bash: git push".into(),
                true,
                Some("roqa".into())
            ))
        );
        assert_eq!(
            ask(""),
            Some(("Claude: Bash: git push".into(), true, None)),
            "no cwd: today's line"
        );
        let hidden = ask(r#""cwd":"C:\\x\\ro\u202eqa","#).unwrap();
        assert!(!hidden.1, "a disguised folder name gets no Allow");
        assert_eq!(
            folder("/home/me/my long project name").unwrap().0,
            "my long project\u{2026}"
        );
        assert_eq!(folder("C:\\"), Some(("C:".into(), true)));
        assert!(folder("\\ \\").is_none());
    }

    #[test]
    fn names_and_lines_are_checked() {
        assert!(clean("claude").is_some() && clean("my-agent_2.x").is_some());
        assert!(clean("").is_none() && clean("a b").is_none() && clean("a\"b").is_none());
        assert!(clean(&"x".repeat(NAME + 1)).is_none());
        let done = Some(("codex".into(), Report::State(State::Done, None)));
        assert_eq!(parse("codex done"), done);
        assert_eq!(parse("codex done\r"), done);
        assert!(parse("codex later").is_none() && parse("codex").is_none());
        assert_eq!(
            parse("claude needs my app\r"),
            Some((
                "claude".into(),
                Report::State(State::Needs, Some("my app".into()))
            ))
        );
        assert!(parse("build 40% x").is_none());
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test plants a half-written spool file"
    )]
    fn the_spool_keeps_every_report_in_order_and_skips_one_still_being_written() {
        let dir = std::env::temp_dir().join(format!("roqa-spool-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut stuck = BTreeSet::new();
        assert!(take_in(&dir, &mut stuck).0.is_empty(), "no folder yet");
        append_in(&dir, "codex working\n").unwrap();
        append_in(&dir, "build 40%\n").unwrap();
        fs::write(dir.join("0-1-1.tmp"), "codex done\n").unwrap();
        let first = take_in(&dir, &mut stuck);
        assert_eq!(
            first,
            (
                vec![
                    ("codex".into(), Report::State(State::Working, None)),
                    ("build".into(), Report::Percent(40)),
                ],
                false
            )
        );
        // A report written after the first drain began is not in it and not lost.
        append_in(&dir, "build 50%\n").unwrap();
        assert_eq!(
            take_in(&dir, &mut stuck),
            (vec![("build".into(), Report::Percent(50))], false)
        );
        assert!(take_in(&dir, &mut stuck).0.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_burst_over_one_batch_is_all_read_by_the_following_drains() {
        let dir = std::env::temp_dir().join(format!("roqa-burst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut stuck = BTreeSet::new();
        for step in 0..=SPOOL_FILES {
            append_in(&dir, &format!("build {}%\n", step % 100)).unwrap();
        }
        let (first, more) = take_in(&dir, &mut stuck);
        assert!(
            more && first.len() == SPOOL_FILES,
            "one batch, one file left"
        );
        let (rest, more) = take_in(&dir, &mut stuck);
        assert!(!more && rest == [("build".into(), Report::Percent(SPOOL_FILES as u8))]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test holds a spool file open so it cannot be removed"
    )]
    fn files_that_cannot_be_removed_neither_block_nor_repeat() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("roqa-stuck-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut stuck = BTreeSet::new();
        // A directory with a spool name is listed, read as nothing and cannot be removed as a file.
        for n in 0..SPOOL_FILES - 1 {
            fs::create_dir_all(dir.join(format!("{n:020}-1-1.txt"))).unwrap();
        }
        // A readable file whose removal is refused (opened without share-delete), then a valid report behind them.
        let held = dir.join(format!("{:020}-1-2.txt", SPOOL_FILES));
        fs::write(
            &held,
            "codex done
",
        )
        .unwrap();
        let _open = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&held)
            .unwrap();
        append_in(
            &dir,
            "build 50%
",
        )
        .unwrap();
        let (first, more) = take_in(&dir, &mut stuck);
        assert!(more, "the report behind a full batch is still waiting");
        assert_eq!(first, [("codex".into(), Report::State(State::Done, None))]);
        // The next drain skips the stuck names, reaches the new report and reads nothing twice.
        assert_eq!(
            take_in(&dir, &mut stuck),
            (vec![("build".into(), Report::Percent(50))], false)
        );
        assert_eq!(take_in(&dir, &mut stuck), (Vec::new(), false));
        drop(_open);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_question_line_carries_the_hook_and_the_words() {
        assert_eq!(
            parse_ask("4242 claude Bash: git push\r"),
            Some(("claude".into(), Report::Ask(4242, "Bash: git push".into())))
        );
        assert!(parse_ask("x claude Bash").is_none() && parse_ask("1 claude").is_none());
        assert!(parse_ask("1 bad!name text").is_none());
        // The spool never carries a question.
        assert!(parse("ask 1 claude Bash: git push").is_none());
    }

    #[test]
    fn questions_queue_in_memory_and_a_full_queue_refuses() {
        assert!(!receive_message(PROJECT_TAG, "codex done"));
        assert!(receive_message(PROJECT_TAG, r"cursor done D:\my work\App"));
        assert_eq!(
            INBOX.lock().unwrap().pop(),
            Some((
                "cursor".into(),
                Report::State(State::Done, Some(r"D:\my work\App".into()))
            ))
        );
        assert!(!receive_message(ASK_TAG, "x claude Bash: ls"));
        for id in 0..MAX as u32 {
            assert!(receive_message(ASK_TAG, &format!("{id} claude Bash: ls")));
        }
        assert!(
            !receive_message(ASK_TAG, "99 claude Bash: ls"),
            "full: the terminal asks"
        );
        let asks = std::mem::take(&mut *INBOX.lock().unwrap());
        assert_eq!(asks.len(), MAX);
        assert_eq!(
            asks[0],
            ("claude".into(), Report::Ask(0, "Bash: ls".into()))
        );
    }

    #[test]
    fn a_notify_line_is_one_short_line_or_nothing() {
        assert_eq!(notify_text("  Build\n done\t "), Some("Build done".into()));
        assert_eq!(notify_text(" \r\n "), None);
        let long = notify_text(&"word ".repeat(20)).unwrap();
        assert_eq!(long.chars().count(), NOTIFY_CHARS);
        assert!(long.ends_with("word\u{2026}"));
    }

    #[test]
    fn progress_takes_a_percent_or_done() {
        assert_eq!(percent("42"), Some(42));
        assert_eq!(percent("done"), Some(100));
        assert!(percent("101").is_none() && percent("-1").is_none() && percent("x").is_none());
        assert_eq!(progress_text("build", 42), "Build 42%");
        assert_eq!(progress_text("build", 100), "Build done");
        assert_eq!(
            parse("build 42%"),
            Some(("build".into(), Report::Percent(42)))
        );
        assert!(parse("build 142%").is_none());
    }

    #[test]
    fn the_most_recent_report_shows_and_working_holds_the_eyes() {
        let t0 = Instant::now();
        let mut agents = Agents::default();
        assert_eq!(
            agents.set("claude", None, State::Working, t0).as_deref(),
            Some("Claude is working")
        );
        assert!(
            agents.set("claude", None, State::Working, t0).is_none(),
            "a repeat is quiet"
        );
        agents.set("codex", None, State::Working, t0);
        assert_eq!(agents.state(t0), Some(State::Working));
        let t1 = t0 + Duration::from_secs(1);
        assert_eq!(
            agents.set("codex", None, State::Done, t1).as_deref(),
            Some("Codex is done")
        );
        assert_eq!(agents.state(t1), Some(State::Done));
        // The done report runs out; Claude still works.
        let t2 = t1 + SHOWN;
        agents.prune(t2);
        assert_eq!(agents.state(t2), Some(State::Working));
        assert_eq!(agents.deadline(), Some(t0 + STALE));
        agents.set("claude", None, State::Needs, t2);
        assert_eq!(agents.state(t2), Some(State::Needs));
        agents.set("claude", None, State::Done, t2);
        agents.prune(t2 + SHOWN);
        assert_eq!(agents.state(t2 + SHOWN), None);
        assert_eq!(agents.deadline(), None);
    }

    #[test]
    fn matching_folder_labels_keep_distinct_statuses_without_showing_paths() {
        let mut agents = Agents::default();
        let now = Instant::now();
        for path in [r"C:\first team\App", r"C:\second\App"] {
            let (name, Report::State(state, project)) =
                parse(&format!("codex working {path}")).unwrap()
            else {
                panic!("missing status");
            };
            assert_eq!(
                agents.set(&name, project.as_deref(), state, now).as_deref(),
                Some("Codex is working in App")
            );
        }
        assert!(
            agents
                .set("codex", Some(r"c:\FIRST TEAM\app"), State::Working, now)
                .is_none()
        );
        assert_eq!(agents.list.len(), 2);
    }

    #[test]
    fn two_projects_of_one_agent_keep_their_own_entries() {
        let t0 = Instant::now();
        let mut agents = Agents::default();
        agents.set("claude", Some("roqa"), State::Working, t0);
        agents.set("claude", Some("site"), State::Working, t0);
        assert!(
            agents
                .set("claude", Some("roqa"), State::Working, t0)
                .is_none(),
            "a repeat for the same project is quiet"
        );
        assert_eq!(
            agents
                .set("claude", Some("site"), State::Needs, t0)
                .as_deref(),
            Some("Claude needs you in site")
        );
        assert_eq!(agents.list.len(), 2, "the other project is not replaced");
        agents.set("claude", None, State::Done, t0);
        assert_eq!(agents.list.len(), 3);
    }

    #[test]
    fn a_working_report_that_never_ends_goes_stale() {
        let t0 = Instant::now();
        let mut agents = Agents::default();
        agents.set("claude", None, State::Working, t0);
        assert_eq!(agents.state(t0 + STALE), None);
        for n in 0..MAX + 3 {
            agents.set(&format!("a{n}"), None, State::Working, t0);
        }
        assert_eq!(agents.list.len(), MAX);
    }
}
