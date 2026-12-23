//! A routine: a name and the steps one dock icon runs. Every step is optional. It is stored as one line, its parts
//! parted by tabs; a part this ROQA does not know, or cannot read, is dropped and the rest stays.
use crate::{pins, theme::Theme, window_model::Identity};

/// The countdowns a routine can start, in minutes.
pub const MINUTES: [u8; 9] = [5, 10, 15, 20, 25, 30, 45, 60, 90];
/// The most apps one routine opens.
pub const MAX_APPS: usize = 32;
const DEFAULT_NAME: &str = "Routine";

/// A sound output by its endpoint ID; the name is only for showing it, also while it is not connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub id: String,
    pub name: String,
}
impl Output {
    /// `None` for an ID the stored line cannot hold; the name is cut to what it can.
    pub fn new(id: &str, name: &str) -> Option<Self> {
        let valid = !id.is_empty() && !id.contains(|c: char| c == '|' || c.is_control());
        valid.then(|| Self {
            id: id.into(),
            name: name.chars().filter(|c| !c.is_control()).take(80).collect(),
        })
    }
}

/// The kinds of step, in the order they are listed and run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Apps,
    Output,
    Volume,
    Brightness,
    Awake,
    Timer,
    Theme,
}
impl Step {
    pub const ALL: [Self; 7] = [
        Self::Apps,
        Self::Output,
        Self::Volume,
        Self::Brightness,
        Self::Awake,
        Self::Timer,
        Self::Theme,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Apps => "Open apps",
            Self::Output => "Sound output",
            Self::Volume => "Volume",
            Self::Brightness => "Brightness",
            Self::Awake => "Keep awake",
            Self::Timer => "Start a timer",
            Self::Theme => "ROQA theme",
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Routine {
    pub id: u32,
    pub name: String,
    pub apps: Vec<Identity>,
    pub output: Option<Output>,
    /// Percent, 0 to 100, as is `brightness`.
    pub volume: Option<u8>,
    pub brightness: Option<u8>,
    pub awake: Option<bool>,
    /// Minutes, one of `MINUTES`.
    pub timer: Option<u8>,
    pub theme: Option<Theme>,
}
impl Routine {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            name: DEFAULT_NAME.into(),
            ..Self::default()
        }
    }
    pub fn rename(&mut self, name: &str) {
        self.name = pins::clean_name(name, DEFAULT_NAME);
    }
    /// What the dock icon shows: the name's first letter or digit.
    pub fn letter(&self) -> char {
        let letter = self.name.chars().find(|c| c.is_alphanumeric());
        letter
            .and_then(|c| c.to_uppercase().next())
            .unwrap_or('\u{2022}')
    }
    pub fn is_empty(&self) -> bool {
        Step::ALL.into_iter().all(|step| self.value(step).is_none())
    }
    /// What a step is set to, in a few words; `None` for one the routine leaves out.
    pub fn value(&self, step: Step) -> Option<String> {
        let percent = |level: Option<u8>| level.map(|level| format!("{level}%"));
        match step {
            Step::Apps => match self.apps.len() {
                0 => None,
                1 => Some("1 app".into()),
                count => Some(format!("{count} apps")),
            },
            Step::Output => {
                let output = self.output.as_ref()?;
                Some(crate::audio::short_name(&output.name, true))
            }
            Step::Volume => percent(self.volume),
            Step::Brightness => percent(self.brightness),
            Step::Awake => self.awake.map(|on| if on { "On" } else { "Off" }.into()),
            Step::Timer => self.timer.map(|minutes| format!("{minutes} min")),
            Step::Theme => self.theme.map(|theme| theme.label().into()),
        }
    }

