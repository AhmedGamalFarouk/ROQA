//! The Now page's host half (`layout::now`): the day in words, what the page holds, and its clicks.

use super::*;
use crate::{
    layout::now::{self, On, Part, Row},
    prayer::Ymd,
    widgets::CalDates,
};

/// A reminder this near has a row on Now, in seconds.
const NEAR: u64 = 60 * 60;

/// The date as the Now page and the closed notch say it: in the calendar that leads, in the other one, and in short.
/// `clock` is `Clock::date`, and `hijri` is empty while that calendar is not wanted or not known.
fn day_words(
    mode: CalDates,
    [weekday, brief, month_day]: &[String; 3],
    (_, _, day): Ymd,
    hijri: &str,
) -> [String; 3] {
    let hijri = prayer_tab::hijri_fields(hijri)
        .map(|(day, month, _)| (day, prayer_tab::MONTHS[month as usize - 1]));
    if let (CalDates::Hijri | CalDates::HijriOnly, Some((day, month))) = (mode, hijri) {
        let under = if mode == CalDates::Hijri {
            month_day.clone()
        } else {
            String::new()
        };
        return [
            format!("{weekday} {day} {month}"),
            under,
            format!("{brief} {day}"),
        ];
    }
    // English writes "Wednesday 23 December" but "Wednesday, December 23".
    let comma = if month_day.starts_with(|c: char| c.is_ascii_digit()) {
        ""
    } else {
        ","
    };
    [
        format!("{weekday}{comma} {month_day}"),
        hijri.map_or_else(String::new, |(day, month)| format!("{day} {month}")),
        format!("{brief} {day}"),
    ]
}

impl Pages {
    /// The timer the notch shows: none with the Timer tab off, which draws and ticks nothing.
    pub(super) fn shown_timer(&self, timers: &Timers, now: Instant) -> Option<timer::View> {
        self.tabs
            .on(Tab::Timer)
            .then(|| self.timer_view(timers, now))
            .flatten()
    }
    /// The clock time of the next reminder, once it is near.
    pub(super) fn near_reminder(&self) -> Option<String> {
        let left = self.reminders.wait_secs(timer::wall_now())?;
        (self.tabs.on(Tab::Timer) && left <= NEAR)
            .then(|| prayer_os::time_label(prayer_os::local_now().secs + left as i32))
    }
    /// What Now holds; the paint, the pointer, a click and the keyboard all read this.
    pub(super) fn on_now(&self, media: &Media, timers: &Timers, now: Instant) -> On {
        On {
            weather: self.tabs.on(Tab::Weather),
            prayer: self.tabs.on(Tab::Prayer),
            rows: [
                self.track(media).is_some(),
                self.shown_timer(timers, now).is_some_and(|view| !view.done),
                self.near_reminder().is_some(),
            ],
        }
    }
}

impl Desktop {
    /// Keeps the day's words and the glasses; a change repaints the notch.
    pub(super) fn refresh_today(&mut self) {
        let day = prayer_os::local_now().ymd;
        let mode = self.settings.widgets.cal_dates;
        let hijri = match mode {
            CalDates::Only => String::new(),
            // The Windows calendar formatter runs once per day (and per adjustment), not on every pass.
            _ => dock_widgets::cached_hijri(
                &mut self.pages.practice.today_hijri,
                (day, self.settings.hijri_adjust),
                || prayer_os::hijri(day),
            ),
        };
        let [date, under, short] = day_words(mode, &self.date, day, &hijri);
        let today = crate::graphics::Today {
            drank: self.water_today(),
            goal: self.settings.water_cfg[0],
            date,
            under,
            short,
        };
        if self.pages.today != today {
            self.pages.today = today;
            self.request_notches(Repaint::Full, |_| true);
        }
    }
    /// The part of Now under a window point of notch `notch`; the glasses only show, so they are none.
    pub(super) fn now_part(&self, notch: usize, at: (i32, i32)) -> Option<Part> {
        let surface = &self.surfaces[notch];
        let now = Instant::now();
        let progress = surface.motion.value(now);
        let on = self.pages.on_now(&self.media, &self.timers, now);
        now::part_at(surface.bounds.width, surface.dpi, progress, at, on)
            .filter(|&part| part != Part::Water)
    }
    /// A click on Now: a reading or a row opens its tab, and a button acts.
    pub(super) fn click_now(&mut self, part: Part) {
        match part {
            Part::Weather => self.select_tab(Tab::Weather),
            Part::Prayer => self.select_tab(Tab::Prayer),
            Part::Row(Row::Song) => self.select_tab(Tab::Media),
            Part::Row(_) => self.select_tab(Tab::Timer),
            Part::Add => self.press_widget(dock_menu::WidgetAction::WaterAdd),
            Part::Press(Row::Song, index) => self.press(media::PLAY_PAUSE + index),
            Part::Press(_, index) => {
                let now = Instant::now();
                let view = self.pages.timer_view(&self.timers, now);
                let controls = timer::controls(view.as_ref());
                let control = if index == 0 {
                    let turns =
                        |c: &&timer::Ctl| matches!(c, timer::Ctl::Pause | timer::Ctl::Resume);
                    controls.iter().find(turns)
                } else {
                    controls.last()
                };
                if let Some(&control) = control {
                    self.timer_press(control, now);
                }
            }
            Part::Water => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_is_said_in_the_calendar_that_leads_with_the_other_one_under_it() {
        let day = (2026, 12, 23);
        let words = |mode, month_day: &str, hijri| {
            let clock = ["Wednesday", "Wed", month_day].map(str::to_owned);
            day_words(mode, &clock, day, hijri)
        };
        let hijri = "14 Rajab 1448 AH";
        assert_eq!(
            words(CalDates::Gregorian, "23 December", hijri),
            ["Wednesday 23 December", "14 Rajab", "Wed 23"]
        );
        assert_eq!(
            words(CalDates::Only, "December 23", ""),
            ["Wednesday, December 23", "", "Wed 23"]
        );
        assert_eq!(
            words(CalDates::Hijri, "23 December", hijri),
            ["Wednesday 14 Rajab", "23 December", "Wed 14"]
        );
        assert_eq!(
            words(CalDates::HijriOnly, "23 December", hijri),
            ["Wednesday 14 Rajab", "", "Wed 14"]
        );
        // Windows has no Hijri date to give: the other calendar still leads.
        assert_eq!(
            words(CalDates::HijriOnly, "23 December", ""),
            ["Wednesday 23 December", "", "Wed 23"]
        );
    }

    #[test]
    fn a_reading_or_a_row_goes_with_its_tab_and_a_far_reminder_waits() {
        let (now, wall) = (Instant::now(), timer::wall_now());
        let (media, mut timers) = (Media::create(), Timers::default());
        let mut pages = Pages::new(&Settings::default());
        let rest = On {
            weather: true,
            prayer: true,
            rows: [false; 3],
        };
        assert_eq!(pages.on_now(&media, &timers, now), rest);
        pages.reminders.add(wall, NEAR + 60, "Call home".into());
        assert_eq!(pages.on_now(&media, &timers, now), rest, "in an hour");
        pages.reminders.add(wall, NEAR - 60, "Tea".into());
        assert!(timers.start(300, wall, now));
        let all = On {
            rows: [false, true, true],
            ..rest
        };
        assert_eq!(pages.on_now(&media, &timers, now), all);
        for tab in [Tab::Timer, Tab::Weather, Tab::Prayer] {
            pages.tabs.flags[tab.index()] = false;
        }
        assert_eq!(pages.on_now(&media, &timers, now), On::default());
    }
}
