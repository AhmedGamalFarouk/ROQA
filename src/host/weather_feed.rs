//! The weather feed's host half (`cook/design/widget-redesign.md`): the pass that takes the worker's answer and starts a
//! passive read, the card's one manual read (`weather_refresh`), and the Weather and Prayer cards' rows as pure functions
//! of the feed and the page (`weather_card`, `prayer_card`), so their states can be tested without a window.

use super::{
    dock_widgets::{slot_states, weather_line},
    *,
};
use crate::{
    dock_menu::WidgetAction,
    weather::{Action, Icon, Place},
};

impl Desktop {
    /// The Calendar's forecast row for one picked day, after its head, while Weather is on (tab or fitted tile).
    pub(super) fn calendar_forecast(
        &self,
        (day, end): (i64, Option<i64>),
    ) -> Option<(Item, String)> {
        let on = self.forecast_shown();
        let report = self
            .weather
            .report
            .as_ref()
            .filter(|_| on && end.is_none())?;
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let fahrenheit = self.settings.units.fahrenheit(&self.region);
        let text = weather::day_forecast(report, day, today, fahrenheit)?;
        Some((Item::Pair, text))
    }

    /// Applies every finished worker answer.
    fn take_weather_answers(&mut self, now: Instant) {
        while let Some((id, outcome)) = self.weather_io.poll() {
            if self.weather.finish(id, outcome, now) {
                self.store.place = self.weather.place.clone();
                self.store.report = self.weather.report.clone();
                self.pending.mark(now);
                self.check_place_clock(now);
                if self.weather.place.is_some()
                    && let Some(before) = self.area_before.take()
                {
                    let chosen = self.place_chosen(&before);
                    self.recover(chosen, "City");
                }
            }
        }
        if self.weather.take_lost() && self.place_for_prayer() {
            self.show_notice(
                "Couldn't find where you are.\nPrayer times may be wrong.".into(),
                now,
            );
        }
    }
    /// The country of the place in use, or of the one before it while a new one is looked for.
    fn area_before(&mut self) -> String {
        let held = self.weather.place.as_ref().map(|place| place.area.clone());
        self.area_before.take().or(held).unwrap_or_default()
    }
    /// A city from ROQA's own list: it is used at once, and nothing is looked up.
    pub(super) fn choose_city(&mut self, place: Place) -> Result<()> {
        let (now, before) = (Instant::now(), self.area_before());
        self.change_settings(|s| (s.city, s.detect) = (place.label(), false))?;
        if self.weather.place.as_ref() != Some(&place) {
            self.weather.reset(false);
            self.weather.place = Some(place);
            (self.store.place, self.store.report) = (self.weather.place.clone(), None);
            self.pending.mark(now);
        }
        self.check_place_clock(now);
        self.place_chosen(&before)
    }
    /// The person asked for a place that has to be looked for, by name on the web or where this PC is (`change` says
    /// which): the answer comes to `take_weather_answers`.
    pub(super) fn find_place(&mut self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let before = self.area_before();
        self.change_settings(change)?;
        self.area_before = Some(before);
        self.weather_refresh();
        Ok(())
    }
    /// The place the person asked for is known: prayer times follow its country's method (`Method::moved`), and a row
    /// says both, with a way to change the method. Settings says them itself when it is open.
    fn place_chosen(&mut self, before: &str) -> Result<()> {
        let Some(place) = &self.weather.place else {
            return Ok(());
        };
        let (label, method) = (
            place.label(),
            self.settings.prayer_method.moved(before, &place.area),
        );
        self.change_settings(|s| s.prayer_method = method)?;
        if self.settings_window.is_none() && self.place_for_prayer() {
            let words = format!("{label}\n{} prayer method", method.name());
            self.show_offer(words, power::Offer::City);
        }
        Ok(())
    }
    /// Says once that the city's clock is not this PC's: every prayer time is off by the difference (`turned_foreign`).
    pub(super) fn check_place_clock(&mut self, now: Instant) {
        if (self.forecast_shown() || self.place_for_prayer())
            && let Some(place) = &mut self.weather.place
        {
            let was = place.foreign;
            let said = place.turned_foreign(crate::cities_os::pc_clock());
            let words = format!(
                "Is {} right?\nIts clock differs from this PC's.",
                place.label()
            );
            if place.foreign != was {
                self.store.place = self.weather.place.clone();
                self.pending.mark(now);
            }
            if said {
                self.show_notice(words, now);
            }
        }
        self.sync_settings_place();
    }
    /// Settings shows the place in use.
    pub(super) fn sync_settings_place(&mut self) {
        if let Some(window) = &mut self.settings_window {
            let note = place_note(&self.weather, self.settings.detect, &self.settings.city);
            let area = self.weather.place.as_ref().map_or("", |place| &place.area);
            if let Err(error) = window.set_place(&note, area) {
                eprintln!("Settings place: {error}");
            }
        }
    }
    /// The Weather tab or a fitted tile shows the forecast.
    fn forecast_shown(&self) -> bool {
        self.pages.tabs.on(Tab::Weather) || self.fitted_dock_widgets()[0]
    }
    /// The Prayer tab, a fitted tile, the closed notch's prayer, the prayer or adhkar reminders use times made from the
    /// place.
    fn place_for_prayer(&self) -> bool {
        self.pages.tabs.on(Tab::Prayer)
            || self.fitted_dock_widgets()[1]
            || self.settings.pill_prayer
            || self.settings.prayer_remind
            || self.settings.adhkar_morning
            || self.settings.adhkar_evening
    }
    /// After a resume, or when the clock was changed: with detection on, the PC may be elsewhere (`Feed::moved`).
    pub(super) fn follow_place(&mut self, resumed: bool, now: Instant) {
        let zone = prayer_os::zone_key();
        let zoned = std::mem::replace(&mut self.zone, zone) != zone;
        if zoned {
            self.pages.moon.ymd = (0, 0, 0); // its dates are local: built again (`refresh_moon`)
        }
        if self.settings.detect && (resumed || zoned) {
            self.weather.moved(now, zoned);
        }
        if zoned {
            self.check_place_clock(now);
        }
    }

