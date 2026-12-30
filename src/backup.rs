//! Transferable preferences only. Parsing never opens, renames or changes a source file.
use crate::{pins::Pins, settings::Settings, store::Store};
use std::{collections::BTreeMap, path::Path};

// Each key with the name the import review shows: the exact words of its Settings row, where it has one.
// Explicit allowlist: new local settings do not become transferable by accident.
const KEYS: &[(&str, &str)] = &[
    ("dock", "Show the dock"),
    ("notch", "Show the notch"),
    ("sound", "Finish sound"),
    ("shelfcap", "Shelf size"),
    ("theme", "Theme"),
    ("darktheme", "Dark theme"),
    ("dockstyle", "Dock style"),
    ("docksize", "Dock size"),
    ("middleclick", "Middle-click on an app"),
    ("dockreserve", "Reserve space for the dock"),
    ("dockbadge", "Show estimated notification badges"),
    ("desktop", "Show only windows on this desktop"),
    ("eyes", "Show Nuqta"),
    ("mascotdock", "Nuqta lives"),
    ("agents", "Show agent status"),
    ("privacy", "Privacy indicator"),
    ("clipcopy", "Keep copied text on the Shelf"),
    ("notifs", "Show Windows notifications"),
    ("city", "City"),
    ("detect", "Detect location automatically"),
    ("units", "Temperature units"),
    ("premind", "Prayer reminders"),
    ("pmethod", "Prayer method"),
    ("plead", "Heads-up before the prayer"),
    ("hijriadj", "Hijri date"),
    ("psound", "Prayer sound"),
    ("limgroup", "Antigravity models"),
    ("fshide", "In full screen"),
    ("fsstrip", "Slim strip in full screen"),
    ("dockauto", "Hide behind windows"),
    ("notchauto", "Hide behind windows"),
    ("revealdelay", "Reveal delay"),
    ("hidedelay", "Hide delay"),
    ("openwait", "Hover wait"),
    ("dockleft", "Icons at the start"),
    ("dockmag", "Magnify icons under the pointer"),
    ("dockrecent", "Show recently closed apps"),
    ("notchopen", "Open the notch"),
    ("notchsize", "Notch size"),
    ("animspeed", "Animation speed"),
    ("rsounds", "Reminder sounds"),
    ("ppause", "Pause media at prayer time"),
    ("dockmoon", "Moon on the dock"),
    ("pshift", "Time adjustments"),
    ("water", "Water reminders"),
    ("wcfg", "Water schedule"),
    ("pcfg", "Focus round timing"),
    ("matchaccent", "Match Windows accent colour"),
    ("hidecapture", "Hide from screen sharing"),
    ("capspill", "Caps Lock on the notch"),
    ("hidetaskbar", "Hide Windows taskbar"),
    ("clickthru", "Click through while holding a key"),
    ("clickkey", "Click-through key"),
    ("dlpill", "Say when downloads finish"),
    ("dockwidgets", "Readings on the dock"),
    ("dockorder", "Order of dock readings"),
    ("dockwidgetlimit", "How many readings to show"),
    ("netbits", "Network speed"),
    ("weeksun", "Week starts on"),
    ("weeknum", "Week numbers"),
    ("caldate", "Calendar dates"),
    ("pilllow", "Low battery bolt when closed"),
    ("lowat", "Low battery at"),
    ("diskdrive", "Disk to show"),
    ("pageorder", "Tab order"),
    ("tabmedia", "Media tab"),
    ("tabweather", "Weather tab"),
    ("tabprayer", "Prayer tab"),
    ("tabtimer", "Timer tab"),
    ("tabshelf", "Shelf tab"),
    ("tablimits", "Show AI limits in the dock"),
    ("tabwidgets", "Now tab"),
    ("dbstart", "Start button"),
    ("dbsearch", "Search button"),
    ("dbtask", "Task View button"),
    ("dbdesk", "Show desktop button"),
    ("dbquick", "Command center button"),
    ("dbplaces", "Drives and Recycle Bin button"),
    ("dbtray", "Hidden icons button"),
    ("dbnotify", "Notifications button"),
    ("hknotch", "Open or close the notch"),
    ("hkapps", "Open dock apps by number"),
    ("hkdock", "Hide or show the dock"),
    ("hktray", "Open hidden icons"),
    ("hkmic", "Mute the microphone"),
    ("hkocr", "Copy text from screen"),
    ("hknotchkeys", "Keys to open or close the notch"),
    ("hkappskeys", "Keys to open dock apps"),
    ("hkdockkeys", "Keys to hide or show the dock"),
    ("hktraykeys", "Keys to open hidden icons"),
    ("hkmickeys", "Keys to mute the microphone"),
    ("hkocrkeys", "Keys to copy text from screen"),
    ("noticegrace", "Stay closed after I dismiss"),
    ("pillpray", "Next prayer when closed"),
    ("textcontrast", "Improve text contrast"),
    ("ramadan", "Ramadan mode"),
    ("imsak", "Imsak"),
    ("suhoor", "Suhoor reminder"),
    ("fasttick", "Fasting tick"),
    ("isound", "Iftar sound"),
    ("jumuah", "Jumu'ah reminder"),
    ("kahf", "Surah al-Kahf nudge"),
    ("tahajjud", "Tahajjud reminder"),
    ("duha", "Duha reminder"),
    ("sfast", "Sunnah fasting"),
    ("eid", "Eid and Arafah notices"),
    ("dhikrnudge", "Dhikr after prayer"),
    ("adhkarm", "Morning adhkar"),
    ("adhkare", "Evening adhkar"),
    ("dhikrrand", "Random dhikr"),
    ("adhkarat", "Reminder time"),
    ("ptrack", "Prayer tracking"),
    ("ptlead", "Reminder to record"),
    ("ptremind", "Tracking reminder prayers"),
    ("ptstreak", "Show streaks"),
    ("psound1", "Fajr sound"),
    ("psound2", "Dhuhr sound"),
    ("psound3", "Asr sound"),
    ("psound4", "Maghrib sound"),
    ("psound5", "Isha sound"),
    ("tabdhikr", "Dhikr tab"),
    ("hanafi", "Asr time"),
    ("dockgroup", "Group readings"),
    ("dockgroupstyle", "Group style"),
    ("dockgroupopen", "Group opens on"),
];

fn transfers(key: &str) -> bool {
    KEYS.iter().any(|(known, _)| *known == key)
}
/// Kept on this PC: never exported. Every `Settings::write_lines` key is in exactly one list.
#[cfg(test)]
const LOCAL: &[&str] = &[
    "autostart",
    "off",
    "lyrics",
    "sysbar",
    "updchk",
    "limcodex",
    "limagy",
];
/// The settings that name an audio file.
const SOUND_KEYS: [&str; 7] = [
    "psound", "isound", "psound1", "psound2", "psound3", "psound4", "psound5",
];

