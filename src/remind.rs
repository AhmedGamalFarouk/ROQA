//! Reminders in plain words ("in 20 min stretch", "at 17:30 call mum"): each is one wall-clock expiry that
//! the host's existing wait minimum drives, so there is no thread, timer message or polling. The expiry
//! is compared with the wall clock on every pass, which also makes a reminder come due after sleep.

use crate::store::{Pending, Store};
use std::time::Instant;

/// At most this many reminders wait at once.
pub const MAX: usize = 5;
/// How far ahead a reminder may be set, in seconds.
const LONGEST: u64 = 24 * 60 * 60;
/// The longest label kept, in characters.
const LABEL: usize = 40;
/// What a snooze waits.
pub const SNOOZE: u64 = 10 * 60;

/// "in 20 min stretch", "20m tea", "2 h call", "at 17:30 call mum": the seconds from now and the label.
/// `day_secs` is the local time of day in seconds; a clock time already past means tomorrow's.
fn parse(text: &str, day_secs: u32) -> Option<(u64, String)> {
    let mut words = text.split_whitespace().peekable();
    let delay = if words
        .next_if(|word| word.eq_ignore_ascii_case("at"))
        .is_some()
    {
        let word = words.next()?.to_ascii_lowercase();
        // "5:30pm" or "5:30 pm" (12-hour, hours 1 to 12), "17:30" (24-hour).
        let (clock, mut pm) = match (word.strip_suffix("am"), word.strip_suffix("pm")) {
            (Some(clock), _) => (clock, Some(false)),
            (_, Some(clock)) => (clock, Some(true)),
            _ => (word.as_str(), None),
        };
        pm = pm.or_else(|| {
            words
                .next_if(|word| word.eq_ignore_ascii_case("am"))
                .map(|_| false)
                .or_else(|| {
                    words
                        .next_if(|word| word.eq_ignore_ascii_case("pm"))
                        .map(|_| true)
                })
        });
        let (hours, minutes) = match clock.split_once(':') {
            Some(parts) => parts,
            None if pm.is_some() => (clock, "0"),
            None => return None,
        };
        let (mut hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
        if let Some(pm) = pm {
            if !(1..=12).contains(&hours) {
                return None;
            }
            hours = hours % 12 + if pm { 12 } else { 0 };
        }
        if hours > 23 || minutes > 59 {
            return None;
        }
        let at = hours * 3600 + minutes * 60;
        match (at + 86_400 - day_secs) % 86_400 {
            0 => 86_400,
            ahead => u64::from(ahead),
        }
    } else {
        words.next_if(|word| word.eq_ignore_ascii_case("in"));
        let word = words.next()?;
        let split = word
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(word.len());
        let amount: u64 = word[..split].parse().ok()?;
        let unit = match &word[split..] {
            "" => words.next()?,
            unit => unit,
        };
        let seconds = match unit.to_ascii_lowercase().as_str() {
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            _ => return None,
        };
        amount
            .checked_mul(seconds)
            .filter(|delay| (60..=LONGEST).contains(delay))?
    };
    let label: String = words.collect::<Vec<_>>().join(" ");
    Some((delay, label.chars().take(LABEL).collect()))
}

/// "9:00 call mum" (or "at 9pm tea") for the day `days` (at least 1) after today: the seconds from now and the
/// label. `day_secs` is the local time of day in seconds. Only a clock time; "in 20 min" is not on that day.
fn on_day(text: &str, day_secs: u32, days: u64) -> Option<(u64, String)> {
    let first = text.split_whitespace().next()?;
    let (ahead, label) = if first.eq_ignore_ascii_case("at") {
        parse(text, day_secs)?
    } else {
        parse(&format!("at {text}"), day_secs)?
    };
    // `parse` gives the next such clock time: past today's remaining seconds it is tomorrow's.
    let tomorrow = ahead >= 86_400 - u64::from(day_secs);
    (ahead + 86_400 * days)
        .checked_sub(if tomorrow { 86_400 } else { 0 })
        .map(|delay| (delay, label))
}

/// What the box's `text` asks for at the Unix second `wall`: the seconds from now and the label. `day` is the Unix day
/// it is for (none: the next such time) and `offset` the zone's offset from UTC in minutes at a Unix second.
pub fn wait(
    text: &str,
    day: Option<i64>,
    wall: u64,
    offset: impl Fn(i64) -> i32,
) -> Option<(u64, String)> {
    let local = wall as i64 + 60 * i64::from(offset(wall as i64));
    let secs = local.rem_euclid(86_400) as u32;
    let (ahead, label) = match day {
        None => parse(text, secs)?,
        Some(day) => on_day(
            text,
            secs,
            u64::try_from(day - local.div_euclid(86_400)).ok()?,
        )?,
    };
    let clock = day.is_some()
        || text
            .split_whitespace()
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("at"));
    if !clock {
        return Some((ahead, label));
    }
    let due = instant(local + ahead as i64, wall as i64, offset)?;
    Some((due.checked_sub(wall as i64)?.try_into().ok()?, label))
}

