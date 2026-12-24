//! Routines (`routine.rs`): what their dock icon runs, and the pages that edit their steps. The pages take the place
//! of the routine's menu, and each change is saved at once without doing it.

use super::{command_center::Awake, *};
use crate::{
    brightness::{Reading, Target},
    dock_menu::RoutineRow,
    routine::{MAX_APPS, MINUTES, Output, Routine, Step},
    theme::Theme,
};

/// Where a slider starts when nothing says the level now.
const START_LEVEL: u8 = 50;

/// What a run still waits for: the theme, which the host's loop applies, and the screens asked for their brightness.
#[derive(Default)]
pub(super) struct Running {
    theme: Option<Theme>,
    screens: Option<Screens>,
}
struct Screens {
    percent: u8,
    asked: Vec<Target>,
    /// One screen took the level.
    any: bool,
}
impl Screens {
    /// Takes one answer: whether to write the level to that screen, and whether it was the last with none to write to.
    fn answer(&mut self, reading: &Reading) -> (bool, bool) {
        let Some(at) = self.asked.iter().position(|t| *t == reading.target) else {
            return (false, false);
        };
        self.asked.remove(at);
        self.any |= reading.percent.is_some();
        (
            reading.percent.is_some(),
            self.asked.is_empty() && !self.any,
        )
    }
}

/// What the pages offer: the dock's apps and the sound outputs, each with the name it is listed by.
struct Offer {
    apps: Vec<String>,
    outputs: Vec<String>,
    /// The levels now, where a slider not set yet stands.
    volume: u8,
}

/// The rows of the page of `step`, or of the list of steps.
fn page(
    step: Option<Step>,
    routine: &Routine,
    (apps, outputs): (&[Identity], &[Output]),
    offer: Offer,
) -> (Vec<Item>, Vec<String>) {
    let Some(step) = step else {
        let steps = Step::ALL.into_iter().map(|step| {
            let value = routine.value(step).unwrap_or_else(|| "\u{2013}".into());
            (
                Item::Routine(RoutineRow::Step(step)),
                format!("{}\t{value}", step.label()),
            )
        });
        let head = (Item::Routine(RoutineRow::Head), routine.name.clone());
        return std::iter::once(head).chain(steps).unzip();
    };
    let back = Item::Routine(RoutineRow::Back(step));
    let mut rows = vec![(back, format!("\u{2039}  {}", step.label()))];
    // The first choice of every step but the apps leaves it out; the others follow from 1.
    let mut pick = |index: usize, chosen: bool, name: String| {
        rows.push((Item::Routine(RoutineRow::Pick(step, index, chosen)), name));
    };
    if step != Step::Apps {
        let none = if step == Step::Timer {
            "No timer"
        } else {
            "Leave as it is"
        };
        pick(0, routine.value(step).is_none(), none.into());
    }
    match step {
        Step::Apps => {
            for (index, (app, name)) in apps.iter().zip(offer.apps).enumerate() {
                pick(index, routine.apps.contains(app), name);
            }
            if apps.is_empty() {
                let head = Item::Routine(RoutineRow::Head);
                rows.push((head, "No apps in the dock".into()));
            }
        }
        Step::Output => {
            let own = routine.output.as_ref().map(|own| &own.id);
            for (index, (output, name)) in outputs.iter().zip(offer.outputs).enumerate() {
                pick(index + 1, own == Some(&output.id), name);
            }
        }
        Step::Volume => {
            let level = routine.volume.unwrap_or(offer.volume);
            rows.push((Item::Level(level, false), step.label().into()));
        }
        Step::Brightness => {
            let level = routine.brightness.unwrap_or(START_LEVEL);
            rows.push((Item::Level(level, false), step.label().into()));
        }
        Step::Awake => {
            pick(1, routine.awake == Some(true), "On".into());
            pick(2, routine.awake == Some(false), "Off".into());
        }
        Step::Timer => {
            for (index, minutes) in MINUTES.into_iter().enumerate() {
                let chosen = routine.timer == Some(minutes);
                pick(index + 1, chosen, format!("{minutes} min"));
            }
        }
        Step::Theme => {
            for (index, theme) in Theme::ALL.into_iter().enumerate() {
                let chosen = routine.theme == Some(theme);
                pick(index + 1, chosen, theme.label().into());
            }
        }
    }
    rows.into_iter().unzip()
}

