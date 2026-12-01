//! The Weather page's hours/days disc (`days_button`): its slot and its target.

use super::*;

#[test]
fn the_days_disc_takes_the_header_corner_and_its_target_clears_the_header() {
    for dpi in [96, 120, 144, 192] {
        let (days, title) = (days_button(dpi), page_title(dpi));
        assert_eq!(days, scaled_bounds((320.0, 7.0, 24.0, 24.0), dpi), "{dpi}");
        let eyes = scaled(NOTCH_EXPANDED.width / 2.0 + HEAD_EYES.0 / 2.0, dpi);
        let slack = scaled(2.0, dpi);
        let (left, right) = (days.x - slack, days.x + days.width + slack);
        // The target stays inside the right margin plus its slack, and starts after the eyes and the title.
        assert!(
            right <= scaled(NOTCH_EXPANDED.width - PAD, dpi) + slack,
            "{dpi}"
        );
        assert!(left >= eyes.max(title.x + title.width), "{dpi}");
        let window = scaled(440.0, dpi);
        let body = notch_body(window, dpi, notch_shape(1.0, false)).left;
        let at = |x: i32, progress: f32| {
            days_button_at(
                window,
                dpi,
                progress,
                false,
                (body + x, days.y + days.height / 2),
            )
        };
        assert!(at(days.x - 1, 1.0) && at(days.x + days.width / 2, 1.0));
        assert!(!at(right + 1, 1.0), "off the slack");
        assert!(!at(days.x + 4, 0.5), "closed");
    }
}
