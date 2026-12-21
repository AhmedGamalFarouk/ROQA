//! Dock widget readings and preferences.
use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetPreferences {
    /// Network speed in bits per second.
    pub net_bits: bool,
    /// The Disk tile's drive letter (upper case); `None` is the system drive.
    pub disk_drive: Option<u8>,
    /// Battery percent at or under which the tile and the pill warn (0: only Windows' own low flag).
    pub low_at: u8,
    /// The week strip starts on Sunday.
    pub week_sunday: bool,
    /// The Calendar shows ISO week numbers.
    pub week_numbers: bool,
    /// A bolt in the closed pill while the battery is low.
    pub pill_low: bool,
    /// Which dates the Calendar and the Today tile put first.
    pub cal_dates: CalDates,
}

/// The Calendar's date mode (`caldate=h|g|o|i`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CalDates {
    Hijri,
    #[default]
    Gregorian,
    Only,
    HijriOnly,
}

impl CalDates {
    pub const ALL: [Self; 4] = [Self::Hijri, Self::Gregorian, Self::Only, Self::HijriOnly];
    pub const LABELS: [&'static str; 4] = [
        "Hijri first",
        "Gregorian first",
        "Gregorian only",
        "Hijri only",
    ];
    pub fn key(self) -> &'static str {
        ["h", "g", "o", "i"][self as usize]
    }
    pub fn label(self) -> &'static str {
        Self::LABELS[self as usize]
    }
    pub fn switch_label(self) -> &'static str {
        match self {
            Self::Gregorian | Self::Hijri => "Both dates",
            _ => self.label(),
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Gregorian | Self::Hijri => Self::Only,
            Self::Only => Self::HijriOnly,
            Self::HijriOnly => Self::Gregorian,
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

impl Default for WidgetPreferences {
    fn default() -> Self {
        Self {
            net_bits: false,
            disk_drive: None,
            low_at: 20,
            week_sunday: false,
            week_numbers: false,
            pill_low: true,
            cal_dates: CalDates::default(),
        }
    }
}

/// How often the system tiles are read while they show.
pub const STATS_STEP: Duration = Duration::from_secs(1);

/// CPU in use and network speed: differences between two samples `STATS_STEP` apart, taken only while an
/// open dock popup shows the tiles (`Desktop::refresh_stats`); dropped when it closes.
#[derive(Clone, Copy, Default)]
pub struct Stats {
    last: Option<Sample>,
    pub cpu: Option<u32>,
    /// Bytes per second down and up.
    pub net: Option<(u64, u64)>,
}

#[derive(Clone, Copy)]
struct Sample {
    at: Instant,
    /// Idle and total processor time (100 ns units).
    cpu: Option<(u64, u64)>,
    /// Bytes received and sent by the physical adapters.
    net: Option<(u64, u64)>,
}

impl Stats {
    /// Reads once the step is due; true when it did (the tiles repaint).
    pub fn sample(&mut self, now: Instant) -> bool {
        if self.deadline().is_some_and(|due| now < due) {
            return false;
        }
        let next = Sample {
            at: now,
            cpu: cpu_times(),
            net: net_bytes(),
        };
        if let Some(last) = self.last {
            (self.cpu, self.net) = rates(last, next);
        }
        self.last = Some(next);
        true
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.last.map(|sample| sample.at + STATS_STEP)
    }
}

#[derive(Default)]
pub struct SystemSample {
    pub counters: Stats,
    pub memory: Option<Usage>,
    pub disk: Option<Usage>,
}

type Answer = (Instant, SystemSample);
static SYSTEM_ANSWER: Mutex<Option<Answer>> = Mutex::new(None);
static SYSTEM_BUSY: AtomicBool = AtomicBool::new(false);
const SYSTEM_READY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 121;

pub fn request_system(opened: Instant, mut counters: Stats, drive: Option<u8>) -> bool {
    if SYSTEM_BUSY.swap(true, Ordering::AcqRel) {
        return true;
    }
    // SAFETY: reads the host thread ID without pointers.
    let host = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    let sent = std::thread::Builder::new()
        .name("roqa-system-reading".into())
        .spawn(move || {
            counters.sample(Instant::now());
            let sample = SystemSample {
                counters,
                memory: memory(),
                disk: disk(drive),
            };
            *SYSTEM_ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some((opened, sample));
            SYSTEM_BUSY.store(false, Ordering::Release);
            let _ = crate::native_window::post_wake(host, SYSTEM_READY);
        })
        .is_ok();
    if !sent {
        SYSTEM_BUSY.store(false, Ordering::Release);
    }
    sent
}

pub fn system_answer() -> Option<Answer> {
    SYSTEM_ANSWER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

fn rates(a: Sample, b: Sample) -> (Option<u32>, Option<(u64, u64)>) {
    let cpu = a
        .cpu
        .zip(b.cpu)
        .and_then(|((idle0, total0), (idle1, total1))| {
            let total = total1.saturating_sub(total0);
            let busy = total.saturating_sub(idle1.saturating_sub(idle0));
            (total > 0).then(|| (busy * 100 / total).min(100) as u32)
        });
    let seconds = b.at.saturating_duration_since(a.at).as_secs_f64();
    let net = a
        .net
        .zip(b.net)
        .filter(|_| seconds > 0.0)
        .map(|((down0, up0), (down1, up1))| {
            let per_second = |from: u64, to: u64| (to.saturating_sub(from) as f64 / seconds) as u64;
            (per_second(down0, down1), per_second(up0, up1))
        });
    (cpu, net)
}

fn cpu_times() -> Option<(u64, u64)> {
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let (mut idle, mut kernel, mut user) = Default::default();
    // SAFETY: three live out values.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // Kernel time includes the idle time.
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}

fn net_bytes() -> Option<(u64, u64)> {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: the API allocates the table; it is read only while alive and freed once below.
    unsafe {
        GetIfTable2(&mut table).ok().ok()?;
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        // Physical adapters only (hardware, not a filter layer), so one transfer is counted once.
        let total = rows
            .iter()
            .filter(|row| row.InterfaceAndOperStatusFlags._bitfield & 0b11 == 0b01)
            .fold((0u64, 0u64), |(down, up), row| {
                (down + row.InOctets, up + row.OutOctets)
            });
        FreeMibTable(table.cast());
        Some(total)
    }
}

/// "2.4 MB/s", or "19 Mb/s" in bits: a speed in the units the tile shows.
pub fn speed(bytes_per_second: u64, bits: bool) -> String {
    let (unit, value) = if bits {
        ('b', bytes_per_second as f64 * 8.0 / 1000.0)
    } else {
        ('B', bytes_per_second as f64 / 1024.0)
    };
    let step = if bits { 1000.0 } else { 1024.0 };
    if value < 1000.0 {
        format!("{value:.0} K{unit}/s")
    } else if value < 1000.0 * step {
        format!("{:.1} M{unit}/s", value / step)
    } else {
        format!("{:.1} G{unit}/s", value / step / step)
    }
}

/// A usage tile's reading: percent in use and one line of detail.
pub struct Usage {
    pub percent: u32,
    pub detail: String,
}

fn gigabytes(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1u32 << 30)
}

/// "6.2 of 16 GB" and the percent it is, or `None` for an empty total.
fn usage(used: u64, total: u64) -> Option<Usage> {
    (total > 0).then(|| Usage {
        percent: (used * 100 / total).min(100) as u32,
        detail: format!("{:.1} of {:.0} GB", gigabytes(used), gigabytes(total)),
    })
}

/// Physical memory in use, read when the tile is drawn (no timer).
pub fn memory() -> Option<Usage> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a live, sized out value.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    usage(
        status.ullTotalPhys - status.ullAvailPhys,
        status.ullTotalPhys,
    )
}

