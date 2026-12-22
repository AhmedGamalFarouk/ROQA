//! Remove ROQA (`cook/design/remove-roqa.md`): which steps apply on this PC, their review and result lines, and the
//! one short worker that undoes them. The taskbar and the quit are the host's, on its own thread.
use crate::agent_hooks::{self, AGENTS, Status};
use crate::store::kept;
use crate::tracking::History;
use std::path::{Path, PathBuf};

/// One thing ROQA undoes, in the order it undoes them: outside ROQA first, its own folder last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The hooks of `AGENTS[i]`.
    Hooks(usize),
    Startup,
    Shortcut,
    Taskbar,
    Settings,
}

/// What applies here. A step that does not apply is not listed; Settings always is.
pub fn steps(home: Option<&Path>, startup: bool, shortcut: bool, taskbar: bool) -> Vec<Step> {
    let hooks = (0..AGENTS.len()).filter(|&i| {
        home.is_some_and(|home| agent_hooks::status(&AGENTS[i], home) == Status::Added)
    });
    hooks
        .map(Step::Hooks)
        .chain(startup.then_some(Step::Startup))
        .chain(shortcut.then_some(Step::Shortcut))
        .chain(taskbar.then_some(Step::Taskbar))
        .chain([Step::Settings])
        .collect()
}

/// The steps for this PC and these settings.
pub fn here(autostart: bool, hide_taskbar: bool) -> Vec<Step> {
    steps(
        agent_hooks::home().as_deref(),
        autostart || crate::system_os::autostart_present(),
        crate::system_os::own_start_shortcut().is_some(),
        hide_taskbar,
    )
}

/// The review: one line per step, then the quit and the exe lines. With prayer `history` on this PC, the lines name it.
pub fn review(steps: &[Step], delete: bool, history: bool) -> String {
    let first = (delete && history).then(|| "Delete your prayer history.".to_owned());
    let mut lines: Vec<String> = first
        .into_iter()
        .chain(steps.iter().map(|step| match step {
            Step::Hooks(i) => format!("Undo {} hooks.", AGENTS[*i].label),
            Step::Startup => "Stop starting with Windows.".into(),
            Step::Shortcut => "Remove the Start menu shortcut.".into(),
            Step::Taskbar => "Show the Windows taskbar.".into(),
            Step::Settings if delete => "Delete your settings and pins.".into(),
            Step::Settings if history => "Keep settings, pins and prayer history.".into(),
            Step::Settings => "Keep your settings and pins.".into(),
        }))
        .collect();
    lines.extend(["Quit ROQA.".into(), "Then delete roqa.exe yourself.".into()]);
    lines.join("\n")
}

/// The result: the kept copies of the prayer record and where they are (`None`: they could not be made), one line per
/// step in the same order, done or not, then that ROQA still runs.
pub fn results(done: &[(Step, bool)], delete: bool, copies: Option<&[PathBuf]>) -> String {
    let mut lines: Vec<String> = match copies {
        None => vec!["Couldn't save a copy.".into()],
        Some([]) => Vec::new(),
        Some(paths) => ["A copy was kept.".into()]
            .into_iter()
            .chain(paths.iter().map(|path| path.display().to_string()))
            .collect(),
    };
    if copies.is_none() && !done.iter().any(|&(_, ok)| ok) {
        lines.extend([
            "Nothing was removed.".into(),
            "ROQA is still running.".into(),
        ]);
        return lines.join("\n");
    }
    if copies.is_some_and(|paths| !paths.is_empty()) && done.contains(&(Step::Settings, true)) {
        lines.push("Prayer history cleared.".into());
    }
    lines.extend(done.iter().map(|&(step, ok)| match (step, ok) {
        (Step::Hooks(i), true) => format!("{} hooks undone.", AGENTS[i].label),
        (Step::Hooks(i), false) => format!("Couldn't undo {} hooks.", AGENTS[i].label),
        (Step::Startup, true) => "Startup off.".into(),
        (Step::Startup, false) => "Couldn't turn startup off.".into(),
        (Step::Shortcut, true) => "Start menu shortcut removed.".into(),
        (Step::Shortcut, false) => "Couldn't remove the shortcut.".into(),
        (Step::Taskbar, true) => "Taskbar is back.".into(),
        (Step::Taskbar, false) => "Taskbar still hidden.".into(),
        (Step::Settings, true) if delete => "Settings and pins deleted.".into(),
        (Step::Settings, true) => "Settings and pins kept.".into(),
        (Step::Settings, false) => "Couldn't delete your settings.".into(),
    }));
    lines.push("ROQA is still running.".into());
    lines.join("\n")
}

/// Where the worker acts; tests point every path at a scratch folder and stub the registry.
pub struct Places {
    pub home: Option<PathBuf>,
    pub exe: PathBuf,
    /// ROQA's settings folder, deleted only when `delete`.
    pub store: Option<PathBuf>,
    pub delete: bool,
    pub stamp: String,
    pub startup_off: fn() -> bool,
    /// The prayer record as ROQA knows it, and whether this run could read its file.
    pub history: History,
    pub trusted: bool,
    /// Where a copy of the record goes before `store` is deleted; the worker finds it.
    pub keep_in: Option<PathBuf>,
}

