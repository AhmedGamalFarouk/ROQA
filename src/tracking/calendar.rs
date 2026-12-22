//! The prayer calendar (opened from the week's tally): a day, a week or a month of the record as the five prayer
//! rows by date columns, with the share prayed, the share on time, each prayer's consistency and one gentle line.

use super::*;
use crate::widgets::{civil, date_label};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zoom {
    #[default]
    Day,
    Week,
    Month,
}

impl Zoom {
    pub const ALL: [Zoom; 3] = [Zoom::Day, Zoom::Week, Zoom::Month];
    pub fn label(self) -> &'static str {
        match self {
            Zoom::Day => "Day",
            Zoom::Week => "Week",
            Zoom::Month => "Month",
        }
    }
}

/// What the calendar shows: how much, and a day inside the shown span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calendar {
    pub zoom: Zoom,
    pub anchor: i64,
}

/// One date column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Column {
    pub day: i64,
    /// Its header ("Mo 14"; a month labels the 1st and every seventh day after; a day has none).
    pub label: String,
    pub today: bool,
    /// The five records and what each cell shows.
    pub states: [State; PRAYERS],
    pub marks: [Mark; PRAYERS],
    /// The day's prayers that may be recorded (begun; nothing in the future).
    pub open: [bool; PRAYERS],
}

/// Everything the page draws and says, as ready strings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub zoom: Zoom,
    pub title: String,
    pub columns: Vec<Column>,
    /// Each prayer's consistency over the span ("86%"), a dash with nothing owed.
    pub rows: [String; PRAYERS],
    /// "Prayed 86% (24 of 28) · On time 80%", or how to begin.
    pub summary: String,
    pub insight: String,
    /// A later span may be shown (never one wholly in the future).
    pub next: bool,
}

/// The month holding `day`: its first and last day.
fn month(day: i64) -> (i64, i64) {
    let (y, m, _) = civil(day);
    let first = crate::prayer_tab::day_number((y, m, 1));
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (first, crate::prayer_tab::day_number((ny, nm, 1)) - 1)
}

impl Calendar {
    pub fn new(zoom: Zoom, today: i64) -> Calendar {
        Calendar {
            zoom,
            anchor: today,
        }
    }
    /// The first and last day shown.
    pub fn span(&self, sunday: bool) -> (i64, i64) {
        match self.zoom {
            Zoom::Day => (self.anchor, self.anchor),
            Zoom::Week => week(self.anchor, sunday),
            Zoom::Month => month(self.anchor),
        }
    }
    /// The span before this one (yesterday, last week, last month) and how a line names it.
    fn previous(&self, sunday: bool) -> ((i64, i64), &'static str) {
        let (from, _) = self.span(sunday);
        let back = Calendar {
            anchor: from - 1,
            ..*self
        };
        let name = match self.zoom {
            Zoom::Day => "yesterday",
            Zoom::Week => "last week",
            Zoom::Month => "last month",
        };
        (back.span(sunday), name)
    }
    /// One span back, or forward while the next one has begun; false when it cannot move.
    pub fn step(&mut self, forward: bool, sunday: bool, today: i64) -> bool {
        let (from, to) = self.span(sunday);
        let anchor = if forward { to + 1 } else { from - 1 };
        let moved = Calendar { anchor, ..*self };
        if forward && moved.span(sunday).0 > today {
            return false;
        }
        // Inside the span that holds today, rest on today (so Day shows today, not the 1st).
        let (a, b) = moved.span(sunday);
        self.anchor = if (a..=b).contains(&today) {
            today
        } else {
            anchor
        };
        true
    }
    /// The calendar at `zoom`, on the same day (on today while the span shown holds it).
    pub fn zoomed(self, zoom: Zoom, today: i64, sunday: bool) -> Calendar {
        let (a, b) = self.span(sunday);
        let anchor = if (a..=b).contains(&today) {
            today
        } else {
            self.anchor
        };
        Calendar { zoom, anchor }
    }

