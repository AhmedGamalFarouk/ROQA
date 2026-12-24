use super::{Desktop, TOPOLOGY_RETRIES, TOPOLOGY_RETRY, milliseconds_until};
use crate::{
    dock::Buttons,
    layout::{Bounds, DockStyle, SurfaceKind, dock_dpi, placement_styled},
    native_window::{self, NativeWindow},
    topology::{self, Monitor},
};
use std::{mem::size_of, time::Instant};
use windows::{
    Win32::{
        Foundation::{E_FAIL, RECT},
        System::Threading::INFINITE,
        UI::Shell::{
            ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
        },
    },
    core::{Error, Result, w},
};

/// A shell appbar reserves space for each dock independently of its painted window's lifetime.
pub(super) struct Reservation {
    device: String,
    window: NativeWindow,
    placed: Option<RECT>,
}

impl Reservation {
    fn new(monitor: &Monitor) -> Result<Self> {
        let window = NativeWindow::create_hidden(monitor.rect, w!("ROQA Dock Workspace"))?;
        let mut data = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: window.0,
            uCallbackMessage: native_window::DOCK_SPACE_CHANGED,
            ..Default::default()
        };
        if appbar(ABM_NEW, &mut data) == 0 {
            return Err(Error::new(E_FAIL, "Windows refused the dock reservation."));
        }
        Ok(Self {
            device: monitor.device.clone(),
            window,
            placed: None,
        })
    }

    fn place(&mut self, monitor: &Monitor, style: DockStyle, size: u16) -> Result<()> {
        let screen = monitor.rect;
        let dock = placement_styled(
            monitor.dock_room(style),
            dock_dpi(monitor.dpi, size),
            SurfaceKind::Dock,
            0,
            style,
            Buttons::default(),
        );
        let depth = monitor.work.y + monitor.work.height - dock.y;
        let mut data = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: self.window.0,
            uEdge: ABE_BOTTOM,
            rc: RECT {
                left: screen.x,
                top: screen.y,
                right: screen.x + screen.width,
                bottom: screen.y + screen.height,
            },
            ..Default::default()
        };
        // Windows accounts for the taskbar and other appbars. Query ignores this appbar's own strip.
        if appbar(ABM_QUERYPOS, &mut data) == 0 {
            return Err(Error::new(E_FAIL, "Couldn't read dock reservation bounds."));
        }
        data.rc.top = (data.rc.bottom - depth).max(monitor.work.y + 1);
        if data.rc.top >= data.rc.bottom || data.rc.left >= data.rc.right {
            return Err(Error::new(E_FAIL, "No room for a dock reservation."));
        }
        if self.placed == Some(data.rc) {
            return Ok(()); // ABM_SETPOS itself can notify other appbars.
        }
        if appbar(ABM_SETPOS, &mut data) == 0 {
            return Err(Error::new(E_FAIL, "Couldn't reserve space for the dock."));
        }
        self.placed = Some(data.rc);
        self.window.resize(Bounds {
            x: data.rc.left,
            y: data.rc.top,
            width: data.rc.right - data.rc.left,
            height: data.rc.bottom - data.rc.top,
        })
    }

    fn unreserved_work(&self, mut work: Bounds, screen: Bounds) -> Bounds {
        // Keep the dock at its original anchor when Windows reports its own reserved edge back.
        if let Some(placed) = self.placed
            && work.y + work.height == placed.top
        {
            work.height = placed.bottom.min(screen.y + screen.height) - work.y;
        }
        work
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        appbar(
            ABM_REMOVE,
            &mut APPBARDATA {
                cbSize: size_of::<APPBARDATA>() as u32,
                hWnd: self.window.0,
                ..Default::default()
            },
        );
    }
}

fn appbar(message: u32, data: &mut APPBARDATA) -> usize {
    // SAFETY: data is live and sized, and its HWND belongs to the current thread.
    unsafe { SHAppBarMessage(message, data) }
}

/// Holds the guard while `hide`. A guard that could not be had sets `failed`, and nothing retries until a new
/// request clears it (a toggle), so a missing watcher never spawns a process on every pass.
fn sync_guard<Guard>(
    guard: &mut Option<Guard>,
    hide: bool,
    failed: &mut bool,
    acquire: impl FnOnce() -> Option<Guard>,
) {
    if !hide {
        *guard = None;
    } else if guard.is_none() && !*failed {
        *guard = acquire();
        *failed = guard.is_none();
    }
}

impl Desktop {
    pub(super) fn sync_taskbar(&mut self) {
        let route = topology::hide_taskbar(
            &self.settings,
            &self.monitors,
            &self.shown,
            self.hidden,
            self.dock_away,
            self.notch_away.is_some(),
        );
        // A trial whose display went away, or that ROQA can no longer show on, ends as Restore.
        if self
            .safety
            .trial
            .as_ref()
            .is_some_and(|trial| !route || !self.monitors.iter().any(|m| m.device == trial.origin))
        {
            self.end_trial(Some("Display changed. Taskbar is back."));
        }
        let hide = route && self.settings.hide_taskbar;
        sync_guard(
            &mut self.taskbar,
            hide,
            &mut self.safety.failed,
            crate::taskbar::Taskbar::hide,
        );
        self.push_taskbar_state();
    }

    pub(super) fn dock_space_visibility_changed(&mut self) {
        if self.hidden || self.dock_away || !self.shown.contains(&SurfaceKind::Dock) {
            self.dock_reservations.clear();
        }
        self.sync_taskbar();
        if self.settings.dock_reserve {
            self.request_topology();
        }
    }

