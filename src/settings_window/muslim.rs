//! The Muslim-user rows (`cook/design/muslim-features.md`): "Calendar dates" on the Widgets page, "Hijri date", the
//! Friday, Sunnah and Daily practice cards and "Sound for" on the Prayer page. `settings_window.rs` only dispatches here.

use super::*;
use crate::dhikr::{RANDOMS, REMIND_AFTERS};
use crate::prayer_tab::JUMUAHS;
use crate::widgets::CalDates;

/// The combos (`CALDATE..=SFAST`) and then the switches (`KAHF..=PTRACK`), each contiguous so the dispatch is one range.
pub(super) const CALDATE: usize = 340;
pub(super) const HIJRIADJ: usize = 341;
pub(super) const JUMUAH: usize = 342;
pub(super) const SFAST: usize = 343;
pub(super) const KAHF: usize = 344;
pub(super) const TAHAJJUD: usize = 345;
pub(super) const DUHA: usize = 346;
pub(super) const EID: usize = 347;
pub(super) const DHIKRNUDGE: usize = 348;
pub(super) const PTRACK: usize = 349;
/// "Sound for": a combo that is not a setting but the prayer the Prayer sound list shows.
pub(super) const SOUNDFOR: usize = 351;
/// The Adhkar card: the two switches and the random dhikr combo.
pub(super) const ADHKARM: usize = 352;
pub(super) const ADHKARE: usize = 353;
pub(super) const DHIKRRAND: usize = 354;
/// The Prayer tracking card: the reminder's lead (a combo), the streaks switch and one reminder switch a prayer.
pub(super) const PTLEAD: usize = 355;
pub(super) const PTSTREAK: usize = 356;
pub(super) const PTREM: usize = 357;
pub(super) const PTREM_END: usize = PTREM + 4;
/// The Adhkar card's reminder time: minutes after Fajr and Asr.
pub(super) const ADHKARAT: usize = 362;
const ADHKARAT_ROWS: [&str; 4] = [
    "10 min after",
    "20 min after",
    "30 min after",
    "45 min after",
];
const PTLEAD_ROWS: [&str; 6] = [
    "Off",
    "5 min before it ends",
    "10 min before it ends",
    "15 min before it ends",
    "20 min before it ends",
    "30 min before it ends",
];
/// "City" on the Prayer page: the same city as the Weather page's.
pub(super) const PLOC: usize = 364;
/// Under both, before there is one.
pub(super) const NO_CITY: &str = "Not set yet.";
/// "Asr time": Standard or Hanafi (`cook/design/asr-choice.md`).
pub(super) const ASR: usize = 350;
const ASR_ROWS: [&str; 2] = ["Standard", "Hanafi"];
const RANDOM_ROWS: [&str; 4] = ["Off", "2 a day", "4 a day", "6 a day"];
const SOUND_ROWS: [&str; 6] = ["All prayers", "Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];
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
        CALDATE => &CalDates::LABELS,
        JUMUAH => &JUMUAH_ROWS,
        SFAST => &SFAST_ROWS,
        SOUNDFOR => &SOUND_ROWS,
        DHIKRRAND => &RANDOM_ROWS,
        ADHKARAT => &ADHKARAT_ROWS,
        ASR => &ASR_ROWS,
        PTLEAD => &PTLEAD_ROWS,
        _ => &ADJUST_ROWS,
    }
}

pub(super) fn show(id: usize, s: &Settings) -> usize {
    match id {
        CALDATE => row_of(&CalDates::ALL, &s.widgets.cal_dates),
        JUMUAH => row_of(&JUMUAHS, &s.jumuah),
        SFAST => usize::from(s.sunnah_fast),
        DHIKRRAND => row_of(&RANDOMS, &s.dhikr_random),
        ADHKARAT => row_of(&REMIND_AFTERS, &s.adhkar_after),
        ASR => usize::from(s.asr_hanafi),
        PTLEAD => row_of(&crate::tracking::LEADS, &s.track_lead),
        _ => row_of(&ADJUSTS, &s.hijri_adjust),
    }
}