    /// Weather (features W1): takes a finished worker's answer, starts a job when `Feed::wants` says so and
    /// keeps the page text current. It sets no deadline of its own: the minute clock's wake runs it, so a due
    /// refresh lands within a minute, and a switched-off tab costs nothing but this early return.
    #[inline(never)]
    pub(super) fn refresh_weather(&mut self) {
        let now = Instant::now();
        self.take_weather_answers(now);
        self.weather.expire(now);
        // Only a tile a shown dock really fits is demand; a hidden or non-fitted one asks for nothing.
        let shown = self.fitted_dock_widgets();
        let (tile, prayer_tile) = (shown[0], shown[1]);
        let (on, prayer) = (
            self.pages.tabs.on(Tab::Weather) || tile,
            self.place_for_prayer(),
        );
        if !weather::feed_wanted(on, prayer, self.weather.placed()) {
            return; // no fetch, no worker, no page
        }
        let configured = weather::configured(self.settings.detect, &self.settings.city);
        let notch_open = self.page() == Tab::Weather && self.surfaces.iter().any(Surface::expanded);
        let ctx = weather::Ctx {
            enabled: true,
            configured,
            visible: self
                .surfaces
                .iter()
                .any(|s| s.visible && (s.kind() == SurfaceKind::Notch || tile || prayer_tile)),
            // A dock glance (even one closing) is no reason to ignore idleness: only the notch page is.
            open: notch_open,
            tile,
            wall: timer::wall_now(),
        };
        let idle = || weather_os::idle_secs() >= weather_os::IDLE_AFTER_SECS;
        if self.weather.wants(&ctx, now, idle) {
            self.start_weather_read(now, None);
        }
        // The text is rebuilt when the data or the minute (the age) changed, and only while it shows.
        let current = |key: &Option<(u32, String)>| {
            key.as_ref()
                .is_some_and(|(rev, clock)| *rev == self.weather.rev && *clock == self.clock)
        };
        let reads = self.page() == Tab::Weather || tile || self.page() == Tab::Media; // and the Media glance (`tabs::glance`)
        if reads
            && weather_page_wanted(self.pages.tabs.on(Tab::Weather), tile)
            && !current(&self.pages.weather_key)
        {
            let fahrenheit = self.settings.units.fahrenheit(&self.region);
            self.pages.weather = weather::view(
                &self.weather,
                configured,
                fahrenheit,
                (
                    ctx.wall,
                    weather_os::today(),
                    prayer_os::local_now().offset_min,
                    now,
                ),
                &weather_os::hour_label,
            );
            self.pages.weather_key = Some((self.weather.rev, self.clock.clone()));
            self.request_notches(Repaint::Full, |s| motion::reveal(s.motion.value(now)) > 0.0);
            self.refresh_widget_popup(Button::Weather);
        }
    }

