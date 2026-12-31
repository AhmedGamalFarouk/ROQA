//! The dock's menus and popups: quick settings, Places, stacks, item and app menus, and what a row does;
//! also the tray icon's menu.
//! One `impl Desktop` block moved out of `host.rs` unchanged; the methods are `pub(super)` so the host reaches them.

use super::*;
use crate::{dock_menu::RoutineRow, shelf_os::Carried};

/// How long the tray's "Hide notch" row keeps the notch away (it covers browser tabs).
const NOTCH_AWAY: Duration = Duration::from_secs(30);
const CANNOT_OPEN_FILES: &str = "That app can't open files.";

impl Desktop {
    /// Brings the notch back when its tray-menu break ends; the wait runs only while the break does.
    pub(super) fn refresh_notch_away(&mut self) -> u32 {
        let now = Instant::now();
        match self.notch_away {
            Some(due) if due <= now => {
                self.notch_away = None;
                self.sync_taskbar();
                if let Err(error) = self.apply_visibility() {
                    eprintln!("Notch return failed: {error}");
                }
                INFINITE
            }
            Some(due) => milliseconds_until(due, now),
            None => INFINITE,
        }
    }
    /// A left-click on the tray icon brings back a hidden dock and notch; visible ones ignore it.
    pub(super) fn tray_show(&mut self) {
        let away = self.hidden
            || self.dock_away
            || self.notch_away.is_some()
            || self.surfaces.iter().any(|surface| {
                !surface.visible
                    && !self
                        .fullscreen
                        .iter()
                        .any(|(_, device)| device == &surface.monitor)
            });
        if !away {
            return;
        }
        self.hidden = false;
        self.dock_away = false;
        self.notch_away = None;
        self.dock_space_visibility_changed();
        let now = Instant::now();
        self.tuck.reveal(now, SHOW_COMMAND);
        self.tuck_notch.reveal(now, SHOW_COMMAND);
        let shown = self.apply_visibility();
        self.recover(shown, "Tray");
        if !self.welcomed && self.fullscreen.is_empty() {
            self.welcomed = true;
            self.show_notice("Welcome back.".into(), now);
        }
    }
    /// Shows the tray icon's menu and does what was picked.
    pub(super) fn tray_menu(&mut self) -> Result<()> {
        use crate::tray::Choice;
        let Some(choice) = self.tray.as_ref().and_then(|tray| tray.menu(self.hidden)) else {
            return Ok(());
        };
        match choice {
            Choice::Settings => self.open_settings()?,
            Choice::Hide => {
                self.hidden = !self.hidden;
                self.dock_space_visibility_changed();
                self.apply_visibility()?;
            }
            Choice::HideNotch => {
                self.notch_away = Some(Instant::now() + NOTCH_AWAY);
                self.sync_taskbar();
                self.apply_visibility()?;
            }
            Choice::Restart | Choice::Quit => {
                if choice == Choice::Restart {
                    crate::tray::ask_restart();
                }
                // SAFETY: a scalar quit request to this thread's own message loop.
                unsafe { PostQuitMessage(0) };
            }
        }
        Ok(())
    }
    pub(super) fn hover_popup_message(&mut self, message: &MSG) -> bool {
        let Some(popup) = &mut self.hover_popup else {
            return false;
        };
        let slot = popup.slot;
        let hwnd = popup.dock();
        let origin = popup.hover_hit;
        match popup.message(message) {
            Event::Ignored => false,
            Event::Consumed => true,
            Event::Dismiss => {
                // A click on its own tile keeps the glance showing; its release is the click (`open_popup`).
                if message.message == WM_LBUTTONDOWN
                    && message.hwnd == hwnd
                    && let Some(Hit::Button(button)) = origin
                    && keeps_glance(button)
                    && self
                        .dock_at(hwnd)
                        .and_then(|surface| surface.dock_hit(message.lParam, self.dock_slots()))
                        == origin
                {
                    return false;
                }
                self.hover_popup = None;
                false
            }
            Event::Choose(Item::Member(index)) => {
                let member = self
                    .dock_items
                    .get(slot)
                    .and_then(|tile| tile.members.get(index))
                    .cloned();
                self.hover_popup = None;
                if let Some(member) = member {
                    self.open_members(std::slice::from_ref(&member));
                }
                true
            }
            Event::Choose(Item::MemberMenu(index)) => {
                let member = self
                    .dock_items
                    .get(slot)
                    .and_then(|tile| tile.members.get(index))
                    .cloned();
                self.hover_popup = None;
                if let Some(member) = member {
                    self.open_item_menu(hwnd, slot, member, dock::foreground_key());
                }
                true
            }
            Event::Level(row, percent) => {
                self.set_level(row, percent);
                true
            }
            Event::Mute(row) => {
                self.mute_row(row);
                true
            }
            // The slider popups stay open: a device choice or a click on a note row does not close them.
            Event::Choose(Item::Device(index, _)) => {
                self.choose_device(index);
                true
            }
            Event::Choose(Item::Quick(action)) => {
                self.press_command(action);
                true
            }
            Event::Choose(Item::Widget(action)) => {
                self.press_widget(action);
                true
            }
            // A row of the Group card: that widget's card replaces the list over the same button.
            Event::Choose(Item::Tile(button)) => {
                self.show_widget_popup(hwnd, button);
                true
            }
            Event::Choose(Item::Refresh(_)) => {
                // Limits and the Weather and Prayer cards share the one Refresh kind; the popup knows which.
                if origin == Some(Hit::Button(Button::Limits)) {
                    self.start_limits(crate::limits_os::now(), true);
                } else {
                    self.weather_refresh();
                }
                true
            }
            // The pencil of a folder's popup: its menu, already asking for the name.
            Event::Choose(Item::Rename) => {
                let folder = self.dock_items.get(slot).cloned();
                if folder.is_some_and(|folder| {
                    self.open_item_menu(hwnd, slot, folder, dock::foreground_key())
                }) {
                    self.run_menu(Item::Rename);
                }
                true
            }
            Event::Choose(Item::Label) => true,
            // The routine card's two buttons: run it, or its menu already listing the steps.
            Event::Choose(Item::Routine(row @ (RoutineRow::Run | RoutineRow::Edit))) => {
                let routine = self.dock_items.get(slot).cloned();
                self.hover_popup = None;
                if let Some(routine) = routine {
                    if row == RoutineRow::Run {
                        self.run_routine(&routine.identity);
                    } else if self.open_item_menu(hwnd, slot, routine, dock::foreground_key())
                        && let Some(menu) = self.menu.take()
                    {
                        self.press_routine_row(menu, row);
                    }
                }
                true
            }
            Event::Choose(Item::Routine(_)) => true,
            Event::Choose(_) => {
                self.hover_popup = None;
                true
            }
        }
    }
    /// The open Batteries popup follows the laptop's charge and the connected devices, and ends with the last of them.
    pub(super) fn refresh_battery_popup(&mut self) {
        let Some(popup) = (self.hover_popup.as_mut())
            .filter(|popup| popup.items().first() == Some(&Item::Battery))
        else {
            return;
        };
        let titles = battery_rows();
        if titles.is_empty()
            || popup
                .update_rows(vec![Item::Battery; titles.len()], titles)
                .is_err()
        {
            self.hover_popup = None;
        }
    }
    /// The status button follows the network, the sound and the laptop's charge.
    pub(super) fn sync_dock_status(&mut self) {
        let shown = |buttons: Buttons| (buttons.online, buttons.muted, buttons.charge);
        let want = shown(self.dock_buttons());
        let stale = self
            .surfaces
            .iter()
            .any(|dock| dock.kind() == SurfaceKind::Dock && shown(dock.dock_buttons) != want);
        if stale && let Err(error) = self.relayout_docks() {
            eprintln!("Dock status: {error}");
        }
    }
    /// Today's moon (`pages.moon`, for the dock button and its popup), rebuilt once the date or hemisphere
    /// changes; the docks repaint only when it did.
    pub(super) fn refresh_moon(&mut self) -> Result<()> {
        let local = prayer_os::local_now();
        let today = local.ymd;
        let south = self
            .weather
            .place
            .as_ref()
            .is_some_and(|place| place.lat < 0);
        if (today, south) == (self.pages.moon.ymd, self.pages.moon.south) {
            return Ok(());
        }
        let offset = |utc| prayer_os::offset_at(utc, local.offset_min);
        let day = crate::prayer_tab::moon_day(today, south, &prayer_os::hijri, &offset);
        if day != self.pages.moon {
            self.pages.moon = day;
            if self.settings.dock_moon {
                self.relayout_docks()?;
            }
        }
        Ok(())
    }
    /// A click on a widget tile, the status button, the moon or Limits opens its popup at once, or keeps the glance hover
    /// already opened (the press that came first did not close it, and a click never toggles it shut). It never reads:
    /// only a card's Refresh does.
    fn open_popup(&mut self, hwnd: HWND, button: Button) {
        let hit = Hit::Button(button);
        // From a popup one of its arrows opened, the status button goes back to the Command center.
        let home = button != Button::Quick || self.command_open();
        if let Some(popup) = self
            .hover_popup
            .as_mut()
            .filter(|popup| shows(popup.hover_hit, popup.closing(), popup.dock(), hit, hwnd))
            .filter(|_| home)
        {
            popup.close_at = None;
            return;
        }
        self.hover_spot = Some((hwnd.0 as usize, hit, Some(Instant::now())));
        self.show_hover_popup(hwnd, hit);
    }
    /// Where a popup over `hit` on a dock goes: the middle's screen x, the dock's bounds, and its monitor's own DPI
    /// (a resized dock keeps its menus readable) and work area.
    pub(super) fn popup_spot(&self, hwnd: HWND, hit: Hit) -> Option<(i32, Bounds, u32, Bounds)> {
        let dock = self.dock_at(hwnd)?;
        let monitor = self.monitors.iter().find(|m| m.device == dock.monitor)?;
        Some((dock.center_x(hit), dock.bounds, monitor.dpi, monitor.work))
    }
    /// The moon's popup over its dock button: today's phase, lit share and Hijri date, then the next full moon,
    /// new moon and Hijri month.
    pub(super) fn show_moon_popup(&mut self, hwnd: HWND) {
        let hit = Hit::Button(Button::Moon);
        let Some((x, bounds, dpi, work)) = self.popup_spot(hwnd, hit) else {
            return;
        };
        let (day, moon) = (&self.pages.moon, self.pages.moon.moon);
        let dates = [("Full moon", moon.next_full), ("New moon", moon.next_new)]
            .map(|(label, ymd)| (label.to_owned(), ymd))
            .into_iter()
            .chain(day.month.clone());
        let titles: Vec<String> =
            std::iter::once(format!("{}\n{}% lit\n{}", moon.name, moon.pct, day.hijri))
                .chain(
                    dates.map(|(label, ymd)| {
                        format!("{label}\t{}", crate::prayer_tab::short_date(ymd))
                    }),
                )
                .collect();
        let items = std::iter::once(Item::Moon(moon.pct, moon.right))
            .chain(std::iter::repeat_n(Item::Pair, titles.len() - 1))
            .collect();
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            identity: Identity::Unavailable(0),
            windows: Vec::new(),
            items,
            dock_bounds: bounds,
            work,
            dpi,
            app: "Moon".into(),
            titles,
            icons: Vec::new(),
            x,
            below: None,
            return_to: None,
        };
        match dock_menu::Menu::open_hover(&self.graphics, self.palette, spec) {
            Ok(mut popup) => {
                popup.hover_hit = Some(hit);
                self.hover_popup = Some(popup);
            }
            Err(error) => eprintln!("Dock moon: {error}"),
        }
    }
    /// Right-click on a dock button: its own menu, under its name.
    pub(super) fn open_button_menu(&mut self, hwnd: HWND, button: Button) {
        self.hover_popup = None;
        self.hover_spot = None;
        let hides = self.settings.button_switch(button).is_some();
        let items = dock_menu::button_items(button, hides);
        let titles = menu_words(&items, button.name(), self.hotkeys.working(2).as_deref());
        self.open_status_menu(hwnd, button, (items, titles));
    }
    fn open_status_menu(&mut self, hwnd: HWND, button: Button, rows: (Vec<Item>, Vec<String>)) {
        self.dismiss_preview();
        let (old, return_to) = self.hand_over_menu();
        let opened = self.status_menu(hwnd, button, rows, return_to);
        hand_back(old, return_to, opened);
    }
    /// True when the menu opened and holds the foreground.
    fn status_menu(
        &mut self,
        hwnd: HWND,
        button: Button,
        (items, titles): (Vec<Item>, Vec<String>),
        return_to: Option<WindowKey>,
    ) -> bool {
        if !self.dock_at(hwnd).is_some_and(|dock| dock.visible) {
            return false;
        }
        let Some((x, bounds, dpi, work)) = self.popup_spot(hwnd, Hit::Button(button)) else {
            return false;
        };
        if items.is_empty() {
            return false;
        }
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            windows: Vec::new(),
            identity: Identity::Unavailable(0),
            items,
            dock_bounds: bounds,
            work,
            dpi,
            app: button.name().into(),
            titles,
            icons: Vec::new(),
            x,
            below: None,
            return_to,
        };
        match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
            Ok(menu) if take_foreground(menu.hwnd()) => {
                self.menu = Some(menu);
                return true;
            }
            Ok(_) => eprintln!("Dock status: Windows kept another app in front; not opened"),
            Err(error) => eprintln!("Dock status: {error}"),
        }
        false
    }
    /// The Places button's popup above it: the Recycle Bin and each drive as the shell reports them now, read on a
    /// worker (`stack_ready` opens it); a click opens that place in Explorer.
    pub(super) fn ask_places(&mut self, hwnd: HWND) {
        if self
            .pending_popup
            .is_some_and(|(_, due)| Instant::now() < due)
        {
            self.show_notice("Still reading. Try again.".into(), Instant::now());
            return;
        }
        self.dismiss_preview();
        self.close_menu();
        if crate::places::ask_places(hwnd.0 as isize) {
            self.pending_popup = Some((
                crate::anchored::Owner(hwnd),
                Instant::now() + crate::places::STALE,
            ));
        } else {
            self.show_notice("Still reading. Try again.".into(), Instant::now());
        }
    }
    /// Opens the Places popup with the rows a worker read (`places::ask_places`).
    fn open_places_menu(&mut self, hwnd: HWND, places: Vec<crate::places::Place>) {
        self.dismiss_preview();
        self.close_menu();
        if !self.dock_at(hwnd).is_some_and(|dock| dock.visible) {
            return;
        }
        let return_to = dock::foreground_key();
        let hit = Hit::Button(Button::Places);
        let Some((x, bounds, dpi, work)) = self.popup_spot(hwnd, hit) else {
            return;
        };
        let (items, titles) = crate::places::rows(&places);
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            windows: Vec::new(),
            identity: Identity::Unavailable(0),
            items,
            dock_bounds: bounds,
            work,
            dpi,
            app: "Places".into(),
            titles,
            icons: Vec::new(),
            x,
            below: None,
            return_to,
        };
        self.places = places;
        match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
            Ok(menu) if take_foreground(menu.hwnd()) => self.menu = Some(menu),
            Ok(_) => eprintln!("Places: Windows kept another app in front; not opened"),
            Err(error) => eprintln!("Places: {error}"),
        }
    }
    /// A click on a pinned path that may be a folder: a worker reads it (`stack_ready` goes on). One read at a time,
    /// so a click while one is out says so.
    pub(super) fn ask_stack(&mut self, hwnd: HWND, slot: usize, path: String) {
        if crate::places::ask(hwnd.0 as isize, slot, path) {
            self.pending_popup = Some((
                crate::anchored::Owner(hwnd),
                Instant::now() + crate::places::STALE,
            ));
        } else {
            self.show_notice("Still reading. Try again.".into(), Instant::now());
        }
    }
    /// What the worker found for a click on a pinned path (`places::ask`): a folder opens its stack unless the click is
    /// out of date (a later click, a menu opened since, too slow) or the slot holds another pin now, and a path that is
    /// not a folder is launched like any other pin.
    pub(super) fn stack_ready(&mut self, answer: crate::places::Answer) {
        let (current, slow) = (answer.current(), answer.slow());
        if current {
            self.pending_popup = None;
        }
        if let Some(places) = answer.places {
            if current {
                self.open_places_menu(HWND(answer.dock as *mut _), places);
            } else if slow {
                self.show_notice("Places were slow. Try again.".into(), Instant::now());
            }
            return;
        }
        let held = self
            .dock_items
            .get(answer.slot)
            .is_some_and(|item| item.identity == Identity::Executable(answer.folder.clone()));
        if !answer.current() || !held {
            if held && answer.slow() {
                self.show_notice("That folder was slow. Try again.".into(), Instant::now());
            }
            return;
        }
        let hwnd = HWND(answer.dock as *mut _);
        match answer.files {
            Some(_) if self.menu.is_some() => {}
            Some(files) => self.open_stack(hwnd, answer.slot, &answer.folder, files),
            None => self.run_pin(answer.slot, Some(&answer.folder)),
        }
    }
    /// What a drop of `carried` does at screen column `x`; `None` where it does nothing. Files open with the app they
    /// land on. Programs, shortcuts and folders are pinned, at the gap beside an icon or else at the end, except on the
    /// middle of an app that opens them.
    fn landing(&self, hwnd: HWND, x: i32, carried: Carried) -> Option<Landing> {
        let dock = self.dock_at(hwnd)?;
        let (buttons, width, dpi) = (dock.dock_buttons, dock.bounds.width, dock.dpi);
        let x = x - dock.bounds.x;
        let slot = dock::hit_at(buttons, x, width, dpi, self.dock_slots()).and_then(Hit::slot);
        let opener = slot.and_then(|slot| opener(self.dock_items.get(slot)?));
        if carried == Carried::Files {
            return slot.filter(|_| opener.is_some()).map(Landing::Open);
        }
        let pinned = self
            .dock_items
            .iter()
            .take_while(|item| dock::pinned_as(item, &self.pins).is_some())
            .count();
        let Some(slot) = slot else {
            return Some(Landing::Pin(pinned));
        };
        let opens = match opener {
            Some(Opener::Program(_)) => true,
            Some(Opener::App(_)) => carried == Carried::Folders,
            None => false,
        };
        Some(match dock::gap_at(buttons, x, width, dpi, slot) {
            None if opens => Landing::Open(slot),
            gap => Landing::Pin(gap.unwrap_or(pinned).min(pinned)),
        })
    }
    /// Files dropped on the dock: they open with an app or are pinned (`landing`); a pinned folder is a stack.
    pub(super) fn drop_on_dock(&mut self, hwnd: HWND, x: i32, paths: &[String]) {
        let carried = Carried::of(paths);
        match self.landing(hwnd, x, carried) {
            Some(Landing::Pin(gap)) => {
                let next = self.dock_items.get(gap);
                let before = next.and_then(|item| dock::pinned_as(item, &self.pins));
                let mut full = false;
                self.change_pins(|pins| {
                    paths.iter().fold(false, |added, path| {
                        let identity = if carried == Carried::Folders {
                            Some(Identity::Executable(path.clone()))
                        } else {
                            crate::pins::dropped(path, pins)
                        };
                        let new = identity.map(|identity| pins.insert(identity, before.as_ref()));
                        full |= new == Some(Err(crate::pins::PinError::Full));
                        new == Some(Ok(())) || added
                    })
                });
                self.say_pins_full(full);
            }
            Some(Landing::Open(slot)) => {
                let target = match self.dock_items.get(slot).and_then(opener) {
                    Some(Opener::Program(program)) => launch::Target {
                        parameters: Some(launch::quote_paths(paths)),
                        ..launch::Target::new(program)
                    },
                    Some(Opener::App(id)) => launch::Target::with_app(id, paths),
                    None => return,
                };
                launch::open(target, launch::Failure::Say(CANNOT_OPEN_FILES));
            }
            // The pointer said no here, except in a drag of ROQA's own (`Queue::takes`).
            None => self.show_notice(CANNOT_OPEN_FILES.into(), Instant::now()),
        }
    }
    /// A file drag moved over a dock (`x` is the screen column) or left it: the dock stays out, the app that would open
    /// the files lights up as under the pointer, or the gap a pin would take is marked. The slot under it starts or
    /// restarts the raise delay; `refresh_raise` fires it.
    pub(super) fn drag_over_dock(&mut self, hwnd: HWND, x: Option<i32>, carried: Carried) {
        let slots = self.dock_slots();
        let landing = x.and_then(|x| self.landing(hwnd, x, carried));
        self.file_over = x.map(|_| hwnd);
        if x.is_some() {
            self.drops.takes.set(landing.is_some());
        }
        let (gap, open) = match landing {
            Some(Landing::Pin(gap)) => (Some(gap), None),
            Some(Landing::Open(slot)) => (None, Some(slot)),
            None => (None, None),
        };
        if let Some(dock) = self.surfaces.iter_mut().find(|s| s.window.0 == hwnd) {
            if dock.pin_mark != gap {
                dock.pin_mark = gap;
                dock.live = true;
            }
            let cell =
                open.and_then(|slot| dock::cell_index(dock.dock_buttons, slots, Hit::Slot(slot)));
            let moved = matches!(dock.role, Role::Dock { hover, .. } if hover != cell);
            if moved || (dock.motion.target() > 0.0) != x.is_some() {
                dock.hover_dock(cell, x.is_some());
            }
        }
        let spot = x.filter(|_| gap.is_none()).and_then(|x| {
            let dock = self.dock_at(hwnd)?;
            match dock::hit_at(
                dock.dock_buttons,
                x - dock.bounds.x,
                dock.bounds.width,
                dock.dpi,
                slots,
            )? {
                Hit::Slot(slot) => Some((hwnd.0 as usize, slot)),
                Hit::Button(_) => None,
            }
        });
        self.raise
            .point_after(spot, Instant::now(), dock::RAISE_DELAY);
    }
    /// Runs the dock action of pinned slot `slot` (launch, focus or cycle); with `folder`, only while the slot still
    /// holds that path, since the click that asked may be a moment old.
    pub(super) fn run_pin(&mut self, slot: usize, folder: Option<&str>) {
        let Some(item) = self.dock_items.get(slot) else {
            return;
        };
        if folder.is_some_and(|folder| item.identity != Identity::Executable(folder.to_owned())) {
            return;
        }
        let foreground = dock::foreground_key();
        let recent = crate::preview::background_target(&item.windows);
        match dock::action(item, foreground, recent) {
            // A pin that will not start is named, as in a folder (`open_members`).
            Some(dock::Action::Launch(target)) => {
                let name = crate::pins::display_name(&item.identity);
                launch::open(
                    launch::Target::new(target).named(name),
                    launch::Failure::Name,
                );
            }
            Some(action) => self.run_dock_action(action),
            None => {}
        }
    }
    /// Opens a folder's `members` (or one chosen member): each running one brings its most recent window, each idle
    /// one launches. Launches that fail merge into one named line, told when the worker is done.
    pub(super) fn open_members(&mut self, members: &[DockItem]) {
        let (mut idle, mut stuck) = (Vec::new(), false);
        for member in members {
            match dock::open_action(member, preview::first_window(&member.windows)) {
                Some(dock::Action::Launch(target)) => {
                    let name = crate::pins::display_name(&member.identity);
                    idle.push(launch::Target::new(target).named(name));
                }
                Some(action) => stuck |= !dock::perform(action),
                None => {}
            }
        }
        launch::open_all(idle, launch::Failure::Name);
        if stuck {
            self.show_notice(
                "Can't switch. Try the Windows taskbar.".into(),
                Instant::now(),
            );
        }
    }
    /// A dock click on an app in front with several windows shows its window list now, or closes it when this click's
    /// press just did (`Intent::toggle`). A shortcut key (no dock) keeps cycling. Returns whether the click was this.
    pub(super) fn toggle_windows(&mut self, hwnd: HWND, slot: usize) -> bool {
        let lists = self
            .dock_items
            .get(slot)
            .is_some_and(|item| dock::lists_windows(item, dock::foreground_key()));
        if lists && !hwnd.is_invalid() {
            self.preview.toggle((hwnd.0 as usize, slot), Instant::now());
        }
        lists && !hwnd.is_invalid()
    }
    /// Applies `dock_first` to every dock, each clamped to its own room, and repaints the ones that moved.
    pub(super) fn scroll_docks(&mut self) {
        let slots = self.dock_slots();
        // The wheel's own dock sets the bound for all, so the monitors scroll together.
        let first = self.dock_first;
        for dock in &mut self.surfaces {
            if dock.kind() != SurfaceKind::Dock {
                continue;
            }
            let moved = dock
                .dock_buttons
                .scrolled(first, dock.bounds.width, dock.dpi, slots);
            if moved != dock.dock_buttons {
                dock.dock_buttons = moved;
                dock.live = true;
                if let Role::Dock { hover, .. } = &mut dock.role {
                    *hover = None;
                }
            }
        }
        if let Some(top) = self
            .surfaces
            .iter()
            .filter(|s| s.kind() == SurfaceKind::Dock)
            .map(|s| s.dock_buttons.first)
            .max()
        {
            self.dock_first = top.min(self.dock_first);
        }
    }
    /// Says a pin was refused because the dock holds `MAX_PINS` already (`add_pin`).
    pub(super) fn say_pins_full(&mut self, full: bool) {
        if full {
            self.show_notice("Dock is full. Unpin one first.".into(), Instant::now());
        }
    }
    /// The wheel over a dock's app slot steps through that app's windows: down to the next, up to the previous.
    pub(super) fn wheel_dock(&mut self, message: &MSG) {
        let delta = i32::from((message.wParam.0 >> 16) as u16 as i16);
        let steps = edge::wheel_for(&mut self.wheel, edge::Wheel::Dock, delta);
        let slots = self.dock_slots();
        // Too many pins to fit: the wheel scrolls them (Shift keeps the window stepping).
        let shift = message.wParam.0 & 0x4 != 0; // MK_SHIFT
        let overflow = self.dock_at(message.hwnd).is_some_and(|surface| {
            dock_touch::overflows(
                surface.dock_buttons,
                surface.bounds.width,
                surface.dpi,
                slots,
            )
        });
        if overflow && !shift {
            if steps != 0 {
                self.dock_first = self.dock_first.saturating_add_signed(-steps as isize);
                self.scroll_docks();
            }
            return;
        }
        let hovered = self
            .dock_at(message.hwnd)
            .and_then(|surface| match surface.role {
                Role::Dock {
                    hover: Some(cell), ..
                } => dock::cell(surface.dock_buttons, slots, cell).and_then(Hit::slot),
                _ => None,
            });
        let Some(item) = hovered.and_then(|slot| self.dock_items.get(slot)) else {
            return;
        };
        if steps != 0
            && let Some(key) = dock::wheel_target(item, dock::foreground_key(), steps < 0)
            && !dock::activate_unclicked(key)
        {
            self.show_notice(
                "Can't switch. Try the Windows taskbar.".into(),
                Instant::now(),
            );
        }
    }
    /// A pinned folder's stack above its dock slot: its newest files as rows; a click opens that file and an empty
    /// folder opens in Explorer instead.
    fn open_stack(
        &mut self,
        hwnd: HWND,
        slot: usize,
        folder: &str,
        files: Vec<std::path::PathBuf>,
    ) {
        self.dismiss_preview();
        self.close_menu();
        if !self.dock_at(hwnd).is_some_and(|dock| dock.visible) {
            return;
        }
        let Some((x, bounds, dpi, work)) = self.popup_spot(hwnd, Hit::Slot(slot)) else {
            return;
        };
        if files.is_empty() {
            Self::open_target(launch::Target::new(folder));
            return;
        }
        // Rows draw now; each file's icon is asked of the icon worker and fills in as it arrives.
        let size = self.icon_size().unwrap_or(40);
        let name = std::path::Path::new(folder).file_name().map_or_else(
            || "Folder".into(),
            |name| name.to_string_lossy().into_owned(),
        );
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            windows: Vec::new(),
            identity: Identity::Unavailable(0),
            items: (0..files.len()).map(Item::File).collect(),
            dock_bounds: bounds,
            work,
            dpi,
            app: name,
            titles: files
                .iter()
                .map(|file| {
                    file.file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                })
                .collect(),
            icons: files
                .iter()
                .map(|file| self.stack_icon(file, size))
                .collect(),
            x,
            below: None,
            return_to: dock::foreground_key(),
        };
        self.stack = files;
        match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
            Ok(menu) if take_foreground(menu.hwnd()) => self.menu = Some(menu),
            Ok(_) => eprintln!("Folder stack: Windows kept another app in front; not opened"),
            Err(error) => eprintln!("Folder stack: {error}"),
        }
    }
    /// A listed file's shell icon: cached, or queued on the icon worker (`None` until it arrives).
    fn stack_icon(&mut self, file: &std::path::Path, size: u32) -> Option<Arc<IconPixels>> {
        let identity = Identity::Executable(file.to_string_lossy().into_owned());
        let sources = icons::sources(&identity, None);
        self.icons.icon(&identity, sources, size)
    }
    /// Icons arrived while a folder stack is open: its rows pick them up.
    pub(super) fn fill_stack_icons(&mut self) {
        let open = self.menu.as_ref().is_some_and(|menu| {
            menu.items()
                .iter()
                .any(|item| matches!(item, Item::File(_)))
        });
        let Some(size) = self.icon_size().filter(|_| open) else {
            return;
        };
        let files = self.stack.clone();
        let icons = files
            .iter()
            .map(|file| self.stack_icon(file, size))
            .collect();
        if self
            .menu
            .as_mut()
            .is_some_and(|menu| menu.set_icons(icons).is_err())
        {
            self.close_menu();
        }
    }
    /// Applies one quick setting, then shows the new state in the same popup.
    /// What the short workers left for the host (read on every pass): a folder or the Places rows (`places`), new radio
    /// states for an open quick settings popup in place (`quick::refresh`), and opens that failed.
    pub(super) fn worker_answers(&mut self) {
        if crate::device_battery::changed() {
            self.refresh_battery_popup();
            self.refresh_quick_menu();
        }
        if crate::online_os::changed() {
            self.sync_dock_status();
        }
        if let Some(answer) = crate::places::answer() {
            self.stack_ready(answer);
        }
        for (menu, jump) in crate::jump::answers() {
            self.jump_ready(menu, jump);
        }
        self.network_answers();
        if quick::changed() {
            if quick::airplane_fallback() {
                self.hover_popup = None;
                self.run_dock_action(dock::Action::Launch(
                    "ms-settings:network-airplanemode".into(),
                ));
            }
            self.refresh_quick_menu();
            quick::run_waiting();
        }
        for line in launch::failures() {
            self.show_notice(line, Instant::now());
        }
        if self.native_popup.no_hidden_icons() {
            self.show_notice("No hidden icons to show".into(), Instant::now());
        }
    }
    /// A taskbar button: the shell shortcut it stands for (sent on this click only), or its own popup.
    pub(super) fn press_button(&mut self, hwnd: HWND, button: Button) {
        if button != Button::Places {
            crate::places::invalidate(); // Places asks, and an accepted ask supersedes the older answer itself
            self.pending_popup = None;
        }
        match (button, button.keys()) {
            (Button::Group, _) => self.open_group(hwnd),
            (button, _) if keeps_glance(button) => {
                // A click on the Water tile drinks a glass; its card stays open and refreshes.
                if button == Button::Water {
                    self.press_widget(dock_menu::WidgetAction::WaterAdd);
                }
                self.open_popup(hwnd, button);
            }
            (Button::Places, _) => self.ask_places(hwnd),
            (Button::Tray, _) => self.open_flyout(hwnd, crate::anchored::Kind::Tray),
            (Button::Notices, _) => self.open_flyout(hwnd, crate::anchored::Kind::Notices),
            (Button::Start, _) => self.open_flyout(hwnd, crate::anchored::Kind::Start),
            (Button::Search, _) => self.open_flyout(hwnd, crate::anchored::Kind::Search),
            (_, Some(keys)) => {
                if !dock::send_keys(keys) {
                    eprintln!("Dock button: Windows refused the key input");
                }
            }
            (_, None) => {}
        }
    }
    /// Puts the dock away, as its shortcut does, and says how it comes back.
    fn hide_dock(&mut self) {
        self.dock_away = true;
        self.dock_space_visibility_changed();
        if let Err(error) = self.apply_visibility() {
            eprintln!("Hide dock: {error}");
        }
        self.show_notice(dock_hidden(self.hotkeys.working(2)), Instant::now());
    }
    /// Middle-click on a dock slot does what the owner chose (`dock::middle_click`).
    pub(super) fn middle_click_slot(&mut self, hwnd: HWND, slot: usize) {
        let click = self
            .dock_items
            .get(slot)
            .and_then(|item| dock::middle_click(item, self.settings.middle_click));
        match click {
            Some(dock::Middle::Launch(target)) => {
                self.run_dock_action(dock::Action::Launch(target));
            }
            Some(dock::Middle::Close(key)) => dock::close(&[key]),
            Some(dock::Middle::List) => {
                self.preview.toggle((hwnd.0 as usize, slot), Instant::now());
            }
            None => {}
        }
    }
    /// Right-click on a dock slot opens its menu above it (a gap has none). It needs the
    /// foreground for dismissal; if Windows refuses, no menu opens rather than one that
    /// a click elsewhere could never dismiss.
    pub(super) fn open_menu(&mut self, hwnd: HWND, slot: Option<usize>, lparam: LPARAM) {
        // Outside an app slot (a gap) the dock offers the app menu instead.
        if slot.is_none_or(|slot| slot >= self.dock_items.len()) {
            return self.open_app_menu(hwnd, lparam);
        }
        self.dismiss_preview();
        let (old, return_to) = self.hand_over_menu();
        let target = self
            .dock_at(hwnd)
            .zip(slot)
            .filter(|(dock, _)| dock.visible)
            .and_then(|(_, slot)| Some((slot, self.dock_items.get(slot).cloned()?)));
        let opened =
            target.is_some_and(|(slot, item)| self.open_item_menu(hwnd, slot, item, return_to));
        hand_back(old, return_to, opened);
    }
    /// True when the menu opened and holds the foreground.
    fn open_item_menu(
        &mut self,
        hwnd: HWND,
        slot: usize,
        item: DockItem,
        return_to: Option<WindowKey>,
    ) -> bool {
        self.hover_popup = None;
        let Some((x, bounds, dpi, work)) = self.popup_spot(hwnd, Hit::Slot(slot)) else {
            return false;
        };
        // A folder's own menu, not a member's, has the folder's name.
        let folder = self
            .pins
            .folder(&item.identity)
            .filter(|_| !item.members.is_empty());
        let name = folder.map_or_else(
            || self.pins.label(&item.identity),
            |folder| folder.name.clone(),
        );
        let groupable = !self.group_choices(&item.identity).is_empty();
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot,
            identity: item.identity.clone(),
            windows: item.windows.clone(),
            items: std::iter::once(Item::Title)
                .chain(dock_menu::items(&item, &self.pins, groupable))
                .collect(),
            dock_bounds: bounds,
            work,
            dpi,
            app: name.clone(),
            titles: vec![name],
            icons: Vec::new(),
            x,
            below: None,
            return_to,
        };
        match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
            Ok(menu) if take_foreground(menu.hwnd()) => {
                if menu.items().contains(&Item::NewInstance) {
                    crate::jump::ask(menu.hwnd().0 as isize, &menu.identity);
                }
                self.menu = Some(menu);
                return true;
            }
            Ok(_) => eprintln!("Dock menu: Windows kept another app in front; not opened"),
            Err(error) => eprintln!("Dock menu: {error}"),
        }
        false
    }
    /// The app's jump list arrived: its rows join the menu that asked, if that one is still open.
    fn jump_ready(&mut self, asked: isize, jump: crate::jump::Jump) {
        let open = |menu: &dock_menu::Menu| menu.hwnd().0 as isize == asked;
        if !self.menu.as_ref().is_some_and(open) {
            return;
        }
        self.stack = jump.files.iter().map(|(_, path)| path.into()).collect();
        let icons = match self.icon_size() {
            Some(size) => (self.stack.clone().iter())
                .map(|file| self.stack_icon(file, size))
                .collect(),
            None => Vec::new(),
        };
        if let Some(menu) = &mut self.menu
            && let Err(error) = menu.add_jump(jump, icons)
        {
            eprintln!("Jump list: {error}");
            self.close_menu();
        }
    }
    /// The pin `identity` stands for when it joins a folder: its pin, else itself.
    fn group_source(&self, identity: &Identity) -> Identity {
        self.dock_items
            .iter()
            .flat_map(|tile| std::iter::once(tile).chain(tile.members.iter()))
            .find(|candidate| candidate.identity == *identity)
            .and_then(|source| dock::pinned_as(source, &self.pins))
            .unwrap_or_else(|| identity.clone())
    }
    /// The dock items app `identity` can join into a folder: launchable, not itself, and `Pins::can_group` says yes
    /// (the same check the drag uses, so a choice never fails when picked).
    fn group_choices(&self, identity: &Identity) -> Vec<&DockItem> {
        let source = self.group_source(identity);
        self.dock_items
            .iter()
            .filter(|target| {
                target.identity != *identity
                    && crate::pins::launch_target(&target.identity).is_some()
                    && self.pins.can_group(
                        &source,
                        &dock::pinned_as(target, &self.pins)
                            .unwrap_or_else(|| target.identity.clone()),
                    )
            })
            .collect()
    }
    /// Right-click on the notch, or on the dock outside an app slot: Settings and Quit, below the notch or
    /// above the dock. Needs the foreground like the slot menu.
    pub(super) fn open_app_menu(&mut self, hwnd: HWND, lparam: LPARAM) {
        self.open_context_menu(hwnd, lparam, None);
    }

    pub(super) fn open_context_menu(
        &mut self,
        hwnd: HWND,
        lparam: LPARAM,
        shelf: Option<(Vec<Item>, String)>,
    ) {
        self.dismiss_preview();
        let (old, return_to) = self.hand_over_menu();
        let opened = self.context_menu(hwnd, lparam, shelf, return_to);
        hand_back(old, return_to, opened);
    }
    /// True when the menu opened and holds the foreground.
    fn context_menu(
        &mut self,
        hwnd: HWND,
        lparam: LPARAM,
        shelf: Option<(Vec<Item>, String)>,
        return_to: Option<WindowKey>,
    ) -> bool {
        let Some(surface) = self
            .surfaces
            .iter()
            .find(|s| s.window.0 == hwnd && s.visible)
        else {
            return false;
        };
        let Some((work, dpi)) = self
            .monitors
            .iter()
            .find(|m| m.device == surface.monitor)
            .map(|m| match surface.kind() {
                SurfaceKind::Dock => (m.work, m.dpi),
                SurfaceKind::Notch => (m.work, surface.dpi),
            })
        else {
            return false;
        };
        let below = (surface.kind() == SurfaceKind::Notch).then(|| {
            let media = self.pages.track(&self.media).is_some();
            let shape = layout::notch_shape(surface.motion.value(Instant::now()), media);
            surface.bounds.y + (shape.height * surface.dpi as f32 / 96.0).round() as i32
        });
        let (mut items, shelf_target) = match shelf {
            Some((items, target)) => (items, Some(target)),
            None => (dock_menu::APP_ITEMS.to_vec(), None),
        };
        // A prayer's edit menu carries its title ("Asr, Sun 20 Dec") where a shelf menu carries its target.
        let prayer = items
            .iter()
            .any(|i| matches!(i, Item::PrayerMark(_) | Item::PrayerLog));
        let title = shelf_target.clone().filter(|_| prayer);
        let shelf_target = shelf_target.filter(|_| !prayer);
        if surface.kind() == SurfaceKind::Dock {
            items.splice(0..0, [Item::Routine(RoutineRow::New), Item::HideDock]);
        }
        // The dock offers its Downloads stack until it is pinned.
        if surface.kind() == SurfaceKind::Dock
            && let Some(path) = crate::places::downloads()
            && self.pins.position(&Identity::Executable(path)).is_none()
        {
            items.insert(0, Item::PinDownloads);
        }
        let shelf_menu = surface.kind() == SurfaceKind::Notch && self.page() == Tab::Shelf;
        if shelf_menu && !self.shelf.copied && self.shelf.removed.is_some() {
            items.push(Item::UndoShelf);
        }
        let titles = if surface.kind() == SurfaceKind::Dock {
            menu_words(&items, "", self.hotkeys.working(2).as_deref())
        } else {
            Vec::new()
        };
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: dock_menu::APP,
            windows: Vec::new(),
            identity: shelf_target.map_or(Identity::Unavailable(0), Identity::Executable),
            items,
            dock_bounds: surface.bounds,
            work,
            dpi,
            app: title.unwrap_or_else(|| if shelf_menu { "Shelf" } else { "ROQA" }.into()),
            titles,
            icons: Vec::new(),
            x: surface.bounds.x + point(lparam).0,
            below,
            return_to,
        };
        match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
            Ok(menu) if take_foreground(menu.hwnd()) => {
                self.menu = Some(menu);
                // The panel the pointer had opened closes, so the menu does not sit on it.
                self.surfaces
                    .iter_mut()
                    .for_each(|s| s.set_notch_hover(false));
                return true;
            }
            Ok(_) => eprintln!("App menu: Windows kept another app in front; not opened"),
            Err(error) => eprintln!("App menu: {error}"),
        }
        false
    }
    /// Shelf > Copied right-click: a clip under the pointer offers its QR code. The clip's text rides in the menu's
    /// identity, so a copy arriving meanwhile cannot shift which clip is meant. Memory only, never logged.
    pub(super) fn copied_menu_at(&mut self, notch: usize, lparam: LPARAM) -> bool {
        let surface = &self.surfaces[notch];
        let (x, y) = point(lparam);
        let live = self.pages.track(&self.media).is_some();
        let progress = surface.motion.value(Instant::now());
        let (width, dpi, hwnd) = (surface.bounds.width, surface.dpi, surface.window.0);
        let clips = &self.shelf.clips;
        let Some(text) = (self.page() == Tab::Shelf)
            .then(|| {
                let count = clips.items().len();
                layout::list_at(width, dpi, progress, live, count, (x, y))
            })
            .flatten()
            .and_then(|slot| clips.visible().get(slot))
            .map(|clip| clip.text.clone())
        else {
            return false;
        };
        self.open_context_menu(hwnd, lparam, Some((vec![Item::ShowQr], text)));
        true
    }
    /// Show QR code: the card replaces the closing menu in one step, so its notch owner never lapses. Too long
    /// or unencodable text gives a notice and no card.
    fn open_qr(&mut self, menu: &dock_menu::Menu, text: &str) {
        let rows = match clipboard::qr(text) {
            Ok(rows) => rows,
            Err(notice) => {
                dock::restore_foreground(menu.hwnd(), menu.return_to);
                self.show_notice(notice.into(), Instant::now());
                return;
            }
        };
        let media = self.pages.track(&self.media).is_some();
        let Some((surface, work)) = self
            .surfaces
            .iter()
            .find(|s| s.window.0 == menu.dock() && s.visible)
            .and_then(|s| {
                let work = self.monitors.iter().find(|m| m.device == s.monitor)?.work;
                Some((s, work))
            })
        else {
            dock::restore_foreground(menu.hwnd(), menu.return_to);
            return;
        };
        // The panel closes under the card, so it hangs from the collapsed pill, not the live shape.
        let pill = layout::notch_shape(0.0, media).height * surface.dpi as f32 / 96.0;
        let mut spec = dock_menu::qr_card(
            menu.dock(),
            surface.bounds,
            surface.bounds.y + pill.round() as i32,
            work,
            surface.dpi,
            format!("{}\n{rows}", clipboard::preview(text)),
        );
        spec.return_to = menu.return_to;
        match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
            Ok(card) if take_foreground(card.hwnd()) => self.menu = Some(card),
            Ok(_) => dock::restore_foreground(menu.hwnd(), menu.return_to),
            Err(error) => {
                eprintln!("QR card: {error}");
                dock::restore_foreground(menu.hwnd(), menu.return_to);
            }
        }
    }
    /// A menu about to be replaced: it keeps the foreground until the new one takes it, and passes on where the
    /// foreground goes back to. Handing it back first can raise an always-on-top window over the dock and leave
    /// Windows refusing the new menu.
    fn hand_over_menu(&mut self) -> (Option<dock_menu::Menu>, Option<WindowKey>) {
        if self.pending_popup.take().is_some() {
            crate::places::invalidate();
        }
        let old = self.menu.take();
        let return_to = old
            .as_ref()
            .map_or_else(dock::foreground_key, |menu| menu.return_to);
        (old, return_to)
    }
    /// Ends the open menu, giving the foreground back to the window it came from if the menu still holds it.
    fn close_menu(&mut self) {
        if self.pending_popup.take().is_some() {
            crate::places::invalidate();
        }
        if let Some(menu) = self.menu.take() {
            dock::restore_foreground(menu.hwnd(), menu.return_to);
        }
    }
    /// Input for the open menu. Returns true when the message is consumed.
    pub(super) fn menu_message(&mut self, message: &MSG) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        let own = message.hwnd == menu.hwnd();
        let (dock, toggles) = (menu.dock(), toggled_by(menu.items()));
        match menu.message(message) {
            Event::Ignored => false,
            Event::Consumed | Event::Mute(_) => true,
            // The only sliders in a menu that is not a hover popup are a routine's.
            Event::Level(_, percent) => {
                self.set_routine_level(percent);
                true
            }
            // A right press on the dock opens the next menu on its release: this one keeps the foreground until
            // then (`hand_over_menu`), or the window it returns to (always-on-top) can rise over the dock and
            // take that release.
            Event::Dismiss
                if message.message == WM_RBUTTONDOWN && self.dock_at(message.hwnd).is_some() =>
            {
                false
            }
            Event::Dismiss => {
                let hit = self
                    .dock_at(message.hwnd)
                    .and_then(|surface| surface.dock_hit(message.lParam, self.dock_slots()));
                self.swallow_up = toggle_press(toggles, dock, message, hit);
                self.close_menu();
                own // a press on another ROQA window still reaches it
            }
            Event::Choose(item) => {
                self.run_menu(item);
                true
            }
        }
    }
    /// Takes the pending toggle-close: true when this release belongs to the press that closed the button's popup.
    pub(super) fn swallow_release(&mut self, hwnd: HWND, hit: Option<Hit>) -> bool {
        self.swallow_up
            .take()
            .is_some_and(|(dock, button)| dock == hwnd && hit == Some(Hit::Button(button)))
    }
    /// Does the chosen action on the slot's app, if the slot still holds it. A new instance leaves the
    /// foreground to the app it starts; the rest return it to the window the menu came from.
    fn run_menu(&mut self, item: Item) {
        let Some(mut menu) = self.menu.take() else {
            return;
        };
        if item == Item::Rename {
            let name = self.pins.given_name(&menu.identity);
            if let Some(name) = name.map(str::to_owned) {
                if let Err(error) = menu.rename(&name) {
                    eprintln!("Folder name: {error}");
                }
                self.menu = Some(menu);
            }
            return;
        }
        if let Item::Routine(row) = item {
            return self.press_routine_row(menu, row);
        }
        if item == Item::ShowQr {
            if let Identity::Executable(text) = &menu.identity {
                self.open_qr(&menu, text);
            }
            return;
        }
        if item == Item::Group {
            let choices = self.group_choices(&menu.identity);
            let labels = choices
                .iter()
                .map(|target| {
                    self.pins.folder(&target.identity).map_or_else(
                        || {
                            format!(
                                "New folder with {}",
                                crate::pins::display_name(&target.identity)
                            )
                        },
                        |folder| format!("Add to {}", folder.name),
                    )
                })
                .collect();
            if !choices.is_empty() {
                menu.targets = choices
                    .iter()
                    .map(|target| {
                        dock::pinned_as(target, &self.pins)
                            .unwrap_or_else(|| target.identity.clone())
                    })
                    .collect();
                let actions = (0..menu.targets.len()).map(Item::GroupTarget).collect();
                if let Err(error) = menu.relist(actions, labels, Vec::new()) {
                    eprintln!("Dock folder: {error}");
                }
                self.menu = Some(menu);
            } else {
                // The choices went away since the menu opened.
                dock::restore_foreground(menu.hwnd(), menu.return_to);
            }
            return;
        }
        let name = (item == Item::SaveName).then(|| menu.edited_name());
        if let Some(name) = name {
            self.change_pins(|pins| pins.rename(&menu.identity, &name));
            if menu.slot == dock_menu::APP {
                return self.show_routine_page(menu, None); // a new routine goes on to its steps
            }
            dock::restore_foreground(menu.hwnd(), menu.return_to);
            return;
        }
        if let Item::GroupTarget(index) = item {
            if let Some(target) = menu.targets.get(index).cloned() {
                let source = self.group_source(&menu.identity);
                let full = self.pins.group_full(&source, &target);
                self.change_pins(|pins| pins.group(&source, &target));
                self.say_pins_full(full);
            }
            dock::restore_foreground(menu.hwnd(), menu.return_to);
            return;
        }
        // What these start takes the foreground itself.
        if !matches!(
            item,
            Item::NewInstance
                | Item::OpenFileLocation
                | Item::File(_)
                | Item::Task(_)
                | Item::RunAdmin
        ) || (menu.slot == dock_menu::APP)
        {
            dock::restore_foreground(menu.hwnd(), menu.return_to);
        }
        if menu.slot == dock_menu::APP {
            match item {
                Item::WindowsLink(dock_menu::WindowsLink::ScreenText) => {
                    self.start_screen_text(Some(menu.dock()));
                }
                Item::WindowsLink(link) => {
                    Self::open_target(launch::Target::new(link.details().1));
                }
                Item::Settings => {
                    if let Err(error) = self.open_settings() {
                        eprintln!("Settings: {error}");
                    }
                }
                // SAFETY: a scalar quit request to this thread's own message loop.
                Item::Quit => unsafe { PostQuitMessage(0) },
                Item::File(index) => {
                    if let Some(file) = self.stack.get(index) {
                        Self::open_target(launch::Target::new(file.to_string_lossy()));
                    }
                }
                Item::PinDownloads => {
                    if let Some(path) = crate::places::downloads() {
                        let mut full = false;
                        self.change_pins(|pins| {
                            add_pin(pins, Identity::Executable(path), &mut full)
                        });
                        self.say_pins_full(full);
                    }
                }
                Item::Place(index) => {
                    if let Some(place) = self.places.get(index) {
                        Self::open_target(launch::Target::new(&place.target));
                    }
                }
                Item::Eject(index) => {
                    // A row that no longer matches the listed places does nothing; the worker checks the identity itself.
                    if let Some(volume) =
                        self.places.get(index).and_then(|place| place.eject.clone())
                    {
                        let letter = volume.letter;
                        let text = if crate::system_os::eject_volume_in_background(volume) {
                            format!("Ejecting {letter}:")
                        } else {
                            "Still ejecting another drive.".into()
                        };
                        self.show_notice(text, Instant::now());
                    }
                }
                Item::RemoveShelf => {
                    if let Identity::Executable(path) = &menu.identity {
                        self.remove_shelf_entry(path);
                    }
                }
                Item::UndoShelf => self.undo_shelf_removal(),
                Item::HideButton(button) => self.hide_button(button),
                Item::HideDock => self.hide_dock(),
                Item::PrayerMark(_) | Item::PrayerLog => self.prayer_menu(item),
                _ => self.window_action(item),
            }
            return;
        }
        let target = self
            .dock_items
            .get(menu.slot)
            .and_then(|tile| {
                if menu.items().contains(&Item::RemoveMember) {
                    tile.members
                        .iter()
                        .find(|member| member.identity == menu.identity)
                } else {
                    Some(tile)
                }
            })
            .filter(|target| {
                dock_menu::describes(
                    &menu.identity,
                    menu.items(),
                    &menu.windows,
                    Some(target),
                    &self.pins,
                )
            })
            .cloned();
        let Some(target) = target else {
            return;
        };
        match item {
            Item::OpenFolder => self.open_members(&target.members),
            Item::Dissolve => {
                let members: Vec<_> = target
                    .members
                    .iter()
                    .filter_map(|member| dock::pinned_as(member, &self.pins))
                    .collect();
                self.change_pins(|pins| {
                    members
                        .iter()
                        .fold(false, |changed, member| pins.ungroup(member) || changed)
                });
            }
            Item::RemoveMember => {
                let identity = dock::pinned_as(&target, &self.pins).unwrap_or(target.identity);
                self.change_pins(|pins| pins.ungroup(&identity));
            }
            Item::Close(_)
            | Item::OnTop(_)
            | Item::OffTop(_)
            | Item::Minimize(_)
            | Item::Maximize(_)
            | Item::Restore(_)
            | Item::MoveOn(_) => self.window_action(item),
            Item::CloseAll => dock::close(&menu.windows),
            Item::NewInstance => {
                if let Some(launch) = crate::pins::launch_target(&target.identity) {
                    self.run_dock_action(dock::Action::Launch(launch));
                }
            }
            Item::File(index) => {
                if let Some((_, path)) = menu.jump.files.get(index) {
                    let target = match &menu.jump.program {
                        Some(program) => launch::Target {
                            parameters: Some(launch::quote_path(path)),
                            ..launch::Target::new(program)
                        },
                        // shortcut: a packaged app's file opens in its default app; IApplicationActivationManager
                        // could name the app if people miss that.
                        None => launch::Target::new(path),
                    };
                    Self::open_target(launch::Target {
                        check: Some(path.clone()),
                        ..target
                    });
                }
            }
            Item::Task(index) => {
                if let Some(task) = menu.jump.tasks.get(index) {
                    Self::open_target(launch::Target {
                        parameters: Some(task.arguments.clone()),
                        admin: task.admin,
                        ..launch::Target::new(&task.program)
                    });
                }
            }
            Item::RunAdmin => {
                if let Some(program) = &menu.jump.program {
                    Self::open_target(launch::Target {
                        admin: true,
                        ..launch::Target::new(program)
                    });
                }
            }
            Item::OpenFileLocation => match dock_menu::file_location(&target.identity) {
                Some(exe) => Self::open_target(launch::Target::reveal_local(&exe)),
                None => self.show_notice(launch::COULD_NOT.into(), Instant::now()),
            },
            Item::Pin | Item::Unpin => {
                let identity = dock::pinned_as(&target, &self.pins).unwrap_or(target.identity);
                let mut full = false;
                self.change_pins(|pins| {
                    if item == Item::Unpin {
                        pins.remove(&identity)
                    } else {
                        add_pin(pins, identity, &mut full)
                    }
                });
                self.say_pins_full(full);
            }
            Item::Hide => {
                let name = self.pins.label(&target.identity);
                self.change_pins(|pins| pins.hide(target.identity));
                self.say_hidden(&name);
            }
            Item::Title
            | Item::HideButton(_)
            | Item::HideDock
            | Item::Settings
            | Item::Quit
            | Item::Quick(_)
            | Item::QuickTile(..)
            | Item::WindowsLink(_)
            | Item::Place(_)
            | Item::Eject(_)
            | Item::PinDownloads
            | Item::RemoveShelf
            | Item::ShowQr
            | Item::UndoShelf
            | Item::PrayerMark(_)
            | Item::PrayerLog
            | Item::Group
            | Item::GroupTarget(_)
            | Item::Routine(_)
            | Item::Rename
            | Item::SaveName
            | Item::Member(_)
            | Item::MemberMenu(_)
            | Item::Label
            | Item::Battery
            | Item::Limit(_)
            | Item::LimitHead
            | Item::LimitWait
            | Item::Refresh(_)
            | Item::Moon(..)
            | Item::Qr
            | Item::Pair
            | Item::CalendarWeek(..)
            | Item::Widget(_)
            | Item::Head
            | Item::Note
            | Item::Hero(_)
            | Item::Hours
            | Item::Glass(..)
            | Item::Ring(..)
            | Item::Wait(_)
            | Item::Slot(_)
            | Item::Month(_)
            | Item::Meter(_)
            | Item::Level(..)
            | Item::LevelState(_)
            | Item::Tile(_)
            | Item::Device(..) => {}
        }
    }
    /// "Hide this button": its switch in Settings goes off.
    fn hide_button(&mut self, button: Button) {
        let hidden = self.change_settings(|settings| {
            if let Some(shown) = settings.button_switch(button) {
                *shown = false;
            }
        });
        match hidden {
            Ok(()) => self.say_hidden(button.name()),
            Err(error) => eprintln!("Hide button: {error}"),
        }
    }
    /// Where something just hidden from the dock is found again.
    fn say_hidden(&mut self, name: &str) {
        self.show_notice(
            format!("{name} hidden\nSettings, Dock brings it back."),
            Instant::now(),
        );
    }
    /// A menu row that acts on one window.
    fn window_action(&mut self, item: Item) {
        match item {
            Item::Close(key) => dock::close(&[key]),
            Item::OnTop(key) => dock::set_on_top(key, true),
            Item::OffTop(key) => dock::set_on_top(key, false),
            Item::Minimize(key) => self.run_dock_action(dock::Action::Minimize(key)),
            Item::Maximize(key) => self.run_dock_action(dock::Action::Maximize(key)),
            Item::Restore(key) => self.run_dock_action(dock::Action::Restore(key)),
            Item::MoveOn(key) => {
                // The displays as they are now: one unplugged since the menu opened is no destination.
                let done = crate::native_window::foreground_monitor(key)
                    .and_then(|device| crate::topology::next_display(&self.monitors, &device))
                    .is_some_and(|(from, to)| dock::move_to(key, from, to));
                if !done {
                    self.show_notice("Windows couldn't move this window.".into(), Instant::now());
                }
            }
            _ => {}
        }
    }
    /// Right-click on a window in a preview: its own menu, above the dock at the pointer.
    pub(super) fn open_window_menu(&mut self, hwnd: HWND, slot: usize, asked: preview::Asked) {
        let (old, return_to) = self.hand_over_menu();
        let opened =
            self.popup_spot(hwnd, Hit::Slot(slot))
                .is_some_and(|(_, dock_bounds, dpi, work)| {
                    let spec = dock_menu::Spec {
                        dock: hwnd,
                        slot: dock_menu::APP,
                        windows: Vec::new(),
                        identity: Identity::Unavailable(0),
                        items: dock_menu::preview_items(asked.window),
                        dock_bounds,
                        work,
                        dpi,
                        app: asked.title.clone(),
                        titles: vec![asked.title],
                        icons: Vec::new(),
                        x: asked.x,
                        below: None,
                        return_to,
                    };
                    match dock_menu::Menu::open(&self.graphics, self.palette, spec) {
                        Ok(menu) if take_foreground(menu.hwnd()) => {
                            self.menu = Some(menu);
                            return true;
                        }
                        Ok(_) => {
                            eprintln!("Window menu: Windows kept another app in front; not opened")
                        }
                        Err(error) => eprintln!("Window menu: {error}"),
                    }
                    false
                });
        hand_back(old, return_to, opened);
    }
    /// Ends the open menu once it no longer describes the dock (its slot changed, or a full-screen app hid
    /// the dock), and repaints it when its highlight moved. Nothing open costs one check.
    pub(super) fn refresh_menu(&mut self) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        let shown = self
            .surfaces
            .iter()
            .any(|s| s.window.0 == menu.dock() && s.visible);
        // The app menu (`dock_menu::APP`) describes no dock item, so only its surface being shown matters.
        let current = shown
            && (menu.slot == dock_menu::APP
                || dock_menu::describes(
                    &menu.identity,
                    menu.items(),
                    &menu.windows,
                    self.dock_items.get(menu.slot),
                    &self.pins,
                ));
        if !current || menu.paint().is_err() {
            self.close_menu();
        }
    }
}

