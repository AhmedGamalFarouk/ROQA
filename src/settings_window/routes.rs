//! What Settings shows: twelve destinations (the rail), each with one or more short local pages, each page with
//! its groups and rows. Every setting appears once; the monitors are added at runtime after `NOTCH`.

use super::shortcuts::KEEPS;
use super::*;

/// The Prayer page's Ramadan card: mode, Imsak lead, Suhoor reminder, Iftar sound, fasting tick.
pub(super) const RAMADAN: usize = 260;
pub(super) const IMSAK: usize = 261;
pub(super) const SUHOOR: usize = 262;
pub(super) const ISOUND: usize = 263;
pub(super) const FASTTICK: usize = 264;
/// Their lists, one label per `Settings::ramadan` value, `prayer_tab::IMSAKS` and `SUHOORS` entry.
pub(super) const RAMADAN_ROWS: [&str; 3] = ["Only in Ramadan", "Always", "Never"];
pub(super) const IMSAK_ROWS: [&str; 4] = [
    "5 minutes before Fajr",
    "10 minutes before Fajr",
    "15 minutes before Fajr",
    "20 minutes before Fajr",
];
pub(super) const SUHOOR_ROWS: [&str; 5] = [
    "Off",
    "15 minutes before",
    "30 minutes before",
    "45 minutes before",
    "60 minutes before",
];

/// Rows that lead to another page, drawn as links, and the setting each leads to. The last two stand on a switch that
/// waits on that setting (`beside_switch`).
pub(super) const GO: usize = 0x270;
pub(super) const LEADS_TO: [usize; 6] = [CITY, LYRICS, TAB + 5, UPDCHK, RSOUNDS, TAB];
pub(super) const GO_SOUND: usize = GO + 4;
pub(super) const GO_PAUSE: usize = GO + 5;
pub(super) fn is_link(id: usize) -> bool {
    (GO..GO + LEADS_TO.len()).contains(&id)
}
/// The link a greyed switch shows in its place, and its words.
pub(super) fn beside_switch(id: usize) -> Option<(usize, &'static str)> {
    match id {
        SOUND => Some((GO_SOUND, "General")),
        PPAUSE => Some((GO_PAUSE, "Notch")),
        _ => None,
    }
}

/// The rows of "What ROQA can do": a gesture, and at the row's end what it does.
pub(super) const TIP: usize = 0x280;

/// How a row's control looks: the title is the checkbox text, or the label before the control.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Check,
    /// A drop-down list of this many DIPs wide.
    Combo(i32),
    Edit(i32),
    /// A push button with these words; the row's title and caption stand on its left (no title: the button alone).
    Btn(&'static str),
    /// Text only; a caption stands at the row's end.
    Note,
}
pub(super) struct Row {
    pub id: usize,
    pub kind: Kind,
    pub title: &'static str,
    pub caption: &'static str,
}
pub(super) struct Card {
    pub label: &'static str,
    pub rows: &'static [Row],
}
/// One short page: the groups of a destination, or one local tab of it.
pub(super) struct Page {
    pub route: u8,
    /// The local tab's name; empty when the destination has one page only.
    pub name: &'static str,
    pub cards: &'static [Card],
}
/// A destination in the rail.
pub(super) struct Route {
    pub name: &'static str,
    pub caption: &'static str,
    pub glyph: Glyph,
}
const fn r(id: usize, kind: Kind, title: &'static str, caption: &'static str) -> Row {
    Row {
        id,
        kind,
        title,
        caption,
    }
}
const C: Kind = Kind::Check;
/// About's version line. The tests leave the commit out, so their pictures stay the same from one to the next.
const VERSION: &str = if cfg!(test) {
    concat!("ROQA ", env!("CARGO_PKG_VERSION"))
} else {
    concat!(
        "ROQA ",
        env!("CARGO_PKG_VERSION"),
        " (",
        env!("ROQA_COMMIT"),
        ")"
    )
};

/// The rail, in its fixed order. The first is where Settings opens.
pub(super) const ROUTES: [Route; 12] = [
    Route {
        name: "General",
        caption: "Where ROQA shows up",
        glyph: Glyph::Cog,
    },
    Route {
        name: "Appearance",
        caption: "Make ROQA feel like yours",
        glyph: Glyph::Theme,
    },
    Route {
        name: "Dock",
        caption: "Choose what stays close",
        glyph: Glyph::Dock,
    },
    Route {
        name: "Notch",
        caption: "Choose what your notch shows",
        glyph: Glyph::Notch,
    },
    Route {
        name: "Timers",
        caption: "Timers and focus rounds",
        glyph: Glyph::Timer,
    },
    Route {
        name: "Water",
        caption: "Drink reminders through your day",
        glyph: Glyph::Glass,
    },
    Route {
        name: "Weather",
        caption: "Set your location and units",
        glyph: Glyph::PartlyCloudy,
    },
    Route {
        name: "Prayer",
        caption: "Tune prayer times and reminders",
        glyph: Glyph::Prayer,
    },
    Route {
        name: "AI limits",
        caption: "See your AI usage limits",
        glyph: Glyph::Limits,
    },
    Route {
        name: "Agents",
        caption: "Show when coding agents work",
        glyph: Glyph::Prompt,
    },
    Route {
        name: "Shortcuts",
        caption: "Choose which shortcuts ROQA uses",
        glyph: Glyph::Keys,
    },
    Route {
        name: "About",
        caption: "Version, backups and defaults",
        glyph: Glyph::Info,
    },
];

