//! Opens apps, files and settings pages through the shell, never on the host thread: the shell may wait for a
//! security check, a sleeping disk or an elevation prompt. Local opens run on short workers, at most `LOCAL` at once.
//! A path on a network drive has one worker of its own, so a dead share never blocks a local open.

use crate::{
    shelf_os::{Sta, is_local_file, is_network},
    window_model::Identity,
};
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicUsize, Ordering},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, PROPERTYKEY},
        System::Com::{CLSCTX_LOCAL_SERVER, CoAllowSetForegroundWindow, CoCreateInstance},
        UI::Shell::{
            AO_NONE, ApplicationActivationManager, IApplicationActivationManager,
            ILCreateFromPathW, ILFree, IShellItem2, SHCreateItemFromParsingName,
            SHCreateShellItemArrayFromIDLists,
        },
    },
    core::{GUID, HSTRING, Result, w},
};

const LOCAL: usize = 4;
/// Posted to the host when an open failed or was refused; it only wakes the loop.
const FAILED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 63;
const BUSY: &str = "Still busy. Try again.";
/// The line for an open that is neither an app nor named.
pub const COULD_NOT: &str = "Windows couldn't open that.";

/// What the notice says when an open fails.
#[derive(Clone)]
pub enum Failure {
    Say(&'static str),
    /// The dock's names of the targets that failed, in one line.
    Name,
}

/// One target for the shell.
#[derive(Clone, Default)]
pub struct Target {
    pub file: String,
    pub parameters: Option<String>,
    /// For `Failure::Name`.
    pub name: String,
    /// A file that must still be a plain one on a fixed or removable drive, looked at on the worker.
    pub check: Option<String>,
    /// Asks Windows for administrator rights first.
    pub admin: bool,
    /// Files for the app whose ID `file` is (`with_app`).
    pub files: Vec<String>,
}

impl Target {
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            ..Self::default()
        }
    }

    pub fn named(self, name: String) -> Self {
        Self { name, ..self }
    }

    /// Selects `path` in Explorer. `"` cannot occur in a path.
    pub fn reveal(path: &str) -> Self {
        Self {
            parameters: Some(format!("/select,\"{path}\"")),
            ..Self::new("explorer.exe")
        }
    }

    /// `reveal` for the dock's Open file location and a saved download: only a plain local file.
    pub fn reveal_local(path: &str) -> Self {
        Self {
            check: Some(path.to_owned()),
            ..Self::reveal(path)
        }
    }

    /// Opens `files` with the app `id`, an app ID the shell can start.
    pub fn with_app(id: &str, files: &[String]) -> Self {
        Self {
            files: files.to_vec(),
            ..Self::new(id)
        }
    }

    fn is_network(&self) -> bool {
        is_network(&self.file) || self.files.iter().any(|file| is_network(file))
    }
}

/// Workers of one kind: how many run now, and how many may.
struct Lane {
    running: AtomicUsize,
    limit: usize,
}
impl Lane {
    const fn new(limit: usize) -> Self {
        Self {
            running: AtomicUsize::new(0),
            limit,
        }
    }

    fn enter(&'static self) -> Option<Permit> {
        self.running
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |running| {
                (running < self.limit).then_some(running + 1)
            })
            .ok()
            .map(|_| Permit(self))
    }
}
struct Permit(&'static Lane);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::AcqRel);
    }
}

struct Launcher {
    local: Lane,
    network: Lane,
    /// Files being moved, copied or saved (`work`): a long one never holds up an open.
    files: Lane,
    /// Lines for the host, oldest first (`failures`).
    failed: Mutex<Vec<String>>,
}
static LAUNCHER: Launcher = Launcher::new();

impl Launcher {
    const fn new() -> Self {
        Self {
            local: Lane::new(LOCAL),
            network: Lane::new(1),
            files: Lane::new(LOCAL),
            failed: Mutex::new(Vec::new()),
        }
    }

