//! The Prayer tab (features P1): pure rules around `prayer.rs`. When a reminder is due and the one wait until
//! the next, the page's ready-made text, the countdown wording, the Hijri text and which audio file plays.
//! No clock, window or file is touched here; `prayer_os.rs` supplies the facts.

use crate::motion::{self, Tween};
use crate::prayer::{self, Method, Params, Prayer, Ymd};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The sound setting that means "no sound"; empty means "the default" (the first `takbeer*` file, if any).
pub const SILENT: &str = "-";
/// A reminder is announced up to this late (seconds); after a long sleep it is stale and skipped.
const GRACE: i32 = 120;
/// Minutes before the prayer for the optional heads-up; 0 is off.
pub const LEADS: [u32; 4] = [0, 5, 10, 15];
/// Minutes before Fajr that Imsak falls, and the Suhoor reminder's minutes before Imsak (0 is off): the Settings lists.
pub const IMSAKS: [u32; 4] = [5, 10, 15, 20];
pub const SUHOORS: [u32; 5] = [0, 15, 30, 45, 60];
/// The Ramadan mode setting: only while the Hijri month is Ramadan, always, never.
pub const RAMADAN_ALWAYS: u8 = 1;
pub const RAMADAN_NEVER: u8 = 2;
/// The five prayers the page lists (sunrise is only a countdown target).
const FIVE: [Prayer; 5] = [
    Prayer::Fajr,
    Prayer::Dhuhr,
    Prayer::Asr,
    Prayer::Maghrib,
    Prayer::Isha,
];

/// Whether Ramadan mode is on: `mode` is the setting (0 only in Ramadan, 1 always, 2 never), `month` today's Hijri month.
pub fn ramadan_on(mode: u8, month: Option<u32>) -> bool {
    match mode {
        RAMADAN_ALWAYS => true,
        RAMADAN_NEVER => false,
        _ => month == Some(9),
    }
}

/// The fasted days of one Hijri year: bit `day - 1` for day 1 to 30. A new year starts empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticks {
    pub year: u32,
    pub mask: u32,
}

impl Ticks {
    pub fn has(self, year: u32, day: u32) -> bool {
        self.year == year && (1..=30).contains(&day) && (self.mask >> (day - 1)) & 1 == 1
    }
    pub fn count(self, year: u32) -> u32 {
        if self.year == year {
            self.mask.count_ones()
        } else {
            0
        }
    }
    /// The ticks with `day` of `year` flipped (the last year's are dropped).
    pub fn toggled(self, year: u32, day: u32) -> Ticks {
        let mask = if self.year == year { self.mask } else { 0 };
        Ticks {
            year,
            mask: (mask ^ (1 << (day.clamp(1, 30) - 1))) & ((1 << 30) - 1),
        }
    }
}

/// Ramadan mode while it is on: the Imsak lead and the Suhoor reminder in minutes, the fasting tick switch, the
/// ticks, and today's Hijri (day, year) when it falls in Ramadan (the only days a tick can be made).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ramadan {
    pub imsak: u32,
    pub suhoor: u32,
    pub tick: bool,
    pub ticks: Ticks,
    pub date: Option<(u32, u32)>,
}

/// What a reminder is in Ramadan mode: the Suhoor heads-up, Imsak (Fajr minus the lead) or Iftar (Maghrib).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Meal {
    #[default]
    None,
    Suhoor,
    Imsak,
    Iftar,
}

/// A Hijri date as (day, month number, year).
pub type Hijri = (u32, u32, u32);

/// What the Prayer page was built for (clock text, weather revision, method, fine-tune, Ramadan mode) and what
/// the day's reminders were computed for (date, place, method, heads-up minutes, fine-tune, Imsak and Suhoor
/// minutes): a pass is skipped while its key is unchanged.
pub type PageKey = (String, u32, Method, [i8; 6], Option<Ramadan>);
pub type EventsKey = (Local, i32, i32, Method, u32, [i8; 6], Option<(u32, u32)>);

/// Local date, seconds since local midnight and the UTC offset now (DST included), in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    pub ymd: Ymd,
    pub secs: i32,
    pub offset_min: i32,
}

