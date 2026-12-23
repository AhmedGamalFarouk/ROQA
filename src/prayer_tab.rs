//! The Prayer tab (features P1): pure rules around `prayer.rs`. When a reminder is due and the one wait until
//! the next, the page's ready-made text, the countdown wording, the Hijri text and which audio file plays.
//! No clock, window or file is touched here; `prayer_os.rs` supplies the facts.

use crate::motion::{self, Tween};
use crate::prayer::{self, Entry, Method, Params, Prayer, Ymd};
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
/// The Friday reminder's minutes before Dhuhr (0 is off): the Settings list.
pub const JUMUAHS: [u32; 5] = [0, 30, 45, 60, 90];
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

/// What a reminder is: a prayer (`None`), Ramadan's Suhoor heads-up, Imsak (Fajr minus the lead) and Iftar
/// (Maghrib), or one of the silent extras (`Extras`): Friday's reminder and Kahf nudge, Tahajjud, Duha, the
/// sunnah and white-day fast, Arafah and Eid (the evening before, and the morning) and the dhikr nudge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    None,
    Suhoor,
    Imsak,
    Iftar,
    Jumuah,
    Kahf,
    Tahajjud,
    Duha,
    Fast,
    White,
    Arafah,
    EidEve,
    Eid,
    Dhikr,
    /// Morning and evening adhkar: their own reminders, after Fajr and after Asr (`adhkar_times`).
    Morning,
    Evening,
}

impl Kind {
    /// The extras: no sound, never a media pause, no mascot adhan, and a plain notice that waits its turn.
    pub fn quiet(self) -> bool {
        !matches!(self, Kind::None | Kind::Suhoor | Kind::Imsak | Kind::Iftar)
    }
}

/// The Friday and Sunnah schedule of the day (`cook/design/muslim-features.md` B and D), read once per date.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extras {
    pub friday: bool,
    /// Minutes before Dhuhr of the Friday reminder; 0 is off.
    pub jumuah: u32,
    pub kahf: bool,
    pub tahajjud: bool,
    pub duha: bool,
    /// What Isha announces about tomorrow, and what sunrise announces about today (`evening`, `morning`).
    pub evening: Option<Kind>,
    pub morning: Option<Kind>,
    /// What an Isha shifted past midnight (it falls on this date's early hours) announces: today's, not tomorrow's.
    pub late: Option<Kind>,
    /// The dhikr nudge, `DHIKR_AFTER` seconds after each of the five prayers (not after Fajr or Asr while their
    /// adhkar are on: that one replaces it).
    pub dhikr: bool,
    /// The morning and evening adhkar reminders are on. They have their own deadline (`adhkar_times`), apart from
    /// the prayer reminders; here they only take the place of the nudge after Fajr and Asr.
    pub adhkar: (bool, bool),
}

/// Minutes after sunrise of the Kahf nudge and of Duha.
const KAHF_AFTER: i32 = 30 * 60;
const DUHA_AFTER: i32 = 20 * 60;
/// Duha is dropped unless it lands this long before Dhuhr.
const DUHA_BEFORE: i32 = 15 * 60;
const DHIKR_AFTER: i32 = 5 * 60;
pub const DHIKR_LINE: &str = "Time for a little dhikr.";
/// The Arabic title above its English line. The notice carries the date and list separately.
pub const MORNING_LINE: &str = "أَذْكَارُ الصَّبَاحِ\nMorning adhkar. Tap to read.";
pub const EVENING_LINE: &str = "أَذْكَارُ الْمَسَاءِ\nEvening adhkar. Tap to read.";
/// Today's morning and evening adhkar reminder seconds: `after` minutes past the day's own Fajr and Asr (the
/// timeline spans three days), each only when it lands inside today.
pub fn adhkar_times(timeline: &[Entry], after: u8) -> [Option<i32>; 2] {
    let at = |prayer| {
        timeline
            .iter()
            .filter(|e| e.prayer == prayer)
            .map(|e| e.at + i32::from(after) * 60)
            .find(|t| (0..86_400).contains(t))
    };
    [at(Prayer::Fajr), at(Prayer::Asr)]
}
/// Sunnah fasting: Mondays and Thursdays, white days (13 to 15 Hijri).
pub const FAST_DAYS: u8 = 1;
pub const FAST_WHITE: u8 = 2;

/// Whether `ymd` is a Friday (1970-01-01 was a Thursday).
pub fn friday(ymd: Ymd) -> bool {
    (day_number(ymd) + 4).rem_euclid(7) == 5
}

/// A prayer's name: Dhuhr is Jumu'ah on Friday.
pub fn prayer_name(prayer: Prayer, friday: bool) -> &'static str {
    if friday && prayer == Prayer::Dhuhr {
        "Jumu'ah"
    } else {
        prayer.name()
    }
}

/// Eid al-Fitr and Eid al-Adha.
fn is_eid((_, month, _): Hijri, day: u32) -> bool {
    (month == 10 && day == 1) || (month == 12 && day == 10)
}

/// What Isha announces for tomorrow (`hijri` is tomorrow's date, `weekday` from Sunday = 0): Arafah or Eid with
/// `eid`, else a sunnah fast per the `fast` switches, never in Ramadan, on Eid or on 11 to 13 Dhu al-Hijjah.
pub fn evening(weekday: usize, hijri: Option<Hijri>, fast: u8, eid: bool) -> Option<Kind> {
    let hijri = hijri?;
    let (day, month, _) = hijri;
    if eid && month == 12 && day == 9 {
        return Some(Kind::Arafah);
    }
    if is_eid(hijri, day) {
        return eid.then_some(Kind::EidEve);
    }
    if month == 9 || (month == 12 && (11..=13).contains(&day)) {
        return None;
    }
    if fast & FAST_WHITE != 0 && (13..=15).contains(&day) {
        Some(Kind::White)
    } else {
        (fast & FAST_DAYS != 0 && matches!(weekday, 1 | 4)).then_some(Kind::Fast)
    }
}

/// What sunrise announces today: Eid.
pub fn morning(hijri: Option<Hijri>, eid: bool) -> Option<Kind> {
    hijri.filter(|&h| eid && is_eid(h, h.0)).map(|_| Kind::Eid)
}

/// A Hijri date as (day, month number, year).
pub type Hijri = (u32, u32, u32);

/// What the Prayer page was built for (clock text, weather revision, method and Hanafi Asr, fine-tune, Ramadan mode) and what
/// the day's reminders were computed for (date, place, method and Hanafi Asr, heads-up minutes, fine-tune, Imsak and Suhoor
/// minutes): a pass is skipped while its key is unchanged.
pub type PageKey = (
    String,
    u32,
    (Method, bool),
    [i8; 6],
    Option<Ramadan>,
    Option<(u64, bool)>,
);
pub type EventsKey = (
    Local,
    i32,
    i32,
    (Method, bool),
    u32,
    [i8; 6],
    Option<(u32, u32)>,
    Extras,
);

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
    /// Seconds since today's midnight, as `prayer::Entry::at`.
    pub at: i32,
    pub prayer: Prayer,
    /// Minutes before the prayer; 0 is the prayer time itself.
    pub lead: u32,
    pub kind: Kind,
}

/// Today's reminders in time order from `prayer::timeline` (yesterday, today and tomorrow, so a shifted prayer
/// that crossed midnight is on the day it really falls): each of the five prayers, and with `lead` minutes
/// set, a heads-up before it. In Ramadan mode Maghrib is Iftar and Fajr gains Imsak and, when set, the Suhoor
/// reminder before it (a Fajr heads-up that would fall on Imsak is left to it). Kept: those from `-GRACE` (a
/// reminder just before midnight that a late wake may still announce) up to the end of today.
pub fn events(timeline: &[Entry], lead: u32, ramadan: Option<Ramadan>) -> Vec<Event> {
    let mut all = Vec::with_capacity(24);
    for &Entry {
        at: time, prayer, ..
    } in timeline.iter().filter(|e| FIVE.contains(&e.prayer))
    {
        let mut keep = |at: i32, lead: u32, kind: Kind| {
            if (-GRACE..86_400).contains(&at) {
                all.push(Event {
                    at,
                    prayer,
                    lead,
                    kind,
                });
            }
        };
        let iftar = ramadan.is_some() && prayer == Prayer::Maghrib;
        let kind = if iftar { Kind::Iftar } else { Kind::None };
        keep(time, 0, kind);
        let imsak = ramadan.filter(|_| prayer == Prayer::Fajr);
        if lead > 0 && imsak.is_none_or(|r| r.imsak != lead) {
            keep(time - lead as i32 * 60, lead, kind);
        }
        if let Some(r) = imsak {
            let at = time - r.imsak as i32 * 60;
            keep(at, 0, Kind::Imsak);
            if r.suhoor > 0 {
                keep(at - r.suhoor as i32 * 60, r.suhoor, Kind::Suhoor);
            }
        }
    }
    crate::sort::by(&mut all, |a, b| a.at.cmp(&b.at));
    all
}