pub(super) fn choose(id: usize, next: &mut Settings, row: Option<usize>) {
    match id {
        CALDATE => pick(&CalDates::ALL, &mut next.widgets.cal_dates, row),
        JUMUAH => pick(&JUMUAHS, &mut next.jumuah, row),
        SFAST => next.sunnah_fast = row.map_or(next.sunnah_fast, |r| r.min(3) as u8),
        DHIKRRAND => pick(&RANDOMS, &mut next.dhikr_random, row),
        ADHKARAT => pick(&REMIND_AFTERS, &mut next.adhkar_after, row),
        ASR => next.asr_hanafi = row.map_or(next.asr_hanafi, |r| r == 1),
        PTLEAD => pick(&crate::tracking::LEADS, &mut next.track_lead, row),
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
        DHIKRNUDGE => Some(&mut s.dhikr_nudge),
        ADHKARM => Some(&mut s.adhkar_morning),
        ADHKARE => Some(&mut s.adhkar_evening),
        PTRACK => Some(&mut s.prayer_track),
        PTSTREAK => Some(&mut s.track_streak),
        PTREM..=PTREM_END => Some(&mut s.track_remind[id - PTREM]),
        _ => None,
    }
}

/// The prayer "Sound for" picked (0 all, 1 to 5 Fajr to Isha) and the one the Prayer sound list was filled for.
#[derive(Default)]
pub(super) struct Picked {
    pub which: std::cell::Cell<u8>,
    pub(super) listed: std::cell::Cell<u8>,
}

impl SettingsWindow {
    pub fn set_calendar_dates(&mut self, mode: CalDates) {
        self.current.widgets.cal_dates = mode;
        select(self.h(CALDATE), Some(show(CALDATE, &self.current)));
    }

    /// The prayer picked in "Sound for", for Browse and Test.
    pub fn sound_for(&self) -> u8 {
        self.picked.which.get()
    }

    /// Fills the Prayer sound list for the prayer `which`: all prayers list silent then the files; one prayer lists
    /// "Same as all prayers" first (the Iftar sound's rows), so its row is `isound_row`.
    pub(super) fn refill_sounds(&self, which: u8) {
        self.picked.listed.set(which);
        let combo = self.h(PSOUND);
        // SAFETY: our own combo box.
        unsafe {
            SendMessageW(combo, CB_RESETCONTENT, None, None);
        }
        if which > 0 {
            add_row(combo, "Same as all prayers");
        }
        add_row(combo, "None (silent)");
        for sound in &self.sounds {
            let label = prayer_tab::label(sound);
            add_row(
                combo,
                &if prayer_tab::missing(sound) {
                    format!("{label} (file missing)")
                } else {
                    label.into_owned()
                },
            );
        }
    }

    /// The Prayer sound row for `settings`; the list is refilled first when "Sound for" moved to another prayer.
    pub(super) fn psound_row(&self, settings: &Settings) -> usize {
        let which = self.picked.which.get();
        if self.picked.listed.get() != which {
            self.refill_sounds(which);
        }
        match which {
            0 => self.sound_row(&settings.prayer_sound),
            n => self.isound_row(settings.sound_of(n)),
        }
    }

    /// Stores the row picked in the Prayer sound list into the prayer "Sound for" names (or the shared sound).
    pub(super) fn pick_psound(&self, next: &mut Settings, row: Option<usize>) {
        let which = self.picked.which.get();
        // "Sound for" moved this pass: the list on screen is still the old prayer's, so its row means nothing here.
        if self.picked.listed.get() != which {
            return;
        }
        match which {
            0 => {
                // A row differing from what the stored setting shows is a pick; otherwise "default" stays "default".
                if let Some(row) = row.filter(|&r| r != self.sound_row(&next.prayer_sound)) {
                    next.prayer_sound = match row {
                        0 => SILENT.to_owned(),
                        n => self.sounds.get(n - 1).cloned().unwrap_or_default(),
                    };
                }
            }
            n => self.pick_isound(next.sound_of_mut(n), row),
        }
    }
}

/// Lists every chosen file that is not in the assets folders (the shared sound and each prayer's own), in order.
pub(super) fn keep_paths<'a>(sounds: &mut Vec<String>, paths: impl IntoIterator<Item = &'a str>) {
    for path in paths {
        if !matches!(path, "" | SILENT) && !sounds.iter().any(|s| s == path) {
            sounds.push(path.to_owned());
        }
    }
}

