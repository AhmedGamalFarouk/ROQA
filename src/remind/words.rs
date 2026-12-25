//! What a reminder's words say: when to ring ("in 20 min", "at 5pm", "tomorrow at 9", "on friday") at the start or the
//! end of the line, and the rest of it, the label. Pure reading; `remind.rs` turns it into a moment.

/// The longest label kept, in characters.
const LABEL: usize = 40;
const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;
/// How far ahead an amount of time may reach, in seconds.
const LONGEST: f64 = 366.0 * DAY as f64;
/// When a day named without a time rings.
const MORNING: i64 = 9 * HOUR;
const WEEK: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// A time of day in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clock {
    Exact(i64),
    /// An hour from 1 to 11 with no am or pm: this one or the one 12 hours later.
    Either(i64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Day {
    Today,
    Tomorrow,
    /// So many days on, at this time of day unless a clock time is said too ("in 2 days").
    In(i64),
    /// The next such day of the week, from 0 for Monday.
    Week(i64),
}

/// One thing the words say about when.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    Delay(u64),
    Clock(Clock),
    Day(Day),
}

/// All they say about when: an amount of time, or a clock time, a day or both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct When {
    pub(super) delay: Option<u64>,
    clock: Option<Clock>,
    day: Option<Day>,
}

impl When {
    /// Adds a piece that goes with what was said before; false for one that does not.
    fn add(&mut self, piece: Piece) -> bool {
        match piece {
            _ if self.delay.is_some() => return false,
            Piece::Delay(secs) if *self == Self::default() => self.delay = Some(secs),
            Piece::Clock(clock) if self.clock.is_none() => self.clock = Some(clock),
            Piece::Day(day) if self.day.is_none() => self.day = Some(day),
            _ => return false,
        }
        true
    }

    /// The first moment after `local` that the clock time and day fit, both in seconds since 1970 as the clock counts
    /// them. `on` is the day the box was opened for; a day in the words comes before it.
    pub(super) fn next(self, local: i64, on: Option<i64>) -> Option<i64> {
        let (today, now) = (local.div_euclid(DAY), local.rem_euclid(DAY));
        let clock = self.clock.unwrap_or(match self.day {
            Some(Day::In(_)) => Clock::Exact(now),
            _ => Clock::Exact(MORNING),
        });
        let named = self.day.is_some() || on.is_some();
        let days = match self.day {
            Some(Day::Today) => [0; 2],
            Some(Day::Tomorrow) => [1; 2],
            Some(Day::In(days)) => [days; 2],
            Some(Day::Week(day)) => {
                let ahead = (day - today - 3).rem_euclid(7); // day 0 was a Thursday
                [ahead, ahead + 7]
            }
            None => on.map_or([0, 1], |day| [day - today; 2]),
        };
        let times = |ahead: i64| match clock {
            Clock::Exact(secs) => [secs; 2],
            // On another day a bare hour is one people are up at: 7 to 11 in the morning, 1 to 6 after noon.
            Clock::Either(secs) if named && ahead > 0 => {
                [secs + if secs < 7 * HOUR { DAY / 2 } else { 0 }; 2]
            }
            Clock::Either(secs) => [secs, secs + DAY / 2],
        };
        days.into_iter()
            .flat_map(|ahead| times(ahead).map(|secs| (today + ahead) * DAY + secs))
            .find(|&at| at > local)
    }
}