/// The rows of a routine's hover card: how many steps it has, each with what it is set to, then its buttons.
fn card(routine: &Routine) -> (Vec<Item>, Vec<String>) {
    let steps: Vec<_> = Step::ALL
        .into_iter()
        .filter_map(|step| Some((step, routine.value(step)?)))
        .collect();
    let count = steps.len() as u8;
    let word = if count == 1 { "step" } else { "steps" };
    let head = (
        Item::Routine(RoutineRow::Count(count)),
        format!("{word} in {}", routine.name),
    );
    let steps = steps.into_iter().map(|(step, value)| {
        // A count of apps stands alone beside its label.
        let value = match step {
            Step::Apps => routine.apps.len().to_string(),
            _ => value,
        };
        (
            Item::Routine(RoutineRow::Shown(step)),
            format!("{}\t{value}", step.label()),
        )
    });
    let buttons = [
        (Item::Routine(RoutineRow::Run), "Run".to_owned()),
        (Item::Routine(RoutineRow::Edit), "Edit steps".to_owned()),
    ];
    std::iter::once(head).chain(steps).chain(buttons).unzip()
}

/// Puts choice `index` of `step`'s page in the routine; an app is added or, when it is there, taken out.
fn choose(
    routine: &mut Routine,
    step: Step,
    index: usize,
    (apps, outputs): (&[Identity], &[Output]),
) {
    let at = index.checked_sub(1);
    match step {
        Step::Apps => {
            let Some(app) = apps.get(index) else { return };
            if let Some(own) = routine.apps.iter().position(|own| own == app) {
                routine.apps.remove(own);
            } else if routine.apps.len() < MAX_APPS {
                routine.apps.push(app.clone());
            }
        }
        Step::Output => routine.output = at.and_then(|at| outputs.get(at)).cloned(),
        // Their other choice is the slider.
        Step::Volume => routine.volume = None,
        Step::Brightness => routine.brightness = None,
        Step::Awake => routine.awake = at.map(|at| at == 0),
        Step::Timer => routine.timer = at.and_then(|at| MINUTES.get(at)).copied(),
        Step::Theme => routine.theme = at.and_then(|at| Theme::ALL.get(at)).copied(),
    }
}

/// The dock's own items for `apps`, so a running one comes forward; the others are launched.
fn dock_apps(apps: &[Identity], items: &[DockItem]) -> Vec<DockItem> {
    let own = |item: &DockItem, app: &Identity| {
        item.identity == *app
            || matches!(app, Identity::Executable(path) if item.executable.as_ref() == Some(path))
    };
    apps.iter()
        .map(|app| {
            items
                .iter()
                .flat_map(|item| {
                    let alone = item.members.is_empty().then_some(item);
                    alone.into_iter().chain(&item.members)
                })
                .find(|item| own(item, app))
                .cloned()
                .unwrap_or_else(|| DockItem::idle(app.clone()))
        })
        .collect()
}

/// Switches to the routine's output, then sets the volume there (or on the output in use when it names none).
/// Returns what to tell the user when a part failed; without its output the volume is left alone too.
fn apply_sound(
    routine: &Routine,
    connected: impl FnOnce(&str) -> bool,
    switch: impl FnOnce(&str) -> Result<()>,
    set: impl FnOnce(Option<&str>, u8) -> Result<()>,
) -> Option<String> {
    if let Some(output) = &routine.output {
        let name = audio::short_name(&output.name, true);
        if !connected(&output.id) {
            return Some(format!("{name} isn't connected. Sound unchanged."));
        }
        if let Err(error) = switch(&output.id) {
            eprintln!("Routine: switch device: {error}");
            return Some(format!("Couldn't switch to {name}. Sound unchanged."));
        }
    }
    let output = routine.output.as_ref().map(|output| output.id.as_str());
    let error = set(output, routine.volume?).err()?;
    eprintln!("Routine: volume: {error}");
    Some("Couldn't set the volume.".into())
}

