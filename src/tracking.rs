//! Prayer tracking (`cook/design/muslim-features.md` G): which of the five prayers were marked on each of the last seven
//! days, and what a chip shows. Ticks only, never text: three hex digits a day, two bits a prayer.

use crate::prayer::Prayer;

/// Days kept, and the prayers a day holds.
const DAYS: usize = 7;
pub const PRAYERS: usize = 5;
const FIVE: [Prayer; PRAYERS] = [
    Prayer::Fajr,
    Prayer::Dhuhr,
    Prayer::Asr,
    Prayer::Maghrib,
    Prayer::Isha,
];
/// A tick: tapped inside the prayer's window, or after it.
pub const DONE: u8 = 1;
pub const LATE: u8 = 2;

/// What a chip shows. Missed is derived (a window that ended with no tick), never stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    /// Its window has not begun.
    #[default]
    Later,
    Open,
    Done,
    Late,
    Missed,
}

/// The newest day (`prayer_tab::day_number`) and the ticks of it and the six days before, newest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Days {
    pub newest: i64,
    pub days: [u16; DAYS],
}

impl Days {
    /// The same record seen on `today`: older days slide back. A clock moved backwards leaves it alone.
    pub fn on(self, today: i64) -> Days {
        let slide = today - self.newest;
        if slide <= 0 || self.newest == 0 {
            return Days {
                newest: self.newest.max(today),
                ..self
            };
        }
        let mut days = [0; DAYS];
        for (i, day) in days.iter_mut().enumerate().skip(slide.min(7) as usize) {
            *day = self.days[i - slide as usize];
        }
        Days {
            newest: today,
            days,
        }
    }
    /// The tick (0, `DONE` or `LATE`) of `prayer` (0 Fajr to 4 Isha) on `day`.
    pub fn get(self, day: i64, prayer: usize) -> u8 {
        let back = self.newest - day;
        if !(0..DAYS as i64).contains(&back) || prayer >= PRAYERS {
            return 0;
        }
        (self.days[back as usize] >> (2 * prayer) & 3) as u8
    }
    /// `tick` stored for `prayer` on `day` (0 clears it); a day older than the record is ignored.
    pub fn set(self, day: i64, prayer: usize, tick: u8) -> Days {
        let mut now = self.on(day);
        let back = now.newest - day;
        if (0..DAYS as i64).contains(&back) && prayer < PRAYERS {
            let day = &mut now.days[back as usize];
            *day = *day & !(3 << (2 * prayer)) | u16::from(tick & 3) << (2 * prayer);
        }
        now
    }
    /// Ticks over the last seven days as `(marked, total)`: "This week 28 of 35".
    pub fn week(self, today: i64) -> (u32, u32) {
        let marked = self
            .on(today)
            .days
            .iter()
            .flat_map(|d| (0..PRAYERS).map(move |p| u32::from(d >> (2 * p) & 3 != 0)))
            .sum();
        (marked, (DAYS * PRAYERS) as u32)
    }
    /// The store value, `newest:hex,hex,...`; nothing while no tick is kept.
    pub fn line(self) -> Option<String> {
        self.days.iter().any(|&d| d != 0).then(|| {
            let days: Vec<String> = self.days.iter().map(|d| format!("{d:03x}")).collect();
            format!("{}:{}", self.newest, days.join(","))
        })
    }
    /// Reads `line` back; junk keeps nothing.
    pub fn from_line(line: &str) -> Days {
        let parse = || {
            let (newest, days) = line.split_once(':')?;
            let mut out = [0u16; DAYS];
            let mut parts = days.split(',');
            for slot in &mut out {
                *slot = u16::from_str_radix(parts.next()?, 16).ok()? & 0x3ff;
            }
            parts.next().is_none().then_some(Days {
                newest: newest.parse().ok()?,
                days: out,
            })
        };
        parse().unwrap_or_default()
    }
}

