//! Coming back after a crash. The taskbar helper sees ROQA end and opens it again once the taskbar is back
//! (`taskbar::watch`); while no helper runs, the ROQA that fails does it itself. A quit, a kill from Task Manager and
//! a ROQA that keeps crashing stay closed.

use std::time::Duration;
use windows::Win32::{
    Foundation::{FILETIME, HANDLE},
    System::{
        SystemInformation::GetSystemTimeAsFileTime,
        Threading::{GetCurrentProcess, GetExitCodeProcess, GetProcessTimes},
    },
};

/// Exit code of a panic: the hook ends the process with it, so a crash is distinguishable from the startup failure
/// code 1.
pub const PANIC_EXIT: u32 = 70;
/// How the reopened ROQA is told: this word, then the id of a process it waits for (none: that one has ended).
pub const RETURNED: &str = "--returned";
/// What it asks once it is up (`power::Offer::Crashed`).
pub const NOTICE: &str = "ROQA stopped and came back\nWant to report it?";

/// Whether this run was opened by a crash.
pub fn returned() -> bool {
    std::env::args().nth(1).as_deref() == Some(RETURNED)
}

/// Whether ROQA opens again after it ended with `code`, `ran` after it started. One that crashes at once would only
/// crash again, and one that `returned` already has to last longer.
fn comes_back(code: u32, ran: Duration, returned: bool) -> bool {
    let crashed = code == PANIC_EXIT || (0xC000_0000..=0xC000_FFFF).contains(&code);
    crashed && ran >= Duration::from_secs(if returned { 600 } else { 60 })
}

/// How long ago `process` started; nothing when Windows does not say.
fn ran(process: HANDLE) -> Duration {
    let (mut start, mut rest) = (FILETIME::default(), [FILETIME::default(); 3]);
    let [exit, kernel, user] = &mut rest;
    // SAFETY: four live out pointers; the caller's handle may be queried.
    if unsafe { GetProcessTimes(process, &mut start, exit, kernel, user) }.is_err() {
        return Duration::ZERO;
    }
    // SAFETY: a scalar clock query.
    let now = unsafe { GetSystemTimeAsFileTime() };
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Duration::from_nanos(ticks(now).saturating_sub(ticks(start)).saturating_mul(100))
}

/// Whether the ROQA behind `process`, which has just ended, crashed and should open again.
pub fn ended_badly(process: HANDLE, returned: bool) -> bool {
    let mut code = 0;
    // SAFETY: a live out pointer; the caller's handle may be queried.
    unsafe { GetExitCodeProcess(process, &mut code) }.is_ok()
        && comes_back(code, ran(process), returned)
}

/// Opens ROQA again; it waits for the process `after` to end first.
pub fn reopen(after: Option<u32>) {
    let opened = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg(RETURNED)
            .args(after.map(|id| id.to_string()))
            .spawn()
    });
    if let Err(error) = opened {
        eprintln!("Reopen: {error}");
    }
}

/// The last act of a ROQA that failed: with no taskbar helper to open it again, it asks for that itself.
pub fn come_back() {
    // SAFETY: the pseudo handle needs no close.
    let own = unsafe { GetCurrentProcess() };
    if !crate::taskbar::hidden() && comes_back(PANIC_EXIT, ran(own), returned()) {
        reopen(Some(std::process::id()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_crash_brings_roqa_back_and_not_over_and_over() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        for (code, ran, returned, back) in [
            (PANIC_EXIT, 5, false, true),
            (0xC000_0005, 5, false, true), // access violation
            (0xC000_0409, 5, false, true), // fail fast
            (0, 5, false, false),          // Quit
            (1, 5, false, false),          // Task Manager, or a failed start
            (u32::MAX, 5, false, false),   // Stop-Process
            (PANIC_EXIT, 0, false, false), // at once
            (PANIC_EXIT, 5, true, false),  // again, soon after it came back
            (PANIC_EXIT, 10, true, true),
        ] {
            assert_eq!(
                comes_back(code, minutes(ran), returned),
                back,
                "{code:#x} after {ran} min, returned: {returned}"
            );
        }
    }

    #[test]
    fn a_running_process_says_how_long_it_ran() {
        // SAFETY: the pseudo handle needs no close.
        let ran = ran(unsafe { GetCurrentProcess() });
        assert!(ran > Duration::ZERO && ran < Duration::from_secs(24 * 3600));
    }
}