    /// Starts one read: the passive one `wants` asked for, or the card's Refresh (`manual` carries its guard).
    fn start_weather_read(&mut self, now: Instant, manual: Option<(bool, &str)>) {
        let forecast = self.forecast_shown();
        let job = match manual {
            Some((detect, city)) => self.weather.refresh_now(now, detect, city, forecast),
            None => {
                let (detect, city) = (self.settings.detect, &self.settings.city);
                Some(self.weather.start(now, detect, city, forecast))
            }
        };
        if let Some(job) = job {
            let id = job.id;
            if !self.weather_io.spawn(job) {
                self.weather.request_failed(id, now);
            }
            self.sync_settings_place();
        }
    }

    /// The Refresh button of a Weather or Prayer card or of a notch message page: one weather read. Nothing runs
    /// without a configured city or detection, or while a read is running (`refresh_now`); an answer that already
    /// arrived is taken first, so none is dropped.
    pub(super) fn weather_refresh(&mut self) {
        let now = Instant::now();
        let (detect, city) = (self.settings.detect, self.settings.city.clone());
        if !weather::configured(detect, &city) {
            return;
        }
        self.take_weather_answers(now);
        self.start_weather_read(now, Some((detect, &city)));
        // The cards and pages say `Updating...` at once.
        self.pages.weather_key = None;
        self.pages.prayer_key = None;
        self.refresh_weather();
        self.refresh_prayer();
    }
}

/// What Settings says under City: the place in use, with its country and whether its clock is this PC's, or why there is
/// none. Empty leaves the rows their own words.
fn place_note(feed: &Feed, detect: bool, city: &str) -> String {
    match (&feed.place, feed.last_fail) {
        _ if !weather::configured(detect, city) => String::new(),
        (Some(place), _) if place.foreign => {
            format!("{}. Its clock differs from this PC's.", place.label())
        }
        (Some(place), _) => place.label(),
        (None, _) if feed.fetching() => "Looking it up.".into(),
        (None, Some(weather::Fail::Unlocated)) if detect => {
            "Windows can't say where you are.".into()
        }
        (None, Some(weather::Fail::Unlocated)) => "Can't find that city. Try one nearby.".into(),
        (None, Some(_)) => "Couldn't look it up. Trying again soon.".into(),
        // Known by its name alone until something needs it.
        (None, None) => city.into(),
    }
}

/// The Prayer page's message while there are no times, and what it offers: a city, or a retry of the location read.
pub(super) fn prayer_message(
    configured: bool,
    last_fail: Option<weather::Fail>,
    busy: bool,
) -> (&'static str, Action) {
    match last_fail {
        _ if !configured => ("Set a city for prayer times.", Action::SetCity),
        Some(_) if busy => ("Retrying location lookup…", Action::Refresh(true)),
        Some(weather::Fail::Unlocated) => ("Location not found.", Action::SetCity),
        Some(_) => ("Couldn't load your location", Action::Refresh(false)),
        None => (prayer_tab::FINDING, Action::Refresh(busy)),
    }
}

/// The Weather page text is built for the notch tab or the dock tile: the dock never depends on the notch tab.
fn weather_page_wanted(tab_on: bool, tile: bool) -> bool {
    tab_on || tile
}

fn cell_text(label: String, temp: String, icon: Icon) -> String {
    let picture = Icon::ALL.iter().position(|&candidate| candidate == icon);
    format!("{label}\t{temp}\t{}", picture.unwrap_or(0))
}

/// What a card offers under its text, as its row: the Refresh button, or the Set city one.
fn action_row(action: Action) -> Option<(Item, String)> {
    match action {
        Action::None => None,
        Action::SetCity => Some((Item::Widget(WidgetAction::SetCity), "Set city".into())),
        Action::Refresh(busy) => Some((
            Item::Refresh(busy),
            if busy { "Updating..." } else { "Refresh" }.into(),
        )),
    }
}

