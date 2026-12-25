//! Pinned apps (M5 S3): an owned, ordered list of identities. No thread or taskbar pin import.
//!
//! A pin is just an `Identity` (AUMID, or lowercased exe path as the fallback). Its display name and launch
//! target are derived from it, so the store keeps one string per pin: `app:<aumid>` or `exe:<path>`.

use crate::routine::Routine;
use crate::store::Store;
use crate::window_model::Identity;

/// Hard cap so a runaway add loop cannot grow the list or the store (UNVERIFIED value; a few dozen is plenty).
pub const MAX_PINS: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub enum PinError {
    /// `Identity::Unavailable`, or an empty or multi-line key.
    Unpinnable,
    Duplicate,
    Full,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
/// Pins, folders, the apps hidden from the dock, and the routines (each has its own pin).
pub struct Pins(Vec<Identity>, Vec<Folder>, Vec<Identity>, Vec<Routine>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub members: Vec<Identity>,
}

/// Canonical pin key: exe paths are lowercased (the catalog already does), unusable identities are rejected.
fn normalize(identity: &Identity) -> Option<Identity> {
    let valid = |text: &str| !text.is_empty() && !text.chars().any(char::is_control);
    match identity {
        Identity::Application(id) if valid(id) => Some(identity.clone()),
        Identity::Executable(path) if valid(path) => {
            Some(Identity::Executable(path.to_lowercase()))
        }
        Identity::Routine(_) => Some(identity.clone()),
        _ => None,
    }
}

/// `normalize` for what may join a folder: an app, never a routine.
fn app_key(identity: &Identity) -> Option<Identity> {
    normalize(identity).filter(|key| !matches!(key, Identity::Routine(_)))
}

pub(crate) fn encode(identity: &Identity) -> Option<String> {
    match identity {
        Identity::Application(id) => Some(format!("app:{id}")),
        Identity::Executable(path) => Some(format!("exe:{path}")),
        Identity::Routine(id) => Some(format!("routine:{id}")),
        Identity::Unavailable(_) => None,
    }
}

pub(crate) fn decode(text: &str) -> Option<Identity> {
    let identity = match text.split_once(':')? {
        ("app", id) => Identity::Application(id.into()),
        ("exe", path) => Identity::Executable(path.into()),
        ("routine", id) => Identity::Routine(id.parse().ok()?),
        _ => return None,
    };
    normalize(&identity)
}

impl Pins {
    /// Loads the store's pin strings; unknown, duplicate and over-cap entries are dropped, order is kept.
    pub fn from_store(store: &Store) -> Self {
        let mut pins = Pins::default();
        for line in store.routines.iter().take(MAX_PINS) {
            if let Some(routine) = Routine::from_line(line)
                && pins.3.iter().all(|other| other.id != routine.id)
            {
                pins.3.push(routine);
            }
        }
        // A routine and its pin come and go together.
        for identity in store.pins.iter().filter_map(|text| decode(text)) {
            if !matches!(identity, Identity::Routine(_)) || pins.routine(&identity).is_some() {
                let _ = pins.add(identity);
            }
        }
        let Pins(list, _, _, routines) = &mut pins;
        routines.retain(|routine| list.contains(&Identity::Routine(routine.id)));
        for line in store.folders.iter().take(MAX_PINS / 2) {
            let mut parts = line.split('\t');
            let name = parts.next().unwrap_or_default();
            let mut members = Vec::new();
            for identity in parts.filter_map(decode) {
                if pins.position(&identity).is_some()
                    && pins.folder(&identity).is_none()
                    && !members.contains(&identity)
                {
                    members.push(identity);
                }
            }
            if members.len() >= 2 {
                pins.1.push(Folder {
                    name: folder_name(name),
                    members,
                });
            }
        }
        for identity in store.hidden.iter().filter_map(|text| decode(text)) {
            pins.hide(identity);
        }
        pins
    }

    /// Replaces the store's pin section; the caller marks the store dirty.
    pub fn write_to(&self, store: &mut Store) {
        store.pins = self.0.iter().filter_map(encode).collect();
        store.folders = self
            .1
            .iter()
            .map(|folder| {
                let mut line = folder.name.clone();
                for member in &folder.members {
                    if let Some(key) = encode(member) {
                        line.push('\t');
                        line.push_str(&key);
                    }
                }
                line
            })
            .collect();
        store.hidden = self.2.iter().filter_map(encode).collect();
        store.routines = self.3.iter().map(Routine::to_line).collect();
    }

    pub fn items(&self) -> &[Identity] {
        &self.0
    }

    pub fn position(&self, identity: &Identity) -> Option<usize> {
        let key = normalize(identity)?;
        self.0.iter().position(|pin| *pin == key)
    }

    /// Appends and returns the new index.
    pub fn add(&mut self, identity: Identity) -> Result<usize, PinError> {
        let key = normalize(&identity).ok_or(PinError::Unpinnable)?;
        if self.0.contains(&key) {
            return Err(PinError::Duplicate);
        }
        if self.0.len() >= MAX_PINS {
            return Err(PinError::Full);
        }
        self.0.push(key);
        Ok(self.0.len() - 1)
    }

    /// Adds a pin in front of pin `before` (at the end without one), and shows the app again if it was hidden.
    pub fn insert(
        &mut self,
        identity: Identity,
        before: Option<&Identity>,
    ) -> Result<(), PinError> {
        let last = self.add(identity)?;
        let added = self.0[last].clone();
        self.2.retain(|hidden| *hidden != added);
        if let Some(at) = before.and_then(|pin| self.position(pin)) {
            self.move_to(last, at);
        }
        Ok(())
    }

    pub fn hidden(&self) -> &[Identity] {
        &self.2
    }

    /// Hides an app from the dock; false when it cannot be (no usable key, already hidden, list full).
    pub fn hide(&mut self, identity: Identity) -> bool {
        match normalize(&identity) {
            Some(key) if !self.2.contains(&key) && self.2.len() < MAX_PINS => {
                self.2.push(key);
                true
            }
            _ => false,
        }
    }

    pub fn unhide(&mut self, index: usize) -> bool {
        index < self.2.len() && {
            self.2.remove(index);
            true
        }
    }

    /// Whether a running group is hidden: by its identity, or by its exe when an exe was hidden.
    pub fn hides(&self, identity: &Identity, executable: Option<&str>) -> bool {
        self.2.iter().any(|hidden| {
            hidden == identity
                || matches!(hidden, Identity::Executable(path) if executable == Some(path))
        })
    }

    pub fn remove(&mut self, identity: &Identity) -> bool {
        self.ungroup(identity);
        self.3
            .retain(|routine| Identity::Routine(routine.id) != *identity);
        self.position(identity)
            .map(|at| self.0.remove(at))
            .is_some()
    }

    pub fn routine(&self, identity: &Identity) -> Option<&Routine> {
        self.3
            .iter()
            .find(|routine| Identity::Routine(routine.id) == *identity)
    }

    /// Pins a new routine without steps at the end; `None` when the dock is full.
    pub fn add_routine(&mut self) -> Option<Identity> {
        let id = (1..).find(|id| self.routine(&Identity::Routine(*id)).is_none())?;
        let identity = Identity::Routine(id);
        self.add(identity.clone()).ok()?;
        self.3.push(Routine::new(id));
        Some(identity)
    }

    /// Changes the routine `identity` stands for; false when there is none or nothing changed.
    pub fn edit_routine(&mut self, identity: &Identity, edit: impl FnOnce(&mut Routine)) -> bool {
        let Some(routine) = self
            .3
            .iter_mut()
            .find(|routine| Identity::Routine(routine.id) == *identity)
        else {
            return false;
        };
        let before = routine.clone();
        edit(routine);
        *routine != before
    }

    /// Whether a routine opens this app.
    pub fn in_routine(&self, identity: &Identity) -> bool {
        self.3.iter().any(|routine| routine.apps.contains(identity))
    }

    /// The name the user gave this pin: its routine's, or its folder's.
    pub fn given_name(&self, identity: &Identity) -> Option<&str> {
        let routine = self.routine(identity).map(|routine| &routine.name);
        let name = routine.or_else(|| self.folder(identity).map(|folder| &folder.name))?;
        Some(name)
    }

    /// `display_name`, or the routine's own.
    pub fn label(&self, identity: &Identity) -> String {
        self.routine(identity)
            .map_or_else(|| display_name(identity), |routine| routine.name.clone())
    }

    pub fn folder(&self, identity: &Identity) -> Option<&Folder> {
        self.1
            .iter()
            .find(|folder| folder.members.contains(identity))
    }
    pub fn has_folders(&self) -> bool {
        !self.1.is_empty()
    }

    /// Whether grouping would fail only because both pins together no longer fit (`MAX_PINS`).
    pub fn group_full(&self, source: &Identity, target: &Identity) -> bool {
        let (Some(source), Some(target)) = (app_key(source), app_key(target)) else {
            return false;
        };
        source != target
            && self.0.len()
                + usize::from(self.position(&source).is_none())
                + usize::from(self.position(&target).is_none())
                > MAX_PINS
    }

    /// Whether `group` would join the two: usable and different pins, room for both, not already together.
    pub fn can_group(&self, source: &Identity, target: &Identity) -> bool {
        let (Some(source), Some(target)) = (app_key(source), app_key(target)) else {
            return false;
        };
        source != target
            && !self.group_full(&source, &target)
            && !self
                .folder(&source)
                .is_some_and(|folder| folder.members.contains(&target))
    }

    pub fn group(&mut self, source: &Identity, target: &Identity) -> bool {
        let (Some(source), Some(target)) = (normalize(source), normalize(target)) else {
            return false;
        };
        if !self.can_group(&source, &target) {
            return false;
        }
        let _ = self.add(source.clone());
        let _ = self.add(target.clone());
        self.ungroup(&source);
        if let Some(folder) = self
            .1
            .iter_mut()
            .find(|folder| folder.members.contains(&target))
        {
            folder.members.push(source.clone());
        } else {
            self.1.push(Folder {
                name: "Together".into(),
                members: vec![target, source.clone()],
            });
        }
        true
    }

    pub fn ungroup(&mut self, identity: &Identity) -> bool {
        let Some(identity) = normalize(identity) else {
            return false;
        };
        let mut changed = false;
        for folder in &mut self.1 {
            let before = folder.members.len();
            folder.members.retain(|member| member != &identity);
            changed |= before != folder.members.len();
        }
        self.1.retain(|folder| folder.members.len() >= 2);
        changed
    }

    /// Rewrites a pin (in the list, its folder, the hidden apps and the routines) to the identity its running windows now
    /// have: an exe pin to its app ID, so the next update that moves the exe cannot blank it, or an app pin
    /// the shell cannot start to its exe. Where `to` is already there, `from` just goes. Returns whether
    /// anything changed.
    pub fn upgrade(&mut self, from: &Identity, to: &Identity) -> bool {
        let (Some(from), Some(to)) = (normalize(from), normalize(to)) else {
            return false;
        };
        let mut changed = false;
        let lists = [&mut self.0, &mut self.2]
            .into_iter()
            .chain(self.1.iter_mut().map(|folder| &mut folder.members))
            .chain(self.3.iter_mut().map(|routine| &mut routine.apps));
        for list in lists {
            if let Some(at) = list.iter().position(|identity| *identity == from) {
                if list.contains(&to) {
                    list.remove(at);
                } else {
                    list[at] = to.clone();
                }
                changed = true;
            }
        }
        self.1.retain(|folder| folder.members.len() >= 2);
        changed
    }

    /// Names the routine, or the folder that holds the pin.
    pub fn rename(&mut self, identity: &Identity, name: &str) -> bool {
        if self.routine(identity).is_some() {
            return self.edit_routine(identity, |routine| routine.rename(name));
        }
        let Some(folder) = self
            .1
            .iter_mut()
            .find(|folder| folder.members.contains(identity))
        else {
            return false;
        };
        let name = folder_name(name);
        if folder.name == name {
            return false;
        }
        folder.name = name;
        true
    }

    /// Moves one pin to a new index. False (and no change) when either index is out of bounds or equal,
    /// so the caller sets the store dirty flag exactly once per real reorder.
    pub fn move_to(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.0.len() || to >= self.0.len() {
            return false;
        }
        let source = self.0[from].clone();
        let target = self.0[to].clone();
        let members = self
            .folder(&source)
            .map_or_else(|| vec![source], |folder| folder.members.clone());
        if members.contains(&target) {
            return false;
        }
        let targets = self
            .folder(&target)
            .map_or_else(|| vec![target], |folder| folder.members.clone());
        self.0.retain(|pin| !members.contains(pin));
        let positions = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, pin)| targets.contains(pin))
            .map(|(index, _)| index);
        let at = if from < to {
            positions.max().unwrap_or(0) + 1
        } else {
            positions.min().unwrap_or(0)
        };
        self.0.splice(at..at, members);
        true
    }
}

