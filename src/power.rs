//! Power pill (features B1): a transient notch notice when the power state changes.
//!
//! The window procedure posts a wake on `PBT_APMPOWERSTATUSCHANGE`; the host reads the status once and
//! this state machine decides whether a notice starts. Its end is one host deadline: no thread, no timer,
//! and a machine without a battery never produces a notice.

use std::time::{Duration, Instant};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

/// How long a notice keeps the notch open.
const NOTICE: Duration = Duration::from_secs(4);

/// A question ignores clicks for this long after it shows, so a click meant for something under it is not an answer.
const SETTLE: Duration = Duration::from_millis(500);

/// A plain notice that holds for less does not cut a longer one short in its first moments.
const FIRM: Duration = Duration::from_secs(2);

/// After the pointer leaves a notice it held, the notice stays this long, not its whole hold again.
const RELEASE: Duration = Duration::from_secs(2);

/// A plain notice the row refuses waits for it only when it would show at least this long; a pill of a second
/// or two is stale by then.
const QUEUE_MIN: Duration = Duration::from_secs(3);

/// Plain notices that wait for the row at most; a prayer or a notice cut short by a button row always waits.
const QUEUE: usize = 3;
/// Prayer notices that may wait behind the one on screen; later ones fold into the last as `PRAYERS_MERGED`.
const PRAYER_QUEUE: usize = 3;
const PRAYERS_MERGED: &str = "More prayer times passed.";

/// The notice-worthy power states; a change between them (never a percentage tick) starts a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Charging,
    OnBattery,
    Low,
    Critical,
}

/// `GetSystemPowerStatus` fields: `ACLineStatus`, `BatteryFlag` and `BatteryLifePercent`.
#[derive(Clone, Copy, Debug)]
pub struct Raw {
    pub ac: u8,
    pub flag: u8,
    pub percent: u8,
    /// Seconds of charge left on battery, when Windows knows.
    pub left: Option<u32>,
}

/// The Settings "Low battery at" percent; 0 leaves it to Windows' own low flag.
static LOW_AT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn set_low_at(percent: u8) {
    LOW_AT.store(percent, std::sync::atomic::Ordering::Relaxed);
}

const FLAG_LOW: u8 = 2;
const FLAG_CRITICAL: u8 = 4;
/// "No system battery"; also set in the 255 "unknown" flag.
const FLAG_NO_BATTERY: u8 = 128;

impl Raw {
    pub fn read() -> Option<Self> {
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: a writable, correctly typed status struct.
        unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
        Some(Self {
            ac: status.ACLineStatus,
            flag: status.BatteryFlag,
            percent: status.BatteryLifePercent,
            left: Some(status.BatteryLifeTime).filter(|secs| *secs != u32::MAX),
        })
    }

    fn under_threshold(self) -> bool {
        let at = LOW_AT.load(std::sync::atomic::Ordering::Relaxed);
        at > 0 && self.percent <= at
    }

    /// On battery and low: Windows' flag or the chosen percent. False without a battery.
    pub fn low(self) -> bool {
        matches!(self.state(), Some((State::Low | State::Critical, _)))
    }

    /// The battery as the power notice words it ("Charging 80%"); `None` without a battery.
    pub fn summary(self) -> Option<String> {
        self.state().map(|(state, percent)| text(state, percent))
    }

    /// The percent and whether it is plugged in, for the dock's battery; `None` without a battery.
    pub fn charge(self) -> Option<(u8, bool)> {
        self.state()
            .map(|(state, percent)| (percent, state == State::Charging))
    }

    /// The state and charge to announce; `None` without a battery or with an unknown reading.
    // shortcut: plugged in reads "Charging" even when full or held back; refine with the charging flag
    // if a device reports it reliably at the moment of the event.
    fn state(self) -> Option<(State, u8)> {
        if self.flag & FLAG_NO_BATTERY != 0 || self.percent > 100 {
            return None;
        }
        let state = match (self.ac, self.flag) {
            (1, _) => State::Charging,
            (0, flag) if flag & FLAG_CRITICAL != 0 => State::Critical,
            (0, flag) if flag & FLAG_LOW != 0 || self.under_threshold() => State::Low,
            (0, _) => State::OnBattery,
            _ => return None,
        };
        Some((state, self.percent))
    }
}

fn text(state: State, percent: u8) -> String {
    match state {
        State::Charging => format!("Charging {percent}%"),
        State::OnBattery => format!("On battery {percent}%"),
        State::Low | State::Critical => format!("Battery low {percent}%"),
    }
}

/// The glyph on a notice's round icon disc (`graphics/notice_footer.rs` maps it to a drawn glyph).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    /// No disc: the line starts at the left.
    #[default]
    None,
    Bell,
    Clock,
    Glass,
    Prayer,
    Timer,
    Battery,
    Charging,
    Speaker,
    Muted,
    /// A screen's brightness.
    Sun,
    Drive,
    Keys,
    Rain,
    Info,
    /// A plain notice (`show_notice`): like a prayer it shows over a full-screen app.
    Notice,
    /// The update notice (`update.rs`): an arrow into a tray, then a check once the file is verified.
    Download,
    Check,
    /// An agent's status: its two eyes, in the accent.
    Eyes,
    /// A snoozed reminder.
    Moon,
    /// A place.
    Pin,
    /// ROQA's dock, where the Windows taskbar was.
    Dock,
    /// Starting with Windows.
    Power,
    /// The wheel.
    Mouse,
    /// The dhikr nudges (`Kind::Dhikr`, the adhkar, a random dhikr): a ring of six beads. Unlike `Notice` it never
    /// shows over a full-screen app.
    Beads,
}