/// The Weather card (W1 to W7): data with an optional status line, hours still ahead and Refresh when needed; or a
/// message (`Loading...` captioned while the first report loads) with Refresh or Set city.
pub(super) fn weather_card(
    feed: &Feed,
    page: &weather::View,
    (wall, now): (u64, Instant),
    local: prayer_tab::Local,
    fahrenheit: bool,
    label: &dyn Fn(u8) -> String,
) -> Vec<(Item, String)> {
    let mut rows = Vec::new();
    if let Some(message) = page.message {
        let caption = if message == weather::LOADING {
            "Loading..."
        } else {
            ""
        };
        rows.push((Item::Head, format!("Weather\t{caption}")));
        rows.push((Item::Note, message.to_owned()));
        rows.extend(action_row(page.action));
        return rows;
    }
    rows.push((
        Item::Hero(page.icon),
        format!("{}\t{}\t{}", page.temp, page.title, page.icon.label()),
    ));
    rows.extend(feed.status(wall, now).map(|status| (Item::Note, status)));
    if let Some(report) = &feed.report {
        // Rain "soon" is read from the next hour of the forecast: only a report still fresh can say it.
        let fresh = wall.saturating_sub(report.at) < 3600;
        let line = weather_line(
            weather::rain_soon(
                report,
                wall,
                (local.secs / 3600) as u8,
                (local.secs / 60 % 60) as u8,
            )
            .map(|(_, text)| text)
            .filter(|_| fresh),
            weather::rain_from(report, wall, local.offset_min, label),
            page.icon,
            (i32::from(report.tenths) + 5).div_euclid(10),
        )
        .filter(|_| feed.tile_reads(wall)); // past `TILE_STALE` the sky and heat are no longer now
        rows.extend(line.map(|line| (Item::Note, line)));
        let hours = weather::band(report, wall, local.offset_min, fahrenheit, label)
            .into_iter()
            .map(|hour| cell_text(hour.label, hour.temp, hour.icon))
            .collect::<Vec<_>>()
            .join("\n");
        if !hours.is_empty() {
            rows.push((Item::Hours, hours));
        }
    }
    let action = if feed.refresh_shown(wall) {
        Action::Refresh(feed.fetching())
    } else {
        Action::None
    };
    rows.extend(action_row(action));
    rows
}

