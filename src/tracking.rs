//! Prayer tracking (`cook/design/muslim-features.md` G): a private, offline record of each of the five prayers by
//! local day, kept on this PC only (`store::history_path`). Numbers only, never text: three bits a prayer.
//!
//! A prayer is never marked missed because nothing was recorded: absence stays "not recorded" and only the person
//! says missed. Days before tracking began and days while it was paused count toward nothing unless something was
//! recorded on them; excused prayers and prayers still to come count toward nothing either.

use crate::prayer::{Entry, Prayer};
use std::collections::BTreeMap;

mod calendar;
pub use calendar::{Calendar, View as CalendarView, Zoom};

pub const PRAYERS: usize = 5;
pub const NAMES: [&str; PRAYERS] = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];
const FIVE: [Prayer; PRAYERS] = [
    Prayer::Fajr,
    Prayer::Dhuhr,
    Prayer::Asr,
    Prayer::Maghrib,
    Prayer::Isha,
];
/// The tracking reminder's choices: minutes before a window ends (0 is off).
pub const LEADS: [u8; 6] = [0, 5, 10, 15, 20, 30];
/// A period still running ends here.
const OPEN: i64 = i64::MAX;
/// Day numbers outside this range are junk (the year 4707 is far enough).
const LAST_DAY: i64 = 1_000_000;
/// The history file's first line.
const HEADER: &str = "roqa-prayers=1";

/// What was recorded for one prayer on one day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    None,
    OnTime,
    /// Prayed after its window ended (Qada).
    Late,
    Missed,
    /// Not owed (travel combined, menstruation, illness): counts toward nothing.
    Excused,
}

impl State {
    /// The edit menu's order: the four records, then Clear.
    pub const EDITS: [State; 5] = [
        State::OnTime,
        State::Late,
        State::Missed,
        State::Excused,
        State::None,
    ];
    fn bits(self) -> u16 {
        self as u16
    }
    fn from_bits(bits: u16) -> Option<State> {
        Some(match bits {
            0 => State::None,
            1 => State::OnTime,
            2 => State::Late,
            3 => State::Missed,
            4 => State::Excused,
            _ => return None,
        })
    }
    pub fn from_index(index: u8) -> State {
        State::from_bits(u16::from(index)).unwrap_or_default()
    }
    /// What the record says, in words (a cell's tooltip, the day view's column).
    pub fn label(self) -> &'static str {
        match self {
            State::None => "Not recorded",
            State::OnTime => "Prayed on time",
            State::Late => "Prayed late",
            State::Missed => "Missed",
            State::Excused => "Excused",
        }
    }
    /// The edit menu's words for choosing it.
    pub fn action(self) -> &'static str {
        match self {
            State::None => "Clear",
            State::Late => "Prayed late (Qada)",
            other => other.label(),
        }
    }
    pub fn prayed(self) -> bool {
        matches!(self, State::OnTime | State::Late)
    }
}

/// What a chip or a calendar cell shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    /// Its window has not begun.
    #[default]
    Later,
    Open,
    Done,
    Late,
    Missed,
    Excused,
    /// The window ended and nothing was recorded (never shown as missed).
    Unrecorded,
}

impl Mark {
    /// A record seen after its window (or on a past day).
    pub fn of(state: State) -> Mark {
        match state {
            State::None => Mark::Unrecorded,
            State::OnTime => Mark::Done,
            State::Late => Mark::Late,
            State::Missed => Mark::Missed,
            State::Excused => Mark::Excused,
        }
    }
}

/// One prayer's window in seconds from today's midnight, and the day it belongs to relative to today: 0, or -1 for a
/// prayer of last night that still runs, or is still to come, after midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub day: i64,
    pub start: i32,
    pub end: i32,
}

pub type Windows = [Slot; PRAYERS];

/// The five windows from `prayer::timeline`: Fajr to sunrise, then each prayer to the next of the five, Isha to the
/// next Fajr. The night ends at today's Fajr: until then last night's prayer still running, and any after it (an Isha
/// that begins past midnight), stand in for today's.
pub fn slots(line: &[Entry], now: i32) -> Option<Windows> {
    let own = |day, prayer| line.iter().find(|e| e.day == day && e.prayer == prayer);
    let night = now < own(0, Prayer::Fajr)?.at;
    let current = line
        .iter()
        .rev()
        .find(|e| e.at <= now && FIVE.contains(&e.prayer))
        .map_or(i32::MIN, |e| e.at);
    let mut out = [Slot {
        day: 0,
        start: 0,
        end: 0,
    }; PRAYERS];
    for (slot, prayer) in out.iter_mut().zip(FIVE) {
        let entry = own(-1, prayer)
            .filter(|e| night && e.at >= current)
            .or_else(|| own(0, prayer))?;
        // Fajr's time ends at sunrise; the others run to the next of the five.
        let end = line.iter().find(|e| {
            e.at > entry.at
                && (FIVE.contains(&e.prayer)
                    || (prayer == Prayer::Fajr && e.prayer == Prayer::Sunrise))
        })?;
        *slot = Slot {
            day: entry.day,
            start: entry.at,
            end: end.at,
        };
    }
    Some(out)
}