impl Desktop {
    /// Runs the routine `identity` stands for; false when it is not one. A step it leaves out touches nothing.
    pub(super) fn run_routine(&mut self, identity: &Identity) -> bool {
        let Some(routine) = self.pins.routine(identity).cloned() else {
            return false;
        };
        crate::places::invalidate();
        self.pending_popup = None;
        if routine.is_empty() {
            self.show_notice(
                "No steps yet. Right-click it to add some.".into(),
                Instant::now(),
            );
            return true;
        }
        if !routine.apps.is_empty() {
            self.open_members(&dock_apps(&routine.apps, &self.dock_items));
        }
        if routine.output.is_some() || routine.volume.is_some() {
            self.audio.start();
            let failed = apply_sound(
                &routine,
                |id| self.audio.connected(id),
                crate::policy_config::set_default,
                |id, percent| self.audio.set_output(id, percent),
            );
            if let Some(line) = failed {
                self.show_notice(line, Instant::now());
            }
        }
        if let Some(percent) = routine.brightness {
            self.ask_screens(percent);
        }
        if let Some(on) = routine.awake {
            self.set_awake(if on { Awake::Always } else { Awake::Off });
        }
        if let Some(minutes) = routine.timer {
            let status = self.start_timer(u64::from(minutes) * 60);
            if status != TIMER_STARTED {
                self.show_notice(status, Instant::now());
            }
        }
        self.running.theme = routine.theme;
        true
    }
    /// The theme of the routine just run. It rebuilds the surfaces, so it waits for the host's own pass.
    pub(super) fn finish_routine(&mut self, catalog: &mut Catalog) {
        if let Some(theme) = self.running.theme.take() {
            self.use_theme(theme, catalog);
        }
    }
    /// Asks every screen for its brightness first: one that answers takes the new level (`routine_readings`).
    fn ask_screens(&mut self, percent: u8) {
        let asked: Vec<Target> = self.monitors.iter().map(screen_target).collect();
        let Some(worker) = self.brightness_worker() else {
            return;
        };
        for target in &asked {
            worker.read(*target);
        }
        self.running.screens = Some(Screens {
            percent,
            asked,
            any: false,
        });
    }
    /// The card over a routine's dock button. False when `hit` is not a routine.
    pub(super) fn show_routine_card(&mut self, hwnd: HWND, hit: Hit) -> bool {
        let Some(identity) = hit
            .slot()
            .and_then(|slot| self.dock_items.get(slot))
            .map(|item| item.identity.clone())
        else {
            return false;
        };
        let Some(routine) = self.pins.routine(&identity) else {
            return false;
        };
        let (items, titles) = card(routine);
        let Some((x, bounds, dpi, work)) = self.popup_spot(hwnd, hit) else {
            return true;
        };
        let spec = dock_menu::Spec {
            dock: hwnd,
            slot: hit.slot().unwrap_or(dock_menu::APP),
            identity,
            windows: Vec::new(),
            items,
            dock_bounds: bounds,
            work,
            dpi,
            app: "Routine".into(),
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
            Err(error) => eprintln!("Routine card: {error}"),
        }
        true
    }

    pub(super) fn routine_readings(&mut self, readings: &[Reading]) {
        let Some(mut screens) = self.running.screens.take() else {
            return;
        };
        for reading in readings {
            let (write, none) = screens.answer(reading);
            if write && let Some(worker) = &self.brightness {
                worker.write(reading.target, screens.percent);
                self.show_pulled(crate::graphics::Pulled::Light(screens.percent));
            }
            if none {
                let line = "No screen lets ROQA set its brightness.";
                self.show_notice(line.into(), Instant::now());
            }
        }
        self.running.screens = Some(screens).filter(|screens| !screens.asked.is_empty());
    }