/// What the notice row carries besides its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Extra {
    #[default]
    None,
    /// An Eject button for this drive.
    Eject(char),
    /// A progress bar, in percent.
    Progress(u8),
    /// A Snooze button (a due reminder).
    Snooze,
    /// Later and Drank buttons (a water reminder).
    Water,
    /// Dismiss, Later (only when `true`: the prayer's window outlasts the wait, so it can ask again) and Prayed
    /// buttons (prayer tracking's reminder for a prayer not yet recorded); a click on the row dismisses it too. It is
    /// never guarded: it holds a while, and a notice that cuts it short lets it come back.
    Track(bool),
    /// After a sleep, prayers not yet recorded: a click on the row (or its Record button) opens the calendar on this
    /// day. A plain line otherwise, never the adhan's Mute.
    Catch(i64),
    /// Plain confirmation shown in the same place as the reminder it replaces.
    Snoozed,
    /// Deny and Allow buttons for the permission question of this hook process.
    Ask(u32),
    /// A bell before the text: a finished download or a script's line. Otherwise a plain notice.
    Bell,
    /// An app's Windows notification: like `Bell`, and a click on it opens Windows' own notification panel.
    Toast,
    /// A short plain line in the compact row (Caps Lock, a device, rain) with its mark; it never opens the panel.
    Peek(Mark),
    /// Scheduled reading, identified even if its displayed wording changes.
    Adhkar { day: i64, evening: bool },
    /// The update notice at this step (`update.rs`).
    Update(Step),
    /// A line of the first-run hello: no mark; `true` carries Skip, which ends the whole hello.
    Hello(bool),
    /// Something offered once, with its own buttons; a click beside them closes the row.
    Offer(Offer),
}

/// What an offer is about, and what its buttons do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// The place just chosen, and the prayer method there: Change opens that setting.
    City,
    /// The first start of a new version: What's new opens its notes.
    Updated,
    /// ROQA came back from a crash: Report opens a report with the versions filled in.
    Crashed,
    /// The first run asks whether to hide the Windows taskbar: Hide does, and everything else keeps it.
    Taskbar,
    /// Opened by hand once more: Yes opens ROQA with Windows from now on.
    Startup,
}

/// The update notice's steps: an offer (Later, Update), the download (its progress and Cancel), the verified file
/// (Later, Restart) and a failure (a row click dismisses it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Offer,
    OpenRelease,
    Getting(u8),
    Checking,
    Ready,
    Failed,
}

/// The footer's one wide action, for opening a release page in a protected installation folder.
pub const WIDE_NOTICE_BUTTON: u8 = 3;
/// Three buttons: a quiet Dismiss left of the quiet and primary pair.
pub const THREE_NOTICE_BUTTONS: u8 = 4;
/// One button wide enough for "Stop sound" or "What's new".
pub const STOP_NOTICE_BUTTON: u8 = 5;
/// One quiet button: "Change".
pub const CHANGE_NOTICE_BUTTON: u8 = 6;
/// A question's "No" or "Keep" and its short answer.
pub const ANSWER_NOTICE_BUTTONS: u8 = 7;
/// "Snooze 10 min" and "Done".
pub const SNOOZE_NOTICE_BUTTONS: u8 = 8;

impl Extra {
    pub fn footer(self) -> bool {
        matches!(
            self,
            Self::Bell
                | Self::Toast
                | Self::Adhkar { .. }
                | Self::Snooze
                | Self::Water
                | Self::Track(_)
                | Self::Catch(_)
                | Self::Snoozed
                | Self::Peek(_)
                | Self::Eject(_)
                | Self::Progress(_)
                | Self::Update(_)
                | Self::Hello(_)
                | Self::Offer(_)
        )
    }

    /// The glyph on the notice's icon disc.
    pub fn mark(self) -> Mark {
        match self {
            Self::Bell | Self::Toast => Mark::Bell,
            Self::Snooze => Mark::Clock,
            Self::Snoozed => Mark::Moon,
            Self::Water => Mark::Glass,
            Self::Track(_) | Self::Catch(_) => Mark::Prayer,
            Self::Eject(_) => Mark::Drive,
            Self::Peek(mark) => mark,
            Self::Adhkar { .. } => Mark::Beads,
            Self::Update(Step::Offer | Step::OpenRelease | Step::Getting(_) | Step::Checking) => {
                Mark::Download
            }
            Self::Update(Step::Ready) => Mark::Check,
            Self::Update(Step::Failed) => Mark::Info,
            Self::Offer(Offer::City) => Mark::Pin,
            Self::Offer(Offer::Updated) => Mark::Check,
            Self::Offer(Offer::Crashed) => Mark::Info,
            Self::Offer(Offer::Taskbar) => Mark::Dock,
            Self::Offer(Offer::Startup) => Mark::Power,
            _ => Mark::None,
        }
    }

    /// How many buttons the footer row carries: the quiet one and the primary one.
    pub fn buttons(self) -> u8 {
        match self {
            Self::Snooze => SNOOZE_NOTICE_BUTTONS,
            Self::Water
            | Self::Track(false)
            | Self::Catch(_)
            | Self::Update(Step::Offer | Step::Ready) => 2,
            Self::Track(true) => THREE_NOTICE_BUTTONS,
            Self::Eject(_) | Self::Update(Step::Getting(_)) | Self::Hello(true) => 1,
            Self::Peek(Mark::Prayer) => STOP_NOTICE_BUTTON,
            Self::Update(Step::OpenRelease) => WIDE_NOTICE_BUTTON,
            Self::Offer(Offer::City) => CHANGE_NOTICE_BUTTON,
            Self::Offer(Offer::Updated) => STOP_NOTICE_BUTTON,
            Self::Offer(Offer::Crashed | Offer::Taskbar | Offer::Startup) => ANSWER_NOTICE_BUTTONS,
            _ => 0,
        }
    }

    /// A footer row a click on it closes (a hello row's Skip is its one button).
    pub fn row(self) -> bool {
        matches!(
            self,
            Self::Bell
                | Self::Toast
                | Self::Adhkar { .. }
                | Self::Snoozed
                | Self::Catch(_)
                | Self::Peek(_)
                | Self::Update(Step::Failed)
                | Self::Hello(_)
                | Self::Offer(_)
        )
    }

    /// No button or bar: the notice may wait in the queue and may be cut short or dismissed.
    fn plain(self) -> bool {
        matches!(
            self,
            Extra::None
                | Extra::Adhkar { .. }
                | Extra::Bell
                | Extra::Toast
                | Extra::Catch(_)
                | Extra::Snoozed
                | Extra::Peek(_)
                | Extra::Update(Step::Failed)
                | Extra::Hello(_)
                | Extra::Offer(_)
        )
    }
}