    pub fn to_line(&self) -> String {
        let mut parts = vec![self.id.to_string(), self.name.clone()];
        parts.extend(self.apps.iter().filter_map(pins::encode));
        if let Some(Output { id, name }) = &self.output {
            parts.push(format!("output:{id}|{name}"));
        }
        for (key, level) in [
            ("volume", self.volume),
            ("brightness", self.brightness),
            ("awake", self.awake.map(u8::from)),
            ("timer", self.timer),
        ] {
            parts.extend(level.map(|level| format!("{key}:{level}")));
        }
        parts.extend(self.theme.map(|theme| format!("theme:{}", theme.key())));
        parts.join("\t")
    }
    pub fn from_line(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let mut routine = Self::new(parts.next()?.parse().ok()?);
        routine.rename(parts.next()?);
        for part in parts {
            let Some((key, value)) = part.split_once(':') else {
                continue;
            };
            let number = value.parse::<u8>().ok();
            let percent = number.filter(|percent| *percent <= 100);
            match key {
                "app" | "exe" => {
                    if let Some(app) = pins::decode(part)
                        && !routine.apps.contains(&app)
                        && routine.apps.len() < MAX_APPS
                    {
                        routine.apps.push(app);
                    }
                }
                "output" => {
                    routine.output = value
                        .split_once('|')
                        .and_then(|(id, name)| Output::new(id, name));
                }
                "volume" => routine.volume = percent,
                "brightness" => routine.brightness = percent,
                "awake" => routine.awake = number.filter(|on| *on <= 1).map(|on| on == 1),
                "timer" => routine.timer = number.filter(|minutes| MINUTES.contains(minutes)),
                "theme" => routine.theme = Theme::from_key(value),
                _ => {}
            }
        }
        Some(routine)
    }
    /// The routine for a backup's review: its name, each app's key, then the other steps, parted by tabs.
    pub fn review(&self) -> String {
        let mut parts = vec![self.name.clone()];
        parts.extend(self.apps.iter().filter_map(pins::encode));
        parts.extend(Step::ALL.into_iter().skip(1).filter_map(|step| {
            self.value(step)
                .map(|value| format!("{}: {value}", step.label()))
        }));
        parts.join("\t")
    }
}

#[cfg(test)]
pub fn sample(id: u32) -> Routine {
    Routine {
        id,
        name: "Work calls".into(),
        apps: vec![
            Identity::Application("Vendor.Chat!App".into()),
            Identity::Executable(r"c:\apps\notes.exe".into()),
        ],
        output: Output::new("{0.0.0.00000000}.{a-b}", "Headset (Jabra: 65 | USB)"),
        volume: Some(40),
        brightness: Some(0),
        awake: Some(false),
        timer: Some(25),
        theme: Some(Theme::Light),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_survives_its_line_together_and_alone() {
        let full = sample(7);
        assert_eq!(Routine::from_line(&full.to_line()), Some(full.clone()));
        let bare = Routine::new(1);
        assert!(bare.is_empty() && !full.is_empty());
        let alone = [
            Routine {
                apps: full.apps.clone(),
                ..bare.clone()
            },
            Routine {
                output: full.output,
                ..bare.clone()
            },
            Routine {
                volume: Some(0),
                ..bare.clone()
            },
            Routine {
                brightness: Some(100),
                ..bare.clone()
            },
            Routine {
                awake: Some(true),
                ..bare.clone()
            },
            Routine {
                timer: Some(90),
                ..bare.clone()
            },
            Routine {
                theme: Some(Theme::Liquid),
                ..bare
            },
        ];
        for (routine, step) in alone.into_iter().zip(Step::ALL) {
            assert_eq!(
                Routine::from_line(&routine.to_line()),
                Some(routine.clone())
            );
            let set = Step::ALL.map(|step| routine.value(step).is_some());
            assert_eq!(set, Step::ALL.map(|other| other == step), "{step:?}");
        }
    }

    #[test]
    fn a_damaged_or_newer_part_is_dropped_and_the_rest_stays() {
        let line = "3\tNight\tapp:\toutput:none\toutput:|x\tvolume:101\tbrightness:x\tawake:2\ttimer:7\ttheme:plaid\tmusic:x\tjunk\tapp:One\tapp:One";
        let routine = Routine::from_line(line).unwrap();
        assert_eq!(routine.to_line(), "3\tNight\tapp:One");
        for bad in ["", "3", "x\tNight", "-1\tNight"] {
            assert_eq!(Routine::from_line(bad), None, "{bad:?}");
        }
        assert_eq!(Output::new("a\tb", "x"), None);
        assert_eq!(Output::new("id", "a\tb").unwrap().name, "ab");
    }

    #[test]
    fn a_name_is_cleaned_and_gives_the_icon_its_letter() {
        let mut routine = Routine::new(1);
        for (name, kept, letter) in [
            ("  night\tmode ", "nightmode", 'N'),
            ("(2) calls", "(2) calls", '2'),
            (
                "\u{0642}\u{0631}\u{0622}\u{0646}",
                "\u{0642}\u{0631}\u{0622}\u{0646}",
                '\u{0642}',
            ),
            ("!!", "!!", '\u{2022}'),
            (" ", "Routine", 'R'),
        ] {
            routine.rename(name);
            assert_eq!((routine.name.as_str(), routine.letter()), (kept, letter));
        }
    }
}
