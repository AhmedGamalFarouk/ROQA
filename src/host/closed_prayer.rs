//! The next prayer beside the closed notch's clock (`Settings::pill_prayer`, off by default): what one notch says and
//! how much of it shows. The words come from the Prayer page's own view, so they change with the minute clock and
//! add no timer.

use super::*;
use crate::graphics::{NextPrayer, prayer_pill_width};

pub(super) struct ClosedPrayer {
    /// The last text and its widest form (`prayer_tab::pill_line`); it stays while the line fades out.
    line: [String; 2],
    fx: Tween,
}

impl ClosedPrayer {
    pub(super) fn new() -> Self {
        Self {
            line: Default::default(),
            fx: Tween::rest(0.0),
        }
    }
    /// This frame's line. True when it starts to come or go, so the notch needs frames; a hidden notch lands at once.
    pub(super) fn set(&mut self, line: Option<[String; 2]>, visible: bool) -> bool {
        let to = if line.is_some() { 1.0 } else { 0.0 };
        self.line = line.unwrap_or_else(|| std::mem::take(&mut self.line));
        if self.fx.target() == to {
            return false;
        }
        if visible {
            self.fx.retarget(to, motion::SETTLE_TIME, motion::SETTLE);
        } else {
            self.fx = Tween::rest(to);
        }
        visible
    }
    pub(super) fn running(&self, now: Instant) -> bool {
        self.fx.running(now)
    }
    pub(super) fn scene(&self, now: Instant) -> Option<NextPrayer<'_>> {
        let shown = self.fx.value(now);
        (shown > 0.0).then_some(NextPrayer {
            text: &self.line[0],
            widest: &self.line[1],
            shown,
        })
    }
    /// Sets the plain pill's width for this frame: the system readings', or the clock's with the line beside it.
    pub(super) fn size(&self, pages: &Pages, time: &str, low: bool, now: Instant) -> Result<()> {
        let next = self.scene(now);
        let readings = &pages.sysbar.fx;
        layout::set_sysbar(readings.value(now).max(next.map_or(0.0, |next| next.shown)));
        if let Some(next) = next.filter(|_| readings.target() == 0.0) {
            let width = prayer_pill_width(time, next.widest, pages.dots.alpha(), low)?;
            layout::set_sysbar_width(width);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_keeps_its_words_while_it_fades_out_and_a_hidden_notch_gets_no_frames() {
        let line = || Some(["Fajr 5:15".to_owned(), "Fajr 0:00".to_owned()]);
        let later = || Instant::now() + Duration::from_secs(1);
        let mut next = ClosedPrayer::new();
        assert!(!next.set(None, true));
        assert!(next.scene(later()).is_none());
        assert!(!next.set(line(), false), "hidden: it lands without frames");
        assert_eq!(next.scene(Instant::now()).unwrap().shown, 1.0);
        assert!(!next.set(line(), true), "nothing new");
        assert!(next.set(None, true));
        assert_eq!(next.line[0], "Fajr 5:15");
        assert!(next.scene(later()).is_none());
    }
}
