//! The Prayer tab's Windows side (features P1): the local date and UTC offset, a time of day in the user's
//! locale, the Umm al-Qura date, the audio files on disk and MCI playback. Every call is on the host thread,
//! on demand: nothing here waits, polls or keeps a handle between plays except the MCI alias while a sound runs.

use crate::prayer_tab::{self, Local};
use std::path::Path;
use std::sync::atomic::{AtomicI8, Ordering};
use std::time::Duration;
use windows::{
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{
            ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_FORMAT_FLAGS,
            TIME_NOSECONDS, TIME_NOTIMEMARKER,
        },
        Media::Multimedia::mciSendStringW,
        System::{
            SystemInformation::{GetLocalTime, GetSystemTime},
            Time::{
                DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation,
                SystemTimeToTzSpecificLocalTimeEx,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

/// The local date and time, for the name of an agent file's backup copy.
pub fn stamp() -> String {
    let now = local_now();
    let (y, m, d) = now.ymd;
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        now.secs / 3600,
        now.secs / 60 % 60,
        now.secs % 60
    )
}

fn ymd(t: &SYSTEMTIME) -> crate::prayer::Ymd {
    (i32::from(t.wYear), u32::from(t.wMonth), u32::from(t.wDay))
}

/// Which time zone the PC is in: its standard offset and its name. Daylight saving never changes it.
pub type ZoneKey = (i32, [u16; 128]);

pub fn zone_key() -> ZoneKey {
    let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: fills a live structure; on failure it stays empty, which compares equal to the last failure.
    unsafe { GetDynamicTimeZoneInformation(&mut zone) };
    (zone.Bias, zone.TimeZoneKeyName)
}

/// Minutes since 1970 of the date and time in `t`, seconds dropped.
fn minutes(t: &SYSTEMTIME) -> i64 {
    prayer_tab::day_number(ymd(t)) * 1440 + i64::from(t.wHour) * 60 + i64::from(t.wMinute)
}

/// The user's zone (`prayer::Zone`): its offset from UTC in minutes at a Unix second, daylight saving included; `now`
/// when Windows cannot say.
pub fn offset_at(utc: i64, now: i32) -> i32 {
    offset_in(None, utc).unwrap_or(now)
}

/// The Unix second `utc` moved so that the offset now reads as its own date and time, over a clock change too.
pub fn read_at(utc: u64, now: i32) -> u64 {
    let moved = offset_at(utc as i64, now) - now;
    utc.saturating_add_signed(60 * i64::from(moved))
}

/// `offset_at` for `zone`, or the user's own without one.
fn offset_in(zone: Option<&DYNAMIC_TIME_ZONE_INFORMATION>, utc: i64) -> Option<i32> {
    let (year, month, day) = crate::widgets::civil(utc.div_euclid(86_400));
    let secs = utc.rem_euclid(86_400);
    let there = SYSTEMTIME {
        wYear: u16::try_from(year).ok()?,
        wMonth: month as u16,
        wDay: day as u16,
        wHour: (secs / 3600) as u16,
        wMinute: (secs / 60 % 60) as u16,
        ..Default::default()
    };
    let mut local = SYSTEMTIME::default();
    // SAFETY: a zone that outlives the call or NULL for the user's own, and two live SYSTEMTIMEs.
    unsafe { SystemTimeToTzSpecificLocalTimeEx(zone.map(std::ptr::from_ref), &there, &mut local) }
        .ok()?;
    i32::try_from(minutes(&local) - minutes(&there)).ok()
}

/// The local date and time and the offset from UTC (DST included) at this moment.
pub fn local_now() -> Local {
    // SAFETY: plain clock reads into value results.
    let (local, utc) = unsafe { (GetLocalTime(), GetSystemTime()) };
    Local {
        ymd: ymd(&local),
        secs: i32::from(local.wHour) * 3600
            + i32::from(local.wMinute) * 60
            + i32::from(local.wSecond),
        offset_min: (minutes(&local) - minutes(&utc)) as i32,
    }
}

/// A time of day as the user's locale writes it, without seconds or AM/PM ("5:12"): the columns are narrow.
pub fn time_label(secs: i32) -> String {
    format_time(secs, TIME_NOSECONDS | TIME_NOTIMEMARKER)
}

/// A time of day as the user's locale writes it, with AM/PM where the locale has it ("3:30 pm").
pub fn clock_label(secs: i32) -> String {
    format_time(secs, TIME_NOSECONDS)
}

fn format_time(secs: i32, flags: TIME_FORMAT_FLAGS) -> String {
    let secs = secs.rem_euclid(86_400);
    let time = SYSTEMTIME {
        wHour: (secs / 3600) as u16,
        wMinute: (secs / 60 % 60) as u16,
        ..Default::default()
    };
    let mut text = [0u16; 32];
    // SAFETY: NULL locale = user default; the output is a bounded slice whose length includes the NUL.
    let length = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            flags,
            Some(&time),
            PCWSTR::null(),
            Some(&mut text),
        )
    };
    String::from_utf16_lossy(&text[..(length.max(1) as usize - 1).min(text.len())])
}

