use crate::{
    audio::BARS,
    dock::{self, Buttons},
    motion,
};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering::Relaxed};

pub mod dhikr;
mod list;
#[cfg(test)]
mod page_tests;
pub use list::*;
mod notice_footer;
pub mod prayer_log;
mod rail;
pub use rail::*;
mod room;
pub use room::{
    lyric_room, lyric_top, output_shown, set_lyric, set_output, set_sysbar, set_sysbar_width,
};
mod strip;
pub use notice_footer::{NoticeFooter, Part, notice_glance_at, set_notice_footer, set_notice_tall};
pub use strip::set_slim;

/// Notch outline in DIPs: body size, bottom corner radius and the concave "ear" fillets that
/// blend the top corners into the screen edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotchShape {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub ears: f32,
}
pub const NOTCH: NotchShape = NotchShape {
    width: 150.0,
    height: 30.0,
    // Capsule: radius = height / 2 (brand grammar).
    radius: 15.0,
    ears: 10.0,
};
pub const NOTCH_EXPANDED: NotchShape = NotchShape {
    width: 400.0,
    height: 164.0,
    radius: 40.0,
    ears: 14.0,
};
/// While media is playing with a title or artist the pill widens for the cover slot and title, and the panel grows
/// for the cover, title, progress, controls and volume rows (direction B, provisional;
/// docs/design/roqa-visual-spec.md).
pub const MEDIA_NOTCH: NotchShape = NotchShape {
    width: 262.0,
    ..NOTCH
};
const MEDIA_EXPANDED: NotchShape = NOTCH_EXPANDED;

/// The one grid every tab page sits on, in DIPs from the body's left and top edges (`design/notch/`). Pages differ in
/// content, never in padding: a 24 margin, the tab row, a read row from `BODY_Y`, a press row at `ROW_Y`, a third row
/// at `THIRD_Y` only when a page needs one, 8 between elements and 16 radius tiles inside the panel's 40 radius.
pub const PAD: f32 = 24.0;
const CONTENT: f32 = NOTCH_EXPANDED.width - 2.0 * PAD;
pub const BODY_Y: f32 = 52.0;
const READ_H: f32 = 40.0;
pub const ROW_Y: f32 = 104.0;
pub const ROW_H: f32 = 36.0;
pub const THIRD_Y: f32 = 148.0;
const GUTTER: f32 = 8.0;
pub const TILE_RADIUS: f32 = 16.0;
/// The panel's height for a page with a third row.
pub const THREE_ROWS: u16 = 208;
/// The notch HWND never moves or resizes: the panel and its ears plus room for the soft shadow, and a tall page with
/// its notice at the open overshoot.
pub const NOTCH_WINDOW: (i32, i32) = (480, 480);
/// Pointer slop around the drawn body that still counts as hovering it.
const NOTCH_HOVER_SLOP: f32 = 4.0;

/// A page that needs a taller panel than the plain one (a third row, a list): its height in DIPs, 0 for none. Set by
/// the host before each paint, like the pill size, so drawing and hit tests agree.
static PAGE_HEIGHT: AtomicU16 = AtomicU16::new(0);
pub fn set_page_height(dips: u16) {
    PAGE_HEIGHT.store(dips, Relaxed);
}
/// While a notice shows the panel grows by `NOTICE_ROOM` DIPs for a row of `NOTICE_ROW`, 12 below the content; `shown`
/// (0 to 1) follows the notice's entry tween, in permille. Set by the host before each paint, like the page height.
const NOTICE_ROW: f32 = 20.0;
const NOTICE_ROOM: f32 = NOTICE_ROW + 8.0;
static NOTICE_SHOWN: AtomicU16 = AtomicU16::new(0);
pub fn set_notice_shown(shown: f32) {
    NOTICE_SHOWN.store((shown.clamp(0.0, 1.0) * 1000.0).round() as u16, Relaxed);
}
/// A permission question's row holds two lines of the command, so its panel grows `ASK_ROOM` more. Set by the
/// host while a notice shows; the last value stays through the notice's fade-out.
const ASK_ROOM: f32 = 16.0;
static NOTICE_ASK: AtomicBool = AtomicBool::new(false);
pub fn set_notice_ask(ask: bool) {
    NOTICE_ASK.store(ask, Relaxed);
}
/// Whether the notice row is the two-line permission question.
pub fn notice_ask() -> bool {
    NOTICE_ASK.load(Relaxed)
}
/// The screenshot pill's row is `SHOT_ROOM` high in place of `NOTICE_ROOM` (design: moon-and-screenshot-pill).
/// Set by the host while the pill shows; the last value stays through its fade-out, like `NOTICE_ASK`.
const SHOT_ROOM: f32 = 52.0;
static NOTICE_SHOT: AtomicBool = AtomicBool::new(false);
pub fn set_notice_shot(shot: bool) {
    NOTICE_SHOT.store(shot, Relaxed);
}
fn notice_shot() -> bool {
    NOTICE_SHOT.load(Relaxed)
}
/// The chip's width in DIPs: it follows its text, measured when drawn, so hit tests match the last frame.
static SHOT_W: AtomicU16 = AtomicU16::new(190);
pub fn set_shot_width(dips: u16) {
    SHOT_W.store(dips, Relaxed);
}
/// The extra room for a question or the screenshot pill `shown` (0 to 1) of the way in.
fn ask_room(shown: f32) -> f32 {
    let room = if notice_ask() {
        ASK_ROOM
    } else if notice_shot() {
        SHOT_ROOM - NOTICE_ROOM
    } else {
        0.0
    };
    room * shown.clamp(0.0, 1.0)
}
/// `shape` with at least the page's height, grown while a notice shows for its own row under the page.
fn tall(shape: NotchShape) -> NotchShape {
    let base = shape.height.max(f32::from(PAGE_HEIGHT.load(Relaxed)));
    let shown = f32::from(NOTICE_SHOWN.load(Relaxed)) / 1000.0;
    NotchShape {
        height: notice_footer::grown_height(base, shown)
            .unwrap_or(base + NOTICE_ROOM * shown + ask_room(shown)),
        ..shape
    }
}
/// The shown page's own height, before a notice grows it.
fn page_base(media: bool) -> f32 {
    let page = f32::from(PAGE_HEIGHT.load(Relaxed));
    let lyrics = if media { lyric_room() } else { 0.0 };
    NOTCH_EXPANDED.height.max(page) + lyrics
}
/// Where a notice's own row starts under a page `base` high: 8 below its content.
fn notice_top(base: f32) -> f32 {
    base - PAD + GUTTER
}

/// The closed pill's size in percent (the Settings "Notch size"; 0 or 100 is the designed size).
static PILL_PERCENT: AtomicU16 = AtomicU16::new(100);
pub fn set_pill_percent(percent: u16) {
    PILL_PERCENT.store(percent, Relaxed);
}
/// The closed pill `from` at `percent`, never wider or taller than the open panel `to`.
fn pill(from: NotchShape, to: NotchShape, percent: u16) -> NotchShape {
    let k = f32::from(percent.max(100)) / 100.0;
    NotchShape {
        width: (from.width * k).min(to.width),
        height: (from.height * k).min(to.height),
        radius: from.radius * k,
        ears: from.ears * k,
    }
}

