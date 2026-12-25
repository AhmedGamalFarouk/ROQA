//! The rows that offer something once, each with its own buttons (`power::Offer`): what a click on one does.

use super::*;
use crate::launch::{COULD_NOT, Failure, Target};
use power::Offer;

/// A question waits this long for its answer.
const QUESTION: Duration = Duration::from_secs(20);

impl Desktop {
    /// Shows `offer` on the notice row, or lets it wait its turn there.
    pub(super) fn show_offer(&mut self, words: String, offer: Offer) {
        let hold = match offer {
            Offer::City | Offer::Updated => PRAYER_NOTICE,
            Offer::Crashed => QUESTION,
        };
        self.pill_with(Some(words), hold, power::Extra::Offer(offer));
    }

    /// A button of an offer was clicked, and its row has gone.
    pub(super) fn offer_clicked(&mut self, offer: Offer, button: layout::Part) {
        match (offer, button) {
            (Offer::City, _) => self.open_method_settings(),
            (Offer::Updated, _) => open_page(crate::update::notes()),
            (Offer::Crashed, layout::Part::Primary) => open_page(crate::problem::page()),
            (Offer::Crashed, _) => {}
        }
    }
}

/// Opens a web page in the person's browser.
pub(super) fn open_page(link: String) {
    crate::launch::open(Target::new(link), Failure::Say(COULD_NOT));
}
