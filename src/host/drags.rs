//! A drag from another app over the dock, its popups and the notch: what a drop does at each place, the words Windows
//! writes beside the file, and what a rest opens. No mouse message reaches ROQA during a drag, so all of it follows the
//! drop targets' events (`shelf_os`). One `impl Desktop` block; the methods are `pub(super)` so the host reaches them.

use super::*;
use crate::{
    filing::{self, Filing},
    handed_os,
    places::Place,
    shelf_os::{Cargo, Carried, Words},
};
use windows::Win32::Foundation::POINT;

const CANNOT_OPEN_FILES: &str = "That app can't open files.";
/// How long a drag rests on a window list's arrow before each further step.
const SCROLL_AGAIN: Duration = Duration::from_millis(300);

/// What a drop does where the drag is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Deed {
    /// Pins what it carries before this slot.
    Pin(usize),
    /// Opens it with the app in this slot, or with that member of the group there.
    Open(usize, Option<usize>),
    /// Puts it in the folder pinned in this slot.
    Into(usize),
    /// Puts it on that drive, or in the Recycle Bin, of the open list.
    Place(usize),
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

/// Whether a drop of `carried` on the app `item` opens it there. Only a plain program is given another program.
fn opens(item: &DockItem, carried: Carried) -> bool {
    match opener(item) {
        Some(Opener::Program(_)) => true,
        Some(Opener::App(_)) => carried != Carried::Programs,
        None => false,
    }
}

/// The folder pinned as `item`, by its name alone.
fn pinned_folder(item: &DockItem) -> Option<&str> {
    match &item.identity {
        Identity::Executable(path)
            if item.members.is_empty() && crate::places::may_be_folder(path) =>
        {
            Some(path)
        }
        _ => None,
    }
}

/// What a drop does on the middle of the dock's `item` in `slot`.
fn deed_on(item: &DockItem, slot: usize, carried: Carried) -> Option<Deed> {
    if pinned_folder(item).is_some() {
        return Some(Deed::Into(slot));
    }
    opens(item, carried).then_some(Deed::Open(slot, None))
}

/// How files get into the `folder` of a drop: they move there, unless Ctrl is held or their app only lends them.
fn into_folder(folder: String, cargo: Cargo) -> Filing {
    if cargo.moves {
        Filing::Move(folder)
    } else {
        Filing::Copy(folder)
    }
}

/// What Windows writes beside the file for `deed`.
fn words(deed: Deed, cargo: Cargo, items: &[DockItem], places: &[Place], pins: &Pins) -> Words {
    let name = |item: Option<&DockItem>| item.map(|item| pins.label(&item.identity));
    let words = |text, name: Option<String>| Words {
        text,
        name: name.unwrap_or_default(),
        copies: false,
    };
    let copy = |name| Words {
        copies: true,
        ..words("Copy to %1", name)
    };
    match deed {
        Deed::Pin(_) => words("Pin here", None),
        Deed::Open(slot, member) => {
            let item = items.get(slot);
            let app = item.and_then(|item| match member {
                Some(member) => item.members.get(member),
                None => Some(item),
            });
            words("Open with %1", name(app))
        }
        Deed::Into(slot) if cargo.moves => words("Move to %1", name(items.get(slot))),
        Deed::Into(slot) => copy(name(items.get(slot))),
        Deed::Place(place) => match places.get(place) {
            Some(place) if !place.is_bin() => copy(Some(place.name().to_owned())),
            _ => words("Move to %1", Some("Recycle Bin".into())),
        },
    }
}

