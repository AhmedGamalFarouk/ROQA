//! The Settings window's bridge: where it opens, what it shows, and applying what it changed.
//! One `impl Desktop` block moved out of `host.rs` unchanged; the methods are `pub(super)` so the host reaches them.

use super::*;
use windows::Win32::UI::WindowsAndMessaging::{
    IDRETRY, MB_ICONWARNING, MB_RETRYCANCEL, MB_SETFOREGROUND, MessageBoxW,
};

/// Said at the first failed save of a run of them.
pub(super) const UNSAVED: &str = "Couldn't save changes. Trying again.";

impl Desktop {
    /// Milliseconds until the debounced store write is due; `INFINITE` with no unwritten change. A write that is out,
    /// or a drive's eject or identity, is read within `RESULT_WAIT`, should its wake be lost.
    pub(super) fn store_wait(&self) -> u32 {
        let now = Instant::now();
        let out = self.pending.flying() || crate::system_os::working();
        match self.pending.decision(now) {
            Flush::Idle => INFINITE,
            Flush::Wait(due) => milliseconds_until(due, now),
            Flush::Now => 0,
        }
        .min(if out { RESULT_WAIT } else { INFINITE })
    }
    /// Saves the store once its deadline passed, on a short worker so a slow disk never stops the host. A failure stays
    /// pending, retries after `store::RETRY` and is told: once on the notch, and in Settings until a write lands.
    pub(super) fn flush_store(&mut self) {
        let now = Instant::now();
        if self.ready_save(now) && self.pending.should_write(now, false) {
            if store::save_in_background() {
                self.pending.fly();
            } else {
                self.pending.retry(now);
                self.import_saved(false);
            }
        }
        if self.pending.unsaid() {
            self.show_notice(UNSAVED.into(), now);
            if self.power.holds(UNSAVED) {
                self.pending.said();
            }
        }
        let unsaved = self.pending.failing() || self.store_path.is_none();
        if let Some(window) = &mut self.settings_window {
            window.set_unsaved(unsaved);
        }
    }
    /// Saves anything unwritten here and now: at quit, and before an update restarts ROQA. A failed write stays pending,
    /// held for the sign-out save or the next try.
    pub(super) fn save_now(&mut self) -> std::io::Result<()> {
        let now = Instant::now();
        if !self.ready_save(now) || !self.pending.should_write(now, true) {
            return Ok(());
        }
        let saved = store::save_unsaved();
        match saved {
            Ok(()) => self.pending.written(),
            Err(_) => self.pending.retry(now),
        }
        saved
    }
    /// The last save. When the person quit from ROQA itself (`asks`), a failed one says why and waits for an answer;
    /// `--quit` and an update's restart try once more and leave it in the log.
    pub(super) fn save_at_quit(&mut self, asks: bool) {
        self.quit_removal();
        if self.save_now().is_ok() {
            return;
        }
        if !asks || self.pages.update.restarting {
            let _ = self.save_now();
            return;
        }
        let owner = self.box_owner();
        store::save_or_ask(
            || self.save_now(),
            |error| {
                let body = crate::dialog::wide(&format!(
                    "Couldn't save changes.\n{}\n\nCancel quits without saving.",
                    store::reason(error)
                ));
                // SAFETY: a terminated string; the owner, when there is one, is a live window of this thread.
                let answer = unsafe {
                    MessageBoxW(
                        owner,
                        windows::core::PCWSTR(body.as_ptr()),
                        w!("ROQA"),
                        MB_RETRYCANCEL | MB_ICONWARNING | MB_SETFOREGROUND,
                    )
                };
                answer == IDRETRY
            },
        );
    }
    /// The window a message box belongs to, so it opens on that window's monitor: Settings, else a surface that shows,
    /// first on the monitor under the pointer.
    fn box_owner(&self) -> Option<HWND> {
        if let Some(window) = self.settings_window.as_ref().filter(|w| !w.closed()) {
            return Some(window.owner_hwnd());
        }
        let work = self.dialog_work_area().ok();
        let here = |device: &str| {
            self.monitors
                .iter()
                .any(|m| m.device == device && Some(m.work) == work)
        };
        let mut shown = self.surfaces.iter().filter(|s| s.visible);
        shown
            .clone()
            .find(|s| here(&s.monitor))
            .or_else(|| shown.next())
            .map(|s| s.window.0)
    }
    /// Takes a background write that finished and keeps the copy the next write saves; false with no place to save.
    fn ready_save(&mut self, now: Instant) -> bool {
        if self.pending.flying()
            && let Some((rev, ok)) = store::take_done()
        {
            self.pending.landed(rev, ok, now);
            if !ok || rev == self.pending.rev() {
                self.import_saved(ok);
                self.taskbar_saved(ok);
            }
        }
        // The copy the write takes is built once per change, not on every pass (an animation frame) while it waits.
        let dirty = self.pending.dirty();
        let Some(path) = &self.store_path else {
            self.pending.written();
            return false;
        };
        if !dirty || self.pending.take_changed() {
            let store = taskbar_trial::saved(&self.store, self.safety.trial.is_some());
            store::keep_unsaved(path, &store, dirty, self.pending.rev());
        }
        true
    }
    /// The work area a dialog opens on: the monitor under the pointer when ROQA is on it, else the first one ROQA
    /// is on, else the main one.
    pub(super) fn dialog_work_area(&self) -> Result<layout::Bounds> {
        let mut at = Default::default();
        // SAFETY: fills a local point.
        let _ = unsafe { GetCursorPos(&mut at) };
        let shown = |m: &&Monitor| self.surfaces.iter().any(|s| s.monitor == m.device);
        let under = |m: &&Monitor| {
            (m.rect.x..m.rect.x + m.rect.width).contains(&at.x)
                && (m.rect.y..m.rect.y + m.rect.height).contains(&at.y)
        };
        Ok(
            match self
                .monitors
                .iter()
                .filter(shown)
                .find(under)
                .or_else(|| self.monitors.iter().find(shown))
            {
                Some(monitor) => monitor.work,
                None => native_window::primary_work_area()?,
            },
        )
    }
    /// Opens the settings window on the connected monitors, or brings an open one forward without rebuilding it.
    pub(super) fn open_settings(&mut self) -> Result<()> {
        let work = self.dialog_work_area()?;
        if let Some(window) = &self.settings_window {
            window.raise(work);
            return Ok(());
        }
        self.settings_window = Some(SettingsWindow::create(
            &self.settings,
            &self.monitors,
            self.text_factor,
            work,
        )?);
        self.sync_settings_pins(0);
        self.sync_water();
        self.show_prayer_log();
        self.sync_settings_hotkeys();
        self.sync_settings_place();
        self.push_taskbar_state();
        self.preferences.owner_opened();
        self.sync_preferences(false)
    }
    /// Settings on the prayer method, for the row that names it.
    pub(super) fn open_method_settings(&mut self) {
        let opened = self.open_settings().and_then(|()| {
            if let Some(window) = &mut self.settings_window {
                window.focus_method()?;
            }
            Ok(())
        });
        if let Err(error) = opened {
            eprintln!("Settings: {error}");
        }
    }
    /// Applies a change made outside Settings, which shows it too when it is open.
    pub(super) fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut next = self.settings.clone();
        change(&mut next);
        self.apply_settings(next)?;
        match &mut self.settings_window {
            Some(window) => window.set_current(&self.settings),
            None => Ok(()),
        }
    }
    /// Registers the shortcuts switched on. While Settings waits for new keys none is: one of ROQA's own would take
    /// them.
    pub(super) fn sync_shortcuts(&mut self) {
        let asks = |window: &SettingsWindow| !window.closed() && window.asks_keys();
        let asking = self.settings_window.as_ref().is_some_and(asks);
        let want = if asking {
            Default::default()
        } else {
            self.settings.shortcuts()
        };
        if self.hotkeys.sync(want) && !asking {
            self.sync_settings_hotkeys();
        }
    }
    fn sync_settings_hotkeys(&mut self) {
        if let Some(window) = &mut self.settings_window {
            window.set_hotkeys(self.hotkeys.notes());
        }
    }
    /// The pins with the icons the dock has loaded so far.
    pub(super) fn sync_settings_pin_pictures(&self, selected: usize) {
        if let Some(window) = &self.settings_window {
            window.set_pins(
                self.pins
                    .items()
                    .iter()
                    .map(|pin| (self.pins.label(pin), self.icons.cached(pin)))
                    .collect(),
                selected,
            );
        }
    }
    pub(super) fn sync_settings_pins(&self, selected: usize) {
        self.sync_settings_pin_pictures(selected);
        if let Some(window) = &self.settings_window {
            window.set_hidden(
                &self
                    .pins
                    .hidden()
                    .iter()
                    .map(crate::pins::display_name)
                    .collect::<Vec<_>>(),
            );
        }
    }
    /// Takes what the settings window produced in its last message: a change to apply live and a timer to
    /// start. The window is told how the timer went.
    pub(super) fn settings_changed(&mut self, catalog: &Catalog) -> Result<()> {
        self.shown_widgets.take(); // a setting may change what shows
        let Some(window) = &mut self.settings_window else {
            return Ok(());
        };
        let (change, start, movement, show, sound, drank, pomo) = (
            window.take_change(),
            window.take_start(),
            window.take_move(),
            window.take_show(),
            window.take_sound_action(),
            window.take_drank(),
            window.take_pomo(),
        );
        match sound {
            Some(SoundAction::Browse) => {
                if let Some(paths) = self.file_picker.start_with(true) {
                    self.choose_sound(paths);
                }
            }
            Some(SoundAction::Test) => {
                let status = match self.play_prayer_sound(Instant::now()) {
                    notices::Played::Silent => "No sound to play. Pick another file.",
                    notices::Played::Chosen => "Playing the prayer sound.",
                    notices::Played::Default => "Can't play that file. Playing the default.",
                    notices::Played::Chime => "Can't play that file. Playing the Windows chime.",
                };
                if let Some(window) = &self.settings_window {
                    let _ = window.say(status);
                }
            }
            None => {}
        }
        if let Some((from, to)) = movement {
            // Select the destination first: `change_pins` refreshes the combo and keeps that row.
            if let Some(window) = &self.settings_window {
                window.select_pin(to);
            }
            self.change_pins(|pins| pins.move_to(from, to));
        }
        if let Some(index) = show {
            self.change_pins(|pins| pins.unhide(index));
        }
        let extra = self
            .settings_window
            .as_mut()
            .and_then(SettingsWindow::take_extra);
        let foot = self
            .settings_window
            .as_mut()
            .and_then(SettingsWindow::take_foot);
        let changed = change.is_some();
        if let Some(next) = change {
            self.apply_settings(next)?;
        }
        self.sync_shortcuts();
        if let Some(extra) = extra {
            self.preference_action(extra, catalog)?;
        }
        if let Some(action) = foot {
            self.foot_action(action)?;
        }
        if drank {
            self.water_drink();
        }
        if let Some(skip) = pomo {
            let status = if self.pages.tabs.on(Tab::Timer) {
                self.pomo_act(skip)
            } else {
                "Turn on the Timer tab first.".to_owned()
            };
            if let Some(window) = &self.settings_window {
                let _ = window.say(&status);
            }
        }
        if drank || changed {
            self.sync_water();
        }
        if let Some(seconds) = start {
            let status = if self.pages.tabs.on(Tab::Timer) {
                self.start_timer(seconds)
            } else {
                "Turn on the Timer tab first.".to_owned()
            };
            if let Some(window) = &self.settings_window {
                let _ = window.say(&status);
            }
        }
        Ok(())
    }
    /// The file the user browsed to becomes the prayer sound.
    pub(super) fn choose_sound(&mut self, paths: Vec<String>) {
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        if shelf_os::is_network(&path) {
            if let Some(window) = &self.settings_window {
                let _ = window.say("Pick a file on this PC.");
            }
            return;
        }
        let which = self
            .settings_window
            .as_ref()
            .map_or(0, SettingsWindow::sound_for);
        let mut next = self.settings.clone();
        *next.sound_of_mut(which) = path;
        let next = next.clamped();
        if next.sound_of(which) == self.settings.sound_of(which) {
            return;
        }
        self.preferences.changed();
        self.settings = next;
        self.store.settings = self.settings.clone();
        self.pending.mark(Instant::now());
        if let Some(window) = &mut self.settings_window {
            window.set_sound(self.settings.sound_of(which));
        }
    }
    /// Applies new settings live: creates and destroys exactly the surfaces `settings::surface_diff` names,
    /// trims the shelf to its cap and marks the store dirty once.
    pub(super) fn apply_settings(&mut self, next: Settings) -> Result<()> {
        let devices: Vec<String> = self.monitors.iter().map(|m| m.device.clone()).collect();
        let next = next.clamped().keep_active_monitor(&devices, &self.settings);
        if next == self.settings {
            return Ok(());
        }
        self.preferences.changed();
        let old = std::mem::replace(&mut self.settings, next);
        self.configure_limits();
        self.settings.apply_globals();
        self.water_due = None; // the schedule follows the new hours
        self.adhkar.due = None; // frequency and prayer exclusions may have changed
        if old.notifications != self.settings.notifications {
            self.toasts = self.settings.notifications.then(toast::Toasts::new);
        }
        if old.download_pill != self.settings.download_pill {
            self.downloads = self
                .settings
                .download_pill
                .then(Self::watch_downloads)
                .flatten();
        }
        if old.dock_reserve != self.settings.dock_reserve
            || (self.settings.dock_reserve
                && (old.dock != self.settings.dock
                    || old.dock_style != self.settings.dock_style
                    || old.dock_size != self.settings.dock_size
                    || old.off_monitors != self.settings.off_monitors
                    || old.hide_taskbar != self.settings.hide_taskbar))
        {
            self.request_topology();
        }
        // A new theme, pill or dock size, or accent mode is fixed when a surface is created, so they rebuild the surfaces.
        let restyle = old.theme != self.settings.theme
            || old.notch_size != self.settings.notch_size
            || old.dock_size != self.settings.dock_size
            || old.match_accent != self.settings.match_accent
            || old.text_contrast != self.settings.text_contrast;
        if self.settings.open_click && !old.open_click {
            // A hover intent still pending must not open the notch after the switch to click mode.
            for surface in &mut self.surfaces {
                if let Role::Notch { intent, .. } = &mut surface.role {
                    *intent = None;
                }
            }
        }
        if !self.settings.dock_magnify {
            for surface in &mut self.surfaces {
                if let Role::Dock { pointer, .. } = &mut surface.role {
                    *pointer = None;
                }
            }
        }
        if old.hide_fullscreen != self.settings.hide_fullscreen
            || old.fullscreen_strip != self.settings.fullscreen_strip
        {
            self.fullscreen_generation = None; // the next pass hides or shows again
            self.apply_visibility()?;
        }
        if old.autostart != self.settings.autostart
            && !crate::system_os::set_autostart(self.settings.autostart)
        {
            // The registry refused: keep what is really set, and the switch goes back and says so.
            self.settings.autostart = old.autostart;
            if let Some(window) = &mut self.settings_window {
                window.set_autostart(old.autostart);
                let _ = window.say("Couldn't change start at sign-in.");
            }
        }
        // Saved before the fallible redraws below: a graphics failure that is recovered later has rebuilt from these
        // settings, so quit must not save the old ones.
        self.store.settings = self.settings.clone();
        // Off pauses tracking and on resumes it; nothing recorded is deleted (Clear is its own, confirmed step).
        if old.prayer_track != self.settings.prayer_track {
            self.track_switched(self.settings.prayer_track);
        }
        // The calendar's weeks and streaks follow these (the Prayer page's key carries the week start).
        if (old.widgets.week_sunday, old.track_streak)
            != (
                self.settings.widgets.week_sunday,
                self.settings.track_streak,
            )
        {
            self.refresh_log();
        }
        self.pending.mark(Instant::now());
        if (
            old.dock_hide,
            old.notch_hide,
            old.reveal_delay,
            old.hide_delay,
        ) != (
            self.settings.dock_hide,
            self.settings.notch_hide,
            self.settings.reveal_delay,
            self.settings.hide_delay,
        ) {
            self.tuck_generation = None;
        }
        self.sync_shortcuts();
        let widgets_changed = old.widgets != self.settings.widgets;
        if old.hijri_adjust != self.settings.hijri_adjust {
            // Every cached Hijri date (the clock's, the moon's, Ramadan's, the Prayer page and the reminders) is read again.
            self.clock_due = Instant::now();
            self.pages.moon.ymd = (0, 0, 0);
            (self.prayer.hijri, self.prayer.key, self.pages.prayer_key) = (None, None, None);
        }
        if widgets_changed || old.hijri_adjust != self.settings.hijri_adjust {
            self.refresh_widget_popup(Button::Calendar);
        }
        self.pages.pill_low = self.settings.widgets.pill_low;
        self.pages.pill_prayer = self.settings.pill_prayer;
        if old.pomo_cfg != self.settings.pomo_cfg {
            self.pages.focus_summary = crate::pomo::focus_summary(self.settings.pomo_cfg);
        }
        self.pages.clips_paused = !self.settings.clipboard;
        let tabs_changed =
            old.tabs != self.settings.tabs || old.page_order != self.settings.page_order;
        if tabs_changed {
            self.pages.tabs.flags = self.settings.tabs;
            self.pages.tabs.order = self.settings.page_order;
            if !self.settings.tabs[Tab::Media.index()] {
                self.audio.stop();
            }
        }
        if (old.city.as_str(), old.detect) != (self.settings.city.as_str(), self.settings.detect) {
            // A new place: forget the old one and what was fetched for it; the next pass fetches if due.
            self.weather.reset(self.settings.detect);
            (self.store.place, self.store.report) = (None, None);
            self.sync_settings_place();
        } else if old.units != self.settings.units {
            self.weather.rev = self.weather.rev.wrapping_add(1);
        }
        if !self.settings.agent_status {
            self.agents.clear();
        }
        if old.eyes != self.settings.eyes {
            self.pages.eyes = self.settings.eyes.then(Eyes::default);
        }
        if old.privacy != self.settings.privacy
            && self
                .pages
                .set_privacy(self.settings.privacy, Instant::now())
        {
            self.request_notches(Repaint::Full, |_| true);
        }
        if old.dock_group_click != self.settings.dock_group_click {
            self.close_group();
            if let Some((_, Hit::Button(Button::Group), due)) = &mut self.hover_spot {
                *due = None;
            }
        }
        if old.dock_style != self.settings.dock_style
            || old.dock_buttons != self.settings.dock_buttons
            || old.dock_left != self.settings.dock_left
            || old.tabs[Tab::Limits.index()] != self.settings.tabs[Tab::Limits.index()]
            || old.dock_moon != self.settings.dock_moon
            || old.widget_limit != self.settings.widget_limit
            || old.dock_group != self.settings.dock_group
            || old.dock_group_card != self.settings.dock_group_card
        {
            self.close_group();
            self.relayout_docks()?;
        }
        if old.desktop_only != self.settings.desktop_only
            || old.dock_badges != self.settings.dock_badges
        {
            self.dock_generation = None; // the dock is rebuilt on the next pass
        }
        let (create, destroy) = settings::surface_diff(&old, &self.settings, &devices);
        for kind in [SurfaceKind::Notch, SurfaceKind::Dock] {
            match (old.kind_on(kind), self.settings.kind_on(kind)) {
                (false, true) if !self.shown.contains(&kind) => self.shown.push(kind),
                (true, false) => self.shown.retain(|shown| *shown != kind),
                _ => {}
            }
        }
        self.taskbar_changed(&old);
        self.surfaces
            .retain(|s| !destroy.contains(&(s.kind(), s.monitor.clone())));
        if restyle {
            self.palette = self.settings.palette(self.effective_accent());
            self.menu = None;
            // Colours are fixed when a surface is created, so a new theme rebuilds the survivors (as a text-scale
            // change does); the diff's creations below then find nothing left to skip and place themselves.
            self.surfaces.clear();
            for kind in self.shown.clone() {
                self.show(kind)?;
            }
        }
        for (kind, device) in create {
            if let Some(monitor) = self.monitors.iter().find(|m| m.device == device).cloned() {
                self.place(&monitor, kind)?;
            }
        }
        // A runtime `--hide-*` plus this change must not leave nothing shown: that would end the host.
        if self.shown.is_empty() {
            for kind in [SurfaceKind::Notch, SurfaceKind::Dock] {
                if self.settings.kind_on(kind) {
                    self.show(kind)?;
                }
            }
        }
        if tabs_changed || widgets_changed {
            self.request_notches(Repaint::Full, |_| true);
        }
        let cap = self.settings.shelf_cap;
        self.change_shelf(|shelf| shelf.set_cap(cap));
        Ok(())
    }
}
