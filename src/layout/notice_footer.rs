use super::*;
use crate::power::{THREE_NOTICE_BUTTONS, WIDE_NOTICE_BUTTON};
use crate::tabs::Tab;

const PLATE_HEIGHT: f32 = 44.0;
const INSET: f32 = super::PAD;
const PRIMARY_WIDTH: f32 = 64.0;
const QUIET_WIDTH: f32 = 72.0;
/// The third button's Dismiss, leftmost.
const DISMISS_WIDTH: f32 = 64.0;
const BUTTON_HEIGHT: f32 = 28.0;
/// Between the two buttons, and from the text to the leftmost one.
const GAP: f32 = 8.0;
const COMPACT_ROW_HEIGHT: f32 = 40.0;
/// The adhkar row holds an Arabic line over its meaning, so it is 12 DIP taller.
const TALL_ROW_HEIGHT: f32 = 52.0;
static TALL: AtomicBool = AtomicBool::new(false);
/// Set by the host with the notice: whether the compact row is the 52 high adhkar row.
pub fn set_notice_tall(tall: bool) {
    TALL.store(tall, Relaxed);
}
fn row_height() -> f32 {
    if TALL.load(Relaxed) {
        TALL_ROW_HEIGHT
    } else {
        COMPACT_ROW_HEIGHT
    }
}
static TOP: AtomicU16 = AtomicU16::new(0);
/// How many buttons the notice on the footer carries (0, 1 primary, 2 quiet and primary, the wide one, or three:
/// Dismiss left of the pair).
static BUTTONS: AtomicU8 = AtomicU8::new(0);

/// The compact row's width for a notice with `buttons`.
fn compact_width(buttons: u8) -> f32 {
    match buttons {
        THREE_NOTICE_BUTTONS => 420.0,
        2 | WIDE_NOTICE_BUTTON => 360.0,
        _ => 320.0,
    }
}

/// A clickable part of the footer: the row, the rightmost (primary) button, the quiet one left of it, or Dismiss
/// left of both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Row,
    Primary,
    Quiet,
    Dismiss,
}

pub(super) fn grow_glance(from: NotchShape, shown: f32) -> NotchShape {
    if !active() {
        return from;
    }
    NotchShape {
        width: from.width + (compact_width(BUTTONS.load(Relaxed)) - from.width).max(0.0) * shown,
        height: from.height + (row_height() + 4.0) * shown,
        radius: from.radius + (row_height() + 4.0) / 2.0 * shown,
        ..from
    }
}

fn plate_top(page: Tab, track: bool, height: u16) -> u16 {
    let base = (NOTCH_EXPANDED.height as u16).max(height);
    if page == Tab::Media && track && height == 0 {
        return base + 4 + super::lyric_room().round() as u16;
    }
    let last_target = match page {
        Tab::Prayer => 118,
        Tab::Weather => 116,
        _ => 0,
    };
    (base - 8).max(last_target + 8)
}

/// `buttons` is `None` when no footer shows, else how many buttons it carries.
pub fn set_notice_footer(page: Tab, track: bool, buttons: Option<u8>) {
    let top = if buttons.is_some() {
        plate_top(page, track, PAGE_HEIGHT.load(Relaxed))
    } else {
        0
    };
    TOP.store(top, Relaxed);
    BUTTONS.store(buttons.unwrap_or(0), Relaxed);
}

pub(super) fn active() -> bool {
    TOP.load(Relaxed) != 0
}