/// What a chip shows at `now` for a stored `state`.
pub fn mark(slot: Slot, now: i32, state: State) -> Mark {
    match state {
        State::None if now < slot.start => Mark::Later,
        State::None if now < slot.end => Mark::Open,
        state => Mark::of(state),
    }
}

/// What a click on a chip stores: anything recorded is cleared; unrecorded, inside its window it is on time, after it
/// late; before it nothing changes (None).
pub fn tap(slot: Slot, now: i32, state: State) -> Option<State> {
    match state {
        State::None if now < slot.start => None,
        State::None if now < slot.end => Some(State::OnTime),
        State::None => Some(State::Late),
        _ => Some(State::None),
    }
}

/// Where today stands for counting and editing: which of today's five have begun and which have ended, and which of
/// yesterday's are still to come or still run (after midnight, before Fajr).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub today: i64,
    pub begun: [bool; PRAYERS],
    pub ended: [bool; PRAYERS],
    pub night_later: [bool; PRAYERS],
    pub night_open: [bool; PRAYERS],
}

impl Clock {
    /// From the windows at `now` (seconds from today's midnight); without windows nothing of today has begun.
    pub fn new(today: i64, windows: Option<&Windows>, now: i32) -> Clock {
        let mut clock = Clock {
            today,
            ..Clock::default()
        };
        for (i, slot) in windows.into_iter().flatten().enumerate() {
            if slot.day == 0 {
                clock.begun[i] = now >= slot.start;
                clock.ended[i] = now >= slot.end;
            } else {
                clock.night_later[i] = now < slot.start;
                clock.night_open[i] = now < slot.end;
            }
        }
        clock
    }
    /// A prayer may be recorded once its window began: never a future day or a prayer still to come.
    pub fn begun(&self, day: i64, prayer: usize) -> bool {
        prayer < PRAYERS
            && match self.today - day {
                0 => self.begun[prayer],
                1 => !self.night_later[prayer],
                back => back > 1,
            }
    }
    /// The prayer's window is over, so it counts even when nothing was recorded.
    fn ended(&self, day: i64, prayer: usize) -> bool {
        match self.today - day {
            0 => self.ended[prayer],
            1 => !self.night_open[prayer],
            back => back > 1,
        }
    }
}

/// Counts over a span of days for one prayer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub on_time: u32,
    pub late: u32,
    pub missed: u32,
    pub excused: u32,
    pub unrecorded: u32,
}

impl Tally {
    pub fn prayed(self) -> u32 {
        self.on_time + self.late
    }
    /// The denominator: every prayer owed, recorded or not; excused and future prayers are not owed.
    pub fn due(self) -> u32 {
        self.prayed() + self.missed + self.unrecorded
    }
    /// Prayed of due, in percent; none with nothing due.
    pub fn completion(self) -> Option<u32> {
        percent(self.prayed(), self.due())
    }
    /// On time of prayed, in percent; none with nothing prayed.
    pub fn punctuality(self) -> Option<u32> {
        percent(self.on_time, self.prayed())
    }
    fn add(&mut self, other: Tally) {
        self.on_time += other.on_time;
        self.late += other.late;
        self.missed += other.missed;
        self.excused += other.excused;
        self.unrecorded += other.unrecorded;
    }
}

fn percent(part: u32, whole: u32) -> Option<u32> {
    (whole > 0).then(|| (part * 100 + whole / 2) / whole)
}

/// The record: each day's five states, and the periods tracking was on (first and last day, inclusive).
#[derive(Clone, Debug, Default)]
pub struct History {
    days: BTreeMap<i64, u16>,
    periods: Vec<(i64, i64)>,
    /// Bumped on every change, so the page knows to rebuild without comparing the record (not saved).
    rev: u64,
}

impl PartialEq for History {
    fn eq(&self, other: &History) -> bool {
        self.days == other.days && self.periods == other.periods
    }
}
impl Eq for History {}