/// When `text` says to ring, and its other words: the label.
pub(super) fn read(text: &str) -> Option<(When, String)> {
    let all: Vec<&str> = text.split_whitespace().collect();
    let asked = unasked(&all);
    let mut words = asked.unwrap_or(&all);
    let mut when = When::default();
    // What "in", "at" or "on" leads wins over a bare day or time ("friday prayer in 20 min"), and that over a bare
    // amount ("10 min walk at 5pm").
    for level in 0..=2 {
        while let Some((piece, used)) = piece(words, level)
            && when.add(piece)
        {
            words = &words[used..];
        }
        while let Some(kept) = (0..words.len()).find(|&kept| {
            piece(&words[kept..], level)
                .is_some_and(|(piece, used)| kept + used == words.len() && when.add(piece))
        }) {
            words = &words[..kept];
        }
    }
    if when == When::default() {
        return None;
    }
    // "remind me at 5 to call mum", "at 5 remind me to call mum".
    if let Some(rest) = unasked(words).or(asked.map(|_| words)) {
        words = match rest {
            [first, rest @ ..] if first.eq_ignore_ascii_case("to") => rest,
            _ => rest,
        };
    }
    Some((when, words.join(" ").chars().take(LABEL).collect()))
}

/// The words after "remind me".
fn unasked<'a>(words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    match words {
        [remind, me, rest @ ..]
            if remind.eq_ignore_ascii_case("remind") && me.eq_ignore_ascii_case("me") =>
        {
            Some(rest)
        }
        _ => None,
    }
}

/// A word as it is compared: lower case, without the comma or full stop after it.
fn plain(word: &str) -> String {
    word.trim_end_matches([',', '.', ';', ':'])
        .to_ascii_lowercase()
}

/// What the first of `words` say about when, and how many of them say it. Level 0 reads what "in", "at" or "on" leads, 1
/// also a bare day or clock time, 2 also a bare amount ("20m tea").
fn piece(words: &[&str], level: u8) -> Option<(Piece, usize)> {
    let first = plain(words.first()?);
    let led = |(piece, used): (Piece, usize)| (piece, used + 1);
    match first.as_str() {
        "in" => return amount(&words[1..]).map(led),
        "at" => return clock(&words[1..], true).map(led),
        "on" => {
            let name = plain(words.get(1)?);
            let day = WEEK
                .iter()
                .position(|day| name.len() >= 3 && day.starts_with(&name))?;
            return Some((Piece::Day(Day::Week(day as i64)), 2));
        }
        _ if level == 0 => return None,
        "today" => return Some((Piece::Day(Day::Today), 1)),
        "tomorrow" => return Some((Piece::Day(Day::Tomorrow), 1)),
        _ => {}
    }
    if let Some(day) = WEEK.iter().position(|day| *day == first) {
        return Some((Piece::Day(Day::Week(day as i64)), 1));
    }
    let amount = || amount(words).filter(|_| level == 2 && first.starts_with(char::is_numeric));
    clock(words, false).or_else(amount)
}

/// The clock time `words` start with ("17:30", "5pm", "5:30 pm") and the words it takes. After "at", "5" and "noon" will
/// do too.
fn clock(words: &[&str], at: bool) -> Option<(Piece, usize)> {
    let word = plain(words.first()?);
    match word.as_str() {
        "noon" if at => return Some((Piece::Clock(Clock::Exact(DAY / 2)), 1)),
        "midnight" if at => return Some((Piece::Clock(Clock::Exact(0)), 1)),
        _ => {}
    }
    let time = word.trim_end_matches(|c: char| !c.is_ascii_digit());
    let next = words.get(1).map(|word| plain(word)).unwrap_or_default();
    // "5pm" in one word or "5 pm" in two.
    let (after, used) = match &word[time.len()..] {
        "" if matches!(next.as_str(), "am" | "a.m" | "pm" | "p.m" | "o'clock") => {
            (next.as_str(), 2)
        }
        after => (after, 1),
    };
    let pm = match after {
        "am" | "a.m" => Some(false),
        "pm" | "p.m" => Some(true),
        "o'clock" => None,
        "" if at || time.contains(':') => None,
        _ => return None,
    };
    let (hour, minute) = time.split_once([':', '.']).unwrap_or((time, "00"));
    let (hours, minutes): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    if minute.len() != 2 || minutes > 59 || !(0..24).contains(&hours) {
        return None;
    }
    let secs = |hours: i64| hours * HOUR + minutes * 60;
    let clock = match pm {
        Some(_) if !(1..=12).contains(&hours) => return None,
        Some(pm) => Clock::Exact(secs(hours % 12 + if pm { 12 } else { 0 })),
        // "05:30" and "17:30" are written for the 24-hour clock, and "12" is noon.
        None if hour.starts_with('0') || hours >= 12 => Clock::Exact(secs(hours)),
        None => Clock::Either(secs(hours)),
    };
    Some((Piece::Clock(clock), used))
}

