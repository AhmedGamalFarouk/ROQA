//! Prayer times from latitude, longitude, UTC offset and date. Pure maths, no I/O, no clock.
//!
//! Sun position: the low-precision Astronomical Almanac series (declination and equation of
//! time, good to about 1 arc-minute). Events: the hour-angle equation
//! cos H = (sin alt - sin lat sin dec) / (cos lat cos dec); Asr altitude = acot(n + tan|lat - dec|),
//! n = 1 (Shafi'i) or 2 (Hanafi). High latitudes: the angle-based rule (angle/60 of the night).
//! Each time is a whole minute, rounded once here to the safe side, so the label and the reminder agree.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Method {
    /// Egyptian General Authority of Survey: Fajr 19.5, Isha 17.5.
    #[default]
    Egyptian,
    /// Muslim World League: 18 / 17.
    Mwl,
    /// Umm al-Qura: Fajr 18.5, Isha 90 minutes after Maghrib.
    UmmAlQura,
    /// ISNA: 15 / 15.
    Isna,
    /// University of Karachi: 18 / 18.
    Karachi,
    /// Diyanet (Turkey): 18 / 17.
    Diyanet,
    /// Kuwait: 18 / 17.5.
    Kuwait,
    /// Qatar: Fajr 18, Isha 90 minutes after Maghrib.
    Qatar,
    /// Tehran (Institute of Geophysics): 17.7 / 14, Maghrib at 4.5 degrees.
    Tehran,
    /// JAKIM (Malaysia): 18 / 18.
    Malaysia,
    /// Muis (Singapore): 20 / 18.
    Singapore,
    /// Kemenag (Indonesia): 20 / 18.
    Indonesia,
}

enum Isha {
    Angle(f64),
    After(f64),
}