fn folder_name(name: &str) -> String {
    clean_name(name, "Together")
}

/// A name the user typed, cut to what a row and the store can hold; `empty` when nothing is left.
pub(crate) fn clean_name(name: &str, empty: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(40)
        .collect();
    if name.is_empty() { empty.into() } else { name }
}

fn has_extension(path: &str, extension: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// Whether a dropped file is one the dock can pin: a program, or a shortcut.
pub fn is_program(path: &str) -> bool {
    has_extension(path, "exe") || has_extension(path, "lnk")
}

/// What pinning a dropped program or shortcut adds: the app itself, so its windows join the pin. A shortcut that is
/// more than its program (it has arguments, or an installer owns it) is pinned as the file it is. `None` when the
/// app is pinned already, under its app ID or its exe.
pub fn dropped(path: &str, pins: &Pins) -> Option<Identity> {
    // A share is not looked at here (it may stall the host).
    let link = (has_extension(path, "lnk") && !crate::shelf_os::is_network(path))
        .then(|| crate::jump::shortcut(path));
    let (id, exe) = match link {
        Some((id, target, arguments)) => (
            id,
            target.filter(|target| {
                has_extension(target, "exe")
                    && arguments.is_none()
                    && !target.to_lowercase().contains(r"\windows\installer\")
            }),
        ),
        None => (None, Some(path.to_owned())),
    };
    let twin = exe.as_deref().is_some_and(|exe| {
        pins.items().iter().any(|pin| match pin {
            Identity::Executable(pinned) => id.is_some() && pinned.eq_ignore_ascii_case(exe),
            Identity::Application(_) => {
                id.is_none()
                    && crate::jump::program(pin).is_some_and(|own| own.eq_ignore_ascii_case(exe))
            }
            Identity::Routine(_) | Identity::Unavailable(_) => false,
        })
    });
    let identity = id.map_or_else(
        || Identity::Executable(exe.unwrap_or_else(|| path.to_owned())),
        Identity::Application,
    );
    (!twin && pins.position(&identity).is_none()).then_some(identity)
}

/// Shared presentation name for dock labels and folder rows. Missing shell metadata never exposes an AUMID.
pub fn display_name(identity: &Identity) -> String {
    if let Identity::Application(id) = identity {
        use windows::{
            Win32::{
                System::Com::CoTaskMemFree,
                UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY},
            },
            core::HSTRING,
        };
        let target = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
        // SAFETY: Shell metadata is queried only on demand; its allocated string is always freed.
        let name = unsafe {
            SHCreateItemFromParsingName::<_, _, IShellItem>(&target, None)
                .and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY))
                .ok()
                .map(|value| {
                    let name = value.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(value.0.cast()));
                    name
                })
        };
        return name
            .filter(|name| {
                !name.is_empty()
                    && !name.contains(id)
                    && name != id.split(['!', '_']).next().unwrap_or(id)
                    && !name.contains('!')
            })
            .unwrap_or_else(|| "App".into());
    }
    let name = match identity {
        Identity::Executable(path) => {
            let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
            file.strip_suffix(".exe")
                .or_else(|| file.strip_suffix(".lnk"))
                .unwrap_or(file)
        }
        _ => "",
    };
    if name.is_empty() { "App" } else { name }.to_string()
}