/// Days since 1970-01-01 of a civil date (for the UTC offset: local minus UTC).
pub fn day_number((y, m, d): Ymd) -> i64 {
    let y = i64::from(if m <= 2 { y - 1 } else { y });
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (i64::from(m) + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// Seconds since local midnight.
    pub at: i32,
    pub prayer: Prayer,
    /// Minutes before the prayer; 0 is the prayer time itself.
    pub lead: u32,
    pub meal: Meal,
}

/// Today's reminders in time order from `prayer::timeline` (yesterday, today and tomorrow, so a shifted prayer
/// that crossed midnight is on the day it really falls): each of the five prayers, and with `lead` minutes
/// set, a heads-up before it. In Ramadan mode Maghrib is Iftar and Fajr gains Imsak and, when set, the Suhoor
/// reminder before it (a Fajr heads-up that would fall on Imsak is left to it). Kept: those from `-GRACE` (a
/// reminder just before midnight that a late wake may still announce) up to the end of today.
pub fn events(timeline: &[(i32, Prayer)], lead: u32, ramadan: Option<Ramadan>) -> Vec<Event> {
    let mut all = Vec::with_capacity(24);
    for &(time, prayer) in timeline.iter().filter(|e| FIVE.contains(&e.1)) {
        let mut keep = |at: i32, lead: u32, meal: Meal| {
            if (-GRACE..86_400).contains(&at) {
                all.push(Event {
                    at,
                    prayer,
                    lead,
                    meal,
                });
            }
        };
        let iftar = ramadan.is_some() && prayer == Prayer::Maghrib;
        let meal = if iftar { Meal::Iftar } else { Meal::None };
        keep(time, 0, meal);
        let imsak = ramadan.filter(|_| prayer == Prayer::Fajr);
        if lead > 0 && imsak.is_none_or(|r| r.imsak != lead) {
            keep(time - lead as i32 * 60, lead, meal);
        }
        if let Some(r) = imsak {
            let at = time - r.imsak as i32 * 60;
            keep(at, 0, Meal::Imsak);
            if r.suhoor > 0 {
                keep(at - r.suhoor as i32 * 60, r.suhoor, Meal::Suhoor);
            }
        }
    }
    crate::sort::by(&mut all, |a, b| a.at.cmp(&b.at));
    all
}

/// One pass of the schedule: the reminder to announce now (the newest due one, within `GRACE`, not before the
/// last pass) and the seconds until the next pass is needed: the next event or a second after midnight, when
/// the date, the UTC offset and so the times are read again. `last` is the previous pass's (date, second); the
/// first pass (none yet) announces nothing, so starting the app just after a prayer is silent.
pub fn step(
    events: &[Event],
    now: (Ymd, i32),
    last: &mut Option<(Ymd, i32)>,
) -> (Option<Event>, u32) {
    let (ymd, secs) = now;
    // Absolute seconds, so an event at -10 (just before today's midnight) that fired yesterday does not fire twice.
    let abs = |ymd: Ymd, secs: i32| day_number(ymd) * 86_400 + i64::from(secs);
    let seen = last.map(|(y, s)| abs(y, s));
    let fire = events
        .iter()
        .rev()
        .find(|e| {
            seen.is_some_and(|seen| abs(ymd, e.at) > seen) && e.at <= secs && secs - e.at <= GRACE
        })
        .copied();
    if seen.is_none_or(|seen| abs(ymd, secs) > seen) {
        *last = Some((ymd, secs));
    }
    let next = events
        .iter()
        .find(|e| e.at > secs)
        .map_or(i32::MAX, |e| e.at);
    let wait = next.min(86_400 + 1).saturating_sub(secs).max(1);
    (fire, wait as u32)
}

/// Whether a due reminder pauses the media: the switch is on, it is the prayer itself (not the heads-up, Suhoor
/// or Imsak) and something is playing.
pub fn pauses_media(on: bool, e: Event, playing: bool) -> bool {
    on && e.lead == 0 && playing && e.meal != Meal::Imsak
}

/// The Hijri year to nudge about: today is day 1 of Ramadan (`date` as (day, year)) and that year was not told yet.
/// The calendar can differ by a day from the local sighting, so the line is soft.
pub fn first_day(date: Option<(u32, u32)>, told: u32) -> Option<u32> {
    date.filter(|&(day, year)| day == 1 && year != told)
        .map(|(_, year)| year)
}

pub const FIRST_DAY_LINE: &str = "Ramadan may begin today. Mubarak.";

/// The sound setting a due reminder plays: Iftar's own (when one is chosen) at the Iftar moment only; the
/// heads-up and every other prayer use the prayer sound.
pub fn sound_for<'a>(e: Event, iftar: &'a str, prayer: &'a str) -> &'a str {
    if e.meal == Meal::Iftar && e.lead == 0 && !iftar.is_empty() {
        iftar
    } else {
        prayer
    }
}

/// The notice text: "Time for Asr." at the time, "Asr in 10 min." for a heads-up; Ramadan's own lines for
/// Suhoor, Imsak and Iftar.
pub fn notice(e: Event) -> String {
    match (e.meal, e.lead) {
        (Meal::Suhoor, lead) => format!("Suhoor in {lead} min."),
        (Meal::Imsak, _) => "Imsak now. Fast begins.".into(),
        (Meal::Iftar, 0) => "Iftar now. Enjoy your meal.".into(),
        (Meal::Iftar, lead) => format!("Iftar in {lead} min."),
        (_, 0) => format!("Time for {}.", e.prayer.name()),
        (_, lead) => format!("{} in {lead} min.", e.prayer.name()),
    }
}

/// "in 2 h 10 min"; minutes round up, so never "in 0 min" early.
pub fn countdown(secs_left: u32) -> String {
    if secs_left == 0 {
        return "now".into();
    }
    let minutes = secs_left.div_ceil(60);
    let (h, m) = (minutes / 60, minutes % 60);
    let parts: Vec<String> = [(h, "h"), (m, "min")]
        .into_iter()
        .filter(|&(n, _)| n > 0)
        .map(|(n, unit)| format!("{n} {unit}"))
        .collect();
    format!("in {}", parts.join(" "))
}

/// The message while the first location lookup runs (the dock card captions it `Loading...`).
pub const FINDING: &str = "Finding your location…";

pub struct Row {
    pub name: &'static str,
    pub time: String,
    pub current: bool,
}

/// Everything the Prayer page draws and says, as ready strings.
#[derive(Default)]
pub struct View {
    /// Shown instead of the data when there is none.
    pub message: Option<&'static str>,
    /// What the message page offers (a place to set, or a read to run); never set while times show.
    pub action: crate::weather::Action,
    pub next: String,
    pub left: String,
    /// Seconds to the next prayer, and the time of day it falls at.
    pub secs: u32,
    pub at: String,
    pub hijri: String,
    pub rows: Vec<Row>,
    /// Where the sun is on the page's arc, 0 (Fajr) to 1 (Isha), moving through the five stops.
    pub sun: f32,
    /// The chip (an index into `rows`) the next target sits under: Fajr for Imsak, Maghrib for Iftar.
    pub chip: Option<usize>,
    /// Ramadan mode: the fasting strip in place of the sun arc.
    pub fast: Option<Fasting>,
}

/// The fasting strip of the Prayer page and card (Ramadan mode).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fasting {
    /// Today's Imsak and Iftar as times of day.
    pub imsak: String,
    pub iftar: String,
    /// The share of the fast elapsed, 0 to 1.
    pub fill: f32,
    /// Imsak has begun today (the Suhoor caption goes, the tick chip may show).
    pub began: bool,
    /// The next target is Imsak (not Iftar).
    pub to_imsak: bool,
    /// The last minute before Iftar: the track is full and the sun sets at its end.
    pub sunset: bool,
    /// The tick chip: none while hidden, else whether today is ticked; and the days ticked this year.
    pub tick: Option<bool>,
    pub tally: Option<u32>,
}

/// The fasting strip's motion: the fill eases to each new share (settle) and the tick pops in or out (pop). The
/// first aim after the strip appears sets both at rest, so opening the page never replays them.
#[derive(Clone, Copy, Debug, Default)]
pub struct FastFx(Option<(Tween, Tween)>);

impl FastFx {
    pub fn aim(&mut self, fast: Option<&Fasting>) {
        let Some(fast) = fast else {
            self.0 = None;
            return;
        };
        let tick = f32::from(fast.tick == Some(true));
        let Some((fill, ticked)) = self.0.as_mut() else {
            self.0 = Some((Tween::rest(fast.fill), Tween::rest(tick)));
            return;
        };
        fill.retarget(fast.fill, motion::SETTLE_TIME, motion::SETTLE);
        ticked.retarget(tick, motion::POP_TIME, motion::POP);
    }
    /// The fill share and the tick's pop at `now`.
    pub fn values(&self, now: Instant) -> (f32, f32) {
        self.0.map_or((0.0, 0.0), |(fill, tick)| {
            (fill.value(now), tick.value(now))
        })
    }
    pub fn running(&self, now: Instant) -> bool {
        self.0
            .is_some_and(|(fill, tick)| fill.running(now) || tick.running(now))
    }
}

