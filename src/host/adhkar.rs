//! Adhkar (`cook/design/adhkar.md`): the random dhikr deadline, the quiet nudges' gates, and the morning, evening,
//! Jumu'ah, fasting and Eid notices held through a full-screen app, a call or a locked session. One deadline in the host's one wait; no timer,
//! no thread. The reading page's taps are in `practice.rs`.

use super::*;
use crate::dhikr;
use crate::prayer_tab::Kind;

/// A held notice gives up this long after it fired (Jumu'ah sooner, at Dhuhr).
const HELD: Duration = Duration::from_secs(40 * 60);

/// The random dhikr's next slot, the last slot and phrase shown, and the notices waiting for a gate to clear, oldest
/// first (a later one never replaces an earlier one).
#[derive(Default)]
pub(super) struct Adhkar {
    /// When the next random slot is due, and its second of the day (none: look again just after midnight).
    pub(super) due: Option<(Instant, Option<i32>)>,
    fired: Option<(i64, i32)>,
    last: Option<usize>,
    held: Vec<(prayer_tab::Event, String, Instant)>,
}

/// What a due quiet notice does at its gate: show, drop (an invitation: a nudge, a random dhikr, Kahf, Duha or
/// Tahajjud), or hold (a date-bound one: morning and evening adhkar, Jumu'ah, fasting tomorrow, Arafah and Eid).
#[derive(Debug, PartialEq, Eq)]
enum Fire {
    Show,
    Drop,
    Hold,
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
        let beads = power::Extra::Peek(power::Mark::Beads);
        let kind = event.kind;
        match (kind, gate(kind, self.quiet_blocked())) {
            (_, Fire::Hold) => {
                let wait = match kind {
                    Kind::Jumuah => Duration::from_secs(u64::from(event.lead) * 60).min(HELD),
                    _ => HELD,
                };
                self.adhkar.held.push((event, text, now + wait));
            }
            (_, Fire::Drop) => {}
            (Kind::Morning | Kind::Evening | Kind::Dhikr, Fire::Show) => {
                self.show_notice_with(text, now, beads);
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
        let phrase = dhikr::pick(day, at, self.adhkar.last);
        if self.quiet_blocked()
            || self.power.text().is_some()
            || self.shelf.shots.showing()
            || !self.power.admits(now, PRAYER_NOTICE, beads)
        {
            return;
        }
        if self
            .power
            .announce(dhikr::random_text(phrase), now, PRAYER_NOTICE, beads)
        {
            self.adhkar.last = Some(phrase);
            self.present_notice();
        }
    }
    /// Random dhikr (Off, 2, 4 or 6 a day): one deadline to the next slot, none while off; held notices show, oldest
    /// first, once nothing blocks them. Slots are banded and seeded by the date (`dhikr::slots`), so a restart
    /// never reshuffles the day, and one more than 5 minutes late (after a sleep) is skipped.
    #[inline(never)]
    pub(super) fn refresh_dhikr(&mut self) -> u32 {
        let now = Instant::now();
        self.adhkar.held.retain(|&(_, _, until)| now < until);
        if !self.adhkar.held.is_empty() && !self.quiet_blocked() {
            for (event, text, until) in std::mem::take(&mut self.adhkar.held) {
                self.show_notice_with(
                    held_text(event, text, until, now),
                    now,
                    power::Extra::Peek(power::Mark::Beads),
                );
            }
        }
        let count = self.settings.dhikr_random;
        if count == 0 {
            self.adhkar.due = None;
            return INFINITE;
        }
        let local = prayer_os::local_now();
        let day = prayer_tab::day_number(local.ymd);
        if let Some((_, slot)) = self.adhkar.due.filter(|&(due, _)| now >= due) {
            self.adhkar.due = None;
            if let Some(at) = slot {
                self.adhkar.fired = Some((day, at));
                if local.secs - at <= dhikr::STALE {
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
                    Some(at),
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
    }
    /// A click on an adhkar notice's row: Morning or Evening opens its reading page (even with the Dhikr tab off); a
    /// random dhikr or the after-prayer nudge opens the Dhikr tab when it is on.
    pub(super) fn adhkar_clicked(&mut self) {
        let text = self.power.text().unwrap_or_default();
        if let Some(evening) = prayer_tab::adhkar_of(text) {
            self.open_reading(evening, true);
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