/// Shape at an animation progress, for the media or the plain clock notch: size follows the
/// spring's overshoot; corners and ears never overshoot.
pub fn notch_shape(progress: f32, media: bool) -> NotchShape {
    notch_shape_with_notice(progress, media, true)
}

pub fn notch_shape_with_notice(progress: f32, media: bool, compact: bool) -> NotchShape {
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let settled = progress.clamp(0.0, 1.0);
    let (from, to) = if media {
        room::media_shapes()
    } else {
        room::plain_shapes()
    };
    let from = pill(from, to, PILL_PERCENT.load(Relaxed));
    let shown = f32::from(NOTICE_SHOWN.load(Relaxed)) / 1000.0;
    let from = if compact {
        notice_footer::grow_glance(from, shown)
    } else {
        from
    };
    let shape = NotchShape {
        width: lerp(from.width, to.width, progress),
        height: lerp(from.height, to.height, progress),
        radius: lerp(from.radius, to.radius, settled),
        ears: lerp(from.ears, to.ears, settled),
    };
    strip::slim(shape, settled)
}

/// The notch body in window pixels. Whole pixels keep edges crisp, and drawing, hover and the
/// window region all use this one rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotchBody {
    pub left: i32,
    pub width: i32,
    pub height: i32,
    pub ears: i32,
}
pub fn notch_body(window_width: i32, dpi: u32, shape: NotchShape) -> NotchBody {
    let width = scaled(shape.width, dpi);
    NotchBody {
        left: (window_width - width).div_euclid(2),
        width,
        height: scaled(shape.height, dpi),
        ears: scaled(shape.ears, dpi),
    }
}

/// Horizontal silhouette edge at a physical Y coordinate. This uses the same circular ears and
/// bottom corners, pixel-rounded body and radius clamp as the Direct2D outline.
fn notch_left(body: NotchBody, radius: f32, y: f32) -> f32 {
    let left = body.left as f32;
    let ears = body.ears as f32;
    if y < ears {
        left - ears + (ears * ears - (y - ears).powi(2)).max(0.0).sqrt()
    } else if y > body.height as f32 - radius {
        left + radius
            - (radius * radius - (y - body.height as f32 + radius).powi(2))
                .max(0.0)
                .sqrt()
    } else {
        left
    }
}

pub fn notch_radius(body: NotchBody, shape: NotchShape, dpi: u32) -> f32 {
    (shape.radius * dpi as f32 / 96.0)
        .min((body.height - body.ears) as f32)
        .min(body.width as f32 / 2.0)
        .max(0.0)
}

/// The lower part of the drawn silhouette in window pixels, where the mascot joins it: left, right, bottom, corner radius.
pub fn notch_corners(window_width: i32, dpi: u32, progress: f32, media: bool) -> [f32; 4] {
    let shape = notch_shape(progress, media);
    let body = notch_body(window_width, dpi, shape);
    let radius = notch_radius(body, shape, dpi);
    [
        body.left as f32,
        (body.left + body.width) as f32,
        body.height as f32,
        radius,
    ]
}

/// One-pixel rows contain the anti-aliased outline, with at most a one-pixel edge fringe. They
/// exclude the shadow and empty corners; the height is bounded by the actual HWND.
pub fn notch_rows(window: Bounds, dpi: u32, progress: f32, media: bool) -> Vec<Bounds> {
    let shape = notch_shape(progress, media);
    let body = notch_body(window.width, dpi, shape);
    let radius = notch_radius(body, shape, dpi);
    (0..body.height.min(window.height))
        .map(|y| {
            let edge = notch_left(body, radius, y as f32);
            let left = (edge.floor() as i32).max(0);
            let right = ((2 * body.left + body.width) as f32 - edge).ceil() as i32;
            Bounds {
                x: left,
                y,
                width: right.min(window.width) - left,
                height: 1,
            }
        })
        .collect()
}

/// Hover follows the silhouette with four DIP of slop; transparent side bands do not hold it open.
pub fn notch_hit(window_width: i32, dpi: u32, progress: f32, media: bool, x: i32, y: i32) -> bool {
    let shape = notch_shape(progress, media);
    let body = notch_body(window_width, dpi, shape);
    let slop = scaled(NOTCH_HOVER_SLOP, dpi);
    if !(0..body.height + slop).contains(&y) {
        return false;
    }
    let radius = notch_radius(body, shape, dpi);
    let left = notch_left(body, radius, (y - slop).max(0) as f32) - slop as f32;
    let right = (2 * body.left + body.width) as f32 - left;
    x as f32 >= left && (x as f32) < right
}

/// Previous, play/pause and next in the media panel's press row, then the volume row's mute toggle (`audio::MUTE`), in
/// DIPs from the body's left and top edges: x, y, width, height. Play/pause is the wider accent one.
pub const MEDIA_COLUMN: f32 = 128.0;
const MEDIA_CONTROLS: [(f32, f32, f32, f32); 4] = [
    (MEDIA_COLUMN, ROW_Y, 36.0, ROW_H),
    (172.0, ROW_Y, 52.0, ROW_H),
    (232.0, ROW_Y, 36.0, ROW_H),
    (276.0, ROW_Y, 30.0, ROW_H),
];
/// The volume level bar's hit box, right of the mute toggle and ending at the right margin.
const VOLUME_BAR: (f32, f32, f32, f32) = (306.0, ROW_Y, 70.0, ROW_H);

pub fn scaled_bounds((x, y, width, height): (f32, f32, f32, f32), dpi: u32) -> Bounds {
    Bounds {
        x: scaled(x, dpi),
        y: scaled(y, dpi),
        width: scaled(width, dpi),
        height: scaled(height, dpi),
    }
}

/// The media controls in pixels from the body's left and top edges. They keep their panel position
/// while the body morphs: the body clip reveals them, and they fade in with `motion::reveal`.
pub fn media_controls(dpi: u32) -> [Bounds; 4] {
    MEDIA_CONTROLS.map(|control| scaled_bounds(control, dpi))
}

/// The volume bar's hit box in pixels from the body's left and top edges, placed like the controls; it gives its
/// end to the output button while that shows.
pub fn volume_bar(dpi: u32) -> Bounds {
    volume_bar_at(dpi, output_shown())
}
fn volume_bar_at(dpi: u32, output: bool) -> Bounds {
    let (x, y, width, height) = VOLUME_BAR;
    let width = if output {
        OUTPUT_BUTTON.0 - 8.0 - x
    } else {
        width
    };
    scaled_bounds((x, y, width, height), dpi)
}

/// The output button at the press row's right margin, opening the output list.
const OUTPUT_BUTTON: (f32, f32, f32, f32) = (354.0, ROW_Y, 22.0, ROW_H);
pub fn output_button(dpi: u32) -> Bounds {
    scaled_bounds(OUTPUT_BUTTON, dpi)
}
/// Whether a window point is on the output button at `progress`; never while it is not shown.
pub fn output_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> bool {
    output_shown()
        && panel_offset(window_width, dpi, progress, output_button(dpi), (x, y)).is_some()
}