/// Today's moon: its phase name, the lit share of the disc (0 to 1), whether the lit limb is on the right, the lit
/// share in whole percent and the next full and new moon after today.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moon {
    pub name: &'static str,
    pub lit: f32,
    pub right: bool,
    pub pct: u8,
    pub next_full: Ymd,
    pub next_new: Ymd,
}

/// The dock moon's popup for one day: the moon, today's Hijri date without "AH", and the next Hijri month's
/// first day ("1 Rajab") with its date. Built once a day (`moon_day`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoonDay {
    pub ymd: Ymd,
    pub south: bool,
    pub moon: Moon,
    pub hijri: String,
    pub month: Option<(String, Ymd)>,
}

impl MoonDay {
    /// What the dock's moon icon draws: the lit share in percent and whether the lit limb is on the right.
    pub fn icon(&self) -> (u8, bool) {
        (self.moon.pct, self.moon.right)
    }
}

/// The civil date of a day number (the inverse of `day_number`).
fn ymd_of(day: i64) -> Ymd {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as i32, m, d)
}

/// Weekday names from Sunday, ROQA's English copy (the Weather page's days use them too).
pub(crate) const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// "Tue 24 Nov".
pub fn short_date(ymd: Ymd) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    // 1970-01-01 was a Thursday.
    let weekday = (day_number(ymd) + 4).rem_euclid(7) as usize;
    format!(
        "{} {} {}",
        DAYS[weekday],
        ymd.2,
        MONTHS[(ymd.1 as usize).clamp(1, 12) - 1]
    )
}

/// The first day after `ymd` that `hijri` (the Umm al-Qura text of a date) calls the 1st of a month: "1 Rajab".
fn next_month(ymd: Ymd, hijri: &dyn Fn(Ymd) -> Option<String>) -> Option<(String, Ymd)> {
    let today = day_number(ymd);
    (1..=30).map(|ahead| ymd_of(today + ahead)).find_map(|day| {
        let text = hijri(day)?;
        let (month, _year) = text.trim_end_matches(" AH").rsplit_once(' ')?;
        month.starts_with("1 ").then(|| (month.to_owned(), day))
    })
}

/// The popup facts for `ymd` (see `MoonDay`); `hijri` is `prayer_os::hijri`.
pub fn moon_day(ymd: Ymd, south: bool, hijri: &dyn Fn(Ymd) -> Option<String>) -> MoonDay {
    MoonDay {
        ymd,
        south,
        moon: moon(ymd, south),
        hijri: hijri(ymd)
            .map(|text| text.trim_end_matches(" AH").to_owned())
            .unwrap_or_default(),
        month: next_month(ymd, hijri),
    }
}

/// The moon at local noon of `ymd` from the mean synodic month (within a day of the true phase).
/// South of the equator the same moon is seen upside down, so the lit limb swaps sides.
pub fn moon(ymd: Ymd, south: bool) -> Moon {
    const MONTH: f64 = 29.530_588_853;
    // The new moon of 2000-01-06 18:14 UTC, in days since 1970-01-01.
    const NEW: f64 = 10_962.0 + 18.233 / 24.0;
    const NAMES: [&str; 8] = [
        "New moon",
        "Waxing crescent",
        "First quarter",
        "Waxing gibbous",
        "Full moon",
        "Waning gibbous",
        "Last quarter",
        "Waning crescent",
    ];
    let today = day_number(ymd);
    let age = ((today as f64 + 0.5 - NEW) / MONTH).rem_euclid(1.0);
    // The day after today whose noon is nearest the phase `at` (today itself counts as done: the next one).
    let next = |at: f64| {
        let ahead = ((at - age).rem_euclid(1.0) * MONTH).round() as i64;
        ymd_of(
            today
                + if ahead == 0 {
                    MONTH.round() as i64
                } else {
                    ahead
                },
        )
    };
    let lit = (1.0 - (age * std::f64::consts::TAU).cos()) / 2.0;
    Moon {
        name: NAMES[(age * 8.0 + 0.5) as usize % 8],
        lit: lit as f32,
        right: (age < 0.5) != south,
        pct: (lit * 100.0).round() as u8,
        next_full: next(0.5),
        next_new: next(0.0),
    }
}

/// The sun's place on the five-stop arc: the stop index plus the share of the interval to the next stop, over 4.
pub fn sun(stops: [i32; 5], secs: i32) -> f32 {
    let Some(at) = stops.iter().rposition(|&t| t <= secs) else {
        return 0.0;
    };
    if at == 4 {
        return 1.0;
    }
    let span = (stops[at + 1] - stops[at]).max(1) as f32;
    (at as f32 + (secs - stops[at]) as f32 / span) / 4.0
}