/// The fixed drives' letters, read when Settings lists them.
pub fn fixed_drives() -> Vec<u8> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    use windows::core::HSTRING;
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (b'A'..=b'Z')
        .filter(|letter| mask >> (letter - b'A') & 1 == 1)
        // SAFETY: the root string outlives the call. 3 is DRIVE_FIXED.
        .filter(|&letter| unsafe { GetDriveTypeW(&HSTRING::from(format!("{}:\\", letter as char))) } == 3)
        .collect()
}

/// A drive's space in use (the chosen one, else the system drive), read when the tile is drawn.
pub fn disk(letter: Option<u8>) -> Option<Usage> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};
    let drive = letter.map_or_else(
        || std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()),
        |letter| format!("{}:", letter as char),
    );
    let root = HSTRING::from(format!("{drive}\\"));
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: `root` and both out values outlive the call.
    unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None) }.ok()?;
    usage(total.saturating_sub(free), total)
}

/// Monday-first day numbers for the week containing a valid local date.
fn week_numbers(year: u16, month: u16, day: u16, sunday_first_weekday: u16) -> [u16; 7] {
    let today = (sunday_first_weekday + 6) % 7;
    let previous_month = if month == 1 { 12 } else { month - 1 };
    let previous_year = if month == 1 { year - 1 } else { year };
    let previous_days = month_days(previous_year, previous_month);
    let current_days = month_days(year, month);
    std::array::from_fn(|index| {
        let number = i32::from(day) + index as i32 - i32::from(today);
        if number < 1 {
            (number + i32::from(previous_days)) as u16
        } else if number > i32::from(current_days) {
            (number - i32::from(current_days)) as u16
        } else {
            number as u16
        }
    })
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Six weeks of a month, 42 cells in reading order: (day number, in this month). The first row is
/// `week_numbers` of the 1st, so the leading days come from the previous month; the tail runs into the next.
pub fn month_grid(year: u16, month: u16, sunday_first: bool) -> [(u16, bool); 42] {
    // Days since 1970-01-01 (a Thursday) to a Sunday-based weekday of the 1st.
    let first = (crate::prayer_tab::day_number((year.into(), month.into(), 1)) + 4).rem_euclid(7);
    let row = week_numbers(year, month, 1, (first as u16 + u16::from(sunday_first)) % 7);
    let lead = row.iter().position(|&day| day == 1).unwrap_or(0);
    let days = month_days(year, month);
    std::array::from_fn(|cell| match cell {
        0..7 => (row[cell], cell >= lead),
        _ => match (cell - lead + 1) as u16 {
            day if day <= days => (day, true),
            day => (day - days, false),
        },
    })
}

/// The civil date of a day number (`prayer_tab::day_number`, days since 1970-01-01).
pub fn civil(day: i64) -> crate::prayer::Ymd {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    (
        (yoe + era * 400 + i64::from(m <= 2)) as i32,
        m as u32,
        d as u32,
    )
}

/// `Sun 6 Dec`, or `6 Dec` without the weekday; the year follows only when it is not `this_year`.
pub fn date_label(day: i64, weekday: bool, this_year: i32) -> String {
    let (year, month, date) = civil(day);
    let mut text = format!("{date} {}", &MONTHS[month as usize - 1][..3]);
    if weekday {
        text.insert_str(
            0,
            &format!(
                "{} ",
                crate::prayer_tab::DAYS[(day + 4).rem_euclid(7) as usize]
            ),
        );
    }
    if year != this_year {
        text.push_str(&format!(" {year}"));
    }
    text
}

/// The ISO 8601 week of the week holding `thursday` (a day number on a Thursday): a Thursday is always in its
/// own ISO year, so the week is how many Thursdays that year has had.
pub fn iso_week(thursday: i64) -> u8 {
    let year = civil(thursday).0;
    ((thursday - crate::prayer_tab::day_number((year, 1, 1))) / 7 + 1) as u8
}

fn month_days(year: u16, month: u16) -> u16 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The first letters of each Hijri month, for the small line of a month's first day.
const HIJRI_TAGS: [&str; 12] = [
    "Muh", "Saf", "Rab1", "Rab2", "Jum1", "Jum2", "Raj", "Sha", "Ram", "Shw", "DhQ", "DhH",
];

/// A Hijri date of the Gregorian day number `day`, read through `prayer_os::hijri` (so the adjustment applies).
pub fn hijri_of(day: i64) -> Option<crate::prayer_tab::Hijri> {
    crate::prayer_os::hijri(civil(day)).and_then(|text| crate::prayer_tab::hijri_fields(&text))
}

pub struct CalendarMonth {
    pub first: i64,
    pub days: u16,
    pub mode: CalDates,
    hijri: Option<crate::prayer_tab::Hijri>,
}

impl CalendarMonth {
    pub fn at(anchor: i64, mode: CalDates) -> Self {
        if mode == CalDates::HijriOnly
            && let Some(date @ (day, ..)) = hijri_of(anchor)
        {
            let first = anchor + 1 - i64::from(day);
            if let Some((last, ..)) = hijri_of(first + 29) {
                return Self {
                    first,
                    days: if last == 1 { 29 } else { 30 },
                    mode,
                    hijri: Some(date),
                };
            }
        }
        let (year, month, day) = civil(anchor);
        let first = anchor + 1 - i64::from(day);
        let hijri = match mode {
            CalDates::Hijri | CalDates::Gregorian => hijri_of(first + 14),
            _ => None,
        };
        Self {
            first,
            days: month_days(year as u16, month as u16),
            mode: if hijri.is_some() {
                mode
            } else {
                CalDates::Only
            },
            hijri,
        }
    }

    pub fn title(&self) -> String {
        let (year, month, _) = civil(self.first);
        month_title(self.mode, (year as u16, month as u16), self.hijri)
    }

    pub fn grid(&self, sunday: bool) -> [(u16, bool); 42] {
        if self.mode != CalDates::HijriOnly {
            let (year, month, _) = civil(self.first);
            return month_grid(year as u16, month as u16, sunday);
        }
        let lead = (self.first + 3 + i64::from(sunday)).rem_euclid(7) as usize;
        std::array::from_fn(|index| {
            let day = (index + 1).saturating_sub(lead) as u16;
            (day, (1..=self.days).contains(&day))
        })
    }

    pub fn contains(&self, day: i64) -> bool {
        (self.first..self.first + i64::from(self.days)).contains(&day)
    }
}

/// The Calendar's month bar text: `title` and, in the two-date modes, the other calendar's month as a caption after
/// a tab. The Hijri month is the one of the 15th, so the title does not flip half way through the month.
pub fn month_title(
    mode: CalDates,
    (year, month): (u16, u16),
    mid: Option<crate::prayer_tab::Hijri>,
) -> String {
    let name = MONTHS[usize::from(month) - 1];
    let Some((_, hijri_month, hijri_year)) = mid.filter(|_| mode != CalDates::Only) else {
        return format!("{name} {year}");
    };
    let hijri = format!(
        "{} {hijri_year}",
        crate::prayer_tab::MONTHS[hijri_month as usize - 1]
    );
    match mode {
        CalDates::HijriOnly => hijri,
        CalDates::Hijri => format!("{hijri}\t{} {year}", &name[..3]),
        _ => format!("{name} {year}\t{hijri}"),
    }
}

/// One Calendar cell in a two-date mode: the Gregorian day to click (empty outside the month), the big number and
/// the small one, joined by `CELL_SEP`. The small line of a Hijri month's first day is that month's tag.
pub fn dual_cell(
    mode: CalDates,
    (day, inside): (u16, bool),
    hijri: Option<crate::prayer_tab::Hijri>,
) -> String {
    let sep = crate::dock_menu::CELL_SEP;
    let (hijri_day, tag) = match hijri {
        Some((1, month, _)) => (1.to_string(), HIJRI_TAGS[month as usize - 1].to_owned()),
        Some((d, ..)) => (d.to_string(), String::new()),
        None => (String::new(), String::new()),
    };
    let (big, small) = match mode {
        CalDates::Hijri => (hijri_day, day.to_string()),
        _ => (day.to_string(), hijri_day),
    };
    let small = if tag.is_empty() { small } else { tag };
    format!(
        "{}{sep}{big}{sep}{small}",
        if inside {
            day.to_string()
        } else {
            String::new()
        }
    )
}

/// The Hijri date of a picked day or range, for the selection's heading: "5 Rajab", "5 to 8 Rajab".
pub fn hijri_range(low: i64, high: Option<i64>) -> Option<String> {
    let (a, b) = (hijri_of(low)?, hijri_of(high.unwrap_or(low))?);
    // A range takes the short tags: next to "14 Dec to 17 Dec" the long names do not fit the 252 DIP row.
    let tag = |m: u32| HIJRI_TAGS[m as usize - 1];
    Some(match (high, a.1 == b.1) {
        (None, _) => format!("{} {}", a.0, crate::prayer_tab::MONTHS[a.1 as usize - 1]),
        (_, true) => format!("{} to {} {}", a.0, b.0, tag(a.1)),
        _ => format!("{} {} to {} {}", a.0, tag(a.1), b.0, tag(b.1)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_button_cycles_three_views_and_honours_a_saved_order() {
        let both = CalDates::default();
        assert_eq!(both, CalDates::Gregorian);
        assert_eq!(both.switch_label(), "Both dates");
        assert_eq!(CalDates::Hijri.next(), both.next());
        assert_eq!(both.next(), CalDates::Only);
        assert_eq!(both.next().next(), CalDates::HijriOnly);
        assert_eq!(both.next().next().next(), both);
        for mode in CalDates::ALL {
            assert_eq!(CalDates::from_key(mode.key()), Some(mode));
        }
    }

    #[test]
    fn hijri_only_months_keep_real_days_across_years_and_week_starts() {
        let anchor = crate::prayer_tab::day_number((2026, 12, 31));
        let mut shown = CalendarMonth::at(anchor, CalDates::HijriOnly);
        assert_eq!(shown.title(), "Rajab 1448");
        assert_eq!(civil(shown.first), (2026, 12, 10));
        assert!(shown.contains(anchor));
        for _ in 0..13 {
            for sunday in [false, true] {
                let grid = shown.grid(sunday);
                let lead = grid.iter().position(|cell| cell.1).unwrap();
                assert_eq!(
                    grid.iter().filter(|cell| cell.1).count(),
                    usize::from(shown.days)
                );
                for (index, &(day, inside)) in grid.iter().enumerate() {
                    if inside {
                        let actual = shown.first + (index - lead) as i64;
                        assert_eq!(hijri_of(actual).unwrap().0, u32::from(day));
                        assert_eq!(
                            (actual + 4).rem_euclid(7),
                            ((index + usize::from(!sunday)) % 7) as i64
                        );
                    }
                }
            }
            let next = CalendarMonth::at(shown.first + i64::from(shown.days), CalDates::HijriOnly);
            assert_eq!(
                CalendarMonth::at(next.first - 1, CalDates::HijriOnly).first,
                shown.first
            );
            shown = next;
        }
    }

    /// Hijri month lengths come from the Umm al-Qura table: every month is 29 or 30 days, a month's last day is
    /// followed by day 1 of the next, and the adjustment (shifting the read day) moves each date by that many.
    #[test]
    fn the_hijri_grid_counts_29_or_30_day_months_and_maps_each_day() {
        let first = crate::prayer_tab::day_number((2026, 12, 1));
        let days: Vec<_> = (0..120).filter_map(|n| hijri_of(first + n)).collect();
        assert_eq!(days.len(), 120, "the Saudi calendar is installed");
        let mut run = 0;
        for pair in days.windows(2) {
            if pair[1].0 == 1 {
                assert!(
                    (29..=30).contains(&pair[0].0),
                    "month ended on {}",
                    pair[0].0
                );
                assert_eq!(pair[1].1, pair[0].1 % 12 + 1);
                run += 1;
            } else {
                assert_eq!(pair[1].0, pair[0].0 + 1);
            }
        }
        assert!(run >= 3, "four months in 120 days");
        // 2026-12-10 is 1 Rajab 1448 (the design's day); a read one day later is day 2.
        assert_eq!(
            hijri_of(first + 9).map(|h| (h.0, h.1, h.2)),
            Some((1, 7, 1448))
        );
    }

    #[test]
    fn a_month_boundary_cell_shows_the_tag_and_the_clickable_day() {
        let sep = crate::dock_menu::CELL_SEP;
        let first = Some((1, 7, 1448));
        assert_eq!(
            dual_cell(CalDates::Hijri, (10, true), first),
            format!("10{sep}1{sep}Raj")
        );
        assert_eq!(
            dual_cell(CalDates::Gregorian, (10, true), first),
            format!("10{sep}10{sep}Raj")
        );
        let middle = Some((9, 7, 1448));
        assert_eq!(
            dual_cell(CalDates::Hijri, (18, true), middle),
            format!("18{sep}9{sep}18")
        );
        assert_eq!(
            dual_cell(CalDates::Gregorian, (18, true), middle),
            format!("18{sep}18{sep}9")
        );
        // A neighbour month's day shows but has nothing to click.
        assert_eq!(
            dual_cell(CalDates::Hijri, (30, false), middle),
            format!("{sep}9{sep}30")
        );
    }

    #[test]
    fn a_hijri_year_boundary_in_the_grid_shows_the_muharram_tag() {
        let start = crate::prayer_tab::day_number((2027, 1, 1));
        let new_year = (start..start + 400)
            .find(|&n| matches!(hijri_of(n), Some((1, 1, _))))
            .unwrap();
        let (last, first) = (hijri_of(new_year - 1).unwrap(), hijri_of(new_year).unwrap());
        assert_eq!((last.1, first.2), (12, last.2 + 1));
        let sep = crate::dock_menu::CELL_SEP;
        let (_, _, day) = civil(new_year);
        let cell = dual_cell(CalDates::Hijri, (day as u16, true), Some(first));
        assert_eq!(cell, format!("{day}{sep}1{sep}Muh"));
    }

    #[test]
    fn the_month_bar_follows_the_mode_and_falls_back_to_gregorian() {
        let mid = Some((1, 7, 1448));
        assert_eq!(
            month_title(CalDates::Hijri, (2026, 12), mid),
            "Rajab 1448\tDec 2026"
        );
        assert_eq!(
            month_title(CalDates::Gregorian, (2026, 12), mid),
            "December 2026\tRajab 1448"
        );
        assert_eq!(
            month_title(CalDates::Only, (2026, 12), mid),
            "December 2026"
        );
        assert_eq!(
            month_title(CalDates::Hijri, (2026, 12), None),
            "December 2026"
        );
    }

    #[test]
    fn the_selection_heading_names_the_hijri_days() {
        let day = crate::prayer_tab::day_number((2026, 12, 14));
        assert_eq!(hijri_range(day, None).as_deref(), Some("5 Rajab"));
        assert_eq!(
            hijri_range(day, Some(day + 3)).as_deref(),
            Some("5 to 8 Raj")
        );
        // Across a month end both months are named.
        let range = hijri_range(day + 18, Some(day + 30)).unwrap();
        assert!(range.contains(" to ") && range.contains("Sha"), "{range}");
    }
    use crate::prayer_tab::day_number;

    #[test]
    fn iso_weeks_count_from_the_rows_thursday() {
        assert_eq!(iso_week(day_number((2026, 1, 1))), 1); // a Thursday
        assert_eq!(iso_week(day_number((2026, 12, 31))), 53); // the Thursday of 28 Dec and of 1 Jan 2027
        assert_eq!(iso_week(day_number((2026, 12, 3))), 49);
    }

    #[test]
    fn dates_read_day_then_month_and_name_other_years() {
        for day in [
            -1,
            0,
            59,
            789,
            day_number((2026, 12, 6)),
            day_number((2000, 2, 29)),
        ] {
            assert_eq!(day_number(civil(day)), day);
        }
        assert_eq!(
            date_label(day_number((2026, 12, 6)), true, 2026),
            "Sun 6 Dec"
        );
        assert_eq!(
            date_label(day_number((2027, 1, 8)), true, 2026),
            "Fri 8 Jan 2027"
        );
        assert_eq!(date_label(day_number((2026, 12, 3)), false, 2026), "3 Dec");
    }

    #[test]
    fn usage_reads_percent_and_gigabytes() {
        let gb = 1u64 << 30;
        let reading = usage(4 * gb, 16 * gb).unwrap();
        assert_eq!(
            (reading.percent, reading.detail.as_str()),
            (25, "4.0 of 16 GB")
        );
        assert!(usage(0, 0).is_none());
        assert_eq!(usage(20, 10).unwrap().percent, 100);
    }

    #[test]
    fn week_crosses_month_year_and_leap_boundaries() {
        assert_eq!(week_numbers(2024, 3, 1, 5), [26, 27, 28, 29, 1, 2, 3]);
        assert_eq!(week_numbers(2023, 1, 1, 0), [26, 27, 28, 29, 30, 31, 1]);
        assert_eq!(week_numbers(2023, 12, 31, 0), [25, 26, 27, 28, 29, 30, 31]);
        assert_eq!(week_numbers(2024, 12, 31, 2), [30, 31, 1, 2, 3, 4, 5]);
        assert_eq!(week_numbers(2023, 5, 31, 3), [29, 30, 31, 1, 2, 3, 4]);
        assert_eq!(week_numbers(2100, 3, 1, 1), [1, 2, 3, 4, 5, 6, 7]);
        for weekday in 0..7 {
            let days = week_numbers(2024, 6, 15, weekday);
            assert_eq!(days[usize::from((weekday + 6) % 7)], 15);
        }
        assert_eq!(month_days(2000, 2), 29);
        assert_eq!(month_days(2100, 2), 28);
    }

    #[test]
    fn month_grid_places_the_first_and_spills_into_neighbours() {
        // November 2026 starts on a Sunday; February 2024 on a Thursday.
        let nov = month_grid(2026, 11, false);
        assert_eq!(
            (nov[5], nov[6], nov[7]),
            ((31, false), (1, true), (2, true))
        );
        assert_eq!(
            (nov[35], nov[36], nov[37]),
            ((30, true), (1, false), (2, false))
        );
        let sunday = month_grid(2026, 11, true);
        assert_eq!(
            (sunday[0], sunday[29], sunday[30]),
            ((1, true), (30, true), (1, false))
        );
        let feb = month_grid(2024, 2, false);
        assert_eq!(
            (feb[2], feb[3], feb[31], feb[32]),
            ((31, false), (1, true), (29, true), (1, false))
        );
        assert_eq!(month_grid(2023, 1, true)[0], (1, true));
    }

    #[test]
    fn stats_read_rates_between_two_samples() {
        let at = Instant::now();
        let a = Sample {
            at,
            cpu: Some((100, 1000)),
            net: Some((0, 0)),
        };
        let b = Sample {
            at: at + Duration::from_secs(2),
            cpu: Some((175, 1100)),
            net: Some((4096, 2048)),
        };
        assert_eq!(rates(a, b), (Some(25), Some((2048, 1024))));
        // A missing or reset counter reads nothing rather than a wild number.
        assert_eq!(
            rates(
                a,
                Sample {
                    cpu: None,
                    net: None,
                    ..b
                }
            ),
            (None, None)
        );
        assert_eq!(rates(b, a).0, None);
        assert_eq!(speed(512 * 1024, false), "512 KB/s");
        assert_eq!(speed(2 * 1024 * 1024 + 400 * 1024, false), "2.4 MB/s");
        assert_eq!(speed(125_000, true), "1.0 Mb/s");
        // Due once a step has passed; the first sample has no rates yet.
        let mut stats = Stats::default();
        assert!(stats.sample(at) && stats.cpu.is_none());
        assert!(!stats.sample(at + Duration::from_millis(500)));
        assert_eq!(stats.deadline(), Some(at + STATS_STEP));
    }
}