/// The amount of time `words` start with ("20 min", "1h30m", "half an hour", "2 days") and the words it takes.
fn amount(words: &[&str]) -> Option<(Piece, usize)> {
    let (mut secs, mut size, mut used) = part(words)?;
    // "1 h 30 min", "1 hour and 30 minutes": each part is smaller than the one before.
    loop {
        let rest = &words[used..];
        let and = usize::from(rest.first().is_some_and(|word| plain(word) == "and"));
        let rest = &rest[and..];
        if and == 1 && rest.len() >= 2 && plain(rest[0]) == "a" && plain(rest[1]) == "half" {
            secs += size / 2.0;
            used += 3;
            break;
        }
        let Some((more, smaller, count)) = part(rest).filter(|(_, smaller, _)| *smaller < size)
        else {
            break;
        };
        secs += more;
        size = smaller;
        used += and + count;
    }
    let whole = secs.round() as u64;
    let piece = if whole.is_multiple_of(DAY as u64) {
        Piece::Day(Day::In(whole as i64 / DAY))
    } else {
        Piece::Delay(whole)
    };
    (whole > 0 && secs <= LONGEST).then_some((piece, used))
}

/// A timer's length as people type it, in seconds: "40" and "1:30" are in minutes, "1h 30", "90 sec" and "half an hour"
/// say their own.
pub fn length(text: &str) -> Option<u64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let secs = match amount(&words).filter(|&(_, used)| used == words.len()) {
        Some((Piece::Delay(secs), _)) => secs,
        Some((Piece::Day(Day::In(days)), _)) => (days * DAY) as u64,
        // The 30 of "1h 30" has no unit of its own.
        _ => match joined(&plain(&words.concat())) {
            Some((secs, _)) => secs.round() as u64,
            None => return crate::settings::parse_timer(text),
        },
    };
    (1..=crate::timer::MAX_SECONDS)
        .contains(&secs)
        .then_some(secs)
}

/// One part of an amount ("20m", "20 min", "an hour", "half an hour"): its seconds, its unit's and the words it takes.
fn part(words: &[&str]) -> Option<(f64, f64, usize)> {
    let word = plain(words.first()?);
    if let Some((secs, size)) = joined(&word) {
        return Some((secs, size, 1));
    }
    let (count, used) = match word.as_str() {
        "a" | "an" => (1.0, 1),
        "half" if words.get(1).is_some_and(|word| plain(word) == "an") => (0.5, 2),
        "half" => (0.5, 1),
        _ => (number(&word).filter(|(_, rest)| rest.is_empty())?.0, 1),
    };
    let size = unit(&plain(words.get(used)?))?;
    Some((count * size, size, used + 1))
}

/// The seconds in one word of amounts ("20m", "1h30m", "1h30") and its last unit's.
fn joined(word: &str) -> Option<(f64, f64)> {
    let (mut secs, mut last, mut rest) = (0.0, f64::INFINITY, word);
    while !rest.is_empty() {
        let (count, tail) = number(rest)?;
        let end = tail
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(tail.len());
        // The 30 of "1h30" is minutes.
        let size = if end == 0 && last == HOUR as f64 {
            60.0
        } else {
            unit(&tail[..end]).filter(|size| *size < last)?
        };
        (secs, last, rest) = (secs + count * size, size, &tail[end..]);
    }
    last.is_finite().then_some((secs, last))
}

