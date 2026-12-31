#![windows_subsystem = "windows"]

// Keep existing diagnostic stderr output; the fallback records only fixed context, never arguments.
macro_rules! eprintln {
    ($message:literal $(, $argument:expr)* $(,)?) => {{
        std::eprintln!($message $(, $argument)*);
        crate::error_log::record($message);
    }};
}
mod agent;
mod agent_hooks;
mod anchored;
mod ask_box;
mod audio;
mod backup;
mod backup_io;
mod brightness;
mod catalog_timing;
mod chan;
mod cities;
mod cities_os;
mod click_key;
mod clipboard;
mod clipboard_os;
mod clock;
mod companion;
mod crash;
mod device_battery;
mod dhikr;
mod diagnostics;
mod dialog;
mod dock;
mod dock_menu;
mod dock_pill;
mod dock_strip;
mod dock_touch;
mod dock_tuck;
mod downloads;
mod edge;
mod error_log;
mod eyes;
mod filing;
mod graphics;
mod handed;
mod handed_os;
mod host;
mod hotkeys;
mod icons;
mod ipc;
mod jump;
mod keys;
mod launch;
mod layout;
mod limits;
mod limits_os;
mod lyrics;
mod media;
mod mic;
mod motion;
mod mouse_sense;
mod native_window;
mod notch_keys;
mod ocr;
mod online_os;
mod picker_font;
mod pins;
mod places;
mod policy_config;
mod pomo;
mod power;
mod prayer;
mod prayer_os;
mod prayer_tab;
mod preview;
mod privacy;
mod problem;
mod quick;
mod remind;
mod removal;
mod routine;
mod settings;
mod settings_window;
mod shelf;
mod shelf_os;
mod shot_os;
mod shots;
mod sort;
mod stopwatch;
mod store;
mod sysbar;
mod system_os;
mod tabs;
mod taskbar;
mod text_settings;
mod theme;
mod timer;
mod toast;
mod topology;
mod tracking;
mod tray;
mod update;
mod water;
mod weather;
mod weather_os;
mod widgets;
mod window_catalog;
mod window_model;
mod window_source;

use windows::Win32::Foundation::E_INVALIDARG;
use windows::core::{Error, Result};

fn main() {
    error_log::install_panic_hook();
    if let Err(error) = run() {
        eprintln!("ROQA: {error}");
        error_log::startup_failure(error.code().0);
        if error_log::has_started() {
            crash::come_back();
        }
        std::process::exit(1);
    }
    tray::restart_if_asked();
}

fn run() -> Result<()> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => host::run(host::Probe::None, None).or_else(|error| {
            if reopens(&arguments, error.code().0) {
                // A resident that cannot be signalled is not proof of a way back: keep the plain refusal.
                ipc::Command::Reopen.signal().map_err(|_| error)
            } else {
                Err(error)
            }
        }),
        [command] if command == "--autostart" => host::run(host::Probe::None, None),
        #[cfg(debug_assertions)]
        [command] if command == "--probe-failure" => host::run(host::Probe::Initialization, None),
        #[cfg(debug_assertions)]
        [command] if command == "--probe-panic" => host::run(host::Probe::Callback, None),
        #[cfg(debug_assertions)]
        [command] if command == "--probe-device-loss" => host::run(host::Probe::DeviceLoss, None),
        [command, path] if command == "--diagnostics" => {
            host::run(host::Probe::None, Some(std::path::PathBuf::from(path)))
        }
        [command, previous @ ..]
            if previous.len() < 2
                && [update::UPDATED, crash::RETURNED].contains(&command.as_str()) =>
        {
            if let [pid] = previous
                && !pid.parse().is_ok_and(update::wait_for_previous)
            {
                return Err(Error::new(E_INVALIDARG, "Previous ROQA did not finish."));
            }
            if command == update::UPDATED {
                update::remove_old();
            }
            host::run(host::Probe::None, None)
        }
        [command] => ipc::Command::parse(command)?.signal(),
        [command, ask, name] if command == "agent" && ask == "ask" => {
            agent::ask(name);
            Ok(())
        }
        [command, name, state] if command == "agent" => {
            let (Some(name), Some(state)) = (agent::clean(name), agent::State::parse(state)) else {
                return Err(Error::new(
                    E_INVALIDARG,
                    "Use: agent <name> <working|needs|done>.",
                ));
            };
            // The project from the hook's JSON, when its agent piped one in.
            let project = agent_hooks::status_project(name, &agent::piped_input());
            // A hook runs whether or not ROQA does: not running is not an error.
            let _ = ipc::Command::Agent.signal_after(|| {
                let _ = agent::write(name, agent::Report::State(state, project));
            });
            Ok(())
        }
        [command, pid, state, returned @ ..] if command == "--taskbar" && returned.len() < 2 => {
            taskbar::watch(pid, state, !returned.is_empty())
        }
        [command, name, value] if command == "progress" => {
            let (Some(name), Some(percent)) = (agent::clean(name), agent::percent(value)) else {
                return Err(Error::new(
                    E_INVALIDARG,
                    "Use: progress <name> <0-100|done>.",
                ));
            };
            let _ = ipc::Command::Agent.signal_after(|| {
                let _ = agent::write(name, agent::Report::Percent(percent));
            });
            Ok(())
        }
        [command, words @ ..] if command == "notify" && !words.is_empty() => {
            agent::notify(&words.join(" "));
            Ok(())
        }
        _ => Err(Error::new(
            E_INVALIDARG,
            "Expected no argument or one control command.",
        )),
    }
}

/// Only a plain launch (Start, a shortcut, the exe) while ROQA runs opens its Settings; a sign-in start
/// (`--autostart`) and an update launch stay unattended and never take the focus.
fn reopens(arguments: &[String], code: i32) -> bool {
    arguments.is_empty() && code == error_log::ALREADY_RUNNING
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_intentional_second_launch_reopens_settings() {
        let running = error_log::ALREADY_RUNNING;
        assert!(reopens(&[], running));
        assert!(!reopens(&["--autostart".into()], running));
        assert!(!reopens(&["--updated".into()], running));
        assert!(!reopens(&[], running + 1));
    }
}