impl Desktop {
    /// What the drop targets saw since the last pass.
    pub(super) fn drop_event(&mut self, event: DropEvent) {
        match event {
            DropEvent::Over(hwnd, at, cargo) if self.is_notch(hwnd) => {
                self.drag_over_notch(hwnd, at, cargo);
            }
            DropEvent::Over(hwnd, at, cargo) => self.drag_over_dock(hwnd, at, cargo),
            DropEvent::Files(hwnd, at, cargo, paths) if self.is_notch(hwnd) => {
                let share = self.on_share(hwnd, at, cargo);
                self.file_over = None;
                self.keep_files(hwnd, share, &paths);
            }
            DropEvent::Files(hwnd, at, cargo, paths) => self.drop_on_dock(hwnd, at, cargo, paths),
            DropEvent::Handed(hwnd, at, things) => {
                let cargo = Cargo {
                    carried: Carried::Handed,
                    moves: false,
                    recycles: false,
                };
                let share = self.on_share(hwnd, at, cargo);
                self.file_over = None;
                if self.pages.tabs.on(Tab::Shelf) {
                    handed_os::save(hwnd, share, things);
                }
            }
            DropEvent::Edge(hwnd) => self.drag_at_edge(hwnd),
            DropEvent::Shot(_) => {}
        }
    }
    /// Files dropped on the notch: the Shelf keeps them, or Windows' share list opens with them.
    fn keep_files(&mut self, notch: HWND, share: bool, paths: &[String]) {
        if !self.pages.tabs.on(Tab::Shelf) {
            return;
        }
        if !share {
            return self.add_shelf_files(paths);
        }
        if let Err(error) = shelf_os::share(notch, paths) {
            eprintln!("Share: {error}");
            self.show_notice(launch::COULD_NOT.into(), Instant::now());
        }
    }
    /// The browser's pictures and links that are files now (`handed_os::save`).
    pub(super) fn keep_saved(&mut self) {
        for saved in handed_os::saved() {
            self.keep_files(HWND(saved.notch as *mut _), saved.share, &saved.paths);
        }
    }
    /// Whether a drop at this screen point of the notch goes to Share, which takes no folder.
    fn on_share(&self, notch: HWND, at: POINT, cargo: Cargo) -> bool {
        let media = self.pages.track(&self.media).is_some();
        !matches!(cargo.carried, Carried::Folders | Carried::Shot)
            && self
                .surfaces
                .iter()
                .find(|surface| surface.window.0 == notch)
                .is_some_and(|surface| {
                    let at = (at.x - surface.bounds.x, at.y - surface.bounds.y);
                    layout::on_share(surface.bounds.width, surface.dpi, media, at)
                })
    }
    /// A drag moved over a notch or left it: it opens on the Shelf, which shows where the file can go.
    fn drag_over_notch(&mut self, hwnd: HWND, at: Option<POINT>, cargo: Cargo) {
        let shelf = self.pages.tabs.on(Tab::Shelf);
        let over = at.is_some();
        if !over || self.file_over != Some(hwnd) {
            self.mascot.offer((over && shelf).then_some(hwnd));
            self.file_over = at.map(|_| hwnd);
            if let Some(notch) = self.surfaces.iter_mut().find(|s| s.window.0 == hwnd) {
                notch.set_notch_hover(over);
            }
            if over {
                self.drops.takes.set(shelf);
                if shelf {
                    self.select_tab(Tab::Shelf);
                }
            }
        }
        let taking = at
            .filter(|_| shelf && cargo.carried != Carried::Shot)
            .map(|at| self.on_share(hwnd, at, cargo));
        self.set_taking(taking);
    }
    pub(super) fn set_taking(&mut self, taking: Option<bool>) {
        if self.shelf.taking != taking {
            self.shelf.taking = taking;
            self.request_notches(Repaint::Full, |_| true);
        }
    }