/// The number `word` starts with ("1.5h") and what is after it.
fn number(word: &str) -> Option<(f64, &str)> {
    let end = word
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
        .unwrap_or(word.len());
    Some((word[..end].replace(',', ".").parse().ok()?, &word[end..]))
}

/// A unit's seconds.
fn unit(name: &str) -> Option<f64> {
    Some(match name {
        "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
        "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
        "h" | "hr" | "hrs" | "hour" | "hours" => HOUR as f64,
        "day" | "days" => DAY as f64,
        "week" | "weeks" => 7.0 * DAY as f64,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thursday 24 December 2026 at noon, in seconds since 1970 as the clock counts them.
    const NOON: i64 = 20_811 * DAY + 12 * HOUR;

    /// The seconds from `NOON` and the label.
    fn heard(text: &str) -> Option<(i64, String)> {
        let (when, label) = read(text)?;
        let ahead = match when.delay {
            Some(delay) => delay as i64,
            None => when.next(NOON, None)? - NOON,
        };
        Some((ahead, label))
    }

    #[test]
    fn what_people_type_gives_the_time_they_mean() {
        const MIN: i64 = 60;
        for (text, ahead, label) in [
            // An amount of time, first or last.
            ("in 20 min stretch", 20 * MIN, "stretch"),
            ("stretch in 20 min", 20 * MIN, "stretch"),
            ("20m tea", 20 * MIN, "tea"),
            ("tea 20 min", 20 * MIN, "tea"),
            ("In 2 h call mum", 2 * HOUR, "call mum"),
            ("1hr", HOUR, ""),
            ("in 20 min", 20 * MIN, ""),
            ("10 minutes  bake  bread", 10 * MIN, "bake bread"),
            ("in 1h30m tea", 90 * MIN, "tea"),
            ("in 1h30 tea", 90 * MIN, "tea"),
            ("in 1 h 30 min tea", 90 * MIN, "tea"),
            ("in 1 hour and 30 minutes tea", 90 * MIN, "tea"),
            ("in 1.5 hours tea", 90 * MIN, "tea"),
            ("in 1,5 hours tea", 90 * MIN, "tea"),
            ("in an hour and a half tea", 90 * MIN, "tea"),
            ("in an hour tea", HOUR, "tea"),
            ("in half an hour tea", 30 * MIN, "tea"),
            ("in half hour tea", 30 * MIN, "tea"),
            ("in 45 sec tea", 45, "tea"),
            ("in 20 min, stretch", 20 * MIN, "stretch"),
            ("in 1 hour and walk the dog", HOUR, "and walk the dog"),
            ("in 20 min 10 min walk", 20 * MIN, "10 min walk"),
            // A clock time, first or last.
            ("at 17:30 call mum", 5 * HOUR + 30 * MIN, "call mum"),
            ("17:30 call mum", 5 * HOUR + 30 * MIN, "call mum"),
            ("at 5pm call mum", 5 * HOUR, "call mum"),
            ("at 5 pm call mum", 5 * HOUR, "call mum"),
            ("at 5 p.m. call mum", 5 * HOUR, "call mum"),
            ("5pm call mum", 5 * HOUR, "call mum"),
            ("call mum at 5pm", 5 * HOUR, "call mum"),
            ("Call Mum at 5pm.", 5 * HOUR, "Call Mum"),
            ("at 5:30PM tea", 5 * HOUR + 30 * MIN, "tea"),
            ("at 5.30pm tea", 5 * HOUR + 30 * MIN, "tea"),
            ("at 5:59 pm tea", 5 * HOUR + 59 * MIN, "tea"),
            ("at 12:30 pm lunch", 30 * MIN, "lunch"),
            ("at 12:00 am bed", 12 * HOUR, "bed"),
            ("at 9:05 am walk", 21 * HOUR + 5 * MIN, "walk"),
            ("at midnight bed", 12 * HOUR, "bed"),
            // The next noon, and the next of the two hours a bare one may mean.
            ("at noon lunch", DAY, "lunch"),
            ("at 12:00 lunch", DAY, "lunch"),
            ("at 5 call mum", 5 * HOUR, "call mum"),
            ("at 5 o'clock call mum", 5 * HOUR, "call mum"),
            ("call mum at 5", 5 * HOUR, "call mum"),
            ("at 9:05 walk", 9 * HOUR + 5 * MIN, "walk"),
            ("at 09:05 walk", 21 * HOUR + 5 * MIN, "walk"),
            ("at 17 call mum", 5 * HOUR, "call mum"),
            // A day, with a time or at 9 in the morning.
            ("tomorrow at 9 call mum", 21 * HOUR, "call mum"),
            ("call mum tomorrow at 9", 21 * HOUR, "call mum"),
            ("tomorrow call mum at 9", 21 * HOUR, "call mum"),
            ("at 9 call mum tomorrow", 21 * HOUR, "call mum"),
            ("at 5pm tomorrow call mum", DAY + 5 * HOUR, "call mum"),
            ("tomorrow at 5 call mum", DAY + 5 * HOUR, "call mum"),
            ("call mum tomorrow", 21 * HOUR, "call mum"),
            ("today at 5 call mum", 5 * HOUR, "call mum"),
            ("on friday call mum", 21 * HOUR, "call mum"),
            ("call mum on fri at 5pm", DAY + 5 * HOUR, "call mum"),
            (
                "call mum friday 17:30",
                DAY + 5 * HOUR + 30 * MIN,
                "call mum",
            ),
            ("on thursday call mum", 6 * DAY + 21 * HOUR, "call mum"),
            ("thursday at 5 call mum", 5 * HOUR, "call mum"),
            ("in 2 days pay rent", 2 * DAY, "pay rent"),
            ("pay rent in 2 days at 5pm", 2 * DAY + 5 * HOUR, "pay rent"),
            ("in a week pay rent", 7 * DAY, "pay rent"),
            // Said as a request.
            ("remind me to stretch in 20 min", 20 * MIN, "stretch"),
            ("Remind me in 20 min to stretch", 20 * MIN, "stretch"),
            ("in 20 min remind me to stretch", 20 * MIN, "stretch"),
            ("remind me at 5 to call mum", 5 * HOUR, "call mum"),
            ("remind me in 20 min tea", 20 * MIN, "tea"),
            ("remind sam at 5pm", 5 * HOUR, "remind sam"),
            ("to do list at 5pm", 5 * HOUR, "to do list"),
            // A time inside the label stays there.
            ("friday prayer in 20 min", 20 * MIN, "friday prayer"),
            ("10 min walk at 5pm", 5 * HOUR, "10 min walk"),
            ("20 min walk tomorrow", 21 * HOUR, "20 min walk"),
            ("in 20 min meet sam at 5", 20 * MIN, "meet sam at 5"),
            ("look at 5 houses in 20 min", 20 * MIN, "look at 5 houses"),
            ("take 20mg at 5pm", 5 * HOUR, "take 20mg"),
            ("at 5pm in the office", 5 * HOUR, "in the office"),
            ("at 5pm meet sam at 6pm", 5 * HOUR, "meet sam at 6pm"),
            ("on friday plan on monday", 21 * HOUR, "plan on monday"),
        ] {
            assert_eq!(heard(text), Some((ahead, label.to_owned())), "{text:?}");
        }
    }

    #[test]
    fn a_timers_length_is_read_as_people_type_it() {
        for (text, secs) in [
            ("40", 2400),
            (" 40 min ", 2400),
            ("40min", 2400),
            ("1:30", 90),
            ("1:02:03", 3723),
            ("90 sec", 90),
            ("90s", 90),
            ("1h 30", 5400),
            ("1h30", 5400),
            ("1 h 30", 5400),
            ("1h 30m", 5400),
            ("1 hour and 30 minutes", 5400),
            ("1.5 hours", 5400),
            ("half an hour", 1800),
            ("An hour and a half", 5400),
            ("24 hours", 86_400),
            ("a day", 86_400),
        ] {
            assert_eq!(length(text), Some(secs), "{text:?}");
        }
        for bad in [
            "",
            "0",
            "0 min",
            "tea",
            "40 min tea",
            "in 40 min",
            "-5",
            "1:75",
            "25h",
            "2 days",
            "1441",
            "min",
            "20m10m",
        ] {
            assert_eq!(length(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn words_with_no_time_or_an_impossible_one_are_refused() {
        for bad in [
            "",
            "in",
            "at",
            "on",
            "tea",
            "in tea",
            "remind me",
            "remind me to stretch",
            "0m tea",
            "in 400 days x",
            "in the morning call mum",
            "at 25:00 x",
            "at 12:60 x",
            "at 5:3 x",
            "at 13:00 pm x",
            "at 0:30 am x",
            "at :30 x",
            "today at 11am x", // already past
            "-5m x",
            "5 eggs",
            "run 5km",
            "take a week",
            "noon nap",
            "midnight snack",
        ] {
            assert_eq!(heard(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_long_label_is_cut() {
        let (_, label) = read(&format!("5m {}", "x".repeat(99))).unwrap();
        assert_eq!(label.len(), LABEL);
    }

    #[test]
    fn a_bare_hour_is_the_next_one_today_and_a_waking_one_on_another_day() {
        let at = |text: &str, local| read(text).unwrap().0.next(local, None).unwrap() - local;
        let evening = NOON + 8 * HOUR;
        assert_eq!(at("at 9 tea", evening), HOUR, "tonight");
        assert_eq!(at("at 5 tea", evening), 9 * HOUR, "in the morning");
        assert_eq!(at("tomorrow at 5 tea", evening), 21 * HOUR, "after noon");
        assert_eq!(
            at("tomorrow at 7 tea", evening),
            11 * HOUR,
            "in the morning"
        );
        assert_eq!(at("today at 9 tea", evening), HOUR, "tonight");
    }

    #[test]
    fn a_day_of_the_week_is_the_next_one_from_any_day() {
        let saturday = NOON + 2 * DAY;
        for (text, days) in [
            ("on sunday at 12:00 x", 1),
            ("on monday at 12:00 x", 2),
            ("on friday at 12:00 x", 6),
            ("on saturday at 12:00 x", 7), // noon is now
        ] {
            let at = read(text).unwrap().0.next(saturday, None).unwrap();
            assert_eq!(at - saturday, days * DAY, "{text}");
        }
    }

    #[test]
    fn a_box_opened_for_a_day_takes_a_clock_time_on_it() {
        let on = |text: &str, days: i64| {
            let (when, label) = read(text)?;
            let at = when.next(NOON, Some(NOON.div_euclid(DAY) + days))?;
            Some((at - NOON, label))
        };
        assert_eq!(on("17:00 tea", 2), Some((2 * DAY + 5 * HOUR, "tea".into())));
        let mum = Some((2 * DAY - 3 * HOUR, "call mum".to_owned()));
        assert_eq!(on("at 9:00 call mum", 2), mum);
        assert_eq!(on("call mum at 9", 2), mum);
        assert_eq!(on("9pm walk", 1), Some((DAY + 9 * HOUR, "walk".into())));
        assert_eq!(on("at 12:00 lunch", 1), Some((DAY, "lunch".into())));
        assert_eq!(on("at 9am late", 0), None, "past");
        assert_eq!(on("at 9am late", -1), None, "a day gone by");
        assert_eq!(on("call mum", 1), None);
    }
}