    pub fn view(&self, history: &History, clock: &Clock, sunday: bool, streaks: bool) -> View {
        let (from, to) = self.span(sunday);
        let this_year = civil(clock.today).0;
        let columns = (from..=to)
            .map(|day| {
                let states = std::array::from_fn(|p| history.get(day, p));
                let label = match self.zoom {
                    Zoom::Day => String::new(),
                    Zoom::Week => format!(
                        "{} {}",
                        &crate::prayer_tab::DAYS[(day + 4).rem_euclid(7) as usize][..2],
                        civil(day).2
                    ),
                    Zoom::Month => {
                        let date = civil(day).2;
                        if date % 7 == 1 {
                            date.to_string()
                        } else {
                            String::new()
                        }
                    }
                };
                Column {
                    day,
                    label,
                    today: day == clock.today,
                    states,
                    marks: std::array::from_fn(|p| cell(history, clock, day, p)),
                    open: std::array::from_fn(|p| history.editable(clock, day, p)),
                }
            })
            .collect();
        let title = match self.zoom {
            Zoom::Day if from == clock.today => {
                format!("Today, {}", date_label(from, false, this_year))
            }
            Zoom::Day => date_label(from, true, this_year),
            Zoom::Week => {
                let (a, b) = (civil(from), civil(to));
                if a.1 == b.1 {
                    format!("{} – {}", a.2, date_label(to, false, this_year))
                } else {
                    format!(
                        "{} – {}",
                        date_label(from, false, this_year),
                        date_label(to, false, this_year)
                    )
                }
            }
            Zoom::Month => {
                let (y, m, _) = civil(from);
                let name = crate::widgets::MONTHS[m as usize - 1];
                if y == this_year {
                    name.to_owned()
                } else {
                    format!("{name} {y}")
                }
            }
        };
        let tallies = history.tally(from, to, clock);
        let rows = tallies.map(|t| t.completion().map_or("–".to_owned(), |p| format!("{p}%")));
        let total = history.total(from, to, clock);
        let summary = match (total.completion(), total.punctuality()) {
            (None, _) if total.excused > 0 => "Excused".to_owned(),
            (None, _) => "Nothing owed yet".to_owned(),
            (Some(done), Some(on_time)) => format!(
                "Prayed {done}% ({} of {}) · On time {on_time}%",
                total.prayed(),
                total.due()
            ),
            (Some(done), None) => format!("Prayed {done}% (0 of {})", total.due()),
        };
        let (prev, name) = self.previous(sunday);
        let insight = insights(history, (from, to), prev, clock, streaks, name).join(" · ");
        let next = Calendar {
            anchor: to + 1,
            ..*self
        }
        .span(sunday)
        .0 <= clock.today;
        View {
            zoom: self.zoom,
            title,
            columns,
            rows,
            summary,
            insight,
            next,
        }
    }
}