pub(super) fn grown_height(base: f32, shown: f32) -> Option<f32> {
    let top = TOP.load(Relaxed);
    (top != 0).then(|| base + (f32::from(top) + PLATE_HEIGHT + 10.0 - base) * shown)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoticeFooter {
    pub plate: Bounds,
    pub text: Bounds,
    /// The primary (rightmost) button, the quiet one left of it and Dismiss left of both, when the notice carries them.
    pub button: Option<Bounds>,
    pub quiet: Option<Bounds>,
    pub dismiss: Option<Bounds>,
    pub compact: bool,
    /// The button under the pointer, which draws lifted.
    pub hover: Option<Part>,
    body: NotchBody,
    radius: f32,
    dpi: u32,
}

impl NoticeFooter {
    pub fn current(
        window_width: i32,
        dpi: u32,
        progress: f32,
        track: bool,
        shown: f32,
    ) -> Option<Self> {
        let top = TOP.load(Relaxed);
        if top == 0 || shown <= 0.0 {
            return None;
        }
        let shape = notch_shape(progress, track);
        let body = notch_body(window_width, dpi, shape);
        let compact = motion::reveal(progress) == 0.0;
        let top = if compact {
            glance_row_top(track) + 14.0 * motion::smooth(progress / 0.35)
        } else {
            f32::from(top) - 65.0 * (1.0 - progress).max(0.0)
        };
        let footer = Self::new(
            body,
            notch_radius(body, shape, dpi),
            window_width,
            dpi,
            top + 5.0 * (1.0 - shown),
            compact,
            BUTTONS.load(Relaxed),
        );
        (footer.plate.y < body.height).then_some(footer)
    }

    pub(crate) fn new(
        body: NotchBody,
        radius: f32,
        window_width: i32,
        dpi: u32,
        top: f32,
        compact: bool,
        buttons: u8,
    ) -> Self {
        let (inset, height, padding) = if compact {
            (8.0, row_height(), 8.0)
        } else {
            (INSET, PLATE_HEIGHT, 8.0)
        };
        let mut plate = scaled_bounds((0.0, top, 0.0, height), dpi);
        let width = if compact {
            body.width.min(scaled(compact_width(buttons), dpi))
        } else {
            body.width
        };
        plate.width = width.min(window_width) - 2 * scaled(inset, dpi);
        plate.x = (body.width - plate.width).div_euclid(2);
        let mut right = plate.x + plate.width - scaled(padding, dpi);
        let mut slot = |width: f32| {
            let mut slot = scaled_bounds(
                (
                    0.0,
                    top + (height - BUTTON_HEIGHT) / 2.0,
                    width,
                    BUTTON_HEIGHT,
                ),
                dpi,
            );
            slot.x = right - slot.width;
            right = slot.x - scaled(GAP, dpi);
            slot
        };
        let button = (buttons > 0).then(|| {
            slot(if buttons == WIDE_NOTICE_BUTTON {
                128.0
            } else {
                PRIMARY_WIDTH
            })
        });
        let quiet = matches!(buttons, 2 | THREE_NOTICE_BUTTONS).then(|| slot(QUIET_WIDTH));
        let dismiss = (buttons == THREE_NOTICE_BUTTONS).then(|| slot(DISMISS_WIDTH));
        // The text ends 8 DIP before the leftmost button, or 12 before the row's end.
        let end = if buttons > 0 {
            right
        } else {
            plate.x + plate.width - scaled(12.0, dpi)
        };
        let left = plate.x + scaled(if compact { 48.0 } else { 46.0 }, dpi);
        let text = Bounds {
            x: left,
            width: end - left,
            ..plate
        };
        Self {
            plate,
            text,
            button,
            quiet,
            dismiss,
            compact,
            hover: None,
            body,
            radius,
            dpi,
        }
    }

    /// The round icon disc: 32 DIP in the compact row (16 from the body edge), 28 on the open plate.
    pub fn disc(self) -> Bounds {
        let (x, y, size) = if self.compact {
            (8.0, 4.0, 32.0)
        } else {
            (8.0, 8.0, 28.0)
        };
        let mut disc = scaled_bounds((x, y, size, size), self.dpi);
        disc.x += self.plate.x;
        disc.y += self.plate.y;
        disc
    }

    pub fn plate_radius(self) -> f32 {
        self.plate.height as f32 / 2.0
    }

    pub fn hit(self, point: (i32, i32), part: Part) -> bool {
        let (x, y) = (
            (point.0 - self.body.left) as f32 + 0.5,
            point.1 as f32 + 0.5,
        );
        if y >= self.body.height as f32 {
            return false;
        }
        let edge = notch_left(self.body, self.radius, y) - self.body.left as f32;
        if x < edge || x >= self.body.width as f32 - edge {
            return false;
        }
        let bounds = match part {
            Part::Row => Some(self.plate),
            Part::Primary => self.button,
            Part::Quiet => self.quiet,
            Part::Dismiss => self.dismiss,
        };
        bounds.is_some_and(|bounds| rounded_hit(bounds, bounds.height as f32 / 2.0, x, y))
    }
}

fn glance_shape(media: bool) -> NotchShape {
    pill(
        if media { MEDIA_NOTCH } else { NOTCH },
        NOTCH_EXPANDED,
        PILL_PERCENT.load(Relaxed),
    )
}

fn glance_row_top(media: bool) -> f32 {
    glance_shape(media).height - 2.0
}

pub fn notice_glance_at(width: i32, dpi: u32, media: bool, (x, y): (i32, i32)) -> bool {
    let shape = glance_shape(media);
    let body = notch_body(width, dpi, shape);
    if !(0..scaled(glance_row_top(media), dpi)).contains(&y) {
        return false;
    }
    let edge = notch_left(body, notch_radius(body, shape, dpi), y as f32 + 0.5);
    let x = x as f32 + 0.5;
    x >= edge && x < (2 * body.left + body.width) as f32 - edge
}

fn rounded_hit(bounds: Bounds, radius: f32, x: f32, y: f32) -> bool {
    let x = x - bounds.x as f32;
    let y = y - bounds.y as f32;
    let (width, height) = (bounds.width as f32, bounds.height as f32);
    if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
        return false;
    }
    let radius = radius.min(width.min(height) / 2.0);
    let dx = x - x.clamp(radius, width - radius);
    let dy = y - y.clamp(radius, height - radius);
    dx * dx + dy * dy <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_buttons_use_the_drawn_capsules_and_respect_the_body_clip() {
        for dpi in [96, 120, 144] {
            let shape = NotchShape {
                width: 360.0,
                height: 74.0,
                radius: 37.0,
                ..NOTCH
            };
            let body = notch_body(scaled(440.0, dpi), dpi, shape);
            let radius = notch_radius(body, shape, dpi);
            let row = NoticeFooter::new(body, radius, scaled(440.0, dpi), dpi, 28.0, true, 2);
            let (primary, quiet) = (row.button.unwrap(), row.quiet.unwrap());
            let centre = |b: Bounds| (body.left + b.x + b.width / 2, b.y + b.height / 2);
            let (x, y) = centre(primary);
            assert!(row.hit((x, y), Part::Primary));
            assert!(!row.hit((x, y), Part::Quiet));
            assert!(row.hit(centre(quiet), Part::Quiet));
            assert!(!row.hit(centre(quiet), Part::Primary));
            assert!(row.hit((body.left + row.text.x, y), Part::Row));
            assert!(!row.hit((body.left + row.text.x, y), Part::Primary));
            assert!(!row.hit((body.left + primary.x, primary.y), Part::Primary));
            assert!(quiet.x + quiet.width < primary.x, "a gap between them");
            assert!(
                row.text.x + row.text.width < quiet.x,
                "text ends before the quiet button"
            );
            let cropped = NoticeFooter::new(
                NotchBody { height: y, ..body },
                radius,
                scaled(440.0, dpi),
                dpi,
                28.0,
                true,
                2,
            );
            assert!(!cropped.hit((x, y), Part::Primary));
        }
    }

    #[test]
    fn the_compact_row_sits_on_the_spacing_grid() {
        // The glance grows the notch to the row's own width (320 with no buttons set).
        let shape = NotchShape {
            width: compact_width(0),
            height: 74.0,
            radius: 37.0,
            ..NOTCH
        };
        let body = notch_body(440, 96, shape);
        let row = NoticeFooter::new(body, 37.0, 440, 96, 28.0, true, 2);
        let (primary, quiet, disc) = (row.button.unwrap(), row.quiet.unwrap(), row.disc());
        let edge = (body.width - row.plate.width) / 2;
        assert_eq!(edge, 8, "row inset");
        assert_eq!(disc.x, 16, "disc 16 from the body edge");
        assert_eq!((disc.width, disc.y - row.plate.y), (32, 4));
        assert_eq!(row.text.x, 56);
        assert_eq!(
            body.width - (primary.x + primary.width),
            16,
            "buttons end 16 from the body edge"
        );
        assert_eq!(primary.x - (quiet.x + quiet.width), 8, "button gap");
        assert_eq!(quiet.x - (row.text.x + row.text.width), 8, "text to button");
    }

    #[test]
    fn three_buttons_each_hit_their_own_capsule_and_the_text_still_has_room() {
        for dpi in [96, 120, 144] {
            let shape = NotchShape {
                width: 420.0,
                height: 74.0,
                radius: 37.0,
                ..NOTCH
            };
            let width = scaled(440.0, dpi);
            let body = notch_body(width, dpi, shape);
            let radius = notch_radius(body, shape, dpi);
            let row = NoticeFooter::new(body, radius, width, dpi, 28.0, true, THREE_NOTICE_BUTTONS);
            let (primary, quiet, dismiss) = (
                row.button.unwrap(),
                row.quiet.unwrap(),
                row.dismiss.unwrap(),
            );
            let centre = |b: Bounds| (body.left + b.x + b.width / 2, b.y + b.height / 2);
            for (bounds, part) in [
                (primary, Part::Primary),
                (quiet, Part::Quiet),
                (dismiss, Part::Dismiss),
            ] {
                let hits: Vec<_> = [Part::Primary, Part::Quiet, Part::Dismiss]
                    .into_iter()
                    .filter(|&p| row.hit(centre(bounds), p))
                    .collect();
                assert_eq!(hits, [part], "dpi {dpi}");
            }
            assert!(dismiss.x + dismiss.width < quiet.x && quiet.x + quiet.width < primary.x);
            assert!(row.text.x + row.text.width < dismiss.x);
            assert!(
                row.text.width >= scaled(96.0, dpi),
                "dpi {dpi}: {}",
                row.text.width
            );
        }
        // Two buttons keep their layout and have no Dismiss.
        let body = notch_body(
            440,
            96,
            NotchShape {
                width: 360.0,
                height: 74.0,
                radius: 37.0,
                ..NOTCH
            },
        );
        assert!(
            NoticeFooter::new(body, 37.0, 440, 96, 28.0, true, 2)
                .dismiss
                .is_none()
        );
    }

    #[test]
    fn a_notice_without_buttons_has_none_to_hit() {
        let shape = NotchShape {
            width: 320.0,
            height: 74.0,
            radius: 37.0,
            ..NOTCH
        };
        let body = notch_body(440, 96, shape);
        let row = NoticeFooter::new(body, 37.0, 440, 96, 28.0, true, 0);
        assert!(row.button.is_none() && row.quiet.is_none());
        assert!(!row.hit((body.left + body.width / 2, 48), Part::Primary));
    }

    #[test]
    fn the_open_footer_clears_page_controls() {
        assert_eq!(plate_top(Tab::Media, false, 0), 120);
        assert_eq!(plate_top(Tab::Media, true, 0), 132);
        assert!(plate_top(Tab::Prayer, false, 0) >= 126);
        // Under the last row of any list, with the footer still inside the window at the open overshoot.
        for count in 1..=crate::remind::MAX {
            let page = reminders_height(count);
            let last = super::super::remind_cancel(count - 1, 96);
            assert!(i32::from(plate_top(Tab::Timer, false, page)) >= last.y + last.height);
            assert!(
                page < crate::layout::dhikr::READ_HEIGHT,
                "{count}: as tall as the reader"
            );
        }
    }
}