/// The Hijri date adjustment in days (the Prayer page's "Hijri date"), set from the settings.
static ADJUST: AtomicI8 = AtomicI8::new(0);

pub fn set_hijri_adjust(days: i8) {
    ADJUST.store(days, Ordering::Relaxed);
}

/// The Umm al-Qura date of a Gregorian one, moved by the adjustment: the one door every Hijri read goes through.
pub fn hijri(ymd: (i32, u32, u32)) -> Option<String> {
    hijri_with(ymd, ADJUST.load(Ordering::Relaxed))
}

/// `hijri` for an adjustment of `days`: the date is the one `days` later (earlier) on the Gregorian calendar.
fn hijri_with(ymd: (i32, u32, u32), days: i8) -> Option<String> {
    let ymd = if days == 0 {
        ymd
    } else {
        crate::widgets::civil(prayer_tab::day_number(ymd) + i64::from(days))
    };
    let date = SYSTEMTIME {
        wYear: u16::try_from(ymd.0).ok()?,
        wMonth: ymd.1 as u16,
        wDay: ymd.2 as u16,
        ..Default::default()
    };
    let mut text = [0u16; 48];
    // SAFETY: a fixed locale name and format, a bounded output slice including the NUL, and a NULL calendar.
    let length = unsafe {
        GetDateFormatEx(
            w!("ar-SA"),
            ENUM_DATE_FORMATS_FLAGS(0),
            Some(&date),
            w!("d'|'M'|'yyyy"),
            Some(&mut text),
            PCWSTR::null(),
        )
    };
    (length > 1)
        .then(|| String::from_utf16_lossy(&text[..length as usize - 1]))
        .and_then(|raw| prayer_tab::hijri_text(&raw))
}

/// The audio files in the `assets` folders around the exe, sorted, at most `MAX_FILES`, then ROQA's own takbeer when
/// none of them is one.
pub fn discover() -> Vec<String> {
    const MAX_FILES: usize = 64;
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let mut found: Vec<String> = prayer_tab::asset_dirs(&exe)
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| prayer_tab::is_audio(path) && path.is_file())
        .filter_map(|path| path.to_str().map(str::to_owned))
        .collect();
    found.sort();
    found.dedup();
    found.truncate(MAX_FILES);
    with_own(found, crate::store::default_path().as_deref())
}

/// `found` with the takbeer the exe carries, written beside the store at `store`, when none of the files is a takbeer.
fn with_own(mut found: Vec<String>, store: Option<&Path>) -> Vec<String> {
    if prayer_tab::default_sound(&found).is_none()
        && let Some(store) = store
    {
        match crate::store::write_takbeer(store) {
            Ok(file) => found.extend(file.to_str().map(str::to_owned)),
            Err(error) => eprintln!("Takbeer: {error}"),
        }
    }
    found
}

const ALIAS: &str = "roqaprayer";

fn mci(command: &str, reply: Option<&mut [u16]>) -> bool {
    let command = HSTRING::from(command);
    // SAFETY: a NUL-terminated command and an optional bounded reply slice; no callback window.
    unsafe { mciSendStringW(&command, reply, None) == 0 }
}

/// One MCI sound at a time, opened when played and closed by `stop` (the host's deadline, a new play or Drop).
/// Each player has its own MCI alias, so the prayer sound and an adhkar recording never close each other.
pub struct Player {
    open: bool,
    alias: &'static str,
}

impl Default for Player {
    fn default() -> Player {
        Player::named(ALIAS)
    }
}