    fn say(&self, line: String, host: u32) {
        self.failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line);
        crate::native_window::post_wake(host, FAILED);
    }

    /// Opens `targets` in order on one worker and returns at once; `open` is the shell call.
    fn start(
        &'static self,
        lane: &'static Lane,
        targets: Vec<Target>,
        failure: Failure,
        open: impl Fn(&Target) -> bool + Send + 'static,
    ) {
        if targets.is_empty() {
            return;
        }
        // SAFETY: a scalar thread id query.
        let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        let Some(permit) = lane.enter() else {
            return self.say(BUSY.to_owned(), host);
        };
        let spawned = std::thread::Builder::new()
            .name("roqa-open".into())
            .spawn(move || {
                let _permit = permit; // released when the worker ends; a failed spawn drops the closure
                let missed: Vec<String> = targets
                    .into_iter()
                    .filter(|target| !open(target))
                    .map(|target| target.name)
                    .collect();
                let line = match failure {
                    Failure::Say(line) => (!missed.is_empty()).then(|| line.to_owned()),
                    Failure::Name => crate::dock::launch_failure(&missed),
                };
                if let Some(line) = line {
                    eprintln!("Shell launch failed");
                    self.say(line, host);
                }
            });
        if spawned.is_err() {
            eprintln!("Shell launch worker unavailable");
            self.say(COULD_NOT.to_owned(), host);
        }
    }
}

/// Opens `target` on the user's activation; a failure is told later (`failures`).
pub fn open(target: Target, failure: Failure) {
    open_all(vec![target], failure);
}

/// `open` for a folder's members: one worker opens them in order, and one line names those that failed.
pub fn open_all(targets: Vec<Target>, failure: Failure) {
    let (network, local) = targets.into_iter().partition(Target::is_network);
    LAUNCHER.start(&LAUNCHER.local, local, failure.clone(), shell);
    LAUNCHER.start(&LAUNCHER.network, network, failure, shell);
}

/// Opens the program of app `identity` as administrator. Finding it reads the shell, so the worker does that too.
pub fn open_admin(identity: Identity) {
    let targets = vec![Target::default()];
    let failure = Failure::Say("This app can't open as administrator.");
    LAUNCHER.start(&LAUNCHER.local, targets, failure, move |_| {
        let Ok(_sta) = Sta::enter() else {
            return false;
        };
        crate::jump::program(&identity)
            .is_some_and(|program| crate::dock::shell(&program, None, true))
    });
}

/// Writes the licence notices to a file and opens it, both on the worker.
pub fn open_notices() {
    let targets = vec![Target::default()];
    LAUNCHER.start(&LAUNCHER.local, targets, Failure::Say(COULD_NOT), |_| {
        crate::store::default_path()
            .and_then(|store| crate::store::write_notices(&store).ok())
            .is_some_and(|file| shell(&Target::new(file.to_string_lossy())))
    });
}

/// Runs `job` (files moved, copied or saved) on a worker; `failure` is told later when it answers false.
pub fn work(failure: &'static str, job: impl Fn() -> bool + Send + 'static) {
    let once = vec![Target::default()];
    LAUNCHER.start(&LAUNCHER.files, once, Failure::Say(failure), move |_| job());
}

/// The lines of opens that failed or were refused since the last call.
pub fn failures() -> Vec<String> {
    std::mem::take(
        &mut *LAUNCHER
            .failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
    )
}

fn shell(target: &Target) -> bool {
    target.check.as_deref().is_none_or(is_local_file)
        && match Sta::enter() {
            Ok(_sta) if !target.files.is_empty() => open_with(&target.file, &target.files),
            Ok(_sta) => {
                crate::dock::shell(&target.file, target.parameters.as_deref(), target.admin)
            }
            Err(error) => {
                eprintln!("Shell launch COM initialization: {error}");
                false
            }
        }
}