/// `events` plus the extras of `x`, in time order. A prayer stays ahead of an extra at the same second (`together`).
/// Tahajjud is the last third of each night (Maghrib to the next Fajr); a night shifted past midnight, or without
/// a Fajr in the list, has none. Duha needs a Dhuhr at least `DUHA_BEFORE` after it (none near the poles).
/// Isha's evening notice is `evening` for an Isha after noon, `late` for one shifted past midnight.
pub fn schedule(timeline: &[Entry], lead: u32, ramadan: Option<Ramadan>, x: &Extras) -> Vec<Event> {
    let mut all = events(timeline, lead, ramadan);
    let mut put = |at: i32, prayer, lead, kind| {
        if (-GRACE..86_400).contains(&at) {
            all.push(Event {
                at,
                prayer,
                lead,
                kind,
            });
        }
    };
    for (
        i,
        &Entry {
            at: t, prayer: p, ..
        },
    ) in timeline.iter().enumerate()
    {
        let (morning, evening) = x.adhkar;
        let replaced = (p == Prayer::Fajr && morning) || (p == Prayer::Asr && evening);
        if x.dhikr && FIVE.contains(&p) && !replaced {
            put(t + DHIKR_AFTER, p, 0, Kind::Dhikr);
        }
        match p {
            Prayer::Dhuhr if x.friday && x.jumuah > 0 && x.jumuah != lead => {
                put(t - x.jumuah as i32 * 60, p, x.jumuah, Kind::Jumuah);
            }
            Prayer::Sunrise => {
                if x.friday && x.kahf {
                    put(t + KAHF_AFTER, p, 0, Kind::Kahf);
                }
                // That day's own Dhuhr: the list spans three days and a day has one of each, so the n-th Sunrise
                // pairs with the n-th Dhuhr, even when that Dhuhr is shifted before sunrise.
                let dhuhr = timeline
                    .iter()
                    .filter(|e| e.prayer == Prayer::Dhuhr)
                    .nth(timeline[..i].iter().filter(|e| e.prayer == p).count());
                if x.duha && dhuhr.is_some_and(|d| d.at - (t + DUHA_AFTER) >= DUHA_BEFORE) {
                    put(t + DUHA_AFTER, p, 0, Kind::Duha);
                }
                if let Some(kind) = x.morning {
                    put(t, p, 0, kind);
                }
            }
            Prayer::Maghrib if x.tahajjud => {
                let next = timeline
                    .iter()
                    .find(|e| e.prayer == Prayer::Fajr && e.at > t);
                if let Some(&Entry { at: fajr, .. }) = next {
                    put(t + (fajr - t) * 2 / 3, Prayer::Fajr, 0, Kind::Tahajjud);
                }
            }
            Prayer::Isha => {
                if let Some(kind) = if t > 43_200 { x.evening } else { x.late } {
                    put(t, p, 0, kind);
                }
            }
            _ => {}
        }
    }
    crate::sort::by(&mut all, |a, b| a.at.cmp(&b.at));
    all
}

/// One pass of the schedule: the reminders to announce now (every due one within `GRACE` and not before the
/// last pass, in time order, a prayer ahead of an extra at its second) and the seconds until the next pass is needed: the next event or a second after midnight, when
/// the date, the UTC offset and so the times are read again. `last` is the previous pass's UTC second, so neither
/// travel nor the repeated autumn hour skips or repeats one; the first pass (none yet) announces nothing, so starting
/// the app just after a prayer is silent, and neither does the first one after the clock itself was set back.
pub fn step(events: &[Event], now: Local, last: &mut Option<i64>) -> (Vec<Event>, u32) {
    let secs = now.secs;
    let midnight = day_number(now.ymd) * 86_400 - i64::from(now.offset_min) * 60;
    let utc = |secs: i32| midnight + i64::from(secs);
    let seen = last.filter(|&seen| utc(secs) >= seen - i64::from(GRACE));
    let fire = events
        .iter()
        .filter(|e| {
            seen.is_some_and(|seen| utc(e.at) > seen) && e.at <= secs && secs - e.at <= GRACE
        })
        .copied()
        .collect();
    *last = Some(seen.map_or(utc(secs), |seen| seen.max(utc(secs))));
    let next = events
        .iter()
        .find(|e| e.at > secs)
        .map_or(i32::MAX, |e| e.at);
    let wait = next.min(86_400 + 1).saturating_sub(secs).max(1);
    (fire, wait as u32)
}

/// Whether a due reminder pauses the media: the switch is on, it is the prayer itself (not the heads-up, Suhoor,
/// Imsak or an extra) and something is playing.
pub fn pauses_media(on: bool, e: Event, playing: bool) -> bool {
    on && e.lead == 0 && playing && e.kind != Kind::Imsak && !e.kind.quiet()
}

/// The Hijri year to nudge about: today is day 1 of Ramadan (`date` as (day, year)) and that year was not told yet.
/// The calendar can differ by a day from the local sighting, so the line is soft.
pub fn first_day(date: Option<(u32, u32)>, told: u32) -> Option<u32> {
    date.filter(|&(day, year)| day == 1 && year != told)
        .map(|(_, year)| year)
}

pub const FIRST_DAY_LINE: &str = "Ramadan may begin today. Mubarak.";

/// The sound setting a due reminder plays: Iftar's own (when one is chosen) at the Iftar moment only, else the
/// prayer's own (`own`, in Fajr to Isha order; empty is the prayer sound); the heads-up and the rest use `prayer`.
pub fn sound_for<'a>(e: Event, iftar: &'a str, own: &'a [String; 5], prayer: &'a str) -> &'a str {
    if e.kind.quiet() {
        SILENT
    } else if e.kind == Kind::Iftar && e.lead == 0 && !iftar.is_empty() {
        iftar
    } else {
        let mine = FIVE
            .iter()
            .position(|&p| p == e.prayer)
            .filter(|_| e.lead == 0);
        mine.map(|i| own[i].as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(prayer)
    }
}