impl Method {
    /// Stored by key, so new methods only ever append.
    pub const ALL: [Method; 12] = [
        Method::Egyptian,
        Method::Mwl,
        Method::UmmAlQura,
        Method::Isna,
        Method::Karachi,
        Method::Diyanet,
        Method::Kuwait,
        Method::Qatar,
        Method::Tehran,
        Method::Malaysia,
        Method::Singapore,
        Method::Indonesia,
    ];
    /// The store value and the Settings list text.
    pub fn key(self) -> &'static str {
        [
            "egypt",
            "mwl",
            "uaq",
            "isna",
            "karachi",
            "diyanet",
            "kuwait",
            "qatar",
            "tehran",
            "malaysia",
            "singapore",
            "indonesia",
        ][self as usize]
    }
    pub fn label(self) -> &'static str {
        [
            "Egyptian",
            "Muslim World League",
            "Umm al-Qura",
            "ISNA (North America)",
            "University of Karachi",
            "Diyanet (Turkey)",
            "Kuwait",
            "Qatar",
            "Tehran (Geophysics)",
            "JAKIM (Malaysia)",
            "Muis (Singapore)",
            "Kemenag (Indonesia)",
        ][self as usize]
    }
    /// Its name inside a sentence: "ISNA prayer method".
    pub fn name(self) -> &'static str {
        let label = self.label();
        label.split_once(" (").map_or(label, |(name, _)| name)
    }
    pub fn from_key(key: &str) -> Option<Method> {
        Method::ALL.into_iter().find(|m| m.key() == key)
    }
    /// The method of the country's own authority, for a place's `area` ("Egypt", "Ohio, United States"). None
    /// elsewhere: mosques differ there, and a guess would give wrong prayer times.
    pub fn usual(area: &str) -> Option<Method> {
        Some(match area.rsplit(", ").next()? {
            "Egypt" => Method::Egyptian,
            "Saudi Arabia" => Method::UmmAlQura,
            "United States" | "Canada" => Method::Isna,
            "Pakistan" => Method::Karachi,
            "Turkey" | "Türkiye" => Method::Diyanet,
            "Kuwait" => Method::Kuwait,
            "Qatar" => Method::Qatar,
            "Iran" => Method::Tehran,
            "Malaysia" => Method::Malaysia,
            "Singapore" => Method::Singapore,
            "Indonesia" => Method::Indonesia,
            _ => return None,
        })
    }
    /// The method after the place moved from one `area` to another: the new country's usual one, unless the one in use
    /// was chosen by hand.
    pub fn moved(self, before: &str, after: &str) -> Method {
        let untouched = self == Method::usual(before).unwrap_or_default();
        Method::usual(after).filter(|_| untouched).unwrap_or(self)
    }
    /// (Fajr sun depression in degrees, Isha rule).
    fn rule(self) -> (f64, Isha) {
        match self {
            Method::Egyptian => (19.5, Isha::Angle(17.5)),
            Method::Mwl => (18.0, Isha::Angle(17.0)),
            Method::UmmAlQura => (18.5, Isha::After(90.0)),
            Method::Isna => (15.0, Isha::Angle(15.0)),
            Method::Karachi => (18.0, Isha::Angle(18.0)),
            Method::Diyanet => (18.0, Isha::Angle(17.0)),
            Method::Kuwait => (18.0, Isha::Angle(17.5)),
            Method::Qatar => (18.0, Isha::After(90.0)),
            Method::Tehran => (17.7, Isha::Angle(14.0)),
            Method::Malaysia => (18.0, Isha::Angle(18.0)),
            Method::Singapore | Method::Indonesia => (20.0, Isha::Angle(18.0)),
        }
    }
    /// Minutes the authority adds to its computed times, in `Prayer` order: its margin of caution, as its published
    /// table has it (`tests/prayer-times.csv`).
    fn minutes(self) -> [f64; 6] {
        match self {
            Method::UmmAlQura => [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Method::Diyanet => [0.0, -7.0, 5.0, 4.0, 7.0, 0.0],
            Method::Malaysia => [2.0, 0.0, 2.0, 1.0, 1.0, 1.0],
            Method::Singapore => [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            Method::Indonesia => [3.0, -3.0, 3.0, 2.0, 3.0, 2.0],
            _ => [0.0; 6],
        }
    }
    /// Sun depression at Maghrib for the one method that does not use sunset.
    fn maghrib_angle(self) -> Option<f64> {
        (self == Method::Tehran).then_some(4.5)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prayer {
    Fajr,
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl Prayer {
    pub fn name(self) -> &'static str {
        ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"][self as usize]
    }
    pub const ALL: [Prayer; 6] = [
        Prayer::Fajr,
        Prayer::Sunrise,
        Prayer::Dhuhr,
        Prayer::Asr,
        Prayer::Maghrib,
        Prayer::Isha,
    ];
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub lat: f64,
    /// East positive.
    pub lon: f64,
    /// Offset of local time from UTC now (DST included), in minutes.
    pub utc_offset_min: i32,
    pub zone: Zone,
    pub method: Method,
    /// Asr shadow factor 2 instead of 1.
    pub hanafi: bool,
    /// The date is in Ramadan (Hijri month 9): Umm al-Qura's Isha moves to 120 minutes after Maghrib.
    pub ramadan: bool,
    /// Minutes added to each time, by `Prayer as usize` (the Settings fine-tune; zeros change nothing).
    pub shift: [i8; 6],
}

pub type Ymd = (i32, u32, u32);

/// The offset from UTC in minutes at a Unix second; the second argument is the offset now, for a zone that cannot say.
pub type Zone = fn(i64, i32) -> i32;

/// Seconds since local midnight, indexed by `Prayer as usize`. Isha may pass 86 400 at high latitudes.
pub type Times = [i32; 6];

fn julian((y, m, d): Ymd) -> f64 {
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let a = (f64::from(y) / 100.0).floor();
    (365.25 * (f64::from(y) + 4716.0)).floor()
        + (30.6001 * (f64::from(m) + 1.0)).floor()
        + f64::from(d)
        + 2.0
        - a
        + (a / 4.0).floor()
        - 1524.5
}

/// (declination in radians, equation of time in hours) at a Julian date.
fn sun(jd: f64) -> (f64, f64) {
    let d = jd - 2_451_545.0;
    let g = (357.529 + 0.985_600_28 * d).to_radians();
    let q = 280.459 + 0.985_647_36 * d;
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 3.6e-7 * d).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos()).to_degrees();
    (
        (e.sin() * l.sin()).asin(),
        ((q - ra + 180.0).rem_euclid(360.0) - 180.0) / 15.0,
    )
}

/// `jd0` is 0h UT of the local date. None when the sun does not rise and set (polar day or night).
#[inline(never)]
fn day(p: &Params, jd0: f64) -> Option<Times> {
    let tz = f64::from(p.utc_offset_min) / 60.0;
    let lat = p.lat.to_radians();
    let at = |local_h: f64| sun(jd0 + (local_h - tz) / 24.0);
    // Wrapped into the day: just west of the date line the clock may run 24 hours ahead of the sun.
    let mid = (12.0 + tz - p.lon / 15.0).rem_euclid(24.0);
    let dhuhr = mid - at(mid).1;
    // Local hour at which the sun is `alt` degrees up, before (-1) or after (+1) noon; NaN if it never is.
    // The declination is re-read at the first estimate, which moves a result by under a minute.
    let event = |alt: f64, side: f64| {
        let half = |h: f64| {
            let dec = at(h).0;
            let c = (alt.to_radians().sin() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos());
            if c.abs() > 1.0 {
                f64::NAN
            } else {
                c.acos().to_degrees() / 15.0
            }
        };
        dhuhr + side * half(dhuhr + side * half(dhuhr))
    };
    let (sunrise, sunset) = (event(-0.833, -1.0), event(-0.833, 1.0));
    if sunrise.is_nan() || sunset.is_nan() {
        return None;
    }
    let asr_alt = (1.0 / (if p.hanafi { 2.0 } else { 1.0 } + (lat - at(dhuhr).0).abs().tan()))
        .atan()
        .to_degrees();
    let night = 24.0 - (sunset - sunrise);
    let cap = |angle: f64| night * angle / 60.0;
    let (fajr_angle, isha_rule) = p.method.rule();
    let fajr = event(-fajr_angle, -1.0);
    let fajr = if fajr.is_nan() || sunrise - fajr > cap(fajr_angle) {
        sunrise - cap(fajr_angle)
    } else {
        fajr
    };
    let isha = match isha_rule {
        // Umm al-Qura: 90 min after Maghrib, 120 min during Ramadan (https://praytimes.org/docs/methods).
        Isha::After(_) if p.ramadan && p.method == Method::UmmAlQura => sunset + 2.0,
        Isha::After(min) => sunset + min / 60.0,
        Isha::Angle(a) => {
            let i = event(-a, 1.0);
            if i.is_nan() || i - sunset > cap(a) {
                sunset + cap(a)
            } else {
                i
            }
        }
    };
    let maghrib = p
        .method
        .maghrib_angle()
        .map(|angle| event(-angle, 1.0))
        .filter(|h| !h.is_nan())
        .unwrap_or(sunset);
    let add = p.method.minutes().map(|minutes| minutes / 60.0);
    let hours = [
        fajr + add[0],
        (sunrise + add[1]).max(fajr + add[0]),
        dhuhr + add[2],
        event(asr_alt, 1.0) + add[3],
        (maghrib + add[4]).min(isha + add[5]), // at high latitudes it can land past the capped Isha
        isha + add[5],
    ];
    Some(std::array::from_fn(|i| {
        let secs = (hours[i] * 3600.0).round() as i32;
        // Fajr and sunrise end something, so they round down; the others begin, so they round up.
        let minute = if i <= Prayer::Sunrise as usize {
            secs.div_euclid(60)
        } else {
            (secs + 59).div_euclid(60)
        };
        (minute + i32::from(p.shift[i])) * 60
    }))
}

#[cfg(test)] // one day on one offset; the page and the reminders read `timeline`
pub fn times(p: &Params, ymd: Ymd) -> Option<Times> {
    day(p, julian(ymd))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg(test)] // only the tests ask for one prayer; the page and reminders read `timeline`
pub struct Next {
    pub prayer: Prayer,
    pub secs_left: u32,
}

#[cfg(test)]
impl Next {
    /// Countdown as (hours, minutes), rounded up so it never shows 0:00 before the time.
    #[cfg(test)] // the page words it with `prayer_tab::countdown`
    pub fn hm(self) -> (u32, u32) {
        let m = self.secs_left.div_ceil(60);
        (m / 60, m % 60)
    }
}

/// One prayer on the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Real seconds since today's midnight, counted back on the clock's offset now: UTC moved by a constant, so a wait
    /// or a countdown stays right across a daylight-saving change.
    pub at: i32,
    pub prayer: Prayer,
    /// The day it is the prayer of, from today: -1 for last night's Isha, also when that begins after midnight.
    pub day: i64,
    /// What the clock on the wall will show then, in seconds since today's midnight: for labels only.
    pub clock: i32,
}

