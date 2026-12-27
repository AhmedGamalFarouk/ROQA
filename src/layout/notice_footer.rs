use super::*;
use crate::power::{
    ANSWER_NOTICE_BUTTONS, CHANGE_NOTICE_BUTTON, SNOOZE_NOTICE_BUTTONS, STOP_NOTICE_BUTTON,
    THREE_NOTICE_BUTTONS, WIDE_NOTICE_BUTTON,
};

const PLATE_HEIGHT: f32 = 44.0;
const INSET: f32 = super::PAD;
const BUTTON_HEIGHT: f32 = 28.0;
/// Between two buttons, and from the text to the leftmost one.
const GAP: f32 = 6.0;
/// The closed notch with a notice (`design/two-dots`, "Notices"): the row, this far under the screen's edge and as far
/// above the panel's lower edge, and this far in from its sides.
const COMPACT_TOP: f32 = 8.0;
const COMPACT_SIDE: f32 = 12.0;
const COMPACT_ROW_HEIGHT: f32 = 44.0;
/// The adhkar row holds an Arabic line over its meaning, so it is 8 DIP taller.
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

/// Set by the host with the notice: the first-run hint, which hovering it opens.
static HINT: AtomicBool = AtomicBool::new(false);
pub fn set_notice_hint(hint: bool) {
    HINT.store(hint, Relaxed);
}

/// How wide the buttons of a notice are (`Extra::buttons`), from the right: the primary, the quiet, then Dismiss.
fn widths(buttons: u8) -> &'static [f32] {
    match buttons {
        0 => &[],
        1 => &[64.0],
        WIDE_NOTICE_BUTTON => &[128.0],
        THREE_NOTICE_BUTTONS => &[64.0, 72.0, 64.0],
        STOP_NOTICE_BUTTON => &[92.0],
        CHANGE_NOTICE_BUTTON => &[72.0],
        ANSWER_NOTICE_BUTTONS => &[60.0, 44.0],
        SNOOZE_NOTICE_BUTTONS => &[64.0, 100.0],
        _ => &[64.0, 72.0],
    }
}