impl History {
    pub fn rev(&self) -> u64 {
        self.rev
    }
    pub fn get(&self, day: i64, prayer: usize) -> State {
        if prayer >= PRAYERS {
            return State::None;
        }
        let bits = self.days.get(&day).map_or(0, |d| d >> (3 * prayer) & 7);
        State::from_bits(bits).unwrap_or_default()
    }
    /// Whether `prayer` on `day` may be changed: it has begun, or it already holds a record (older builds filed an Isha
    /// prayed past midnight on the new day, whose own Isha is still to come).
    pub fn editable(&self, clock: &Clock, day: i64, prayer: usize) -> bool {
        clock.begun(day, prayer) || self.get(day, prayer) != State::None
    }
    /// Stores `state` for `prayer` on `day` (None clears it); true when that changed something.
    pub fn set(&mut self, day: i64, prayer: usize, state: State) -> bool {
        if prayer >= PRAYERS || !(0..=LAST_DAY).contains(&day) || self.get(day, prayer) == state {
            return false;
        }
        let old = self.days.get(&day).copied().unwrap_or(0);
        let new = old & !(7 << (3 * prayer)) | state.bits() << (3 * prayer);
        if new == 0 {
            self.days.remove(&day);
        } else {
            self.days.insert(day, new);
        }
        self.rev += 1;
        true
    }
    /// Tracking was turned on (or found on) `today`: a period opens, joining one that ended today or yesterday.
    pub fn start(&mut self, today: i64) -> bool {
        if self.on() {
            return false;
        }
        match self.periods.last_mut() {
            Some(last) if last.1 >= today - 1 => last.1 = OPEN,
            _ => self.periods.push((today, OPEN)),
        }
        self.rev += 1;
        true
    }
    /// Tracking was paused on `today`: the open period ends today; nothing recorded is touched.
    pub fn stop(&mut self, today: i64) -> bool {
        match self.periods.last_mut() {
            Some(last) if last.1 == OPEN => {
                last.1 = today.max(last.0);
                self.rev += 1;
                true
            }
            _ => false,
        }
    }
    /// The open period follows the setting `on`: opened today, or closed today when it is held open while off (a
    /// recovered or restored record). True when that changed something.
    pub fn follow(&mut self, on: bool, today: i64) -> bool {
        if on {
            self.start(today)
        } else {
            self.stop(today)
        }
    }
    pub fn on(&self) -> bool {
        self.periods.last().is_some_and(|p| p.1 == OPEN)
    }
    /// Tracking was on during `day`.
    pub fn tracked(&self, day: i64) -> bool {
        self.periods.iter().any(|&(a, b)| (a..=b).contains(&day))
    }
    pub fn is_empty(&self) -> bool {
        self.days.is_empty() && self.periods.is_empty()
    }
    /// How many days hold a record.
    pub fn recorded_days(&self) -> usize {
        self.days.len()
    }
    /// The first day with a record or tracking on.
    pub fn first_day(&self) -> Option<i64> {
        let record = self.days.keys().next().copied();
        let period = self.periods.first().map(|p| p.0);
        record.into_iter().chain(period).min()
    }
    /// Everything recorded and every period go (the confirmed reset); tracking that was on starts again `today`.
    pub fn clear(&mut self, today: i64) {
        let on = self.on();
        self.days.clear();
        self.periods.clear();
        if on {
            self.periods.push((today, OPEN));
        }
        self.rev += 1;
    }
    /// Takes `other`'s records and periods in place of these (a restore); the revision moves on.
    pub fn replace(&mut self, other: History) {
        let rev = self.rev + 1;
        *self = other;
        self.rev = rev;
    }

    /// The five tallies over `from..=to`, counting only what `clock` says is owed.
    pub fn tally(&self, from: i64, to: i64, clock: &Clock) -> [Tally; PRAYERS] {
        let mut out = [Tally::default(); PRAYERS];
        for day in from..=to.min(clock.today) {
            let tracked = self.tracked(day);
            if !tracked && !self.days.contains_key(&day) {
                continue;
            }
            for (p, tally) in out.iter_mut().enumerate() {
                match self.get(day, p) {
                    State::OnTime => tally.on_time += 1,
                    State::Late => tally.late += 1,
                    State::Missed => tally.missed += 1,
                    State::Excused => tally.excused += 1,
                    State::None if tracked && clock.ended(day, p) => tally.unrecorded += 1,
                    State::None => {}
                }
            }
        }
        out
    }
    /// All five tallies as one.
    pub fn total(&self, from: i64, to: i64, clock: &Clock) -> Tally {
        let mut sum = Tally::default();
        self.tally(from, to, clock)
            .into_iter()
            .for_each(|t| sum.add(t));
        sum
    }
    /// Every prayer of `day` is prayed or excused (a day with nothing owed is not complete).
    fn complete(&self, day: i64) -> bool {
        let states = (0..PRAYERS).map(|p| self.get(day, p));
        states.clone().all(|s| s.prayed() || s == State::Excused)
            && states.into_iter().any(State::prayed)
    }
    /// Days in a row, up to today, with all five prayed; today counts once it is complete and never breaks it, and a day
    /// excused whole is stepped over.
    pub fn streak(&self, today: i64) -> u32 {
        let start = if self.complete(today) {
            today
        } else {
            today - 1
        };
        // Ends at the first day without a record, so never before the first one.
        (0..)
            .map(|back| start - back)
            .take_while(|&day| {
                self.complete(day) || (0..PRAYERS).all(|p| self.get(day, p) == State::Excused)
            })
            .filter(|&day| self.complete(day))
            .count() as u32
    }
    /// Days in `from..=to` with all five prayed.
    pub fn full_days(&self, from: i64, to: i64) -> u32 {
        (from..=to).filter(|&day| self.complete(day)).count() as u32
    }