/// The words under row `id` when nothing more pressing replaces them.
pub(super) fn caption(id: usize) -> &'static str {
    PAGES
        .iter()
        .flat_map(|page| page.cards)
        .flat_map(|card| card.rows)
        .find(|row| row.id == id)
        .map_or("", |row| row.caption)
}

/// The pages in rail order, then local-tab order (a page's index is what `Item::page` holds).
pub(super) const PAGES: &[Page] = &[
    Page {
        route: 0,
        name: "Basics",
        cards: &[
            Card {
                label: "Show ROQA",
                rows: &[
                    r(DOCK, C, "Show the dock", ""),
                    r(
                        HIDE_TASKBAR,
                        C,
                        "Hide Windows taskbar",
                        "On every display while ROQA shows.",
                    ),
                    r(NOTCH, C, "Show the notch", ""),
                ],
            },
            Card {
                label: "Displays",
                rows: &[],
            },
            Card {
                label: "Startup and sound",
                rows: &[
                    r(AUTOSTART, C, "Start with Windows", ""),
                    r(RSOUNDS, C, "Reminder sounds", "Timer and prayer sounds."),
                ],
            },
            Card {
                label: "Around other apps",
                rows: &[
                    r(
                        FSHIDE,
                        Kind::Combo(120),
                        "In full screen",
                        "Over a full-screen app.",
                    ),
                    r(
                        CLICK_THRU,
                        C,
                        "Click through while holding a key",
                        "Hold it to click what's behind ROQA.",
                    ),
                    r(
                        CLICK_KEY,
                        Kind::Combo(120),
                        "Click-through key",
                        "The key you hold.",
                    ),
                ],
            },
        ],
    },
    Page {
        route: 0,
        name: "Dates and units",
        cards: &[
            Card {
                label: "Calendar",
                rows: &[
                    r(WEEK1, Kind::Combo(160), "Week starts on", ""),
                    r(WEEKNO, C, "Week numbers", ""),
                    r(CALDATE, Kind::Combo(170), "Calendar dates", ""),
                ],
            },
            Card {
                label: "System and battery",
                rows: &[
                    r(NETU, Kind::Combo(160), "Network speed", ""),
                    r(DISKD, Kind::Combo(160), "Disk to show", ""),
                    r(LOWAT, Kind::Combo(160), "Low battery at", ""),
                    r(PILLLOW, C, "Low battery bolt when closed", ""),
                ],
            },
        ],
    },
    Page {
        route: 0,
        name: "Privacy",
        cards: &[
            Card {
                label: "On your screen",
                rows: &[r(
                    HIDE_CAPTURE,
                    C,
                    "Hide from screen sharing",
                    "Recordings and shared screens skip ROQA.",
                )],
            },
            Card {
                label: "What leaves this PC",
                rows: &[
                    r(
                        GO,
                        Kind::Btn("Weather"),
                        "Weather",
                        "Your location goes to Open-Meteo.",
                    ),
                    r(
                        GO + 1,
                        Kind::Btn("Notch"),
                        "Lyrics",
                        "Song, artist, album and length go to LRCLIB.",
                    ),
                    r(
                        GO + 2,
                        Kind::Btn("AI limits"),
                        "AI limits",
                        "Codex asks OpenAI, Antigravity asks Google.",
                    ),
                    r(
                        GO + 3,
                        Kind::Btn("About"),
                        "Updates",
                        "Asks GitHub for a newer version.",
                    ),
                ],
            },
            Card {
                label: "What never leaves",
                rows: &[r(
                    LABEL,
                    Kind::Note,
                    "Copied text, notifications and prayers stay here.",
                    "",
                )],
            },
        ],
    },
    Page {
        route: 1,
        name: "",
        cards: &[
            Card {
                label: "Theme",
                rows: &[
                    r(
                        THEME,
                        Kind::Combo(170),
                        "Theme",
                        "The Water theme samples your desktop, only on this PC. It stays out of screenshots.",
                    ),
                    r(
                        TEXT_CONTRAST,
                        C,
                        "Improve text contrast",
                        "Keeps small text easy to read.",
                    ),
                    r(
                        MATCH_ACCENT,
                        C,
                        "Match Windows accent colour",
                        "Tints progress and active tabs.",
                    ),
                ],
            },
            Card {
                label: "Motion",
                rows: &[r(ANIM, Kind::Combo(120), "Animation speed", "")],
            },
        ],
    },
    Page {
        route: 2,
        name: "Layout",
        cards: &[
            Card {
                label: "Dock layout",
                rows: &[
                    r(DOCKSTYLE, Kind::Combo(170), "Dock style", ""),
                    r(DOCK_SIZE, Kind::Combo(120), "Dock size", ""),
                    r(DOCK_LEFT, C, "Icons at the start", "For a full-width dock."),
                    r(DOCK_MAG, C, "Magnify icons under the pointer", ""),
                    r(
                        DOCK_RECENT,
                        C,
                        "Show recently closed apps",
                        "Faded, at the end.",
                    ),
                    r(
                        DOCK_BADGES,
                        C,
                        "Show estimated notification badges",
                        "Counts are inferred from window titles.",
                    ),
                ],
            },
            Card {
                label: "Hiding",
                rows: &[
                    r(
                        DOCK_HIDE,
                        C,
                        "Hide behind windows",
                        "The bottom edge brings it back.",
                    ),
                    r(
                        DOCK_RESERVE,
                        C,
                        "Reserve space for the dock",
                        "Maximized windows stop above the dock.",
                    ),
                    r(
                        REVEAL,
                        Kind::Combo(120),
                        "Reveal delay",
                        "How long to rest at the edge.",
                    ),
                    r(
                        HIDE,
                        Kind::Combo(120),
                        "Hide delay",
                        "The notch uses these two as well.",
                    ),
                ],
            },
            Card {
                label: "Windows",
                rows: &[
                    r(DESKTOP, C, "Show only windows on this desktop", ""),
                    r(
                        MIDDLE_CLICK,
                        Kind::Combo(170),
                        "Middle-click on an app",
                        "With several windows open, Close shows their list.",
                    ),
                ],
            },
        ],
    },
    Page {
        route: 2,
        name: "Buttons",
        cards: &[Card {
            label: "Dock buttons",
            rows: &[
                r(DBTN, C, "Start button", ""),
                r(DBTN + 1, C, "Search button", ""),
                r(DBTN + 2, C, "Task View button", ""),
                r(DBTN + 3, C, "Show desktop button", ""),
                r(DBTN + 4, C, "Command center button", ""),
                r(DBTN + 5, C, "Drives and Recycle Bin button", ""),
                r(DBTN + 6, C, "Hidden icons button", ""),
                r(DBTN + 7, C, "Notifications button", ""),
                r(PMOON, C, "Moon on the dock", ""),
            ],
        }],
    },
    Page {
        route: 2,
        name: "Readings",
        cards: &[Card {
            label: "Readings on the dock",
            rows: &[
                r(WIDGET_FIRST, C, "Weather", ""),
                r(WIDGET_FIRST + 1, C, "Prayer", ""),
                r(WIDGET_FIRST + 2, C, "Calendar", ""),
                r(WIDGET_FIRST + 3, C, "Water", ""),
                r(WIDGET_FIRST + 4, C, "System", ""),
                r(WIDGET_FIRST + 5, C, "Timer", ""),
                r(
                    READ_NOTE,
                    Kind::Note,
                    "Drag to move, or use Ctrl+arrows.",
                    "",
                ),
                r(
                    TIMER_NOTE,
                    Kind::Note,
                    "The timer shows only while running.",
                    "",
                ),
                r(
                    WIDGET_LIMIT,
                    Kind::Combo(120),
                    "How many readings to show",
                    "In order, up to this many.",
                ),
                r(DOCK_GROUP, C, "Group readings", "One button opens them."),
                r(GROUP_STYLE, Kind::Combo(120), "Group style", ""),
                r(
                    GROUP_OPEN,
                    Kind::Combo(120),
                    "Group opens on",
                    "Also when they group by themselves.",
                ),
            ],
        }],
    },
    Page {
        route: 2,
        name: "Apps",
        cards: &[
            Card {
                label: "Pinned apps",
                rows: &[
                    r(
                        PIN,
                        Kind::Combo(200),
                        "App to move",
                        "Or drag it on the dock.",
                    ),
                    r(EARLIER, Kind::Btn("Earlier"), "Move it", ""),
                    r(LATER, Kind::Btn("Later"), "", ""),
                ],
            },
            Card {
                label: "Hidden apps",
                rows: &[
                    r(HIDDEN, Kind::Combo(200), "Hidden app", ""),
                    r(SHOW, Kind::Btn("Show in dock"), "Bring it back", ""),
                ],
            },
        ],
    },
    Page {
        route: 3,
        name: "Basics",
        cards: &[
            Card {
                label: "Opening",
                rows: &[
                    r(
                        NSIZE,
                        Kind::Combo(120),
                        "Notch size",
                        "Auto is the designed size.",
                    ),
                    r(
                        NOPEN,
                        Kind::Combo(120),
                        "Open the notch",
                        "By hovering or by a click.",
                    ),
                    r(
                        NWAIT,
                        Kind::Combo(120),
                        "Hover wait",
                        "How long before it opens.",
                    ),
                    r(
                        NGRACE,
                        C,
                        "Stay closed after I dismiss",
                        "Hovering waits 1.8 seconds before opening again.",
                    ),
                    r(
                        NOTCH_HIDE,
                        C,
                        "Hide behind windows",
                        "The top edge brings it back.",
                    ),
                ],
            },
            Card {
                label: "In the notch",
                rows: &[
                    r(
                        EYES,
                        C,
                        "Show Nuqta",
                        "Stroke it, or drag it between the notch and the dock.",
                    ),
                    r(
                        MASCOT_HOME,
                        Kind::Combo(120),
                        "Nuqta lives",
                        "Choosing brings it to this display.",
                    ),
                    r(
                        SYSBAR,
                        C,
                        "System readings",
                        "Reads every 2 seconds while shown.",
                    ),
                    r(
                        PILLPRAY,
                        C,
                        "Next prayer when closed",
                        "Sits beside the clock. Needs a place.",
                    ),
                    r(PRIVACY, C, "Privacy indicator", ""),
                    r(NOTIFS, C, "Show Windows notifications", ""),
                    r(
                        LYRICS,
                        C,
                        "Synced lyrics",
                        "Sends song, artist, album and length.",
                    ),
                    r(CAPS_PILL, C, "Caps Lock on the notch", ""),
                    r(
                        DOWNLOADS,
                        C,
                        "Say when downloads finish",
                        "Watches your Downloads folder.",
                    ),
                ],
            },
            Card {
                label: "Shelf",
                rows: &[
                    r(CLIP, C, "Keep copied text on the Shelf", ""),
                    r(
                        SHELF,
                        Kind::Edit(70),
                        "Shelf size",
                        "Entries kept, 1 to 12.",
                    ),
                ],
            },
        ],
    },
    Page {
        route: 3,
        name: "Tabs",
        cards: &[Card {
            label: "Tabs, in order",
            rows: &[
                r(TAB, C, "Media tab", ""),
                r(TAB + 1, C, "Weather tab", ""),
                r(TAB + 2, C, "Prayer tab", ""),
                r(TAB + 3, C, "Timer tab", ""),
                r(TAB + 4, C, "Shelf tab", ""),
                r(TAB + 7, C, "Dhikr tab", ""),
                r(LABEL, Kind::Note, "Drag to move, or use Ctrl+arrows.", ""),
            ],
        }],
    },
    Page {
        route: 4,
        name: "",
        cards: &[
            Card {
                label: "Timer",
                rows: &[r(
                    SOUND,
                    C,
                    "Finish sound",
                    "Play a sound when a timer ends.",
                )],
            },
            Card {
                label: "Focus rounds",
                rows: &[
                    r(PLINE, Kind::Note, "", ""),
                    r(PCFG, Kind::Edit(70), pomo::LABELS[0], "1 to 120"),
                    r(PCFG + 1, Kind::Edit(70), pomo::LABELS[1], "1 to 60"),
                    r(PCFG + 2, Kind::Edit(70), pomo::LABELS[2], "1 to 120"),
                    r(PCFG + 3, Kind::Edit(70), pomo::LABELS[3], "1 to 12"),
                ],
            },
        ],
    },
    Page {
        route: 5,
        name: "",
        cards: &[Card {
            label: "Reminders",
            rows: &[
                r(
                    WATER,
                    C,
                    "Water reminders",
                    "Drink reminders during your active hours.",
                ),
                r(WCFG, Kind::Edit(70), water::LABELS[0], "1 to 30"),
                r(WCFG + 1, Kind::Edit(70), water::LABELS[1], "50 to 1000"),
                r(WCFG + 2, Kind::Edit(70), water::LABELS[2], "Hour, 0 to 23"),
                r(
                    WCFG + 3,
                    Kind::Edit(70),
                    water::LABELS[3],
                    "Hour after the start, to 24",
                ),
                r(WCFG + 4, Kind::Edit(70), water::LABELS[4], "10 to 240"),
            ],
        }],
    },
    Page {
        route: 6,
        name: "",
        cards: &[
            Card {
                label: "Location",
                rows: &[
                    r(CITY, Kind::Btn("Change"), "City", NO_CITY),
                    r(
                        DETECT,
                        C,
                        "Detect location automatically",
                        "Automatic location takes priority.",
                    ),
                    r(
                        LABEL,
                        Kind::Note,
                        "Location goes to Open-Meteo for forecasts.",
                        "",
                    ),
                ],
            },
            Card {
                label: "Units",
                rows: &[r(UNITS, Kind::Combo(170), "Temperature units", "")],
            },
        ],
    },
    Page {
        route: 7,
        name: "Times",
        cards: &[
            Card {
                label: "Prayer times",
                rows: &[
                    r(PLOC, Kind::Btn("Change"), "City", NO_CITY),
                    r(
                        PMETHOD,
                        Kind::Combo(240),
                        "Prayer method",
                        "Pick the one your mosque follows.",
                    ),
                    r(
                        ASR,
                        Kind::Combo(170),
                        "Asr time",
                        "Hanafi starts Asr later.",
                    ),
                    r(
                        HIJRIADJ,
                        Kind::Combo(170),
                        "Hijri date",
                        "Moon sighting differs by country.",
                    ),
                ],
            },
            Card {
                label: "Time adjustments, in minutes",
                rows: &[
                    r(PSHIFT, Kind::Edit(70), "Fajr shift", "No place"),
                    r(PSHIFT + 1, Kind::Edit(70), "Dhuhr shift", "No place"),
                    r(PSHIFT + 2, Kind::Edit(70), "Asr shift", "No place"),
                    r(PSHIFT + 3, Kind::Edit(70), "Maghrib shift", "No place"),
                    r(PSHIFT + 4, Kind::Edit(70), "Isha shift", "No place"),
                ],
            },
        ],
    },
    Page {
        route: 7,
        name: "Reminders",
        cards: &[
            Card {
                label: "Reminders",
                rows: &[
                    r(
                        PRAYER,
                        C,
                        "Prayer reminders",
                        "A notice and a sound at each prayer.",
                    ),
                    r(
                        PLEAD,
                        Kind::Combo(170),
                        "Heads-up before the prayer",
                        "An early notice.",
                    ),
                    r(
                        PPAUSE,
                        C,
                        "Pause media at prayer time",
                        "Media stays paused until you resume.",
                    ),
                ],
            },
            Card {
                label: "Sound",
                rows: &[
                    r(
                        SOUNDFOR,
                        Kind::Combo(170),
                        "Sound for",
                        "Pick a prayer, then its sound.",
                    ),
                    r(PSOUND, Kind::Combo(230), "Prayer sound", ""),
                    r(
                        PBROWSE,
                        Kind::Btn("Browse..."),
                        "Your own sound",
                        "Choose a sound file.",
                    ),
                    r(
                        PTEST,
                        Kind::Btn("Test sound"),
                        "Hear it now",
                        "Plays even when Reminder sounds is off.",
                    ),
                ],
            },
            Card {
                label: "Adhkar and dhikr",
                rows: &[
                    r(
                        DHIKRNUDGE,
                        C,
                        "Dhikr after prayer",
                        "A short nudge, 5 min after each prayer.",
                    ),
                    r(
                        ADHKARM,
                        C,
                        "Morning adhkar",
                        "After Fajr. Needs a place, not prayer alerts.",
                    ),
                    r(
                        ADHKARE,
                        C,
                        "Evening adhkar",
                        "After Asr. Needs a place, not prayer alerts.",
                    ),
                    r(
                        ADHKARAT,
                        Kind::Combo(216),
                        "Reminder time",
                        "After Fajr and Asr.",
                    ),
                    r(
                        DHIKRRAND,
                        Kind::Combo(216),
                        "Random dhikr",
                        "A quiet phrase and its meaning, 9 am to 9 pm.",
                    ),
                ],
            },
        ],
    },
    Page {
        route: 7,
        name: "Ramadan and Sunnah",
        cards: &[
            Card {
                label: "Ramadan",
                rows: &[
                    r(
                        RAMADAN,
                        Kind::Combo(170),
                        "Ramadan mode",
                        "Adds Imsak and Iftar.",
                    ),
                    r(IMSAK, Kind::Combo(190), "Imsak", "Before Fajr."),
                    r(SUHOOR, Kind::Combo(170), "Suhoor reminder", "Before Imsak."),
                    r(ISOUND, Kind::Combo(230), "Iftar sound", "Plays at Iftar."),
                    r(
                        FASTTICK,
                        C,
                        "Fasting tick",
                        "Mark each day on the Prayer tab.",
                    ),
                ],
            },
            Card {
                label: "Friday",
                rows: &[
                    r(
                        JUMUAH,
                        Kind::Combo(170),
                        "Jumu'ah reminder",
                        "Before the prayer, on Fridays.",
                    ),
                    r(
                        KAHF,
                        C,
                        "Surah al-Kahf nudge",
                        "A quiet line on Friday morning.",
                    ),
                ],
            },
            Card {
                label: "Sunnah",
                rows: &[
                    r(
                        TAHAJJUD,
                        C,
                        "Tahajjud reminder",
                        "Starts the night's last third.",
                    ),
                    r(DUHA, C, "Duha reminder", "Shortly after sunrise."),
                    r(
                        SFAST,
                        Kind::Combo(170),
                        "Sunnah fasting",
                        "The evening before.",
                    ),
                    r(
                        EID,
                        C,
                        "Eid and Arafah notices",
                        "Follows the Hijri date in Times.",
                    ),
                ],
            },
        ],
    },
    Page {
        route: 7,
        name: "Tracking",
        cards: &[
            Card {
                label: "Prayer tracking",
                rows: &[
                    r(
                        PTRACK,
                        C,
                        "Prayer tracking",
                        "Click a prayer to record it, right-click to edit. Kept only on this PC.",
                    ),
                    r(
                        PTLEAD,
                        Kind::Combo(190),
                        "Reminder to record",
                        "Only for prayers not yet recorded.",
                    ),
                    r(PTREM, C, "Remind for Fajr", ""),
                    r(PTREM + 1, C, "Remind for Dhuhr", ""),
                    r(PTREM + 2, C, "Remind for Asr", ""),
                    r(PTREM + 3, C, "Remind for Maghrib", ""),
                    r(PTREM_END, C, "Remind for Isha", ""),
                    r(
                        PTSTREAK,
                        C,
                        "Show streaks",
                        "Days in a row with all five, in the calendar.",
                    ),
                ],
            },
            Card {
                label: "Your record",
                rows: &[
                    r(PLOG_TEXT, Kind::Note, "No prayers recorded yet.", ""),
                    r(
                        PLOG_EXPORT,
                        Kind::Btn("Export history"),
                        "Back up your record",
                        "Save a copy to a file you choose.",
                    ),
                    r(
                        PLOG_IMPORT,
                        Kind::Btn("Restore history"),
                        "Bring back a copy",
                        "Replaces this PC's record from a file.",
                    ),
                    r(
                        PLOG_KEEP,
                        Kind::Btn("Cancel"),
                        "Replace this PC's record?",
                        "",
                    ),
                    r(PLOG_RESTORE, Kind::Btn("Restore"), "", ""),
                    r(
                        PLOG_CLEAR,
                        Kind::Btn("Clear history"),
                        "Delete your record",
                        "Removes every record. Turning tracking off keeps them.",
                    ),
                    r(
                        PLOG_CLEAR_KEEP,
                        Kind::Btn("Keep"),
                        "Clear all prayer history?",
                        "",
                    ),
                    r(PLOG_CLEAR_YES, Kind::Btn("Clear"), "", ""),
                ],
            },
        ],
    },
    Page {
        route: 8,
        name: "",
        cards: &[
            Card {
                label: "On the dock",
                rows: &[r(TAB + 5, C, "Show AI limits in the dock", "")],
            },
            Card {
                label: "Permissions",
                rows: &[
                    r(
                        LIMCODEX,
                        C,
                        "Run Codex on refresh",
                        "Codex asks OpenAI for your limits.",
                    ),
                    r(
                        LIMAGY,
                        C,
                        "Run Antigravity on refresh",
                        "Antigravity asks Google for your limits.",
                    ),
                ],
            },
            Card {
                label: "Antigravity",
                rows: &[r(
                    LIMGROUP,
                    Kind::Combo(240),
                    "Antigravity models",
                    "Which limits the dock shows.",
                )],
            },
            Card {
                label: "Claude Code",
                rows: &[
                    r(
                        LIMSNIP,
                        Kind::Edit(220),
                        "Statusline command",
                        "Optional. Paste into settings.json.",
                    ),
                    r(LIMCOPY, Kind::Btn("Copy"), "Copy the whole command", ""),
                ],
            },
        ],
    },
    Page {
        route: 9,
        name: "",
        cards: &[Card {
            label: "Connect your agents",
            rows: &[
                r(
                    AGENT_ON,
                    C,
                    "Show agent status",
                    "Eyes show a coding agent working.",
                ),
                r(
                    ADD_ALL,
                    Kind::Btn("Connect all"),
                    "Every agent found",
                    "Each tells ROQA when it works.",
                ),
                r(AGENT_BTN, Kind::Btn("Connect"), "Claude Code", ""),
                r(AGENT_BTN + 1, Kind::Btn("Connect"), "Codex", ""),
                r(AGENT_BTN + 2, Kind::Btn("Connect"), "Gemini CLI", ""),
                r(AGENT_BTN + 3, Kind::Btn("Connect"), "Antigravity", ""),
                r(AGENT_BTN + 4, Kind::Btn("Connect"), "Cursor", ""),
                r(AGENT_BTN + 5, Kind::Btn("Connect"), "Copilot CLI", ""),
                r(AGENT_BTN + 6, Kind::Btn("Connect"), "opencode", ""),
                r(ASK_BTN, Kind::Btn("Connect"), "Claude Code questions", ""),
            ],
        }],
    },
    Page {
        route: 10,
        name: "",
        cards: &[Card {
            label: "Shortcuts",
            rows: &[
                r(HOTKEY, C, "Open or close the notch", KEEPS),
                r(HOTKEY + 1, C, "Open dock apps by number", KEEPS),
                r(HOTKEY + 2, C, "Hide or show the dock", KEEPS),
                r(HOTKEY + 3, C, "Open hidden icons", KEEPS),
                r(HOTKEY + 4, C, "Mute the microphone", KEEPS),
                r(HOTKEY + 5, C, "Copy text from screen", KEEPS),
            ],
        }],
    },
    Page {
        route: 11,
        name: "Basics",
        cards: &[
            Card {
                label: "ROQA",
                rows: &[
                    r(PNAME, Kind::Note, "", ""),
                    r(LABEL, Kind::Note, VERSION, ""),
                    r(UPDCHK, C, "Check for updates", "Asks GitHub once a day."),
                    r(UPD_TEXT, Kind::Note, "", ""),
                    r(UPD_BTN, Kind::Btn("Update"), "Update ROQA", ""),
                    r(
                        NEWS,
                        Kind::Btn("Open"),
                        "What's new",
                        "The notes for this version.",
                    ),
                    r(
                        GUIDE_SHOW,
                        Kind::Btn("Replay the hello"),
                        "ROQA's hello",
                        "Plays on the notch when Settings closes.",
                    ),
                    r(LICENCES, Kind::Btn("Licences"), "Open-source notices", ""),
                ],
            },
            Card {
                label: "Help",
                rows: &[
                    r(
                        PROBLEM,
                        Kind::Btn("Report"),
                        "Report a problem",
                        "Opens GitHub with your version filled in.",
                    ),
                    r(
                        DIAGNOSTICS,
                        Kind::Btn("Save report"),
                        "Problem report file",
                        "Numbers only. No names, titles or files.",
                    ),
                ],
            },
            Card {
                label: "Online",
                rows: &[r(
                    LABEL,
                    Kind::Note,
                    "Only weather, AI limits, lyrics and updates.",
                    "",
                )],
            },
            Card {
                label: "Settings and pins",
                rows: &[
                    r(
                        BACKUP_TEXT,
                        Kind::Note,
                        "Settings and pins, in one file.",
                        "",
                    ),
                    r(BACKUP_UNDO, Kind::Btn("Undo import"), "", ""),
                    r(BACKUP_KEEP, Kind::Btn("Keep changes"), "", ""),
                    r(
                        BACKUP_EXPORT,
                        Kind::Btn("Export file"),
                        "Save a backup",
                        "Includes hidden apps and local paths.",
                    ),
                    r(
                        BACKUP_IMPORT,
                        Kind::Btn("Choose backup"),
                        "Restore a backup",
                        "You review it before anything changes.",
                    ),
                    r(BACKUP_CANCEL, Kind::Btn("Cancel"), "", ""),
                    r(BACKUP_REFRESH, Kind::Btn("Refresh preview"), "", ""),
                    r(
                        BACKUP_APPLY,
                        Kind::Btn("Import backup"),
                        "Nothing to change.",
                        "",
                    ),
                ],
            },
            Card {
                label: "Reset",
                rows: &[
                    r(
                        RESET,
                        Kind::Btn("Reset settings"),
                        "Back to defaults",
                        "Pins, displays, taskbar and startup stay.",
                    ),
                    r(
                        RESET_KEEP,
                        Kind::Btn("Keep"),
                        "Reset settings? Pins, displays and startup stay.",
                        "",
                    ),
                    r(RESET_YES, Kind::Btn("Reset"), "", ""),
                ],
            },
            Card {
                label: "Remove ROQA",
                rows: &[
                    r(
                        REMOVE,
                        Kind::Btn("Remove ROQA"),
                        "Uninstall ROQA",
                        "Puts Windows back as it was.",
                    ),
                    r(REMOVE_TEXT, Kind::Note, "", ""),
                    r(
                        REMOVE_DATA,
                        Kind::Check,
                        "Also delete my settings and pins",
                        "Off keeps them for next time.",
                    ),
                    r(
                        REMOVE_KEEP,
                        Kind::Btn("Keep"),
                        "Remove ROQA from this PC?",
                        "",
                    ),
                    r(REMOVE_YES, Kind::Btn("Remove"), "", ""),
                ],
            },
        ],
    },
    Page {
        route: 11,
        name: "What ROQA can do",
        cards: &[
            Card {
                label: "On the notch",
                rows: &[
                    r(TIP, Kind::Note, "Scroll or swipe the notch", "Changes tabs"),
                    r(
                        TIP + 1,
                        Kind::Note,
                        "Swipe sideways on Media",
                        "Skips a song",
                    ),
                    r(
                        TIP + 9,
                        Kind::Note,
                        "Drag along the song's bar",
                        "Jumps to that point",
                    ),
                    r(
                        TIP + 2,
                        Kind::Note,
                        "Right-click copied text",
                        "Shows its QR code",
                    ),
                    r(
                        TIP + 3,
                        Kind::Note,
                        "Right-click a prayer",
                        "Edits its record",
                    ),
                ],
            },
            Card {
                label: "On the dock",
                rows: &[
                    r(
                        TIP + 4,
                        Kind::Note,
                        "Scroll on an app",
                        "Steps through its windows",
                    ),
                    r(
                        TIP + 10,
                        Kind::Note,
                        "Shift+click an app",
                        "Opens a new window",
                    ),
                    r(
                        TIP + 11,
                        Kind::Note,
                        "Ctrl+Shift+click an app",
                        "Opens it as administrator",
                    ),
                    r(
                        TIP + 12,
                        Kind::Note,
                        "Middle-click a window preview",
                        "Closes that window",
                    ),
                    r(
                        TIP + 5,
                        Kind::Note,
                        "Drop a file on an app",
                        "Opens it there",
                    ),
                    r(
                        TIP + 13,
                        Kind::Note,
                        "Scroll on the status button",
                        "Changes the volume",
                    ),
                    r(
                        TIP + 14,
                        Kind::Note,
                        "Scroll on the Calendar card",
                        "Changes the month",
                    ),
                    r(TIP + 6, Kind::Note, "Right-click Start", "Windows tools"),
                ],
            },
            Card {
                label: "Nuqta",
                rows: &[
                    r(
                        TIP + 7,
                        Kind::Note,
                        "Drag Nuqta",
                        "Moves between notch and dock",
                    ),
                    r(TIP + 8, Kind::Note, "Stroke Nuqta", "It likes that"),
                ],
            },
        ],
    },
];