/// What a run did: each step, done or not, and the copies of the prayer record it made first (`None`: it could not,
/// so nothing ran).
pub struct Outcome {
    pub done: Vec<(Step, bool)>,
    pub copies: Option<Vec<PathBuf>>,
}

impl Outcome {
    /// No step ran.
    pub fn failed(steps: &[Step]) -> Self {
        Self {
            done: steps.iter().map(|&step| (step, false)).collect(),
            copies: Some(Vec::new()),
        }
    }
    /// Every step finished and there is no copy to tell about.
    pub fn finished(&self) -> bool {
        self.done.iter().all(|&(_, ok)| ok) && self.copies.as_ref().is_some_and(Vec::is_empty)
    }
}

/// Runs `steps` in order and says which finished. Deleting starts with a copy of the prayer record, and without one
/// nothing runs; after it every step runs even after one fails. The taskbar is the host's: it reads done here and is
/// put back on the host thread.
pub fn run(steps: &[Step], at: &Places) -> Outcome {
    let mut copies = Vec::new();
    if at.delete
        && steps.contains(&Step::Settings)
        && let Some(store) = &at.store
        && kept::any(store, &at.history, at.trusted)
    {
        let day = at.stamp.get(..8).unwrap_or(&at.stamp);
        let made = at
            .keep_in
            .as_deref()
            .ok_or(std::io::ErrorKind::NotFound.into())
            .and_then(|to| kept::rescue(store, &at.history, at.trusted, to, day));
        match made {
            Ok(made) => copies = made,
            Err(error) => {
                eprintln!("Prayer record copy: {error}");
                return Outcome {
                    copies: None,
                    ..Outcome::failed(steps)
                };
            }
        }
    }
    let done = steps
        .iter()
        .map(|&step| {
            let ok = match step {
                Step::Hooks(i) => at.home.as_deref().is_some_and(|home| {
                    agent_hooks::plan(&AGENTS[i], home, &at.exe, false)
                        .and_then(|plan| agent_hooks::apply(&plan, &at.stamp))
                        .is_ok()
                }),
                Step::Startup => (at.startup_off)(),
                Step::Shortcut => crate::system_os::remove_start_shortcut(),
                Step::Taskbar => true,
                Step::Settings if at.delete => {
                    at.store.as_deref().is_some_and(crate::store::delete_folder)
                }
                Step::Settings => true,
            };
            (step, ok)
        })
        .collect();
    Outcome {
        done,
        copies: Some(copies),
    }
}

/// Explorer at roqa.exe, which the person deletes. A process of its own, so nothing waits for the shell and it goes on
/// when ROQA quits right after.
pub fn show_exe(exe: &Path) {
    use std::os::windows::process::CommandExt;
    let Some(windows) = std::env::var_os("SystemRoot") else {
        return;
    };
    let shown = std::process::Command::new(Path::new(&windows).join("explorer.exe"))
        .raw_arg(format!("/select,\"{}\"", exe.display()))
        .spawn();
    if let Err(error) = shown {
        eprintln!("Explorer at roqa.exe: {error}");
    }
}