impl Player {
    pub const fn named(alias: &'static str) -> Player {
        Player { open: false, alias }
    }
    /// Starts `path`; the time it should run, or `None` if it would not open or play.
    pub fn play(&mut self, path: &str) -> Option<Duration> {
        self.stop();
        if path.contains('"') {
            return None;
        }
        self.open = mci(
            &format!("open \"{path}\" type mpegvideo alias {}", self.alias),
            None,
        );
        let mut reply = [0u16; 32];
        let length = self.open
            && mci(&format!("status {} length", self.alias), Some(&mut reply))
            && mci(&format!("play {}", self.alias), None);
        if !length {
            self.stop();
            return None;
        }
        let end = reply.iter().position(|&c| c == 0).unwrap_or(reply.len());
        let millis: u64 = String::from_utf16_lossy(&reply[..end])
            .trim()
            .parse()
            .unwrap_or(0);
        // The clip's length plus a little; a file that reports none or a huge one is cut at ten minutes.
        Some(Duration::from_millis(millis.clamp(1000, 600_000) + 500))
    }
    pub fn stop(&mut self) {
        if std::mem::take(&mut self.open) {
            mci(&format!("close {}", self.alias), None);
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_takbeer_in_the_exe_joins_the_list_only_when_no_file_is_one() {
        let _writes = crate::store::Writes::alone();
        let dir = std::env::temp_dir().join(format!("roqa-takbeer-{}", std::process::id()));
        let store = dir.join("store.roqa");
        let own = vec![r"C:\x\assets\Takbeer.wav".to_owned()];
        assert_eq!(with_own(own.clone(), Some(&store)), own);
        assert!(
            !dir.exists(),
            "the person's own takbeer wins, nothing is written"
        );
        let found = with_own(vec![r"C:\x\assets\adhan.mp3".to_owned()], Some(&store));
        let default = prayer_tab::default_sound(&found).expect("a copy with no takbeer file");
        assert!(found.len() == 2 && !prayer_tab::missing(default));
        assert!(with_own(Vec::new(), None).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_offset_is_a_whole_number_of_quarter_hours_and_the_date_plausible() {
        let now = local_now();
        assert_eq!(now.offset_min % 15, 0, "{now:?}");
        assert!((-720..=840).contains(&now.offset_min));
        assert!((0..86_400).contains(&now.secs) && now.ymd.0 >= 2026);
    }

    /// A Windows zone by its registry name.
    fn zone(name: &str) -> DYNAMIC_TIME_ZONE_INFORMATION {
        (0..)
            .map_while(|index| {
                let mut found = DYNAMIC_TIME_ZONE_INFORMATION::default();
                // SAFETY: a live structure; 0 means it was filled.
                let code = unsafe {
                    windows::Win32::System::Time::EnumDynamicTimeZoneInformation(index, &mut found)
                };
                (code == 0).then_some(found)
            })
            .find(|found| {
                let key = &found.TimeZoneKeyName;
                let end = key.iter().position(|&c| c == 0).unwrap_or(key.len());
                String::from_utf16_lossy(&key[..end]) == name
            })
            .expect("a zone Windows knows")
    }

    #[test]
    fn a_zones_offset_changes_at_its_own_moment() {
        let day = |ymd| prayer_tab::day_number(ymd) * 86_400;
        // Paris, 2026: 29 March and 25 October at 01:00 UTC.
        let paris = zone("Romance Standard Time");
        for (at, before, after) in [
            (day((2026, 3, 29)) + 3600, 60, 120),
            (day((2026, 10, 25)) + 3600, 120, 60),
        ] {
            assert_eq!(offset_in(Some(&paris), at - 60), Some(before));
            assert_eq!(offset_in(Some(&paris), at), Some(after));
        }
        // Cairo changes at midnight: Friday 24 April 2026 begins at 01:00.
        let cairo = zone("Egypt Standard Time");
        let at = day((2026, 4, 23)) + 22 * 3600;
        assert_eq!(offset_in(Some(&cairo), at - 60), Some(120));
        assert_eq!(offset_in(Some(&cairo), at), Some(180));
        assert_eq!(offset_in(Some(&zone("Samoa Standard Time")), at), Some(780));
        let now = local_now();
        let utc = crate::timer::wall_now() as i64;
        assert_eq!(offset_at(utc, 1), now.offset_min, "the user's own zone");
    }

    #[test]
    fn windows_gives_the_umm_al_qura_year_and_a_time_label() {
        // 2026-11-12 is in Hijri 1448 (Jumada I or II).
        let text = hijri((2026, 11, 12)).expect("the Saudi locale's calendar");
        assert!(text.ends_with("1448 AH"), "{text}");
        let label = time_label(17 * 3600 + 5 * 60);
        assert!(label.contains(':') || label.contains('.'), "{label}");
    }

    #[test]
    fn the_hijri_adjustment_moves_the_date_by_days() {
        let day = (2026, 12, 10);
        let next = crate::widgets::civil(prayer_tab::day_number(day) + 1);
        assert_eq!(hijri_with(day, 1), hijri_with(next, 0));
        let before = crate::widgets::civil(prayer_tab::day_number(day) - 2);
        assert_eq!(hijri_with(day, -2), hijri_with(before, 0));
        assert_ne!(hijri_with(day, 2), hijri_with(day, 0));
    }

    /// The Hijri (day, month, year) of day number `n` under an adjustment, from the real calendar.
    fn fields(n: i64, adjust: i8) -> prayer_tab::Hijri {
        let text =
            hijri_with(crate::widgets::civil(n), adjust).expect("the Saudi locale's calendar");
        prayer_tab::hijri_fields(&text).unwrap()
    }

    #[test]
    fn the_adjustment_moves_the_ramadan_gate_and_the_year_boundary() {
        let start = prayer_tab::day_number((2027, 1, 1));
        let ramadan = (start..start + 400).find(|&n| fields(n, 0) == (1, 9, fields(n, 0).2));
        let n = ramadan.expect("a 1 Ramadan within the year");
        assert_eq!(
            fields(n - 1, 1).1,
            9,
            "a day later on the clock: Ramadan starts a day sooner"
        );
        assert_eq!(fields(n - 1, 0).1, 8);
        assert_eq!(fields(n + 1, -1), fields(n, 0));
        // The Hijri new year: day 1 of Muharram follows the last day of Dhu al-Hijjah of the year before.
        let year = (start..start + 400)
            .find(|&n| fields(n, 0).0 == 1 && fields(n, 0).1 == 1)
            .unwrap();
        let (last, first) = (fields(year - 1, 0), fields(year, 0));
        assert_eq!((last.1, first.2), (12, last.2 + 1));
        assert_eq!(
            fields(year - 1, 1),
            first,
            "the adjusted date crosses the boundary one day sooner"
        );
    }

    #[test]
    fn white_days_and_eid_follow_the_adjusted_date() {
        use prayer_tab::{FAST_WHITE, Kind, evening, morning};
        let start = prayer_tab::day_number((2026, 12, 10));
        // The evening of a day whose tomorrow is 13 Hijri: a white day fast; one day of adjustment moves it.
        let eve = (start..start + 40)
            .find(|&n| fields(n + 1, 0).0 == 13)
            .unwrap();
        let weekday = |n: i64| (n + 5).rem_euclid(7) as usize;
        let notice =
            |n: i64, adjust| evening(weekday(n), Some(fields(n + 1, adjust)), FAST_WHITE, true);
        assert_eq!(notice(eve, 0), Some(Kind::White));
        assert_eq!(
            notice(eve, -1),
            None,
            "tomorrow is 12 with the date a day back"
        );
        assert_eq!(
            notice(eve - 1, 1),
            Some(Kind::White),
            "and a day on, the evening before it"
        );
        // Eid al-Fitr: the evening before and the morning, once each, and a day earlier with +1.
        let day_one = (prayer_tab::day_number((2027, 3, 1))..)
            .take(60)
            .find(|&n| fields(n, 0).1 == 10 && fields(n, 0).0 == 1)
            .expect("1 Shawwal 1448");
        let on = |n: i64, adjust| morning(Some(fields(n, adjust)), true);
        assert_eq!(on(day_one, 0), Some(Kind::Eid));
        assert_eq!(on(day_one - 1, 0), None);
        assert_eq!(on(day_one - 1, 1), Some(Kind::Eid));
        assert_eq!(
            evening(weekday(day_one - 1), Some(fields(day_one, 0)), 0, true),
            Some(Kind::EidEve)
        );
    }

    #[test]
    fn a_missing_file_does_not_play() {
        assert!(Player::default().play(r"C:\no\such\file.mp3").is_none());
    }
}
