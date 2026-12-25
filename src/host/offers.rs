//! The rows that offer something once, each with its own buttons (`power::Offer`): what a click on one does.

use super::*;
use power::Offer;

impl Desktop {
    /// Shows `offer` on the notice row, or lets it wait its turn there.
    pub(super) fn show_offer(&mut self, words: String, offer: Offer) {
        self.show_notice_with(words, Instant::now(), power::Extra::Offer(offer));
    }

    /// A button of an offer was clicked, and its row has gone.
    pub(super) fn offer_clicked(&mut self, offer: Offer) {
        match offer {
            Offer::City => self.open_method_settings(),
        }
    }
}