/// The letter on the tile of an app that has no picture. One that Windows no longer knows has lost its name too, so its
/// letter comes from its ID, which is never shown.
pub fn tile_letter(identity: &Identity) -> char {
    let name = display_name(identity);
    match identity {
        Identity::Application(id) if name == "App" => first_letter(id_word(id)),
        _ => first_letter(&name),
    }
}

/// The word that names the app in its ID: "Ledger" in "com.squirrel.Ledger.Ledger", "app.ledger.desktop" and
/// "Publisher.Ledger_hash!App".
fn id_word(id: &str) -> &str {
    let name = id.split(['!', '_']).next().unwrap_or(id);
    let filler = ["", "app", "browser", "client", "desktop"];
    name.rsplit('.')
        .find(|word| !filler.contains(&word.to_ascii_lowercase().as_str()))
        .unwrap_or(name)
}

/// What stands on a tile for `name`: its first letter or digit, or a dot when it has neither.
pub fn first_letter(name: &str) -> char {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('\u{2022}')
}

/// Shell target for launching a not-running pin; validated only when the user activates it, never scanned.
pub fn launch_target(identity: &Identity) -> Option<String> {
    match normalize(identity)? {
        Identity::Application(id) => Some(format!(r"shell:AppsFolder\{id}")),
        // A relative path would resolve against the search path or the working directory; only absolute ones launch.
        Identity::Executable(path) => std::path::Path::new(&path).is_absolute().then_some(path),
        Identity::Routine(_) | Identity::Unavailable(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_round_trip_and_dissolve_without_losing_pins() {
        let mut pins = Pins::default();
        assert!(pins.group(&app("A"), &app("B")));
        assert!(pins.group(&app("C"), &app("B")));
        assert!(pins.rename(&app("B"), "  Daily\tapps\n  "));
        let mut store = Store::default();
        pins.write_to(&mut store);
        assert_eq!(Pins::from_store(&store), pins);
        assert_eq!(pins.folder(&app("A")).unwrap().name, "Dailyapps");
        assert!(!pins.group(&app("A"), &app("B")));
        assert!(pins.ungroup(&app("A")));
        assert_eq!(pins.folder(&app("B")).unwrap().members.len(), 2);
        assert!(pins.remove(&app("C")));
        assert!(!pins.has_folders());
        assert_eq!(pins.items().len(), 2);
    }

    fn restart(pins: &Pins) -> Pins {
        let mut store = Store::default();
        pins.write_to(&mut store);
        Pins::from_store(&store)
    }

    #[test]
    fn a_routine_is_a_pin_that_survives_restart_rename_and_moves_and_goes_with_it() {
        let mut pins = Pins::default();
        pins.add(app("A")).unwrap();
        let (one, two) = (pins.add_routine().unwrap(), pins.add_routine().unwrap());
        assert_eq!(pins.items(), [app("A"), one.clone(), two.clone()]);
        let steps = crate::routine::sample(1);
        assert!(pins.edit_routine(&one, |routine| *routine = steps.clone()));
        assert!(!pins.edit_routine(&one, |_| {}), "nothing changed");
        assert!(pins.rename(&one, " Night ") && pins.move_to(2, 0));
        pins = restart(&pins);
        assert_eq!(pins.items(), [two.clone(), app("A"), one.clone()]);
        assert_eq!(
            (pins.given_name(&one), pins.label(&two)),
            (Some("Night"), "Routine".into())
        );
        assert_eq!(pins.routine(&one).unwrap().apps, steps.apps);
        // The app's new identity is followed here too, pinned or not.
        assert!(pins.in_routine(&steps.apps[1]));
        assert!(pins.upgrade(&steps.apps[1], &app("Notes")));
        assert_eq!(pins.routine(&one).unwrap().apps[1], app("Notes"));
        assert!(pins.remove(&one) && pins.routine(&one).is_none());
        assert_eq!(restart(&pins).items(), [two, app("A")]);
        assert_eq!(pins.add_routine(), Some(one), "its number is free again");
        assert!(pins.routine(&Identity::Routine(1)).unwrap().is_empty());
    }

    #[test]
    fn a_routine_joins_no_folder_and_none_fits_a_full_dock() {
        let mut pins = Pins::default();
        let routine = pins.add_routine().unwrap();
        pins.add(app("A")).unwrap();
        for (source, target) in [(&routine, &app("A")), (&app("A"), &routine)] {
            assert!(!pins.can_group(source, target) && !pins.group(source, target));
        }
        for n in 0..MAX_PINS - 2 {
            pins.add(app(&format!("X{n}"))).unwrap();
        }
        let before = pins.clone();
        assert!(pins.add_routine().is_none() && !pins.group_full(&routine, &app("A")));
        assert_eq!(pins, before);
    }

    #[test]
    fn a_routine_without_its_pin_or_a_pin_without_its_routine_is_dropped() {
        let store = Store {
            pins: ["app:A", "routine:1", "routine:2", "routine:x"]
                .map(String::from)
                .to_vec(),
            routines: ["2\tNight", "2\tTwice", "3\tUnpinned", "junk"]
                .map(String::from)
                .to_vec(),
            ..Store::default()
        };
        let pins = Pins::from_store(&store);
        assert_eq!(pins.items(), [app("A"), Identity::Routine(2)]);
        assert_eq!(pins.3.len(), 1);
        assert_eq!(pins.label(&Identity::Routine(2)), "Night");
    }

    #[test]
    fn grouping_is_refused_for_a_full_dock_the_same_app_or_a_shared_folder() {
        let mut pins = Pins::default();
        assert!(pins.can_group(&app("A"), &app("B")) && !pins.group_full(&app("A"), &app("B")));
        assert!(!pins.can_group(&app("A"), &app("A")));
        assert!(pins.group(&app("A"), &app("B")));
        assert!(!pins.can_group(&app("A"), &app("B")), "already together");
        // 31 pins incl. A and B: a third new app fits, a fourth pair of new apps does not.
        for n in 0..MAX_PINS - 3 {
            pins.add(app(&format!("X{n}"))).unwrap();
        }
        assert!(pins.can_group(&app("C"), &app("B")));
        assert!(pins.group(&app("C"), &app("B")));
        assert_eq!(pins.items().len(), MAX_PINS);
        assert!(pins.group_full(&app("D"), &app("E")) && !pins.can_group(&app("D"), &app("E")));
        assert!(!pins.group(&app("D"), &app("E")));
        // A pinned app joins a folder at the cap: no new pin is needed.
        assert!(pins.can_group(&app("X0"), &app("B")) && !pins.group_full(&app("X0"), &app("B")));
    }

    #[test]
    fn moving_a_folder_keeps_its_members_together() {
        let mut pins = Pins::default();
        for name in ["A", "B", "C", "D"] {
            pins.add(app(name)).unwrap();
        }
        assert!(pins.group(&app("A"), &app("C")));
        assert!(pins.move_to(0, 3));
        assert_eq!(pins.items(), &[app("B"), app("D"), app("C"), app("A")]);
        assert!(!pins.move_to(2, 3));
    }

    #[test]
    fn corrupt_folder_metadata_cannot_duplicate_or_hide_pins() {
        let store = Store {
            pins: vec!["app:A".into(), "app:B".into(), "app:C".into()],
            folders: vec![
                "\tapp:A\tapp:A\tapp:B\tapp:Missing".into(),
                "Other\tapp:B\tapp:C".into(),
            ],
            ..Store::default()
        };
        let pins = Pins::from_store(&store);
        assert_eq!(
            pins.folder(&app("A")).unwrap().members,
            [app("A"), app("B")]
        );
        assert_eq!(pins.folder(&app("A")).unwrap().name, "Together");
        assert!(pins.folder(&app("C")).is_none());
        let mut full = Pins::default();
        for index in 0..MAX_PINS {
            full.add(app(&format!("App{index}"))).unwrap();
        }
        let before = full.clone();
        assert!(!full.group(&app("New"), &app("App0")));
        assert_eq!(full, before);
    }

    fn app(id: &str) -> Identity {
        Identity::Application(id.into())
    }
    fn exe(path: &str) -> Identity {
        Identity::Executable(path.into())
    }

    #[test]
    fn add_dedupes_normalizes_and_caps() {
        let mut pins = Pins::default();
        assert_eq!(pins.add(app("A!App")), Ok(0));
        assert_eq!(pins.add(exe(r"C:\Tools\Edit.EXE")), Ok(1));
        assert_eq!(pins.items()[1], exe(r"c:\tools\edit.exe"));
        assert_eq!(
            pins.add(exe(r"c:\TOOLS\edit.exe")),
            Err(PinError::Duplicate)
        );
        assert_eq!(pins.add(app("A!App")), Err(PinError::Duplicate));
        for bad in [Identity::Unavailable(4), app(""), exe("a\nb")] {
            assert_eq!(pins.add(bad), Err(PinError::Unpinnable));
        }
        for n in pins.items().len()..MAX_PINS {
            assert_eq!(pins.add(app(&format!("P{n}"))), Ok(n));
        }
        assert_eq!(pins.add(app("one-too-many")), Err(PinError::Full));
        assert_eq!(pins.items().len(), MAX_PINS);
    }

    #[test]
    fn insert_pins_before_another_pin_or_its_folder_and_shows_a_hidden_app() {
        let mut pins = Pins::default();
        for name in ["A", "B", "C"] {
            pins.add(app(name)).unwrap();
        }
        assert!(pins.group(&app("C"), &app("B")));
        assert!(pins.hide(exe(r"c:\new.exe")));
        assert_eq!(pins.insert(exe(r"C:\New.exe"), Some(&app("C"))), Ok(()));
        assert_eq!(pins.insert(app("End"), None), Ok(()));
        let new = exe(r"c:\new.exe");
        assert_eq!(
            pins.items(),
            [app("A"), new.clone(), app("B"), app("C"), app("End")]
        );
        assert!(pins.hidden().is_empty());
        // A second drop changes nothing, and the order survives a restart.
        assert_eq!(pins.insert(new, Some(&app("A"))), Err(PinError::Duplicate));
        let mut store = Store::default();
        pins.write_to(&mut store);
        assert_eq!(Pins::from_store(&store), pins);
    }

    #[test]
    fn remove_and_position_use_the_canonical_key() {
        let mut pins = Pins::default();
        pins.add(exe(r"c:\a.exe")).unwrap();
        pins.add(app("B")).unwrap();
        assert_eq!(pins.position(&exe(r"C:\A.EXE")), Some(0));
        assert!(!pins.remove(&app("missing")));
        assert!(!pins.remove(&Identity::Unavailable(1)));
        assert!(pins.remove(&exe(r"C:\A.exe")));
        assert_eq!(pins.items(), [app("B")]);
    }

    #[test]
    fn an_exe_pin_upgrades_to_its_app_id_everywhere_once() {
        let mut pins = Pins::default();
        pins.add(exe(r"C:\Apps\Chat\app-1.0\chat.exe")).unwrap();
        pins.add(exe(r"c:\tools\edit.exe")).unwrap();
        assert!(pins.group(
            &exe(r"c:\apps\chat\app-1.0\chat.exe"),
            &exe(r"c:\tools\edit.exe")
        ));
        pins.hide(exe(r"c:\apps\chat\app-1.0\chat.exe"));
        let chat = app("com.squirrel.Chat.Chat");
        assert!(pins.upgrade(&exe(r"c:\apps\chat\app-1.0\chat.exe"), &chat));
        assert_eq!(pins.items(), [chat.clone(), exe(r"c:\tools\edit.exe")]);
        assert_eq!(pins.hidden(), std::slice::from_ref(&chat));
        assert!(pins.folder(&chat).is_some());
        assert!(!pins.upgrade(&exe(r"c:\apps\chat\app-1.0\chat.exe"), &chat));
        // A second exe of an app already pinned by ID folds into that pin.
        pins.add(exe(r"c:\apps\chat\app-1.1\chat.exe")).unwrap();
        assert!(pins.upgrade(&exe(r"c:\apps\chat\app-1.1\chat.exe"), &chat));
        assert_eq!(pins.items(), [chat, exe(r"c:\tools\edit.exe")]);
    }

    #[test]
    fn reorder_bounds() {
        let mut pins = Pins::default();
        for id in ["a", "b", "c"] {
            pins.add(app(id)).unwrap();
        }
        let before = pins.clone();
        for (from, to) in [(0, 3), (3, 0), (1, 1), (9, 9), (usize::MAX, 0)] {
            assert!(!pins.move_to(from, to), "{from}->{to}");
            assert_eq!(pins, before);
        }
        assert!(pins.move_to(0, 2));
        assert_eq!(pins.items(), [app("b"), app("c"), app("a")]);
        assert!(pins.move_to(2, 0));
        assert_eq!(pins.items(), [app("a"), app("b"), app("c")]);
        assert!(!Pins::default().move_to(0, 0));
    }

    #[test]
    fn names_and_launch_targets() {
        assert_eq!(display_name(&app("ROQA.Missing_123!App")), "App");
        assert_eq!(display_name(&exe(r"c:\tools\edit.exe")), "edit");
        assert_eq!(display_name(&Identity::Unavailable(1)), "App");
        assert_eq!(display_name(&app("!x")), "App");
        assert_eq!(
            launch_target(&app("A!App")).unwrap(),
            r"shell:AppsFolder\A!App"
        );
        assert_eq!(launch_target(&exe(r"C:\X.exe")).unwrap(), r"c:\x.exe");
        assert_eq!(launch_target(&Identity::Unavailable(1)), None);
    }

    #[test]
    fn a_tile_without_a_picture_has_its_apps_own_letter() {
        for (identity, letter) in [
            (exe(r"c:\tools\edit.exe"), 'E'),
            // Windows no longer knows these, so only the ID is left.
            (app("Ledgerly"), 'L'),
            (app("com.squirrel.Ledgerly.Ledgerly"), 'L'),
            (app("app.ledgerly.desktop"), 'L'),
            (app("ROQA.Missing_123!App"), 'M'),
        ] {
            assert_eq!(tile_letter(&identity), letter, "{identity:?}");
        }
    }

    #[test]
    fn store_round_trip_through_a_real_file() {
        let mut pins = Pins::default();
        pins.add(app("Microsoft.Edge_8wekyb3d8bbwe!App")).unwrap();
        pins.add(exe(r"c:\apps\a=b.exe")).unwrap();
        let mut store = Store::default();
        pins.write_to(&mut store);
        assert_eq!(
            store.pins,
            [
                "app:Microsoft.Edge_8wekyb3d8bbwe!App",
                r"exe:c:\apps\a=b.exe"
            ]
        );
        let path = std::env::temp_dir().join(format!("roqa-pins-test-{}.roqa", std::process::id()));
        store.save(&path).unwrap();
        let (loaded, state) = crate::store::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(state, crate::store::Load::Loaded);
        assert_eq!(Pins::from_store(&loaded), pins);
    }

    #[test]
    fn hidden_apps_match_by_identity_or_exe_and_survive_the_store() {
        let mut pins = Pins::default();
        assert!(pins.hide(app("A!App")) && pins.hide(exe(r"C:\X.exe")));
        assert!(!pins.hide(app("A!App")) && !pins.hide(Identity::Unavailable(1)));
        assert!(pins.hides(&app("A!App"), None));
        assert!(pins.hides(&app("B!App"), Some(r"c:\x.exe")));
        assert!(!pins.hides(&app("B!App"), None));
        let mut store = Store::default();
        pins.write_to(&mut store);
        assert_eq!(Pins::from_store(&store), pins);
        assert!(pins.unhide(0) && !pins.unhide(5));
        assert_eq!(pins.hidden(), [exe(r"c:\x.exe")]);
    }

    #[test]
    fn from_store_drops_junk_duplicates_and_overflow() {
        let junk = ["app:A", "bogus", "exe:", "app:A", "exe:C:\\B.exe", "app:"];
        let store = Store {
            pins: (junk.iter().map(|s| s.to_string()))
                .chain((0..MAX_PINS + 5).map(|n| format!("app:X{n}")))
                .collect(),
            ..Store::default()
        };
        let pins = Pins::from_store(&store);
        assert_eq!(pins.items().len(), MAX_PINS);
        assert_eq!(&pins.items()[..2], [app("A"), exe(r"c:\b.exe")]);
        assert_eq!(Pins::from_store(&Store::default()), Pins::default());
    }

    #[test]
    fn only_absolute_executable_paths_launch() {
        for bad in ["edit.exe", r"tools\edit.exe", "cmd", r"\x.exe"] {
            assert_eq!(launch_target(&exe(bad)), None, "{bad}");
        }
        assert!(launch_target(&exe(r"\\host\share\a.exe")).is_some());
    }
}