/// The player chips' row while two or more players are open: the third row, shared equally.
pub fn player_chip(dpi: u32, count: usize, index: usize) -> Bounds {
    let each = (CONTENT - GUTTER * (count.max(1) - 1) as f32) / count.max(1) as f32;
    let x = PAD + index as f32 * (each + GUTTER);
    scaled_bounds((x, THIRD_Y, each, ROW_H), dpi)
}

/// The player chip under a window point, of `count`; none while the panel rows are not drawn.
pub fn player_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    count: usize,
    x: i32,
    y: i32,
) -> Option<usize> {
    (0..count).find(|&index| {
        panel_offset(
            window_width,
            dpi,
            progress,
            player_chip(dpi, count, index),
            (x, y),
        )
        .is_some()
    })
}

/// Mode chip `index` (0 shuffle, 1 repeat): a 24 square at the title line's right end.
pub fn mode_chip(dpi: u32, index: usize) -> Bounds {
    scaled_bounds((328.0 + 24.0 * index as f32, BODY_Y - 1.0, 24.0, 24.0), dpi)
}

/// The mode chip under a window point; none while the panel rows are not drawn.
pub fn mode_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> Option<usize> {
    (0..2).find(|&index| {
        panel_offset(window_width, dpi, progress, mode_chip(dpi, index), (x, y)).is_some()
    })
}

/// The Music page's cover under a window point at `progress`; the click on it opens the player.
pub const MEDIA_COVER: (f32, f32, f32, f32) = (PAD, BODY_Y, 88.0, 88.0);
pub fn media_cover_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> bool {
    let cover = scaled_bounds(MEDIA_COVER, dpi);
    panel_offset(window_width, dpi, progress, cover, (x, y)).is_some()
}

/// The volume a click at a window point sets: 0 at the bar's first pixel to 1 at its last; none
/// outside the bar or while the row is not drawn.
pub fn volume_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> Option<f32> {
    let bar = volume_bar(dpi);
    panel_offset(window_width, dpi, progress, bar, (x, y))
        .map(|offset| offset as f32 / (bar.width - 1).max(1) as f32)
}

/// The volume a drag at window column `x` means: like `volume_at` but clamped to the bar's ends and ignoring the
/// row, so a captured drag keeps tracking the pointer outside the bar. None while the row is not drawn.
pub fn volume_fraction(window_width: i32, dpi: u32, progress: f32, x: i32) -> Option<f32> {
    if motion::reveal(progress) <= 0.0 {
        return None;
    }
    let bar = volume_bar(dpi);
    let body = notch_body(window_width, dpi, notch_shape(progress, true));
    let offset = (x - body.left - bar.x) as f32;
    Some((offset / (bar.width - 1).max(1) as f32).clamp(0.0, 1.0))
}

/// Five chips across the content width.
pub fn prayer_chip(index: usize, dpi: u32) -> Bounds {
    scaled_bounds((PAD + 72.0 * index as f32, ROW_Y, 64.0, ROW_H), dpi)
}

/// The Prayer page's fasting tick chip in Ramadan mode: the third row, left of the other end of the fast.
pub const FAST_TICK: (f32, f32, f32, f32) = (PAD, THIRD_Y, 232.0, ROW_H);
pub fn fast_tick(dpi: u32) -> Bounds {
    scaled_bounds(FAST_TICK, dpi)
}
/// Whether a window point is on the fasting tick chip (2 DIPs of slack); false closed.
pub fn fast_tick_at(window: i32, dpi: u32, progress: f32, media: bool, at: (i32, i32)) -> bool {
    let (x, y, w, h) = FAST_TICK;
    let target = scaled_bounds((x - 2.0, y - 2.0, w + 4.0, h + 4.0), dpi);
    on_slot(target, window, dpi, progress, media, at.0, at.1)
}

/// The glass themes' content backing runs this far inside the open body's edge (DIPs), so the unoccupied outer
/// border is all that stays translucent.
pub const BACKING_INSET: f32 = 2.0;
/// The Weather page's Hours | Days switch, at the read row's right end; `index` 0 is Hours, 1 is Days.
pub fn days_switch(dpi: u32, index: usize) -> Bounds {
    scaled_bounds((272.0 + 52.0 * index as f32, 58.0, 52.0, 32.0), dpi)
}
/// Which half of the switch a window point is on; none closed.
pub fn days_switch_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    at: (i32, i32),
) -> Option<usize> {
    (0..2).find(|&index| {
        let half = days_switch(dpi, index);
        on_slot(half, window, dpi, progress, media, at.0, at.1)
    })
}

/// The left edges of the Today page's three columns: water, the date and the system.
pub const TODAY_COLUMNS: [f32; 3] = [PAD, 152.0, 288.0];
/// Water drop `index` of a `goal` glasses day: its press target and the drop's width, which sits at the target's left.
/// Two rows, four to a row up to eight glasses and closer together past that.
pub fn water_drop(goal: u16, index: usize) -> ((f32, f32, f32, f32), f32) {
    let row = usize::from(goal).div_ceil(2).max(4);
    let pitch = (104.0 / row as f32).min(20.0);
    let x = PAD + pitch * (index % row) as f32;
    let y = 86.0 + 20.0 * (index / row) as f32;
    ((x, y, pitch, 20.0), (pitch * 0.6).min(12.0))
}
/// The water drop at a window point; none closed.
pub fn water_drop_at(
    window: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    goal: u16,
    at: (i32, i32),
) -> Option<u8> {
    (0..goal.min(u16::from(u8::MAX)) as u8).find(|&index| {
        let target = scaled_bounds(water_drop(goal, index.into()).0, dpi);
        on_slot(target, window, dpi, progress, media, at.0, at.1)
    })
}

/// A message page's one button, on the press row under the message.
pub fn recovery_button(dpi: u32) -> Bounds {
    scaled_bounds((PAD, ROW_Y, 112.0, ROW_H), dpi)
}
/// Four Timer presets above Focus, Remind and Stopwatch.
/// `beside` (the row's control count, 0 for none): the Timer page's controls while a countdown shows, sharing the
/// press row equally.
pub fn page_button(index: usize, beside: usize, dpi: u32) -> Bounds {
    scaled_bounds(
        if beside > 0 {
            let each = (CONTENT - GUTTER * (beside - 1) as f32) / beside as f32;
            (PAD + (each + GUTTER) * index as f32, ROW_Y, each, ROW_H)
        } else if index >= 4 {
            (PAD, ROW_Y, 112.0, ROW_H)
        } else {
            (PAD + 90.0 * index as f32, BODY_Y, 82.0, READ_H)
        },
        dpi,
    )
}
/// The page button under a window point among the first `count`; none while the panel is closed.
pub fn page_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (count, beside): (usize, bool),
    (x, y): (i32, i32),
) -> Option<usize> {
    (0..count).find(|&i| {
        let target = if count == 1 && !beside {
            recovery_button(dpi)
        } else {
            page_button(i, if beside { count } else { 0 }, dpi)
        };
        on_slot(target, window_width, dpi, progress, media, x, y)
    })
}
pub fn watch_button(dpi: u32) -> Bounds {
    scaled_bounds((264.0, ROW_Y, 112.0, ROW_H), dpi)
}
pub fn watch_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> bool {
    on_slot(watch_button(dpi), window_width, dpi, progress, media, x, y)
}
pub fn on_slot(
    button: Bounds,
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    x: i32,
    y: i32,
) -> bool {
    if motion::reveal(progress) < 1.0 {
        return false;
    }
    let body = notch_body(window_width, dpi, notch_shape(progress, media));
    let x = x - body.left;
    (button.x..button.x + button.width).contains(&x)
        && (button.y..button.y + button.height).contains(&y)
}

