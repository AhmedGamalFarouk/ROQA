//! Reminders in plain words ("in 20 min stretch", "call mum at 5pm", read by `words`): each is one wall-clock expiry that
//! the host's existing wait minimum drives, so there is no thread, timer message or polling. The expiry
//! is compared with the wall clock on every pass, which also makes a reminder come due after sleep.

use crate::store::{Pending, Store};
use std::time::Instant;

mod words;
pub use words::length;

/// At most this many reminders wait at once.
pub const MAX: usize = 5;
/// What a snooze waits.
pub const SNOOZE: u64 = 10 * 60;

/// What the box's `text` asks for at the Unix second `wall`: the seconds from now and the label. `day` is the Unix day
/// it is for (none: the next such time) and `offset` the zone's offset from UTC in minutes at a Unix second.
pub fn wait(
    text: &str,
    day: Option<i64>,
    wall: u64,
    offset: impl Fn(i64) -> i32,
) -> Option<(u64, String)> {
    let (when, label) = words::read(text)?;
    if let Some(delay) = when.delay {
        // "in 20 min" is not on the day the box was opened for.
        return day.is_none().then_some((delay, label));
    }
    let local = wall as i64 + 60 * i64::from(offset(wall as i64));
    let due = instant(when.next(local, day)?, wall as i64, offset)?;
    Some((due.checked_sub(wall as i64)?.try_into().ok()?, label))
}

/// What the box says under words it understands: when they will ring, or a timer ends (`verb`). `day` and `clock` are
/// the moment's.
pub fn comes(verb: &str, ahead: u64, day: Option<String>, clock: &str) -> String {
    match day {
        _ if ahead < 60 => format!("{verb} in {ahead} sec."),
        None => format!("{verb} at {clock}."),
        Some(day) if day == "Tomorrow" => format!("{verb} tomorrow at {clock}."),
        Some(day) => format!("{verb} {day} at {clock}."),
    }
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
            wait("At 9 am tea", None, spring, cairo).unwrap().0,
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
    fn a_clock_time_already_past_here_is_tomorrows() {
        // 14 December 21:30 UTC is 23:30 here, and 15 December 01:00 UTC is 20:00 on the 14th in New York.
        for (text, wall, offset, minutes) in [
            ("at 22:00 x", utc((2026, 12, 14), 21, 30), 120, 22 * 60 + 30),
            ("at 23:45 x", utc((2026, 12, 14), 21, 30), 120, 15),
            ("at 19:00 x", utc((2026, 12, 15), 1, 0), -300, 23 * 60),
            (
                "tomorrow at 9 am x",
                utc((2026, 12, 15), 1, 0),
                -300,
                13 * 60,
            ),
        ] {
            let (ahead, _) = wait(text, None, wall, |_| offset).unwrap();
            assert_eq!(ahead, minutes * 60, "{text}");
        }
    }

    #[test]
    fn the_box_says_when_the_words_will_ring() {
        let day = |day: &str| Some(day.to_owned());
        for (said, words) in [
            (comes("Rings", 45, None, "5:00 pm"), "Rings in 45 sec."),
            (comes("Rings", 60, None, "5:00 pm"), "Rings at 5:00 pm."),
            (comes("Ends", 1200, None, "5:00 pm"), "Ends at 5:00 pm."),
            (
                comes("Rings", 70_000, day("Tomorrow"), "9:00 am"),
                "Rings tomorrow at 9:00 am.",
            ),
            (
                comes("Rings", 200_000, day("Fri 25 Dec"), "9:00 am"),
                "Rings Fri 25 Dec at 9:00 am.",
            ),
        ] {
            assert_eq!(said, words);
            assert!(said.split_whitespace().count() <= 7, "{said}");
        }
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