    /// The file's text: the header, one `on=` line a period, one `d=day:hex` line a day with records, and `end`.
    pub fn text(&self) -> String {
        let mut out = format!("{HEADER}\n");
        for &(a, b) in &self.periods {
            if b == OPEN {
                out.push_str(&format!("on={a}-\n"));
            } else {
                out.push_str(&format!("on={a}-{b}\n"));
            }
        }
        for (day, bits) in &self.days {
            out.push_str(&format!("d={day}:{bits:04x}\n"));
        }
        out.push_str("end\n");
        out
    }
    /// Reads `text` back, strictly: any line out of place, out of range or out of order rejects the whole file.
    pub fn parse(text: &str) -> Option<History> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut out = History::default();
        let day = |s: &str| s.parse::<i64>().ok().filter(|d| (0..=LAST_DAY).contains(d));
        let mut ended = false;
        for line in lines.by_ref() {
            if line == "end" {
                ended = true;
                break;
            }
            match line.split_once('=')? {
                ("on", span) => {
                    let (a, b) = span.split_once('-')?;
                    let a = day(a)?;
                    let b = if b.is_empty() { OPEN } else { day(b)? };
                    let after = out
                        .periods
                        .last()
                        .is_none_or(|last| last.1 != OPEN && a > last.1);
                    if b < a || !after || !out.days.is_empty() {
                        return None;
                    }
                    out.periods.push((a, b));
                }
                ("d", record) => {
                    let (d, hex) = record.split_once(':')?;
                    let d = day(d)?;
                    if hex.len() != 4 || out.days.keys().next_back().is_some_and(|&last| d <= last)
                    {
                        return None;
                    }
                    let bits = u16::from_str_radix(hex, 16).ok()?;
                    let valid = bits != 0
                        && bits >> 15 == 0
                        && (0..PRAYERS).all(|p| State::from_bits(bits >> (3 * p) & 7).is_some());
                    if !valid {
                        return None;
                    }
                    out.days.insert(d, bits);
                }
                _ => return None,
            }
        }
        (ended && lines.next().is_none()).then_some(out)
    }
    /// The ticks of the seven-day record older builds kept in the store (`newest:hex,...`, two bits a prayer: 1 on
    /// time, 2 late), with tracking on from the oldest tick. Junk gives nothing.
    pub fn from_legacy(line: &str) -> History {
        let parse = || {
            let (newest, days) = line.split_once(':')?;
            let newest: i64 = newest.parse().ok()?;
            let ticks: Option<Vec<u16>> = days
                .split(',')
                .map(|d| u16::from_str_radix(d, 16).ok())
                .collect();
            let ticks = ticks.filter(|t| t.len() == 7)?;
            let mut out = History::default();
            for (back, tick) in ticks.into_iter().enumerate() {
                for p in 0..PRAYERS {
                    let state = match tick >> (2 * p) & 3 {
                        1 => State::OnTime,
                        2 => State::Late,
                        _ => continue,
                    };
                    out.set(newest - back as i64, p, state);
                }
            }
            if let Some(first) = out.first_day() {
                out.periods.push((first, OPEN));
            }
            Some(out)
        };
        parse().unwrap_or_default()
    }
}

/// The calendar week holding `day`, from Monday (or Sunday with `sunday`) to the day before the next one.
pub fn week(day: i64, sunday: bool) -> (i64, i64) {
    let from = day - (day + if sunday { 4 } else { 3 }).rem_euclid(7);
    (from, from + 6)
}