    pub(super) fn dock_space_event(&mut self, source: u32) -> bool {
        if native_window::taskbar_created(source) {
            // Explorer lost its registrations. The pending topology read makes them again.
            self.dock_reservations.clear();
        }
        if source == native_window::DOCK_SPACE_CHANGED {
            self.request_topology();
            return true;
        }
        false
    }

    fn refresh_dock_reservations(&mut self) {
        if !self.settings.dock_reserve || self.hidden || self.dock_away {
            self.dock_reservations.clear();
            return;
        }
        let has_dock = |device: &str| {
            self.surfaces
                .iter()
                .any(|surface| surface.kind() == SurfaceKind::Dock && surface.monitor == device)
        };
        self.dock_reservations.retain(|bar| has_dock(&bar.device));
        for monitor in self.monitors.iter().filter(|m| has_dock(&m.device)) {
            let existing = self
                .dock_reservations
                .iter()
                .position(|bar| bar.device == monitor.device);
            let (style, size) = (self.settings.dock_style, self.settings.dock_size);
            let result = if let Some(index) = existing {
                let result = self.dock_reservations[index].place(monitor, style, size);
                if result.is_err() {
                    self.dock_reservations.remove(index);
                }
                result
            } else {
                Reservation::new(monitor).and_then(|mut bar| {
                    bar.place(monitor, style, size)?;
                    self.dock_reservations.push(bar);
                    Ok(())
                })
            };
            if let Err(error) = result {
                eprintln!("Dock workspace on {}: {error}", monitor.device);
            }
        }
    }

    /// Milliseconds until the pending topology read, or `INFINITE` without one.
    pub(super) fn topology_wait(&self) -> u32 {
        self.topology_due
            .map_or(INFINITE, |due| milliseconds_until(due, Instant::now()))
    }
    /// Applies a due topology read: releases surfaces of removed or changed monitors and places the
    /// shown kinds on added or changed ones. Unchanged monitors keep their surfaces and motion state.
    /// Transient reads and failed placements retry on a bounded schedule; existing surfaces stay.
    pub(super) fn refresh_topology(&mut self) -> Result<()> {
        if self.topology_due.is_none_or(|due| due > Instant::now()) {
            return Ok(());
        }
        self.topology_due = None;
        let observed = native_window::monitors(|device, work, screen| {
            self.dock_reservations
                .iter()
                .find(|bar| bar.device == device)
                .map_or(work, |bar| bar.unreserved_work(work, screen))
        })
        .and_then(|monitors| {
            topology::settle(monitors)
                .ok_or_else(|| Error::new(E_FAIL, "Display topology is changing."))
        });
        let next = match observed {
            Ok(next) => next,
            Err(error) => return self.retry_topology(error),
        };
        let (release, place) = topology::diff(&self.monitors, &next);
        if !release.is_empty() || !place.is_empty() {
            // A monitor change can move or end a full-screen app; re-check on the next pass.
            self.fullscreen_generation = None;
        }
        self.surfaces
            .retain(|surface| !release.contains(&surface.monitor));
        self.monitors = next;
        let mut failure = None;
        for monitor in place {
            for kind in self.shown.clone() {
                if let Err(error) = self.place(&monitor, kind) {
                    // Forget the monitor so a later read places all of its surfaces again.
                    self.surfaces.retain(|s| s.monitor != monitor.device);
                    self.monitors.retain(|m| m.device != monitor.device);
                    failure = Some(error);
                    break;
                }
            }
        }
        self.sync_taskbar();
        self.refresh_dock_reservations();
        // After placement, and contained: a settings failure closes that window and never ends the host.
        let broken = self.settings_window.as_mut().is_some_and(|window| {
            window
                .refresh_monitors(&self.monitors)
                .map_err(|error| eprintln!("Settings monitors: {error}"))
                .is_err()
        });
        if broken {
            self.settings_window.take();
            self.sync_shortcuts();
        }
        failure.map_or(Ok(()), |error| self.retry_topology(error))
    }
    fn retry_topology(&mut self, error: Error) -> Result<()> {
        if self.topology_retries < TOPOLOGY_RETRIES {
            self.topology_retries += 1;
            self.topology_due = Some(Instant::now() + TOPOLOGY_RETRY);
        } else if self.surfaces.is_empty() && self.monitors.is_empty() {
            return Err(error);
        } else {
            eprintln!("Display topology: {error}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::sync_guard;
    use std::cell::Cell;

    #[test]
    fn taskbar_pause_restores_once_and_reacquires_once_on_return() {
        struct Guard<'count>(&'count Cell<usize>);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let restores = Cell::new(0);
        let mut guard = None;
        let mut acquired = 0;
        let mut failed = false;
        for hide in [true, true, false, false, true, true] {
            sync_guard(&mut guard, hide, &mut failed, || {
                acquired += 1;
                Some(Guard(&restores))
            });
            assert_eq!(guard.is_some(), hide);
        }
        assert_eq!(restores.get(), 1);
        assert_eq!(acquired, 2);
    }

    #[test]
    fn a_watcher_failure_is_tried_once_until_a_new_request() {
        let mut guard = None::<()>;
        let (mut failed, mut tries) = (false, 0);
        for hide in [true, true, false, true] {
            sync_guard(&mut guard, hide, &mut failed, || {
                tries += 1;
                None
            });
        }
        assert!(guard.is_none() && failed);
        assert_eq!(tries, 1, "a pause and return does not retry");
        failed = false; // the switch was turned off and on
        sync_guard(&mut guard, true, &mut failed, || Some(()));
        assert!(guard.is_some() && !failed);
    }
}