/// Over a shift box: the time ROQA shows and reminds at today, the shift included.
pub(super) fn shift_note(calculated: i32, shift: i8, clock: impl Fn(i32) -> String) -> String {
    clock(calculated + i32::from(shift) * 60)
}

/// Under the prayer method in a country with a method of its own: whether that is the one picked.
fn method_note(method: Method, area: &str) -> Option<String> {
    let usual = Method::usual(area)?;
    let country = area.rsplit(", ").next()?;
    let the = if country == "United States" {
        "the "
    } else {
        ""
    };
    Some(if method == usual {
        format!("Usual in {the}{country}.")
    } else {
        format!("Usual in {the}{country}: {}.", usual.name())
    })
}

impl SettingsWindow {
    /// The host's times for today, whenever the date, place or method moves them.
    pub fn set_times(&mut self, times: Option<[i32; 5]>) -> Result<()> {
        if self.extras.times == times {
            return Ok(());
        }
        self.extras.times = times;
        self.shift_notes();
        self.layout()
    }
    /// The place in use (`weather_feed::place_note`) under both City rows, or their own words for an empty note, and
    /// its country under the prayer method.
    pub fn set_place(&mut self, note: &str, area: &str) -> Result<()> {
        area.clone_into(&mut self.extras.area);
        let place = if note.is_empty() { NO_CITY } else { note };
        let mut changed = self.show_method(self.current.prayer_method);
        for id in [CITY, PLOC] {
            changed |= self.recaption(id, place);
        }
        if changed { self.layout() } else { Ok(()) }
    }
    /// Says under the prayer method whether it is the country's own; true when the words changed.
    pub(super) fn show_method(&self, method: Method) -> bool {
        let note = method_note(method, &self.extras.area);
        self.recaption(PMETHOD, note.as_deref().unwrap_or(caption(PMETHOD)))
    }
    fn recaption(&self, id: usize, words: &str) -> bool {
        self.items
            .iter()
            .find(|item| item.id == id && text(item.cap, 256) != words)
            .is_some_and(|item| set_text(item.cap, words).is_ok())
    }
    /// Follows the box while it is typed in, so the new time shows before it is applied.
    pub(super) fn shift_notes(&self) {
        for (i, item) in (0..5).filter_map(|i| {
            let item = self.items.iter().find(|item| item.id == PSHIFT + i)?;
            Some((i, item))
        }) {
            let (shift, _) = parse_shift(&text(item.h, 4), self.current.prayer_shift[i]);
            let note = self.extras.times.map_or_else(
                || "No place".to_owned(),
                |times| shift_note(times[i], shift, crate::prayer_os::clock_label),
            );
            let _ = set_text(item.cap, &note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prayer_method_says_whether_it_is_the_countrys_own() {
        for (method, area, words) in [
            (Method::Egyptian, "Egypt", Some("Usual in Egypt.")),
            (Method::Mwl, "Egypt", Some("Usual in Egypt: Egyptian.")),
            (
                Method::Isna,
                "Ohio, United States",
                Some("Usual in the United States."),
            ),
            (
                Method::Egyptian,
                "Malaysia",
                Some("Usual in Malaysia: JAKIM."),
            ),
            (Method::Egyptian, "United Kingdom", None),
            (Method::Egyptian, "", None),
        ] {
            assert_eq!(method_note(method, area).as_deref(), words, "{area}");
        }
    }

    #[test]
    fn a_restored_own_sound_outside_assets_is_listed_and_found() {
        let mut s = Settings::default();
        s.prayer_sounds[0] = r"D:\mine\fajr.mp3".into();
        s.prayer_sounds[1] = SILENT.into();
        let mut sounds = vec![r"C:\a\takbeer.mp3".to_owned()];
        let paths = s.prayer_sounds.iter().map(String::as_str);
        keep_paths(
            &mut sounds,
            std::iter::once(s.prayer_sound.as_str()).chain(paths),
        );
        assert_eq!(sounds, [r"C:\a\takbeer.mp3", r"D:\mine\fajr.mp3"]);
        // Row 0 is "Same as all prayers", 1 silent, then the files: the external one is row 3, not "Same as".
        assert_eq!(super::ramadan::isound_row(&sounds, s.sound_of(1)), 3);
        let mut slot = s.sound_of(1).to_owned();
        super::ramadan::pick_isound(&sounds, &mut slot, Some(3));
        assert_eq!(slot, r"D:\mine\fajr.mp3", "an edit keeps the saved path");
    }

    #[test]
    fn the_rows_map_to_settings_and_back() {
        let mut s = Settings::default();
        assert_eq!((show(CALDATE, &s), show(HIJRIADJ, &s)), (1, 2));
        choose(CALDATE, &mut s, Some(2));
        choose(HIJRIADJ, &mut s, Some(4));
        assert_eq!((s.widgets.cal_dates, s.hijri_adjust), (CalDates::Only, 2));
        assert_eq!((show(CALDATE, &s), show(HIJRIADJ, &s)), (2, 4));
        choose(CALDATE, &mut s, Some(3));
        assert_eq!(s.widgets.cal_dates, CalDates::HijriOnly);
        assert_eq!(show(CALDATE, &s), 3);
        choose(HIJRIADJ, &mut s, None);
        assert_eq!(s.hijri_adjust, 2);
        assert_eq!(rows(CALDATE).len(), CalDates::ALL.len());
        assert_eq!(rows(HIJRIADJ).len(), ADJUSTS.len());
    }

    #[test]
    fn the_asr_row_maps_to_settings_and_back() {
        let mut s = Settings::default();
        assert_eq!(
            (rows(ASR), show(ASR, &s)),
            (&ASR_ROWS[..], 0),
            "Standard by default"
        );
        choose(ASR, &mut s, Some(1));
        assert!(s.asr_hanafi && show(ASR, &s) == 1);
        choose(ASR, &mut s, None);
        assert!(s.asr_hanafi, "nothing picked keeps it");
        choose(ASR, &mut s, Some(0));
        assert!(!s.asr_hanafi);
    }

    #[test]
    fn the_tracking_reminder_rows_map_to_settings_and_back() {
        let mut s = Settings::default();
        assert_eq!(show(PTLEAD, &s), 3, "15 minutes by default");
        assert_eq!(rows(PTLEAD).len(), crate::tracking::LEADS.len());
        choose(PTLEAD, &mut s, Some(0));
        assert_eq!(s.track_lead, 0, "off");
        choose(PTLEAD, &mut s, Some(5));
        assert_eq!(s.track_lead, 30);
        *flag(&mut s, PTREM + 2).unwrap() = false;
        *flag(&mut s, PTSTREAK).unwrap() = true;
        assert_eq!(s.track_remind, [true, true, false, true, true]);
        assert!(s.track_streak && flag(&mut s, PTREM_END + 1).is_none());
    }

    #[test]
    fn the_adhkar_rows_map_to_settings_and_back() {
        let mut s = Settings::default();
        assert_eq!(show(DHIKRRAND, &s), 0, "off by default");
        assert!(!s.adhkar_morning && !s.adhkar_evening);
        choose(DHIKRRAND, &mut s, Some(2));
        assert_eq!((s.dhikr_random, show(DHIKRRAND, &s)), (4, 2));
        choose(DHIKRRAND, &mut s, None);
        choose(DHIKRRAND, &mut s, Some(9));
        assert_eq!(s.dhikr_random, 4, "nothing or out of range keeps it");
        assert_eq!(rows(DHIKRRAND).len(), RANDOMS.len());
        for id in [ADHKARM, ADHKARE] {
            *flag(&mut s, id).unwrap() ^= true;
        }
        assert!(s.adhkar_morning && s.adhkar_evening);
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
        for id in KAHF..=PTRACK {
            *flag(&mut s, id).unwrap() ^= true;
        }
        assert_eq!(
            (s.kahf, s.tahajjud, s.duha, s.eid),
            (false, true, true, false)
        );
        assert!(s.dhikr_nudge && s.prayer_track);
        assert!(flag(&mut s, CALDATE).is_none());
    }
}
