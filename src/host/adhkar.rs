//! Adhkar (`cook/design/adhkar.md`): the random dhikr deadline, the morning and evening reminders' own deadline
//! (apart from the prayer reminders: a place is all they need), the quiet nudges' gates, and the morning, evening,
//! Jumu'ah, fasting and Eid notices held through a full-screen app, a call or a locked session. One deadline in the
//! host's one wait; no timer, no thread. The reading page's taps are in `practice.rs`.

use super::*;
use crate::dhikr;
use crate::prayer_tab::Kind;

/// A held notice gives up this long after it fired (Jumu'ah sooner, at Dhuhr).
const HELD: Duration = Duration::from_secs(40 * 60);

/// The random dhikr's next slot, the last slot and phrase shown, the notices waiting for a gate to clear, oldest
/// first (a later one never replaces an earlier one, each with the local day it fired on), and the morning and
/// evening reminders' seconds today with what they were computed from.
#[derive(Default)]
pub(super) struct Adhkar {
    /// When the next random slot is due, and its day and second (none: look again just after midnight).
    pub(super) due: Option<(Instant, Option<(i64, i32)>)>,
    fired: Option<(i64, i32)>,
    last: Option<usize>,
    held: Vec<(prayer_tab::Event, String, Instant, i64)>,
    remind: Option<(RemindKey, [Option<i32>; 2])>,
}

/// What the reminders' times follow: the date and UTC offset, the place, the method and Asr, the fine-tune and the
/// minutes after.
type RemindKey = (
    (i32, u32, u32),
    i32,
    i32,
    i32,
    crate::prayer::Method,
    bool,
    [i8; 6],
    u8,
);

/// What a due quiet notice does at its gate: show, drop (an invitation: a nudge, a random dhikr, Kahf, Duha or
/// Tahajjud), or hold (a date-bound one: morning and evening adhkar, Jumu'ah, fasting tomorrow, Arafah and Eid).
#[derive(Debug, PartialEq, Eq)]
enum Fire {
    Show,
    Drop,
    Hold,
}

fn reading_notice(kind: Kind, day: i64) -> power::Extra {
    match kind {
        Kind::Morning | Kind::Evening => power::Extra::Adhkar {
            day,
            evening: kind == Kind::Evening,
        },
        _ => power::Extra::Peek(power::Mark::Beads),
    }
}

fn gate(kind: Kind, blocked: bool) -> Fire {
    match (kind, blocked) {
        (
            Kind::Morning
            | Kind::Evening
            | Kind::Jumuah
            | Kind::Fast
            | Kind::White
            | Kind::Arafah
            | Kind::EidEve
            | Kind::Eid,
            true,
        ) => Fire::Hold,
        (_, true) => Fire::Drop,
        _ => Fire::Show,
    }
}

/// A held notice's line when it finally shows: Jumu'ah counts the minutes left to Dhuhr again, the rest read as fired.
fn held_text(event: prayer_tab::Event, text: String, until: Instant, now: Instant) -> String {
    if event.kind != Kind::Jumuah {
        return text;
    }
    let lead = until.saturating_duration_since(now).as_secs().div_ceil(60) as u32;
    prayer_tab::notice(prayer_tab::Event { lead, ..event }, true)
}