/// Gentle words about `from..=to` (at most two, most useful first): with `streaks` a run of complete days, the days
/// with all five, the change from `prev` (named `name`, as "last week"; never a reproach) and the steadiest prayer.
/// With nothing owed or excused it says how to begin.
pub fn insights(
    history: &History,
    (from, to): (i64, i64),
    prev: (i64, i64),
    clock: &Clock,
    streaks: bool,
    name: &str,
) -> Vec<String> {
    let tallies = history.tally(from, to, clock);
    let total = history.total(from, to, clock);
    let mut out = Vec::new();
    if total.due() == 0 && total.excused == 0 {
        out.push("Click a prayer to record it.".to_owned());
        return out;
    }
    let streak = history.streak(clock.today);
    if streaks && streak >= 2 && (from..=to).contains(&clock.today) {
        out.push(format!("{streak} days in a row with all five"));
    }
    match history.full_days(from, to.min(clock.today)) {
        0 => {}
        1 => out.push("All five on 1 day".to_owned()),
        n => out.push(format!("All five on {n} days")),
    }
    let now = total.completion();
    let then = history.total(prev.0, prev.1, clock).completion();
    if let (Some(now), Some(then)) = (now, then) {
        out.push(if now >= then + 5 {
            format!("Up from {then}% {name}")
        } else if now + 5 <= then {
            let mut named = name.to_owned();
            named[..1].make_ascii_uppercase();
            format!("{named}: {then}%")
        } else {
            format!("Steady with {name}")
        });
    }
    let best = (0..PRAYERS)
        .filter_map(|p| Some((tallies[p].completion()?, p)))
        .max_by_key(|&(pct, p)| (pct, std::cmp::Reverse(p)));
    let level = (0..PRAYERS)
        .filter_map(|p| tallies[p].completion())
        .all(|pct| Some(pct) == best.map(|b| b.0));
    if let Some((pct, p)) = best.filter(|_| !level) {
        out.push(format!("{} is steadiest at {pct}%", NAMES[p]));
    }
    out.truncate(2);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMES: [(i32, Prayer); 8] = [
        (-9_000, Prayer::Isha),
        (18_000, Prayer::Fajr),
        (21_600, Prayer::Sunrise),
        (43_200, Prayer::Dhuhr),
        (57_600, Prayer::Asr),
        (68_400, Prayer::Maghrib),
        (75_600, Prayer::Isha),
        (104_400, Prayer::Fajr),
    ];

    fn windows_at(now: i32) -> Windows {
        slots(&crate::prayer::line(&TIMES), now).unwrap()
    }

    fn clock_at(today: i64, now: i32) -> Clock {
        Clock::new(today, Some(&windows_at(now)), now)
    }

    #[test]
    fn fajr_ends_at_sunrise_and_the_others_at_the_next_prayer() {
        let w = windows_at(30_000);
        assert_eq!((w[0].start, w[0].end), (18_000, 21_600), "Fajr to sunrise");
        assert_eq!((w[1].start, w[1].end), (43_200, 57_600));
        assert_eq!(w[3].end, 75_600);
        // A tap after sunrise is late, not on time.
        assert_eq!(tap(w[0], 21_599, State::None), Some(State::OnTime));
        assert_eq!(tap(w[0], 21_600, State::None), Some(State::Late));
        assert_eq!(mark(w[0], 30_000, State::None), Mark::Unrecorded);
    }

    #[test]
    fn a_tap_is_on_time_inside_late_after_nothing_before_and_clears_any_record() {
        let fajr = Slot {
            day: 0,
            start: 18_000,
            end: 21_600,
        };
        assert_eq!(tap(fajr, 17_999, State::None), None);
        assert_eq!(tap(fajr, 18_000, State::None), Some(State::OnTime));
        for state in [State::OnTime, State::Late, State::Missed, State::Excused] {
            assert_eq!(tap(fajr, 50_000, state), Some(State::None), "{state:?}");
        }
        assert_eq!(mark(fajr, 10_000, State::None), Mark::Later);
        assert_eq!(mark(fajr, 20_000, State::None), Mark::Open);
        assert_eq!(
            mark(fajr, 30_000, State::None),
            Mark::Unrecorded,
            "absence is never missed"
        );
        assert_eq!(mark(fajr, 30_000, State::Missed), Mark::Missed);
        assert_eq!(mark(fajr, 0, State::Excused), Mark::Excused);
        assert_eq!(mark(fajr, 0, State::Late), Mark::Late);
    }

    #[test]
    fn isha_runs_to_fajr_across_midnight_and_belongs_to_the_night_before() {
        let evening = windows_at(80_000);
        assert_eq!(
            evening[4],
            Slot {
                day: 0,
                start: 75_600,
                end: 104_400
            }
        );
        let night = windows_at(-100);
        assert_eq!(
            night[4],
            Slot {
                day: -1,
                start: -9_000,
                end: 18_000
            }
        );
        assert_eq!(mark(night[4], -100, State::None), Mark::Open);
        // After midnight, last night's Isha is still open: not owed yet, but recordable on yesterday.
        let clock = Clock::new(100, Some(&night), 100);
        assert!(clock.night_open[4] && clock.begun(99, 4) && !clock.begun(100, 4));
        let mut h = History::default();
        h.start(99);
        assert_eq!(h.tally(99, 99, &clock)[4].due(), 0);
        let morning = clock_at(100, 20_000);
        assert_eq!(h.tally(99, 99, &morning)[4].unrecorded, 1);
    }

    #[test]
    fn nothing_in_the_future_can_be_recorded() {
        let clock = clock_at(100, 50_000); // after Dhuhr began, before Asr
        assert!(clock.begun(100, 0) && clock.begun(100, 1));
        assert!(!clock.begun(100, 2) && !clock.begun(100, 4));
        assert!(!clock.begun(101, 0), "tomorrow");
        assert!(clock.begun(42, 4), "any past day");
        assert!(!clock.begun(100, 5));
        // Without times (no place) only past days may be recorded.
        let blind = Clock::new(100, None, 50_000);
        assert!(!blind.begun(100, 0) && blind.begun(99, 0));
    }

    #[test]
    fn denominators_skip_the_future_excused_and_untracked_days() {
        let mut h = History::default();
        h.start(10);
        let clock = clock_at(12, 50_000); // day 12: Fajr ended, Dhuhr open
        h.set(10, 0, State::OnTime);
        h.set(10, 1, State::Late);
        h.set(10, 2, State::Excused);
        h.set(11, 3, State::Missed);
        // Before tracking began: only what was recorded counts.
        h.set(5, 0, State::OnTime);
        let total = h.total(0, 20, &clock);
        // Day 5: 1. Day 10: 4 owed (excused out). Day 11: 5. Day 12: Fajr only (Dhuhr open, the rest later).
        assert_eq!(total.due(), 1 + 4 + 5 + 1);
        assert_eq!(total.prayed(), 3);
        assert_eq!(total.excused, 1);
        assert_eq!(total.missed, 1);
        assert_eq!(total.unrecorded, 2 + 4 + 1);
        assert_eq!(total.completion(), Some(27));
        assert_eq!(total.punctuality(), Some(67));
        // A recorded prayer of today counts as soon as it is recorded.
        h.set(12, 1, State::OnTime);
        assert_eq!(h.total(12, 12, &clock).due(), 2);
        assert_eq!(Tally::default().completion(), None);
    }

    #[test]
    fn a_record_held_open_while_tracking_is_off_pauses_and_counts_no_later_day() {
        // An imported or recovered record still open (saved while tracking was on), read with tracking off.
        let mut h = History::parse(&History::default().text()).unwrap();
        h.start(10);
        let mut imported = History::parse(&h.text()).unwrap();
        assert!(imported.on());
        assert!(imported.follow(false, 20));
        assert!(!imported.on() && imported.tracked(20) && !imported.tracked(21));
        assert!(
            !imported.follow(false, 25),
            "already paused: nothing changes"
        );
        assert!(imported.follow(true, 30) && imported.on() && !imported.tracked(25));
        assert!(!imported.follow(true, 31), "already on");
    }

    #[test]
    fn pausing_keeps_the_record_and_its_days_count_for_nothing() {
        let mut h = History::default();
        h.start(10);
        h.set(10, 0, State::OnTime);
        assert!(h.stop(11));
        assert!(!h.on() && h.tracked(11) && !h.tracked(12));
        assert_eq!(h.get(10, 0), State::OnTime, "pause deletes nothing");
        assert!(h.start(15));
        assert!(!h.tracked(13) && h.tracked(15) && h.on());
        let clock = clock_at(16, 90_000);
        let owed: u32 = h.tally(12, 14, &clock).iter().map(|t| t.due()).sum();
        assert_eq!(owed, 0, "paused days owe nothing");
        // Paused and resumed the same or the next day: one period.
        let mut h = History::default();
        h.start(10);
        h.stop(12);
        h.start(13);
        assert_eq!(h.periods, vec![(10, OPEN)]);
    }

    #[test]
    fn clear_empties_everything_and_restarts_tracking_if_it_was_on() {
        let mut h = History::default();
        h.start(10);
        h.set(10, 0, State::OnTime);
        h.clear(20);
        assert_eq!(h.recorded_days(), 0);
        assert!(h.on() && !h.tracked(10) && h.tracked(20));
        let mut off = History::default();
        off.set(3, 1, State::Late);
        off.clear(20);
        assert!(off.is_empty());
    }

    #[test]
    fn the_file_round_trips_and_junk_is_refused_whole() {
        let mut h = History::default();
        h.start(20_000);
        h.stop(20_010);
        h.start(20_100);
        h.set(20_001, 0, State::OnTime);
        h.set(20_001, 4, State::Excused);
        h.set(20_105, 2, State::Missed);
        let text = h.text();
        assert_eq!(History::parse(&text), Some(h.clone()));
        assert!(
            text.contains("on=20100-\n") && text.contains("d=20001:4001\n"),
            "{text}"
        );
        assert_eq!(
            History::parse(&History::default().text()),
            Some(History::default())
        );
        let good = text;
        for junk in [
            String::new(),
            good.replace("roqa-prayers=1", "roqa-prayers=2"),
            good.replace("end\n", ""),
            good.clone() + "extra\n",
            good.replace("d=20001:4001", "d=20001:4005"), // 5 is no state
            good.replace("d=20001:4001", "d=20001:0000"),
            good.replace("d=20001:4001", "d=20001:401"),
            good.replace("d=20001:4001", "d=-3:4001"),
            good.replace("d=20001:4001", "d=20200:4001"), // out of order
            good.replace("on=20000-20010", "on=20010-20000"),
            good.replace("on=20100-", "on=20005-"), // overlaps
            good.replace("d=20001", "x=20001"),
        ] {
            assert_eq!(History::parse(&junk), None, "{junk}");
        }
    }

    #[test]
    fn the_seven_day_ticks_of_older_builds_carry_over() {
        // Newest 20797: Fajr on time (1) and Isha late (2 << 8); 20795: Maghrib on time.
        let line = "20797:201,000,040,000,000,000,000";
        let h = History::from_legacy(line);
        assert_eq!(h.get(20_797, 0), State::OnTime);
        assert_eq!(h.get(20_797, 4), State::Late);
        assert_eq!(h.get(20_795, 3), State::OnTime);
        assert_eq!(h.recorded_days(), 2);
        assert!(h.on() && h.tracked(20_795) && !h.tracked(20_794));
        for junk in ["", "5", "x:1,2,3,4,5,6,7", "5:1,2", "5:1,2,3,4,5,6,zz"] {
            assert!(History::from_legacy(junk).is_empty(), "{junk}");
        }
    }

    #[test]
    fn a_long_history_holds_years_and_the_new_year_is_just_the_next_day() {
        let mut h = History::default();
        let eve = crate::prayer_tab::day_number((2026, 12, 31));
        h.start(eve - 3650);
        for day in eve - 3650..=eve + 1 {
            h.set(day, (day % 5) as usize, State::OnTime);
        }
        assert_eq!(
            h.get(eve - 3650, ((eve - 3650) % 5) as usize),
            State::OnTime
        );
        assert_eq!(crate::prayer_tab::day_number((2027, 1, 1)), eve + 1);
        let text = h.text();
        assert!(
            text.len() < 64 * 1024,
            "ten years fit easily: {}",
            text.len()
        );
        assert_eq!(History::parse(&text), Some(h));
    }

    #[test]
    fn streaks_and_full_days_count_complete_days_and_excused_never_breaks_one() {
        let mut h = History::default();
        for day in 1..=4 {
            for p in 0..PRAYERS {
                h.set(
                    day,
                    p,
                    if p == 2 && day == 2 {
                        State::Excused
                    } else {
                        State::Late
                    },
                );
            }
        }
        assert_eq!(h.streak(4), 4);
        assert_eq!(h.streak(5), 4, "today, still open, never breaks it");
        assert_eq!(h.streak(6), 0);
        assert_eq!(h.full_days(1, 7), 4);
        h.set(3, 0, State::Missed);
        assert_eq!(h.streak(4), 1);
    }

    /// Paris, Muslim World League, summer time.
    fn paris(day: crate::prayer::Ymd, now: i32) -> Windows {
        let paris = crate::prayer::Params {
            lat: 48.8566,
            lon: 2.3522,
            utc_offset_min: 120,
            zone: crate::prayer::fixed,
            method: crate::prayer::Method::Mwl,
            hanafi: false,
            ramadan: false,
            shift: [0; 6],
        };
        slots(&crate::prayer::timeline(&paris, day).unwrap(), now).unwrap()
    }

    #[test]
    fn an_isha_after_midnight_belongs_to_the_evening_it_ends() {
        let isha = |day, now| paris(day, now)[4];
        // 20 June, 23:00: tonight's Isha is still to come, at about 00:10.
        let evening = isha((2026, 6, 20), 23 * 3600);
        assert_eq!(evening.day, 0);
        assert!((86_400..88_200).contains(&evening.start), "{evening:?}");
        assert_eq!(mark(evening, 23 * 3600, State::None), Mark::Later);
        // 00:05 and 00:30 on the 21st: the same Isha, now the night before's.
        for (now, want) in [(300, Mark::Later), (1800, Mark::Open)] {
            let night = isha((2026, 6, 21), now);
            assert_eq!((night.day, night.start), (-1, evening.start - 86_400));
            assert_eq!(mark(night, now, State::None), want);
        }
        // Noon on the 21st: that evening's, not the one just gone.
        assert_eq!(isha((2026, 6, 21), 43_200).day, 0);
        // 26 July begins with one Isha and ends with another: each keeps its own day.
        let (first, second) = (isha((2026, 7, 26), 600), isha((2026, 7, 26), 86_399));
        assert_eq!((first.day, second.day), (-1, 0));
        assert!(second.start - first.start > 80_000);
    }

    #[test]
    fn an_isha_still_to_come_after_midnight_is_neither_owed_nor_recordable() {
        let today = crate::prayer_tab::day_number((2026, 6, 21));
        let mut h = History::default();
        h.start(today - 1);
        let clock_at = |now| Clock::new(today, Some(&paris((2026, 6, 21), now)), now);
        let before = clock_at(300);
        assert!(!before.begun(today - 1, 4) && before.begun(today - 1, 3));
        assert_eq!(h.tally(today - 1, today - 1, &before)[4].due(), 0);
        let during = clock_at(1800);
        assert!(during.begun(today - 1, 4) && !during.begun(today, 4));
        assert_eq!(h.tally(today - 1, today - 1, &during)[4].due(), 0);
        assert_eq!(h.tally(today - 1, today - 1, &clock_at(43_200))[4].due(), 1);
    }

    /// The first night after the update: the old build filed the Isha of 20 June, prayed at 00:20, on the 21st.
    #[test]
    fn an_isha_the_old_build_filed_after_midnight_stays_and_both_days_can_be_edited() {
        let today = crate::prayer_tab::day_number((2026, 6, 21));
        let mut h = History::default();
        h.start(today - 5);
        h.set(today, 4, State::OnTime);
        let now = 1800;
        let night = paris((2026, 6, 21), now);
        let clock = Clock::new(today, Some(&night), now);
        assert_eq!(h.get(today, 4), State::OnTime, "not moved");
        let day = today + night[4].day;
        assert_eq!(tap(night[4], now, h.get(day, 4)), Some(State::OnTime));
        assert!(h.editable(&clock, day, 4) && h.editable(&clock, today, 4));
        h.set(today, 4, State::None);
        assert!(!h.editable(&clock, today, 4), "tonight's has not begun");
    }

    #[test]
    fn a_run_of_excused_days_is_stepped_over_and_not_counted() {
        let mut h = History::default();
        let mut fill = |day, state| (0..PRAYERS).for_each(|p| _ = h.set(day, p, state));
        fill(1, State::OnTime);
        (2..=6).for_each(|day| fill(day, State::Excused));
        fill(7, State::OnTime);
        assert_eq!(h.streak(7), 2);
        assert_eq!(h.streak(8), 2, "today is still open");
        for p in 0..PRAYERS {
            h.set(8, p, State::Excused);
        }
        assert_eq!(h.streak(8), 2, "an excused today adds nothing");
        assert_eq!(h.full_days(1, 8), 2);
        h.set(4, 2, State::Missed);
        assert_eq!(h.streak(8), 1);
    }

    #[test]
    fn a_week_starts_on_monday_or_sunday() {
        let sat = crate::prayer_tab::day_number((2026, 12, 19));
        let mon = crate::prayer_tab::day_number((2026, 12, 14));
        assert_eq!(week(sat, false), (mon, mon + 6));
        assert_eq!(week(sat, true), (mon - 1, mon + 5));
        assert_eq!(week(mon, false).0, mon);
        assert_eq!(
            week(mon - 1, true).0,
            mon - 1,
            "a Sunday starts its own week"
        );
    }

    #[test]
    fn insights_are_gentle_and_follow_the_numbers() {
        let mut h = History::default();
        let clock = clock_at(20, 90_000);
        assert_eq!(
            insights(&h, (14, 20), (7, 13), &clock, true, "last week"),
            ["Click a prayer to record it."]
        );
        h.start(1);
        for day in 14..=20 {
            for p in 0..PRAYERS {
                h.set(
                    day,
                    p,
                    if p == 0 && day < 17 {
                        State::Missed
                    } else {
                        State::OnTime
                    },
                );
            }
        }
        let words = insights(&h, (14, 20), (7, 13), &clock, true, "last week");
        assert_eq!(
            words,
            ["4 days in a row with all five", "All five on 4 days"]
        );
        let quiet = insights(&h, (14, 20), (7, 13), &clock, false, "last week");
        assert_eq!(quiet[0], "All five on 4 days");
        assert_eq!(quiet[1], "Up from 0% last week", "{quiet:?}");
        // Without a streak or full days, the steadiest prayer shows; a drop is said without blame.
        let mut h = History::default();
        h.start(1);
        for day in 1..=7 {
            for p in 0..PRAYERS {
                h.set(day, p, State::OnTime);
            }
        }
        for day in 8..=14 {
            h.set(day, 1, State::OnTime);
        }
        let words = insights(&h, (8, 14), (1, 7), &clock_at(30, 0), false, "last week");
        assert_eq!(words, ["Last week: 100%", "Dhuhr is steadiest at 100%"]);
    }
}