/// The pill's level bars: a dot at silence and the full height, in whole pixels.
pub fn meter(dpi: u32) -> (i32, i32) {
    (scaled(4.0, dpi), scaled(20.0, dpi))
}
/// Each bar's height in whole pixels for its peak (0 to 1). The bars repaint only when one of these changes.
pub fn meter_heights(peaks: [f32; BARS], dpi: u32) -> [i32; BARS] {
    let (dot, full) = meter(dpi);
    peaks.map(|peak| dot + (peak * (full - dot) as f32).round() as i32)
}

/// The plain pill's minutes slot (slice S5, PROVISIONAL), in DIPs from the body's left and top edges: x, y,
/// width, height, right of the centred 15 DIP clock; the media pill is full (cover, eyes, clock) and shows none.
const TIMER_PILL: (f32, f32, f32, f32) = (108.0, 8.0, 30.0, 14.0);

/// The plain pill's minutes slot in pixels from the body's left and top edges.
pub fn timer_pill(dpi: u32) -> Bounds {
    scaled_bounds(TIMER_PILL, dpi)
}

/// The notice's text row in pixels from the body's left and top edges, two lines high for a permission question.
pub fn power_notice(media: bool, dpi: u32) -> Bounds {
    notice_slot(page_base(media), ask_room(1.0), dpi)
}
fn notice_slot(base: f32, room: f32, dpi: u32) -> Bounds {
    scaled_bounds((PAD, notice_top(base), CONTENT, NOTICE_ROW + room), dpi)
}

/// The screenshot chip, 44 high and centred in a panel `body_width` pixels wide, on the notice's row, in pixels from the body's left and top edges.
pub fn shot_chip(media: bool, dpi: u32, body_width: i32) -> Bounds {
    let slot = power_notice(media, dpi);
    let width = scaled(f32::from(SHOT_W.load(Relaxed)), dpi);
    Bounds {
        x: (body_width - width) / 2,
        y: slot.y,
        width,
        height: scaled(44.0, dpi),
    }
}
/// Whether a window point is on the screenshot chip at `progress`; none while the panel is closed.
pub fn shot_chip_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> bool {
    let body = notch_body(window_width, dpi, notch_shape(progress, media));
    panel_offset_in(
        window_width,
        dpi,
        progress,
        media,
        shot_chip(media, dpi, body.width),
        (x, y),
    )
    .is_some()
}
/// A button on the permission question's row, counted from the right (0 is the last): 64 DIPs wide, 28 high and
/// 6 apart, in pixels from the body's left and top edges, centred in its two-line row. Deny and Allow use it.
pub fn notice_button(media: bool, dpi: u32, from_right: usize) -> Bounds {
    let slot = power_notice(media, dpi);
    let (width, height) = (scaled(64.0, dpi), scaled(28.0, dpi));
    Bounds {
        x: slot.x + slot.width - width - from_right as i32 * scaled(70.0, dpi),
        y: slot.y + (slot.height - height) / 2,
        width,
        height,
    }
}
/// `target` where the notice paints it: it rises 5 DIP into place as it fades in (`entry` 0 to 1, `Fx::notice`).
fn notice_target(target: Bounds, dpi: u32, entry: f32) -> Bounds {
    Bounds {
        y: target.y + (scaled(5.0, dpi) as f32 * (1.0 - entry.clamp(0.0, 1.0))).round() as i32,
        ..target
    }
}
/// Whether a window point is on that notice button at `progress`; none while the row is not drawn. The
/// body is the plain or media one the notice paints in, and the button is where its entry has put it.
pub fn notice_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    entry: f32,
    media: bool,
    from_right: usize,
    (x, y): (i32, i32),
) -> bool {
    let button = notice_target(notice_button(media, dpi, from_right), dpi, entry);
    panel_offset_in(window_width, dpi, progress, media, button, (x, y)).is_some()
}

/// Whether a window point is on the notice row at `progress`; none while the row is not drawn.
pub fn notice_row_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    entry: f32,
    media: bool,
    (x, y): (i32, i32),
) -> bool {
    let row = notice_target(power_notice(media, dpi), dpi, entry);
    panel_offset_in(window_width, dpi, progress, media, row, (x, y)).is_some()
}

/// The Now page's press row: a click opens the tab its glance came from.
pub const GLANCE: (f32, f32, f32, f32) = (PAD, ROW_Y, CONTENT, ROW_H);
pub fn glance_at(window_width: i32, dpi: u32, progress: f32, (x, y): (i32, i32)) -> bool {
    let row = scaled_bounds(GLANCE, dpi);
    on_slot(row, window_width, dpi, progress, false, x, y)
}

pub fn remind_button(dpi: u32) -> Bounds {
    scaled_bounds((144.0, ROW_Y, 112.0, ROW_H), dpi)
}
pub fn remind_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> bool {
    on_slot(remind_button(dpi), window_width, dpi, progress, media, x, y)
}

/// The idle Timer page lists the reminders waiting, at most `REMIND_ROWS`, in rows from the third one down, each with
/// its label, its time and a quiet cancel at the right end.
pub const REMIND_ROWS: usize = crate::remind::MAX;
const REMIND_CANCEL: f32 = 36.0;
/// The panel height for `count` reminders; 0 with none, which leaves the plain panel.
pub fn reminders_height(count: usize) -> u16 {
    match count.min(REMIND_ROWS) {
        0 => 0,
        rows => (THIRD_Y + ROW_H * rows as f32 + PAD) as u16,
    }
}
/// Row `index` in pixels from the body's left and top edges.
pub fn remind_row(index: usize, dpi: u32) -> Bounds {
    let top = THIRD_Y + ROW_H * index as f32;
    scaled_bounds((PAD, top, CONTENT, ROW_H), dpi)
}
/// Row `index`'s cancel, at the row's right end.
pub fn remind_cancel(index: usize, dpi: u32) -> Bounds {
    let row = remind_row(index, dpi);
    let width = scaled(REMIND_CANCEL, dpi);
    Bounds {
        x: row.x + row.width - width,
        width,
        ..row
    }
}
/// The cancel of one of the first `count` rows under a window point; none while the panel is closed.
pub fn remind_cancel_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    count: usize,
    (x, y): (i32, i32),
) -> Option<usize> {
    (0..count.min(REMIND_ROWS)).find(|&index| {
        on_slot(
            remind_cancel(index, dpi),
            window_width,
            dpi,
            progress,
            media,
            x,
            y,
        )
    })
}

/// The progress bar's target in the media panel, in DIPs from the body's left and top edges: the drawn bar is
/// centred in it, between the elapsed and total times.
const MEDIA_PROGRESS: (f32, f32, f32, f32) = (162.0, 84.0, 176.0, 20.0);
/// The elapsed and total time slots either side of the bar, same row.
pub const MEDIA_TIMES: [(f32, f32, f32, f32); 2] =
    [(MEDIA_COLUMN, 87.0, 32.0, 14.0), (340.0, 87.0, 36.0, 14.0)];