/// What a calendar cell shows: the record; with none, open while its window runs, not recorded once it ended on a
/// tracked day, and nothing for the future or a day tracking was off.
fn cell(history: &History, clock: &Clock, day: i64, prayer: usize) -> Mark {
    let state = history.get(day, prayer);
    if state != State::None {
        return Mark::of(state);
    }
    if !history.tracked(day) || !clock.begun(day, prayer) {
        Mark::Later
    } else if clock.ended(day, prayer) {
        Mark::Unrecorded
    } else {
        Mark::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-19, a Saturday, at 14:00 with Fajr, Dhuhr and Asr begun (Asr still open).
    fn setup() -> (History, Clock, i64) {
        let today = crate::prayer_tab::day_number((2026, 12, 19));
        let clock = Clock {
            today,
            begun: [true, true, true, false, false],
            ended: [true, true, false, false, false],
            ..Clock::default()
        };
        let mut h = History::default();
        h.start(today - 3);
        h.set(today, 0, State::OnTime);
        h.set(today - 1, 2, State::Late);
        h.set(today - 2, 4, State::Excused);
        (h, clock, today)
    }

    #[test]
    fn the_week_is_prayer_rows_by_seven_date_columns_with_honest_marks() {
        let (h, clock, today) = setup();
        let cal = Calendar::new(Zoom::Week, today);
        let v = cal.view(&h, &clock, false, false);
        assert_eq!(v.title, "14 – 20 Dec");
        assert_eq!(v.columns.len(), 7);
        assert_eq!(v.columns[0].label, "Mo 14");
        let sat = &v.columns[5];
        assert!(sat.today && sat.day == today);
        assert_eq!(
            sat.marks,
            [
                Mark::Done,
                Mark::Unrecorded,
                Mark::Open,
                Mark::Later,
                Mark::Later
            ]
        );
        assert_eq!(sat.open, [true, true, true, false, false]);
        assert_eq!(v.columns[6].marks, [Mark::Later; 5], "Sunday is to come");
        assert_eq!(v.columns[6].open, [false; 5], "and cannot be recorded");
        // Before tracking began: blank, though it can still be filled in.
        assert_eq!(v.columns[0].marks, [Mark::Later; 5]);
        assert!(v.columns[0].open.iter().all(|&o| o));
        assert_eq!(v.columns[4].marks[2], Mark::Late);
        assert_eq!(v.columns[3].marks[4], Mark::Excused);
        // Owed: Wed 5, Thu 4 (Isha excused), Fri 5, Sat Fajr and Dhuhr: 16, of which 2 prayed, 1 of them on time.
        assert_eq!(v.summary, "Prayed 13% (2 of 16) · On time 50%");
        assert_eq!(v.rows[0], "25%");
        assert_eq!(v.rows[4], "0%");
        assert!(!v.next, "next week has not begun");
        assert_eq!(
            Calendar::new(Zoom::Week, today)
                .view(&h, &clock, true, false)
                .title,
            "13 – 19 Dec",
            "a Sunday week"
        );
    }

    #[test]
    fn day_and_month_views_and_their_navigation_stop_at_today() {
        let (h, clock, today) = setup();
        let mut cal = Calendar::new(Zoom::Day, today);
        let v = cal.view(&h, &clock, false, false);
        assert_eq!(v.title, "Today, 19 Dec");
        assert_eq!(v.columns.len(), 1);
        assert_eq!(v.columns[0].states[0], State::OnTime);
        assert!(!cal.step(true, false, today), "no day after today");
        assert!(cal.step(false, false, today));
        assert_eq!(cal.view(&h, &clock, false, false).title, "Fri 18 Dec");
        assert!(cal.step(true, false, today) && cal.anchor == today);
        let mut month = cal.zoomed(Zoom::Month, today, false);
        let v = month.view(&h, &clock, false, false);
        assert_eq!((v.title.as_str(), v.columns.len()), ("December", 31));
        assert_eq!(v.columns[0].label, "1");
        assert_eq!(v.columns[7].label, "8");
        assert_eq!(v.columns[1].label, "");
        assert!(month.step(false, false, today));
        let v = month.view(&h, &clock, false, false);
        assert_eq!(
            (v.title.as_str(), v.columns.len(), v.next),
            ("November", 30, true)
        );
        assert_eq!(
            v.summary, "Nothing owed yet",
            "before tracking, nothing is owed"
        );
        for _ in 0..11 {
            month.step(false, false, today);
        }
        assert_eq!(month.view(&h, &clock, false, false).title, "December 2025");
        // Back to the current month and zoomed to a day: it lands on today.
        let back = Calendar::new(Zoom::Week, today - 30).zoomed(Zoom::Month, today, false);
        assert_eq!(back.anchor, today - 30);
        assert_eq!(
            Calendar::new(Zoom::Month, today - 3)
                .zoomed(Zoom::Day, today, false)
                .anchor,
            today
        );
    }

    #[test]
    fn a_week_across_the_new_year_names_both_months() {
        let (h, _, _) = setup();
        let today = crate::prayer_tab::day_number((2027, 1, 2));
        let clock = Clock {
            today,
            ..Clock::default()
        };
        let v = Calendar::new(Zoom::Week, today).view(&h, &clock, false, false);
        assert_eq!(v.title, "28 Dec 2026 – 3 Jan");
    }
}