/// What a drop on the dock does.
enum Landing {
    /// Pins at this gap among the pinned apps.
    Pin(usize),
    /// Opens with the app in this slot.
    Open(usize),
}

/// What opens files dropped on a dock item.
#[derive(Debug, PartialEq, Eq)]
enum Opener<'a> {
    /// Its program, started with the files.
    Program(&'a str),
    /// Its app ID: a packaged app, or one that is not running, whose program Windows is asked for (`launch`).
    App(&'a str),
}

/// None for a group of apps, a folder, a routine and an app Windows cannot name. Nothing on disk is looked at: this runs
/// as a drag moves, and a program that is gone fails on `launch`'s worker.
fn opener(item: &DockItem) -> Option<Opener<'_>> {
    let program = |path: &str| {
        std::path::Path::new(path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    };
    if !item.members.is_empty() {
        return None;
    }
    match (&item.identity, item.executable.as_deref()) {
        (Identity::Application(id), _) if id.contains('!') => Some(Opener::App(id)),
        (Identity::Executable(path), _) => program(path).then_some(Opener::Program(path)),
        (_, Some(path)) if program(path) => Some(Opener::Program(path)),
        (Identity::Application(id), _) => Some(Opener::App(id)),
        _ => None,
    }
}

/// Tiles whose popup a click keeps open when the hover glance already shows it: the six widgets, the moon, Limits and
/// the status button. A second click never closes them; only the pointer leaving or Esc does. The Group button's press
/// keeps its card too, and its release closes it (`open_group`).
fn keeps_glance(button: Button) -> bool {
    button.widget().is_some()
        || matches!(
            button,
            Button::Moon | Button::Limits | Button::Quick | Button::Group
        )
}
/// A hover popup is the one `hit` on `hwnd` asks for, and is not closing.
fn shows(origin: Option<Hit>, closing: bool, popup_dock: HWND, hit: Hit, hwnd: HWND) -> bool {
    origin == Some(hit) && !closing && popup_dock == hwnd
}
/// The battery popup's lines: the laptop first (on one that has a battery), then each connected device.
pub(super) fn battery_rows() -> Vec<String> {
    let laptop = crate::power::Raw::read().and_then(super::command_center::laptop_row);
    laptop
        .into_iter()
        .chain(crate::device_battery::listed())
        .collect()
}

/// The dock button whose own popup lists these rows, so a second click on it closes that popup.
fn toggled_by(items: &[Item]) -> Option<Button> {
    match items.first()? {
        Item::Quick(_) => Some(Button::Quick),
        Item::Place(_) => Some(Button::Places),
        _ => None,
    }
}
/// A left press on the very button (on the very dock) that opened the popup: its release must not reopen it.
fn toggle_press(
    toggles: Option<Button>,
    dock: HWND,
    message: &MSG,
    hit: Option<Hit>,
) -> Option<(HWND, Button)> {
    toggles
        .filter(|&button| {
            message.message == WM_LBUTTONDOWN
                && message.hwnd == dock
                && hit == Some(Hit::Button(button))
        })
        .map(|button| (dock, button))
}
/// Adds a pin at the end. A refusal at the `MAX_PINS` cap sets `full`, so the caller says so (`say_pins_full`)
/// instead of failing silently; a duplicate or unpinnable target stays quiet.
pub(super) fn add_pin(pins: &mut Pins, identity: Identity, full: &mut bool) -> bool {
    match pins.add(identity) {
        Ok(_) => true,
        Err(error) => {
            *full |= error == crate::pins::PinError::Full;
            false
        }
    }
}
/// The words of a dock menu's rows: its `title`, and beside Hide dock the shortcut that does the same (`keys`).
fn menu_words(items: &[Item], title: &str, keys: Option<&str>) -> Vec<String> {
    items
        .iter()
        .map(|item| match (item, keys) {
            (Item::Title, _) => title.to_owned(),
            (Item::HideDock, Some(keys)) => format!("{}\t{keys}", item.label()),
            _ => item.label().to_owned(),
        })
        .collect()
}
/// What the notch says once Hide dock has put the dock away: its shortcut while that works, else the pill that stands
/// where the dock was (`dock_pill.rs`).
fn dock_hidden(keys: Option<String>) -> String {
    match keys {
        Some(keys) => format!("Dock hidden\n{keys} brings it back."),
        None => "Dock hidden\nThe small arrow below brings it back.".into(),
    }
}
/// Ends a menu `hand_over_menu` took out: once a new menu holds the foreground it just closes; otherwise the
/// foreground goes back where it came from.
fn hand_back(old: Option<dock_menu::Menu>, return_to: Option<WindowKey>, opened: bool) {
    if let Some(old) = old.filter(|_| !opened) {
        dock::restore_foreground(old.hwnd(), return_to);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DockItem, Identity, Opener, Pins, add_pin, dock_hidden, keeps_glance, menu_words, opener,
        shows, toggle_press, toggled_by,
    };
    use crate::dock::{Button, Hit};
    use crate::dock_menu::{Item, Quick};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_LBUTTONDOWN, WM_RBUTTONDOWN};

    #[test]
    fn hiding_the_dock_names_a_way_back_that_works() {
        for (keys, way) in [
            (Some("Ctrl+Alt+D".to_owned()), "Ctrl+Alt+D brings it back."),
            (None, "The small arrow below brings it back."),
        ] {
            let said = dock_hidden(keys);
            assert_eq!(said, format!("Dock hidden\n{way}"));
            assert!(way.split_whitespace().count() <= 7);
        }
    }

    #[test]
    fn hide_dock_says_its_shortcut_only_while_that_works() {
        let items = [Item::Title, Item::HideDock, Item::Quit];
        assert_eq!(
            menu_words(&items, "Search", Some("Ctrl+Alt+D")),
            ["Search", "Hide dock\tCtrl+Alt+D", "Quit ROQA"]
        );
        assert_eq!(menu_words(&items, "Search", None)[1], "Hide dock");
    }

    #[test]
    fn a_second_press_on_the_same_button_closes_its_popup() {
        let (dock, other) = (HWND(1 as _), HWND(2 as _));
        let press = |hwnd, message| MSG {
            hwnd,
            message,
            ..Default::default()
        };
        let quick = toggled_by(&[Item::Quick(Quick::Lock)]);
        let at = |button| Some(Hit::Button(button));
        let left = press(dock, WM_LBUTTONDOWN);
        assert_eq!(
            toggle_press(quick, dock, &left, at(Button::Quick)),
            Some((dock, Button::Quick))
        );
        // Another button switches menus, another dock or a right press opens nothing new here.
        assert_eq!(toggle_press(quick, dock, &left, at(Button::Limits)), None);
        let elsewhere = press(other, WM_LBUTTONDOWN);
        assert_eq!(
            toggle_press(quick, dock, &elsewhere, at(Button::Quick)),
            None
        );
        let right = press(dock, WM_RBUTTONDOWN);
        assert_eq!(toggle_press(quick, dock, &right, at(Button::Quick)), None);
        // An app's own menu is not a button popup.
        assert_eq!(toggled_by(&[Item::Pin]), None);
        assert_eq!(toggled_by(&[Item::Place(0)]), Some(Button::Places));
    }

    #[test]
    fn a_click_keeps_the_hover_popup_of_every_glance_tile() {
        // Widgets, moon, Limits and the status button: hover opens, a click keeps it, never a flip.
        for button in Button::WIDGETS.into_iter().chain([
            Button::Moon,
            Button::Limits,
            Button::Quick,
            Button::Group,
        ]) {
            assert!(keeps_glance(button), "{button:?}");
        }
        assert!(!keeps_glance(Button::Places));
    }

    #[test]
    fn a_click_keeps_only_the_popup_of_its_own_tile_on_its_own_dock() {
        let (dock, other) = (HWND(1 as _), HWND(2 as _));
        let hit = |button| Hit::Button(button);
        let own = Some(hit(Button::Water));
        assert!(shows(own, false, dock, hit(Button::Water), dock));
        assert!(!shows(own, true, dock, hit(Button::Water), dock), "closing");
        assert!(
            !shows(own, false, dock, hit(Button::Timer), dock),
            "another widget replaces it"
        );
        assert!(
            !shows(own, false, dock, hit(Button::Water), other),
            "another dock"
        );
    }

    #[test]
    fn files_open_with_a_pinned_app_whether_it_runs_or_not() {
        let app = |id: &str| DockItem::idle(Identity::Application(id.into()));
        // Pinned by its ID and closed: only Windows knows its program.
        let mut brave = app("Brave");
        assert_eq!(opener(&brave), Some(Opener::App("Brave")));
        brave.executable = Some(r"c:\brave.exe".into());
        assert_eq!(opener(&brave), Some(Opener::Program(r"c:\brave.exe")));
        // A packaged app's program cannot be started with files, running or not.
        let mut claude = app("Claude_pzs8sxrjxfjjc!Claude");
        claude.executable = Some(r"c:\claude.exe".into());
        assert_eq!(
            opener(&claude),
            Some(Opener::App("Claude_pzs8sxrjxfjjc!Claude"))
        );
        let exe = DockItem::idle(Identity::Executable(r"c:\a.EXE".into()));
        assert_eq!(opener(&exe), Some(Opener::Program(r"c:\a.EXE")));
    }
    #[test]
    fn a_folder_a_group_and_a_routine_open_no_files() {
        let folder = DockItem::idle(Identity::Executable(r"c:\photos".into()));
        assert_eq!(opener(&folder), None);
        assert_eq!(opener(&DockItem::idle(Identity::Routine(1))), None);
        let mut group = DockItem::idle(Identity::Application("Brave".into()));
        group.members = vec![folder];
        assert_eq!(opener(&group), None);
    }
    #[test]
    fn a_pin_refused_at_the_cap_is_reported_and_leaves_the_pins_alone() {
        let (mut pins, mut full) = (Pins::default(), false);
        let app = |id: String| Identity::Application(id);
        for id in 0..crate::pins::MAX_PINS {
            assert!(add_pin(&mut pins, app(id.to_string()), &mut full));
        }
        // A duplicate stays quiet; only the cap asks for the notice.
        assert!(!add_pin(&mut pins, app("0".into()), &mut full) && !full);
        let before = pins.clone();
        assert!(!add_pin(&mut pins, app("one-too-many".into()), &mut full) && full);
        assert_eq!(pins, before);
    }
}