/// The Prayer card (P1 to P4): today's times, or a message with Refresh or Set city.
pub(super) fn prayer_card(prayer: &prayer_tab::View) -> Vec<(Item, String)> {
    let mut rows = Vec::new();
    if let Some(message) = prayer.message {
        let caption = if message == prayer_tab::FINDING {
            "Loading..."
        } else {
            ""
        };
        rows.push((Item::Head, format!("Prayer\t{caption}")));
        rows.push((Item::Note, message.to_owned()));
        rows.extend(action_row(prayer.action));
        return rows;
    }
    let head = if prayer.secs < 60 {
        format!("{} is now.", prayer.next)
    } else {
        format!("{} {}", prayer.next, prayer.left)
    };
    rows.push((
        Item::Wait((prayer.passed * 1000.0) as u16),
        format!("{}\t{head}\t{}", prayer.at, prayer.hijri),
    ));
    let current = prayer.rows.iter().position(|row| row.current).unwrap_or(4);
    let mut states = slot_states(current, prayer.sun);
    // Ramadan mode: Imsak is the first slot, and while it is the target Fajr is no longer the next row.
    if let Some(fast) = &prayer.fast {
        let imsak = match (fast.to_imsak, fast.began) {
            (true, _) => 1,
            (_, true) => 0,
            _ => 2,
        };
        if fast.to_imsak && states[0] == 1 {
            states[0] = 2;
        }
        rows.push((Item::Slot(imsak), format!("Imsak\t{}", fast.imsak)));
    }
    rows.extend(
        prayer
            .rows
            .iter()
            .take(5)
            .zip(states)
            .map(|(row, state)| (Item::Slot(state), format!("{}\t{}", row.name, row.time))),
    );
    // The week's tally opens the prayer calendar.
    if let Some((_, _, (prayed, owed))) = prayer.tracking {
        rows.push((
            Item::Widget(WidgetAction::PrayerLog),
            format!("This week {prayed} of {owed} prayed"),
        ));
    }
    if let Some(tally) = prayer.fast.as_ref().and_then(|fast| fast.tally) {
        rows.push((Item::Note, format!("{tally} of 30 days fasted")));
        // The chip is hidden before Imsak on the notch (`Fasting::tick`); the card hides its row the same way.
        if let Some(ticked) = prayer.fast.as_ref().and_then(|fast| fast.tick) {
            rows.push((
                Item::Widget(WidgetAction::FastTick),
                if ticked {
                    "Fasted today"
                } else {
                    "Mark as fasted"
                }
                .into(),
            ));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{Fail, Hour, Outcome, Place, Report};
    use std::time::Duration;

    const WALL: u64 = 1_000_000;
    fn place() -> Place {
        Place {
            lat: 300_444,
            lon: 312_357,
            detected: false,
            name: "Cairo".into(),
            area: "Egypt".into(),
            zone: "Africa/Cairo".into(),
            foreign: false,
        }
    }
    fn report(age: u64) -> Report {
        let hour = |hour| Hour {
            hour,
            tenths: 250,
            code: 1,
            at: 0,
        };
        Report {
            at: WALL - age,
            tenths: 290,
            code: 0,
            hi: 300,
            lo: 200,
            hours: vec![hour(15), hour(16), hour(17), hour(18)],
            days: vec![],
            night: false,
        }
    }
    fn local() -> prayer_tab::Local {
        prayer_tab::Local {
            ymd: (2026, 12, 2),
            secs: 14 * 3600 + 20 * 60,
            offset_min: 0,
        }
    }
    fn card(feed: &Feed, configured: bool, now: Instant) -> Vec<(Item, String)> {
        let label = |hour: u8| format!("{hour}h");
        let page = weather::view(
            feed,
            configured,
            false,
            (WALL, 0, local().offset_min, now),
            &label,
        );
        weather_card(feed, &page, (WALL, now), local(), false, &label)
    }
    fn kinds(rows: &[(Item, String)]) -> Vec<&'static str> {
        rows.iter()
            .map(|(item, _)| match item {
                Item::Head => "head",
                Item::Hero(_) => "hero",
                Item::Note => "note",
                Item::Hours => "hours",
                Item::Refresh(false) => "refresh",
                Item::Refresh(true) => "busy",
                Item::Widget(WidgetAction::SetCity) => "city",
                _ => "other",
            })
            .collect()
    }
    fn failed(feed: &mut Feed, now: Instant, fail: Fail) {
        let job = feed.start(now, false, "Cairo", true);
        let outcome = Outcome {
            place: None,
            missed: false,
            result: Err(fail),
        };
        feed.finish(job.id, outcome, now);
    }

    #[test]
    fn a_fresh_card_is_as_small_as_before_and_offers_nothing() {
        let now = Instant::now();
        let feed = Feed::new(Some(place()), Some(report(59 * 60)), false);
        assert_eq!(kinds(&card(&feed, true, now)), ["hero", "hours"]);
    }

    #[test]
    fn a_stale_card_names_its_age_and_offers_refresh_with_the_hours_still_ahead() {
        let now = Instant::now();
        // Fetched two hours ago: the first two entries of the band (15h, 16h) have begun.
        let feed = Feed::new(Some(place()), Some(report(2 * 3600)), false);
        let rows = card(&feed, true, now);
        assert_eq!(kinds(&rows), ["hero", "note", "hours", "refresh"]);
        assert_eq!(rows[1].1, "Updated 2 h ago");
        assert!(rows[2].1.starts_with("17h") && rows[2].1.lines().count() == 2);
        // Five hours on every entry has begun: an empty band leaves no block, and the card is shorter.
        let old = Feed::new(Some(place()), Some(report(5 * 3600)), false);
        assert_eq!(kinds(&card(&old, true, now)), ["hero", "note", "refresh"]);
    }

    #[test]
    fn settings_names_the_place_with_its_country_or_says_why_there_is_none() {
        let mut feed = Feed::new(Some(place()), None, false);
        assert_eq!(place_note(&feed, false, "Cairo"), "Cairo, Egypt");
        assert_eq!(place_note(&feed, false, ""), "");
        feed.place.as_mut().unwrap().foreign = true;
        assert_eq!(
            place_note(&feed, false, "Cairo"),
            "Cairo, Egypt. Its clock differs from this PC's."
        );
        feed.reset(false);
        let typed = place_note(&feed, false, "Atlantis");
        assert_eq!(typed, "Atlantis", "nothing uses it yet");
        let now = Instant::now();
        for (detect, fail, words) in [
            (
                false,
                Fail::Unlocated,
                "Can't find that city. Try one nearby.",
            ),
            (true, Fail::Unlocated, "Windows can't say where you are."),
            (
                false,
                Fail::Network,
                "Couldn't look it up. Trying again soon.",
            ),
        ] {
            let job = feed.start(now, detect, "Atlantis", false);
            let note = place_note(&feed, detect, "Atlantis");
            assert_eq!(note, "Looking it up.");
            let outcome = Outcome {
                place: None,
                missed: false,
                result: Err(fail),
            };
            assert!(feed.finish(job.id, outcome, now));
            assert_eq!(place_note(&feed, detect, "Atlantis"), words);
        }
    }

    #[test]
    fn rain_soon_is_said_only_from_a_fresh_report() {
        let now = Instant::now();
        let wet = |age| {
            let mut data = report(age);
            data.hours[0].code = 61; // the 15h entry
            Feed::new(Some(place()), Some(data), false)
        };
        let said =
            |rows: &[(Item, String)]| rows.iter().any(|(_, text)| text.contains("Pack a coat"));
        assert!(said(&card(&wet(10 * 60), true, now)));
        assert!(
            !said(&card(&wet(2 * 3600), true, now)),
            "an old forecast cannot say it"
        );
    }

    #[test]
    fn the_advice_line_goes_quiet_at_six_hours() {
        let now = Instant::now();
        let hot = |age| {
            let mut data = report(age);
            data.tenths = 360;
            Feed::new(Some(place()), Some(data), false)
        };
        let said = |rows: &[(Item, String)]| {
            rows.iter()
                .any(|(_, text)| text == "Hot out. Drink some water.")
        };
        assert!(said(&card(&hot(30 * 60), true, now)));
        assert!(said(&card(&hot(6 * 3600 - 1), true, now)));
        assert!(!said(&card(&hot(6 * 3600), true, now)));
        assert!(!said(&card(&hot(7 * 3600), true, now)));
    }

    #[test]
    fn updating_and_failed_keep_the_numbers_and_only_the_status_changes() {
        let now = Instant::now();
        let mut feed = Feed::new(Some(place()), Some(report(2 * 3600)), false);
        feed.start(now, false, "Cairo", true);
        let rows = card(&feed, true, now);
        assert_eq!(kinds(&rows), ["hero", "note", "hours", "busy"]);
        assert_eq!(
            (rows[1].1.as_str(), rows[3].1.as_str()),
            ("Updating...", "Updating...")
        );
        let mut feed = Feed::new(Some(place()), Some(report(10 * 60)), false);
        failed(&mut feed, now, Fail::Network);
        let rows = card(&feed, true, now + Duration::from_secs(23 * 60));
        assert_eq!(kinds(&rows), ["hero", "note", "hours", "refresh"]);
        assert_eq!(rows[1].1, "Failed, 23 min ago");
        assert_eq!(
            rows[0].1.split('\t').next(),
            Some("29°"),
            "the numbers stay"
        );
    }

    #[test]
    fn without_a_report_the_card_loads_fails_or_asks_for_a_city() {
        let now = Instant::now();
        let mut feed = Feed::new(None, None, false);
        let rows = card(&feed, true, now);
        assert_eq!(kinds(&rows), ["head", "note", "refresh"]);
        assert_eq!(rows[0].1, "Weather\tLoading...");
        assert_eq!(rows[1].1, "Loading the weather.");
        feed.start(now, false, "Cairo", true);
        assert_eq!(kinds(&card(&feed, true, now))[2], "busy");
        let mut feed = Feed::new(None, None, false);
        failed(&mut feed, now, Fail::Data);
        let rows = card(&feed, true, now);
        assert_eq!(kinds(&rows), ["head", "note", "refresh"]);
        assert_eq!(rows[1].1, "No weather yet. Trying again soon.");
        assert_eq!(rows[0].1, "Weather\t");
        let rows = card(&Feed::new(None, None, false), false, now);
        assert_eq!(kinds(&rows), ["head", "note", "city"]);
        assert_eq!(rows[1].1, "Set a city to see the weather.");
        let mut feed = Feed::new(Some(place()), None, false);
        failed(&mut feed, now, Fail::Unlocated);
        let rows = card(&feed, true, now);
        assert_eq!(kinds(&rows), ["head", "note", "city"]);
        assert_eq!(rows[1].1, "Location not found.");
    }

    #[test]
    fn the_prayer_card_follows_its_four_states() {
        use prayer_tab::View;
        let message = |message, action| View {
            message: Some(message),
            action,
            ..View::default()
        };
        let finding = prayer_card(&message(prayer_tab::FINDING, Action::Refresh(false)));
        assert_eq!(kinds(&finding), ["head", "note", "refresh"]);
        assert_eq!(finding[0].1, "Prayer\tLoading...");
        let busy = prayer_card(&message("Retrying location lookup…", Action::Refresh(true)));
        assert_eq!(kinds(&busy), ["head", "note", "busy"]);
        assert_eq!(busy[0].1, "Prayer\t");
        let failed = prayer_card(&message(
            "Couldn't load your location",
            Action::Refresh(false),
        ));
        assert_eq!(kinds(&failed), ["head", "note", "refresh"]);
        let unset = prayer_card(&message("Set a city for prayer times.", Action::SetCity));
        assert_eq!(kinds(&unset), ["head", "note", "city"]);
        // Times known: the five rows and no button.
        let times = View {
            next: "Asr".into(),
            left: "in 12 min".into(),
            secs: 720,
            rows: (0..5)
                .map(|_| prayer_tab::Row {
                    name: "Fajr",
                    time: "5:00".into(),
                    current: false,
                    mark: None,
                })
                .collect(),
            ..View::default()
        };
        let rows = prayer_card(&times);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].1, "\tAsr in 12 min\t");
        assert!(
            !rows
                .iter()
                .any(|(item, _)| matches!(item, Item::Refresh(_)))
        );
        let now = View { secs: 30, ..times };
        assert_eq!(prayer_card(&now)[0].1, "\tAsr is now.\t");
    }

    #[test]
    fn the_card_offers_the_fasting_tick_only_when_the_notch_chip_shows() {
        let card = |tick| {
            prayer_card(&prayer_tab::View {
                fast: Some(prayer_tab::Fasting {
                    tick,
                    tally: Some(3),
                    ..Default::default()
                }),
                ..prayer_tab::View::default()
            })
        };
        let has = |rows: &[(Item, String)]| {
            rows.iter()
                .any(|(item, _)| matches!(item, Item::Widget(WidgetAction::FastTick)))
        };
        assert!(!has(&card(None)), "before Imsak there is no chip");
        assert!(has(&card(Some(false))) && has(&card(Some(true))));
    }

    #[test]
    fn the_prayer_message_picks_set_city_or_refresh_by_state() {
        let state = |configured, fail, busy| prayer_message(configured, fail, busy).1;
        let (net, lost) = (Some(Fail::Network), Some(Fail::Unlocated));
        assert_eq!(state(false, None, false), Action::SetCity);
        assert_eq!(state(true, None, false), Action::Refresh(false));
        assert_eq!(
            state(true, None, true),
            Action::Refresh(true),
            "inert while it runs"
        );
        assert_eq!(state(true, net, false), Action::Refresh(false));
        assert_eq!(state(true, net, true), Action::Refresh(true));
        assert_eq!(state(true, lost, false), Action::SetCity);
        assert_eq!(
            prayer_message(true, net, false).0,
            "Couldn't load your location"
        );
    }

    #[test]
    fn the_dock_tile_builds_the_weather_page_with_the_notch_tab_off() {
        assert!(weather_page_wanted(false, true));
        assert!(weather_page_wanted(true, false));
        assert!(!weather_page_wanted(false, false));
    }

    #[test]
    fn every_new_string_is_short_plain_and_free_of_dashes() {
        let strings = [
            "Updating...",
            "Refresh",
            "Set city",
            "Loading...",
            "Failed, 23 min ago",
            "Updated 2 h ago",
            "Open-Meteo · failed, 23 min ago",
        ];
        for text in strings {
            assert!(!text.contains(['!', '\u{2014}']), "{text}");
            assert!(text.split_whitespace().count() <= 7, "{text}");
        }
    }
}