    /// A press on a routine's own menu row, or on a row of its pages, which stay open until a press elsewhere.
    pub(super) fn press_routine_row(&mut self, mut menu: dock_menu::Menu, row: RoutineRow) {
        let done = |menu: &dock_menu::Menu| dock::restore_foreground(menu.hwnd(), menu.return_to);
        let step = match row {
            RoutineRow::New => {
                let mut added = None;
                self.change_pins(|pins| {
                    added = pins.add_routine();
                    added.is_some()
                });
                let Some(identity) = added else {
                    done(&menu);
                    return self.say_pins_full(true);
                };
                // The app menu becomes the new routine's: its name first, then its steps.
                menu.identity = identity;
                if let Err(error) = menu.rename("") {
                    eprintln!("Routine name: {error}");
                }
                self.menu = Some(menu);
                return;
            }
            RoutineRow::Run => {
                done(&menu);
                self.run_routine(&menu.identity);
                return;
            }
            RoutineRow::Remove => {
                self.change_pins(|pins| pins.remove(&menu.identity));
                return done(&menu);
            }
            RoutineRow::Edit
            | RoutineRow::Head
            | RoutineRow::Count(_)
            | RoutineRow::Shown(_)
            | RoutineRow::Back(_) => None,
            RoutineRow::Step(step) => Some(step),
            RoutineRow::Pick(step, index, _) => {
                let offered = (&menu.targets[..], &menu.outputs[..]);
                self.edit_routine(&menu.identity, |routine| {
                    choose(routine, step, index, offered);
                });
                // Several apps can be chosen; any other choice is the last on its page.
                (step == Step::Apps).then_some(step)
            }
        };
        if let RoutineRow::Step(step) = row {
            self.offer(&mut menu, step);
        }
        self.show_routine_page(menu, step);
    }
    /// Lists the page of `step` in `menu`, or the steps.
    pub(super) fn show_routine_page(&mut self, mut menu: dock_menu::Menu, step: Option<Step>) {
        let Some(routine) = self.pins.routine(&menu.identity) else {
            dock::restore_foreground(menu.hwnd(), menu.return_to);
            return;
        };
        let offer = Offer {
            apps: match step {
                Some(Step::Apps) => menu.targets.iter().map(crate::pins::display_name).collect(),
                _ => Vec::new(),
            },
            outputs: menu
                .outputs
                .iter()
                .map(|output| {
                    if self.audio.connected(&output.id) {
                        output.name.clone()
                    } else {
                        format!("Not connected: {}", audio::short_name(&output.name, true))
                    }
                })
                .collect(),
            volume: self.audio.level().map_or(START_LEVEL, |now| now.percent),
        };
        let (items, titles) = page(step, routine, (&menu.targets, &menu.outputs), offer);
        if let Err(error) = menu.relist(items, titles, Vec::new()) {
            eprintln!("Routine: {error}");
        }
        self.menu = Some(menu);
    }
    /// Reads what the page of `step` offers, plus what the routine already has that is not there now.
    fn offer(&mut self, menu: &mut dock_menu::Menu, step: Step) {
        if matches!(step, Step::Output | Step::Volume) {
            self.audio.start();
            self.audio.refresh();
        }
        let Some(routine) = self.pins.routine(&menu.identity) else {
            return;
        };
        if step == Step::Output {
            let devices = self.audio.devices();
            menu.outputs = devices
                .iter()
                .filter_map(|device| Output::new(&device.id, &device.name))
                .collect();
            if let Some(own) = &routine.output
                && !menu.outputs.iter().any(|output| output.id == own.id)
            {
                menu.outputs.push(own.clone());
            }
        }
        if step == Step::Apps {
            menu.targets = self
                .dock_items
                .iter()
                .flat_map(|item| {
                    let alone = item.members.is_empty().then_some(item);
                    alone.into_iter().chain(&item.members)
                })
                .map(|item| {
                    dock::pinned_as(item, &self.pins).unwrap_or_else(|| item.identity.clone())
                })
                .filter(|app| crate::pins::launch_target(app).is_some())
                .collect();
            for own in &routine.apps {
                if !menu.targets.contains(own) {
                    menu.targets.push(own.clone());
                }
            }
        }
    }
    /// A page's slider moved. It changes the routine only, never the level now.
    pub(super) fn set_routine_level(&mut self, percent: u8) {
        let Some(menu) = &self.menu else { return };
        let Some(&Item::Routine(RoutineRow::Back(step))) = menu.items().first() else {
            return;
        };
        let identity = menu.identity.clone();
        let mut first = false;
        self.edit_routine(&identity, |routine| {
            let level = match step {
                Step::Volume => &mut routine.volume,
                Step::Brightness => &mut routine.brightness,
                _ => return,
            };
            first = level.replace(percent).is_none();
        });
        // "Leave as it is" loses its dot.
        if first && let Some(menu) = self.menu.take() {
            self.show_routine_page(menu, Some(step));
        }
    }
    /// `change_pins` without its dock rebuild: the dock shows nothing of a routine's steps.
    fn edit_routine(&mut self, identity: &Identity, edit: impl FnOnce(&mut Routine)) {
        if edit_pins(
            &mut self.pins,
            &mut self.store,
            &mut self.pending,
            Instant::now(),
            |pins| pins.edit_routine(identity, edit),
        ) {
            self.preferences.changed();
        }
    }
}