    /// What a drop of `cargo` does at a screen point of the dock or of a popup of its; `None` where it does nothing. Files
    /// open with the app they land on, or go into the folder there. Programs, shortcuts and folders are pinned, at the
    /// gap beside an icon or else at the end, except on the middle of one that takes them.
    fn deed(&self, hwnd: HWND, at: POINT, cargo: Cargo) -> Option<Deed> {
        let carried = cargo.carried;
        if let Some(popup) = self.hover_popup.as_ref().filter(|p| p.hwnd() == hwnd) {
            return match popup.item_at(at)? {
                Item::Member(member) => {
                    let app = self.dock_items.get(popup.slot)?.members.get(member)?;
                    opens(app, carried).then_some(Deed::Open(popup.slot, Some(member)))
                }
                Item::Place(place) => (cargo.recycles || !self.places.get(place)?.is_bin())
                    .then_some(Deed::Place(place)),
                _ => None,
            };
        }
        let hit = self.dock_under(hwnd, at)?;
        let slot = hit.and_then(Hit::slot);
        let item = slot.and_then(|slot| self.dock_items.get(slot));
        let deed = slot
            .zip(item)
            .and_then(|(slot, item)| deed_on(item, slot, carried));
        let opens_there = hit.is_some_and(|hit| self.opens_at_rest(hit));
        if carried == Carried::Files || (opens_there && slot.is_none()) {
            return deed;
        }
        let pinned = self
            .dock_items
            .iter()
            .take_while(|item| dock::pinned_as(item, &self.pins).is_some())
            .count();
        let Some(slot) = slot else {
            return Some(Deed::Pin(pinned));
        };
        let dock = self.dock_at(hwnd)?;
        let x = at.x - dock.bounds.x;
        match dock::gap_at(dock.dock_buttons, x, dock.bounds.width, dock.dpi, slot) {
            None if deed.is_some() || opens_there => deed,
            gap => Some(Deed::Pin(gap.unwrap_or(pinned).min(pinned))),
        }
    }
    /// What of the dock `hwnd` is at a screen point; the outer `None` when it is no dock.
    fn dock_under(&self, hwnd: HWND, at: POINT) -> Option<Option<Hit>> {
        let dock = self.dock_at(hwnd)?;
        let (x, width) = (at.x - dock.bounds.x, dock.bounds.width);
        let slots = self.dock_slots();
        Some(dock::hit_at(dock.dock_buttons, x, width, dock.dpi, slots))
    }
    /// A group of apps and the Drives button open their list under a drag resting on them.
    pub(super) fn opens_at_rest(&self, hit: Hit) -> bool {
        match hit {
            Hit::Slot(slot) => self
                .dock_items
                .get(slot)
                .is_some_and(|item| !item.members.is_empty()),
            Hit::Button(button) => button == Button::Places,
        }
    }