impl Desktop {
    /// The nudges show only where they can be seen and stay out of a call: a full-screen app, a locked session or the
    /// mic in use blocks them.
    fn quiet_blocked(&self) -> bool {
        !self.fullscreen.is_empty()
            || native_window::LOCKED.load(std::sync::atomic::Ordering::Relaxed)
            || self.pages.dots.used().mic
    }
    /// A due quiet reminder: dhikr, morning and evening on the quiet Peek row, the rest as plain notices. While
    /// blocked an invitation is dropped and a date-bound notice is held and retried (`refresh_dhikr`) until `HELD`
    /// has passed (Jumu'ah until Dhuhr), then shown on the quiet Peek row.
    pub(super) fn fire_quiet(&mut self, event: prayer_tab::Event, text: String, now: Instant) {
        let kind = event.kind;
        let day = prayer_tab::day_number(prayer_os::local_now().ymd);
        match (kind, gate(kind, self.quiet_blocked())) {
            (_, Fire::Hold) => {
                let wait = match kind {
                    Kind::Jumuah => Duration::from_secs(u64::from(event.lead) * 60).min(HELD),
                    _ => HELD,
                };
                self.adhkar.held.push((event, text, now + wait, day));
            }
            (_, Fire::Drop) => {}
            (Kind::Morning | Kind::Evening | Kind::Dhikr, Fire::Show) => {
                self.show_notice_with(text, now, reading_notice(kind, day));
            }
            _ => self.show_notice(text, now),
        }
    }
    /// The five prayers' times today in seconds (neighbour days included), for the random dhikr's keep-out; none
    /// without a place.
    fn prayer_seconds(&mut self, local: prayer_tab::Local) -> Vec<i32> {
        self.prayer_params(local)
            .and_then(|params| crate::prayer::timeline(&params, local.ymd))
            .map_or_else(Vec::new, |line| {
                line.into_iter()
                    .filter(|&(_, prayer)| prayer != crate::prayer::Prayer::Sunrise)
                    .map(|(at, _)| at)
                    .collect()
            })
    }
    /// A random dhikr is due: dropped, never queued, when the row is busy or a gate blocks it.
    fn show_random(&mut self, day: i64, at: i32, now: Instant) {
        let beads = power::Extra::Peek(power::Mark::Beads);
        if self.quiet_blocked()
            || (matches!(self.page(), Tab::Dhikr | Tab::Prayer)
                && self.surfaces.iter().any(|s| s.expanded()))
            || self.power.text().is_some()
            || self.shelf.shots.showing()
            || !self.power.admits(now, PRAYER_NOTICE, beads)
        {
            return;
        }
        let phrase = dhikr::pick(day, at, self.settings.dhikr_random, self.adhkar.last);
        if self
            .power
            .announce(dhikr::random_text(phrase), now, PRAYER_NOTICE, beads)
        {
            self.adhkar.last = Some(phrase);
            if !motion::calm()
                && let Some(eyes) = &mut self.pages.eyes
            {
                eyes.dhikr(now);
            }
            self.present_notice();
        }
    }
    /// Whether a morning (`false`) or evening reminder from `day` still holds today: its switch is on, it is today's
    /// and the list is not done yet.
    fn adhkar_live(&self, evening: bool, day: i64, today: i64) -> bool {
        let on = if evening {
            self.settings.adhkar_evening
        } else {
            self.settings.adhkar_morning
        };
        on && day == today && !self.store.adhkar.done(today, evening)
    }
    /// Drops the morning and evening reminders that no longer hold (switched off, list done, another day), held or
    /// waiting in the notice queue.
    pub(super) fn drop_stale_adhkar(&mut self) {
        let today = prayer_tab::day_number(prayer_os::local_now().ymd);
        let held = std::mem::take(&mut self.adhkar.held);
        self.adhkar.held = held
            .into_iter()
            .filter(|&(event, _, _, day)| match event.kind {
                Kind::Morning => self.adhkar_live(false, day, today),
                Kind::Evening => self.adhkar_live(true, day, today),
                _ => true,
            })
            .collect();
        let live = [false, true].map(|evening| self.adhkar_live(evening, today, today));
        self.retire_notices(|extra| {
            matches!(extra, power::Extra::Adhkar { day, evening }
            if day != today || !live[usize::from(evening)])
        });
    }
    /// The morning and evening reminders: `adhkar_after` minutes after today's Fajr and Asr, with only a place
    /// needed (the prayer reminders and tabs may be off). Each shows once a day (the log keeps that across a
    /// restart), never for a list already done, and up to `dhikr::CATCH_UP` late after a sleep or a start. Returns
    /// the wait until the next one or just past midnight.
    fn refresh_adhkar(&mut self, now: Instant) -> u32 {
        let on = [self.settings.adhkar_morning, self.settings.adhkar_evening];
        let local = prayer_os::local_now();
        let params = self.prayer_params(local).filter(|_| on.contains(&true));
        let Some(params) = params else {
            self.adhkar.remind = None;
            return INFINITE;
        };
        let after = self.settings.adhkar_after;
        let key = (
            local.ymd,
            local.offset_min,
            (params.lat * 1e4) as i32,
            (params.lon * 1e4) as i32,
            params.method,
            params.hanafi,
            params.shift,
            after,
        );
        let times = match &self.adhkar.remind {
            Some((known, times)) if *known == key => *times,
            _ => {
                let times = crate::prayer::timeline(&params, local.ymd)
                    .map_or([None, None], |line| prayer_tab::adhkar_times(&line, after));
                self.adhkar.remind = Some((key, times));
                times
            }
        };
        let today = prayer_tab::day_number(local.ymd);
        let (show, wait) = dhikr::reminders(times, on, self.store.adhkar.marks(today), local.secs);
        for (evening, at) in [false, true].into_iter().zip(times) {
            let Some(at) = at.filter(|_| show[usize::from(evening)]) else {
                continue;
            };
            let (told, kind, prayer) = if evening {
                (dhikr::TOLD_PM, Kind::Evening, crate::prayer::Prayer::Asr)
            } else {
                (dhikr::TOLD_AM, Kind::Morning, crate::prayer::Prayer::Fajr)
            };
            // Marked before it shows, held or queues: a restart or a second pass never tells it again.
            self.store.adhkar.log.mark(today, told);
            self.pending.mark(now);
            let event = prayer_tab::Event {
                at,
                prayer,
                lead: 0,
                kind,
            };
            self.fire_quiet(event, prayer_tab::notice(event, false), now);
        }
        (wait as u32).saturating_mul(1000)
    }
    /// Random dhikr (Off, 2, 4 or 6 a day): one deadline to the next slot, none while off; held notices show, oldest
    /// first, once nothing blocks them. Slots are banded and seeded by the date (`dhikr::slots`), so a restart
    /// never reshuffles the day, and one more than 5 minutes late (after a sleep) is skipped, as is one from another
    /// day or not yet due by the wall clock (it was set back). Also keeps the adhkar day, its open reading page and
    /// the morning and evening reminders current.
    #[inline(never)]
    pub(super) fn refresh_dhikr(&mut self) -> u32 {
        let now = Instant::now();
        self.sync_reading();
        // The open reading's recording ending is a deadline too: its chip turns back to Play then.
        let adhkar_wait = self.refresh_adhkar(now).min(self.reading_audio_wait(now));
        self.drop_stale_adhkar();
        self.adhkar.held.retain(|&(_, _, until, _)| now < until);
        if !self.adhkar.held.is_empty() && !self.quiet_blocked() {
            for (event, text, until, day) in std::mem::take(&mut self.adhkar.held) {
                self.show_notice_with(
                    held_text(event, text, until, now),
                    now,
                    reading_notice(event.kind, day),
                );
            }
        }
        let count = self.settings.dhikr_random;
        if count == 0 {
            self.adhkar.due = None;
            return adhkar_wait;
        }
        let local = prayer_os::local_now();
        let day = prayer_tab::day_number(local.ymd);
        if let Some((_, slot)) = self.adhkar.due.filter(|&(due, _)| now >= due) {
            self.adhkar.due = None;
            if let Some((slot_day, at)) = slot {
                if slot_day == day && local.secs >= at {
                    self.adhkar.fired = Some((day, at));
                }
                if dhikr::slot_shows(slot_day, at, day, local.secs) {
                    self.show_random(day, at, now);
                }
            }
        }
        if self.adhkar.due.is_none() {
            // One second past the slot, so a wake a hair early cannot fire it twice; a fired slot is never again next.
            let after = self
                .adhkar
                .fired
                .filter(|&(fired_day, _)| fired_day == day)
                .map_or(local.secs, |(_, at)| local.secs.max(at));
            let prayers = self.prayer_seconds(local);
            self.adhkar.due = Some(match dhikr::next_slot(day, count, after, &prayers) {
                Some(at) => (
                    now + Duration::from_secs((at - local.secs).max(0) as u64 + 1),
                    Some((day, at)),
                ),
                None => (
                    now + Duration::from_secs((86_401 - local.secs).max(1) as u64),
                    None,
                ),
            });
        }
        self.adhkar
            .due
            .map_or(INFINITE, |(due, _)| milliseconds_until(due, now))
            .min(adhkar_wait)
    }
    /// A click on an adhkar notice's row: Morning or Evening opens its reading page (even with the Dhikr tab off); a
    /// random dhikr or the after-prayer nudge opens the Dhikr tab when it is on.
    pub(super) fn adhkar_clicked(&mut self) {
        if let power::Extra::Adhkar { day, evening } = self.power.extra() {
            if self.adhkar_live(
                evening,
                day,
                prayer_tab::day_number(prayer_os::local_now().ymd),
            ) {
                self.open_reading(evening, true);
            }
        } else if self.pages.tabs.on(Tab::Dhikr) {
            self.select_tab(Tab::Dhikr);
            self.move_notches(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_reading_keeps_its_date_and_list_when_the_words_match() {
        let am = reading_notice(Kind::Morning, 101);
        let pm = reading_notice(Kind::Evening, 101);
        assert_ne!(am, reading_notice(Kind::Morning, 100));
        assert_ne!(am, pm);
        assert_ne!(am, reading_notice(Kind::Dhikr, 101));
        assert!(am.footer() && am.row() && pm.row());
        assert_eq!(am.mark(), power::Mark::Beads);
    }

    #[test]
    fn a_blocked_gate_drops_an_invitation_and_holds_a_date_bound_notice() {
        for kind in [Kind::Dhikr, Kind::Kahf, Kind::Duha, Kind::Tahajjud] {
            assert_eq!(gate(kind, true), Fire::Drop, "{kind:?}");
            assert_eq!(gate(kind, false), Fire::Show);
        }
        for kind in [
            Kind::Morning,
            Kind::Evening,
            Kind::Jumuah,
            Kind::Fast,
            Kind::White,
            Kind::Arafah,
            Kind::EidEve,
            Kind::Eid,
        ] {
            assert_eq!(gate(kind, true), Fire::Hold, "{kind:?}");
            assert_eq!(gate(kind, false), Fire::Show);
        }
    }

    #[test]
    fn a_held_jumuah_counts_down_again_and_the_rest_read_as_fired() {
        let now = Instant::now();
        let at = |kind| prayer_tab::Event {
            at: 0,
            prayer: crate::prayer::Prayer::Dhuhr,
            lead: 45,
            kind,
        };
        let line = held_text(
            at(Kind::Jumuah),
            String::new(),
            now + Duration::from_secs(20 * 60),
            now,
        );
        assert_eq!(line, "Jumu'ah in 20 min.");
        assert_eq!(held_text(at(Kind::Eid), "Eid".into(), now, now), "Eid");
    }
}