/// How the brightness worker finds a monitor again: a point in its middle.
fn screen_target(monitor: &Monitor) -> Target {
    let work = monitor.work;
    (work.x + work.width / 2, work.y + work.height / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routine::sample;
    use std::cell::RefCell;
    use windows::Win32::Foundation::E_FAIL;

    fn sound(output: bool, volume: Option<u8>) -> Routine {
        Routine {
            output: output
                .then(|| Output::new("{jabra}", "Headset (Jabra 65)"))
                .flatten(),
            volume,
            ..Routine::new(1)
        }
    }
    /// What `apply_sound` did, in order, and what it said.
    fn run(routine: &Routine, connected: bool, switches: bool) -> (Vec<String>, Option<String>) {
        let done = RefCell::new(Vec::new());
        let said = apply_sound(
            routine,
            |_| connected,
            |id| {
                if !switches {
                    return Err(E_FAIL.into());
                }
                done.borrow_mut().push(format!("switch {id}"));
                Ok(())
            },
            |id, percent| {
                done.borrow_mut().push(format!("{percent}% on {id:?}"));
                Ok(())
            },
        );
        (done.into_inner(), said)
    }

    #[test]
    fn a_hover_card_counts_only_the_steps_that_are_set() {
        let mut routine = Routine::new(1);
        routine.name = "Evening".into();
        routine.volume = Some(40);
        let (items, titles) = card(&routine);
        assert_eq!(items[0], Item::Routine(RoutineRow::Count(1)));
        assert_eq!(titles[0], "step in Evening");
        assert_eq!(titles[1], "Volume\t40%");
        assert_eq!(items.len(), 4);
    }
    #[test]
    fn the_output_comes_first_then_the_volume_on_it_and_either_works_alone() {
        let volume = "40% on Some(\"{jabra}\")".to_owned();
        for (routine, expected) in [
            (sound(false, None), vec![]),
            (sound(true, Some(40)), vec!["switch {jabra}".into(), volume]),
            (sound(true, None), vec!["switch {jabra}".into()]),
            (sound(false, Some(0)), vec!["0% on None".into()]),
        ] {
            assert_eq!(run(&routine, true, true), (expected, None));
        }
    }

    #[test]
    fn a_missing_or_refused_output_leaves_the_sound_alone_and_says_so() {
        for volume in [None, Some(40)] {
            let missing = "Jabra 65 isn't connected. Sound unchanged.".to_owned();
            let missed = run(&sound(true, volume), false, true);
            assert_eq!(missed, (vec![], Some(missing)));
            let refused = "Couldn't switch to Jabra 65. Sound unchanged.".to_owned();
            let failed = run(&sound(true, volume), true, false);
            assert_eq!(failed, (vec![], Some(refused)));
        }
        let refuse = |_: Option<&str>, _| Err(E_FAIL.into());
        let said = apply_sound(&sound(false, Some(40)), |_| true, |_| Ok(()), refuse);
        assert_eq!(said.unwrap(), "Couldn't set the volume.");
    }

    #[test]
    fn only_screens_that_answer_take_the_level_and_none_at_all_is_said_once() {
        let reading = |x, percent| Reading {
            target: (x, 0),
            percent,
        };
        let screens = || Screens {
            percent: 40,
            asked: vec![(1, 0), (2, 0)],
            any: false,
        };
        let mut mixed = screens();
        assert_eq!(mixed.answer(&reading(9, None)), (false, false), "not asked");
        assert_eq!(mixed.answer(&reading(1, Some(70))), (true, false));
        assert_eq!(mixed.answer(&reading(2, None)), (false, false));
        let mut deaf = screens();
        assert_eq!(deaf.answer(&reading(2, None)), (false, false));
        assert_eq!(deaf.answer(&reading(1, None)), (false, true));
    }

    #[test]
    fn a_running_app_or_folder_member_comes_forward_and_another_is_launched() {
        let app = |id: &str| Identity::Application(id.into());
        let key = |handle| WindowKey { handle, process: 1 };
        let exe = Identity::Executable(r"c:\edit.exe".into());
        let mut upgraded = DockItem::idle(app("Edit"));
        upgraded.executable = Some(r"c:\edit.exe".into());
        upgraded.windows = vec![key(1)];
        let mut member = DockItem::idle(app("Chat"));
        member.windows = vec![key(2)];
        let mut folder = DockItem::idle(app("Chat"));
        folder.windows = vec![key(2), key(3)];
        folder.members = vec![member.clone(), DockItem::idle(app("Mail"))];
        let opened = dock_apps(
            &[exe, app("Chat"), app("Gone")],
            &[upgraded.clone(), folder],
        );
        assert_eq!(opened, [upgraded, member, DockItem::idle(app("Gone"))]);
    }

    fn offer(names: usize) -> Offer {
        let names: Vec<String> = (0..names).map(|n| format!("Name {n}")).collect();
        Offer {
            apps: names.clone(),
            outputs: names,
            volume: 80,
        }
    }

    #[test]
    fn the_steps_page_says_what_each_step_is_set_to() {
        let (items, titles) = page(None, &sample(1), (&[], &[]), offer(0));
        assert_eq!(items[0], Item::Routine(RoutineRow::Head));
        assert_eq!(items.len(), 1 + Step::ALL.len());
        assert_eq!(
            titles,
            [
                "Work calls",
                "Open apps\t2 apps",
                "Sound output\tJabra: 65 | USB",
                "Volume\t40%",
                "Brightness\t0%",
                "Keep awake\tOff",
                "Start a timer\t25 min",
                "ROQA theme\tPaper",
            ]
        );
        let (_, titles) = page(None, &Routine::new(1), (&[], &[]), offer(0));
        assert!(
            titles[1..]
                .iter()
                .all(|title| title.ends_with("\t\u{2013}"))
        );
    }

    #[test]
    fn choosing_any_row_of_any_page_marks_that_row_alone() {
        let apps = [sample(1).apps[0].clone()];
        let outputs = [sample(1).output.unwrap()];
        let offered = (&apps[..], &outputs[..]);
        for step in Step::ALL {
            let (rows, _) = page(Some(step), &Routine::new(1), offered, offer(1));
            assert_eq!(rows[0], Item::Routine(RoutineRow::Back(step)));
            for row in rows {
                let Item::Routine(RoutineRow::Pick(_, index, _)) = row else {
                    continue;
                };
                let mut routine = Routine::new(1);
                choose(&mut routine, step, index, offered);
                let left_out = index == 0 && step != Step::Apps;
                assert_eq!(routine.value(step).is_none(), left_out, "{step:?} {index}");
                let (after, titles) = page(Some(step), &routine, offered, offer(1));
                assert_eq!(after.len(), titles.len());
                let marked: Vec<usize> = after
                    .iter()
                    .filter_map(|item| match item {
                        Item::Routine(RoutineRow::Pick(_, at, true)) => Some(*at),
                        _ => None,
                    })
                    .collect();
                assert_eq!(marked, [index], "{step:?}");
            }
        }
        // A second press takes the app out again.
        let mut routine = Routine::new(1);
        for _ in 0..2 {
            choose(&mut routine, Step::Apps, 0, offered);
        }
        assert!(routine.is_empty());
    }

    #[test]
    fn a_slider_page_starts_at_the_level_now_and_leaving_the_step_out_clears_it() {
        let mut routine = Routine::new(1);
        let level = |routine: &Routine| {
            let (rows, _) = page(Some(Step::Volume), routine, (&[], &[]), offer(0));
            rows[2]
        };
        assert_eq!(level(&routine), Item::Level(80, false));
        routine.volume = Some(30);
        assert_eq!(level(&routine), Item::Level(30, false));
        choose(&mut routine, Step::Volume, 0, (&[], &[]));
        assert!(routine.is_empty());
    }
}