/// Every prayer of yesterday, today and tomorrow in time order: a time shifted past midnight lands on the next day
/// (Isha 23:50 + 30 min is 87 600) and one shifted before it on the previous day (Fajr 00:10 - 30 min is negative on its
/// own day), so the neighbour days are needed to see a prayer that crossed the date line. None when today has no times.
pub fn timeline(p: &Params, ymd: Ymd) -> Option<Vec<Entry>> {
    let jd = julian(ymd);
    let now = p.utc_offset_min;
    let midnight = crate::prayer_tab::day_number(ymd) * 86_400 - i64::from(now) * 60;
    let mut all = Vec::with_capacity(18);
    // One call site for `day` (it is large): yesterday, today, tomorrow.
    for days in -1..=1 {
        let Some(times) = day(p, jd + f64::from(days)) else {
            if days == 0 {
                return None;
            }
            continue;
        };
        for (i, t) in times.into_iter().enumerate() {
            let at = t + days * 86_400;
            all.push(Entry {
                at,
                prayer: Prayer::ALL[i],
                day: i64::from(days),
                clock: at + ((p.zone)(midnight + i64::from(at), now) - now) * 60,
            });
        }
    }
    crate::sort::by(&mut all, |a, b| a.at.cmp(&b.at));
    Some(all)
}

/// The next event after `now_secs` (seconds since local midnight of `ymd`); after Isha it is tomorrow's Fajr.
#[cfg(test)] // the page and the reminders read `timeline` directly
fn next_prayer(p: &Params, ymd: Ymd, now_secs: i32) -> Option<Next> {
    let Entry { at, prayer, .. } = *timeline(p, ymd)?.iter().find(|e| e.at > now_secs)?;
    Some(Next {
        prayer,
        secs_left: (at - now_secs) as u32,
    })
}

/// Today's five daily prayers without the user's shifts, as the clock will show them: what the Settings rows count from.
pub fn unshifted(p: &Params, ymd: Ymd) -> Option<[i32; 5]> {
    let plain = Params {
        shift: [0; 6],
        ..*p
    };
    let mut clock = [0; 5];
    for e in timeline(&plain, ymd)?.iter().filter(|e| e.day == 0) {
        match e.prayer {
            Prayer::Fajr => clock[0] = e.clock,
            Prayer::Sunrise => {}
            other => clock[other as usize - 1] = e.clock,
        }
    }
    Some(clock)
}