/// The closed notch's width with a notice of `buttons`.
fn compact_width(buttons: u8) -> f32 {
    match buttons {
        THREE_NOTICE_BUTTONS | SNOOZE_NOTICE_BUTTONS => 420.0,
        0 => 320.0,
        _ => 376.0,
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
    let height = row_height() + 2.0 * COMPACT_TOP;
    let toward = |from: f32, to: f32| from + (to - from) * shown;
    NotchShape {
        width: toward(from.width, compact_width(BUTTONS.load(Relaxed))),
        height: toward(from.height, height),
        radius: toward(from.radius, height / 2.0),
        ..from
    }
}

/// `buttons` is `None` when no footer shows, else how many buttons it carries. `media` is whether the media panel
/// (with its lyric room) is the one shown.
pub fn set_notice_footer(media: bool, buttons: Option<u8>) {
    let top = buttons.map_or(0.0, |_| notice_top(page_base(media)));
    TOP.store(top.round() as u16, Relaxed);
    BUTTONS.store(buttons.unwrap_or(0), Relaxed);
}

pub(super) fn active() -> bool {
    TOP.load(Relaxed) != 0
}

pub(super) fn grown_height(base: f32, shown: f32) -> Option<f32> {
    let top = TOP.load(Relaxed);
    (top != 0).then(|| base + (f32::from(top) + PLATE_HEIGHT + PAD - base) * shown)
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
            COMPACT_TOP + 14.0 * motion::smooth(progress / 0.35)
        } else {
            f32::from(top) - 90.0 * (1.0 - progress).max(0.0)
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
            (COMPACT_SIDE, row_height(), 8.0)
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
        let mut widths = widths(buttons).iter().copied();
        let button = widths.next().map(&mut slot);
        let quiet = widths.next().map(&mut slot);
        let dismiss = widths.next().map(&mut slot);
        // The text ends a gap before the leftmost button, or 12 before the row's end.
        let end = if buttons > 0 {
            right
        } else {
            plate.x + plate.width - scaled(12.0, dpi)
        };
        let left = plate.x + scaled(44.0, dpi);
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

    /// The mark's place: 18 DIP, centred in the row.
    pub fn disc(self) -> Bounds {
        let size = scaled(18.0, self.dpi);
        Bounds {
            x: self.plate.x + scaled(14.0, self.dpi),
            y: self.plate.y + (self.plate.height - size) / 2,
            width: size,
            height: size,
        }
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

/// Where a resting pointer opens the closed notch while a notice has it: the strip over the row, and on the first-run
/// hint everything left of its button.
pub fn notice_glance_at(width: i32, dpi: u32, (x, y): (i32, i32)) -> bool {
    let buttons = BUTTONS.load(Relaxed);
    let height = row_height() + 2.0 * COMPACT_TOP;
    let shape = NotchShape {
        width: compact_width(buttons),
        height,
        radius: height / 2.0,
        ..NOTCH
    };
    let body = notch_body(width, dpi, shape);
    let row = NoticeFooter::new(body, 0.0, width, dpi, COMPACT_TOP, true, buttons);
    let hint = HINT.load(Relaxed)
        && y < body.height
        && row.button.is_none_or(|button| x < body.left + button.x);
    if !hint && !(0..scaled(COMPACT_TOP, dpi)).contains(&y) {
        return false;
    }
    let edge = notch_left(body, notch_radius(body, shape, dpi), y as f32 + 0.5);
    let x = x as f32 + 0.5;
    y >= 0 && x >= edge && x < (2 * body.left + body.width) as f32 - edge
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
            let body = notch_body(scaled(480.0, dpi), dpi, shape);
            let radius = notch_radius(body, shape, dpi);
            let row = NoticeFooter::new(body, radius, scaled(480.0, dpi), dpi, 28.0, true, 2);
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
                scaled(480.0, dpi),
                dpi,
                28.0,
                true,
                2,
            );
            assert!(!cropped.hit((x, y), Part::Primary));
        }
    }

    #[test]
    fn the_closed_notch_s_row_is_where_the_design_has_it() {
        let shape = NotchShape {
            width: compact_width(2),
            height: 60.0,
            radius: 30.0,
            ..NOTCH
        };
        let body = notch_body(480, 96, shape);
        let row = NoticeFooter::new(body, 30.0, 480, 96, COMPACT_TOP, true, 2);
        let (primary, quiet, disc) = (row.button.unwrap(), row.quiet.unwrap(), row.disc());
        assert_eq!((row.plate.x, row.plate.y, row.plate.width), (12, 8, 352));
        assert_eq!(row.plate.height, 44);
        assert_eq!((disc.x, disc.y, disc.width), (26, 21, 18));
        assert_eq!(row.text.x, 56);
        assert_eq!(body.width - (primary.x + primary.width), 20);
        assert_eq!((primary.height, primary.y), (28, 16));
        assert_eq!(primary.x - (quiet.x + quiet.width), 6, "button gap");
        assert_eq!(quiet.x - (row.text.x + row.text.width), 6, "text to button");
    }

    #[test]
    fn a_reminder_beside_the_wider_snooze_button_keeps_its_room() {
        let row = |buttons| {
            let shape = NotchShape {
                width: compact_width(buttons),
                height: 60.0,
                radius: 30.0,
                ..NOTCH
            };
            let body = notch_body(480, 96, shape);
            NoticeFooter::new(body, 30.0, 480, 96, COMPACT_TOP, true, buttons)
        };
        let (snooze, pair) = (row(SNOOZE_NOTICE_BUTTONS), row(2));
        assert!(snooze.text.width >= pair.text.width);
        assert!(snooze.text.x + snooze.text.width < snooze.quiet.unwrap().x);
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
            let width = scaled(480.0, dpi);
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
            480,
            96,
            NotchShape {
                width: 360.0,
                height: 74.0,
                radius: 37.0,
                ..NOTCH
            },
        );
        assert!(
            NoticeFooter::new(body, 37.0, 480, 96, 28.0, true, 2)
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
        let body = notch_body(480, 96, shape);
        let row = NoticeFooter::new(body, 37.0, 480, 96, 28.0, true, 0);
        assert!(row.button.is_none() && row.quiet.is_none());
        assert!(!row.hit((body.left + body.width / 2, 48), Part::Primary));
    }
}