#[derive(Default)]
pub struct Power {
    last: Option<State>,
    notice: Option<(String, Instant)>,
    extra: Extra,
    /// When the notice on the row started, and how long it was to hold.
    since: Option<Instant>,
    hold: Duration,
    /// Notices waiting for the row, shown in order when it frees (`promote`); a later one never replaces an
    /// earlier one.
    next: Vec<(String, Duration, Extra)>,
    /// The pointer is on a plain notice: its end is held until it leaves (`hover`).
    held: bool,
    /// The screenshot pill holds the row (`shots`), and whether it is hovered or dragged (held).
    shot: Option<bool>,
    /// The row shows a battery notice (`update`): a newer state replaces it rather than waiting behind it.
    battery: bool,
}

impl Power {
    /// The state at start is the baseline and announces nothing.
    pub fn new(raw: Option<Raw>) -> Self {
        Self {
            last: raw.and_then(Raw::state).map(|(state, _)| state),
            ..Self::default()
        }
    }

    /// True when `raw` is a new state and its notice starts; the same state or an unknown reading is not.
    pub fn update(&mut self, raw: Option<Raw>, now: Instant) -> bool {
        let Some((state, percent)) = raw.and_then(Raw::state) else {
            return false;
        };
        if self.last == Some(state) {
            return false;
        }
        self.last = Some(state);
        if self.battery {
            self.clear();
        }
        let mark = if state == State::Charging {
            Mark::Charging
        } else {
            Mark::Battery
        };
        let shown = self.announce(text(state, percent), now, NOTICE, Extra::Peek(mark));
        self.battery = shown;
        shown
    }

    /// A question, an Eject, a Snooze or a Water waits for a click: nothing takes its row, and a click clears it first
    /// (`clear`).
    fn guarded(&self) -> bool {
        matches!(
            self.extra(),
            Extra::Ask(_)
                | Extra::Eject(_)
                | Extra::Snooze
                | Extra::Water
                | Extra::Update(
                    Step::Offer
                        | Step::OpenRelease
                        | Step::Getting(_)
                        | Step::Checking
                        | Step::Ready
                )
        )
    }

    /// The row shows a low or critical battery notice (the mascot asks for you).
    pub fn low_showing(&self) -> bool {
        self.battery
            && self.notice.is_some()
            && matches!(self.last, Some(State::Low | State::Critical))
    }

    /// A hovered plain notice does not end; a question that arrived over it is not held.
    fn holding(&self) -> bool {
        self.held && !self.guarded()
    }

    /// Whether `announce` with these would take the row now: a producer that must not lose its notice (a due
    /// reminder) asks first.
    pub fn admits(&self, now: Instant, hold: Duration, extra: Extra) -> bool {
        self.takes(now, hold, extra, false)
    }

    /// `admits`, where a prayer (`prayer`) or a button or bar row has priority over a plain notice.
    fn takes(&self, now: Instant, hold: Duration, extra: Extra, prayer: bool) -> bool {
        if matches!(extra, Extra::Update(_)) && self.notice.is_some() {
            return false;
        }
        if self.guarded() || self.shot == Some(true) {
            return false;
        }
        // A showing screenshot pill gives way only to a button row; a plain notice waits for it.
        if self.shot.is_some()
            && !matches!(
                extra,
                Extra::Ask(_) | Extra::Eject(_) | Extra::Snooze | Extra::Water
            )
        {
            return false;
        }
        let live = self.holding() || self.notice.as_ref().is_some_and(|(_, until)| now < *until);
        // A showing prayer is never cut by a later one: that one queues behind it.
        if prayer && live && self.extra == Extra::Peek(Mark::Prayer) {
            return false;
        }
        // A readable notice keeps the row to its end unless the newcomer has priority.
        if live && self.extra.plain() && self.hold >= QUEUE_MIN {
            return prayer || !extra.plain();
        }
        let firm = live
            && self
                .since
                .is_some_and(|since| now.saturating_duration_since(since) < FIRM);
        !(firm && extra.plain() && hold < self.hold)
    }

    /// Shows `text` and its `extra` for `hold` on the row; false, and the row keeps what it shows, when a
    /// guarded, readable or longer notice keeps it. A refused plain notice of `QUEUE_MIN` or more waits its
    /// turn; a readable plain notice a button row cuts short waits first with the time it had left.
    pub fn announce(&mut self, text: String, now: Instant, hold: Duration, extra: Extra) -> bool {
        self.offer(text, now, hold, extra, false)
    }

    /// Wait even for a brief key pill. Repeated expiries need only one place in the queue.
    pub fn queue_awake_end(&mut self, hold: Duration) {
        const TEXT: &str = "Keep awake has ended";
        if self.text() != Some(TEXT) && !self.next.iter().any(|q| q.0 == TEXT) {
            self.next
                .push((TEXT.into(), hold, Extra::Peek(Mark::Clock)));
        }
    }

    /// A prayer's notice: it takes the row from a plain notice or a screenshot pill that is not held, and when
    /// a button row keeps the row it waits first in line.
    pub fn announce_prayer(&mut self, text: String, now: Instant, hold: Duration) -> bool {
        self.yield_shot();
        self.offer(text, now, hold, Extra::Peek(Mark::Prayer), true)
    }

    fn offer(
        &mut self,
        text: String,
        now: Instant,
        hold: Duration,
        extra: Extra,
        prayer: bool,
    ) -> bool {
        if !self.takes(now, hold, extra, prayer) {
            let known = self.text() == Some(text.as_str()) || self.next.iter().any(|q| q.0 == text);
            if prayer {
                // First in line, but behind the prayers already waiting; a prayer is never dropped (the cap is for plain notices).
                let at = self
                    .next
                    .iter()
                    .take_while(|q| q.2 == Extra::Peek(Mark::Prayer))
                    .count();
                self.queue_prayer(at, text, hold);
            } else if (extra.plain() && hold >= QUEUE_MIN && self.next.len() < QUEUE && !known)
                // A water or Eject row is never dropped: one of each waits, however long the row stays taken.
                || (matches!(extra, Extra::Water | Extra::Track(_) | Extra::Eject(_) | Extra::Update(_))
                    && self.extra() != extra
                    && !self.waiting(extra))
            {
                self.next.push((text, hold, extra));
            }
            return false;
        }
        if let Some((cut, until)) = self.notice.take() {
            let left = until.saturating_duration_since(now);
            if (self.extra.plain() || matches!(self.extra, Extra::Track(_)))
                && left >= QUEUE_MIN
                && cut != text
            {
                if self.extra == Extra::Peek(Mark::Prayer) {
                    self.queue_prayer(0, cut, left);
                } else {
                    self.next.insert(0, (cut, left, self.extra));
                }
            }
        }
        self.notice = Some((text, now + hold));
        self.battery = false;
        self.extra = extra;
        self.since = Some(now);
        self.hold = hold;
        true
    }