/// The worker: the steps, then Explorer at roqa.exe when every one finished and ROQA quits by itself (with a copy made
/// it stays to say where). Results come back on the backup jobs' wake.
pub struct Job(crate::chan::Receiver<Outcome>);
impl Job {
    pub fn start(steps: Vec<Step>, mut at: Places) -> std::io::Result<Self> {
        let (sender, receiver) = crate::chan::channel(1);
        // SAFETY: scalar identity of the host, which has a message queue.
        let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        std::thread::Builder::new()
            .name("roqa-remove".into())
            .spawn(move || {
                if at.delete {
                    at.keep_in = crate::system_os::lasting_folder();
                }
                let outcome = run(&steps, &at);
                if outcome.finished() {
                    show_exe(&at.exe);
                }
                let _ = sender.send(outcome);
                if !crate::native_window::post_wake(host, crate::shelf_os::PICKED) {
                    eprintln!("Removal wake failed");
                }
            })?;
        Ok(Self(receiver))
    }
    /// The results once the worker finished; a worker that died reads as every step failed.
    pub fn take(&self, steps: &[Step]) -> Option<Outcome> {
        match self.0.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(crate::chan::TryRecvError::Empty) => None,
            Err(crate::chan::TryRecvError::Disconnected) => Some(Outcome::failed(steps)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("roqa-remove-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lists_only_what_applies_in_order() {
        let home = scratch("list");
        assert_eq!(
            steps(Some(&home), false, false, false),
            [Step::Settings],
            "a PC ROQA never touched"
        );
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        let exe = Path::new("C:\\Apps\\roqa.exe");
        let plan = agent_hooks::plan(&AGENTS[0], &home, exe, true).unwrap();
        agent_hooks::apply(&plan, "t").unwrap();
        assert_eq!(
            steps(Some(&home), true, true, true),
            [
                Step::Hooks(0),
                Step::Startup,
                Step::Shortcut,
                Step::Taskbar,
                Step::Settings
            ]
        );
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn undoes_hooks_and_deletes_settings_only_when_asked() {
        let _writes = crate::store::Writes::alone();
        let home = scratch("run");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        let exe = PathBuf::from("C:\\Apps\\roqa.exe");
        let plan = agent_hooks::plan(&AGENTS[0], &home, &exe, true).unwrap();
        agent_hooks::apply(&plan, "t").unwrap();
        let store = home.join("ROQA");
        std::fs::create_dir_all(&store).unwrap();
        let mut at = Places {
            home: Some(home.clone()),
            exe,
            store: Some(store.clone()),
            delete: false,
            stamp: "t2".into(),
            startup_off: || false,
            history: History::default(),
            trusted: true,
            keep_in: None,
        };
        let todo = steps(Some(&home), true, false, false);
        let done = run(&todo, &at).done;
        assert_eq!(
            done,
            [
                (Step::Hooks(0), true),
                (Step::Startup, false),
                (Step::Settings, true)
            ]
        );
        assert_eq!(agent_hooks::status(&AGENTS[0], &home), Status::Ready);
        assert!(store.exists(), "kept by default");
        assert_eq!(
            results(&done, false, Some(&[])),
            "Claude Code hooks undone.\nCouldn't turn startup off.\nSettings and pins kept.\nROQA is still running."
        );
        at.delete = true;
        let outcome = run(&[Step::Settings], &at);
        assert_eq!(outcome.done, [(Step::Settings, true)]);
        assert!(outcome.finished(), "no prayers, so nothing to copy");
        assert!(!store.exists());
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_removal_copies_the_record_first_and_without_a_copy_removes_nothing() {
        let _writes = crate::store::Writes::alone();
        let home = scratch("copy");
        let store = home.join("ROQA");
        std::fs::create_dir_all(&store).unwrap();
        let record = |days| {
            let mut history = History::default();
            history.start(20_000);
            for day in 0..days {
                history.set(20_000 + day, 0, crate::tracking::State::OnTime);
            }
            history
        };
        // The file is one save behind what ROQA knows.
        let live = store.join("prayers.roqa");
        #[expect(clippy::disallowed_methods, reason = "a scratch file")]
        std::fs::write(&live, record(1).text()).unwrap();
        let mut at = Places {
            home: None,
            exe: PathBuf::new(),
            store: Some(store.clone()),
            delete: true,
            stamp: "20261222-101500".into(),
            startup_off: || panic!("ran without a copy"),
            history: record(2),
            trusted: true,
            // A file stands where the folder goes.
            keep_in: Some(live.clone()),
        };
        let steps = [Step::Startup, Step::Settings];
        for keep_in in [Some(live.clone()), None] {
            at.keep_in = keep_in;
            let outcome = run(&steps, &at);
            assert_eq!(outcome.copies, None);
            assert!(live.exists() && !outcome.finished());
            assert_eq!(
                results(&outcome.done, true, outcome.copies.as_deref()),
                "Couldn't save a copy.\nNothing was removed.\nROQA is still running."
            );
        }
        // A later try whose copy fails does not deny what an earlier one removed.
        assert_eq!(
            results(
                &[(Step::Startup, true), (Step::Settings, false)],
                true,
                None
            ),
            "Couldn't save a copy.\nStartup off.\nCouldn't delete your settings.\nROQA is still running."
        );
        at.keep_in = Some(home.join("Documents"));
        at.startup_off = || true;
        let outcome = run(&steps, &at);
        let copies = outcome.copies.clone().unwrap();
        let copy = home.join(r"Documents\ROQA-prayers-20261222.roqa-prayers");
        assert_eq!(copies, std::slice::from_ref(&copy));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), record(2).text());
        assert!(!store.exists());
        assert!(!outcome.finished(), "it stays to say where the copy is");
        assert_eq!(
            results(&outcome.done, true, Some(&copies)),
            format!(
                "A copy was kept.\n{}\nPrayer history cleared.\nStartup off.\nSettings and pins deleted.\nROQA is still running.",
                copy.display()
            )
        );
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn review_lines_follow_the_switch() {
        let todo = [Step::Hooks(7), Step::Taskbar, Step::Settings];
        assert_eq!(
            review(&todo, false, false),
            "Undo Claude Code questions hooks.\nShow the Windows taskbar.\nKeep your settings and pins.\nQuit ROQA.\nThen delete roqa.exe yourself."
        );
        assert!(review(&todo, true, false).contains("Delete your settings and pins."));
        assert!(
            review(&todo, true, true)
                .starts_with("Delete your prayer history.\nUndo Claude Code questions hooks.\n")
        );
        assert!(review(&todo, false, true).contains("\nKeep settings, pins and prayer history.\n"));
    }
}
