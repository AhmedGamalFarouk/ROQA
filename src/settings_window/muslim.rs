//! The Muslim-user rows (`cook/design/muslim-features.md`): "Calendar dates" on the Widgets page and "Hijri date" on
//! the Prayer page. `settings_window.rs` only dispatches here.

use super::*;
use crate::widgets::CalDates;

pub(super) const CALDATE: usize = 340;
pub(super) const HIJRIADJ: usize = 341;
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
        _ => &ADJUST_ROWS,
    }
}

pub(super) fn show(id: usize, s: &Settings) -> usize {
    match id {
        CALDATE => row_of(&CalDates::ALL, &s.widgets.cal_dates),
        _ => row_of(&ADJUSTS, &s.hijri_adjust),
    }
}

pub(super) fn choose(id: usize, next: &mut Settings, row: Option<usize>) {
    match id {
        CALDATE => pick(&CalDates::ALL, &mut next.widgets.cal_dates, row),
        _ => pick(&ADJUSTS, &mut next.hijri_adjust, row),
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
}