/// The page for `params` (or `message` without a place) at `local`; `label` writes a time of day.
pub fn view(
    params: Option<&Params>,
    message: &'static str,
    local: Local,
    hijri: String,
    label: &dyn Fn(i32) -> String,
    ramadan: Option<Ramadan>,
) -> View {
    let none = |message: &'static str| View {
        message: Some(message),
        ..View::default()
    };
    let Some(params) = params else {
        return none(message);
    };
    let (Some(times), Some(line)) = (
        prayer::times(params, local.ymd),
        prayer::timeline(params, local.ymd),
    ) else {
        return none("No prayer times for this place today");
    };
    // The current prayer is the latest started; before Fajr it is still last night's Isha.
    // (A shifted Isha that passed midnight is still last night's current prayer, so the neighbour days count.)
    let current = line
        .iter()
        .rev()
        .find(|e| e.0 <= local.secs && FIVE.contains(&e.1))
        .and_then(|e| FIVE.iter().position(|&p| p == e.1))
        .unwrap_or(FIVE.len() - 1);
    let Some(&(at, ahead)) = line.iter().find(|e| e.0 > local.secs) else {
        return none("No prayer times for this place today");
    };
    // Ramadan mode: the hero counts down to the next Imsak or Iftar instead.
    let (mut at, mut next_name, mut ahead) = (at, ahead.name(), ahead);
    let mut fast = None;
    if let Some(r) = ramadan {
        let imsak = times[Prayer::Fajr as usize] - r.imsak as i32 * 60;
        let iftar = times[Prayer::Maghrib as usize];
        let target = line
            .iter()
            .filter_map(|&(t, p)| match p {
                Prayer::Fajr => Some((t - r.imsak as i32 * 60, "Imsak", p)),
                Prayer::Maghrib => Some((t, "Iftar", p)),
                _ => None,
            })
            // Iftar stays the target at its own second (the sun-set moment) until it has passed.
            .filter(|e| e.0 > local.secs || (e.0 == local.secs && e.1 == "Iftar"))
            .min_by_key(|e| e.0);
        if let Some((t, name, prayer)) = target {
            (at, next_name, ahead) = (t, name, prayer);
            let left = t - local.secs;
            let to_imsak = name == "Imsak";
            let began = local.secs >= imsak;
            let sunset = !to_imsak && left < 60;
            let fill = if to_imsak {
                0.0
            } else if sunset {
                1.0
            } else {
                ((local.secs - imsak) as f32 / (t - imsak).max(1) as f32).clamp(0.0, 1.0)
            };
            let day = r.tick.then_some(r.date).flatten();
            let ticked = day.is_some_and(|(day, year)| r.ticks.has(year, day));
            fast = Some(Fasting {
                imsak: label(imsak),
                iftar: label(iftar),
                fill,
                began,
                to_imsak,
                sunset,
                tick: day.filter(|_| began || ticked).map(|_| ticked),
                tally: day.map(|(_, year)| r.ticks.count(year)),
            });
        }
    }
    let left = (at - local.secs) as u32;
    let short = countdown(left);
    View {
        message: None,
        action: crate::weather::Action::None,
        next: next_name.to_owned(),
        left: short,
        secs: left,
        at: label(at),
        hijri,
        sun: sun(FIVE.map(|p| times[p as usize]), local.secs),
        chip: FIVE.iter().position(|&p| p == ahead),
        fast,
        rows: FIVE
            .iter()
            .enumerate()
            .map(|(i, &p)| Row {
                name: p.name(),
                time: label(times[p as usize]),
                current: i == current,
            })
            .collect(),
    }
}

pub(crate) const MONTHS: [&str; 12] = [
    "Muharram",
    "Safar",
    "Rabi I",
    "Rabi II",
    "Jumada I",
    "Jumada II",
    "Rajab",
    "Sha'ban",
    "Ramadan",
    "Shawwal",
    "Dhu al-Qi'dah",
    "Dhu al-Hijjah",
];

/// "29 Jumada II 1448 AH" from the `d|M|yyyy` text of the Umm al-Qura calendar, in Latin or Arabic-Indic digits.
pub fn hijri_text(raw: &str) -> Option<String> {
    let digits = |part: &str| -> Option<u32> {
        part.chars().try_fold(0u32, |n, c| {
            let d = match c {
                '0'..='9' => c as u32 - '0' as u32,
                '\u{660}'..='\u{669}' => c as u32 - 0x660,
                _ => return None,
            };
            n.checked_mul(10)?.checked_add(d)
        })
    };
    let mut parts = raw.trim().split('|').map(digits);
    let (day, month, year) = (parts.next()??, parts.next()??, parts.next()??);
    // A Gregorian answer (a locale without the calendar) would be a wrong date: show none.
    if !(1300..1700).contains(&year) || !(1..=30).contains(&day) || !(1..=12).contains(&month) {
        return None;
    }
    Some(format!("{day} {} {year} AH", MONTHS[month as usize - 1]))
}

/// (day, month number, year) of a `hijri_text` line: "9 Ramadan 1448 AH" is (9, 9, 1448).
pub fn hijri_fields(text: &str) -> Option<Hijri> {
    let (day, rest) = text.trim_end_matches(" AH").split_once(' ')?;
    let (month, year) = rest.rsplit_once(' ')?;
    let month = MONTHS.iter().position(|&m| m == month)? as u32 + 1;
    Some((day.parse().ok()?, month, year.parse().ok()?))
}

// ---- the sound ------------------------------------------------------------------------------------------

pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["mp3", "wav", "m4a", "wma"]
            .iter()
            .any(|a| e.eq_ignore_ascii_case(a))
    })
}