/// One prayer's window in seconds from today's midnight, and the day it belongs to relative to today (0, or -1 for
/// the Isha of last night while it still runs after midnight).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub day: i64,
    pub start: i32,
    pub end: i32,
}

pub type Windows = [Slot; PRAYERS];

/// The five windows from `prayer::timeline`: a prayer to the next of the five, Isha to the next Fajr. Before today's
/// Fajr the Isha slot is last night's, still open.
pub fn slots(line: &[(i32, Prayer)], now: i32) -> Option<Windows> {
    let five: Vec<(i32, Prayer)> = line
        .iter()
        .copied()
        .filter(|e| FIVE.contains(&e.1))
        .collect();
    let current = five.iter().rev().find(|e| e.0 <= now).copied();
    let mut out = [Slot {
        day: 0,
        start: 0,
        end: 0,
    }; PRAYERS];
    for (i, prayer) in FIVE.into_iter().enumerate() {
        let (day, start) = match current {
            Some((start, p)) if p == prayer && start < 0 => (-1, start),
            _ => (
                0,
                five.iter()
                    .find(|e| e.1 == prayer && (0..86_400).contains(&e.0))
                    .or_else(|| five.iter().rev().find(|e| e.1 == prayer && e.0 <= now))?
                    .0,
            ),
        };
        let end = five.iter().find(|e| e.0 > start)?.0;
        out[i] = Slot { day, start, end };
    }
    Some(out)
}

/// What a chip shows at `now` for a stored `tick`.
pub fn mark(slot: Slot, now: i32, tick: u8) -> Mark {
    match tick {
        DONE => Mark::Done,
        LATE => Mark::Late,
        _ if now < slot.start => Mark::Later,
        _ if now < slot.end => Mark::Open,
        _ => Mark::Missed,
    }
}