    /// Queues a prayer at `at` among the waiting prayers. A pointer left over the row must not grow the line
    /// without limit: the prayers past the cap fold into the last kept one, which then reads as a summary
    /// (the newcomer is never dropped silently, and an earlier writer keeps its place).
    fn queue_prayer(&mut self, at: usize, text: String, hold: Duration) {
        self.next
            .insert(at, (text, hold, Extra::Peek(Mark::Prayer)));
        let n = self
            .next
            .iter()
            .take_while(|q| q.2 == Extra::Peek(Mark::Prayer))
            .count();
        if n > PRAYER_QUEUE {
            let longest = self.next.drain(PRAYER_QUEUE..n).map(|q| q.1).max();
            let last = &mut self.next[PRAYER_QUEUE - 1];
            last.0 = PRAYERS_MERGED.to_owned();
            last.1 = last.1.max(longest.unwrap_or_default());
        }
    }

    /// `text` shows on the row or waits for it.
    pub fn holds(&self, text: &str) -> bool {
        self.text() == Some(text) || self.next.iter().any(|queued| queued.0 == text)
    }

    /// Whether a notice with this `extra` waits for the row.
    pub fn waiting(&self, extra: Extra) -> bool {
        self.next.iter().any(|queued| queued.2 == extra)
    }

    /// Drops the waiting notices with this `extra`: what they offer no longer holds (a removed drive, a met goal).
    pub fn forget(&mut self, extra: Extra) {
        self.forget_if(|queued| queued == extra);
    }
    /// `forget` for every waiting notice `stale` picks.
    pub fn forget_if(&mut self, stale: impl Fn(Extra) -> bool) {
        self.next.retain(|queued| !stale(queued.2));
    }

    /// Moves the showing update notice to `step` with `text`, keeping its start; false when none shows.
    pub fn restep(&mut self, step: Step, text: String, now: Instant, hold: Duration) -> bool {
        if !matches!(self.extra(), Extra::Update(_)) {
            return false;
        }
        self.extra = Extra::Update(step);
        self.notice = Some((text, now + hold));
        self.hold = hold;
        true
    }

    /// Drops this feature's pending notice when its switch is off.
    pub fn forget_updates(&mut self) {
        self.next
            .retain(|queued| !matches!(queued.2, Extra::Update(_)));
    }

    /// A queued update follows the current step without moving ahead of another notice.
    pub fn restep_waiting(&mut self, step: Step, text: &str, hold: Duration) -> bool {
        let Some(queued) = self
            .next
            .iter_mut()
            .find(|queued| matches!(queued.2, Extra::Update(_)))
        else {
            return false;
        };
        if queued.2 != Extra::Update(step) || queued.0 != text {
            *queued = (text.to_owned(), hold, Extra::Update(step));
        }
        true
    }

    /// Rewords the showing notice in place, keeping its start and end; true when the words changed.
    pub fn retext(&mut self, text: String) -> bool {
        match &mut self.notice {
            Some((shown, _)) if *shown != text => {
                *shown = text;
                true
            }
            _ => false,
        }
    }

    /// The screenshot pill shows on the free row (`Some`, true while hovered or dragged), or not.
    pub fn set_shot(&mut self, shot: Option<bool>) {
        self.shot = shot;
    }

    /// A prayer takes the row from a showing screenshot pill that is not held; the pill returns after it.
    pub fn yield_shot(&mut self) {
        if self.shot == Some(false) {
            self.shot = None;
        }
    }

    /// Shows the queued notice once the row is free; true when it did.
    pub fn promote(&mut self, now: Instant) -> bool {
        // The first in line keeps its place while the row is still taken (a screenshot pill).
        let Some(&(_, hold, extra)) = self.next.first() else {
            return false;
        };
        if self.notice.is_some() || !self.admits(now, hold, extra) {
            return false;
        }
        let (text, ..) = self.next.remove(0);
        self.announce(text, now, hold, extra)
    }

    /// Whether a question has shown long enough (`SETTLE`) for a click to mean it.
    pub fn settled(&self, now: Instant) -> bool {
        self.since
            .is_none_or(|since| now.duration_since(since) >= SETTLE)
    }

    /// The pointer is on a plain notice (`on`) or left it. While on, the notice does not end; on leaving it ends
    /// `RELEASE` later. A question, Eject or Snooze row keeps its own wait and is not held.
    pub fn hover(&mut self, on: bool, now: Instant) {
        let on = on && self.notice.is_some() && !self.guarded();
        if self.held
            && !on
            && let Some((_, until)) = &mut self.notice
        {
            *until = now + RELEASE;
        }
        self.held = on;
    }

    /// The extra of the notice that shows now.
    pub fn extra(&self) -> Extra {
        self.notice.as_ref().map_or(Extra::None, |_| self.extra)
    }

    /// The drive to eject while its notice shows.
    pub fn eject(&self) -> Option<char> {
        match self.extra() {
            Extra::Eject(letter) => Some(letter),
            _ => None,
        }
    }

    /// Drops the notice at once (a state change that makes it stale); true if one was showing.
    pub fn clear(&mut self) -> bool {
        self.held = false;
        self.notice.take().is_some()
    }

    /// Like `clear`, but a question, Eject or Snooze row stays: only a click or its end takes it.
    pub fn clear_plain(&mut self) -> bool {
        !self.guarded() && self.clear()
    }

    pub fn text(&self) -> Option<&str> {
        self.notice.as_ref().map(|(text, _)| text.as_str())
    }