pub type Values = BTreeMap<String, String>;
pub fn values(settings: &Settings) -> Values {
    let mut lines = String::new();
    settings.write_lines(&mut lines);
    let mut result: Values = lines
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| transfers(key))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    // Empty values are real preferences, not omitted keys.
    result.insert("city".into(), settings.city.clone());
    result.insert("psound".into(), settings.prayer_sound.clone());
    result.insert("isound".into(), settings.iftar_sound.clone());
    for (n, sound) in settings.prayer_sounds.iter().enumerate() {
        result.insert(format!("psound{}", n + 1), sound.clone());
    }
    result.insert(
        "diskdrive".into(),
        settings
            .widgets
            .disk_drive
            .map_or_else(String::new, |d| (d as char).to_string()),
    );
    result
}
fn set(settings: &mut Settings, key: &str, value: &str) -> bool {
    match (key, value) {
        ("city", "") => {
            settings.city.clear();
            true
        }
        ("psound", "") => {
            settings.prayer_sound.clear();
            true
        }
        ("isound", "") => {
            settings.iftar_sound.clear();
            true
        }
        ("psound1" | "psound2" | "psound3" | "psound4" | "psound5", "") => {
            settings.prayer_sounds[usize::from(key.as_bytes()[6] - b'1')].clear();
            true
        }
        ("diskdrive", "") => {
            settings.widgets.disk_drive = None;
            true
        }
        _ => settings.set(key, value),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinConfig {
    pub pins: Vec<String>,
    pub folders: Vec<String>,
    pub hidden: Vec<String>,
    pub routines: Vec<String>,
}
/// An app in a routine's line.
fn is_app(part: &str) -> bool {
    part.starts_with("exe:") || part.starts_with("app:")
}
impl PinConfig {
    pub fn from_pins(pins: &Pins) -> Self {
        let mut store = Store::default();
        pins.write_to(&mut store);
        Self {
            pins: store.pins,
            folders: store.folders,
            hidden: store.hidden,
            routines: store.routines,
        }
    }
    pub fn to_pins(&self) -> Pins {
        Pins::from_store(&Store {
            pins: self.pins.clone(),
            folders: self.folders.clone(),
            hidden: self.hidden.clone(),
            routines: self.routines.clone(),
            ..Default::default()
        })
    }
    /// A pin or hidden app a backup may name.
    fn target(key: &str) -> bool {
        if key.len() > 2048 || key.chars().any(hidden_char) {
            return false;
        }
        match key.split_once(':') {
            Some(("exe", path)) => local_path(path) && path.to_ascii_lowercase().ends_with(".exe"),
            Some(("app", id)) => !id.is_empty() && !id.contains([':', '/', '\\', '"', ' ']),
            _ => false,
        }
    }
    fn validate(&self) -> bool {
        // A routine's pin is checked by the roundtrip, the apps it opens like any pin.
        let pins = self.pins.iter().filter(|p| !p.starts_with("routine:"));
        let mut apps = self.routines.iter().flat_map(|line| line.split('\t'));
        pins.chain(&self.hidden).all(|p| Self::target(p))
            && apps.all(|part| !is_app(part) || Self::target(part))
            // Roundtrip equality detects dropped duplicates, bad folders/members, bounds and normalization.
            && Self::from_pins(&self.to_pins()) == *self
    }
}

/// What a backup left out, by name: an app's own or the setting's row; none when it holds everything.
pub fn left_out(left: &[String]) -> Option<String> {
    let first = left.first()?;
    let name = crate::pins::decode(first).map_or_else(
        || setting_name(first),
        |identity| crate::pins::display_name(&identity),
    );
    Some(match left.len() - 1 {
        0 => format!("Left out {name}."),
        more => format!("Left out {name} and {more} more."),
    })
}

/// A sound setting a backup may not carry: only a local audio file, a preset or nothing travels.
fn sound_refused(key: &str, value: &str) -> bool {
    SOUND_KEYS.contains(&key)
        && !matches!(value, "" | crate::prayer_tab::SILENT)
        && (!local_path(value) || !crate::prayer_tab::is_audio(Path::new(value)))
}

/// A local drive path only: no UNC, device namespace, alternate stream, command or relative target.
fn local_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && b[2] == b'\\'
        && !path[2..].contains([':', '"', '*', '?', '<', '>', '|', '/'])
        && !path.chars().any(hidden_char)
        && !path[3..].split('\\').any(|p| {
            p == ".."
                || p == "."
                || p.ends_with([' ', '.'])
                || matches!(
                    p.split('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_uppercase()
                        .as_str(),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "COM5"
                        | "COM6"
                        | "COM7"
                        | "COM8"
                        | "COM9"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                        | "LPT4"
                        | "LPT5"
                        | "LPT6"
                        | "LPT7"
                        | "LPT8"
                        | "LPT9"
                )
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Newer,
    TooLarge,
    Io,
}
impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::Newer => "This backup needs a newer ROQA.",
            Self::TooLarge => "Backup is too large. Choose another.",
            _ => "Couldn't read this backup. Choose another.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Document {
    pub settings: Values,
    pub pins: Option<PinConfig>,
    /// Immutable original input; Refresh never follows a replaced file at the same path.
    pub source: Option<std::sync::Arc<[u8]>>,
}
impl Document {
    /// What a backup may carry, and the pins, hidden apps and settings left out because an import would refuse them:
    /// one network path never blocks the rest.
    pub fn export(settings: &Settings, pins: &Pins) -> (Self, Vec<String>) {
        let mut left = Vec::new();
        let mut pins = PinConfig::from_pins(pins);
        for list in [&mut pins.pins, &mut pins.hidden] {
            list.retain(|key| {
                let kept = PinConfig::target(key) || key.starts_with("routine:");
                if !kept {
                    left.push(key.clone());
                }
                kept
            });
        }
        // The name comes second; only a part after it is an app.
        for line in &mut pins.routines {
            let parts = line.split('\t').enumerate().filter(|(index, part)| {
                let kept = *index < 2 || !is_app(part) || PinConfig::target(part);
                if !kept && !left.iter().any(|key| key == part) {
                    left.push((*part).to_owned());
                }
                kept
            });
            *line = parts.map(|(_, part)| part).collect::<Vec<_>>().join("\t");
        }
        // A folder loses the members whose pins stayed behind, and goes with its last pair.
        let pins = PinConfig::from_pins(&pins.to_pins());
        let mut settings = values(settings);
        settings.retain(|key, value| {
            let kept = !value.chars().any(hidden_char) && !sound_refused(key, value);
            if !kept {
                left.push(key.clone());
            }
            kept
        });
        let doc = Self {
            settings,
            pins: Some(pins),
            source: None,
        };
        (doc, left)
    }
    pub fn sound(path: String) -> Self {
        Self {
            settings: Values::from([("psound".into(), path)]),
            pins: None,
            source: None,
        }
    }
    pub fn serialize(&self) -> Result<String, Error> {
        let mut text = String::from("roqa-backup=1\n[settings]\n");
        for (key, value) in &self.settings {
            text.push_str(&format!("{key}={value}\n"));
        }
        if let Some(pins) = &self.pins {
            text.push_str("[pins]\n");
            for (key, list) in [
                ("pin", &pins.pins),
                ("folder", &pins.folders),
                ("hide", &pins.hidden),
                ("routine", &pins.routines),
            ] {
                for value in list {
                    text.push_str(&format!("{key}={value}\n"));
                }
            }
        }
        text.push_str("end\n");
        // Export is held to the same bounds and grammar as import.
        parse(text.as_bytes())?;
        Ok(text)
    }
    pub fn candidate(
        &self,
        current: &Settings,
        count: usize,
        facts: &Facts,
    ) -> (Settings, Vec<String>) {
        let mut settings = current.clone();
        let mut notes = Vec::new();
        for (key, value) in &self.settings {
            if SOUND_KEYS.contains(&key.as_str()) && !facts.sound_ok {
                notes.push("Sound missing. Current sound stays.".into());
            } else {
                set(&mut settings, key, value);
            }
        }
        if settings.shelf_cap < count {
            settings.shelf_cap = current.shelf_cap;
            notes.push("Shelf size stays. Files would be removed.".into());
        }
        (settings.clamped(), notes)
    }
}

pub fn parse(bytes: &[u8]) -> Result<Document, Error> {
    if bytes.len() as u64 > crate::store::MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Invalid)?;
    let mut lines = text.lines();
    let header = lines.next().ok_or(Error::Invalid)?;
    if header != "roqa-backup=1" {
        return Err(
            if header
                .strip_prefix("roqa-backup=")
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|v| v > 1)
            {
                Error::Newer
            } else {
                Error::Invalid
            },
        );
    }
    let mut doc = Document {
        settings: Values::new(),
        pins: None,
        source: Some(bytes.into()),
    };
    let (mut section, mut settings_seen, mut ended) = (0, false, false);
    let mut probe = Settings::default();
    for line in lines.by_ref() {
        match line {
            "[settings]" if !settings_seen && section == 0 => {
                settings_seen = true;
                section = 1;
            }
            "[pins]" if doc.pins.is_none() => {
                doc.pins = Some(PinConfig {
                    pins: vec![],
                    folders: vec![],
                    hidden: vec![],
                    routines: vec![],
                });
                section = 2;
            }
            "end" => {
                ended = true;
                break;
            }
            _ => {
                let (key, value) = line.split_once('=').ok_or(Error::Invalid)?;
                // Two buttons of an older build's backup, read below.
                if section == 1 && matches!((key, value), ("edgevol" | "edgebri", "0" | "1")) {
                    continue;
                }
                if section == 1 {
                    if !transfers(key)
                        || doc.settings.contains_key(key)
                        || value.chars().any(hidden_char)
                        || !set(&mut probe, key, value)
                    {
                        return Err(Error::Invalid);
                    }
                    // Clamping must not silently repair imported values. Coupled settings are checked together below.
                    doc.settings.insert(key.to_owned(), value.to_owned());
                } else if section == 2 {
                    let pins = doc.pins.as_mut().ok_or(Error::Invalid)?;
                    match key {
                        "pin" => pins.pins.push(value.into()),
                        "folder" => pins.folders.push(value.into()),
                        "hide" => pins.hidden.push(value.into()),
                        "routine" => pins.routines.push(value.into()),
                        _ => return Err(Error::Invalid),
                    }
                } else {
                    return Err(Error::Invalid);
                }
            }
        }
    }
    if !ended || lines.next().is_some() || (doc.settings.is_empty() && doc.pins.is_none()) {
        return Err(Error::Invalid);
    }
    if crate::settings::had_level_button(text) {
        set(&mut probe, "dbquick", "1");
        doc.settings.insert("dbquick".into(), "1".into());
    }
    let raw = values(&probe);
    let canonical = values(&probe.clamped());
    if doc.settings.iter().any(|(k, v)| sound_refused(k, v)) {
        return Err(Error::Invalid);
    }
    if doc.settings.iter().any(|(k, v)| {
        (if matches!(k.as_str(), "dock" | "notch" | "darktheme") {
            raw.get(k)
        } else {
            canonical.get(k)
        }) != Some(v)
    }) || doc.pins.as_ref().is_some_and(|p| !p.validate())
    {
        return Err(Error::Invalid);
    }
    Ok(doc)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub sound_ok: bool,
    pub missing: Vec<String>,
}
impl Facts {
    /// Worker only. No recursive scans, shell resolution or network probes.
    pub fn check(doc: &Document) -> Self {
        let sound_ok = SOUND_KEYS.iter().all(|key| {
            doc.settings.get(*key).is_none_or(|p| {
                matches!(p.as_str(), "" | crate::prayer_tab::SILENT)
                    || (local_path(p)
                        && crate::prayer_tab::is_audio(Path::new(p))
                        && !crate::shelf_os::is_network(p)
                        && Path::new(p).is_file())
            })
        });
        let mut missing = Vec::new();
        if let Some(pins) = &doc.pins {
            let keys = pins.pins.iter().chain(&pins.hidden).map(String::as_str);
            let opened = pins
                .routines
                .iter()
                .flat_map(|line| line.split('\t').skip(2));
            for key in keys.chain(opened) {
                if let Some(path) = key.strip_prefix("exe:")
                    && !missing.iter().any(|known| known == key)
                    && (crate::shelf_os::is_network(path) || !Path::new(path).is_file())
                {
                    missing.push(key.to_owned());
                }
            }
        }
        Self { sound_ok, missing }
    }
}

#[derive(Clone)]
pub struct Preview {
    pub path: String,
    pub doc: Document,
    pub facts: Facts,
    pub settings: Settings,
    pub pins: PinConfig,
    pub epoch: u64,
    pub shelf_count: usize,
}
impl Preview {
    pub fn proposed(&self) -> (Settings, PinConfig, Vec<String>) {
        let (settings, notes) = self
            .doc
            .candidate(&self.settings, self.shelf_count, &self.facts);
        (
            settings,
            self.doc.pins.clone().unwrap_or_else(|| self.pins.clone()),
            notes,
        )
    }
    pub fn changed(&self) -> bool {
        let (s, p, _) = self.proposed();
        s != self.settings || p != self.pins
    }
    /// What Import would change, in one line read before its button.
    pub fn change_line(&self) -> String {
        let (next, pins, _) = self.proposed();
        let (before, after) = (values(&self.settings), values(&next));
        let count = after
            .iter()
            .filter(|(k, v)| before.get(*k) != Some(*v))
            .count();
        change_words(count, pins != self.pins)
    }
    pub fn details(&self) -> String {
        let (next, pins, notes) = self.proposed();
        let before = values(&self.settings);
        let after = values(&next);
        let changed = after
            .iter()
            .filter(|(k, v)| before.get(*k) != Some(*v))
            .count();
        let mut text = format!(
            "Review backup\n{}\n{}\nPreview only. Nothing changed.\n{changed} settings · {} pins · {} folders · {} hidden apps\n",
            Path::new(&self.path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
            isolate(&self.path),
            pins.pins.len(),
            pins.folders.len(),
            pins.hidden.len()
        );
        for (key, value) in &after {
            if before.get(key) != Some(value) {
                text.push_str(&format!(
                    "\n{}\nNow: {}\nBackup: {}\n",
                    setting_name(key),
                    display(key, &before[key]),
                    display(key, value)
                ));
            }
        }
        if self.doc.pins.is_some() {
            let named = |pins: &PinConfig| -> [Vec<String>; 2] {
                let read = |line: &String| crate::routine::Routine::from_line(line);
                let routines: Vec<_> = pins.routines.iter().filter_map(read).collect();
                // A routine's pin reads as its name; the number means nothing to a person.
                let name = |key: &String| {
                    let id = key.strip_prefix("routine:")?.parse().ok()?;
                    let routine = routines.iter().find(|routine| routine.id == id)?;
                    Some(format!("Routine: {}", routine.name))
                };
                [
                    pins.pins
                        .iter()
                        .map(|key| name(key).unwrap_or_else(|| key.clone()))
                        .collect(),
                    routines.iter().map(|routine| routine.review()).collect(),
                ]
            };
            let ([old_pins, old_routines], [new_pins, new_routines]) =
                (named(&self.pins), named(&pins));
            for (name, old, new) in [
                ("Pins", &old_pins, &new_pins),
                ("Folders and members", &self.pins.folders, &pins.folders),
                ("Hidden apps", &self.pins.hidden, &pins.hidden),
                ("Routines", &old_routines, &new_routines),
            ] {
                text.push_str(&format!(
                    "\n{name}\nNow: {}\nBackup: {}\n",
                    list(old),
                    list(new)
                ));
            }
        }
        for path in &self.facts.missing {
            text.push_str(&format!("\nMissing here: {}\n", isolate(path)));
        }
        for note in notes {
            text.push_str(&format!("\n{note}\n"));
        }
        text.push_str("\nYour display choices stay.\nStartup stays.\nTool permissions stay.\nUndo lasts until ROQA quits.");
        if !self.changed() {
            text.push_str("\nThis backup matches your settings.");
        }
        text
    }
}
fn change_words(settings: usize, pins: bool) -> String {
    let counted = match settings {
        1 => "1 setting".to_owned(),
        n => format!("{n} settings"),
    };
    match (settings, pins) {
        (0, false) => "Nothing to change.".into(),
        (0, true) => "Changes your pins only.".into(),
        (_, true) => format!("Changes {counted} and your pins."),
        (_, false) => format!("Changes {counted}."),
    }
}
fn list(items: &[String]) -> String {
    if items.is_empty() {
        "None".into()
    } else {
        items
            .iter()
            .map(|item| {
                item.split('\t')
                    .map(|part| {
                        if is_app(part) {
                            isolate(part)
                        } else {
                            part.into()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
/// Control and direction characters could spoof the review text, so they are refused.
fn hidden_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
fn isolate(path: &str) -> String {
    // GDI supports directional embeddings, but displays isolate controls as boxes.
    format!("\u{202a}{path}\u{202c}")
}
fn display(key: &str, value: &str) -> String {
    match key {
        "theme" | "darktheme" => {
            return crate::theme::Theme::from_key(value)
                .map_or(value, |v| v.label())
                .into();
        }
        "dockstyle" => {
            return crate::layout::DockStyle::from_key(value)
                .map_or(value, |v| v.label())
                .into();
        }
        "middleclick" => {
            return crate::dock::MiddleClick::from_key(value)
                .map_or(value, |v| v.label())
                .into();
        }
        "units" => {
            return crate::weather::Units::from_key(value)
                .map_or(value, |v| v.label())
                .into();
        }
        "pmethod" => {
            return crate::prayer::Method::from_key(value)
                .map_or(value, |v| v.label())
                .into();
        }
        "caldate" => {
            return crate::widgets::CalDates::from_key(value)
                .map_or(value, |v| v.label())
                .into();
        }
        "hijriadj" => {
            return if value == "0" {
                "As calculated".into()
            } else {
                format!("{value} days")
            };
        }
        "dockwidgets" => {
            let mask = value.parse::<u8>().unwrap_or_default();
            let names = ["Weather", "Prayer", "Calendar", "Water", "System", "Timer"];
            let enabled = names
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, name)| *name)
                .collect::<Vec<_>>();
            return if enabled.is_empty() {
                "None".into()
            } else {
                enabled.join(" · ")
            };
        }
        "pshift" | "wcfg" | "pcfg" => {
            let labels: &[&str] = match key {
                "pshift" => &[
                    "Fajr minutes",
                    "Dhuhr minutes",
                    "Asr minutes",
                    "Maghrib minutes",
                    "Isha minutes",
                ],
                "wcfg" => &[
                    "Glasses",
                    "Glass ml",
                    "Start hour",
                    "End hour",
                    "Interval minutes",
                ],
                _ => &[
                    "Focus minutes",
                    "Short break minutes",
                    "Long break minutes",
                    "Sessions",
                ],
            };
            return labels
                .iter()
                .zip(value.split(','))
                .map(|(label, n)| format!("{label}: {n}"))
                .collect::<Vec<_>>()
                .join("\n");
        }
        "revealdelay" | "hidedelay" => {
            return ["Short", "Medium", "Long"]
                .get(value.parse::<usize>().unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(value)
                .into();
        }
        "limgroup" => {
            return if value == "0" {
                "Gemini models"
            } else {
                "Claude and GPT models"
            }
            .into();
        }
        "notchsize" if value == "0" => return "Auto".into(),
        "docksize" => return format!("{value}%"),
        "hkappskeys" => return format!("{value} to 9"),
        "lowat" if value == "0" => return "Windows decides".into(),
        "plead" if value == "0" => return "None".into(),
        "psound" | "isound" | "psound1" | "psound2" | "psound3" | "psound4" | "psound5"
            if value == crate::prayer_tab::SILENT =>
        {
            return "Silent".into();
        }
        "isound" if value.is_empty() => return "Prayer sound".into(),
        "psound1" | "psound2" | "psound3" | "psound4" | "psound5" if value.is_empty() => {
            return "Same as all prayers".into();
        }
        "ramadan" => {
            return ["Only in Ramadan", "Always", "Never"]
                .get(value.parse::<usize>().unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(value)
                .into();
        }
        "imsak" | "suhoor" | "jumuah" if value != "0" => return format!("{value} min"),
        "jumuah" => return "Off".into(),
        "sfast" => {
            return ["Off", "Mondays and Thursdays", "White days", "Both"]
                .get(value.parse::<usize>().unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(value)
                .into();
        }
        "adhkarat" => return format!("{value} min after Fajr and Asr"),
        "dhikrrand" => {
            return match value {
                "0" => "Off".into(),
                n => format!("{n} a day"),
            };
        }
        "notchopen" => return if value == "click" { "Click" } else { "Hover" }.into(),
        "hanafi" => return if value == "1" { "Hanafi" } else { "Standard" }.into(),
        "dockgroupstyle" => return if value == "card" { "Card" } else { "Strip" }.into(),
        "dockgroupopen" => return if value == "click" { "Click" } else { "Hover" }.into(),
        "mascotdock" => return if value == "1" { "Dock" } else { "Notch" }.into(),
        "animspeed" => return if value == "fast" { "Fast" } else { "Normal" }.into(),
        _ => {}
    }
    if SOUND_KEYS.contains(&key) && !matches!(value, "" | crate::prayer_tab::SILENT) {
        return isolate(value);
    }
    if key == "dockorder" {
        let names = ["Weather", "Prayer", "Calendar", "Water", "System", "Timer"];
        return value
            .split(',')
            .filter_map(|part| names.get(part.parse::<usize>().ok()?).copied())
            .collect::<Vec<_>>()
            .join(" · ");
    }
    if key == "pageorder" {
        return value
            .split(',')
            .filter_map(crate::tabs::Tab::from_key)
            .map(crate::tabs::Tab::name)
            .collect::<Vec<_>>()
            .join(" · ");
    }
    if value.is_empty() {
        "None".into()
    } else if matches!(value, "0" | "1")
        && !matches!(
            key,
            "limgroup"
                | "plead"
                | "revealdelay"
                | "hidedelay"
                | "shelfcap"
                | "lowat"
                | "dockwidgets"
                | "dockwidgetlimit"
                | "notchsize"
                | "city"
                | "psound"
        )
    {
        if value == "0" {
            "Off".into()
        } else {
            "On".into()
        }
    } else {
        value.into()
    }
}
pub fn setting_name(key: &str) -> String {
    KEYS.iter()
        .find(|(known, _)| *known == key)
        .map_or(key, |(_, name)| name)
        .to_owned()
}

pub struct Undo {
    pub before: Settings,
    pub applied: Settings,
    pub pins_before: PinConfig,
    pub pins_applied: PinConfig,
}
impl Undo {
    pub fn restore(
        &self,
        current: &Settings,
        pins: &PinConfig,
        shelf_count: usize,
    ) -> (Settings, PinConfig, Vec<String>) {
        let (before, applied, now) = (values(&self.before), values(&self.applied), values(current));
        let mut next = current.clone();
        let mut kept = Vec::new();
        for (key, old) in before {
            if applied.get(&key) == Some(&old) {
                continue;
            }
            if now.get(&key) != applied.get(&key)
                || (key == "shelfcap" && self.before.shelf_cap < shelf_count)
            {
                kept.push(setting_name(&key));
            } else {
                set(&mut next, &key, &old);
            }
        }
        let restored = if pins == &self.pins_applied {
            self.pins_before.clone()
        } else {
            kept.push("Pins and hidden apps".into());
            pins.clone()
        };
        // Restoring a scalar must not let clamping overwrite an unrelated later choice.
        if !next.dock && !next.notch {
            if next.dock != current.dock {
                kept.push(setting_name("dock"));
            }
            if next.notch != current.notch {
                kept.push(setting_name("notch"));
            }
            next.dock = current.dock;
            next.notch = current.notch;
        }
        if next.theme != crate::theme::Theme::Light
            && next.dark_theme != next.theme
            && current.dark_theme != self.applied.dark_theme
        {
            next.theme = current.theme;
            kept.push(setting_name("theme"));
        }
        (next.clamped(), restored, kept)
    }
}

/// A local drive file that is not on a network share: where a backup may be read from or saved to.
pub(crate) fn local_file(path: &Path) -> bool {
    let text = path.to_string_lossy();
    local_path(&text) && !crate::shelf_os::is_network(&text)
}
pub fn read(path: &Path) -> Result<Document, Error> {
    use std::io::Read;
    if !local_path(&path.to_string_lossy()) || crate::shelf_os::is_network(&path.to_string_lossy())
    {
        return Err(Error::Invalid);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(crate::store::MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| Error::Io)?;
    parse(&bytes)
}
pub fn write(path: &Path, doc: &Document) -> Result<(), Error> {
    if !local_path(&path.to_string_lossy()) || crate::shelf_os::is_network(&path.to_string_lossy())
    {
        return Err(Error::Io);
    }
    crate::store::write_text(path, &doc.serialize()?).map_err(|_| Error::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_backed_up_or_kept_on_this_pc() {
        let mut lines = String::new();
        let listed = Settings {
            off_monitors: vec!["projector".into()],
            ..Settings::default()
        };
        listed.write_lines(&mut lines);
        let unmarked: Vec<_> = lines
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, _)| k)
            .filter(|k| transfers(k) == LOCAL.contains(k))
            .collect();
        // Each needs exactly one home: KEYS (backed up) or LOCAL (kept on this PC).
        assert!(unmarked.is_empty(), "{unmarked:?}");
    }
    #[test]
    fn the_dock_group_round_trips() {
        let mut settings = Settings::default();
        assert!(
            set(&mut settings, "dockgroup", "1") && set(&mut settings, "dockgroupstyle", "card")
        );
        let saved = values(&settings);
        assert_eq!(
            saved.get("dockgroupstyle").map(String::as_str),
            Some("card")
        );
        let mut restored = Settings::default();
        for (key, value) in &saved {
            set(&mut restored, key, value);
        }
        assert!(restored.dock_group && restored.dock_group_card);
        for (key, name) in KEYS {
            assert!(!name.is_empty() && name != key, "{key} shows itself");
        }
        assert_eq!(setting_name("hidetaskbar"), "Hide Windows taskbar");
        assert_eq!(display("dockgroupstyle", "card"), "Card");
    }

    #[test]
    fn the_import_line_says_what_changes() {
        assert_eq!(change_words(12, true), "Changes 12 settings and your pins.");
        assert_eq!(change_words(12, false), "Changes 12 settings.");
        assert_eq!(change_words(1, false), "Changes 1 setting.");
        assert_eq!(change_words(0, true), "Changes your pins only.");
        assert_eq!(change_words(0, false), "Nothing to change.");
    }
    fn document(body: &str) -> Document {
        parse(format!("roqa-backup=1\n{body}end\n").as_bytes()).unwrap()
    }
    fn pins(keys: &[&str]) -> PinConfig {
        PinConfig {
            pins: keys.iter().map(|s| (*s).into()).collect(),
            folders: vec![],
            hidden: vec![],
            routines: vec![],
        }
    }
    fn facts() -> Facts {
        Facts {
            sound_ok: true,
            missing: vec![],
        }
    }
    #[test]
    fn empty_pins_replace_while_absent_pins_retain() {
        let current = Settings::default();
        let original = pins(&[r"exe:c:\app.exe"]);
        for (body, expected) in [
            ("[pins]\n", pins(&[])),
            ("[settings]\neyes=0\n", original.clone()),
        ] {
            let preview = Preview {
                path: "backup".into(),
                doc: document(body),
                facts: facts(),
                settings: current.clone(),
                pins: original.clone(),
                epoch: 2,
                shelf_count: 0,
            };
            assert_eq!(preview.proposed().1, expected);
            assert!(preview.changed());
        }
    }
    #[test]
    fn absent_settings_and_local_grants_keep_current_values() {
        let current = Settings {
            city: "Cairo".into(),
            autostart: true,
            limits_codex: true,
            limits_agy: true,
            off_monitors: vec!["other".into()],
            ..Default::default()
        };
        let (next, _) = document("[settings]\neyes=0\n").candidate(&current, 0, &facts());
        assert_eq!(
            next,
            Settings {
                eyes: false,
                ..current
            }
        );
    }
    #[test]
    fn export_is_allowlisted_and_explicit_even_for_empty_preferences() {
        let settings = Settings {
            off_monitors: vec!["display".into()],
            autostart: true,
            limits_codex: true,
            limits_agy: true,
            ..Default::default()
        };
        let text = Document::export(&settings, &Pins::default())
            .0
            .serialize()
            .unwrap();
        for forbidden in [
            "autostart=",
            "off=",
            "limcodex=",
            "limagy=",
            "guideseen=",
            "shelf=",
            "remind=",
            "timertotal=",
            "wxdata=",
            "wdrank=",
            "lasttab=",
            "clip=",
        ] {
            assert!(
                !text.lines().any(|line| line.starts_with(forbidden)),
                "{forbidden}"
            );
        }
        let doc = parse(text.as_bytes()).unwrap();
        assert_eq!(doc.pins.unwrap(), pins(&[]));
        assert_eq!(doc.settings["city"], "");
        assert_eq!(doc.settings["psound"], "");
        assert_eq!(doc.settings.len(), KEYS.len());
    }
    #[test]
    fn a_backup_leaves_out_what_an_import_refuses_and_says_what() {
        let share = r"\\server\tools\notes.exe";
        let mut all = Pins::default();
        for key in [
            r"exe:c:\apps\one.exe",
            r"exe:\\server\tools\notes.exe",
            "app:Vendor.My App",
            "app:Vendor.Two",
        ] {
            all.add(crate::pins::decode(key).unwrap()).unwrap();
        }
        all.hide(crate::pins::decode(r"exe:\\server\b.exe").unwrap());
        let mut config = PinConfig::from_pins(&all);
        config.folders = vec![format!(
            "Work\texe:{share}\tapp:Vendor.Two\texe:c:\\apps\\one.exe"
        )];
        let settings = Settings {
            prayer_sound: r"\\server\adhan.mp3".into(),
            ..Settings::default()
        };
        let (doc, left) = Document::export(&settings, &config.to_pins());
        let back = parse(doc.serialize().unwrap().as_bytes()).unwrap();
        let pins = back.pins.unwrap();
        assert_eq!(pins.pins, [r"exe:c:\apps\one.exe", "app:Vendor.Two"]);
        assert_eq!(
            pins.folders,
            ["Work\tapp:Vendor.Two\texe:c:\\apps\\one.exe"]
        );
        assert!(pins.hidden.is_empty() && !back.settings.contains_key("psound"));
        assert_eq!(left.len(), 4);
        assert_eq!(left_out(&left).unwrap(), "Left out notes and 3 more.");
        assert_eq!(
            left_out(&["psound".into()]).unwrap(),
            "Left out Prayer sound."
        );
        assert_eq!(left_out(&[]), None);
    }
    #[test]
    fn ramadan_settings_round_trip_through_export_and_restore() {
        let set = Settings {
            ramadan: 1,
            imsak: 15,
            suhoor: 0,
            fast_tick: false,
            iftar_sound: crate::prayer_tab::SILENT.into(),
            ..Default::default()
        };
        let text = Document::export(&set, &Pins::default())
            .0
            .serialize()
            .unwrap();
        for line in [
            "ramadan=1",
            "imsak=15",
            "suhoor=0",
            "fasttick=0",
            "isound=-",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        let doc = parse(text.as_bytes()).unwrap();
        let facts = Facts {
            sound_ok: true,
            missing: vec![],
        };
        let (back, _) = doc.candidate(&Settings::default(), 0, &facts);
        assert_eq!(
            (back.ramadan, back.imsak, back.suhoor, back.fast_tick),
            (1, 15, 0, false)
        );
        assert_eq!(back.iftar_sound, crate::prayer_tab::SILENT);
        // An empty Iftar sound (the prayer sound) restores as empty over a set one.
        let had = Settings {
            iftar_sound: "-".into(),
            ..Default::default()
        };
        let doc = parse(
            Document::export(&Settings::default(), &Pins::default())
                .0
                .serialize()
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(doc.candidate(&had, 0, &facts).0.iftar_sound, "");
        // An unsafe Iftar sound path is refused like the prayer sound.
        assert!(parse(b"roqa-backup=1\n[settings]\nisound=C:\\sound.cmd\nend\n").is_err());
    }
    #[test]
    fn the_calendar_week_numbers_switch_travels() {
        assert!(transfers("weeknum"));
        assert!(transfers("caldate") && transfers("hijriadj"));
    }
    #[test]
    fn the_friday_and_sunnah_settings_round_trip_through_export_and_restore() {
        let set = Settings {
            jumuah: 0,
            kahf: false,
            tahajjud: true,
            duha: true,
            sunnah_fast: 3,
            eid: false,
            ..Default::default()
        };
        let text = Document::export(&set, &Pins::default())
            .0
            .serialize()
            .unwrap();
        for line in [
            "jumuah=0",
            "kahf=0",
            "tahajjud=1",
            "duha=1",
            "sfast=3",
            "eid=0",
        ] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        for key in ["jumuah", "kahf", "tahajjud", "duha", "sfast", "eid"] {
            assert!(transfers(key), "{key}");
        }
        let doc = parse(text.as_bytes()).unwrap();
        let facts = Facts {
            sound_ok: true,
            missing: vec![],
        };
        let (back, _) = doc.candidate(&Settings::default(), 0, &facts);
        assert_eq!(
            (
                back.jumuah,
                back.kahf,
                back.tahajjud,
                back.duha,
                back.sunnah_fast,
                back.eid
            ),
            (0, false, true, true, 3, false)
        );
        assert_eq!(display("jumuah", "45"), "45 min");
        assert_eq!(display("sfast", "1"), "Mondays and Thursdays");
    }
    #[test]
    fn the_muslim_practice_keys_are_in_the_backup_and_round_trip() {
        let set = Settings {
            dhikr_nudge: true,
            prayer_track: true,
            prayer_sounds: [
                String::new(),
                crate::prayer_tab::SILENT.into(),
                String::new(),
                String::new(),
                String::new(),
            ],
            ..Default::default()
        };
        let text = Document::export(&set, &Pins::default())
            .0
            .serialize()
            .unwrap();
        for line in ["dhikrnudge=1", "ptrack=1", "psound1=", "psound2=-"] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        for key in ["dhikrnudge", "ptrack", "psound1", "psound5", "tabdhikr"] {
            assert!(transfers(key), "{key}");
        }
        let doc = parse(text.as_bytes()).unwrap();
        let facts = Facts {
            sound_ok: true,
            missing: vec![],
        };
        let (back, _) = doc.candidate(&Settings::default(), 0, &facts);
        assert!(back.dhikr_nudge && back.prayer_track);
        assert_eq!(back.prayer_sounds[1], crate::prayer_tab::SILENT);
        assert_eq!(display("psound3", ""), "Same as all prayers");
        assert_eq!(display("psound2", "-"), "Silent");
    }
    #[test]
    fn the_adhkar_settings_travel_with_their_labels() {
        let set = Settings {
            adhkar_morning: true,
            adhkar_evening: false,
            dhikr_random: 6,
            ..Default::default()
        };
        let text = Document::export(&set, &Pins::default())
            .0
            .serialize()
            .unwrap();
        for line in ["adhkarm=1", "adhkare=0", "dhikrrand=6"] {
            assert!(text.lines().any(|l| l == line), "{line}");
        }
        let doc = parse(text.as_bytes()).unwrap();
        let facts = Facts {
            sound_ok: true,
            missing: vec![],
        };
        let (back, _) = doc.candidate(&Settings::default(), 0, &facts);
        assert_eq!(
            (back.adhkar_morning, back.adhkar_evening, back.dhikr_random),
            (true, false, 6)
        );
        assert_eq!(
            (display("dhikrrand", "0"), display("dhikrrand", "4")),
            ("Off".to_string(), "4 a day".to_string())
        );
    }
    #[test]
    fn an_older_backup_with_a_volume_button_still_reads_and_shows_the_status_button() {
        let read =
            |lines: &str| parse(format!("roqa-backup=1\n[settings]\n{lines}end\n").as_bytes());
        let shown = read("edgevol=1\nedgebri=0\ndbquick=0\n").unwrap();
        assert_eq!(
            shown.settings,
            Values::from([("dbquick".into(), "1".into())])
        );
        let hidden = read("edgevol=0\nedgebri=0\ndbquick=0\n").unwrap();
        assert_eq!(
            hidden.settings,
            Values::from([("dbquick".into(), "0".into())])
        );
        assert!(matches!(read("edgevol=yes\n"), Err(Error::Invalid)));
    }
    #[test]
    fn strict_envelope_and_values_reject_junk_without_repair() {
        for body in [
            "",
            "[settings]\n",
            "[settings]\neyes=0\neyes=1\n",
            "[settings]\nautostart=1\n",
            "[settings]\noff=display\n",
            "[settings]\nnewkey=1\n",
            "[settings]\nshelfcap=0\n",
            "[settings]\nnotchsize=42\n",
            "[settings]\npageorder=shelf,shelf,media\n",
            "[settings]\ncity=  Cairo \n",
            "[settings]\neyes=true\n",
            "[settings]\npsound=relative.wav\n",
            "[settings]\npsound=C:\\sound.cmd\n",
            "[pins]\n[settings]\neyes=0\n",
            "[pins]\n[pins]\n",
        ] {
            assert!(
                matches!(
                    parse(format!("roqa-backup=1\n{body}end\n").as_bytes()),
                    Err(Error::Invalid)
                ),
                "{body}"
            );
        }
        for bytes in [
            b"roqa-backup=1\n[pins]\n".as_slice(),
            b"roqa-backup=1\n[pins]\nend\njunk\n",
            b"roqa-backup=1\n[settings]\ncity=\xff\nend\n",
        ] {
            assert!(matches!(parse(bytes), Err(Error::Invalid)));
        }
        assert!(matches!(
            parse(b"roqa-backup=2\n[pins]\nend\n"),
            Err(Error::Newer)
        ));
        assert!(matches!(
            parse(&vec![b'x'; crate::store::MAX_BYTES as usize + 1]),
            Err(Error::TooLarge)
        ));
    }
    #[test]
    fn pins_are_validated_as_a_whole_including_folders_and_hidden_apps() {
        let good = "[pins]\npin=exe:c:\\one.exe\npin=app:vendor.app!App\nfolder=Work\texe:c:\\one.exe\tapp:vendor.app!App\nhide=exe:c:\\hidden.exe\n";
        let doc = document(good);
        assert!(doc.pins.unwrap().validate());
        for bad in [
            "pin=exe:relative.exe",
            "pin=exe:C:\\UPPER.exe",
            "pin=exe:c:\\nul.exe",
            "pin=exe:c:\\app.exe:stream",
            "pin=exe:c:\\..\\app.exe",
            "pin=exe:\\\\server\\app.exe",
            "pin=exe:c:\\app.cmd",
            "pin=exe:c:\\app.exe --command",
            "pin=app:shell:command",
            "pin=exe:c:\\same.exe\npin=exe:c:\\same.exe",
            "folder=Empty",
            "pin=routine:1",
            "routine=1\tNight",
            "hide=routine:1\npin=routine:1\nroutine=1\tNight",
            "pin=routine:1\nroutine=1\tNight\tvolume:101",
            "pin=routine:1\nroutine=1\tNight\texe:\\\\server\\app.exe",
            "pin=routine:1\nroutine=1\tNight\texe:c:\\app.cmd",
            "folder=Work\texe:c:\\absent.exe\tapp:also.absent",
            "hide=exe:c:\\same.exe\nhide=exe:c:\\same.exe",
        ] {
            assert!(
                matches!(
                    parse(format!("roqa-backup=1\n[pins]\n{bad}\nend\n").as_bytes()),
                    Err(Error::Invalid)
                ),
                "{bad}"
            );
        }
    }
    #[test]
    fn a_routine_survives_backup_and_restore_and_its_review_names_every_step() {
        let mut all = Pins::default();
        let routine = all.add_routine().unwrap();
        all.edit_routine(&routine, |routine| *routine = crate::routine::sample(1));
        let (doc, left) = Document::export(&Settings::default(), &all);
        assert!(left.is_empty());
        let doc = parse(doc.serialize().unwrap().as_bytes()).unwrap();
        assert_eq!(doc.pins.as_ref().unwrap().to_pins(), all);
        let preview = Preview {
            path: r"C:\Backups\a.roqa-backup".into(),
            facts: Facts::check(&doc),
            doc,
            settings: Settings::default(),
            pins: pins(&[]),
            epoch: 0,
            shelf_count: 0,
        };
        let text = preview.details();
        for value in [
            "Routine: Work calls",
            "app:Vendor.Chat!App",
            r"Missing here: \u{202a}exe:c:\apps\notes.exe"
                .replace(r"\u{202a}", "\u{202a}")
                .as_str(),
            "Sound output: Jabra: 65 | USB",
            "Volume: 40%",
            "Brightness: 0%",
            "Keep awake: Off",
            "Start a timer: 25 min",
            "ROQA theme: Paper",
        ] {
            assert!(text.contains(value), "{value}");
        }
        assert!(preview.changed());
        // An app on a share stays behind, the rest of the routine goes.
        let share = r"\\server\tools\notes.exe";
        all.edit_routine(&routine, |routine| {
            routine.apps[1] = crate::window_model::Identity::Executable(share.into());
        });
        let (doc, left) = Document::export(&Settings::default(), &all);
        assert_eq!(left, [format!("exe:{share}")]);
        let back = doc.pins.unwrap().to_pins();
        assert_eq!(back.routine(&routine).unwrap().apps.len(), 1);
        assert_eq!(back.routine(&routine).unwrap().volume, Some(40));
    }
    #[test]
    fn missing_sound_and_unsafe_shelf_size_are_excluded_before_review() {
        let current = Settings {
            prayer_sound: "-".into(),
            ..Default::default()
        };
        let doc = document("[settings]\npsound=C:\\absent.wav\nshelfcap=1\neyes=0\n");
        let (next, notes) = doc.candidate(
            &current,
            2,
            &Facts {
                sound_ok: false,
                missing: vec![],
            },
        );
        assert_eq!(next.prayer_sound, current.prayer_sound);
        assert_eq!(next.shelf_cap, current.shelf_cap);
        assert!(!next.eyes);
        assert_eq!(notes.len(), 2);
    }
    #[test]
    fn preview_lists_removed_pins_hidden_apps_folder_members_and_full_paths() {
        let old = pins(&[r"exe:c:\removed.exe"]);
        let doc = document(
            "[pins]\npin=exe:c:\\one.exe\npin=exe:c:\\two.exe\nfolder=Work\texe:c:\\one.exe\texe:c:\\two.exe\nhide=exe:c:\\hidden.exe\n",
        );
        let preview = Preview {
            path: r"C:\Backups\a very long filename.roqa-backup".into(),
            doc,
            facts: facts(),
            settings: Settings::default(),
            pins: old,
            epoch: 0,
            shelf_count: 0,
        };
        let text = preview.details();
        for value in [
            r"C:\Backups\a very long filename.roqa-backup",
            r"exe:c:\removed.exe",
            r"exe:c:\one.exe",
            r"exe:c:\two.exe",
            r"exe:c:\hidden.exe",
            "Work",
            "None",
        ] {
            assert!(text.contains(value), "{value}");
        }
    }
    #[test]
    fn selective_undo_keeps_later_scalars_and_the_entire_later_pin_group() {
        let before = Settings::default();
        let applied = Settings {
            eyes: false,
            city: "Cairo".into(),
            ..before.clone()
        };
        let undo = Undo {
            before,
            applied: applied.clone(),
            pins_before: pins(&[r"exe:c:\old.exe"]),
            pins_applied: pins(&[]),
        };
        let current = Settings {
            city: "Alexandria".into(),
            ..applied
        };
        let later = pins(&[r"exe:c:\later.exe"]);
        let (restored, group, kept) = undo.restore(&current, &later, 0);
        assert!(restored.eyes);
        assert_eq!(restored.city, "Alexandria");
        assert_eq!(group, later);
        assert_eq!(kept.len(), 2);
        let (_, group, _) = undo.restore(&current, &pins(&[]), 0);
        assert_eq!(group, undo.pins_before);
    }
    #[test]
    fn undo_cannot_evict_later_shelf_entries_or_coerce_later_surface_choices() {
        let before = Settings {
            dock: false,
            shelf_cap: 1,
            ..Default::default()
        };
        let applied = Settings {
            dock: true,
            shelf_cap: 6,
            ..before.clone()
        };
        let undo = Undo {
            before,
            applied: applied.clone(),
            pins_before: pins(&[]),
            pins_applied: pins(&[]),
        };
        let current = Settings {
            notch: false,
            ..applied
        };
        let (next, _, kept) = undo.restore(&current, &pins(&[]), 3);
        assert!(next.dock && !next.notch);
        assert_eq!(next.shelf_cap, 6);
        assert!(
            kept.contains(&"Shelf size".to_owned()) && kept.contains(&"Show the dock".to_owned())
        );
    }
    #[test]
    fn coupled_theme_undo_preserves_later_dark_theme() {
        use crate::theme::Theme;
        let before = Settings::default();
        let applied = Settings {
            theme: Theme::Light,
            dark_theme: Theme::Midnight,
            ..before.clone()
        };
        let undo = Undo {
            before,
            applied: applied.clone(),
            pins_before: pins(&[]),
            pins_applied: pins(&[]),
        };
        let current = Settings {
            dark_theme: Theme::Liquid,
            ..applied
        };
        let (next, _, _) = undo.restore(&current, &pins(&[]), 0);
        assert_eq!(next.dark_theme, current.dark_theme);
        assert_eq!(next.theme, Theme::Light);
    }
    #[test]
    fn identical_candidate_is_not_a_fake_import() {
        let s = Settings::default();
        let p = Pins::default();
        let preview = Preview {
            path: "backup".into(),
            doc: Document::export(&s, &p).0,
            facts: facts(),
            settings: s,
            pins: PinConfig::from_pins(&p),
            epoch: 0,
            shelf_count: 0,
        };
        assert!(!preview.changed());
        assert!(
            preview
                .details()
                .contains("This backup matches your settings.")
        );
    }
    #[test]
    fn scalar_guards_are_applied_to_the_current_candidate_not_parser_defaults() {
        // A partial backup is valid regardless of the defaults' unrelated coupled values.
        let doc = document("[settings]\ndarktheme=midnight\ndock=0\nnotch=0\n");
        let (next, _) = doc.candidate(&Settings::default(), 0, &facts());
        assert!(next.notch);
    }
    #[test]
    fn review_values_name_each_choice_in_masks_and_configs_and_keep_false_and_empty_explicit() {
        assert_eq!(display("dockwidgets", "17"), "Weather · System");
        assert_eq!(display("dockwidgets", "0"), "None");
        assert_eq!(display("dockorder", "3,0"), "Water · Weather");
        assert_eq!(display("eyes", "0"), "Off");
        assert_eq!(display("mascotdock", "1"), "Dock");
        assert_eq!(display("city", ""), "None");
        assert_eq!(display("city", "1"), "1");
        assert!(display("pshift", "1,2,3,4,5").contains("Isha minutes: 5"));
        assert!(display("wcfg", "6,300,8,20,45").contains("Interval minutes: 45"));
        assert!(display("pcfg", "25,5,15,4").contains("Long break minutes: 15"));
    }
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "isolated temporary backup fixture, never the owner's store"
    )]
    fn reading_invalid_sources_never_quarantines_and_failed_writes_preserve_the_destination() {
        let directory = std::env::temp_dir().join(format!("roqa-backup-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("invalid.roqa-backup");
        std::fs::write(&path, "invalid source").unwrap();
        assert!(matches!(read(&path), Err(Error::Invalid)));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "invalid source");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        let blocked = directory.join("blocked.roqa-backup");
        std::fs::create_dir_all(&blocked).unwrap();
        assert!(
            write(
                &blocked,
                &Document::export(&Settings::default(), &Pins::default()).0
            )
            .is_err()
        );
        assert!(blocked.is_dir());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
