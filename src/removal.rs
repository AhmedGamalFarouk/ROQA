//! Remove ROQA (`cook/design/remove-roqa.md`): which steps apply on this PC, their review and result lines, and the
//! one short worker that undoes them. The taskbar and the quit are the host's, on its own thread.
use crate::agent_hooks::{self, AGENTS, Status};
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

/// The review: one line per step, then the quit and the exe lines.
pub fn review(steps: &[Step], delete: bool) -> String {
    let mut lines: Vec<String> = steps
        .iter()
        .map(|step| match step {
            Step::Hooks(i) => format!("Undo {} hooks.", AGENTS[*i].label),
            Step::Startup => "Stop starting with Windows.".into(),
            Step::Shortcut => "Remove the Start menu shortcut.".into(),
            Step::Taskbar => "Show the Windows taskbar.".into(),
            Step::Settings if delete => "Delete your settings and pins.".into(),
            Step::Settings => "Keep your settings and pins.".into(),
        })
        .collect();
    lines.extend(["Quit ROQA.".into(), "Then delete roqa.exe yourself.".into()]);
    lines.join("\n")
}

/// The result: one line per step in the same order, done or not, then that ROQA still runs.
pub fn results(done: &[(Step, bool)], delete: bool) -> String {
    let mut lines: Vec<String> = done
        .iter()
        .map(|&(step, ok)| match (step, ok) {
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
        })
        .collect();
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
}

/// Runs `steps` in order and says which finished. Every step runs even after one fails. The taskbar is the host's:
/// it reads done here and is put back on the host thread.
pub fn run(steps: &[Step], at: &Places) -> Vec<(Step, bool)> {
    steps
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
                Step::Settings if at.delete => at.store.as_deref().is_some_and(|dir| {
                    matches!(std::fs::remove_dir_all(dir), Ok(())) || !dir.exists()
                }),
                Step::Settings => true,
            };
            (step, ok)
        })
        .collect()
}

/// The worker: the steps, then Explorer at roqa.exe when every one finished. Results come back on the
/// backup jobs' wake.
pub struct Job(crate::chan::Receiver<Vec<(Step, bool)>>);
impl Job {
    pub fn start(steps: Vec<Step>, at: Places) -> std::io::Result<Self> {
        let (sender, receiver) = crate::chan::channel(1);
        // SAFETY: scalar identity of the host, which has a message queue.
        let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        std::thread::Builder::new()
            .name("roqa-remove".into())
            .spawn(move || {
                let done = run(&steps, &at);
                if done.iter().all(|&(_, ok)| ok) {
                    // Waits for the launch so it is not cut short when ROQA quits right after.
                    let select = format!("/select,\"{}\"", at.exe.display());
                    crate::dock::shell("explorer.exe", Some(&select), true);
                }
                let _ = sender.send(done);
                if !crate::native_window::post_wake(host, crate::shelf_os::PICKED) {
                    eprintln!("Removal wake failed");
                }
            })?;
        Ok(Self(receiver))
    }
    /// The results once the worker finished; a worker that died reads as every step failed.
    pub fn take(&self, steps: &[Step]) -> Option<Vec<(Step, bool)>> {
        match self.0.try_recv() {
            Ok(done) => Some(done),
            Err(crate::chan::TryRecvError::Empty) => None,
            Err(crate::chan::TryRecvError::Disconnected) => {
                Some(steps.iter().map(|&s| (s, false)).collect())
            }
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
        };
        let todo = steps(Some(&home), true, false, false);
        let done = run(&todo, &at);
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
            results(&done, false),
            "Claude Code hooks undone.\nCouldn't turn startup off.\nSettings and pins kept.\nROQA is still running."
        );
        at.delete = true;
        assert_eq!(run(&[Step::Settings], &at), [(Step::Settings, true)]);
        assert!(!store.exists());
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn review_lines_follow_the_switch() {
        let todo = [Step::Hooks(7), Step::Taskbar, Step::Settings];
        assert_eq!(
            review(&todo, false),
            "Undo Claude Code questions hooks.\nShow the Windows taskbar.\nKeep your settings and pins.\nQuit ROQA.\nThen delete roqa.exe yourself."
        );
        assert!(review(&todo, true).contains("Delete your settings and pins."));
    }
}