/// The Unix second after `wall` when the clock shows `local` (seconds since 1970 as the clock counts them): the first
/// of two over an autumn change, the next minute there is for one a spring change skips.
fn instant(local: i64, wall: i64, offset: impl Fn(i64) -> i32) -> Option<i64> {
    // No zone is a day from UTC, so these are the offsets on either side of a change near `local`.
    let [before, after] = [local - 86_400, local + 86_400].map(&offset);
    let at = |offset: i32| local - 60 * i64::from(offset);
    let real = |&due: &i64| due > wall && due + 60 * i64::from(offset(due)) == local;
    [at(before), at(after)]
        .into_iter()
        .filter(real)
        .min()
        .or_else(|| {
            (at(after)..=at(before))
                .step_by(60)
                .find(|&due| due > wall && offset(due) == after)
        })
}

/// The words a due reminder shows: the label with a capital, or "Reminder" when none was given.
pub fn shown(label: &str) -> String {
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Reminder".to_owned(),
    }
}

/// The day a Timer page row names before the words, none for today: "Tomorrow", else the date ("Fri 18 Dec").
pub fn day(expiry: u64, wall: u64, offset_min: i32, this_year: i32) -> Option<String> {
    let local = |secs: u64| (secs as i64 + 60 * i64::from(offset_min)).div_euclid(86_400);
    match local(expiry) - local(wall) {
        ..=0 => None,
        1 => Some("Tomorrow".to_owned()),
        _ => Some(crate::widgets::date_label(local(expiry), true, this_year)),
    }
}

/// A Timer page row's words: the day when it is not today, then the label.
pub fn row(label: &str, expiry: u64, wall: u64, offset_min: i32, this_year: i32) -> String {
    match day(expiry, wall, offset_min, this_year) {
        Some(day) => format!("{day} · {}", shown(label)),
        None => shown(label),
    }
}

/// The reminders waiting, soonest first, as `(expiry, label)` with the expiry in Unix seconds.
#[derive(Debug, Default)]
pub struct Reminders {
    list: Vec<(u64, String)>,
}

impl Reminders {
    pub fn from_store(store: &Store) -> Self {
        let mut list: Vec<_> = store.reminders.iter().take(MAX).cloned().collect();
        crate::sort::by(&mut list, |a, b| a.0.cmp(&b.0));
        Self { list }
    }

    /// Sets a reminder `delay` seconds from `wall`; false when `MAX` already wait.
    pub fn add(&mut self, wall: u64, delay: u64, label: String) -> bool {
        if self.list.len() >= MAX {
            return false;
        }
        self.list.push((wall.saturating_add(delay), label));
        crate::sort::by(&mut self.list, |a, b| a.0.cmp(&b.0));
        true
    }

    /// The reminders waiting as `(expiry, label)`, soonest first.
    pub fn waiting(&self) -> &[(u64, String)] {
        &self.list
    }

    /// Drops this waiting reminder; false when it no longer waits.
    pub fn cancel(&mut self, reminder: &(u64, String)) -> bool {
        self.list
            .iter()
            .position(|waiting| waiting == reminder)
            .map(|index| self.list.remove(index))
            .is_some()
    }

    /// The soonest reminder whose time has come, removed. One at a time, so each gets its own notice.
    pub fn take_due(&mut self, wall: u64) -> Option<String> {
        (self.list.first()?.0 <= wall).then(|| self.list.remove(0).1)
    }

    /// Seconds until the soonest one; `None` with nothing waiting, so the host adds no deadline.
    pub fn wait_secs(&self, wall: u64) -> Option<u64> {
        self.list
            .first()
            .map(|(expiry, _)| expiry.saturating_sub(wall))
    }