/// The pages of destination `route`, as indices into `PAGES` (consecutive, in tab order).
pub(super) fn pages_of(route: usize) -> std::ops::Range<usize> {
    let first = PAGES.iter().position(|p| usize::from(p.route) == route);
    let count = PAGES
        .iter()
        .filter(|p| usize::from(p.route) == route)
        .count();
    first.map_or(0..0, |f| f..f + count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row id, in order, by destination: the spec's route map. A setting that moves routes fails here.
    fn spec() -> Vec<(&'static str, Vec<usize>)> {
        let range = |first: usize, n: usize| (first..first + n).collect::<Vec<_>>();
        let cat = |parts: &[Vec<usize>]| parts.concat();
        vec![
            (
                "General",
                cat(&[
                    vec![DOCK, HIDE_TASKBAR, NOTCH],
                    vec![AUTOSTART, RSOUNDS, FSHIDE, CLICK_THRU, CLICK_KEY],
                    vec![WEEK1, WEEKNO, CALDATE, NETU, DISKD, LOWAT, PILLLOW],
                    vec![HIDE_CAPTURE],
                    range(GO, 4),
                ]),
            ),
            ("Appearance", vec![THEME, TEXT_CONTRAST, MATCH_ACCENT, ANIM]),
            (
                "Dock",
                cat(&[
                    vec![
                        DOCKSTYLE,
                        DOCK_SIZE,
                        DOCK_LEFT,
                        DOCK_MAG,
                        DOCK_RECENT,
                        DOCK_BADGES,
                        DOCK_HIDE,
                        DOCK_RESERVE,
                        REVEAL,
                        HIDE,
                        DESKTOP,
                        MIDDLE_CLICK,
                    ],
                    range(DBTN, 8),
                    vec![PMOON],
                    range(WIDGET_FIRST, 6),
                    vec![WIDGET_LIMIT, DOCK_GROUP, GROUP_STYLE, GROUP_OPEN],
                    vec![PIN, EARLIER, LATER, HIDDEN, SHOW],
                ]),
            ),
            (
                "Notch",
                cat(&[
                    vec![
                        NSIZE,
                        NOPEN,
                        NWAIT,
                        NGRACE,
                        NOTCH_HIDE,
                        EYES,
                        MASCOT_HOME,
                        SYSBAR,
                        PILLPRAY,
                        PRIVACY,
                        NOTIFS,
                        LYRICS,
                        CAPS_PILL,
                        DOWNLOADS,
                        CLIP,
                        SHELF,
                    ],
                    range(TAB, 5),
                    vec![TAB + 7],
                ]),
            ),
            ("Timers", cat(&[vec![SOUND], range(PCFG, 4)])),
            ("Water", cat(&[vec![WATER], range(WCFG, 5)])),
            ("Weather", vec![CITY, DETECT, UNITS]),
            (
                "Prayer",
                cat(&[
                    vec![PLOC, PMETHOD, ASR, HIJRIADJ],
                    range(PSHIFT, 5),
                    vec![PRAYER, PLEAD, PPAUSE],
                    vec![SOUNDFOR, PSOUND, PBROWSE, PTEST],
                    vec![DHIKRNUDGE, ADHKARM, ADHKARE, ADHKARAT, DHIKRRAND],
                    vec![RAMADAN, IMSAK, SUHOOR, ISOUND, FASTTICK],
                    vec![JUMUAH, KAHF, TAHAJJUD, DUHA, SFAST, EID],
                    vec![PTRACK, PTLEAD],
                    range(PTREM, 5),
                    vec![PTSTREAK],
                    range(PLOG_EXPORT, 7),
                ]),
            ),
            (
                "AI limits",
                vec![TAB + 5, LIMCODEX, LIMAGY, LIMGROUP, LIMSNIP, LIMCOPY],
            ),
            (
                "Agents",
                cat(&[vec![AGENT_ON, ADD_ALL], range(AGENT_BTN, 7), vec![ASK_BTN]]),
            ),
            ("Shortcuts", range(HOTKEY, 6)),
            (
                "About",
                vec![
                    UPDCHK,
                    UPD_BTN,
                    NEWS,
                    GUIDE_SHOW,
                    LICENCES,
                    PROBLEM,
                    DIAGNOSTICS,
                    BACKUP_UNDO,
                    BACKUP_KEEP,
                    BACKUP_EXPORT,
                    BACKUP_IMPORT,
                    BACKUP_CANCEL,
                    BACKUP_REFRESH,
                    BACKUP_APPLY,
                    RESET,
                    RESET_KEEP,
                    RESET_YES,
                    REMOVE,
                    REMOVE_DATA,
                    REMOVE_KEEP,
                    REMOVE_YES,
                ],
            ),
        ]
    }

    fn ids_of(route: usize) -> Vec<usize> {
        pages_of(route)
            .flat_map(|p| PAGES[p].cards)
            .flat_map(|c| c.rows)
            .filter(|r| r.kind != Kind::Note)
            .map(|r| r.id)
            .collect()
    }

    #[test]
    fn every_old_setting_is_on_its_specified_route_in_order() {
        let spec = spec();
        assert_eq!(spec.len(), ROUTES.len());
        for (route, (name, ids)) in spec.iter().enumerate() {
            assert_eq!(ROUTES[route].name, *name);
            assert_eq!(&ids_of(route), ids, "{name}");
        }
        // Monitor controls are added at runtime, one per display.
        assert_eq!(spec.iter().map(|(_, ids)| ids.len()).sum::<usize>(), 186);
    }

    #[test]
    fn routes_and_their_local_pages_are_consecutive_and_short() {
        let mut last = 0;
        for (index, page) in PAGES.iter().enumerate() {
            let route = usize::from(page.route);
            assert!(
                route == last || route == last + 1,
                "page {index} jumps routes"
            );
            last = route;
        }
        assert_eq!(last + 1, ROUTES.len());
        for (route, name) in ROUTES.iter().map(|r| r.name).enumerate() {
            let pages = pages_of(route);
            assert!(!pages.is_empty() && pages.len() <= 4, "{name}");
            // A destination with one page has no local tab name; with several, every page is named.
            let named = pages.clone().all(|p| !PAGES[p].name.is_empty());
            assert_eq!(named, pages.len() > 1, "{name}");
        }
    }

    /// What each online feature really sends (`weather.rs`, `lyrics.rs`).
    #[test]
    fn privacy_lines_say_what_leaves_the_computer() {
        let rows = || PAGES.iter().flat_map(|p| p.cards).flat_map(|c| c.rows);
        assert!(rows().any(|r| r.title == "Location goes to Open-Meteo for forecasts."));
        let lyrics = rows().find(|r| r.id == LYRICS).expect("row");
        assert_eq!(lyrics.caption, "Sends song, artist, album and length.");
        let told = [
            "Your location goes to Open-Meteo.",
            "Song, artist, album and length go to LRCLIB.",
            "Codex asks OpenAI, Antigravity asks Google.",
            "Asks GitHub for a newer version.",
        ];
        assert_eq!([0, 1, 2, 3].map(|n| caption(GO + n)), told);
    }

    #[test]
    fn taskbar_row_names_its_scope() {
        let row = PAGES
            .iter()
            .flat_map(|p| p.cards)
            .flat_map(|c| c.rows)
            .find(|r| r.id == HIDE_TASKBAR)
            .expect("row");
        assert_eq!(row.caption, "On every display while ROQA shows.");
        assert_eq!(row.caption, crate::settings_window::Bar::Normal.caption());
    }
}