    pub fn started(&self) -> Option<Instant> {
        self.text()?;
        self.since
    }

    /// True once when the notice has run its course.
    pub fn over(&mut self, now: Instant) -> bool {
        let over = !self.holding() && self.notice.as_ref().is_some_and(|(_, until)| now >= *until);
        if over {
            self.notice = None;
        }
        over
    }

    /// The one instant the host must wake for: the notice's end. `None` adds no deadline.
    pub fn deadline(&self) -> Option<Instant> {
        self.notice
            .as_ref()
            .filter(|_| !self.holding())
            .map(|(_, until)| *until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_expiry_waits_behind_a_key_pill_and_shows_once() {
        let now = Instant::now();
        let mut power = Power::new(None);
        power.announce("Caps lock".into(), now, Duration::from_secs(1), Extra::None);
        power.queue_awake_end(NOTICE);
        power.queue_awake_end(NOTICE);
        assert!(!power.promote(now));
        assert_eq!(power.text(), Some("Caps lock"));
        power.clear();
        assert!(power.promote(now));
        assert_eq!(power.text(), Some("Keep awake has ended"));
        assert_eq!(power.extra(), Extra::Peek(Mark::Clock));
        power.clear();
        assert!(!power.promote(now));
    }

    #[test]
    fn updates_wait_behind_a_timer_and_keep_one_current_queued_step() {
        let now = Instant::now();
        let mut power = Power::new(None);
        assert!(power.announce(
            "Timer done".into(),
            now,
            Duration::from_secs(20),
            Extra::Bell
        ));
        assert!(!power.announce(
            "Offer".into(),
            now,
            Duration::from_secs(60),
            Extra::Update(Step::Offer)
        ));
        assert_eq!(power.text(), Some("Timer done"));
        assert!(power.restep_waiting(Step::Getting(30), "Getting", Duration::from_secs(120)));
        assert!(power.restep_waiting(Step::Ready, "Ready", Duration::from_secs(60)));
        assert_eq!(power.next.len(), 1);
        assert_eq!(power.text(), Some("Timer done"));
        assert!(power.clear());
        assert!(power.promote(now));
        assert_eq!(power.extra(), Extra::Update(Step::Ready));
        assert_eq!(power.text(), Some("Ready"));
        power.clear();
        power.announce("Timer".into(), now, Duration::from_secs(20), Extra::Bell);
        power.announce(
            "Offer".into(),
            now,
            Duration::from_secs(60),
            Extra::Update(Step::Offer),
        );
        power.forget_updates();
        assert!(power.next.is_empty());
        assert_eq!(power.text(), Some("Timer"));
        power.clear();
        assert!(power.announce(
            "Failed".into(),
            now,
            Duration::from_secs(8),
            Extra::Update(Step::Failed)
        ));
        assert!(
            power.clear_plain(),
            "a failed update dismisses with a row click"
        );
    }

    const fn raw(ac: u8, flag: u8, percent: u8) -> Option<Raw> {
        Some(Raw {
            ac,
            flag,
            percent,
            left: None,
        })
    }

    #[test]
    fn readings_map_to_states_and_a_machine_without_a_battery_has_none() {
        let state = |reading: Option<Raw>| reading.and_then(Raw::state).map(|(state, _)| state);
        assert_eq!(state(raw(1, 9, 54)), Some(State::Charging));
        assert_eq!(state(raw(0, 1, 54)), Some(State::OnBattery));
        assert_eq!(state(raw(0, 2, 20)), Some(State::Low));
        assert_eq!(state(raw(0, 4, 4)), Some(State::Critical));
        // Critical wins when both flags are set; plugging in clears a low flag.
        assert_eq!(state(raw(0, 6, 4)), Some(State::Critical));
        assert_eq!(state(raw(1, 2, 20)), Some(State::Charging));
        for none in [raw(1, 128, 255), raw(255, 128, 0), raw(0, 255, 255)] {
            assert_eq!(state(none), None, "{none:?}");
        }
        // Unknown line status or charge announces nothing.
        assert_eq!(state(raw(255, 1, 50)), None);
        assert_eq!(state(raw(0, 1, 255)), None);
        assert_eq!(state(None), None);
    }

    #[test]
    fn the_text_names_the_state_and_the_charge() {
        assert_eq!(text(State::Charging, 54), "Charging 54%");
        assert_eq!(text(State::OnBattery, 54), "On battery 54%");
        assert_eq!(text(State::Low, 10), "Battery low 10%");
        assert_eq!(text(State::Critical, 4), "Battery low 4%");
    }

    #[test]
    fn only_a_state_change_starts_one_notice_that_ends_at_one_deadline() {
        let now = Instant::now();
        let mut power = Power::new(raw(0, 1, 60));
        assert_eq!((power.text(), power.deadline()), (None, None));
        // A percentage tick in the same state, and an unreadable status, start nothing.
        assert!(!power.update(raw(0, 1, 59), now));
        assert!(!power.update(None, now));
        assert!(!power.update(raw(1, 128, 255), now));
        assert_eq!(power.deadline(), None);
        // Plugging in starts "Charging", ending after `NOTICE`.
        assert!(power.update(raw(1, 9, 59), now));
        assert_eq!(power.text(), Some("Charging 59%"));
        assert_eq!(power.deadline(), Some(now + NOTICE));
        assert!(!power.update(raw(1, 9, 60), now), "same state again");
        assert!(!power.over(now + NOTICE - Duration::from_millis(1)));
        assert!(power.over(now + NOTICE));
        assert!(!power.over(now + NOTICE), "ends once");
        assert_eq!((power.text(), power.deadline()), (None, None));
        // Unplugged, then crossing the low and the critical flags, each announces once.
        for (reading, expected) in [
            (raw(0, 1, 30), "On battery 30%"),
            (raw(0, 2, 30), "Battery low 30%"),
            (raw(0, 4, 4), "Battery low 4%"),
        ] {
            assert!(power.update(reading, now), "{expected}");
            assert_eq!(power.text(), Some(expected));
        }
    }

    #[test]
    fn clear_drops_a_stale_notice_once() {
        let now = Instant::now();
        let mut power = Power::new(raw(0, 1, 60));
        assert!(!power.clear(), "nothing to clear");
        power.announce("Focus round paused.".to_owned(), now, NOTICE, Extra::None);
        assert!(power.clear());
        assert_eq!((power.text(), power.deadline()), (None, None));
        assert!(!power.clear());
    }

    #[test]
    fn a_waiting_button_notice_is_not_replaced_by_a_plain_one() {
        let (now, hold) = (Instant::now(), NOTICE);
        let mut power = Power::new(raw(0, 1, 60));
        assert!(power.announce("Bash: git push".into(), now, hold, Extra::Ask(7)));
        // A plain notice, a battery change and a second question leave the first question as it was.
        assert!(!power.announce("Done".into(), now, hold, Extra::None));
        assert!(!power.update(raw(1, 9, 59), now));
        assert!(!power.announce("Rm".into(), now, hold, Extra::Ask(8)));
        assert_eq!(
            (power.text(), power.extra()),
            (Some("Bash: git push"), Extra::Ask(7))
        );
        assert!(!power.settled(now) && power.settled(now + SETTLE));
        // After a click, the next notice shows, and a battery notice carries no old buttons.
        assert!(power.clear());
        assert!(power.announce("Drive connected".into(), now, hold, Extra::Eject('E')));
        assert!(!power.update(raw(0, 1, 59), now));
        assert!(
            !power.announce("Snooze".into(), now, hold, Extra::Ask(9)),
            "a question never takes Eject's row"
        );
        assert!(power.clear());
        assert!(power.announce("Progress".into(), now, hold, Extra::Progress(40)));
        assert!(power.update(raw(1, 9, 59), now));
        assert_eq!(
            (power.text(), power.extra()),
            (Some("Charging 59%"), Extra::Peek(Mark::Charging))
        );
    }

    #[test]
    fn a_longer_notice_is_not_cut_short_and_a_refused_one_waits_its_turn() {
        let (now, second) = (Instant::now(), Duration::from_secs(1));
        let (long, pill) = (Duration::from_secs(8), Duration::from_secs(2));
        let mut power = Power::new(raw(0, 1, 60));
        assert!(power.announce("Prayer".into(), now, long, Extra::None));
        // A short pill in the first 2 s does not replace it and is not worth keeping.
        assert!(!power.announce("Volume 40%".into(), now + second, pill, Extra::None));
        assert!(!power.over(now + second) && !power.promote(now + second));
        assert_eq!(power.text(), Some("Prayer"));
        // 4 s notices wait in order; none replaces another, and a repeat is not queued twice.
        assert!(!power.announce("Drive connected".into(), now + second, NOTICE, Extra::None));
        assert!(!power.announce("Camera connected".into(), now + second, NOTICE, Extra::None));
        assert!(!power.announce("Drive connected".into(), now + second, NOTICE, Extra::None));
        // A readable notice keeps the row to its end: after 2 s a plain one still waits.
        assert!(!power.announce("Volume 41%".into(), now + 2 * second, pill, Extra::None));
        assert!(power.over(now + long));
        assert!(power.promote(now + long));
        assert_eq!(power.text(), Some("Drive connected"));
        assert_eq!(power.deadline(), Some(now + long + NOTICE));
        assert!(power.over(now + long + NOTICE) && power.promote(now + long + NOTICE));
        assert_eq!(power.text(), Some("Camera connected"));
        assert!(
            power.clear() && !power.promote(now + long),
            "the queue is empty now"
        );
        // A short pill may still replace another short one after its first 2 s.
        assert!(power.announce("Volume 40%".into(), now, pill, Extra::None));
        assert!(power.announce("Volume 41%".into(), now + 2 * second, pill, Extra::None));
    }

    #[test]
    fn a_button_row_cuts_a_readable_notice_short_and_it_returns_with_its_time_left() {
        let (now, sec) = (Instant::now(), Duration::from_secs);
        let mut power = Power::default();
        assert!(power.announce("Codex needs you".into(), now, sec(8), Extra::None));
        assert!(power.announce("Bash: ls".into(), now + sec(2), sec(8), Extra::Ask(1)));
        // A plain notice waits behind it; a prayer goes first in line.
        assert!(!power.announce("Water".into(), now + sec(3), sec(8), Extra::None));
        assert!(!power.announce_prayer("Asr".into(), now + sec(3), sec(8)));
        assert!(power.clear());
        for (text, hold) in [("Asr", 8), ("Codex needs you", 6), ("Water", 8)] {
            assert!(power.promote(now + sec(4)), "{text}");
            assert_eq!(power.text(), Some(text));
            assert_eq!(power.deadline(), Some(now + sec(4 + hold)));
            assert!(power.clear());
        }
        // A prayer takes the row from a readable plain notice, which returns after it.
        assert!(power.announce("Mail: Hi".into(), now, sec(7), Extra::Bell));
        assert!(power.announce_prayer("Maghrib".into(), now + sec(1), sec(8)));
        assert!(power.clear() && power.promote(now + sec(1)));
        assert_eq!(
            (power.text(), power.extra()),
            (Some("Mail: Hi"), Extra::Bell)
        );
    }

    #[test]
    fn two_prayers_close_together_show_in_order_and_none_is_dropped() {
        let (now, sec) = (Instant::now(), Duration::from_secs);
        let mut power = Power::default();
        assert!(power.announce_prayer("Dhuhr".into(), now, sec(8)));
        // 47 s later is still inside the first hold only when it is long; here the first still shows.
        assert!(!power.announce_prayer("Maghrib".into(), now + sec(2), sec(8)));
        assert_eq!(
            power.text(),
            Some("Dhuhr"),
            "the earlier one is not replaced"
        );
        assert!(power.clear() && power.promote(now + sec(3)));
        assert_eq!(power.text(), Some("Maghrib"));
        // Full queue: plain notices fill it, two prayers still wait, ahead of them and in order.
        let mut power = Power::default();
        assert!(power.announce("Asr in 5 min".into(), now, sec(8), Extra::Ask(1)));
        for text in ["A", "B", "C", "D"] {
            power.announce(text.into(), now, sec(8), Extra::None);
        }
        assert!(!power.announce_prayer("Dhuhr".into(), now, sec(8)));
        assert!(!power.announce_prayer("Maghrib".into(), now, sec(8)));
        let order: Vec<_> = power.next.iter().map(|q| q.0.as_str()).collect();
        assert_eq!(
            order,
            ["Dhuhr", "Maghrib", "A", "B", "C"],
            "D is the plain notice dropped"
        );
    }

    #[test]
    fn a_prayer_notice_left_under_the_pointer_queues_a_bounded_backlog() {
        let (now, sec) = (Instant::now(), Duration::from_secs);
        let mut power = Power::default();
        assert!(power.announce_prayer("Fajr".into(), now, sec(8)));
        for i in 0..20 {
            assert!(!power.announce_prayer(format!("P{i}"), now + sec(1), sec(8)));
        }
        assert_eq!(power.text(), Some("Fajr"), "the one on screen stays");
        let order: Vec<_> = power.next.iter().map(|q| q.0.as_str()).collect();
        assert_eq!(order, ["P0", "P1", PRAYERS_MERGED], "bounded, in order");
    }

    #[test]
    fn a_question_cutting_a_prayer_keeps_the_backlog_capped_and_plain_notices_follow() {
        let (now, sec) = (Instant::now(), Duration::from_secs);
        let mut power = Power::default();
        assert!(power.announce_prayer("A".into(), now, sec(8)));
        assert!(!power.announce("Drive connected".into(), now + sec(1), sec(8), Extra::None));
        for text in ["B", "C", "D"] {
            assert!(!power.announce_prayer(text.into(), now + sec(1), sec(8)));
        }
        assert!(power.announce("Bash: ls".into(), now + sec(2), sec(8), Extra::Ask(1)));
        let order: Vec<_> = power.next.iter().map(|q| q.0.as_str()).collect();
        assert_eq!(
            order,
            ["A", "B", PRAYERS_MERGED, "Drive connected"],
            "the cut prayer returns first, the cap holds"
        );
        // A further arrival only merges; the line stays at three prayers.
        assert!(!power.announce_prayer("E".into(), now + sec(3), sec(8)));
        assert_eq!(power.next.len(), 4);
        // The prayers drain in order, then the plain notice is promoted.
        for text in ["A", "B", PRAYERS_MERGED, "Drive connected"] {
            assert!(power.clear() && power.promote(now + sec(4)), "{text}");
            assert_eq!(power.text(), Some(text));
        }
    }

    #[test]
    fn a_question_keeps_a_waiting_notice_for_when_it_is_answered() {
        let (now, hold) = (Instant::now(), Duration::from_secs(8));
        let mut power = Power::new(raw(0, 1, 60));
        assert!(power.announce("Bash: git push".into(), now, hold, Extra::Ask(7)));
        assert!(!power.announce("Asr in 5 min".into(), now, hold, Extra::None));
        assert!(!power.announce("Fajr".into(), now, hold, Extra::None));
        // A second question is not queued: the caller tells its hook to ask in the terminal.
        assert!(!power.announce("Rm".into(), now, hold, Extra::Ask(8)));
        assert!(!power.promote(now), "the question still shows");
        assert!(power.clear());
        assert!(power.promote(now));
        assert_eq!(
            (power.text(), power.extra()),
            (Some("Asr in 5 min"), Extra::None)
        );
        assert!(
            power.clear() && power.promote(now),
            "both were kept, in order"
        );
        assert_eq!(power.text(), Some("Fajr"));
    }

    #[test]
    fn a_due_reminder_is_admitted_only_when_its_snooze_can_show() {
        let (now, hold) = (Instant::now(), Duration::from_secs(8));
        let mut power = Power::new(raw(0, 1, 60));
        assert!(power.admits(now, hold, Extra::Snooze));
        // Over a plain notice, even a longer one in its first moments, it shows.
        power.announce("Prayer".into(), now, hold, Extra::None);
        assert!(power.admits(now, hold, Extra::Snooze));
        // Over another Snooze, an Eject or a question it does not: the caller keeps it waiting.
        for held in [Extra::Snooze, Extra::Eject('E'), Extra::Ask(3)] {
            assert!(power.clear());
            power.announce("Held".into(), now, hold, held);
            assert!(!power.admits(now, hold, Extra::Snooze), "{held:?}");
        }
        assert!(power.clear());
        assert!(power.admits(now, hold, Extra::Snooze));
    }
    #[test]
    fn a_question_and_a_timer_click_leave_a_button_row_alone() {
        let (now, hold) = (Instant::now(), Duration::from_secs(8));
        let mut power = Power::new(raw(0, 1, 60));
        // Reminder, then a question: the Snooze row stays and the caller sends the question to the terminal.
        assert!(power.announce("Stretch".into(), now, hold, Extra::Snooze));
        assert!(!power.announce("Bash: ls".into(), now, hold, Extra::Ask(1)));
        assert_eq!(power.extra(), Extra::Snooze);
        // Question, then a timer preset or Pomodoro start: it stays too.
        assert!(power.clear());
        assert!(power.announce("Bash: ls".into(), now, hold, Extra::Ask(1)));
        assert!(!power.clear_plain());
        assert_eq!(power.extra(), Extra::Ask(1));
        // A plain stale notice does clear.
        assert!(power.clear());
        power.announce("Focus round paused.".into(), now, NOTICE, Extra::None);
        assert!(power.clear_plain() && power.text().is_none());
    }

    #[test]
    fn a_desktop_never_shows_a_notice() {
        let mut power = Power::new(raw(1, 128, 255));
        assert!(!power.update(raw(1, 128, 255), Instant::now()));
        assert_eq!(power.deadline(), None);
    }

    #[test]
    fn a_hovered_notice_stays_and_ends_two_seconds_after_the_pointer_leaves() {
        let (mut power, now) = (Power::default(), Instant::now());
        let sec = Duration::from_secs;
        assert!(power.announce("Mail: Hi".into(), now, sec(4), Extra::Bell));
        power.hover(true, now + sec(1));
        assert!(
            !power.over(now + sec(60)),
            "held while the pointer is on it"
        );
        assert_eq!(power.deadline(), None);
        power.hover(false, now + sec(60));
        assert!(!power.over(now + sec(61)));
        assert_eq!(power.deadline(), Some(now + sec(62)));
        assert!(power.over(now + sec(62)));
        // A question is not held, and a hover with nothing showing is nothing.
        power.hover(true, now);
        assert!(power.announce("Run it?".into(), now, sec(4), Extra::Ask(1)));
        assert!(power.over(now + sec(4)));
        power.hover(false, now);
    }

    #[test]
    fn a_bell_notice_waits_its_turn_like_a_plain_one_and_keeps_its_bell() {
        let (mut power, now) = (Power::default(), Instant::now());
        let sec = Duration::from_secs;
        assert!(power.announce("Run it?".into(), now, sec(8), Extra::Ask(1)));
        assert!(!power.announce("Mail: Hi".into(), now, sec(4), Extra::Bell));
        power.clear();
        assert!(power.promote(now));
        assert_eq!(power.extra(), Extra::Bell);
        // A Windows notification's row is the same row: only its click differs.
        let traits = |extra: Extra| (extra.footer(), extra.row(), extra.plain(), extra.mark());
        assert_eq!(traits(Extra::Toast), traits(Extra::Bell));
    }

    #[test]
    fn a_peek_is_a_plain_footer_row_that_queues_and_closes_on_a_click() {
        let (mut power, now) = (Power::default(), Instant::now());
        let sec = Duration::from_secs;
        assert!(
            Extra::Peek(Mark::None).footer()
                && Extra::Peek(Mark::None).row()
                && Extra::Peek(Mark::None).plain()
        );
        assert!(power.announce("Run it?".into(), now, sec(8), Extra::Ask(1)));
        assert!(!power.announce("Caps Lock on.".into(), now, sec(4), Extra::Peek(Mark::Keys)));
        power.clear();
        assert!(power.promote(now));
        assert_eq!(power.extra(), Extra::Peek(Mark::Keys));
        assert!(power.clear_plain());
    }

    #[test]
    fn a_water_notice_waits_for_its_buttons_and_is_no_plain_row() {
        let (mut power, now) = (Power::default(), Instant::now());
        let sec = Duration::from_secs;
        assert!(Extra::Water.footer() && !Extra::Water.row() && !Extra::Water.plain());
        assert_eq!(Extra::Water.buttons(), 2);
        assert!(power.announce("Time for water".into(), now, sec(8), Extra::Water));
        assert!(!power.clear_plain(), "only a button or its end takes it");
        assert!(!power.announce("Caps Lock on".into(), now, sec(4), Extra::Peek(Mark::Keys)));
        assert!(power.clear());
    }

    #[test]
    fn an_offer_is_a_row_with_buttons_that_waits_its_turn() {
        use Offer::{City, Crashed, Startup, Taskbar, Updated};
        for offer in [City, Updated, Crashed, Taskbar, Startup].map(Extra::Offer) {
            assert!(offer.footer() && offer.row() && offer.plain());
            assert!(offer.buttons() > 0 && offer.mark() != Mark::None);
        }
    }

    #[test]
    fn the_after_sleep_offer_opens_the_calendar_and_is_no_adhan() {
        let offer = Extra::Catch(20_000);
        assert!(offer.footer() && offer.row() && offer.plain());
        assert_eq!((offer.buttons(), offer.mark()), (2, Mark::Prayer));
        assert_ne!(
            offer,
            Extra::Peek(Mark::Prayer),
            "never the adhan's row (Mute, over full-screen apps)"
        );
    }

    #[test]
    fn a_tracking_reminder_has_its_buttons_ends_by_itself_and_comes_back_when_cut_short() {
        let (mut power, now) = (Power::default(), Instant::now());
        let sec = Duration::from_secs;
        let track = Extra::Track(true);
        assert!(track.footer() && !track.row() && !track.plain());
        assert_eq!(
            (track.buttons(), Extra::Track(false).buttons(), track.mark()),
            (THREE_NOTICE_BUTTONS, 2, Mark::Prayer),
            "Dismiss, Later and Prayed; no Later when it could not ask again"
        );
        assert!(power.announce("Asr ends in 15 min".into(), now, sec(90), track));
        assert!(!power.guarded(), "never holds the row against everything");
        assert!(power.clear_plain(), "a row click dismisses it");
        // A prayer's own notice takes the row; the reminder waits and returns after it.
        assert!(power.announce("Asr ends in 15 min".into(), now, sec(90), track));
        assert!(power.announce_prayer("Maghrib".into(), now + sec(10), sec(8)));
        assert!(power.waiting(track));
        assert!(power.over(now + sec(20)) && power.promote(now + sec(20)));
        assert_eq!(power.extra(), track);
        // It ends on its own: nothing waits for a click.
        assert!(power.over(now + sec(200)));
    }

    #[test]
    fn a_water_or_eject_row_the_row_refuses_waits_once_and_a_forgotten_one_goes() {
        let (mut power, now) = (Power::default(), Instant::now());
        let sec = Duration::from_secs;
        assert!(power.announce("Time for water".into(), now, sec(8), Extra::Water));
        // The drive prompt waits behind the water row; a second water or a second prompt for it merges.
        assert!(!power.announce("Drive E: connected.".into(), now, sec(8), Extra::Eject('E')));
        assert!(!power.announce("Drive E: connected.".into(), now, sec(8), Extra::Eject('E')));
        assert!(!power.announce("Time for water".into(), now, sec(8), Extra::Water));
        assert!(power.waiting(Extra::Eject('E')) && !power.waiting(Extra::Water));
        assert!(power.clear());
        assert!(power.promote(now));
        assert_eq!(power.extra(), Extra::Eject('E'));
        // Water now waits behind the Eject; a removed drive's prompt is dropped, not shown.
        assert!(!power.announce("Time for water".into(), now, sec(8), Extra::Water));
        assert!(!power.announce("Drive F: connected.".into(), now, sec(8), Extra::Eject('F')));
        power.forget(Extra::Eject('F'));
        assert!(power.clear() && power.promote(now));
        assert_eq!(power.extra(), Extra::Water);
        assert!(
            power.retext(
                "Time for water
Two of eight"
                    .into()
            )
        );
        assert!(
            !power.retext(
                "Time for water
Two of eight"
                    .into()
            )
        );
        assert!(power.clear() && !power.promote(now));
    }
}