/// The notice text: "Time for Asr." at the time, "Asr in 10 min." for a heads-up (Dhuhr is Jumu'ah on a
/// `friday`); Ramadan's own lines for Suhoor, Imsak and Iftar, and one line for each extra.
pub fn notice(e: Event, friday: bool) -> String {
    let name = prayer_name(e.prayer, friday);
    // An Isha shifted past midnight belongs to the date it now lands on: its "tomorrow" is today.
    let day = if e.prayer == Prayer::Isha && e.at <= 43_200 {
        "today"
    } else {
        "tomorrow"
    };
    match (e.kind, e.lead) {
        (Kind::Jumuah, lead) => format!("Jumu'ah in {lead} min."),
        (Kind::Kahf, _) => "Friday. Surah al-Kahf today.".into(),
        (Kind::Tahajjud, _) => "Last third of the night.".into(),
        (Kind::Duha, _) => "Duha time has begun.".into(),
        (Kind::Fast, _) if day == "today" => "Today is a sunnah fast.".into(),
        (Kind::Fast, _) => "Tomorrow is a sunnah fast.".into(),
        (Kind::White, _) => format!("White day fast {day}."),
        (Kind::Arafah, _) => format!("Arafah is {day}. Fast if able."),
        (Kind::EidEve, _) => format!("Eid {day}, insha'Allah."),
        (Kind::Eid, _) => "Eid mubarak. Prayer after sunrise.".into(),
        (Kind::Dhikr, _) => DHIKR_LINE.into(),
        (Kind::Morning, _) => MORNING_LINE.into(),
        (Kind::Evening, _) => EVENING_LINE.into(),
        (Kind::None, 0) if name == "Jumu'ah" => "Jumu'ah now.".into(),
        (Kind::Suhoor, lead) => format!("Suhoor in {lead} min."),
        (Kind::Imsak, _) => "Imsak now. Fast begins.".into(),
        (Kind::Iftar, 0) => "Iftar now. Enjoy your meal.".into(),
        (Kind::Iftar, lead) => format!("Iftar in {lead} min."),
        (_, 0) => format!("Time for {name}."),
        (_, lead) => format!("{name} in {lead} min."),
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

/// The closed notch's line (`Settings::pill_prayer`): "Fajr 5:15", or "Asr in 24 min" within the last hour. Beside it
/// its widest form, so the pill keeps one width while the minutes count down.
pub fn pill_line(view: &View) -> Option<[String; 2]> {
    if view.message.is_some() || view.next.is_empty() {
        return None;
    }
    let soon = view.secs.div_ceil(60) < 60;
    let tail = if soon { &view.left } else { &view.at };
    let widest = if soon {
        "in 00 min".to_owned()
    } else {
        tail.replace(|c: char| c.is_ascii_digit(), "0")
    };
    Some([
        format!("{} {tail}", view.next),
        format!("{} {widest}", view.next),
    ])
}

/// The message while the first location lookup runs (the dock card captions it `Loading...`).
pub const FINDING: &str = "Finding your location…";

pub struct Row {
    pub name: &'static str,
    pub time: String,
    pub current: bool,
    /// Prayer tracking's mark for the chip; none with tracking off.
    pub mark: Option<crate::tracking::Mark>,
}

/// A clock time and its half-day word ("5:15 AM", or "AM 5:15" where the locale writes it first). A time with
/// digits at both ends ("17 h 15") has no such word.
pub fn split_half(at: &str) -> (&str, &str) {
    let word = |part: &str| !part.chars().any(char::is_numeric);
    // From the first space for a word after the time, so a two-word one ("p. m.") stays whole.
    if let Some((time, half)) = at.split_once(' ').filter(|(_, half)| word(half)) {
        (time, half)
    } else if let Some((half, time)) = at.rsplit_once(' ').filter(|(half, _)| word(half)) {
        (time, half)
    } else {
        (at, "")
    }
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
    /// The share of the wait from the time before to the next one that has passed, 0 to 1.
    pub passed: f32,
    /// The chip (an index into `rows`) the next target sits under: Fajr for Imsak, Maghrib for Iftar.
    pub chip: Option<usize>,
    /// Ramadan mode: the fasting strip in place of the sun arc.
    pub fast: Option<Fasting>,
    /// Prayer tracking (on): the five windows, today's day number and this week's tally (prayed, owed). Off: none.
    pub tracking: Option<(crate::tracking::Windows, i64, (u32, u32))>,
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

/// The popup facts for `ymd` (see `MoonDay`); `hijri` is `prayer_os::hijri`, `offset` as `moon` takes it.
pub fn moon_day(
    ymd: Ymd,
    south: bool,
    hijri: &dyn Fn(Ymd) -> Option<String>,
    offset: &dyn Fn(i64) -> i32,
) -> MoonDay {
    MoonDay {
        ymd,
        south,
        moon: moon(ymd, south, offset),
        hijri: hijri(ymd)
            .map(|text| text.trim_end_matches(" AH").to_owned())
            .unwrap_or_default(),
        month: next_month(ymd, hijri),
    }
}

/// The mean synodic month in days, and the mean new moon of 2000-01-06 in days since 1970-01-01.
const MONTH: f64 = 29.530_588_861;
const NEW: f64 = 10_962.597_66;

/// The Unix second of the new moon `k` months after `NEW`, or of the full moon with `k` at a half: Meeus,
/// "Astronomical Algorithms", chapter 49, its largest terms (within 10 minutes this century).
fn phase_at(k: f64) -> i64 {
    let sin = |degrees: f64| degrees.to_radians().sin();
    let sun = 2.5534 + 29.105_356_7 * k;
    let moon = 201.5643 + 385.816_935_28 * k;
    let node = 160.7108 + 390.670_502_84 * k;
    let days = NEW + MONTH * k - 0.4067 * sin(moon)
        + 0.1727 * sin(sun)
        + 0.0161 * sin(2.0 * moon)
        + 0.0104 * sin(2.0 * node)
        + 0.0074 * sin(moon - sun)
        - 0.0051 * sin(moon + sun);
    (days * 86_400.0) as i64
}

/// The moon at local noon of `ymd` from the mean synodic month (within a day of the true phase), and the local dates
/// of the next phases, by the zone's `offset` from UTC in minutes at a Unix second.
/// South of the equator the same moon is seen upside down, so the lit limb swaps sides.
pub fn moon(ymd: Ymd, south: bool, offset: &dyn Fn(i64) -> i32) -> Moon {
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
    let months = (today as f64 + 0.5 - NEW) / MONTH;
    let age = months.rem_euclid(1.0);
    // The first day after today with the phase `at` (today itself counts as done). A true phase is within a day of
    // the mean one, so it is one of the next few.
    let next = |at: f64| {
        let day = |ahead| {
            let due = phase_at(months.floor() + at + f64::from(ahead));
            (due + 60 * i64::from(offset(due))).div_euclid(86_400)
        };
        let after = (0..3).map(day).find(|&day| day > today);
        ymd_of(after.unwrap_or(today))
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
    track: Option<(&crate::tracking::History, bool)>,
) -> View {
    let none = |message: &'static str| View {
        message: Some(message),
        ..View::default()
    };
    let Some(params) = params else {
        return none(message);
    };
    let line = prayer::timeline(params, local.ymd).unwrap_or_default();
    let own = |p: Prayer| line.iter().find(|e| e.day == 0 && e.prayer == p);
    let today: Vec<Entry> = FIVE.iter().filter_map(|&p| own(p).copied()).collect();
    let &[fajr, dhuhr, asr, maghrib, isha] = today.as_slice() else {
        return none("No prayer times for this place today");
    };
    // The current prayer is the latest started; before Fajr it is still last night's Isha.
    // (A shifted Isha that passed midnight is still last night's current prayer, so the neighbour days count.)
    let current = line
        .iter()
        .rev()
        .find(|e| e.at <= local.secs && FIVE.contains(&e.prayer))
        .and_then(|e| FIVE.iter().position(|&p| p == e.prayer))
        .unwrap_or(FIVE.len() - 1);
    let Some(&next) = line.iter().find(|e| e.at > local.secs) else {
        return none("No prayer times for this place today");
    };
    // Ramadan mode: the hero counts down to the next Imsak or Iftar instead.
    let friday = friday(local.ymd);
    let (mut next, mut next_name) = (next, prayer_name(next.prayer, friday));
    let mut fast = None;
    if let Some(r) = ramadan {
        let before = |fajr: Entry| Entry {
            at: fajr.at - r.imsak as i32 * 60,
            clock: fajr.clock - r.imsak as i32 * 60,
            ..fajr
        };
        let imsak = before(fajr);
        let target = line
            .iter()
            .filter_map(|&e| match e.prayer {
                Prayer::Fajr => Some((before(e), "Imsak")),
                Prayer::Maghrib => Some((e, "Iftar")),
                _ => None,
            })
            // Iftar stays the target at its own second (the sun-set moment) until it has passed.
            .filter(|(e, name)| e.at > local.secs || (e.at == local.secs && *name == "Iftar"))
            .min_by_key(|(e, _)| e.at);
        if let Some((entry, name)) = target {
            (next, next_name) = (entry, name);
            let left = entry.at - local.secs;
            let to_imsak = name == "Imsak";
            let began = local.secs >= imsak.at;
            let sunset = !to_imsak && left < 60;
            let fill = if to_imsak {
                0.0
            } else if sunset {
                1.0
            } else {
                ((local.secs - imsak.at) as f32 / (entry.at - imsak.at).max(1) as f32)
                    .clamp(0.0, 1.0)
            };
            let day = r.tick.then_some(r.date).flatten();
            let ticked = day.is_some_and(|(day, year)| r.ticks.has(year, day));
            fast = Some(Fasting {
                imsak: label(imsak.clock),
                iftar: label(maghrib.clock),
                fill,
                began,
                to_imsak,
                sunset,
                tick: day.filter(|_| began || ticked).map(|_| ticked),
                tally: day.map(|(_, year)| r.ticks.count(year)),
            });
        }
    }
    let day = day_number(local.ymd);
    let windows = track.and_then(|(days, sunday)| {
        Some((days, sunday, crate::tracking::slots(&line, local.secs)?))
    });
    let left = (next.at - local.secs) as u32;
    let short = countdown(left);
    let passed = line
        .iter()
        .rev()
        .find(|e| e.at <= local.secs)
        .map_or(0.0, |before| {
            let wait = (next.at - before.at).max(1) as f32;
            ((local.secs - before.at) as f32 / wait).clamp(0.0, 1.0)
        });
    View {
        message: None,
        action: crate::weather::Action::None,
        next: next_name.to_owned(),
        left: short,
        secs: left,
        at: label(next.clock),
        hijri,
        sun: sun([fajr, dhuhr, asr, maghrib, isha].map(|e| e.at), local.secs),
        passed,
        chip: FIVE.iter().position(|&p| p == next.prayer),
        fast,
        tracking: windows.map(|(days, sunday, slots)| {
            let clock = crate::tracking::Clock::new(day, Some(&slots), local.secs);
            let (from, to) = crate::tracking::week(day, sunday);
            let week = days.total(from, to, &clock);
            (slots, day, (week.prayed(), week.due()))
        }),
        rows: today
            .iter()
            .enumerate()
            .map(|(i, e)| Row {
                name: prayer_name(e.prayer, friday),
                time: label(e.clock),
                current: i == current,
                mark: windows.map(|(days, _, slots)| {
                    let slot = slots[i];
                    crate::tracking::mark(slot, local.secs, days.get(day + slot.day, i))
                }),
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

/// The short takbir the owner or a release adds as `takbeer-short.*` in the assets folder.
fn is_short_takbir(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("takbeer-short")
}

/// The list text of a file: its name, or "Takbeer (short)" for the short takbir.
pub fn label(path: &str) -> &str {
    let name = file_name(path);
    if is_short_takbir(name) {
        "Takbeer (short)"
    } else {
        name
    }
}

/// Whether a chosen sound is not used: its file is gone, or it is on a network share (a stat or a play there can
/// stall the host with no time bound, so it is never touched).
pub fn missing(path: &str) -> bool {
    crate::shelf_os::is_network(path) || !Path::new(path).is_file()
}

/// The first file named `takbeer*` that is not the short takbir; with only the short one installed, that one.
pub fn default_sound(found: &[String]) -> Option<&str> {
    let mut takbeers = found
        .iter()
        .map(String::as_str)
        .filter(|p| file_name(p).to_ascii_lowercase().starts_with("takbeer"));
    let first = takbeers.clone().next();
    takbeers.find(|p| !is_short_takbir(file_name(p))).or(first)
}

/// The file to play for a stored `setting`: none when silent, the default when empty, else that path.
pub fn resolve<'a>(setting: &'a str, found: &'a [String]) -> Option<&'a str> {
    match setting {
        SILENT => None,
        "" => default_sound(found),
        path => Some(path),
    }
}

/// The files to try for a stored `setting`, in order: the chosen one unless it is `missing`, then the default. None
/// when silent.
pub fn to_try<'a>(setting: &'a str, found: &'a [String]) -> Vec<&'a str> {
    let default = (setting != SILENT).then(|| default_sound(found)).flatten();
    let mut paths: Vec<&str> = resolve(setting, found)
        .filter(|path| !missing(path))
        .into_iter()
        .chain(default)
        .collect();
    paths.dedup();
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_half_day_word_is_the_end_without_digits() {
        assert_eq!(split_half("5:15 AM"), ("5:15", "AM"));
        assert_eq!(split_half("AM 5:15"), ("5:15", "AM"));
        assert_eq!(split_half("5:15 p. m."), ("5:15", "p. m."));
        assert_eq!(split_half("p. m. 5:15"), ("5:15", "p. m."));
        assert_eq!(split_half("5:15"), ("5:15", ""));
        assert_eq!(split_half("17 h 15"), ("17 h 15", ""));
    }
    use crate::prayer::Method;

    /// The old one-reminder view of `step`: the newest due event.
    fn newest(e: &[Event], now: (Ymd, i32), last: &mut Option<i64>) -> (Option<Event>, u32) {
        let (due, wait) = step(e, utc_day(now), last);
        (due.last().copied(), wait)
    }

    /// A moment on a clock at UTC, and the second it is.
    fn utc_day((ymd, secs): (Ymd, i32)) -> Local {
        Local {
            ymd,
            secs,
            offset_min: 0,
        }
    }
    fn utc(ymd: Ymd, secs: i32) -> i64 {
        day_number(ymd) * 86_400 + i64::from(secs)
    }

    const NO_OWN: [String; 5] = [
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ];

    const DAY: Ymd = (2026, 11, 12);

    #[test]
    fn a_network_or_absent_sound_is_missing_without_a_look_at_the_share() {
        assert!(missing(r"\\server\share\takbeer.wav"));
        assert!(missing(r"C:\no\such\folder\takbeer.wav"));
    }
    /// A day's times as the timeline `events` reads (today only).
    fn line(times: &prayer::Times) -> Vec<Entry> {
        prayer::line(&Prayer::ALL.map(|p| (times[p as usize], p)))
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
        let (fire, wait) = newest(&ev, (DAY, TIMES[0] - 100), &mut last);
        assert_eq!((fire, wait), (None, 100));
        // One second late, e.g. a coarse wake: fires.
        let (fire, wait) = newest(&ev, (DAY, TIMES[0] + 1), &mut last);
        assert_eq!(fire.map(|e| e.prayer), Some(Prayer::Fajr));
        assert_eq!(wait, (TIMES[2] - TIMES[0] - 1) as u32); // Dhuhr is next: sunrise is not a reminder
        // The same time again (a second pass): not twice.
        assert_eq!(newest(&ev, (DAY, TIMES[0] + 2), &mut last).0, None);
    }

    #[test]
    fn a_wake_long_after_an_event_is_stale_and_the_first_pass_announces_nothing() {
        let ev = events(&line(&TIMES), 0, None);
        let mut last = None;
        // First pass after start, minutes after Dhuhr: no catch-up.
        assert_eq!(newest(&ev, (DAY, TIMES[2] + 60), &mut last).0, None);
        // A resume three hours later: Asr passed a long time ago.
        assert_eq!(newest(&ev, (DAY, TIMES[3] + 3600), &mut last).0, None);
        // Within the grace after a resume it still counts.
        let mut last = Some(utc(DAY, TIMES[3] - 3600));
        assert_eq!(
            newest(&ev, (DAY, TIMES[3] + 90), &mut last)
                .0
                .map(|e| e.prayer),
            Some(Prayer::Asr)
        );
    }

    #[test]
    fn the_wait_ends_at_midnight_and_the_next_day_starts_fresh() {
        let ev = events(&line(&TIMES), 0, None);
        let mut last = None;
        let (_, wait) = newest(&ev, (DAY, TIMES[4] + 3 * 3600), &mut last);
        assert_eq!(wait, (86_401 - TIMES[4] - 3 * 3600) as u32);
        // After midnight the date differs: Fajr of the new day is not blocked by yesterday's pass.
        let tomorrow = (2026, 11, 13);
        assert_eq!(
            newest(&ev, (tomorrow, TIMES[0]), &mut last)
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
            zone: crate::prayer::fixed,
            method: Method::Egyptian,
            hanafi: false,
            ramadan: false,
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
        let ev = events(&prayer::line(&tl), 10, None);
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
        let ev = events(&prayer::line(&[(86_400 + 100, fajr)]), 5, None);
        assert_eq!(
            ev.iter().map(|e| (e.at, e.lead)).collect::<Vec<_>>(),
            [(86_200, 5)]
        );
        // A reminder at 23:59:50 fires yesterday and is not repeated by today's list holding it at -10.
        let before = [(-10, fajr)];
        let ev = events(&prayer::line(&before), 0, None);
        let mut last = Some(utc((2026, 11, 11), 86_380));
        let yesterday = events(&prayer::line(&[(86_390, fajr)]), 0, None);
        assert_eq!(
            newest(&yesterday, ((2026, 11, 11), 86_395), &mut last)
                .0
                .map(|e| e.at),
            Some(86_390)
        );
        assert_eq!(newest(&ev, ((2026, 11, 12), 5), &mut last).0, None);
        // Woken after midnight with nothing seen: 15 s late is inside the grace, so it fires once.
        let mut last = Some(utc((2026, 11, 11), 80_000));
        assert_eq!(
            newest(&ev, ((2026, 11, 12), 5), &mut last).0.map(|e| e.at),
            Some(-10)
        );
        assert_eq!(newest(&ev, ((2026, 11, 12), 6), &mut last).0, None);
        // More than two minutes late is stale and skipped.
        let mut last = Some(utc((2026, 11, 11), 80_000));
        assert_eq!(newest(&ev, ((2026, 11, 12), 200), &mut last).0, None);
    }

    #[test]
    fn a_shifted_dst_day_moves_with_its_offset_and_the_page_shows_the_wrapped_time() {
        let cairo = |offset_min| Params {
            lat: 30.0444,
            lon: 31.2357,
            utc_offset_min: offset_min,
            zone: crate::prayer::fixed,
            method: Method::Egyptian,
            hanafi: false,
            ramadan: false,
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
    fn the_closed_notch_says_the_time_then_counts_down_the_last_hour_at_one_width() {
        let line = |secs| {
            pill_line(&View {
                next: "Asr".into(),
                left: countdown(secs),
                secs,
                at: "3:12".into(),
                ..View::default()
            })
        };
        let said = |text: &str, widest: &str| Some([text.to_owned(), widest.to_owned()]);
        assert_eq!(line(2 * 3600), said("Asr 3:12", "Asr 0:00"));
        assert_eq!(line(3600), said("Asr 3:12", "Asr 0:00"));
        assert_eq!(line(59 * 60), said("Asr in 59 min", "Asr in 00 min"));
        assert_eq!(line(30), said("Asr in 1 min", "Asr in 00 min"));
        assert_eq!(pill_line(&View::default()), None);
        let finding = View {
            message: Some(FINDING),
            next: "Asr".into(),
            ..View::default()
        };
        assert_eq!(pill_line(&finding), None);
    }

    #[test]
    fn only_the_prayer_itself_pauses_media() {
        let e = Event {
            at: 0,
            prayer: Prayer::Asr,
            lead: 0,
            kind: Kind::None,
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
            kind: Kind::None,
        };
        assert_eq!(notice(e, false), "Time for Asr.");
        assert_eq!(notice(Event { lead: 10, ..e }, false), "Asr in 10 min.");
    }

    #[test]
    fn the_page_names_the_next_prayer_and_marks_the_current_one() {
        let p = Params {
            lat: 30.0444,
            lon: 31.2357,
            utc_offset_min: 120,
            zone: crate::prayer::fixed,
            method: Method::Egyptian,
            hanafi: false,
            ramadan: false,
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
                None,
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
            zone: crate::prayer::fixed,
            method: Method::Egyptian,
            hanafi: false,
            ramadan: false,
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
        let at = |kind| {
            ev.iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.at)
                .collect::<Vec<_>>()
        };
        assert_eq!(at(Kind::Imsak), [times[0] - 600]);
        assert_eq!(at(Kind::Suhoor), [times[0] - 600 - 1800]);
        assert_eq!(at(Kind::Iftar), [times[4]], "Maghrib is Iftar, once");
        assert!(ev.windows(2).all(|w| w[0].at <= w[1].at));
        // The mode off: the plain five prayers.
        assert!(events(&line, 0, None).iter().all(|e| e.kind == Kind::None));
        // A Fajr heads-up on Imsak's minute is left to Imsak; a different one stays.
        let same = events(&line, 10, Some(FAST));
        assert_eq!(same.iter().filter(|e| e.at == times[0] - 600).count(), 1);
        let other = events(&line, 5, Some(FAST));
        assert!(other.iter().any(|e| e.at == times[0] - 300 && e.lead == 5));
        // Iftar's heads-up is Maghrib's.
        assert!(
            other
                .iter()
                .any(|e| e.kind == Kind::Iftar && e.lead == 5 && e.at == times[4] - 300)
        );
        // No Suhoor reminder when it is Off.
        let no_suhoor = Ramadan { suhoor: 0, ..FAST };
        assert!(
            events(&line, 0, Some(no_suhoor))
                .iter()
                .all(|e| e.kind != Kind::Suhoor)
        );
    }

    #[test]
    fn ramadan_words_and_media_rules() {
        let e = |kind, lead| Event {
            at: 0,
            prayer: Prayer::Maghrib,
            lead,
            kind,
        };
        assert_eq!(notice(e(Kind::Suhoor, 30), false), "Suhoor in 30 min.");
        assert_eq!(notice(e(Kind::Imsak, 0), false), "Imsak now. Fast begins.");
        assert_eq!(notice(e(Kind::Iftar, 10), false), "Iftar in 10 min.");
        assert_eq!(
            notice(e(Kind::Iftar, 0), false),
            "Iftar now. Enjoy your meal."
        );
        assert!(pauses_media(true, e(Kind::Iftar, 0), true));
        assert!(!pauses_media(true, e(Kind::Imsak, 0), true));
        assert!(!pauses_media(true, e(Kind::Suhoor, 30), true));
        // Iftar's own sound (Silent too) is for the Iftar moment; the heads-up keeps the prayer sound.
        // The first-day nudge: day 1 only, once per Hijri year.
        assert_eq!(first_day(Some((1, 1448)), 1447), Some(1448));
        assert_eq!(first_day(Some((1, 1448)), 1448), None);
        assert_eq!(first_day(Some((2, 1448)), 0), None);
        assert_eq!(first_day(None, 0), None);
        assert!(FIRST_DAY_LINE.split_whitespace().count() <= 7);
        assert_eq!(sound_for(e(Kind::Iftar, 0), "-", &NO_OWN, "p.mp3"), "-");
        assert_eq!(
            sound_for(e(Kind::Iftar, 10), "-", &NO_OWN, "p.mp3"),
            "p.mp3"
        );
        assert_eq!(sound_for(e(Kind::Iftar, 0), "", &NO_OWN, "p.mp3"), "p.mp3");
        assert_eq!(
            sound_for(e(Kind::None, 0), "i.mp3", &NO_OWN, "p.mp3"),
            "p.mp3"
        );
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
            view(
                Some(&p),
                "x",
                local,
                String::new(),
                &|s| format!("{s}"),
                r,
                None,
            )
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
            let m = moon(day, false, &|_| 0);
            assert_eq!(m.name, "New moon", "{day:?}");
            assert!(m.lit < 0.05, "{day:?} {}", m.lit);
        }
        for day in [(2000, 1, 21), (2026, 11, 24)] {
            let m = moon(day, false, &|_| 0);
            assert_eq!(m.name, "Full moon", "{day:?}");
            assert!(m.lit > 0.95, "{day:?} {}", m.lit);
        }
        // First quarter 2026-11-17: half lit, on the right in the north and on the left in the south.
        let north = moon((2026, 11, 17), false, &|_| 0);
        assert_eq!(north.name, "First quarter");
        assert!((north.lit - 0.5).abs() < 0.15, "{}", north.lit);
        assert!(north.right && !moon((2026, 11, 17), true, &|_| 0).right);
        assert_eq!(moon((2026, 11, 12), false, &|_| 0).name, "Waxing crescent");
        assert_eq!(moon((2026, 11, 28), false, &|_| 0).name, "Waning gibbous");
        assert!(!moon((2026, 11, 28), false, &|_| 0).right);
        // The next full and new moon after a day; on the day itself, the one after it.
        assert_eq!(
            moon((2026, 11, 17), false, &|_| 0).next_full,
            (2026, 11, 24)
        );
        assert_eq!(moon((2026, 11, 24), false, &|_| 0).next_new, (2026, 12, 9));
        assert_eq!(
            moon((2026, 11, 24), false, &|_| 0).next_full,
            (2026, 12, 24)
        );
        assert_eq!(moon((2026, 11, 24), false, &|_| 0).pct, 100);
        // The date is the zone's own. Cairo, 2027: new 7 April 01:52 (+2), full 16 September 02:04 (+3).
        let cairo = |from, offset| moon(from, false, &move |_| offset);
        assert_eq!(cairo((2027, 4, 1), 120).next_new, (2027, 4, 7));
        assert_eq!(cairo((2027, 4, 6), 120).next_new, (2027, 4, 7));
        assert_eq!(cairo((2027, 4, 7), 120).next_new, (2027, 5, 6));
        assert_eq!(cairo((2027, 4, 1), 0).next_new, (2027, 4, 6), "in London");
        assert_eq!(cairo((2027, 9, 1), 180).next_full, (2027, 9, 16));
    }

    #[test]
    fn the_phases_fall_at_their_own_minute() {
        // Meeus' own examples: new 1977-02-18 03:37, and the total eclipses of 2024-04-08 and 2026-08-12.
        for (k, ymd, minute) in [
            (-283.0, (1977, 2, 18), 3 * 60 + 37),
            (300.0, (2024, 4, 8), 18 * 60 + 21),
            (329.0, (2026, 8, 12), 17 * 60 + 37),
            (340.5, (2027, 7, 18), 15 * 60 + 45),
        ] {
            let off = phase_at(k) / 60 - day_number(ymd) * 1440 - minute;
            assert!(off.abs() <= 10, "{ymd:?}: {off} minutes");
        }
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
        let day = moon_day((2026, 11, 23), false, &hijri, &|_| 0);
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

    #[test]
    fn the_chosen_sound_is_tried_before_the_default_and_silent_tries_nothing() {
        let here = |name: &str| format!(r"{}\assets\{name}", env!("CARGO_MANIFEST_DIR"));
        let (default, mine) = (here("takbeer1.mp3"), here("takbeer2.mp3"));
        let found = [default.clone(), mine.clone()];
        assert_eq!(to_try("", &found), [default.as_str()]);
        assert_eq!(to_try(&default, &found), [default.as_str()], "once");
        assert_eq!(to_try(&mine, &found), [mine.as_str(), default.as_str()]);
        assert_eq!(to_try(r"C:\gone.mp3", &found), [default.as_str()]);
        assert!(to_try(SILENT, &found).is_empty());
        assert!(to_try("", &[]).is_empty(), "nothing: the host chimes");
    }

    const FRIDAY: Ymd = (2026, 11, 13);

    fn extras() -> Extras {
        Extras {
            friday: true,
            jumuah: 45,
            kahf: true,
            ..Extras::default()
        }
    }

    #[test]
    fn friday_is_found_from_the_date_and_names_dhuhr_jumuah() {
        assert!(friday(FRIDAY) && !friday(DAY) && !friday((2026, 11, 14)));
        assert_eq!(prayer_name(Prayer::Dhuhr, true), "Jumu'ah");
        assert_eq!(prayer_name(Prayer::Dhuhr, false), "Dhuhr");
        assert_eq!(prayer_name(Prayer::Asr, true), "Asr");
        let e = Event {
            at: 0,
            prayer: Prayer::Dhuhr,
            lead: 0,
            kind: Kind::None,
        };
        assert_eq!(notice(e, true), "Jumu'ah now.");
        assert_eq!(notice(e, false), "Time for Dhuhr.");
        assert_eq!(notice(Event { lead: 10, ..e }, true), "Jumu'ah in 10 min.");
        // The page: the row and the countdown say Jumu'ah only on a Friday.
        let (v_fri, v_thu) = (
            view(
                Some(&cairo()),
                "",
                Local {
                    ymd: FRIDAY,
                    secs: 3600,
                    offset_min: 120,
                },
                String::new(),
                &|s| s.to_string(),
                None,
                None,
            ),
            view(
                Some(&cairo()),
                "",
                Local {
                    ymd: DAY,
                    secs: 3600,
                    offset_min: 120,
                },
                String::new(),
                &|s| s.to_string(),
                None,
                None,
            ),
        );
        assert_eq!(v_fri.rows[1].name, "Jumu'ah");
        assert_eq!(v_thu.rows[1].name, "Dhuhr");
    }

    #[test]
    fn the_friday_reminder_and_kahf_nudge_exist_once_on_fridays_only() {
        let times = prayer::times(&cairo(), FRIDAY).unwrap();
        let line = prayer::timeline(&cairo(), FRIDAY).unwrap();
        let at = |ev: &[Event], kind| {
            ev.iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.at)
                .collect::<Vec<_>>()
        };
        let ev = schedule(&line, 0, None, &extras());
        assert_eq!(at(&ev, Kind::Jumuah), [times[2] - 45 * 60]);
        assert_eq!(at(&ev, Kind::Kahf), [times[1] + 1800]);
        assert!(ev.windows(2).all(|w| w[0].at <= w[1].at));
        // Another day: neither.
        let thu = schedule(
            &line,
            0,
            None,
            &Extras {
                friday: false,
                ..extras()
            },
        );
        assert!(at(&thu, Kind::Jumuah).is_empty() && at(&thu, Kind::Kahf).is_empty());
        // Off: neither; the Kahf nudge has its own switch.
        let off = schedule(
            &line,
            0,
            None,
            &Extras {
                jumuah: 0,
                kahf: false,
                ..extras()
            },
        );
        assert!(off.iter().all(|e| e.kind == Kind::None));
        // A heads-up of the same lead is the one event, not two.
        let same = schedule(
            &line,
            15,
            None,
            &Extras {
                jumuah: 15,
                ..extras()
            },
        );
        assert_eq!(same.iter().filter(|e| e.at == times[2] - 900).count(), 1);
        // Silent, and it never pauses media.
        let jumuah = ev.iter().find(|e| e.kind == Kind::Jumuah).copied().unwrap();
        assert_eq!(sound_for(jumuah, "i.mp3", &NO_OWN, "p.mp3"), SILENT);
        assert!(!pauses_media(true, Event { lead: 0, ..jumuah }, true));
        assert_eq!(notice(jumuah, true), "Jumu'ah in 45 min.");
    }

    #[test]
    fn the_dhikr_nudge_follows_each_prayer_by_five_minutes_and_never_sunrise() {
        let line = prayer::timeline(&cairo(), DAY).unwrap();
        let on = Extras {
            dhikr: true,
            ..Extras::default()
        };
        let nudges: Vec<_> = schedule(&line, 0, None, &on)
            .into_iter()
            .filter(|e| e.kind == Kind::Dhikr)
            .collect();
        assert_eq!(nudges.len(), 5, "five a day");
        let times = prayer::times(&cairo(), DAY).unwrap();
        for p in FIVE {
            let want = times[p as usize] + 300;
            assert!(
                nudges.iter().any(|e| e.at == want && e.prayer == p),
                "{p:?}"
            );
        }
        assert!(
            nudges
                .iter()
                .all(|e| e.prayer != Prayer::Sunrise && e.kind.quiet())
        );
        assert_eq!(sound_for(nudges[0], "i.mp3", &NO_OWN, "p.mp3"), SILENT);
        assert_eq!(notice(nudges[0], false), DHIKR_LINE);
        assert!(
            schedule(&line, 0, None, &Extras::default())
                .iter()
                .all(|e| e.kind != Kind::Dhikr)
        );
    }

    #[test]
    fn the_adhkar_follow_fajr_and_asr_on_their_own_and_replace_only_their_nudge() {
        let line = prayer::timeline(&cairo(), DAY).unwrap();
        let times = prayer::times(&cairo(), DAY).unwrap();
        let kinds = |x: &Extras| -> Vec<Event> {
            schedule(&line, 0, None, x)
                .into_iter()
                .filter(|e| matches!(e.kind, Kind::Morning | Kind::Evening | Kind::Dhikr))
                .collect()
        };
        let both = Extras {
            dhikr: true,
            adhkar: (true, true),
            ..Extras::default()
        };
        let all = kinds(&both);
        assert!(
            all.iter().all(|e| e.kind == Kind::Dhikr),
            "the adhkar are not prayer reminders"
        );
        let nudged: Vec<_> = all.iter().map(|e| e.prayer).collect();
        assert_eq!(
            nudged,
            [Prayer::Dhuhr, Prayer::Maghrib, Prayer::Isha],
            "the generic nudge is gone after Fajr and Asr only"
        );
        let morning_only = kinds(&Extras {
            adhkar: (true, false),
            dhikr: true,
            ..Extras::default()
        });
        assert!(
            morning_only
                .iter()
                .any(|e| e.kind == Kind::Dhikr && e.prayer == Prayer::Asr)
        );
        assert!(kinds(&Extras::default()).is_empty());
        // Their own times: today's Fajr and Asr plus the chosen minutes.
        let [morning, evening] = adhkar_times(&line, 20);
        assert_eq!(morning, Some(times[Prayer::Fajr as usize] + 1200));
        assert_eq!(evening, Some(times[Prayer::Asr as usize] + 1200));
        assert_eq!(
            adhkar_times(&line, 45)[1],
            Some(times[Prayer::Asr as usize] + 2700)
        );
        assert_eq!(adhkar_times(&[], 20), [None, None]);
        let at = |kind| Event {
            at: 0,
            prayer: Prayer::Fajr,
            lead: 0,
            kind,
        };
        assert_eq!(notice(at(Kind::Morning), false), MORNING_LINE);
        assert_eq!(notice(at(Kind::Evening), false), EVENING_LINE);
        assert!(at(Kind::Morning).kind.quiet());
        assert_eq!(
            sound_for(at(Kind::Morning), "i.mp3", &NO_OWN, "p.mp3"),
            SILENT
        );
    }

    #[test]
    fn each_prayer_plays_its_own_sound_then_the_shared_one_and_iftar_wins() {
        let mut own = NO_OWN;
        own[1] = "dhuhr.mp3".into();
        own[3] = SILENT.into();
        let at = |prayer, lead, kind| Event {
            at: 0,
            prayer,
            lead,
            kind,
        };
        assert_eq!(
            sound_for(at(Prayer::Dhuhr, 0, Kind::None), "", &own, "all.mp3"),
            "dhuhr.mp3"
        );
        assert_eq!(
            sound_for(at(Prayer::Fajr, 0, Kind::None), "", &own, "all.mp3"),
            "all.mp3",
            "no own sound"
        );
        assert_eq!(
            sound_for(at(Prayer::Dhuhr, 10, Kind::None), "", &own, "all.mp3"),
            "all.mp3",
            "heads-up"
        );
        assert_eq!(
            sound_for(at(Prayer::Maghrib, 0, Kind::None), "", &own, "all.mp3"),
            SILENT
        );
        assert_eq!(
            sound_for(
                at(Prayer::Maghrib, 0, Kind::Iftar),
                "i.mp3",
                &own,
                "all.mp3"
            ),
            "i.mp3"
        );
        assert_eq!(
            sound_for(at(Prayer::Maghrib, 0, Kind::Iftar), "", &own, "all.mp3"),
            SILENT,
            "own beats shared"
        );
    }

    #[test]
    fn the_short_takbir_has_its_own_name_and_is_only_the_default_when_alone() {
        let found: Vec<String> = ["a/takbeer-short.mp3", "a/takbeer.mp3", "a/other.wav"]
            .map(String::from)
            .into();
        assert_eq!(label(&found[0]), "Takbeer (short)");
        assert_eq!(label(&found[1]), "takbeer.mp3");
        assert_eq!(default_sound(&found), Some(found[1].as_str()));
        assert_eq!(
            default_sound(&found[..1]),
            Some(found[0].as_str()),
            "alone it is the fallback"
        );
        assert_eq!(resolve("", &found[..1]), Some(found[0].as_str()));
        // Absent from the folders it is simply not listed: nothing to resolve, nothing to break.
        assert_eq!(default_sound(&found[2..]), None);
    }

    #[test]
    fn tracking_marks_ride_on_the_chips_only_while_it_is_on() {
        let local = |secs| Local {
            ymd: DAY,
            secs,
            offset_min: 120,
        };
        let times = prayer::times(&cairo(), DAY).unwrap();
        let today = day_number(DAY);
        let mut days = crate::tracking::History::default();
        days.start(today);
        days.set(today, 0, crate::tracking::State::OnTime);
        let build = |secs, track| {
            view(
                Some(&cairo()),
                "x",
                local(secs),
                String::new(),
                &|s| s.to_string(),
                None,
                track,
            )
        };
        let off = build(times[2] + 60, None);
        assert!(off.rows.iter().all(|r| r.mark.is_none()) && off.tracking.is_none());
        use crate::tracking::Mark;
        let v = build(times[2] + 60, Some((&days, false)));
        let marks: Vec<_> = v.rows.iter().map(|r| r.mark.unwrap()).collect();
        assert_eq!(
            marks,
            [
                Mark::Done,
                Mark::Open,
                Mark::Later,
                Mark::Later,
                Mark::Later
            ]
        );
        // Tracking began today: only today's recorded Fajr is owed so far (Dhuhr is still open).
        assert_eq!(v.tracking.unwrap().2, (1, 1));
        // Dhuhr's window ended with nothing recorded: not recorded, never inferred missed, and now owed.
        let later = build(times[3] + 60, Some((&days, false)));
        assert_eq!(later.rows[1].mark, Some(Mark::Unrecorded));
        assert_eq!(later.rows[2].mark, Some(Mark::Open));
        assert_eq!(later.tracking.unwrap().2, (1, 2));
        // Fajr's window closes at sunrise.
        let mut none = crate::tracking::History::default();
        none.start(today);
        let morning = build(times[1] + 60, Some((&none, false)));
        assert_eq!(morning.rows[0].mark, Some(Mark::Unrecorded));
        assert_eq!(later.rows[2].mark, Some(Mark::Open));
    }

    #[test]
    fn tahajjud_is_the_last_third_of_the_night_and_duha_follows_sunrise() {
        let line = prayer::timeline(&cairo(), DAY).unwrap();
        let x = Extras {
            tahajjud: true,
            duha: true,
            ..Extras::default()
        };
        let ev = schedule(&line, 0, None, &x);
        let night = |p| {
            line.iter()
                .filter(|e| e.prayer == p)
                .map(|e| e.at)
                .collect::<Vec<_>>()
        };
        let (maghrib, fajr) = (night(Prayer::Maghrib), night(Prayer::Fajr));
        // Last night (yesterday's Maghrib to today's Fajr): two thirds in, which falls early today.
        let want = maghrib[0] + (fajr[1] - maghrib[0]) * 2 / 3;
        let tahajjud: Vec<_> = ev.iter().filter(|e| e.kind == Kind::Tahajjud).collect();
        assert_eq!(tahajjud.len(), 1, "tonight's third falls after midnight");
        assert_eq!(tahajjud[0].at, want);
        assert!((0..fajr[1]).contains(&want));
        let times = prayer::times(&cairo(), DAY).unwrap();
        let duha: Vec<_> = ev
            .iter()
            .filter(|e| e.kind == Kind::Duha)
            .map(|e| e.at)
            .collect();
        assert_eq!(duha, [times[1] + 1200]);
        // Off by default.
        assert!(
            schedule(&line, 0, None, &Extras::default())
                .iter()
                .all(|e| e.kind == Kind::None)
        );
        // No Fajr after a Maghrib (a polar line): no Tahajjud, no panic.
        let only: Vec<_> = line
            .iter()
            .copied()
            .filter(|e| e.prayer != Prayer::Fajr)
            .collect();
        assert!(
            schedule(&only, 0, None, &x)
                .iter()
                .all(|e| e.kind != Kind::Tahajjud)
        );
        assert_eq!(notice(*tahajjud[0], false), "Last third of the night.");
        assert_eq!(
            notice(
                Event {
                    kind: Kind::Duha,
                    ..*tahajjud[0]
                },
                false
            ),
            "Duha time has begun."
        );
    }

    #[test]
    fn the_evening_notice_follows_tomorrows_weekday_and_hijri_date() {
        const MON: usize = 1;
        const TUE: usize = 2;
        const THU: usize = 4;
        let both = FAST_DAYS | FAST_WHITE;
        // Monday and Thursday; White days win when both fit; each switch is its own.
        assert_eq!(
            evening(MON, Some((10, 7, 1448)), FAST_DAYS, true),
            Some(Kind::Fast)
        );
        assert_eq!(
            evening(THU, Some((10, 7, 1448)), both, true),
            Some(Kind::Fast)
        );
        assert_eq!(evening(TUE, Some((10, 7, 1448)), both, true), None);
        assert_eq!(
            evening(MON, Some((14, 7, 1448)), both, true),
            Some(Kind::White)
        );
        assert_eq!(
            evening(TUE, Some((13, 7, 1448)), FAST_WHITE, true),
            Some(Kind::White)
        );
        assert_eq!(evening(TUE, Some((12, 7, 1448)), FAST_WHITE, true), None);
        assert_eq!(evening(TUE, Some((16, 7, 1448)), FAST_WHITE, true), None);
        assert_eq!(
            evening(MON, Some((14, 7, 1448)), FAST_DAYS, true),
            Some(Kind::Fast)
        );
        assert_eq!(evening(MON, Some((10, 7, 1448)), 0, true), None);
        // Never in Ramadan, on Eid or on 11 to 13 Dhu al-Hijjah.
        assert_eq!(evening(MON, Some((10, 9, 1448)), both, true), None);
        assert_eq!(evening(MON, Some((1, 10, 1448)), both, false), None);
        assert_eq!(evening(MON, Some((10, 12, 1448)), both, false), None);
        for day in 11..=13 {
            assert_eq!(
                evening(MON, Some((day, 12, 1448)), both, true),
                None,
                "{day}"
            );
        }
        // Eid and Arafah notices: month ends of 29 and 30 days both give 1 Shawwal; they follow their switch.
        assert_eq!(
            evening(MON, Some((1, 10, 1448)), both, true),
            Some(Kind::EidEve)
        );
        assert_eq!(
            evening(TUE, Some((10, 12, 1448)), 0, true),
            Some(Kind::EidEve)
        );
        assert_eq!(
            evening(MON, Some((9, 12, 1448)), both, true),
            Some(Kind::Arafah)
        );
        assert_eq!(evening(MON, Some((9, 12, 1448)), 0, false), None);
        assert_eq!(
            evening(MON, None, both, true),
            None,
            "no Hijri date, no notice"
        );
        // The morning of Eid.
        assert_eq!(morning(Some((1, 10, 1448)), true), Some(Kind::Eid));
        assert_eq!(morning(Some((10, 12, 1448)), true), Some(Kind::Eid));
        assert_eq!(morning(Some((10, 12, 1448)), false), None);
        assert_eq!(morning(Some((9, 12, 1448)), true), None);
    }

    #[test]
    fn evening_and_morning_notices_fire_once_a_day_and_wait_for_the_prayer_at_isha() {
        let times = prayer::times(&cairo(), DAY).unwrap();
        let line = prayer::timeline(&cairo(), DAY).unwrap();
        let x = Extras {
            evening: Some(Kind::White),
            morning: Some(Kind::Eid),
            ..Extras::default()
        };
        let ev = schedule(&line, 0, None, &x);
        let at = |kind| {
            ev.iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.at)
                .collect::<Vec<_>>()
        };
        assert_eq!(at(Kind::White), [times[5]], "Isha, today's only");
        assert_eq!(at(Kind::Eid), [times[1]], "sunrise");
        // Isha and its notice are due together: one pass announces both, the prayer first.
        let mut last = Some(utc(DAY, times[5] - 5));
        let (both, _) = step(&ev, utc_day((DAY, times[5])), &mut last);
        assert_eq!(
            both.iter().map(|e| (e.kind, e.prayer)).collect::<Vec<_>>(),
            [(Kind::None, Prayer::Isha), (Kind::White, Prayer::Isha)]
        );
        // The next pass has nothing.
        assert!(
            step(&ev, utc_day((DAY, times[5] + 1)), &mut last)
                .0
                .is_empty()
        );
        assert_eq!(notice(both[1], false), "White day fast tomorrow.");
        assert_eq!(
            notice(
                Event {
                    kind: Kind::Eid,
                    ..both[1]
                },
                false
            ),
            "Eid mubarak. Prayer after sunrise."
        );
        assert_eq!(
            notice(
                Event {
                    kind: Kind::EidEve,
                    ..both[1]
                },
                false
            ),
            "Eid tomorrow, insha'Allah."
        );
        assert_eq!(
            notice(
                Event {
                    kind: Kind::Arafah,
                    ..both[1]
                },
                false
            ),
            "Arafah is tomorrow. Fast if able."
        );
        assert_eq!(
            notice(
                Event {
                    kind: Kind::Fast,
                    ..both[1]
                },
                false
            ),
            "Tomorrow is a sunnah fast."
        );
    }

    fn ev(at: i32, prayer: Prayer, kind: Kind) -> Event {
        Event {
            at,
            prayer,
            lead: 0,
            kind,
        }
    }

    #[test]
    fn a_late_wake_fires_every_due_event_in_order_and_a_restart_none() {
        let list = [
            ev(43_200, Prayer::Dhuhr, Kind::None),
            ev(43_230, Prayer::Sunrise, Kind::Kahf),
            ev(43_300, Prayer::Asr, Kind::None),
        ];
        let mut last = Some(utc(DAY, 43_100));
        let (due, wait) = step(&list, utc_day((DAY, 43_231)), &mut last);
        assert_eq!(due, list[..2], "Dhuhr then Kahf, nothing replaced");
        assert_eq!(wait, 69);
        assert!(step(&list, utc_day((DAY, 43_232)), &mut last).0.is_empty());
        // A restart has no baseline: it announces nothing.
        assert!(step(&list, utc_day((DAY, 43_231)), &mut None).0.is_empty());
        // A wake across midnight still gets the pre-midnight event and the new day's first, in order.
        let across = [
            ev(-10, Prayer::Isha, Kind::Fast),
            ev(5, Prayer::Fajr, Kind::None),
        ];
        let mut last = Some(utc((2026, 11, 11), 86_000));
        let (due, _) = step(&across, utc_day(((2026, 11, 12), 20)), &mut last);
        assert_eq!(due, across);
    }

    #[test]
    fn a_clock_set_back_neither_silences_nor_repeats_a_prayer() {
        let at = |secs, offset_min| Local {
            ymd: DAY,
            secs,
            offset_min,
        };
        let asr = [ev(14 * 3600 + 1200, Prayer::Asr, Kind::None)];
        // Cairo at 20:00, then New York at 13:01: Asr there is still ahead and fires once.
        let mut last = None;
        step(&[], at(20 * 3600, 120), &mut last);
        let (due, wait) = step(&asr, at(13 * 3600 + 60, -300), &mut last);
        assert_eq!((due.len(), wait), (0, 79 * 60));
        assert_eq!(step(&asr, at(asr[0].at, -300), &mut last).0, asr);
        assert!(step(&asr, at(asr[0].at + 1, -300), &mut last).0.is_empty());
        // The autumn hour comes twice: what fired at 02:30 is an hour behind at the second 02:30.
        let fajr = |at| [ev(at, Prayer::Fajr, Kind::None)];
        let mut last = Some(utc(DAY, 0) - 7200);
        assert_eq!(step(&fajr(9000), at(9000, 120), &mut last).0.len(), 1);
        assert!(step(&fajr(5400), at(9000, 60), &mut last).0.is_empty());
        // The clock itself a few seconds back repeats nothing; an hour back it starts again, silent at first.
        let mut last = Some(utc(DAY, asr[0].at));
        assert!(step(&asr, at(asr[0].at - 5, 0), &mut last).0.is_empty());
        assert!(step(&asr, at(asr[0].at + 5, 0), &mut last).0.is_empty());
        assert!(step(&asr, at(asr[0].at - 3600, 0), &mut last).0.is_empty());
        assert_eq!(step(&asr, at(asr[0].at, 0), &mut last).0, asr);
    }

    #[test]
    fn the_page_counts_real_time_and_names_the_clocks_time_over_a_change() {
        // Cairo, 23 April 2026, 23:00: the clock goes from 24:00 to 01:00.
        fn zone(utc: i64, _: i32) -> i32 {
            120 + 60 * i32::from(utc >= 1_776_981_600)
        }
        let p = Params { zone, ..cairo() };
        let local = Local {
            ymd: (2026, 4, 23),
            secs: 23 * 3600,
            offset_min: 120,
        };
        let page = view(
            Some(&p),
            "x",
            local,
            String::new(),
            &|s| s.rem_euclid(86_400).to_string(),
            None,
            None,
        );
        let summer = Params {
            utc_offset_min: 180,
            ..p
        };
        let fajr = prayer::times(&summer, (2026, 4, 24)).unwrap()[0];
        assert_eq!((page.next.as_str(), &page.at), ("Fajr", &fajr.to_string()));
        assert_eq!(page.secs as i32, fajr, "an hour of night less to wait");
    }

    #[test]
    fn duha_needs_a_dhuhr_fifteen_minutes_after_it() {
        let x = Extras {
            duha: true,
            ..Extras::default()
        };
        let duha = |line: &[(i32, Prayer)]| {
            schedule(&prayer::line(line), 0, None, &x)
                .iter()
                .any(|e| e.kind == Kind::Duha)
        };
        // Dhuhr 251 s after Duha (lat 67.35, 2026-12-21): dropped; a normal day keeps it.
        assert!(!duha(&[(30_000, Prayer::Sunrise), (31_451, Prayer::Dhuhr)]));
        assert!(!duha(&[(30_000, Prayer::Sunrise), (31_799, Prayer::Dhuhr)]));
        assert!(duha(&[(30_000, Prayer::Sunrise), (32_100, Prayer::Dhuhr)]));
        assert!(!duha(&[(30_000, Prayer::Sunrise)]), "no Dhuhr to measure");
    }

    #[test]
    fn duha_binds_to_its_own_days_dhuhr() {
        let x = Extras {
            duha: true,
            ..Extras::default()
        };
        let duha = |line: &[(i32, Prayer)]| {
            schedule(&prayer::line(line), 0, None, &x)
                .iter()
                .filter(|e| e.kind == Kind::Duha)
                .count()
        };
        // Today's Dhuhr shifted before sunrise; tomorrow's is a day later: no Duha today.
        assert_eq!(
            duha(&[
                (28_000, Prayer::Dhuhr),
                (30_000, Prayer::Sunrise),
                (28_000 + 86_400, Prayer::Dhuhr),
            ]),
            0
        );
        // Yesterday's Dhuhr is nearer in time than today's (a far-north day): today still keeps its Duha.
        assert_eq!(
            duha(&[
                (100 - 86_400, Prayer::Sunrise),
                (50_000 - 86_400, Prayer::Dhuhr),
                (100, Prayer::Sunrise),
                (50_000, Prayer::Dhuhr),
            ]),
            1
        );
        // A normal day among its neighbours keeps its own.
        assert_eq!(
            duha(&[
                (30_000 - 86_400, Prayer::Sunrise),
                (43_000 - 86_400, Prayer::Dhuhr),
                (30_000, Prayer::Sunrise),
                (43_000, Prayer::Dhuhr),
                (43_000 + 86_400, Prayer::Dhuhr),
            ]),
            1
        );
    }

    #[test]
    fn a_late_isha_names_today_not_tomorrow() {
        let at = |at, kind| notice(ev(at, Prayer::Isha, kind), false);
        assert_eq!(at(1200, Kind::Fast), "Today is a sunnah fast.");
        assert_eq!(at(70_000, Kind::Fast), "Tomorrow is a sunnah fast.");
        assert_eq!(at(1200, Kind::White), "White day fast today.");
        assert_eq!(at(1200, Kind::Arafah), "Arafah is today. Fast if able.");
        assert_eq!(at(1200, Kind::EidEve), "Eid today, insha'Allah.");
    }

    #[test]
    fn an_isha_shifted_past_midnight_still_carries_its_evening_notice() {
        let x = Extras {
            evening: Some(Kind::Eid),
            late: Some(Kind::Fast),
            ..Extras::default()
        };
        // Yesterday's Isha 23:50 shifted to 00:20 today: today's list holds it at 1200 with the date's `late`.
        let kinds = |line: &[(i32, Prayer)]| -> Vec<(i32, Kind)> {
            schedule(&prayer::line(line), 0, None, &x)
                .iter()
                .filter(|e| e.kind != Kind::None)
                .map(|e| (e.at, e.kind))
                .collect()
        };
        assert_eq!(kinds(&[(1200, Prayer::Isha)]), [(1200, Kind::Fast)]);
        // An evening Isha still announces tomorrow's.
        assert_eq!(kinds(&[(70_000, Prayer::Isha)]), [(70_000, Kind::Eid)]);
    }
}