/// `path` as one command-line argument: quoted, with a trailing backslash doubled so it cannot escape the closing
/// quote (a dropped drive root `E:\` would otherwise swallow the arguments after it).
pub fn quote_path(path: &str) -> String {
    let tail = if path.ends_with('\\') { "\\" } else { "" };
    format!("\"{path}{tail}\"")
}

/// `paths` as the arguments an app is started with.
pub fn quote_paths(paths: &[String]) -> String {
    let quoted: Vec<_> = paths.iter().map(|path| quote_path(path)).collect();
    quoted.join(" ")
}

/// Hands `files` to the app `id`. A packaged app (its ID holds a `!`) has no program to start with them.
fn open_with(id: &str, files: &[String]) -> bool {
    if id.contains('!') {
        return activate(id, files)
            .inspect_err(|error| eprintln!("Open with a packaged app: {error}"))
            .is_ok();
    }
    program(id)
        .is_some_and(|program| crate::dock::shell(&program, Some(&quote_paths(files)), false))
}

/// The program of the app `id`. Windows names none for File Explorer.
fn program(id: &str) -> Option<String> {
    if id == "Microsoft.Windows.Explorer" {
        return Some("explorer.exe".to_owned());
    }
    crate::jump::program(&crate::window_model::Identity::Application(id.to_owned()))
}

/// Windows' kind of an app: 1 is a Store app, 2 a desktop program in a package.
const KIND: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 14,
};