    /// Files dropped on the dock or on a popup of its (`deed`); a pinned folder is a stack.
    fn drop_on_dock(&mut self, hwnd: HWND, at: POINT, cargo: Cargo, paths: Vec<String>) {
        let deed = self.deed(hwnd, at, cargo);
        self.drag_over_dock(hwnd, None, cargo);
        let place = match deed {
            Some(Deed::Place(place)) => self.places.get(place).map(|place| {
                if place.is_bin() {
                    Filing::Recycle
                } else {
                    // As Windows does between drives: what is on this one stays.
                    Filing::Copy(place.target.clone())
                }
            }),
            Some(Deed::Into(slot)) => self
                .dock_items
                .get(slot)
                .and_then(pinned_folder)
                .map(|folder| into_folder(folder.to_owned(), cargo)),
            _ => None,
        };
        if self.hover_popup.as_ref().is_some_and(|p| p.hwnd() == hwnd) {
            self.hover_popup = None;
        }
        match deed {
            Some(Deed::Pin(gap)) => self.pin_dropped(gap, cargo.carried, &paths),
            Some(Deed::Open(slot, member)) => {
                let item = self.dock_items.get(slot);
                let app = item.and_then(|item| match member {
                    Some(member) => item.members.get(member),
                    None => Some(item),
                });
                let target = match app.and_then(opener) {
                    Some(Opener::Program(program)) => launch::Target {
                        parameters: Some(launch::quote_paths(&paths)),
                        ..launch::Target::new(program)
                    },
                    Some(Opener::App(id)) => launch::Target::with_app(id, &paths),
                    None => return,
                };
                launch::open(target, launch::Failure::Say(CANNOT_OPEN_FILES));
            }
            Some(Deed::Into(_) | Deed::Place(_)) => {
                if let Some(place) = place {
                    filing::send(paths, place);
                }
            }
            // The pointer said no here, except in a drag of ROQA's own (`Queue::takes`).
            None => self.show_notice(CANNOT_OPEN_FILES.into(), Instant::now()),
        }
    }
    fn pin_dropped(&mut self, gap: usize, carried: Carried, paths: &[String]) {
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

    /// A drag moved over a dock or a popup of its, or left it: the dock stays out, what takes the file lights up as
    /// under the pointer, or the gap a pin would take is marked. What it is on starts or restarts the rest;
    /// `refresh_rest` ends it.
    fn drag_over_dock(&mut self, hwnd: HWND, at: Option<POINT>, cargo: Cargo) {
        let deed = at.and_then(|at| self.deed(hwnd, at, cargo));
        let previewed = self.popup.as_ref().and_then(|popup| popup.dock_of(hwnd));
        let listed = self.hover_popup.as_ref().filter(|p| p.hwnd() == hwnd);
        let owner = previewed.or(listed.map(|popup| popup.dock()));
        self.file_over = at.map(|_| owner.unwrap_or(hwnd));
        if at.is_some() {
            self.drops.takes.set(deed.is_some());
        }
        let landed = deed.map(|deed| (deed, cargo));
        if landed != self.landed {
            self.landed = landed;
            if let Some((deed, cargo)) = landed {
                *self.drops.words.borrow_mut() =
                    words(deed, cargo, &self.dock_items, &self.places, &self.pins);
            }
        }
        let spot = if previewed.is_some() {
            self.popup.as_mut().and_then(|popup| popup.drag(at))
        } else if owner.is_some() {
            if let Some(popup) = &mut self.hover_popup {
                popup.drag(at.filter(|_| deed.is_some()));
            }
            None
        } else {
            self.light_dock(hwnd, at, deed)
        };
        let now = Instant::now();
        if self.raise.point_after(spot, now, dock::RAISE_DELAY)
            && self.pending_popup.take().is_some()
        {
            // The drives it asked for are not wanted any more.
            crate::places::invalidate();
        }
    }
    /// Lights the cell of the dock a drag is on, or marks the gap; the cell a rest there counts for (`Intent`).
    fn light_dock(
        &mut self,
        hwnd: HWND,
        at: Option<POINT>,
        deed: Option<Deed>,
    ) -> Option<preview::Spot> {
        let slots = self.dock_slots();
        let hit = at.and_then(|at| self.dock_under(hwnd, at)?);
        let opens_there = hit.is_some_and(|hit| self.opens_at_rest(hit));
        let gap = match deed {
            Some(Deed::Pin(gap)) => Some(gap),
            _ => None,
        };
        let dock = self.surfaces.iter_mut().find(|s| s.window.0 == hwnd)?;
        if dock.pin_mark != gap {
            dock.pin_mark = gap;
            dock.live = true;
        }
        let cell = hit
            .filter(|_| gap.is_none())
            .and_then(|hit| dock::cell_index(dock.dock_buttons, slots, hit));
        let lit = cell.filter(|_| deed.is_some() || opens_there);
        let moved = matches!(dock.role, Role::Dock { hover, .. } if hover != lit);
        if moved || (dock.motion.target() > 0.0) != at.is_some() {
            dock.hover_dock(lit, at.is_some());
        }
        let rests = opens_there || hit.is_some_and(|hit| hit.slot().is_some());
        cell.filter(|_| rests).map(|cell| (hwnd.0 as usize, cell))
    }
    /// The cell of a dock whose popup is wanted: the one under the pointer or, while a file is held, the one it has rested
    /// on (the file is in the way of any other popup).
    pub(super) fn wanted_cell(&self, dock: &Surface) -> Option<usize> {
        let Role::Dock { hover, .. } = dock.role else {
            return None;
        };
        if self.file_over.is_none() {
            return hover;
        }
        let (window, cell) = self.raise.rested()?;
        (window == dock.window.0.0 as usize).then_some(cell)
    }
    /// Whether a file held over the dock is what wants the popup at `hit`.
    pub(super) fn held_over(&self, hit: Hit) -> bool {
        self.file_over.is_some() && self.opens_at_rest(hit)
    }
    /// A file drag has rested: on an app with one window, that comes forward; with several, their previews open, and a
    /// rest on one of those brings it forward. A group and the drives open in `refresh_hover_popup`. Once per rest, and
    /// the wait is the one deadline, none while nothing is armed.
    pub(super) fn refresh_rest(&mut self) -> u32 {
        let now = Instant::now();
        if let Some((window, cell)) = self.raise.take_due(now) {
            let hwnd = HWND(window as *mut _);
            if let Some(popup) = self.popup.as_mut().filter(|p| p.dock_of(hwnd).is_some()) {
                if popup.rest() {
                    self.raise.again(now, motion::time(SCROLL_AGAIN));
                }
            } else if let Some(dock) = self.dock_at(hwnd)
                && let Some(hit) = dock::cell(dock.dock_buttons, self.dock_slots(), cell)
            {
                let windows = hit
                    .slot()
                    .and_then(|slot| self.dock_items.get(slot))
                    .filter(|item| item.members.is_empty())
                    .map_or(&[][..], |item| &item.windows);
                match (hit, windows) {
                    (Hit::Slot(_), &[one]) => {
                        let _ = dock::activate_unclicked(one);
                    }
                    (Hit::Slot(slot), &[_, ..]) => {
                        self.preview.toggle((window, slot), now);
                        return 0; // the popups' own passes have gone by
                    }
                    _ => return 0,
                }
            }
        }
        self.raise
            .deadline()
            .map_or(INFINITE, |due| milliseconds_until(due, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> DockItem {
        DockItem::idle(Identity::Application(id.into()))
    }
    fn path(path: &str) -> DockItem {
        DockItem::idle(Identity::Executable(path.into()))
    }

    #[test]
    fn files_open_with_a_pinned_app_whether_it_runs_or_not() {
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
        assert_eq!(
            opener(&path(r"c:\a.EXE")),
            Some(Opener::Program(r"c:\a.EXE"))
        );
    }
    #[test]
    fn a_folder_a_group_and_a_routine_open_no_files() {
        assert_eq!(opener(&path(r"c:\photos")), None);
        assert_eq!(opener(&DockItem::idle(Identity::Routine(1))), None);
        let mut group = app("Brave");
        group.members = vec![path(r"c:\photos")];
        assert_eq!(opener(&group), None);
        assert_eq!(deed_on(&group, 0, Carried::Files), None);
    }
    #[test]
    fn a_pinned_folder_takes_anything_and_an_app_what_it_can_open() {
        let all = [Carried::Files, Carried::Programs, Carried::Folders];
        let deeds = |item: DockItem| all.map(|carried| deed_on(&item, 3, carried));
        let open = Some(Deed::Open(3, None));
        assert_eq!(deeds(path(r"c:\photos")), [Some(Deed::Into(3)); 3]);
        assert_eq!(deeds(path(r"c:\a.exe")), [open; 3]);
        assert_eq!(deeds(app("Brave")), [open, None, open]);
        // A pinned shortcut is neither.
        assert_eq!(deeds(path(r"c:\a.lnk")), [None; 3]);
    }
    #[test]
    fn a_folder_takes_the_files_themselves_only_when_they_may_go() {
        let cargo = |moves| Cargo {
            carried: Carried::Files,
            moves,
            recycles: false,
        };
        let folder = || r"c:\photos".to_owned();
        assert_eq!(into_folder(folder(), cargo(true)), Filing::Move(folder()));
        assert_eq!(into_folder(folder(), cargo(false)), Filing::Copy(folder()));
    }
    #[test]
    fn the_words_beside_the_file_name_the_app_folder_or_drive_it_goes_to() {
        let mut pins = Pins::default();
        let (paint, notes) = (path(r"c:\paint.exe"), path(r"c:\notes.exe"));
        for pin in [&paint, &notes] {
            pins.add(pin.identity.clone()).unwrap();
        }
        assert!(pins.group(&paint.identity, &notes.identity));
        pins.rename(&paint.identity, "Work");
        let mut group = notes.clone();
        group.members = vec![paint, notes];
        let items = [group, path(r"c:\photos")];
        let place = |text: &str, target: &str| Place {
            text: text.into(),
            target: target.into(),
            eject: None,
        };
        let places = [
            place("Games (E:)\t42 GB free", r"E:\"),
            place("Recycle Bin\t3 items", "shell:RecycleBinFolder"),
        ];
        let said = |deed, moves| {
            let cargo = Cargo {
                carried: Carried::Files,
                moves,
                recycles: true,
            };
            let words = words(deed, cargo, &items, &places, &pins);
            (words.text.replace("%1", &words.name), words.copies)
        };
        let is = |text: &str, copies| (text.to_owned(), copies);
        // The app in a group, not the group it is in.
        assert_eq!(
            said(Deed::Open(0, Some(0)), true),
            is("Open with paint", false)
        );
        assert_eq!(said(Deed::Into(1), true), is("Move to photos", false));
        assert_eq!(said(Deed::Into(1), false), is("Copy to photos", true));
        assert_eq!(said(Deed::Place(0), true), is("Copy to Games (E:)", true));
        assert_eq!(said(Deed::Place(1), true), is("Move to Recycle Bin", false));
        assert_eq!(said(Deed::Pin(0), true), is("Pin here", false));
    }
}