/// The progress bar's target in pixels from the body's left and top edges; like the controls, it
/// keeps its panel place while the body morphs.
pub fn media_progress(dpi: u32) -> Bounds {
    scaled_bounds(MEDIA_PROGRESS, dpi)
}

/// A window point's x offset inside `target` (pixels from the body's left and top) at `progress`;
/// none while the panel rows are not drawn, or outside the part of `target` the body shows.
fn panel_offset(
    window_width: i32,
    dpi: u32,
    progress: f32,
    target: Bounds,
    point: (i32, i32),
) -> Option<i32> {
    panel_offset_in(window_width, dpi, progress, true, target, point)
}
/// `panel_offset` in the plain panel (`media` false) or the media one.
fn panel_offset_in(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    target: Bounds,
    (x, y): (i32, i32),
) -> Option<i32> {
    if motion::reveal(progress) <= 0.0 {
        return None;
    }
    let body = notch_body(window_width, dpi, notch_shape(progress, media));
    let x = x - body.left - target.x;
    let rows = target.y..(target.y + target.height).min(body.height);
    ((0..target.width).contains(&x) && rows.contains(&y)).then_some(x)
}

/// The media control under a window point at `progress`; none while the row is not drawn.
pub fn media_control_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    x: i32,
    y: i32,
) -> Option<usize> {
    media_controls(dpi)
        .into_iter()
        .position(|control| panel_offset(window_width, dpi, progress, control, (x, y)).is_some())
}

/// Where a window point falls along the progress bar, from 0 at its left edge towards 1.
pub fn media_seek_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> Option<f64> {
    let bar = media_progress(dpi);
    panel_offset(window_width, dpi, progress, bar, (x, y))
        .map(|offset| f64::from(offset) / f64::from(bar.width))
}

fn scaled(dips: f32, dpi: u32) -> i32 {
    (dips * dpi as f32 / 96.0).round() as i32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    Notch,
    Dock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// How the dock sits: floating above the bottom edge (the original look), or attached to it like the notch
/// hangs from the top: flat bottom, rounded top corners, flush with the work area's bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockStyle {
    #[default]
    Floating,
    Attached,
}
impl DockStyle {
    pub const ALL: [Self; 2] = [Self::Floating, Self::Attached];
    pub fn key(self) -> &'static str {
        ["floating", "attached"][self as usize]
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.key() == key)
    }
    pub fn label(self) -> &'static str {
        ["Floating", "Attached to the bottom edge"][self as usize]
    }
}

/// The attached dock's top corner radius in pixels: the notch's rounding, never more than the body allows.
pub fn attached_radius(bounds: Bounds, dpi: u32) -> f32 {
    (dock::px(dock::RADIUS_DIPS, dpi) as f32)
        .min(bounds.height as f32)
        .min(bounds.width as f32 / 2.0)
}

/// Scale the entire notch together so the outer tabs remain reachable on narrow displays.
pub fn notch_dpi(work: Bounds, monitor_dpi: u32, text_factor: f64) -> u32 {
    let requested = (f64::from(monitor_dpi) * text_factor).round() as u32;
    let width_limit = work.width.max(1) as u64 * 96 / NOTCH_WINDOW.0 as u64;
    // Reserve the two 12 DIP margins used by placement when computing the height budget.
    let height_limit = work.height.max(1) as u64 * 96 / (NOTCH_WINDOW.1 + 24) as u64;
    requested.min(width_limit.min(height_limit) as u32).max(1)
}

/// The dock's effective DPI: everything in it scales by `percent` (`settings::DOCK_SIZES`), on every monitor alike.
pub fn dock_dpi(monitor_dpi: u32, percent: u16) -> u32 {
    (monitor_dpi * u32::from(percent) / 100).max(1)
}

/// The floating placement, as the tests across modules use it.
#[cfg(test)]
pub fn placement(work: Bounds, dpi: u32, kind: SurfaceKind, dock_slots: usize) -> Bounds {
    placement_styled(
        work,
        dpi,
        kind,
        dock_slots,
        DockStyle::Floating,
        Buttons::NONE,
    )
}

