use windows::{
    Win32::{
        Globalization::{
            ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx,
            LOCALE_SMONTHDAY, TIME_NOSECONDS,
        },
        System::SystemInformation::GetLocalTime,
    },
    core::{PCWSTR, w},
};

pub struct Clock {
    /// User-locale time without seconds (12/24-hour follows Windows settings).
    pub time: String,
    /// The weekday, then the day and month in the user's own order: "Wednesday, 23 December".
    pub date: String,
    /// Wait this long to wake exactly once per minute; nothing else redraws the clock.
    pub next_minute_ms: u32,
    /// Local hour, 0 to 23 (the mascot sleeps late at night).
    pub hour: u8,
    /// Local minute, 0 to 59 (the rain pill counts to the next hour).
    pub minute: u8,
    /// Today's Umm al-Qura date when asked for (the Prayer tab is on), else empty.
    pub hijri: String,
}

/// The clock now; with `hijri`, also today's Umm al-Qura date (the Prayer tab is on).
pub fn now(hijri: bool) -> Clock {
    // SAFETY: plain value query.
    let local = unsafe { GetLocalTime() };
    let mut time = [0u16; 64];
    // SAFETY: NULL locale = user default; the output buffer is a bounded slice and the length includes the NUL.
    let time_len = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(&local),
            PCWSTR::null(),
            Some(&mut time),
        )
    };
    let text = |buffer: &[u16], length: i32| {
        String::from_utf16_lossy(&buffer[..(length.max(1) as usize - 1).min(buffer.len())])
    };
    let date = |picture: PCWSTR| {
        let mut date = [0u16; 128];
        // SAFETY: as above; the picture is a static string or NULL.
        let length = unsafe {
            GetDateFormatEx(
                PCWSTR::null(),
                ENUM_DATE_FORMATS_FLAGS(0),
                Some(&local),
                picture,
                Some(&mut date),
                PCWSTR::null(),
            )
        };
        text(&date, length)
    };
    let weekday = date(w!("dddd"));
    // The user's own day-and-month picture: Windows refuses the DATE_MONTHDAY flag on some builds.
    let mut month_day = [0u16; 80];
    // SAFETY: NULL locale = user default; the call writes a NUL-terminated string into the bounded slice.
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SMONTHDAY, Some(&mut month_day)) };
    Clock {
        time: text(&time, time_len),
        date: format!("{weekday}, {}", date(PCWSTR(month_day.as_ptr()))),
        next_minute_ms: next_minute_ms(local.wSecond, local.wMilliseconds),
        hour: local.wHour.min(23) as u8,
        minute: local.wMinute.min(59) as u8,
        hijri: if hijri {
            let ymd = (local.wYear.into(), local.wMonth.into(), local.wDay.into());
            crate::prayer_os::hijri(ymd).unwrap_or_default()
        } else {
            String::new()
        },
    }
}

fn next_minute_ms(second: u16, millisecond: u16) -> u32 {
    // +20 ms lands just after the boundary so the new minute is already visible.
    (60_000u32).saturating_sub(u32::from(second.min(59)) * 1000 + u32::from(millisecond.min(999)))
        + 20
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_date_names_the_weekday_and_then_the_day_of_the_month() {
        let date = super::now(false).date;
        let (weekday, day) = date.split_once(", ").expect("a comma");
        assert!(!weekday.is_empty());
        assert!(day.chars().any(char::is_numeric), "{date}");
    }

    #[test]
    fn wakes_just_after_each_minute_boundary() {
        assert_eq!(super::next_minute_ms(0, 0), 60_020);
        assert_eq!(super::next_minute_ms(59, 999), 21);
        assert_eq!(super::next_minute_ms(30, 500), 29_520);
        assert_eq!(super::next_minute_ms(60, 0), 1_020); // leap second clamps, never underflows
    }
}
