//! The rows that offer something once, each with its own buttons (`power::Offer`): when a new person meets one, and
//! what a click on it does (`design/ease/1-first-minutes.png`).

use super::*;
use crate::launch::{COULD_NOT, Failure, Target};
use power::Offer;

/// A question waits this long for its answer.
const QUESTION: Duration = Duration::from_secs(20);
/// The first thing a new person reads: the hello waits for it.
pub(crate) const TASKBAR: &str = "Hide the Windows taskbar?\nChange it later in Settings";
const STARTUP: &str = "Open ROQA with Windows?\nIt starts when you sign in";
const WHEEL: &str = "Scroll to change tabs";
/// The clicks on other tabs after which the row says that the wheel does it too.
const CLICKS: u8 = 3;

/// Whether this start asks about opening ROQA with Windows. `Some(false)` is never: the switch is on, so it was found.
/// `None` is not now: the very first start (`known` is false) has enough to say, and nobody is there when Windows, an
/// update or a crash starts ROQA.
fn startup_question(known: bool, by_hand: bool, on: bool) -> Option<bool> {
    (on || known && by_hand).then_some(!on)
}

/// Whether a click on the taskbar's question hides it: only Hide does.
fn hides(button: layout::Part) -> bool {
    button == layout::Part::Primary
}

impl Desktop {
    /// Shows `offer` on the notice row, or lets it wait its turn there.
    pub(super) fn show_offer(&mut self, words: String, offer: Offer) {
        let hold = match offer {
            Offer::City | Offer::Updated => PRAYER_NOTICE,
            Offer::Crashed | Offer::Taskbar | Offer::Startup => QUESTION,
        };
        self.pill_with(Some(words), hold, power::Extra::Offer(offer));
    }

    /// A button of an offer was clicked, and its row has gone.
    pub(super) fn offer_clicked(&mut self, offer: Offer, button: layout::Part) {
        match (offer, button) {
            (Offer::City, _) => self.open_method_settings(),
            (Offer::Updated, _) => open_page(crate::update::notes()),
            (Offer::Crashed, layout::Part::Primary) => open_page(crate::problem::page()),
            (Offer::Taskbar, button) if hides(button) => self.hide_taskbar_agreed(),
            (Offer::Startup, layout::Part::Primary) => {
                let on = self.change_settings(|settings| settings.autostart = true);
                self.recover(on, "Start with Windows");
                if !self.settings.autostart {
                    self.show_notice("Couldn't change start at sign-in.".into(), Instant::now());
                }
            }
            (Offer::Crashed | Offer::Taskbar | Offer::Startup, _) => {}
        }
    }

    /// At a start: asks once whether Windows should open ROQA, when a person opens it themselves for a second time.
    pub(super) fn ask_startup(&mut self, by_hand: bool) {
        // With no notch there is no row to ask on.
        let by_hand = by_hand && self.settings.notch;
        let question = startup_question(self.store.guide_seen, by_hand, self.settings.autostart);
        let Some(ask) = question.filter(|_| !self.store.startup_asked) else {
            return;
        };
        self.store.startup_asked = true;
        self.pending.mark(Instant::now());
        if ask {
            self.show_offer(STARTUP.into(), Offer::Startup);
        }
    }

    /// A click brought another tab. After a few, once ever, the row says that the wheel does it too.
    pub(super) fn tab_clicked(&mut self) {
        if self.store.wheel_known {
            return;
        }
        let (now, extra) = (Instant::now(), power::Extra::Peek(power::Mark::Mouse));
        let clicks = &mut self.pages.tabs.clicks;
        *clicks = clicks.saturating_add(1);
        // A busy row is no place for a hint: the next click tries again.
        if *clicks >= CLICKS && self.power.admits(now, PRAYER_NOTICE, extra) {
            self.know_wheel();
            self.show_notice_with(WHEEL.into(), now, extra);
        }
    }

    /// The wheel changed tabs, or ROQA has just said that it does.
    pub(super) fn know_wheel(&mut self) {
        if !self.store.wheel_known {
            self.store.wheel_known = true;
            self.pending.mark(Instant::now());
        }
    }
}

/// Opens a web page in the person's browser.
pub(super) fn open_page(link: String) {
    crate::launch::open(Target::new(link), Failure::Say(COULD_NOT));
}

#[cfg(test)]
mod tests {
    use super::*;
    use layout::Part;

    #[test]
    fn only_the_hide_button_hides_the_taskbar() {
        assert!(hides(Part::Primary));
        for keeps in [Part::Quiet, Part::Row, Part::Dismiss] {
            assert!(!hides(keeps), "{keeps:?}");
        }
    }

    #[test]
    fn the_taskbar_question_goes_without_an_answer_or_with_a_click_beside_it() {
        let (mut power, now) = (Power::default(), Instant::now());
        let question = power::Extra::Offer(Offer::Taskbar);
        assert!(power.announce(TASKBAR.into(), now, QUESTION, question));
        assert!(power.holds(TASKBAR), "the hello waits");
        assert!(!power.over(now + QUESTION / 2) && power.over(now + QUESTION));
        assert!(!power.holds(TASKBAR) && !power.promote(now + QUESTION));
        assert!(power.announce(TASKBAR.into(), now, QUESTION, question));
        assert!(power.clear_plain());
    }

    #[test]
    fn starting_with_windows_is_asked_when_a_person_opens_roqa_again() {
        let ask = startup_question;
        assert_eq!(ask(true, true, false), Some(true));
        // The first time, or a start by Windows, an update or a crash: a later start may still ask.
        assert_eq!(ask(false, true, false), None);
        assert_eq!(ask(true, false, false), None);
        // Whoever has it on found the switch, and is not asked after turning it off.
        assert_eq!(ask(true, false, true), Some(false));
        assert_eq!(ask(true, true, true), Some(false));
    }
}