/// The `assets` folders searched: next to the exe and beside up to three parents (a dev build runs from
/// `target/release`).
pub fn asset_dirs(exe: &Path) -> Vec<PathBuf> {
    exe.ancestors()
        .skip(1)
        .take(4)
        .map(|dir| dir.join("assets"))
        .collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// The list text of a file: its name.
pub fn label(path: &str) -> &str {
    file_name(path)
}

/// Whether a chosen sound is not used: its file is gone, or it is on a network share (a stat or a play there can
/// stall the host with no time bound, so it is never touched).
pub fn missing(path: &str) -> bool {
    crate::shelf_os::is_network(path) || !Path::new(path).is_file()
}

/// The first file named `takbeer*`, in list order.
pub fn default_sound(found: &[String]) -> Option<&str> {
    found
        .iter()
        .map(String::as_str)
        .find(|p| file_name(p).to_ascii_lowercase().starts_with("takbeer"))
}

/// The file to play for a stored `setting`: none when silent, the default when empty, else that path.
pub fn resolve<'a>(setting: &'a str, found: &'a [String]) -> Option<&'a str> {
    match setting {
        SILENT => None,
        "" => default_sound(found),
        path => Some(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prayer::Method;

    const DAY: Ymd = (2026, 11, 12);

    #[test]
    fn a_network_or_absent_sound_is_missing_without_a_look_at_the_share() {
        assert!(missing(r"\\server\share\takbeer.wav"));
        assert!(missing(r"C:\no\such\folder\takbeer.wav"));
    }
    /// A day's times as the timeline `events` reads (today only).
    fn line(times: &prayer::Times) -> Vec<(i32, Prayer)> {
        Prayer::ALL
            .into_iter()
            .map(|p| (times[p as usize], p))
            .collect()
    }
    const TIMES: prayer::Times = [
        4 * 3600 + 900,
        6 * 3600,
        11 * 3600 + 1800,
        14 * 3600 + 1200,
        16 * 3600 + 600,
        17 * 3600 + 900,
    ];

    #[test]
    fn the_sun_walks_the_five_stops() {
        let stops = [100, 200, 300, 400, 500];
        assert_eq!(sun(stops, 50), 0.0);
        assert_eq!(sun(stops, 100), 0.0);
        assert_eq!(sun(stops, 150), 0.125);
        assert_eq!(sun(stops, 300), 0.5);
        assert_eq!(sun(stops, 500), 1.0);
        assert_eq!(sun(stops, 900), 1.0);
    }

    #[test]
    fn events_are_ordered_and_a_lead_adds_a_heads_up_before_each() {
        let plain = events(&line(&TIMES), 0, None);
        assert_eq!(plain.len(), 5);
        assert!(
            plain
                .iter()
                .all(|e| e.lead == 0 && e.prayer != Prayer::Sunrise)
        );
        let with = events(&line(&TIMES), 10, None);
        assert_eq!(with.len(), 10);
        assert!(with.windows(2).all(|w| w[0].at <= w[1].at));
        assert_eq!(
            (with[0].prayer, with[0].lead, with[0].at),
            (Prayer::Fajr, 10, TIMES[0] - 600)
        );
    }

    #[test]
    fn a_step_fires_on_time_once_and_waits_for_the_next() {
        let ev = events(&line(&TIMES), 0, None);
        let mut last = None;
        // The first pass only sets the baseline.
        // Before Fajr: nothing due, wait exactly until it.
        let (fire, wait) = step(&ev, (DAY, TIMES[0] - 100), &mut last);
        assert_eq!((fire, wait), (None, 100));
        // One second late, e.g. a coarse wake: fires.
        let (fire, wait) = step(&ev, (DAY, TIMES[0] + 1), &mut last);
        assert_eq!(fire.map(|e| e.prayer), Some(Prayer::Fajr));
        assert_eq!(wait, (TIMES[2] - TIMES[0] - 1) as u32); // Dhuhr is next: sunrise is not a reminder
        // The same time again (a second pass): not twice.
        assert_eq!(step(&ev, (DAY, TIMES[0] + 2), &mut last).0, None);
    }

    #[test]
    fn a_wake_long_after_an_event_is_stale_and_the_first_pass_announces_nothing() {
        let ev = events(&line(&TIMES), 0, None);
        let mut last = None;
        // First pass after start, minutes after Dhuhr: no catch-up.
        assert_eq!(step(&ev, (DAY, TIMES[2] + 60), &mut last).0, None);
        // A resume three hours later: Asr passed a long time ago.
        assert_eq!(step(&ev, (DAY, TIMES[3] + 3600), &mut last).0, None);
        // Within the grace after a resume it still counts.
        let mut last = Some((DAY, TIMES[3] - 3600));
        assert_eq!(
            step(&ev, (DAY, TIMES[3] + 90), &mut last)
                .0
                .map(|e| e.prayer),
            Some(Prayer::Asr)
        );
    }

    #[test]
    fn the_wait_ends_at_midnight_and_the_next_day_starts_fresh() {
        let ev = events(&line(&TIMES), 0, None);
        let mut last = None;
        let (_, wait) = step(&ev, (DAY, TIMES[4] + 3 * 3600), &mut last);
        assert_eq!(wait, (86_401 - TIMES[4] - 3 * 3600) as u32);
        // After midnight the date differs: Fajr of the new day is not blocked by yesterday's pass.
        let tomorrow = (2026, 11, 13);
        assert_eq!(
            step(&ev, (tomorrow, TIMES[0]), &mut last)
                .0
                .map(|e| e.prayer),
            Some(Prayer::Fajr)
        );
    }

    #[test]
    fn a_dst_shift_moves_the_times_and_the_schedule_with_it() {
        let cairo = |offset_min| Params {
            lat: 30.0444,
            lon: 31.2357,
            utc_offset_min: offset_min,
            method: Method::Egyptian,
            hanafi: false,
            shift: [0; 6],
        };
        let winter = prayer::times(&cairo(120), DAY).unwrap();
        let summer = prayer::times(&cairo(180), DAY).unwrap();
        assert_eq!(summer[2] - winter[2], 3600);
        assert_eq!(
            events(&line(&summer), 0, None)[1].at - events(&line(&winter), 0, None)[1].at,
            3600
        );
    }

    #[test]
    fn midnight_crossing_reminders_land_on_the_right_day_without_firing_twice() {
        let fajr = Prayer::Fajr;
        let isha = Prayer::Isha;
        // Yesterday's Isha shifted to 00:20 today, tomorrow's Fajr shifted to 23:40 today, an Asr that is
        // tomorrow's proper (beyond today) and a prayer a minute before today's midnight.
        let tl = [
            (1200, isha),
            (17_000, fajr),
            (86_400 - 60, isha),
            (85_200, fajr),
            (86_400 + 20_000, Prayer::Asr),
        ];
        let ev = events(&tl, 10, None);
        let at: Vec<(i32, u32)> = ev.iter().map(|e| (e.at, e.lead)).collect();
        // Isha 00:20 (heads-up 00:10), Fajr 04:43, tomorrow's early Fajr 23:40, 23:59; nothing from tomorrow.
        assert_eq!(
            at,
            [
                (600, 10),
                (1200, 0),
                (16_400, 10),
                (17_000, 0),
                (84_600, 10),
                (85_200, 0),
                (85_740, 10),
                (86_340, 0)
            ]
        );
        // The heads-up of tomorrow's early prayer still falls today.
        let ev = events(&[(86_400 + 100, fajr)], 5, None);
        assert_eq!(
            ev.iter().map(|e| (e.at, e.lead)).collect::<Vec<_>>(),
            [(86_200, 5)]
        );
        // A reminder at 23:59:50 fires yesterday and is not repeated by today's list holding it at -10.
        let before = [(-10, fajr)];
        let ev = events(&before, 0, None);
        let mut last = Some(((2026, 11, 11), 86_380));
        let yesterday = events(&[(86_390, fajr)], 0, None);
        assert_eq!(
            step(&yesterday, ((2026, 11, 11), 86_395), &mut last)
                .0
                .map(|e| e.at),
            Some(86_390)
        );
        assert_eq!(step(&ev, ((2026, 11, 12), 5), &mut last).0, None);
        // Woken after midnight with nothing seen: 15 s late is inside the grace, so it fires once.
        let mut last = Some(((2026, 11, 11), 80_000));
        assert_eq!(
            step(&ev, ((2026, 11, 12), 5), &mut last).0.map(|e| e.at),
            Some(-10)
        );
        assert_eq!(step(&ev, ((2026, 11, 12), 6), &mut last).0, None);
        // More than two minutes late is stale and skipped.
        let mut last = Some(((2026, 11, 11), 80_000));
        assert_eq!(step(&ev, ((2026, 11, 12), 200), &mut last).0, None);
    }

    #[test]
    fn a_shifted_dst_day_moves_with_its_offset_and_the_page_shows_the_wrapped_time() {
        let cairo = |offset_min| Params {
            lat: 30.0444,
            lon: 31.2357,
            utc_offset_min: offset_min,
            method: Method::Egyptian,
            hanafi: false,
            shift: [0, 0, 0, 0, 0, 30],
        };
        let winter = prayer::times(&cairo(120), DAY).unwrap();
        let summer = prayer::times(&cairo(180), DAY).unwrap();
        assert_eq!(
            summer[5] - winter[5],
            3600,
            "the shift rides along with the offset"
        );
        // Isha 00:20 (a shifted 23:50) shows as a time of day, and is still the current prayer at 00:30.
        let night = Params {
            utc_offset_min: 450,
            ..cairo(120)
        };
        let t = prayer::times(&night, DAY).unwrap();
        let local = Local {
            ymd: DAY,
            secs: 0,
            offset_min: 450,
        };
        let v = view(
            Some(&night),
            "x",
            local,
            String::new(),
            &|s| format!("{}", s.rem_euclid(86_400)),
            None,
        );
        assert_eq!(v.rows[4].time, format!("{}", t[5].rem_euclid(86_400)));
    }

    #[test]
    fn countdown_rounds_minutes_up() {
        assert_eq!(countdown(2 * 3600 + 10 * 60 - 5), "in 2 h 10 min");
        assert_eq!(countdown(59), "in 1 min");
        assert_eq!(countdown(3 * 3600), "in 3 h");
        assert_eq!(countdown(61), "in 2 min");
    }

    #[test]
    fn only_the_prayer_itself_pauses_media() {
        let e = Event {
            at: 0,
            prayer: Prayer::Asr,
            lead: 0,
            meal: Meal::None,
        };
        assert!(pauses_media(true, e, true));
        assert!(!pauses_media(true, Event { lead: 10, ..e }, true));
        assert!(!pauses_media(false, e, true) && !pauses_media(true, e, false));
    }

    #[test]
    fn notice_names_the_prayer() {
        let e = Event {
            at: 0,
            prayer: Prayer::Asr,
            lead: 0,
            meal: Meal::None,
        };
        assert_eq!(notice(e), "Time for Asr.");
        assert_eq!(notice(Event { lead: 10, ..e }), "Asr in 10 min.");
    }

    #[test]
    fn the_page_names_the_next_prayer_and_marks_the_current_one() {
        let p = Params {
            lat: 30.0444,
            lon: 31.2357,
            utc_offset_min: 120,
            method: Method::Egyptian,
            hanafi: false,
            shift: [0; 6],
        };
        let times = prayer::times(&p, DAY).unwrap();
        let local = Local {
            ymd: DAY,
            secs: times[3] + 600,
            offset_min: 120,
        };
        let v = view(
            Some(&p),
            "x",
            local,
            "1 Rajab 1448 AH".into(),
            &|s| format!("{s}"),
            None,
        );
        assert_eq!(v.next, "Maghrib");
        assert_eq!(v.rows.len(), 5);
        assert_eq!(
            v.rows.iter().position(|r| r.current),
            Some(2),
            "Asr has started"
        );
        // After Isha the next is tomorrow's Fajr and Isha stays current; before Fajr too.
        let late = Local {
            secs: times[5] + 60,
            ..local
        };
        let v = view(
            Some(&p),
            "x",
            late,
            String::new(),
            &|s| format!("{s}"),
            None,
        );
        assert_eq!(
            (v.next.as_str(), v.rows.iter().position(|r| r.current)),
            ("Fajr", Some(4))
        );
        let early = Local { secs: 60, ..local };
        assert_eq!(
            view(
                Some(&p),
                "x",
                early,
                String::new(),
                &|s| format!("{s}"),
                None
            )
            .rows
            .iter()
            .position(|r| r.current),
            Some(4)
        );
        let none = view(
            None,
            "Set your city in Settings",
            local,
            String::new(),
            &|s| format!("{s}"),
            None,
        );
        assert_eq!(none.message, Some("Set your city in Settings"));
    }

    const FAST: Ramadan = Ramadan {
        imsak: 10,
        suhoor: 30,
        tick: true,
        ticks: Ticks {
            year: 1448,
            mask: 0,
        },
        date: Some((9, 1448)),
    };

    fn cairo() -> Params {
        Params {
            lat: 30.0444,
            lon: 31.2357,
            utc_offset_min: 120,
            method: Method::Egyptian,
            hanafi: false,
            shift: [0; 6],
        }
    }

    #[test]
    fn imsak_is_the_shifted_fajr_minus_its_lead_and_iftar_is_maghrib_one_event() {
        let shifted = Params {
            shift: [7, 0, 0, 0, 0, 0],
            ..cairo()
        };
        let times = prayer::times(&shifted, DAY).unwrap();
        let line = prayer::timeline(&shifted, DAY).unwrap();
        let ev = events(&line, 0, Some(FAST));
        let at = |meal| {
            ev.iter()
                .filter(|e| e.meal == meal)
                .map(|e| e.at)
                .collect::<Vec<_>>()
        };
        assert_eq!(at(Meal::Imsak), [times[0] - 600]);
        assert_eq!(at(Meal::Suhoor), [times[0] - 600 - 1800]);
        assert_eq!(at(Meal::Iftar), [times[4]], "Maghrib is Iftar, once");
        assert!(ev.windows(2).all(|w| w[0].at <= w[1].at));
        // The mode off: the plain five prayers.
        assert!(events(&line, 0, None).iter().all(|e| e.meal == Meal::None));
        // A Fajr heads-up on Imsak's minute is left to Imsak; a different one stays.
        let same = events(&line, 10, Some(FAST));
        assert_eq!(same.iter().filter(|e| e.at == times[0] - 600).count(), 1);
        let other = events(&line, 5, Some(FAST));
        assert!(other.iter().any(|e| e.at == times[0] - 300 && e.lead == 5));
        // Iftar's heads-up is Maghrib's.
        assert!(
            other
                .iter()
                .any(|e| e.meal == Meal::Iftar && e.lead == 5 && e.at == times[4] - 300)
        );
        // No Suhoor reminder when it is Off.
        let no_suhoor = Ramadan { suhoor: 0, ..FAST };
        assert!(
            events(&line, 0, Some(no_suhoor))
                .iter()
                .all(|e| e.meal != Meal::Suhoor)
        );
    }

    #[test]
    fn ramadan_words_and_media_rules() {
        let e = |meal, lead| Event {
            at: 0,
            prayer: Prayer::Maghrib,
            lead,
            meal,
        };
        assert_eq!(notice(e(Meal::Suhoor, 30)), "Suhoor in 30 min.");
        assert_eq!(notice(e(Meal::Imsak, 0)), "Imsak now. Fast begins.");
        assert_eq!(notice(e(Meal::Iftar, 10)), "Iftar in 10 min.");
        assert_eq!(notice(e(Meal::Iftar, 0)), "Iftar now. Enjoy your meal.");
        assert!(pauses_media(true, e(Meal::Iftar, 0), true));
        assert!(!pauses_media(true, e(Meal::Imsak, 0), true));
        assert!(!pauses_media(true, e(Meal::Suhoor, 30), true));
        // Iftar's own sound (Silent too) is for the Iftar moment; the heads-up keeps the prayer sound.
        // The first-day nudge: day 1 only, once per Hijri year.
        assert_eq!(first_day(Some((1, 1448)), 1447), Some(1448));
        assert_eq!(first_day(Some((1, 1448)), 1448), None);
        assert_eq!(first_day(Some((2, 1448)), 0), None);
        assert_eq!(first_day(None, 0), None);
        assert!(FIRST_DAY_LINE.split_whitespace().count() <= 7);
        assert_eq!(sound_for(e(Meal::Iftar, 0), "-", "p.mp3"), "-");
        assert_eq!(sound_for(e(Meal::Iftar, 10), "-", "p.mp3"), "p.mp3");
        assert_eq!(sound_for(e(Meal::Iftar, 0), "", "p.mp3"), "p.mp3");
        assert_eq!(sound_for(e(Meal::None, 0), "i.mp3", "p.mp3"), "p.mp3");
    }

    #[test]
    fn the_mode_gate_follows_the_setting_and_the_hijri_month() {
        assert!(ramadan_on(0, Some(9)) && !ramadan_on(0, Some(8)) && !ramadan_on(0, None));
        assert!(ramadan_on(RAMADAN_ALWAYS, Some(3)) && ramadan_on(RAMADAN_ALWAYS, None));
        assert!(!ramadan_on(RAMADAN_NEVER, Some(9)));
        assert_eq!(hijri_fields("9 Ramadan 1448 AH"), Some((9, 9, 1448)));
        assert_eq!(hijri_fields("29 Jumada II 1448 AH"), Some((29, 6, 1448)));
        assert_eq!(hijri_fields("1 Dhu al-Qi'dah 1448 AH"), Some((1, 11, 1448)));
        assert_eq!(hijri_fields("x"), None);
        let month = |raw| hijri_text(raw).and_then(|t| hijri_fields(&t)).map(|f| f.1);
        assert_eq!(month("9|9|1448"), Some(9));
        assert_eq!(
            month("\u{669}|\u{669}|\u{661}\u{664}\u{664}\u{668}"),
            Some(9)
        );
    }

    #[test]
    fn the_fasting_page_walks_the_day_states() {
        let p = cairo();
        let t = prayer::times(&p, DAY).unwrap();
        let (imsak, iftar) = (t[0] - 600, t[4]);
        let at = |secs, r: Option<Ramadan>| {
            let local = Local {
                ymd: DAY,
                secs,
                offset_min: 120,
            };
            view(Some(&p), "x", local, String::new(), &|s| format!("{s}"), r)
        };
        // Before Imsak: Imsak is next, the track is empty and the tick chip is hidden.
        let v = at(imsak - 4800, Some(FAST));
        let f = v.fast.as_ref().unwrap();
        assert_eq!((v.next.as_str(), v.secs, v.chip), ("Imsak", 4800, Some(0)));
        assert!(f.to_imsak && !f.began && f.fill == 0.0 && f.tick.is_none());
        // Fasting: Iftar is next, the fill is the elapsed share and the chip offers the tick.
        let v = at(imsak + (iftar - imsak) / 2, Some(FAST));
        let f = v.fast.as_ref().unwrap();
        assert_eq!((v.next.as_str(), v.chip), ("Iftar", Some(3)));
        assert!((f.fill - 0.5).abs() < 0.01 && f.began && f.tick == Some(false));
        // At Imsak itself the fast has begun; the last 59 s before Iftar read as now with a full track.
        assert!(at(imsak, Some(FAST)).fast.unwrap().began);
        let v = at(iftar - 59, Some(FAST));
        assert_eq!((v.secs, v.fast.as_ref().unwrap().fill), (59, 1.0));
        assert!(v.fast.as_ref().unwrap().sunset);
        assert!(!at(iftar - 60, Some(FAST)).fast.unwrap().sunset);
        // At the exact Iftar second the sun-set moment still shows; a second later it is tomorrow's Imsak.
        let v = at(iftar, Some(FAST));
        let f = v.fast.as_ref().unwrap();
        assert_eq!((v.next.as_str(), v.secs, f.fill), ("Iftar", 0, 1.0));
        assert!(f.sunset && !f.to_imsak);
        // After Iftar: tomorrow's Imsak, empty track, the chip still shows today's state.
        let v = at(iftar + 1, Some(FAST));
        let f = v.fast.as_ref().unwrap();
        assert_eq!(v.next, "Imsak");
        assert!(v.secs > 9 * 3600 && f.fill == 0.0 && f.tick == Some(false));
        // A ticked day shows ticked and counts; the switch off hides the chip and the tally.
        let ticked = Ramadan {
            ticks: Ticks::default().toggled(1448, 9),
            ..FAST
        };
        let f = at(iftar + 1, Some(ticked)).fast.unwrap();
        assert_eq!((f.tick, f.tally), (Some(true), Some(1)));
        let off = Ramadan {
            tick: false,
            ..ticked
        };
        let f = at(iftar + 1, Some(off)).fast.unwrap();
        assert_eq!((f.tick, f.tally), (None, None));
        // Outside Ramadan (Always mode on another month) there is no day to tick.
        let other = Ramadan { date: None, ..FAST };
        let f = at(iftar + 1, Some(other)).fast.unwrap();
        assert_eq!((f.tick, f.tally), (None, None));
        // The mode off: the plain page.
        assert!(at(iftar + 1, None).fast.is_none());
    }

    #[test]
    fn the_strip_eases_only_after_it_has_appeared() {
        let strip = |fill, tick| Fasting {
            fill,
            tick,
            ..Fasting::default()
        };
        let mut fx = FastFx::default();
        fx.aim(Some(&strip(0.5, Some(false))));
        let now = Instant::now();
        assert!(
            !fx.running(now) && fx.values(now) == (0.5, 0.0),
            "first aim is at rest"
        );
        fx.aim(Some(&strip(0.5, Some(false))));
        assert!(!fx.running(now), "an unchanged strip asks for no frames");
        fx.aim(Some(&strip(0.6, Some(true))));
        assert!(
            fx.running(now) && fx.values(now).0 < 0.51,
            "a new share and the tick start from where they were"
        );
        let later = now + std::time::Duration::from_secs(2);
        assert!(!fx.running(later) && fx.values(later) == (0.6, 1.0));
        fx.aim(None);
        fx.aim(Some(&strip(0.9, None)));
        assert!(
            !fx.running(later) && fx.values(later) == (0.9, 0.0),
            "a hidden strip comes back at rest"
        );
    }

    #[test]
    fn ticks_round_trip_and_a_new_year_starts_empty() {
        let none = Ticks::default();
        let one = none.toggled(1448, 3).toggled(1448, 30);
        assert!(one.has(1448, 3) && one.has(1448, 30) && !one.has(1448, 4));
        assert_eq!(one.count(1448), 2);
        assert_eq!(
            one.toggled(1448, 3).count(1448),
            1,
            "a second press unticks"
        );
        assert!(!one.has(1449, 3) && one.count(1449) == 0);
        let next = one.toggled(1449, 1);
        assert_eq!((next.year, next.mask), (1449, 1));
    }

    #[test]
    fn hijri_text_reads_both_digit_sets_and_refuses_a_gregorian_answer() {
        assert_eq!(
            hijri_text("29|6|1448").as_deref(),
            Some("29 Jumada II 1448 AH")
        );
        assert_eq!(
            hijri_text("\u{662}\u{669}|\u{666}|\u{661}\u{664}\u{664}\u{668}").as_deref(),
            Some("29 Jumada II 1448 AH")
        );
        assert_eq!(hijri_text("12|11|2026"), None);
        assert_eq!(hijri_text("x|1|1448"), None);
        assert_eq!(hijri_text(""), None);
    }

    #[test]
    fn the_moon_follows_known_new_and_full_moons() {
        // New: 2000-01-06, 2024-04-08 (eclipse), 2026-11-09. Full: 2000-01-21 (eclipse), 2026-11-24.
        for day in [(2000, 1, 6), (2024, 4, 8), (2026, 11, 9)] {
            let m = moon(day, false);
            assert_eq!(m.name, "New moon", "{day:?}");
            assert!(m.lit < 0.05, "{day:?} {}", m.lit);
        }
        for day in [(2000, 1, 21), (2026, 11, 24)] {
            let m = moon(day, false);
            assert_eq!(m.name, "Full moon", "{day:?}");
            assert!(m.lit > 0.95, "{day:?} {}", m.lit);
        }
        // First quarter 2026-11-17: half lit, on the right in the north and on the left in the south.
        let north = moon((2026, 11, 17), false);
        assert_eq!(north.name, "First quarter");
        assert!((north.lit - 0.5).abs() < 0.15, "{}", north.lit);
        assert!(north.right && !moon((2026, 11, 17), true).right);
        assert_eq!(moon((2026, 11, 12), false).name, "Waxing crescent");
        assert_eq!(moon((2026, 11, 28), false).name, "Waning gibbous");
        assert!(!moon((2026, 11, 28), false).right);
        // The next full and new moon after a day; on the day itself, the one after it.
        assert_eq!(moon((2026, 11, 17), false).next_full, (2026, 11, 24));
        assert_eq!(moon((2026, 11, 24), false).next_new, (2026, 12, 9));
        assert_eq!(moon((2026, 11, 24), false).next_full, (2026, 12, 24));
        assert_eq!(moon((2026, 11, 24), false).pct, 100);
    }

    #[test]
    fn dates_step_by_day_and_read_short() {
        for ymd in [(1970, 1, 1), (2024, 2, 29), (2026, 12, 31), (2000, 3, 1)] {
            assert_eq!(ymd_of(day_number(ymd)), ymd);
        }
        assert_eq!(short_date((2026, 11, 24)), "Tue 24 Nov");
        assert_eq!(short_date((2026, 12, 9)), "Wed 9 Dec");
    }

    #[test]
    fn the_next_hijri_month_is_the_first_day_called_1() {
        let hijri = |ymd: Ymd| {
            Some(match ymd {
                (2026, 12, 10) => "1 Rajab 1448 AH".to_owned(),
                _ => format!("{} Jumada II 1448 AH", ymd.2 % 28 + 2),
            })
        };
        assert_eq!(
            next_month((2026, 11, 23), &hijri),
            Some(("1 Rajab".to_owned(), (2026, 12, 10)))
        );
        assert_eq!(next_month((2026, 11, 23), &|_| None), None);
        let day = moon_day((2026, 11, 23), false, &hijri);
        assert_eq!(day.hijri, "25 Jumada II 1448");
    }

    #[test]
    fn day_number_gives_the_unix_day() {
        assert_eq!(day_number((1970, 1, 1)), 0);
        assert_eq!(day_number((2026, 11, 13)) - day_number((2026, 11, 12)), 1);
        assert_eq!(day_number((2024, 3, 1)) - day_number((2024, 2, 28)), 2);
    }

    #[test]
    fn sound_files_are_found_by_extension_in_the_exe_folder_and_three_parents() {
        for ok in ["a.mp3", "B.WAV", "c.m4a", "d.Wma"] {
            assert!(is_audio(Path::new(ok)), "{ok}");
        }
        for no in ["a.txt", "mp3", "a.mp3.exe", ""] {
            assert!(!is_audio(Path::new(no)), "{no}");
        }
        let dirs = asset_dirs(Path::new(r"C:\a\b\c\d\e\roqa.exe"));
        let want: Vec<PathBuf> = [r"C:\a\b\c\d\e", r"C:\a\b\c\d", r"C:\a\b\c", r"C:\a\b"]
            .iter()
            .map(|d| Path::new(d).join("assets"))
            .collect();
        assert_eq!(dirs, want);
        assert_eq!(asset_dirs(Path::new("roqa.exe")).len(), 1);
    }

    #[test]
    fn the_default_sound_is_the_first_takbeer_file_and_silent_wins_over_it() {
        let found: Vec<String> = [
            r"C:\x\assets\adhan.mp3",
            r"C:\x\assets\Takbeer-1.mp3",
            r"C:\x\assets\takbeer2.wav",
        ]
        .map(String::from)
        .into();
        assert_eq!(default_sound(&found), Some(r"C:\x\assets\Takbeer-1.mp3"));
        assert_eq!(resolve("", &found), Some(r"C:\x\assets\Takbeer-1.mp3"));
        assert_eq!(resolve(SILENT, &found), None);
        assert_eq!(resolve(r"D:\mine.mp3", &found), Some(r"D:\mine.mp3"));
        assert_eq!(
            resolve("", &found[..1]),
            None,
            "no takbeer: a silent expansion"
        );
        assert_eq!(label(&found[0]), "adhan.mp3");
    }
}