/// What a tap on a chip stores: a ticked chip is cleared; inside its window is done, after it late; before it
/// nothing changes (None).
pub fn tap(slot: Slot, now: i32, tick: u8) -> Option<u8> {
    match (tick, now) {
        (0, now) if now < slot.start => None,
        (0, now) if now < slot.end => Some(DONE),
        (0, _) => Some(LATE),
        _ => Some(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: [(i32, Prayer); 8] = [
        (-9_000, Prayer::Isha),
        (18_000, Prayer::Fajr),
        (21_600, Prayer::Sunrise),
        (43_200, Prayer::Dhuhr),
        (57_600, Prayer::Asr),
        (68_400, Prayer::Maghrib),
        (75_600, Prayer::Isha),
        (104_400, Prayer::Fajr),
    ];

    #[test]
    fn a_tap_is_done_inside_the_window_late_after_and_nothing_before() {
        let fajr = Slot {
            day: 0,
            start: 18_000,
            end: 43_200,
        };
        assert_eq!(tap(fajr, 17_999, 0), None);
        assert_eq!(tap(fajr, 18_000, 0), Some(DONE));
        assert_eq!(
            tap(fajr, 43_199, 0),
            Some(DONE),
            "59 s before the next prayer"
        );
        assert_eq!(
            tap(fajr, 43_200, 0),
            Some(LATE),
            "at the next prayer it is late"
        );
        assert_eq!(tap(fajr, 50_000, DONE), Some(0), "a second tap clears it");
        assert_eq!(tap(fajr, 50_000, LATE), Some(0));
        assert_eq!(mark(fajr, 10_000, 0), Mark::Later);
        assert_eq!(mark(fajr, 20_000, 0), Mark::Open);
        assert_eq!(mark(fajr, 43_200, 0), Mark::Missed);
        assert_eq!(
            (mark(fajr, 43_200, DONE), mark(fajr, 0, LATE)),
            (Mark::Done, Mark::Late)
        );
    }

    #[test]
    fn isha_runs_to_fajr_across_midnight_and_belongs_to_the_night_before() {
        let evening = slots(&LINE, 80_000).unwrap();
        assert_eq!(
            evening[4],
            Slot {
                day: 0,
                start: 75_600,
                end: 104_400
            }
        );
        // After midnight, before Fajr: last night's Isha is the open slot, on yesterday.
        let night = slots(&LINE, -100).unwrap();
        assert_eq!(
            night[4],
            Slot {
                day: -1,
                start: -9_000,
                end: 18_000
            }
        );
        assert_eq!(mark(night[4], -100, 0), Mark::Open);
        assert_eq!(tap(night[4], -100, 0), Some(DONE));
        // From Fajr on, Isha is today's and has not begun.
        let day = slots(&LINE, 20_000).unwrap();
        assert_eq!((day[4].day, mark(day[4], 20_000, 0)), (0, Mark::Later));
    }

    #[test]
    fn the_record_slides_one_day_per_day_and_keeps_seven() {
        let mut days = Days::default().set(100, 0, DONE).set(100, 4, LATE);
        assert_eq!(
            (days.get(100, 0), days.get(100, 4), days.get(100, 1)),
            (DONE, LATE, 0)
        );
        days = days.set(103, 2, DONE);
        assert_eq!(days.newest, 103);
        assert_eq!(
            (days.get(100, 0), days.get(103, 2)),
            (DONE, DONE),
            "three days back is kept"
        );
        assert_eq!(
            days.on(106).get(100, 0),
            DONE,
            "six days back is the oldest"
        );
        assert_eq!(days.on(107).get(100, 0), 0, "a seventh day back is gone");
        assert_eq!(
            days.on(200),
            Days {
                newest: 200,
                ..Days::default()
            }
        );
        assert_eq!(days.on(50), days, "a clock moved back changes nothing");
        // Clearing a tick, and a write on a day older than the record, which is dropped.
        assert_eq!(days.set(103, 2, 0).get(103, 2), 0);
        assert_eq!(days.set(90, 0, DONE), days);
    }

    #[test]
    fn the_record_carries_across_the_new_year() {
        let eve = crate::prayer_tab::day_number((2026, 12, 31));
        let days = Days::default().set(eve, 4, LATE);
        let morning = days.on(eve + 1);
        assert_eq!(
            morning.get(eve, 4),
            LATE,
            "last night's Isha is still on the record"
        );
        assert_eq!(morning.get(eve + 1, 4), 0);
        assert_eq!(crate::prayer_tab::day_number((2027, 1, 1)), eve + 1);
        assert_eq!(
            Days::from_line(&morning.set(eve + 1, 0, DONE).line().unwrap()).get(eve + 1, 0),
            DONE
        );
    }

    #[test]
    fn the_week_tally_counts_ticks_over_thirty_five() {
        let mut days = Days::default();
        for day in 100..107 {
            for prayer in 0..5 {
                days = days.set(day, prayer, if prayer == 4 { LATE } else { DONE });
            }
        }
        assert_eq!(days.week(106), (35, 35));
        assert_eq!(days.week(107), (30, 35), "the oldest day slid out");
        assert_eq!(Days::default().week(5), (0, 35));
    }

    #[test]
    fn the_store_line_round_trips_and_junk_keeps_nothing() {
        let days = Days::default()
            .set(20_797, 0, DONE)
            .set(20_797, 4, LATE)
            .set(20_795, 3, DONE);
        let line = days.line().unwrap();
        assert!(line.starts_with("20797:"), "{line}");
        assert_eq!(Days::from_line(&line), days);
        assert_eq!(Days::default().line(), None);
        for junk in [
            "",
            "5",
            "5:1,2",
            "x:1,2,3,4,5,6,7",
            "5:1,2,3,4,5,6,zz",
            "5:1,2,3,4,5,6,7,8",
        ] {
            assert_eq!(Days::from_line(junk), Days::default(), "{junk}");
        }
    }
}