/// `dock_slots` and `buttons` size the dock (the app groups, taskbar buttons); the notch ignores them and `style`.
pub fn placement_styled(
    work: Bounds,
    dpi: u32,
    kind: SurfaceKind,
    dock_slots: usize,
    style: DockStyle,
    buttons: Buttons,
) -> Bounds {
    let scale = |dips: i32| dock::px(dips, dpi);
    let (width, height) = match kind {
        SurfaceKind::Notch => (scale(NOTCH_WINDOW.0), scale(NOTCH_WINDOW.1)),
        SurfaceKind::Dock => (
            dock::width_px(buttons, dock_slots, dpi),
            scale(dock::HEIGHT_DIPS),
        ),
    };
    let attached = kind == SurfaceKind::Dock && style == DockStyle::Attached;
    // Attached has no margin: it sits on the work area's bottom edge (above a bottom taskbar, at the screen
    // edge when the taskbar is elsewhere or hides).
    let margin = if attached {
        0
    } else {
        scale(12).min(work.height.max(1) / 4)
    };
    // The attached dock is a full-width bar (slots left, buttons right), the floating one a centred pill.
    let width = if attached { work.width } else { width }.clamp(1, work.width.max(1));
    let height = height.clamp(1, (work.height - margin * 2).max(1));
    Bounds {
        x: work.x + (work.width - width) / 2,
        y: match kind {
            // Flush with the top edge, like a hardware notch.
            SurfaceKind::Notch => work.y,
            SurfaceKind::Dock => work.y + work.height - margin - height,
        },
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pill_grows_with_the_notch_size_and_stays_inside_the_panel() {
        // Auto (0) and 100 are the designed size, exactly.
        assert_eq!(pill(NOTCH, NOTCH_EXPANDED, 0), NOTCH);
        assert_eq!(pill(NOTCH, NOTCH_EXPANDED, 100), NOTCH);
        let big = pill(NOTCH, NOTCH_EXPANDED, 150);
        assert_eq!(
            (big.width, big.height, big.radius, big.ears),
            (225.0, 45.0, 22.5, 15.0)
        );
        // The media pill would pass its panel's width, so it stops there.
        assert_eq!(
            pill(MEDIA_NOTCH, MEDIA_EXPANDED, 200).width,
            MEDIA_EXPANDED.width
        );
    }
    #[test]
    fn buttons_widen_the_floating_dock_around_its_centre_and_the_attached_bar_spans_the_work_area()
    {
        let work = Bounds {
            x: 100,
            y: 50,
            width: 1920,
            height: 1040,
        };
        for style in [DockStyle::Floating, DockStyle::Attached] {
            let plain = placement_styled(work, 144, SurfaceKind::Dock, 5, style, Buttons::NONE);
            for mask in 1..32u32 {
                let buttons = Buttons::of(std::array::from_fn(|i| mask >> i & 1 == 1));
                let at = placement_styled(work, 144, SurfaceKind::Dock, 5, style, buttons);
                assert_eq!((at.y, at.height), (plain.y, plain.height));
                if style == DockStyle::Attached {
                    // The attached bar spans the work area whatever the buttons.
                    assert_eq!((at.x, at.width), (work.x, work.width));
                    continue;
                }
                assert_eq!(at.width, dock::width_px(buttons, 5, 144));
                assert!(at.width > plain.width, "{style:?} {mask}");
                // Centred on the work area, to the pixel.
                assert_eq!(at.x, work.x + (work.width - at.width) / 2);
            }
            // The notch ignores buttons.
            assert_eq!(
                placement_styled(
                    work,
                    144,
                    SurfaceKind::Notch,
                    0,
                    style,
                    Buttons::of([true; 8])
                ),
                placement(work, 144, SurfaceKind::Notch, 0)
            );
            // A dock wider than the work area is clamped to it.
            let wide = placement_styled(
                work,
                96,
                SurfaceKind::Dock,
                100,
                style,
                Buttons::of([true; 8]),
            );
            assert_eq!(wide.width, work.width);
        }
    }

    #[test]
    fn the_attached_dock_sits_flush_on_the_bottom_edge_and_floating_does_not_move() {
        let work = Bounds {
            x: -1920,
            y: -200,
            width: 1920,
            height: 1040,
        };
        let floating = placement(work, 144, SurfaceKind::Dock, 5);
        let styled =
            |style| placement_styled(work, 144, SurfaceKind::Dock, 5, style, Buttons::NONE);
        assert_eq!(styled(DockStyle::Floating), floating);
        let attached = styled(DockStyle::Attached);
        assert_eq!(
            (attached.x, attached.width, attached.height),
            (work.x, work.width, floating.height)
        );
        assert_eq!(attached.y + attached.height, work.y + work.height);
        assert!(floating.y + floating.height < work.y + work.height);
        // The notch ignores the style.
        assert_eq!(
            placement_styled(
                work,
                144,
                SurfaceKind::Notch,
                0,
                DockStyle::Attached,
                Buttons::NONE
            ),
            placement(work, 144, SurfaceKind::Notch, 0)
        );
    }

    #[test]
    fn the_attached_dock_stays_inside_tiny_work_areas_and_rounds_within_its_body() {
        for dpi in [0, 96, 144, 384] {
            let work = Bounds {
                x: 10,
                y: 20,
                width: 30,
                height: 10,
            };
            let at = placement_styled(
                work,
                dpi,
                SurfaceKind::Dock,
                40,
                DockStyle::Attached,
                Buttons::NONE,
            );
            assert!(at.x >= 10 && at.y >= 20);
            assert!(at.x + at.width <= 40 && at.y + at.height <= 30);
            let radius = attached_radius(at, dpi);
            assert!(radius <= at.height as f32 && radius <= at.width as f32 / 2.0);
        }
        let at = placement_styled(
            Bounds {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            96,
            SurfaceKind::Dock,
            5,
            DockStyle::Attached,
            Buttons::NONE,
        );
        assert_eq!(attached_radius(at, 96), 32.0);
    }

    #[test]
    fn every_dock_size_fits_and_hits_its_slots_on_every_display() {
        let work = Bounds {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        };
        assert_eq!(dock_dpi(144, 100), 144, "Standard is the design");
        for (dpi, size) in [96, 120, 144, 192]
            .into_iter()
            .flat_map(|dpi| crate::settings::DOCK_SIZES.map(|size| (dpi, size)))
        {
            let (dpi, buttons) = (dock_dpi(dpi, size), Buttons::default());
            for style in DockStyle::ALL {
                // Twenty apps do not fit at every size: those shown still hit, the rest scroll.
                for slots in [1, 20] {
                    let dock =
                        placement_styled(work, dpi, SurfaceKind::Dock, slots, style, buttons);
                    assert!(dock.x >= work.x && dock.x + dock.width <= work.x + work.width);
                    let shown = dock::visible_slots(buttons, dock.width, dpi, slots);
                    assert!(shown > 0, "{size}% {style:?}");
                    for slot in 0..shown {
                        let hit = dock::Hit::Slot(slot);
                        let x = dock::center_x(0, buttons, dock.width, hit, dpi);
                        let found = dock::hit_at(buttons, x, dock.width, dpi, slots);
                        assert_eq!(found, Some(hit), "{size}% {style:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn dock_style_keys_round_trip() {
        for style in DockStyle::ALL {
            assert_eq!(DockStyle::from_key(style.key()), Some(style));
        }
        assert_eq!(DockStyle::from_key("x"), None);
    }

    #[test]
    fn centers_with_negative_coordinates_and_reserved_taskbar_space() {
        let work = Bounds {
            x: -1920,
            y: -200,
            width: 1920,
            height: 1040,
        };
        assert_eq!(
            placement(work, 144, SurfaceKind::Dock, 5),
            Bounds {
                x: -1182,
                y: 726,
                width: 444,
                height: 96
            }
        );
    }
    #[test]
    fn scales_and_clamps_to_tiny_work_areas() {
        for dpi in [0, 96, 120, 144, 192, 384] {
            for kind in [SurfaceKind::Notch, SurfaceKind::Dock] {
                let bounds = placement(
                    Bounds {
                        x: 10,
                        y: 20,
                        width: 30,
                        height: 10,
                    },
                    dpi,
                    kind,
                    40,
                );
                assert!(bounds.x >= 10 && bounds.y >= 20);
                assert!(bounds.x + bounds.width <= 40);
                assert!(bounds.y + bounds.height <= 30);
            }
        }
    }
    #[test]
    fn primary_notch_uses_logical_dimensions_at_200_percent() {
        assert_eq!(
            placement(
                Bounds {
                    x: 0,
                    y: 0,
                    width: 3840,
                    height: 2000
                },
                192,
                SurfaceKind::Notch,
                0
            ),
            Bounds {
                x: 1440,
                y: 0,
                width: 960,
                height: 960
            }
        );
    }

    #[test]
    fn media_notch_fits_its_window_at_100_150_and_200_percent() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        };
        // (dpi, window, media pill, media panel) in physical pixels.
        for (dpi, window, pill, panel) in [
            (96, (480, 480), (262, 30), (400, 164)),
            (144, (720, 720), (393, 45), (600, 246)),
            (192, (960, 960), (524, 60), (800, 328)),
        ] {
            let bounds = placement(work, dpi, SurfaceKind::Notch, 0);
            assert_eq!((bounds.width, bounds.height), window);
            let size = |progress| {
                let body = notch_body(bounds.width, dpi, notch_shape(progress, true));
                (body.width, body.height)
            };
            assert_eq!(size(0.0), pill);
            assert_eq!(size(1.0), panel);
            // Undershoot, hover swell, open overshoot: body and ears stay inside the HWND.
            for progress in [-0.09, 0.0, 0.07, 1.0, 1.07] {
                for media in [false, true] {
                    let body = notch_body(bounds.width, dpi, notch_shape(progress, media));
                    assert!(body.left - body.ears >= 0, "{dpi} {progress} {media}");
                    assert!(body.left + body.width + body.ears <= bounds.width);
                    assert!(body.height <= bounds.height);
                }
            }
        }
    }

    #[test]
    fn plain_notch_keeps_its_accepted_shape_and_screen_position() {
        assert_eq!(notch_shape(0.0, false), NOTCH);
        assert_eq!(notch_shape(1.0, false), NOTCH_EXPANDED);
        let work = Bounds {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        };
        for dpi in [96, 144, 192] {
            let bounds = placement(work, dpi, SurfaceKind::Notch, 0);
            // Where the accepted 400 DIP window put the body on screen.
            let old_width = dock::px(400, dpi);
            let old_x = work.x + (work.width - old_width) / 2;
            for progress in [0.0, 1.0] {
                let shape = notch_shape(progress, false);
                let body = notch_body(bounds.width, dpi, shape);
                let old = notch_body(old_width, dpi, shape);
                assert_eq!(bounds.x + body.left, old_x + old.left);
                assert_eq!((body.width, body.height), (old.width, old.height));
            }
        }
    }

    #[test]
    fn media_controls_hit_only_their_drawn_rows_once_revealed() {
        // 400 x 164 panel centred in the 480 DIP window: body x 40..440, the press row y 104..140.
        let at = |progress, x, y| media_control_at(480, 96, progress, x, y);
        assert_eq!(at(1.0, 168, 104), Some(0));
        assert_eq!(at(1.0, 203, 139), Some(0));
        assert_eq!(at(1.0, 206, 120), None); // The gap between previous and play/pause.
        assert_eq!(at(1.0, 212, 120), Some(1));
        assert_eq!(at(1.0, 263, 120), Some(1));
        assert_eq!(at(1.0, 272, 120), Some(2));
        assert_eq!(at(1.0, 307, 120), Some(2));
        assert_eq!(at(1.0, 310, 120), None);
        assert_eq!(at(1.0, 280, 103), None);
        assert_eq!(at(1.0, 280, 140), None);
        // Collapsed, swelling or barely open: the row is not drawn, so nothing is hit.
        for progress in [0.0, 0.07, 0.35] {
            assert_eq!(at(progress, 188, 15), None);
        }
        // Opening: only the part of a chip the body already shows is a target.
        let body = notch_body(480, 96, notch_shape(0.6, true));
        assert!(body.height > 104 && body.height < 140);
        let left = body.left + 172;
        assert_eq!(at(0.6, left + 1, body.height - 1), Some(1));
        assert_eq!(at(0.6, left + 1, body.height), None);
        // Scaled with the notch DPI, which includes the text-size factor.
        for dpi in [144, 192, 240] {
            let window = scaled(480.0, dpi);
            let body = notch_body(window, dpi, notch_shape(1.0, true));
            let play = media_controls(dpi)[1];
            let (x, y) = (body.left + play.x, play.y);
            assert_eq!(media_control_at(window, dpi, 1.0, x, y), Some(1));
            let (right, bottom) = (x + play.width, y + play.height);
            assert_eq!(media_control_at(window, dpi, 1.0, right, y), None);
            assert_eq!(media_control_at(window, dpi, 1.0, x, bottom), None);
            assert!(
                bottom <= body.height
                    && body.left + media_controls(dpi)[2].x < body.left + body.width
            );
        }
    }

    #[test]
    fn the_progress_bar_maps_clicks_to_its_fraction_beside_the_controls() {
        // Body x 40..440 at 100 %: bar from 202 to 378, rows 84..104; controls from 104.
        let seek = |progress, x, y| media_seek_at(480, 96, progress, x, y);
        assert_eq!(seek(1.0, 202, 94), Some(0.0));
        assert_eq!(seek(1.0, 246, 84), Some(0.25));
        assert_eq!(seek(1.0, 377, 103), Some(175.0 / 176.0));
        for (x, y) in [(201, 94), (378, 94), (246, 83), (246, 104), (202, 120)] {
            assert_eq!(seek(1.0, x, y), None, "{x} {y}");
        }
        // No point is both a control and the bar, at any scale.
        for dpi in [96, 144, 192] {
            let window = scaled(480.0, dpi);
            let bar = media_progress(dpi);
            let controls = media_controls(dpi);
            assert!(controls.iter().all(|c| c.y >= bar.y + bar.height), "{dpi}");
            let body = notch_body(window, dpi, notch_shape(1.0, true));
            for y in 0..body.height {
                for x in (body.left..body.left + body.width).step_by(3) {
                    let both = media_seek_at(window, dpi, 1.0, x, y).is_some()
                        && media_control_at(window, dpi, 1.0, x, y).is_some();
                    assert!(!both, "{dpi} {x} {y}");
                }
            }
            assert!(body.left + bar.x + bar.width <= body.left + body.width);
        }
        // Collapsed or barely open: the row is not drawn. Opening: only the shown part is a target.
        for progress in [0.0, 0.07, 0.35] {
            assert_eq!(seek(progress, 221, 57), None);
        }
        let body = notch_body(480, 96, notch_shape(0.45, true));
        assert!(body.height > 84 && body.height < 104);
        let left = body.left + 162;
        assert_eq!(seek(0.45, left, body.height - 1), Some(0.0));
        assert_eq!(seek(0.45, left, body.height), None);
    }

    #[test]
    fn a_drag_clamps_to_the_bar_and_the_notch_has_no_gear() {
        // Body x 40..440: the bar spans 346..416. Left of it is silent, right of it full, whatever the row.
        let drag = |progress, x| volume_fraction(480, 96, progress, x);
        assert_eq!(drag(1.0, 0), Some(0.0));
        assert_eq!(drag(1.0, 346), Some(0.0));
        assert_eq!(drag(1.0, 415), Some(1.0));
        assert_eq!(drag(1.0, 475), Some(1.0));
        assert_eq!(drag(0.0, 200), None, "closed");
        let middle = drag(1.0, 381).unwrap();
        assert!((middle - 35.0 / 69.0).abs() < 1e-6);
        // The corner is free: the volume bar ends at the right margin, clear of the controls, in both DPIs.
        for dpi in [96, 144, 192] {
            let bar = volume_bar(dpi);
            assert_eq!(bar.x + bar.width, scaled(MEDIA_EXPANDED.width - PAD, dpi));
            assert!(media_controls(dpi).iter().all(|c| c.x + c.width <= bar.x));
        }
    }

    #[test]
    fn volume_bar_maps_its_first_and_last_pixel_to_silent_and_full() {
        // Body x 40..440: the bar spans 346..416 and 104..140 at 100 %, beside the mute toggle.
        let at = |progress, x, y| volume_at(480, 96, progress, x, y);
        assert_eq!(at(1.0, 346, 104), Some(0.0));
        assert_eq!(at(1.0, 415, 139), Some(1.0));
        assert_eq!(at(1.0, 346 + 35, 120), Some(35.0 / 69.0));
        for (x, y) in [(345, 120), (416, 120), (380, 103), (380, 140)] {
            assert_eq!(at(1.0, x, y), None, "{x}, {y}");
        }
        assert_eq!(media_control_at(480, 96, 1.0, 330, 120), Some(3));
        assert_eq!(media_control_at(480, 96, 1.0, 380, 120), None);
        // Collapsed or barely open, the row is not drawn.
        for progress in [0.0, 0.07, 0.35] {
            assert_eq!(at(progress, 200, 108), None);
        }
        for dpi in [144, 192, 240] {
            let window = scaled(480.0, dpi);
            let body = notch_body(window, dpi, notch_shape(1.0, true));
            let bar = volume_bar(dpi);
            let (left, right) = (body.left + bar.x, body.left + bar.x + bar.width - 1);
            assert_eq!(volume_at(window, dpi, 1.0, left, bar.y), Some(0.0));
            assert_eq!(volume_at(window, dpi, 1.0, right, bar.y), Some(1.0));
            assert!(right < body.left + body.width && bar.y + bar.height <= body.height);
        }
        // Controls, the progress bar and the volume bar never share a point, so hit order is moot.
        for dpi in [96, 144, 192] {
            let window = scaled(480.0, dpi);
            let body = notch_body(window, dpi, notch_shape(1.0, true));
            for y in 0..body.height {
                for x in body.left..body.left + body.width {
                    let hits = [
                        media_control_at(window, dpi, 1.0, x, y).is_some(),
                        media_seek_at(window, dpi, 1.0, x, y).is_some(),
                        volume_at(window, dpi, 1.0, x, y).is_some(),
                    ];
                    assert!(
                        hits.iter().filter(|&&hit| hit).count() <= 1,
                        "{dpi} {x} {y}"
                    );
                }
            }
        }
    }

    #[test]
    fn silhouette_excludes_side_shadow_and_corners_during_motion() {
        for (dpi, media) in [96, 120, 192, 384]
            .into_iter()
            .flat_map(|dpi| [(dpi, false), (dpi, true)])
        {
            let window = Bounds {
                x: 0,
                y: 0,
                width: scaled(480.0, dpi),
                height: scaled(NOTCH_WINDOW.1 as f32, dpi),
            };
            for progress in [-0.09, 0.0, 0.07, 0.3, 0.7, 1.0, 1.07] {
                let shape = notch_shape(progress, media);
                let body = notch_body(window.width, dpi, shape);
                let rows = notch_rows(window, dpi, progress, media);
                let contains = |x, y| {
                    rows.iter()
                        .any(|r| r.y == y && x >= r.x && x < r.x + r.width)
                };
                let middle = window.width / 2;
                assert!(contains(middle, body.height / 2));
                assert!(notch_hit(
                    window.width,
                    dpi,
                    progress,
                    media,
                    middle,
                    body.height / 2
                ));
                let side_x = body.left - scaled(8.0, dpi);
                let side_y = body.ears + scaled(8.0, dpi);
                assert!(!contains(side_x, side_y));
                assert!(!notch_hit(
                    window.width,
                    dpi,
                    progress,
                    media,
                    side_x,
                    side_y
                ));
                assert!(!contains(body.left, body.height - 1));
                assert!(!notch_hit(
                    window.width,
                    dpi,
                    progress,
                    media,
                    body.left - scaled(5.0, dpi),
                    body.height - 1
                ));
                assert!(!contains(middle, body.height + scaled(10.0, dpi)));
            }
        }
        // Independent review's concrete regression point, 10 px beside the plain panel, moved with
        // the window's 20 px wider sides.
        assert!(!notch_hit(480, 96, 1.0, false, 30, 40));
        assert!(
            !notch_rows(
                Bounds {
                    x: 0,
                    y: 0,
                    width: 480,
                    height: NOTCH_WINDOW.1
                },
                96,
                1.0,
                false
            )
            .iter()
            .any(|r| r.y == 40 && r.x <= 30)
        );
    }

    #[test]
    fn meter_bars_quantize_to_whole_pixels() {
        // A dot at silence, the slot's height at full scale, whole pixels between.
        assert_eq!(
            meter_heights([0.0, 1.0, 0.5, 0.51, 0.53], 96),
            [4, 20, 12, 12, 12]
        );
        assert_eq!(
            meter_heights([0.0, 1.0, 0.5, 0.51, 0.53], 192),
            [8, 40, 24, 24, 25]
        );
        // A steady or sub-pixel level quantizes the same, so it repaints nothing.
        assert_eq!(
            meter_heights([0.30; BARS], 96),
            meter_heights([0.33; BARS], 96)
        );
    }

    pub(super) fn hit(a: Bounds, b: Bounds) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn every_water_goal_keeps_its_drops_apart_and_inside_the_water_column() {
        let [water, date, _] = TODAY_COLUMNS;
        for goal in 1..=30 {
            let drops: Vec<_> = (0..usize::from(goal))
                .map(|index| water_drop(goal, index))
                .collect();
            for (index, &((x, y, w, h), d)) in drops.iter().enumerate() {
                assert!(x >= water && x + w <= date, "{goal}: {x} {w}");
                assert!(y >= BODY_Y && y + h < NOTCH_EXPANDED.height, "{goal}: {y}");
                assert!(d > 3.0 && d <= w, "{goal}: {d}");
                assert!(
                    drops[..index]
                        .iter()
                        .all(|&((a, b, c, e), _)| a + c <= x + 0.01 || b + e <= y || x + w <= a),
                    "{goal}: {index}"
                );
            }
        }
        // Eight glasses, as designed: two rows of four, twenty apart.
        assert_eq!(water_drop(8, 0), ((24.0, 86.0, 20.0, 20.0), 12.0));
        assert_eq!(water_drop(8, 7), ((84.0, 106.0, 20.0, 20.0), 12.0));
    }

    #[test]
    fn notice_hits_follow_the_plain_body_and_the_entry_rise_the_paint_uses() {
        for dpi in [96, 144] {
            let window = scaled(NOTCH_WINDOW.0 as f32, dpi);
            let button = notice_button(false, dpi, 0);
            // Near settled the plain pill is still narrower than the media one: its edges are the
            // button's visible edges.
            let progress = 0.96;
            let body = notch_body(window, dpi, notch_shape(progress, false));
            let y = button.y + 2;
            assert!(y < body.height, "the button's top rows are inside the body");
            let at = |x| notice_button_at(window, dpi, progress, 1.0, false, 0, (x, y));
            let left = body.left + button.x;
            assert!(at(left) && at(left + button.width - 1), "{dpi}");
            assert!(!at(left - 1) && !at(left + button.width), "{dpi}");
            // Fading in it sits 5 DIP lower: its top rows are not drawn yet, its bottom rows are.
            let rise = scaled(5.0, dpi);
            let full = notch_body(window, dpi, notch_shape(1.0, false));
            let top = |entry, y| {
                notice_button_at(
                    window,
                    dpi,
                    1.0,
                    entry,
                    false,
                    0,
                    (full.left + button.x + 4, y),
                )
            };
            assert!(top(1.0, button.y) && !top(0.0, button.y));
            assert!(top(0.0, button.y + rise) && !top(1.0, button.y - 1));
        }
    }

    #[test]
    fn scaled_notch_keeps_the_seven_tab_rail_on_narrow_work_areas() {
        let work = Bounds {
            x: 0,
            y: 0,
            width: 1024,
            height: 768,
        };
        assert_eq!(notch_dpi(work, 96, 1.5), 144);
        let dpi = notch_dpi(work, 192, 2.25);
        let window = placement(work, dpi, SurfaceKind::Notch, 0);
        let left = notch_body(window.width, dpi, notch_shape(1.0, true)).left;
        for index in 0..7 {
            let cell = scaled_bounds(rail_cell(index), dpi);
            assert!(left + cell.x >= 0 && left + cell.x + cell.width <= window.width);
            assert!(cell.y >= 0 && cell.y + cell.height <= window.height);
        }
    }
}