/// Starts the packaged app `id` with `files`. A desktop program in a package takes them as its arguments, like any program.
/// A Store app is given them by Windows, which refuses a kind of file the app does not name.
fn activate(id: &str, files: &[String]) -> Result<()> {
    // SAFETY: shell calls on this worker's apartment; every item list made here is freed once, after the array copied it.
    unsafe {
        let app: IShellItem2 =
            SHCreateItemFromParsingName(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None)?;
        let manager: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        // Without it the app may open behind; the files still open.
        let _ = CoAllowSetForegroundWindow(&manager, None);
        if app.GetInt32(&KIND)? != 1 {
            let arguments = HSTRING::from(quote_paths(files));
            manager.ActivateApplication(&HSTRING::from(id), &arguments, AO_NONE)?;
            return Ok(());
        }
        let lists: Vec<_> = files
            .iter()
            .map(|file| ILCreateFromPathW(&HSTRING::from(file)).cast_const())
            .collect();
        let items = if lists.iter().any(|list| list.is_null()) {
            Err(E_FAIL.into())
        } else {
            SHCreateShellItemArrayFromIDLists(&lists)
        };
        lists.iter().for_each(|list| ILFree(Some(*list)));
        manager.ActivateForFile(&HSTRING::from(id), &items?, w!("open"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc::{Receiver, Sender, channel},
        time::{Duration, Instant},
    };

    const WAIT: Duration = Duration::from_secs(5);

    fn launcher() -> &'static Launcher {
        Box::leak(Box::new(Launcher::new()))
    }

    fn lines(launcher: &Launcher, count: usize) -> Vec<String> {
        let start = Instant::now();
        loop {
            let failed = launcher.failed.lock().unwrap().clone();
            if failed.len() >= count {
                return failed;
            }
            assert!(start.elapsed() < WAIT, "a failure is told");
            std::thread::yield_now();
        }
    }

    /// An open that says it began and then hangs until its sender is dropped.
    fn stuck(began: &Sender<String>) -> (Sender<()>, impl Fn(&Target) -> bool + Send + 'static) {
        let (release, held): (_, Receiver<()>) = channel();
        let began = began.clone();
        (release, move |target: &Target| {
            began.send(target.file.clone()).unwrap();
            held.recv().is_err()
        })
    }

    #[test]
    fn a_stuck_share_never_holds_a_local_open() {
        let launcher = launcher();
        let (began, begins) = channel();
        let (_share, open) = stuck(&began);
        let share = vec![Target::new(r"\\srv\a.exe")];
        launcher.start(&launcher.network, share, Failure::Say(COULD_NOT), open);
        assert_eq!(begins.recv_timeout(WAIT).unwrap(), r"\\srv\a.exe");
        let (_local, open) = stuck(&began);
        launcher.start(
            &launcher.local,
            vec![Target::new("b.exe")],
            Failure::Say(COULD_NOT),
            open,
        );
        assert_eq!(begins.recv_timeout(WAIT).unwrap(), "b.exe");
        assert!(launcher.failed.lock().unwrap().is_empty());
    }

    #[test]
    fn a_fifth_open_is_refused_until_one_ends() {
        let launcher = launcher();
        let (began, begins) = channel();
        let mut held = Vec::new();
        for _ in 0..=LOCAL {
            let (release, open) = stuck(&began);
            held.push(release);
            let app = vec![Target::new("a.exe")];
            launcher.start(&launcher.local, app, Failure::Say(COULD_NOT), open);
        }
        for _ in 0..LOCAL {
            begins.recv_timeout(WAIT).unwrap();
        }
        assert_eq!(lines(launcher, 1), [BUSY]);
        held.clear();
        let start = Instant::now();
        while launcher.local.running.load(Ordering::Acquire) > 0 {
            assert!(start.elapsed() < WAIT, "an ended open frees its place");
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_failed_open_says_its_own_line() {
        let launcher = launcher();
        let fails = |target: &Target| target.file == "ok.exe";
        let members = ["ok.exe", "a.exe", "b.exe"]
            .map(|file| Target::new(file).named(file.to_owned()))
            .to_vec();
        launcher.start(&launcher.local, members, Failure::Name, fails);
        assert_eq!(lines(launcher, 1), ["Couldn't open a.exe and b.exe."]);
        launcher.start(
            &launcher.local,
            vec![Target::new("c.exe")],
            Failure::Say("That app can't open files."),
            fails,
        );
        assert_eq!(lines(launcher, 2)[1], "That app can't open files.");
    }

    #[test]
    fn a_dropped_path_is_one_argument_each() {
        assert_eq!(quote_path(r"C:\a b\c.txt"), r#""C:\a b\c.txt""#);
        assert_eq!(quote_path(r"E:\"), r#""E:\\""#);
        let paths = [r"C:\a b.txt".to_owned(), r"E:\".to_owned()];
        assert_eq!(quote_paths(&paths), r#""C:\a b.txt" "E:\\""#);
    }

    #[test]
    fn files_on_a_share_never_take_a_local_place() {
        let files = [r"C:\a.txt".to_owned(), r"\\srv\share\b.txt".to_owned()];
        assert!(!Target::with_app("Brave", &files[..1]).is_network());
        assert!(Target::with_app("Brave", &files).is_network());
    }

    #[test]
    fn file_explorer_has_a_program_though_windows_names_none() {
        assert_eq!(
            program("Microsoft.Windows.Explorer").as_deref(),
            Some("explorer.exe")
        );
    }

    #[test]
    fn a_packaged_app_that_is_not_there_refuses_the_files() {
        let _sta = Sta::enter().unwrap();
        let file = std::env::current_exe().unwrap();
        let files = [file.to_string_lossy().into_owned()];
        assert!(!open_with("ROQA.NotInstalled_0000000000000!App", &files));
    }

    #[test]
    fn a_place_is_released_on_unwind() {
        let lane: &'static Lane = Box::leak(Box::new(Lane::new(1)));
        let permit = lane.enter().unwrap();
        assert!(lane.enter().is_none());
        drop(permit);
        let unwind = std::panic::catch_unwind(|| {
            let _permit = lane.enter().unwrap();
            panic!("test unwind");
        });
        assert!(unwind.is_err());
        assert!(lane.enter().is_some());
    }
}
