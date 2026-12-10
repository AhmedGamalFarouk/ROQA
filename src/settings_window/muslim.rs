//! The Muslim-user rows (`cook/design/muslim-features.md`): "Calendar dates" on the Widgets page, "Hijri date" and the
//! Friday and Sunnah cards on the Prayer page. `settings_window.rs` only dispatches here.

use super::*;
use crate::prayer_tab::JUMUAHS;
use crate::widgets::CalDates;

/// The combos (`CALDATE..=SFAST`) and then the switches (`KAHF..=EID`), each contiguous so the dispatch is one range.
pub(super) const CALDATE: usize = 340;
pub(super) const HIJRIADJ: usize = 341;
pub(super) const JUMUAH: usize = 342;
pub(super) const SFAST: usize = 343;
pub(super) const KAHF: usize = 344;
pub(super) const TAHAJJUD: usize = 345;
pub(super) const DUHA: usize = 346;
pub(super) const EID: usize = 347;
const JUMUAH_ROWS: [&str; 5] = ["Off", "30 min", "45 min", "60 min", "90 min"];
const SFAST_ROWS: [&str; 4] = ["Off", "Mondays and Thursdays", "White days", "Both"];
/// The Hijri date list, one entry per row.
const ADJUSTS: [i8; 5] = [-2, -1, 0, 1, 2];
const ADJUST_ROWS: [&str; 5] = [
    "2 days earlier",
    "1 day earlier",
    "As calculated",
    "1 day later",
    "2 days later",
];

pub(super) fn rows(id: usize) -> &'static [&'static str] {
    match id {
        CALDATE => &["Hijri first", "Gregorian first", "Gregorian only"],
        JUMUAH => &JUMUAH_ROWS,
        SFAST => &SFAST_ROWS,
        _ => &ADJUST_ROWS,
    }
}

pub(super) fn show(id: usize, s: &Settings) -> usize {
    match id {
        CALDATE => row_of(&CalDates::ALL, &s.widgets.cal_dates),
        JUMUAH => row_of(&JUMUAHS, &s.jumuah),
        SFAST => usize::from(s.sunnah_fast),
        _ => row_of(&ADJUSTS, &s.hijri_adjust),
    }
}

pub(super) fn choose(id: usize, next: &mut Settings, row: Option<usize>) {
    match id {
        CALDATE => pick(&CalDates::ALL, &mut next.widgets.cal_dates, row),
        JUMUAH => pick(&JUMUAHS, &mut next.jumuah, row),
        SFAST => next.sunnah_fast = row.map_or(next.sunnah_fast, |r| r.min(3) as u8),
        _ => pick(&ADJUSTS, &mut next.hijri_adjust, row),
    }
}

/// The setting a switch id stands for.
pub(super) fn flag(s: &mut Settings, id: usize) -> Option<&mut bool> {
    match id {
        KAHF => Some(&mut s.kahf),
        TAHAJJUD => Some(&mut s.tahajjud),
        DUHA => Some(&mut s.duha),
        EID => Some(&mut s.eid),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_map_to_settings_and_back() {
        let mut s = Settings::default();
        assert_eq!((show(CALDATE, &s), show(HIJRIADJ, &s)), (0, 2));
        choose(CALDATE, &mut s, Some(2));
        choose(HIJRIADJ, &mut s, Some(4));
        assert_eq!((s.widgets.cal_dates, s.hijri_adjust), (CalDates::Only, 2));
        assert_eq!((show(CALDATE, &s), show(HIJRIADJ, &s)), (2, 4));
        choose(HIJRIADJ, &mut s, None);
        assert_eq!(s.hijri_adjust, 2);
        assert_eq!(rows(CALDATE).len(), CalDates::ALL.len());
        assert_eq!(rows(HIJRIADJ).len(), ADJUSTS.len());
    }

    #[test]
    fn the_friday_and_sunnah_rows_map_to_settings_and_back() {
        let mut s = Settings::default();
        assert_eq!((show(JUMUAH, &s), show(SFAST, &s)), (2, 0));
        choose(JUMUAH, &mut s, Some(4));
        choose(SFAST, &mut s, Some(3));
        assert_eq!((s.jumuah, s.sunnah_fast), (90, 3));
        choose(JUMUAH, &mut s, None);
        choose(SFAST, &mut s, Some(9));
        assert_eq!(
            (s.jumuah, s.sunnah_fast),
            (90, 3),
            "out of range or nothing keeps it"
        );
        assert_eq!((rows(JUMUAH).len(), rows(SFAST).len()), (JUMUAHS.len(), 4));
        for id in KAHF..=EID {
            *flag(&mut s, id).unwrap() ^= true;
        }
        assert_eq!(
            (s.kahf, s.tahajjud, s.duha, s.eid),
            (false, true, true, false)
        );
        assert!(flag(&mut s, CALDATE).is_none());
    }
}