    /// Mirrors the list into the store, marking it dirty only when it changed.
    pub fn write_to(&self, store: &mut Store, pending: &mut Pending, now: Instant) {
        if store.reminders != self.list {
            store.reminders.clone_from(&self.list);
            pending.mark(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: u32 = 12 * 3600;

    #[test]
    fn plain_words_give_a_delay_and_a_label() {
        for (text, delay, label) in [
            ("in 20 min stretch", 1200, "stretch"),
            ("20m tea", 1200, "tea"),
            ("In 2 h call mum", 7200, "call mum"),
            ("1hr", 3600, ""),
            ("10 minutes  bake  bread", 600, "bake bread"),
            ("at 17:30 call mum", 5 * 3600 + 1800, "call mum"),
            ("at 9:05 walk", 21 * 3600 + 300, "walk"),
            ("at 12:00 lunch", 86_400, "lunch"),
            ("at 5:30 pm call mum", 5 * 3600 + 1800, "call mum"),
            ("at 5:30PM tea", 5 * 3600 + 1800, "tea"),
            ("at 5pm tea", 5 * 3600, "tea"),
            ("at 12:30 pm lunch", 1800, "lunch"),
            ("at 12:00 am bed", 12 * 3600, "bed"),
            ("at 9:05 am walk", 21 * 3600 + 300, "walk"),
        ] {
            assert_eq!(
                parse(text, NOON),
                Some((delay, label.to_owned())),
                "{text:?}"
            );
        }
    }

    #[test]
    fn nonsense_and_out_of_range_are_refused() {
        for bad in [
            "",
            "in",
            "tea",
            "in tea",
            "0m tea",
            "25h x",
            "1441m x",
            "20 days x",
            "at",
            "at 25:00 x",
            "at 12:60 x",
            "at noon x",
            "at 13:00 pm x",
            "at 0:30 am x",
            "at 5 x",
            "-5m x",
            "5.5m x",
        ] {
            assert_eq!(parse(bad, NOON), None, "{bad:?}");
        }
        assert_eq!(
            parse(&format!("5m {}", "x".repeat(99)), NOON)
                .unwrap()
                .1
                .len(),
            LABEL
        );
    }

    #[test]
    fn a_day_ahead_takes_a_clock_time_on_that_day() {
        let day = 86_400;
        // At noon, two days ahead: a later clock, an earlier one, 12-hour, and with "at" typed.
        assert_eq!(
            on_day("17:00 tea", NOON, 2),
            Some((2 * day + 5 * 3600, "tea".into()))
        );
        assert_eq!(
            on_day("9:00 call mum", NOON, 2),
            Some((2 * day - 3 * 3600, "call mum".into()))
        );
        assert_eq!(
            on_day("9pm walk", NOON, 1),
            Some((day + 9 * 3600, "walk".into()))
        );
        assert_eq!(
            on_day("at 12:00 lunch", NOON, 1),
            Some((day, "lunch".into()))
        );
        assert_eq!(on_day("in 20 min stretch", NOON, 1), None);
        assert_eq!(on_day("20m tea", NOON, 1), None);
        assert_eq!(on_day("", NOON, 1), None);
    }

    /// The Unix second of a UTC date and time.
    fn utc(ymd: crate::prayer::Ymd, hour: i64, minute: i64) -> u64 {
        (crate::prayer_tab::day_number(ymd) * 86_400 + hour * 3600 + minute * 60) as u64
    }

    #[test]
    fn a_clock_time_keeps_its_hour_over_a_clock_change() {
        let day = crate::prayer_tab::day_number;
        let hour = 3600;
        // Cairo, 2027: +3 from 30 April 00:00 (29 April 22:00 UTC) to 28 October 24:00 (21:00 UTC).
        let cairo = |at: i64| {
            let summer = utc((2027, 4, 29), 22, 0)..utc((2027, 10, 28), 21, 0);
            if summer.contains(&(at as u64)) {
                180
            } else {
                120
            }
        };
        let autumn = utc((2027, 10, 28), 17, 0); // 28 October 20:00
        assert_eq!(
            wait("9:00 call mum", Some(day((2027, 10, 30))), autumn, cairo),
            Some((38 * hour, "call mum".into()))
        );
        let spring = utc((2027, 4, 29), 18, 0); // 29 April 20:00
        assert_eq!(
            wait("9:00 call mum", Some(day((2027, 4, 30))), spring, cairo),
            Some((12 * hour, "call mum".into()))
        );
        // The plain box's clock time too; a delay stays a delay.
        assert_eq!(
            wait("At 9:00 tea", None, spring, cairo).unwrap().0,
            12 * hour
        );
        assert_eq!(
            wait("in 13 h tea", None, spring, cairo).unwrap().0,
            13 * hour
        );
        // 28 October 23:30 comes twice: the first, or the second once the first has passed.
        let secs = |text, from| wait(text, None, from, cairo).unwrap().0;
        assert_eq!(secs("at 23:30 x", autumn), 3 * hour + hour / 2);
        assert_eq!(secs("at 23:30 x", utc((2027, 10, 28), 21, 10)), 20 * 60);
        // 30 April 00:30 never comes: 01:00 does, at the change.
        assert_eq!(secs("at 0:30 x", spring), 4 * hour);
        // A day already past, or a time already past today.
        let past = |text, ymd| wait(text, Some(day(ymd)), spring, cairo);
        assert_eq!(past("21:00 x", (2027, 4, 28)), None);
        assert_eq!(past("19:00 x", (2027, 4, 29)), None);
        assert_eq!(past("21:00 x", (2027, 4, 29)).unwrap().0, hour);
        // A place that skipped a whole day (Samoa, 30 December 2011): the day after begins.
        let samoa = |at: i64| {
            let west = (at as u64) < utc((2011, 12, 30), 10, 0);
            if west { -600 } else { 840 }
        };
        let from = utc((2011, 12, 30), 9, 0); // 29 December 23:00
        let skipped = wait("9:00 x", Some(day((2011, 12, 30))), from, samoa);
        assert_eq!(skipped.unwrap().0, hour);
    }

    #[test]
    fn the_labels_read_with_a_capital() {
        assert_eq!(shown("call mum"), "Call mum");
        assert_eq!(shown(""), "Reminder");
    }

    #[test]
    fn reminders_come_due_one_at_a_time_and_survive_the_store() {
        let mut list = Reminders::default();
        assert_eq!(list.wait_secs(100), None);
        assert!(list.add(100, 600, "tea".into()) && list.add(100, 60, "stretch".into()));
        assert_eq!(list.wait_secs(100), Some(60));
        assert_eq!(list.take_due(159), None);
        assert_eq!(list.take_due(160).as_deref(), Some("stretch"));
        assert_eq!(list.take_due(1000).as_deref(), Some("tea"));
        assert_eq!(list.take_due(1000), None);
        for n in 0..MAX {
            assert!(list.add(0, 60, format!("r{n}")));
        }
        assert!(!list.add(0, 60, "one more".into()));
        let mut store = Store::default();
        list.write_to(&mut store, &mut Pending::default(), Instant::now());
        assert_eq!(Reminders::from_store(&store).wait_secs(0), Some(60));
        assert_eq!(store.reminders.len(), MAX);
    }

    #[test]
    fn a_cancel_takes_the_reminder_that_was_pressed_even_after_another_came_due() {
        let mut list = Reminders::default();
        for (delay, label) in [(300, "c"), (100, "a"), (200, "b")] {
            list.add(0, delay, label.into());
        }
        let labels = |list: &Reminders| -> Vec<String> {
            list.waiting()
                .iter()
                .map(|(_, label)| label.clone())
                .collect()
        };
        assert_eq!(labels(&list), ["a", "b", "c"], "soonest first");
        let pressed = list.waiting()[1].clone();
        assert_eq!(list.take_due(100).as_deref(), Some("a"), "the rows move up");
        assert!(list.cancel(&pressed));
        assert_eq!(labels(&list), ["c"]);
        assert!(!list.cancel(&pressed), "it no longer waits");
        assert_eq!(list.wait_secs(0), Some(300));
    }

    #[test]
    fn a_row_names_its_day_unless_it_is_today() {
        // 2026-12-14 (a Monday) 10:00 UTC, in a +2 h zone: 12:00 local.
        let wall = crate::prayer_tab::day_number((2026, 12, 14)) as u64 * 86_400 + 10 * 3600;
        assert_eq!(row("call mum", wall + 3600, wall, 120, 2026), "Call mum");
        // 23:30 local is still today; 00:30 local is tomorrow though still the 14th in UTC.
        assert_eq!(day(wall + 11 * 3600 + 1800, wall, 120, 2026), None);
        let tomorrow = row("call mum", wall + 12 * 3600 + 1800, wall, 120, 2026);
        assert_eq!(tomorrow, "Tomorrow · Call mum");
        let later = row("", wall + 4 * 86_400, wall, 120, 2026);
        assert_eq!(later, "Fri 18 Dec · Reminder");
        for text in [tomorrow, later] {
            assert!(
                text.split_whitespace().count() <= 7 && !text.contains('!'),
                "{text}"
            );
        }
    }
}