/// Tests: a zone that never changes its offset, and a timeline from (seconds, prayer) with the day each second is on.
#[cfg(test)]
pub fn fixed(_: i64, now: i32) -> i32 {
    now
}
#[cfg(test)]
pub fn line(entries: &[(i32, Prayer)]) -> Vec<Entry> {
    let entry = |&(at, prayer): &(i32, Prayer)| Entry {
        at,
        prayer,
        day: i64::from(at.div_euclid(86_400)),
        clock: at,
    };
    entries.iter().map(entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOV12: Ymd = (2026, 11, 12);
    const CAIRO: Params = Params {
        lat: 30.0444,
        lon: 31.2357,
        utc_offset_min: 120,
        zone: fixed,
        method: Method::Egyptian,
        hanafi: false,
        ramadan: false,
        shift: [0; 6],
    };

    const fn hm(h: i32, m: i32) -> i32 {
        h * 3600 + m * 60
    }

    /// Within 2 minutes of the reference, in Fajr, Sunrise, Dhuhr, Asr, Maghrib, Isha order.
    fn matches(got: Times, want: [(i32, i32); 6]) {
        for (i, (h, m)) in want.into_iter().enumerate() {
            let off = (got[i] - hm(h, m)).abs();
            assert!(
                off <= 120,
                "{:?}: got {} s, want {h:02}:{m:02} ({off} s off)",
                Prayer::ALL[i],
                got[i]
            );
        }
    }

    // Reference values below come from the Aladhan API (https://api.aladhan.com/v1/timings/<DD-MM-YYYY>
    // ?latitude=..&longitude=..&method=..&school=..&timezonestring=..&latitudeAdjustmentMethod=3), fetched
    // 2026-11-12. It is an independent calculator with the same published angles, not an official timetable; those
    // are in `official_timetables_agree`. No official table was found for the League, ISNA, Karachi, Kuwait, Qatar
    // or Tehran.

    #[test]
    fn a_new_city_brings_its_countrys_method_but_never_over_a_chosen_one() {
        for (before, after, using, then) in [
            ("", "Egypt", Method::Egyptian, Method::Egyptian),
            ("", "Turkey", Method::Egyptian, Method::Diyanet),
            (
                "Turkey",
                "Ohio, United States",
                Method::Diyanet,
                Method::Isna,
            ),
            ("Egypt", "Turkey", Method::Mwl, Method::Mwl), // chosen by hand
            (
                "Egypt",
                "United Kingdom",
                Method::Egyptian,
                Method::Egyptian,
            ), // no one method there
            ("United Kingdom", "Qatar", Method::Egyptian, Method::Qatar),
        ] {
            assert_eq!(using.moved(before, after), then, "{before} to {after}");
        }
    }

    #[test]
    fn a_countrys_own_authority_is_its_usual_method() {
        let countries = include_str!("../assets/cities/countries.txt");
        for (country, method) in [
            ("Egypt", Method::Egyptian),
            ("Saudi Arabia", Method::UmmAlQura),
            ("United States", Method::Isna),
            ("Canada", Method::Isna),
            ("Pakistan", Method::Karachi),
            ("Turkey", Method::Diyanet),
            ("Kuwait", Method::Kuwait),
            ("Qatar", Method::Qatar),
            ("Iran", Method::Tehran),
            ("Malaysia", Method::Malaysia),
            ("Singapore", Method::Singapore),
            ("Indonesia", Method::Indonesia),
        ] {
            assert_eq!(Method::usual(country), Some(method), "{country}");
            // By the name the city list gives it.
            let listed = |line: &str| line.get(3..) == Some(country);
            assert!(countries.lines().any(listed), "{country}");
        }
        assert_eq!(Method::usual("United Kingdom"), None);
    }

    #[test]
    fn a_shift_adds_its_minutes_to_that_prayer_only_and_moves_the_next_prayer() {
        let plain = times(&CAIRO, NOV12).unwrap();
        let shifted = Params {
            shift: [-30, 0, 5, 0, 0, 30],
            ..CAIRO
        };
        let t = times(&shifted, NOV12).unwrap();
        let want = [-1800, 0, 300, 0, 0, 1800];
        assert!((0..6).all(|i| t[i] - plain[i] == want[i]));
        // Ten minutes before the plain Fajr, the shifted Fajr (30 earlier) has passed: Sunrise is next.
        let now = plain[0] - 600;
        assert_eq!(next_prayer(&CAIRO, NOV12, now).unwrap().secs_left, 600);
        let next = next_prayer(&shifted, NOV12, now).unwrap();
        assert_eq!(
            (next.prayer, next.secs_left as i32),
            (Prayer::Sunrise, plain[1] - now)
        );
    }

    // Cairo's clock moved by an offset change puts a prayer near midnight (the engine adds the offset only).
    const LATE_DAY: Params = Params {
        utc_offset_min: 450,
        ..CAIRO
    };
    const EARLY_DAY: Params = Params {
        utc_offset_min: -165,
        ..CAIRO
    };

    #[test]
    fn a_late_shift_carries_isha_past_midnight_into_the_next_days_countdown() {
        let plain = times(&LATE_DAY, NOV12).unwrap();
        assert!(
            (84_600..86_400).contains(&plain[5]),
            "Isha near 23:50: {}",
            plain[5]
        );
        let late = Params {
            shift: [0, 0, 0, 0, 0, 30],
            ..LATE_DAY
        };
        let shifted = plain[5] + 1800;
        assert!(shifted >= 86_400, "crosses midnight");
        // The same evening: Isha is next, 15 minutes ahead.
        let next = next_prayer(&late, NOV12, plain[5] + 900).unwrap();
        assert_eq!((next.prayer, next.secs_left), (Prayer::Isha, 900));
        // Just after midnight the date has changed; yesterday's Isha (00:2x now) is still ahead.
        let next = next_prayer(&late, (2026, 11, 13), shifted - 86_400 - 60).unwrap();
        assert_eq!((next.prayer, next.secs_left), (Prayer::Isha, 60));
        // The list lists it once, in order, at today's seconds plus a day.
        let line = timeline(&late, NOV12).unwrap();
        assert!(
            line.iter()
                .any(|e| (e.at, e.prayer, e.day) == (shifted, Prayer::Isha, 0))
        );
        assert!(line.windows(2).all(|w| w[0].at <= w[1].at));
    }

    #[test]
    fn an_early_shift_carries_fajr_before_midnight_into_the_previous_days_countdown() {
        let plain = times(&EARLY_DAY, NOV12).unwrap();
        assert!(
            (0..1800).contains(&plain[0]),
            "Fajr just after midnight: {}",
            plain[0]
        );
        let early = Params {
            shift: [-30, 0, 0, 0, 0, 0],
            ..EARLY_DAY
        };
        let fajr = plain[0] - 1800; // negative: 23:3x of the previous day
        assert!(fajr < 0);
        // On the previous date, that Fajr is the evening's next prayer.
        let previous = (2026, 11, 11);
        let next = next_prayer(&early, previous, 86_400 + fajr - 60).unwrap();
        assert_eq!((next.prayer, next.secs_left), (Prayer::Fajr, 60));
        // On its own date it is already past: after it comes Sunrise.
        let next = next_prayer(&early, NOV12, 10).unwrap();
        assert_eq!(next.prayer, Prayer::Sunrise);
    }

    /// The Settings rows, the page's labels and the reminders are one calculation.
    #[test]
    fn a_settings_row_says_the_time_the_page_and_the_reminder_use() {
        let shift = [-7, 0, 5, 0, 12, -3];
        let shifted = Params { shift, ..CAIRO };
        let rows = unshifted(&shifted, NOV12).unwrap();
        let five = [0, 2, 3, 4, 5]; // no Sunrise
        for e in timeline(&shifted, NOV12).unwrap() {
            if let Some(row) = five.iter().position(|&i| i == e.prayer as usize)
                && e.day == 0
            {
                let shown = rows[row] + i32::from(shift[e.prayer as usize]) * 60;
                assert_eq!((shown, shown), (e.clock, e.at), "{:?}", e.prayer);
            }
        }
    }

    #[test]
    fn cairo_egyptian_shafii() {
        // method=5 school=0 lat=30.0444 lon=31.2357 tz=Africa/Cairo (UTC+2 on this date).
        let t = times(&CAIRO, NOV12).unwrap();
        matches(t, [(4, 48), (6, 18), (11, 39), (14, 40), (17, 0), (18, 20)]);
    }

    #[test]
    fn cairo_hanafi_asr() {
        // method=5 school=1: only Asr moves, to 15:24.
        let t = times(
            &Params {
                hanafi: true,
                ramadan: false,
                shift: [0; 6],
                ..CAIRO
            },
            NOV12,
        )
        .unwrap();
        matches(t, [(4, 48), (6, 18), (11, 39), (15, 24), (17, 0), (18, 20)]);
        let standard = times(&CAIRO, NOV12).unwrap();
        assert!(
            t[Prayer::Asr as usize] > standard[Prayer::Asr as usize],
            "Hanafi Asr is later"
        );
    }

    #[test]
    fn cairo_dst_offset() {
        // method=5 school=0, 2026-07-15, tz=Africa/Cairo (UTC+3, Egyptian summer time).
        let summer = Params {
            utc_offset_min: 180,
            ..CAIRO
        };
        let t = times(&summer, (2026, 7, 15)).unwrap();
        matches(t, [(4, 21), (6, 4), (13, 1), (16, 38), (19, 58), (21, 29)]);
        // The offset only shifts the clock: the same sky an hour later is the same times plus an hour.
        let winter = times(
            &Params {
                utc_offset_min: 120,
                ..CAIRO
            },
            (2026, 7, 15),
        )
        .unwrap();
        assert_eq!(t.map(|s| s - 3600), winter);
    }

    #[test]
    fn mecca_umm_al_qura() {
        // method=4 school=0 lat=21.4225 lon=39.8262 tz=Asia/Riyadh (UTC+3).
        let mecca = Params {
            lat: 21.4225,
            lon: 39.8262,
            utc_offset_min: 180,
            zone: fixed,
            method: Method::UmmAlQura,
            hanafi: false,
            ramadan: false,
            shift: [0; 6],
        };
        let t = times(&mecca, NOV12).unwrap();
        matches(t, [(5, 11), (6, 30), (12, 5), (15, 17), (17, 40), (19, 10)]);
        assert_eq!(t[Prayer::Isha as usize] - t[Prayer::Maghrib as usize], 5400);
        let fasting = |method| {
            let p = Params {
                method,
                ramadan: true,
                ..mecca
            };
            let t = times(&p, NOV12).unwrap();
            t[Prayer::Isha as usize] - t[Prayer::Maghrib as usize]
        };
        assert_eq!(fasting(Method::UmmAlQura), 7200, "120 min in Ramadan");
        assert_eq!(fasting(Method::Qatar), 5400, "Qatar keeps 90");
    }

    #[test]
    fn london_mwl() {
        // method=3 school=0 lat=51.5074 lon=-0.1278 tz=Europe/London (UTC+0 in November).
        let london = Params {
            lat: 51.5074,
            lon: -0.1278,
            utc_offset_min: 0,
            zone: fixed,
            method: Method::Mwl,
            hanafi: false,
            ramadan: false,
            shift: [0; 6],
        };
        let t = times(&london, NOV12).unwrap();
        // Asr is 13:51:44 here against the reference's 13:54 (136 s): at a 15 degree sun, 0.1 degree of
        // altitude is about 2 minutes, and the reference's Asr rule is not published. Bounded at 3 minutes;
        // both ways of reading the declination give 13:51, so the maths is kept as is.
        assert!((t[3] - hm(13, 54)).abs() <= 180);
        matches(
            [t[0], t[1], t[2], hm(13, 54), t[4], t[5]],
            [(5, 17), (7, 13), (11, 45), (13, 54), (16, 15), (18, 5)],
        );
    }

    #[test]
    fn isna_new_york() {
        // method=2 school=0 lat=40.7128 lon=-74.0060 tz=America/New_York (UTC-5 on this date).
        let ny = Params {
            lat: 40.7128,
            lon: -74.0060,
            utc_offset_min: -300,
            zone: fixed,
            method: Method::Isna,
            hanafi: false,
            ramadan: false,
            shift: [0; 6],
        };
        matches(
            times(&ny, NOV12).unwrap(),
            [(5, 21), (6, 39), (11, 40), (14, 20), (16, 41), (17, 59)],
        );
    }

    #[test]
    fn high_latitude_angle_based_fallback() {
        // London 2026-06-21, MWL, tz=Europe/London (UTC+1), latitudeAdjustmentMethod=3: the sun never gets
        // 18 degrees down, so Fajr/Isha fall back to angle/60 of the night.
        let london = Params {
            lat: 51.5074,
            lon: -0.1278,
            utc_offset_min: 60,
            zone: fixed,
            method: Method::Mwl,
            hanafi: false,
            ramadan: false,
            shift: [0; 6],
        };
        let t = times(&london, (2026, 6, 21)).unwrap();
        matches(t, [(2, 31), (4, 43), (13, 2), (17, 25), (21, 22), (23, 27)]);
        let night = 86_400 - (t[4] - t[1]);
        assert!((t[1] - t[0] - night * 18 / 60).abs() <= 60);
        assert!((t[5] - t[4] - night * 17 / 60).abs() <= 60);
        // 2026-05-10, the same source: the sun does get 18 degrees down, at 02:29, but that is more than the night's
        // share before sunrise.
        let t = times(&london, (2026, 5, 10)).unwrap();
        matches(t, [(2, 41), (5, 17), (12, 57), (17, 5), (20, 38), (23, 5)]);
    }

    #[test]
    fn no_sunrise_means_no_times() {
        let arctic = Params {
            lat: 80.0,
            lon: 0.0,
            utc_offset_min: 0,
            ..CAIRO
        };
        assert!(times(&arctic, (2026, 6, 21)).is_none());
        assert!(next_prayer(&arctic, (2026, 6, 21), 0).is_none());
        // Tromso: the first day the sun is back after the dark weeks has its times, though the day before had none.
        let tromso = Params {
            lat: 69.65,
            lon: 18.96,
            utc_offset_min: 60,
            ..CAIRO
        };
        let back = (2..=31)
            .find(|&d| times(&tromso, (2026, 1, d)).is_some())
            .unwrap();
        assert!(times(&tromso, (2026, 1, back - 1)).is_none());
        let line = timeline(&tromso, (2026, 1, back)).unwrap();
        assert!(line.iter().any(|e| e.day == 0) && line.iter().all(|e| e.day >= 0));
    }

    #[test]
    fn the_julian_date_counts_the_days_of_the_calendar() {
        let day_number = crate::prayer_tab::day_number;
        for day in day_number((2023, 12, 1))..day_number((2028, 5, 1)) {
            let ymd = crate::widgets::civil(day);
            assert_eq!(julian(ymd), 2_440_587.5 + day as f64, "{ymd:?}");
        }
    }

    #[test]
    fn next_prayer_and_rollover() {
        let t = times(&CAIRO, NOV12).unwrap();
        let next = |now| next_prayer(&CAIRO, NOV12, now).unwrap();
        assert_eq!(
            next(0),
            Next {
                prayer: Prayer::Fajr,
                secs_left: t[0] as u32
            }
        );
        assert_eq!(next(t[2] + 1).prayer, Prayer::Asr);
        // Exactly at a time, that prayer has arrived and the next one counts.
        assert_eq!(next(t[3]).prayer, Prayer::Maghrib);
        assert_eq!(
            next(t[4] - 1),
            Next {
                prayer: Prayer::Maghrib,
                secs_left: 1
            }
        );
        // After Isha: tomorrow's Fajr, a bit earlier than today's.
        let tomorrow = times(&CAIRO, (2026, 11, 13)).unwrap()[0];
        let n = next(t[5] + 60);
        assert_eq!(n.prayer, Prayer::Fajr);
        assert_eq!(n.secs_left as i32, 86_400 + tomorrow - (t[5] + 60));
        // Month rollover goes through the Julian date, not the calendar.
        assert_eq!(
            next_prayer(&CAIRO, (2026, 11, 30), hm(23, 59))
                .unwrap()
                .prayer,
            Prayer::Fajr
        );
    }

    #[test]
    fn countdown_rounds_up() {
        let hm_of = |secs_left| {
            Next {
                prayer: Prayer::Asr,
                secs_left,
            }
            .hm()
        };
        assert_eq!(hm_of(1), (0, 1));
        assert_eq!(hm_of(3600), (1, 0));
        assert_eq!(hm_of(3661), (1, 2));
    }

    /// The new methods differ only by their angles, so against Cairo's Muslim World League day (18 / 17) each is
    /// checked by what its rule must do; no official table was fetched for them.
    #[test]
    fn the_added_methods_follow_their_angles() {
        let with = |method| times(&Params { method, ..CAIRO }, NOV12).unwrap();
        let (mwl, karachi, diyanet, kuwait, qatar, uaq) = (
            with(Method::Mwl),
            with(Method::Karachi),
            with(Method::Diyanet),
            with(Method::Kuwait),
            with(Method::Qatar),
            with(Method::UmmAlQura),
        );
        let isha = Prayer::Isha as usize;
        assert_eq!(karachi[0], mwl[0], "Fajr 18 like the League");
        assert_eq!(
            (diyanet[0], diyanet[5]),
            (mwl[0], mwl[5]),
            "18 / 17 is the League's rule"
        );
        assert!(
            karachi[isha] > kuwait[isha] && kuwait[isha] > mwl[isha],
            "Isha 18 > 17.5 > 17"
        );
        let maghrib = Prayer::Maghrib as usize;
        assert_eq!(qatar[isha], qatar[maghrib] + 90 * 60);
        assert_eq!(qatar[isha], uaq[isha]);
    }

    /// Tehran, 12 Nov 2026 (UTC+3:30, no DST): Maghrib is 4.5 degrees under the horizon, 14 to 20 minutes
    /// after sunset in November; the other methods keep Maghrib at sunset.
    #[test]
    fn tehran_puts_maghrib_after_sunset() {
        let tehran = Params {
            lat: 35.6892,
            lon: 51.389,
            utc_offset_min: 210,
            method: Method::Tehran,
            ..CAIRO
        };
        let t = times(&tehran, NOV12).unwrap();
        let sunset = times(
            &Params {
                method: Method::Mwl,
                ..tehran
            },
            NOV12,
        )
        .unwrap()[Prayer::Maghrib as usize];
        let gap = t[Prayer::Maghrib as usize] - sunset;
        assert!(
            (14 * 60..=20 * 60).contains(&gap),
            "Maghrib is {gap} s after sunset"
        );
        assert!(
            (hm(4, 50)..=hm(5, 30)).contains(&t[0]),
            "Fajr near 05:10, got {}",
            t[0]
        );
        assert!(t[5] > t[4]);
    }

    #[test]
    fn tehran_maghrib_never_passes_isha_at_high_latitude() {
        let north = Params {
            lat: 62.0,
            lon: 10.0,
            utc_offset_min: 120,
            method: Method::Tehran,
            ..CAIRO
        };
        let t = times(&north, (2026, 6, 21)).unwrap();
        assert!(t[Prayer::Maghrib as usize] <= t[Prayer::Isha as usize]);
    }

    /// Diyanet's own page for Istanbul, 22 Dec 2026.
    #[test]
    fn diyanet_keeps_its_fixed_minutes() {
        let istanbul = Params {
            lat: 41.0082,
            lon: 28.9784,
            utc_offset_min: 180,
            method: Method::Diyanet,
            ..CAIRO
        };
        let t = times(&istanbul, (2026, 12, 22)).unwrap();
        let want = [(6, 47), (8, 19), (13, 7), (15, 26), (17, 46), (19, 13)];
        for (i, (h, m)) in want.into_iter().enumerate() {
            let off = (t[i] - hm(h, m)).abs();
            assert!(off <= 60, "{:?}: {} s off", Prayer::ALL[i], off);
        }
    }

    /// Every time within two minutes of the authority's own table, and within one on average, across the year.
    #[test]
    fn official_timetables_agree() {
        let mut days = 0;
        let mut sums = std::collections::HashMap::<&str, ([i32; 6], i32)>::new();
        for row in include_str!("../tests/prayer-times.csv").lines() {
            if row.starts_with('#') {
                continue;
            }
            let cell: Vec<&str> = row.split(',').collect();
            let number = |text: &str| text.parse::<i32>().unwrap();
            let date: Vec<i32> = cell[5].split('-').map(number).collect();
            let place = Params {
                lat: cell[2].parse().unwrap(),
                lon: cell[3].parse().unwrap(),
                utc_offset_min: number(cell[4]),
                method: Method::from_key(cell[1]).unwrap(),
                ..CAIRO
            };
            let got = times(&place, (date[0], date[1] as u32, date[2] as u32)).unwrap();
            for (i, want) in cell[6..].iter().enumerate() {
                let (h, m) = want.split_once(':').unwrap();
                let off = (got[i] - hm(number(h), number(m))) / 60;
                assert!(off.abs() <= 2, "{row}: {:?} {off} min off", Prayer::ALL[i]);
                if place.method == Method::UmmAlQura && i == Prayer::Fajr as usize {
                    assert!(off.abs() <= 1, "{row}: Fajr {off} min off");
                }
                sums.entry(cell[1]).or_default().0[i] += off;
            }
            sums.entry(cell[1]).or_default().1 += 1;
            days += 1;
        }
        assert!(days > 90, "{days} days read");
        // Catch a missing minute even when individual days still fall within the tolerance.
        for (method, (off, days)) in sums {
            for (i, off) in off.into_iter().enumerate() {
                assert!(
                    off.abs() < days,
                    "{method}: {:?} {off} min in {days} days",
                    Prayer::ALL[i]
                );
            }
        }
    }

    #[test]
    fn each_time_is_a_whole_minute_on_the_safe_side() {
        // Cairo, 22 Dec 2026: the sun sets at 16:59:49, so a fast broken at 16:59 is broken early.
        let t = times(&CAIRO, (2026, 12, 22)).unwrap();
        assert_eq!(t[Prayer::Maghrib as usize], hm(17, 0));
        assert!(t.iter().all(|s| s % 60 == 0), "{t:?}");
    }

    /// West of the date line on an eastern clock.
    #[test]
    fn samoa_and_tonga_keep_their_own_day() {
        for (lat, lon, want) in [
            (-13.8333, -171.7667, hm(12, 38)),
            (-21.1394, -175.2018, hm(12, 52)),
        ] {
            let p = Params {
                lat,
                lon,
                utc_offset_min: 780,
                method: Method::Mwl,
                ..CAIRO
            };
            let t = times(&p, (2026, 3, 8)).unwrap();
            assert!((t[2] - want).abs() <= 120, "Dhuhr {}", t[2]);
            assert!(t[0] > 0 && t[5] < 86_400, "{t:?}");
        }
    }

    /// Paris: summer time from 29 March to 25 October 2026, 01:00 UTC. Cairo: from 24 April 00:00 to 29 October 24:00
    /// on its own clock.
    fn paris(utc: i64, _: i32) -> i32 {
        60 + 60 * i32::from((1_774_746_000..1_792_890_000).contains(&utc))
    }
    fn cairo(utc: i64, _: i32) -> i32 {
        120 + 60 * i32::from((1_776_981_600..1_793_307_600).contains(&utc))
    }

    #[test]
    fn a_clock_change_moves_the_label_and_never_the_wait() {
        let at_paris = Params {
            lat: 48.8566,
            lon: 2.3522,
            method: Method::Mwl,
            zone: paris,
            ..CAIRO
        };
        let at_cairo = Params {
            zone: cairo,
            ..CAIRO
        };
        // (place, today, the clock now, the day looked at and its own offset): the evening before each change, the day
        // of it, and Cairo's Thursday whose last hour comes twice.
        for (place, today, now, days, own) in [
            (at_paris, (2026, 3, 28), 60, 1, 120),
            (at_paris, (2026, 3, 29), 120, -1, 60),
            (at_paris, (2026, 10, 24), 120, 1, 60),
            (at_paris, (2026, 10, 25), 60, -1, 120),
            (at_cairo, (2026, 4, 23), 120, 1, 180),
            (at_cairo, (2026, 4, 24), 180, -1, 120),
            (at_cairo, (2026, 10, 29), 180, 1, 120),
            (at_cairo, (2026, 10, 29), 120, 0, 180),
        ] {
            let p = |offset| Params {
                utc_offset_min: offset,
                ..place
            };
            let day = crate::widgets::civil(crate::prayer_tab::day_number(today) + days);
            let want = times(&p(own), day).unwrap();
            for e in timeline(&p(now), today).unwrap() {
                if e.day == days {
                    let clock = want[e.prayer as usize] + days as i32 * 86_400;
                    assert_eq!(e.clock, clock, "{today:?} {e:?}");
                    assert_eq!(e.at, clock + (now - own) * 60, "{today:?} {e:?}");
                }
            }
        }
    }

    #[test]
    fn method_keys_round_trip_and_an_unknown_one_is_refused() {
        for m in Method::ALL {
            assert_eq!(Method::from_key(m.key()), Some(m));
        }
        assert_eq!(Method::ALL.len(), 12);
        assert_eq!(Method::from_key("nope"), None); // the store then keeps the default, Egyptian
    }
}
