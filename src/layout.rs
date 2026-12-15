use crate::{
    audio::BARS,
    dock::{self, Buttons},
    motion,
};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering::Relaxed};

#[cfg(test)]
mod days_tests;
pub mod dhikr;
mod notice_footer;
mod room;
pub use room::{
    LYRIC_BAND, lyric_room, output_room, set_lyric, set_output, set_sysbar, set_sysbar_width,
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
    width: 360.0,
    height: 128.0,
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

/// The one grid every tab page sits on, in DIPs from the body's left and top edges. Pages differ in content, never
/// in padding: a 16 side margin, a header row (title left, one context action at the right), the
/// content band from `BODY_Y` to `BODY_END` (16 above the bottom), an 8 gutter between elements, 24 high chips and
/// 14 radius tiles inside the panel's 40 radius (`cook/design/notch-spacing.md`). The footer line ends the band.
pub const PAD: f32 = 16.0;
pub const HEAD_Y: f32 = 10.0;
const HEAD_H: f32 = 18.0;
pub const BODY_Y: f32 = 40.0;
pub const BODY_END: f32 = 112.0;
const GUTTER: f32 = 8.0;
const CHIP_H: f32 = 24.0;
pub const TILE_RADIUS: f32 = 14.0;
/// The notch HWND never moves or resizes: the media panel and ears plus room for the open
/// overshoot and the soft shadow, keeping the plain panel's 40 DIP of side and 44 DIP of bottom
/// shadow room. The height fits a tall page, its notice footer and the rail at open overshoot.
pub const NOTCH_WINDOW: (i32, i32) = (440, 288); // 256 + `LYRIC_BAND`: lyrics, a footer and the rail
/// Pointer slop around the drawn body that still counts as hovering it.
const NOTCH_HOVER_SLOP: f32 = 4.0;

/// A page that needs a taller panel than the plain 80 DIP (the reminder list): its height in DIPs, 0 for none. Set by
/// the host before each paint, like the pill size, so drawing and hit tests agree.
static PAGE_HEIGHT: AtomicU16 = AtomicU16::new(0);
pub fn set_page_height(dips: u16) {
    PAGE_HEIGHT.store(dips, Relaxed);
}
/// While a notice shows the plain panel grows by `NOTICE_ROOM` DIPs for its own row; `shown` (0 to 1) follows
/// the notice's entry tween, in permille. Set by the host before each paint, like the page height.
const NOTICE_ROOM: f32 = 16.0;
static NOTICE_SHOWN: AtomicU16 = AtomicU16::new(0);
pub fn set_notice_shown(shown: f32) {
    NOTICE_SHOWN.store((shown.clamp(0.0, 1.0) * 1000.0).round() as u16, Relaxed);
}
/// A permission question's row holds two lines of the command, so its panel grows `ASK_ROOM` more. Set by the
/// host while a notice shows; the last value stays through the notice's fade-out.
const ASK_ROOM: f32 = 14.0;
static NOTICE_ASK: AtomicBool = AtomicBool::new(false);
pub fn set_notice_ask(ask: bool) {
    NOTICE_ASK.store(ask, Relaxed);
}
/// Whether the notice row is the two-line permission question.
pub fn notice_ask() -> bool {
    NOTICE_ASK.load(Relaxed)
}
/// The Prayer page's selection dash ends at y 124, below its chips; the plain panel's notice row sits `DASH_ROOM`
/// lower there (and the panel grows by it) so a button never covers the dash. Set by the host with the notice.
const DASH_ROOM: f32 = 10.0;
static NOTICE_BELOW_DASH: AtomicBool = AtomicBool::new(false);
pub fn set_notice_below_dash(below: bool) {
    NOTICE_BELOW_DASH.store(below, Relaxed);
}
/// The screenshot pill's row is `SHOT_ROOM` high in place of `NOTICE_ROOM` (design: moon-and-screenshot-pill).
/// Set by the host while the pill shows; the last value stays through its fade-out, like `NOTICE_ASK`.
const SHOT_ROOM: f32 = 36.0;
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
/// `height` grown for a notice `shown` (0 to 1) of the way in.
fn with_notice(height: f32, shown: f32) -> f32 {
    height + NOTICE_ROOM * shown.clamp(0.0, 1.0)
}
/// `shape` with at least the page's height, and the media panel's width for such a page (its columns need it).
/// The plain panel (`notice_row`) and a tall page also grow while a notice shows, for its own row under the
/// page. The media panel reserves a full-width row below its playback controls.
fn tall(shape: NotchShape, notice_row: bool) -> NotchShape {
    let page = f32::from(PAGE_HEIGHT.load(Relaxed));
    let shown = f32::from(NOTICE_SHOWN.load(Relaxed)) / 1000.0;
    NotchShape {
        height: if let Some(height) = notice_footer::grown_height(shape.height.max(page), shown) {
            height
        } else if notice_row || page > 0.0 {
            let dash = if notice_row && page == 0.0 && NOTICE_BELOW_DASH.load(Relaxed) {
                DASH_ROOM * shown
            } else {
                0.0
            };
            with_notice(shape.height.max(page), shown) + ask_room(shown) + dash
        } else {
            shape.height + MEDIA_NOTICE_ROOM * shown + ask_room(shown)
        },
        width: if page > 0.0 {
            MEDIA_EXPANDED.width
        } else {
            shape.width
        },
        ears: shape.ears,
        radius: shape.radius,
    }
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

/// One-pixel rows contain the anti-aliased outline, with at most a one-pixel edge fringe. They
/// exclude the shadow and empty corners; the height is bounded by the actual HWND.
pub fn notch_rows(
    window: Bounds,
    dpi: u32,
    progress: f32,
    media: bool,
    rail: Option<Rail>,
) -> Vec<Bounds> {
    let shape = notch_shape(progress, media);
    let body = notch_body(window.width, dpi, shape);
    let radius = notch_radius(body, shape, dpi);
    let mut rows: Vec<Bounds> = (0..body.height.min(window.height))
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
        .collect();
    // The handle hangs from the panel's bottom edge, with its own concave ears and rounded corners.
    if let Some(rail) = rail
        && let Some(hang) = rail_bounds(window.width, dpi, progress, media, rail)
    {
        let shape = NotchBody {
            left: hang.x,
            width: hang.width,
            height: hang.height,
            ears: scaled(RAIL_EARS, dpi).min(hang.height),
        };
        let radius = rail_radius(shape, dpi);
        rows.extend(
            (0..hang.height)
                .take_while(|y| hang.y + y < window.height)
                .map(|y| {
                    let edge = notch_left(shape, radius, y as f32);
                    let left = (edge.floor() as i32).max(0);
                    let right = ((2 * shape.left + shape.width) as f32 - edge).ceil() as i32;
                    Bounds {
                        x: left,
                        y: hang.y + y,
                        width: right.min(window.width) - left,
                        height: 1,
                    }
                }),
        );
    }
    rows
}

/// Hover follows the silhouette with four DIP of slop; transparent side bands do not hold it open.
pub fn notch_hit(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    rail: Option<Rail>,
    x: i32,
    y: i32,
) -> bool {
    let shape = notch_shape(progress, media);
    let body = notch_body(window_width, dpi, shape);
    let slop = scaled(NOTCH_HOVER_SLOP, dpi);
    if let Some(rail) = rail
        && let Some(hang) = rail_bounds(window_width, dpi, progress, media, rail)
        && (hang.y..hang.y + hang.height + slop).contains(&y)
        && (hang.x - slop..hang.x + hang.width + slop).contains(&x)
    {
        return true;
    }
    if !(0..body.height + slop).contains(&y) {
        return false;
    }
    let radius = notch_radius(body, shape, dpi);
    let left = notch_left(body, radius, (y - slop).max(0) as f32) - slop as f32;
    let right = (2 * body.left + body.width) as f32 - left;
    x as f32 >= left && (x as f32) < right
}

/// Previous, play/pause and next in the media panel's controls row (direction B), then the volume
/// row's mute toggle (`audio::MUTE`), in DIPs from the body's left and top edges: x, y, width,
/// height.
/// The transport sits in one 28 high row under the progress row: previous and next as capsules, play/pause a wider
/// accent one, then the mute toggle.
pub const MEDIA_COLUMN: f32 = 108.0;
const MEDIA_CONTROLS: [(f32, f32, f32, f32); 4] = [
    (MEDIA_COLUMN, 84.0, 32.0, 28.0),
    (146.0, 84.0, 48.0, 28.0),
    (200.0, 84.0, 32.0, 28.0),
    (244.0, 88.0, 24.0, 20.0),
];
/// The volume level bar's hit box, right of the mute toggle and ending at the right margin.
const VOLUME_BAR: (f32, f32, f32, f32) = (272.0, 88.0, 72.0, 20.0);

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

/// The volume bar's hit box in pixels from the body's left and top edges, placed like the controls.
pub fn volume_bar(dpi: u32) -> Bounds {
    scaled_bounds(VOLUME_BAR, dpi)
}

/// Where the player chips sit when two or more players are open: a row under the cover (80 square at 16, 24), as
/// wide as the cover column, in DIPs from the body's left and top edges: x, y, width, height.
const PLAYER_CHIPS: (f32, f32, f32, f32) = (16.0, 108.0, 84.0, 16.0);
const PLAYER_GAP: f32 = 4.0;

/// Chip `index` of `count` in pixels from the body's left and top edges: the row's width shared equally.
pub fn player_chip(dpi: u32, count: usize, index: usize) -> Bounds {
    let (x, y, width, height) = PLAYER_CHIPS;
    let each = (width - PLAYER_GAP * (count.max(1) - 1) as f32) / count.max(1) as f32;
    scaled_bounds(
        (x + index as f32 * (each + PLAYER_GAP), y, each, height),
        dpi,
    )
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

/// Where the shuffle and repeat chips sit when two or more players are open and the row under the cover is theirs:
/// 14 high under the mute toggle and the volume bar (which end at y 108), 34 wide and 4 apart, clear of the settings
/// button; x, y, width, height in DIPs from the body's left and top edges.
const MODE_CHIPS: (f32, f32, f32, f32) = (244.0, 110.0, 34.0, 14.0);
const MODE_GAP: f32 = 4.0;

/// Mode chip `index` (0 shuffle, 1 repeat) in pixels from the body's left and top edges: the two cells of the row
/// under the cover while fewer than two players are open, else the strip under the volume controls.
pub fn mode_chip(dpi: u32, players: usize, index: usize) -> Bounds {
    mode_cell(dpi, players, index, output_room() > 0.0)
}
fn mode_cell(dpi: u32, players: usize, index: usize, output: bool) -> Bounds {
    if players < 2 {
        return player_chip(dpi, 2, index);
    }
    // With the output line they move to its row's end (`cook/design/media-output.md`).
    let (x, y, width, height) = if output {
        (272.0, 121.0, 34.0, 14.0)
    } else {
        MODE_CHIPS
    };
    scaled_bounds(
        (x + index as f32 * (width + MODE_GAP), y, width, height),
        dpi,
    )
}

/// The mode chip under a window point; none while the panel rows are not drawn.
pub fn mode_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    players: usize,
    x: i32,
    y: i32,
) -> Option<usize> {
    (0..2).find(|&index| {
        panel_offset(
            window_width,
            dpi,
            progress,
            mode_chip(dpi, players, index),
            (x, y),
        )
        .is_some()
    })
}

/// The Music page's cover (80 square at 16, 24) under a window point at `progress`; the click on it opens the player.
pub const MEDIA_COVER: (f32, f32, f32, f32) = (16.0, 24.0, 80.0, 80.0);
pub fn media_cover_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> bool {
    let cover = scaled_bounds(MEDIA_COVER, dpi);
    panel_offset(window_width, dpi, progress, cover, (x, y)).is_some()
}

/// The output line's capsule (x 100, y 116, 24 high): to the right margin, or to 264 before the two-player mode chips.
pub fn output_row(dpi: u32, players: usize) -> Bounds {
    let width = if players < 2 { 244.0 } else { 164.0 };
    scaled_bounds((MEDIA_COLUMN - 8.0, 116.0, width, 24.0), dpi)
}
/// Whether a window point is on the output line at `progress`; never while the line is not shown.
pub fn output_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    players: usize,
    x: i32,
    y: i32,
) -> bool {
    let row = output_row(dpi, players);
    output_room() > 0.0 && panel_offset(window_width, dpi, progress, row, (x, y)).is_some()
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
    const WIDTH: f32 = (NOTCH_EXPANDED.width - 2.0 * PAD - 4.0 * GUTTER) / 5.0;
    let x = PAD + (WIDTH + GUTTER) * index as f32;
    scaled_bounds((x, BODY_END - 28.0, WIDTH, 28.0), dpi)
}

/// The Prayer page's fasting tick chip in Ramadan mode (x, y, width, height in DIPs from the body's corner), under
/// the strip's track.
pub const FAST_TICK: (f32, f32, f32, f32) = (206.0, 64.0, 130.0, 22.0);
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
/// A page's footer line (Weather's attribution, Prayer's Hijri date), in DIPs from the body's left and top
/// edges: x, y, width, height, the same on the plain and the media panel. It is the band's last line, on the margin,
/// and ends before the right margin.
const FOOTER: (f32, f32, f32, f32) = (PAD, BODY_END - 12.0, 286.0, 12.0);
pub fn footer(_media: bool) -> (f32, f32, f32, f32) {
    FOOTER
}

/// The Weather page's hours/days disc, in the header's right slot (the notch has no settings button now).
pub fn days_button(dpi: u32) -> Bounds {
    let (_, y, w, h) = PAGE_TUNE;
    scaled_bounds((panel_width() - PAD - w, y, w, h), dpi)
}
/// Whether a window point is on the days disc (2 DIPs of slack); false closed.
pub fn days_button_at(window: i32, dpi: u32, progress: f32, media: bool, at: (i32, i32)) -> bool {
    let (_, top, w, _) = PAGE_TUNE;
    let x = panel_width() - PAD - w;
    let target = scaled_bounds((x - 2.0, top - 2.0, w + 4.0, w + 4.0), dpi);
    on_slot(target, window, dpi, progress, media, at.0, at.1)
}

/// The Today page's three tiles (water, the date, the system) in DIPs from the body's corner: 104 x 72 on the page
/// grid with the 8 gutter, filling the band, and the water tile's `+1` capsule at its bottom right.
pub const TODAY_TILES: [(f32, f32, f32, f32); 3] = [
    (PAD, BODY_Y, 104.0, BODY_END - BODY_Y),
    (PAD + 112.0, BODY_Y, 104.0, BODY_END - BODY_Y),
    (PAD + 224.0, BODY_Y, 104.0, BODY_END - BODY_Y),
];
pub const TODAY_PLUS: (f32, f32, f32, f32) =
    (PAD + 104.0 - 8.0 - 38.0, BODY_END - 8.0 - 22.0, 38.0, 22.0);
/// Whether a window point is on the Today page's `+1` capsule (2 DIPs of slack); false closed.
pub fn today_plus_at(window: i32, dpi: u32, progress: f32, media: bool, at: (i32, i32)) -> bool {
    let (x, y, w, h) = TODAY_PLUS;
    let target = scaled_bounds((x - 2.0, y - 2.0, w + 4.0, h + 4.0), dpi);
    on_slot(target, window, dpi, progress, media, at.0, at.1)
}

/// The header row's action slot, centred on the header's middle line and ending 8 before the clock. Ends at y 29.
#[cfg(test)]
const ACTION: (f32, f32, f32, f32) = (240.0, 9.0, 72.0, 20.0);
pub fn shelf_action(dpi: u32, undo: bool) -> Bounds {
    // Secondary actions clear the focal row, pager and clock.
    scaled_bounds(
        if undo {
            (116.0, 86.0, 48.0, 24.0)
        } else {
            (PAD + 304.0, 7.0, 24.0, 24.0)
        },
        dpi,
    )
}

/// The Shelf header's Files | Copied switch: two quiet 18 DIP halves where the title sits
/// on other pages. `index` 0 is Files, 1 is Copied.
const SHELF_SWITCH: (f32, f32, f32, f32) = (PAD, 8.0, 54.0, 22.0);
pub fn shelf_switch(dpi: u32, index: usize) -> Bounds {
    let (x, y, w, h) = SHELF_SWITCH;
    scaled_bounds((x + w * index as f32, y, w, h), dpi)
}
/// Which half of the switch (0 Files, 1 Copied) a window point is on.
pub fn shelf_switch_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> Option<usize> {
    (0..2).find(|&index| {
        on_slot(
            shelf_switch(dpi, index),
            window_width,
            dpi,
            progress,
            media,
            x,
            y,
        )
    })
}

/// The Copied header's capsules: Pause/Resume steady in the right corner, Clear (only with clips) 8 to its left.
pub fn copied_button(dpi: u32, pause: bool) -> Bounds {
    let x = if pause { 264.0 } else { 192.0 };
    scaled_bounds((PAD + x, 8.0, 64.0, 22.0), dpi)
}
pub fn copied_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
    pause: bool,
) -> bool {
    let slot = copied_button(dpi, pause);
    on_slot(slot, window_width, dpi, progress, media, x, y)
}
pub fn shelf_action_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
    undo: bool,
) -> bool {
    on_slot(
        shelf_action(dpi, undo),
        window_width,
        dpi,
        progress,
        media,
        x,
        y,
    )
}

/// The Shelf's "Drag all N" chip at the action row's right end; `hit` adds 3 DIPs above and below.
pub fn shelf_take_all(dpi: u32, hit: bool) -> Bounds {
    let pad = if hit { 3.0 } else { 0.0 };
    let (x, y) = (PAD + 240.0, BODY_END - 24.0 - pad);
    scaled_bounds((x, y, 88.0, 24.0 + 2.0 * pad), dpi)
}

/// The page buttons (the timer's presets, the empty Weather and Prayer "Set city"): 76 x 24 capsules 84
/// apart from x 16, y 48, in DIPs from the body's left and top edges, four across the content width; the idle
/// Timer's fifth (Focus) starts the mode row (y 80), with Remind and Stopwatch: the two rows are centred in the band.
/// `beside` (the row's control count, 0 for none): the Timer page's controls while a countdown shows, 56 x 24
/// capsules 64 apart at y 52, right of the digits and right-aligned to the content edge.
pub fn page_button(index: usize, beside: usize, dpi: u32) -> Bounds {
    let right = NOTCH_EXPANDED.width - PAD;
    scaled_bounds(
        if beside > 0 {
            (
                right - 56.0 - 64.0 * (beside - 1 - index.min(beside - 1)) as f32,
                52.0,
                56.0,
                CHIP_H,
            )
        } else if index >= 4 {
            (PAD, MODE_ROW, 56.0, CHIP_H)
        } else {
            (PAD + 84.0 * index as f32, 48.0, 76.0, CHIP_H)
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
    let vertical_padding = scaled(3.0, dpi);
    (0..count).find(|&i| {
        let mut target = page_button(i, if beside { count } else { 0 }, dpi);
        target.y -= vertical_padding;
        target.height += 2 * vertical_padding;
        on_slot(target, window_width, dpi, progress, media, x, y)
    })
}
/// The idle Timer page's mode row (Focus, Remind, Stopwatch): chips 8 apart at y 80.
pub const MODE_ROW: f32 = 80.0;
/// The idle Timer page's "Stopwatch" chip: 84 x 24, after Remind on the mode row.
pub fn watch_button(dpi: u32) -> Bounds {
    scaled_bounds((PAD + 64.0 + 72.0, MODE_ROW, 84.0, CHIP_H), dpi)
}
/// The header's right text (Focus round cue and hint, Prayer's Hijri date), right-aligned at the margin.
pub fn header_cue(dpi: u32) -> Bounds {
    scaled_bounds(
        (196.0, HEAD_Y, NOTCH_EXPANDED.width - PAD - 196.0, HEAD_H),
        dpi,
    )
}
pub fn watch_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> bool {
    let vertical_padding = scaled(3.0, dpi);
    let mut target = watch_button(dpi);
    target.y -= vertical_padding;
    target.height += 2 * vertical_padding;
    on_slot(target, window_width, dpi, progress, media, x, y)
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

/// The visualizer slot right of the controls row (slice 7, provisional), in DIPs from the body's
/// left and top edges: `BARS` bars `METER_BAR` wide, spread across it and bottom-aligned, ending 16
/// before the body's right edge and centred on the controls row.
const METER: (f32, f32, f32, f32) = (312.0, 32.0, 32.0, 20.0);
const METER_BAR: f32 = 4.0;

/// The visualizer slot in pixels from the body's left and top edges, and each bar's width.
pub fn meter(dpi: u32) -> (Bounds, i32) {
    (scaled_bounds(METER, dpi), scaled(METER_BAR, dpi))
}

/// Each bar's height in whole pixels for its peak (0 to 1): from the bar's width, a dot at silence,
/// to the slot's height. The bars repaint only when one of these changes.
pub fn meter_heights(peaks: [f32; BARS], dpi: u32) -> [i32; BARS] {
    let (slot, bar) = meter(dpi);
    peaks.map(|peak| bar + (peak * (slot.height - bar) as f32).round() as i32)
}

/// The plain pill's minutes slot (slice S5, PROVISIONAL), in DIPs from the body's left and top edges: x, y,
/// width, height, right of the centred 15 DIP clock; the media pill is full (cover, eyes, clock) and shows none.
const TIMER_PILL: (f32, f32, f32, f32) = (108.0, 8.0, 30.0, 14.0);

/// The pages other than Media (Timer, Shelf), in DIPs from the body's left and top edges: a title row, the
/// Timer page's big value under it, and a small clock at the top right (right-aligned, 16 from the edge).
/// The title ends before the mascot's eyes (centred, 171 to 189) and the action slot starts after them.
const PAGE_TITLE: (f32, f32, f32, f32) = (PAD, HEAD_Y, 150.0, HEAD_H);
const PAGE_VALUE: (f32, f32, f32, f32) = (PAD, 46.0, 132.0, 36.0);
// The header's right slot, centred on the header line (the clock lives on the Media page only).
const PAGE_TUNE: (f32, f32, f32, f32) = (0.0, HEAD_Y - 3.0, 24.0, 24.0);
/// The mascot's resting eyes in the header, centred on the panel: their box in DIPs from the body's left edge.
pub const HEAD_EYES: (f32, f32) = (18.0, 18.0);

pub fn page_title(dpi: u32) -> Bounds {
    scaled_bounds(PAGE_TITLE, dpi)
}
pub fn page_value(dpi: u32) -> Bounds {
    scaled_bounds(PAGE_VALUE, dpi)
}
/// The panel's width: the plain 360.
fn panel_width() -> f32 {
    NOTCH_EXPANDED.width
}
/// The empty shelf's dashed drop zone, the whole content width; it is the add slot's hit box too.
pub fn shelf_zone(dpi: u32) -> Bounds {
    let width = NOTCH_EXPANDED.width - 2.0 * PAD;
    scaled_bounds((PAD, BODY_Y, width, BODY_END - BODY_Y), dpi)
}
/// The header's right slot, right-aligned 16 from the page's right edge.
#[cfg(test)]
fn page_tune(_media: bool, dpi: u32) -> Bounds {
    let (_, y, w, h) = PAGE_TUNE;
    scaled_bounds((panel_width() - PAD - w, y, w, h), dpi)
}
/// The header row's rects on a page `width` wide, in DIPs: title, eyes box, action, clock. They never overlap.
#[cfg(test)]
fn header_rects(width: f32) -> [(f32, f32, f32, f32); 4] {
    let (_, y, w, h) = PAGE_TUNE;
    [
        PAGE_TITLE,
        (
            width / 2.0 - HEAD_EYES.0 / 2.0,
            HEAD_Y,
            HEAD_EYES.0,
            HEAD_EYES.1,
        ),
        (
            width - PAD - w - GUTTER - ACTION.2,
            ACTION.1,
            ACTION.2,
            ACTION.3,
        ),
        (width - PAD - w, y, w, h),
    ]
}

/// The plain pill's minutes slot in pixels from the body's left and top edges.
pub fn timer_pill(dpi: u32) -> Bounds {
    scaled_bounds(TIMER_PILL, dpi)
}

/// On Media the notice row starts below playback controls.
const MEDIA_NOTICE_ROOM: f32 = 28.0;
const POWER_NOTICE: [(f32, f32, f32, f32); 2] = [
    (12.0, NOTCH_EXPANDED.height - 8.0, 308.0, 14.0),
    (12.0, MEDIA_EXPANDED.height + 4.0, 308.0, 14.0),
];

/// The power pill's text slot in pixels from the body's left and top edges. A tall page (Widgets) puts it in its
/// own row 6 under the page, like the plain panel, spanning the page's width.
pub fn power_notice(media: bool, dpi: u32) -> Bounds {
    let below = NOTICE_BELOW_DASH.load(Relaxed);
    let slot = notice_slot(media, PAGE_HEIGHT.load(Relaxed), notice_ask(), below, dpi);
    if notice_shot() && !notice_ask() {
        Bounds {
            height: slot.height + scaled(SHOT_ROOM - NOTICE_ROOM, dpi),
            ..slot
        }
    } else {
        slot
    }
}

/// The screenshot chip, 44 high and centred in a panel `body_width` pixels wide, its bottom 16 above the grown
/// panel's edge, in pixels from the body's left and top edges.
pub fn shot_chip(media: bool, dpi: u32, body_width: i32) -> Bounds {
    let slot = power_notice(media, dpi);
    let width = scaled(f32::from(SHOT_W.load(Relaxed)), dpi);
    Bounds {
        x: (body_width - width) / 2,
        y: slot.y + slot.height - scaled(50.0, dpi),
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
/// The row, two lines high for a permission question (`ask`): the room it grows by is exactly the line it adds.
fn notice_slot(media: bool, page: u16, ask: bool, below_dash: bool, dpi: u32) -> Bounds {
    let slot = if page > 0 {
        let width = MEDIA_EXPANDED.width - 52.0;
        scaled_bounds((12.0, f32::from(page) - 8.0, width, 14.0), dpi)
    } else {
        let mut slot = scaled_bounds(POWER_NOTICE[usize::from(media)], dpi);
        if below_dash && !media {
            slot.y += scaled(DASH_ROOM, dpi);
        } else if media {
            slot.y += scaled(lyric_room() + output_room(), dpi);
        }
        slot
    };
    Bounds {
        height: slot.height + if ask { scaled(ASK_ROOM, dpi) } else { 0 },
        ..slot
    }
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

/// The plain Media page's status line under the eyes (`graphics::media_page`), 24 high so the 11 DIP line is
/// easy to click: it opens the tab its glance came from.
pub fn glance_at(window_width: i32, dpi: u32, progress: f32, (x, y): (i32, i32)) -> bool {
    let line = scaled_bounds((NOTCH_EXPANDED.width - 128.0, 89.0, 112.0, 24.0), dpi);
    on_slot(line, window_width, dpi, progress, false, x, y)
}

/// The idle Timer page's "Remind" chip: 64 x 24 after Focus on the mode row.
pub fn remind_button(dpi: u32) -> Bounds {
    scaled_bounds((PAD + 64.0, MODE_ROW, 64.0, CHIP_H), dpi)
}
pub fn remind_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> bool {
    let vertical_padding = scaled(3.0, dpi);
    let mut target = remind_button(dpi);
    target.y -= vertical_padding;
    target.height += 2 * vertical_padding;
    on_slot(target, window_width, dpi, progress, media, x, y)
}

/// The idle Timer page lists the reminders waiting, at most `REMIND_ROWS`: 16 high rows from y 98, each with its
/// time, its label and a quiet cancel at the right end. The page grows to hold them, plus the 22 the notice row needs
/// under the last, so a list is never taller than three rows.
pub const REMIND_ROWS: usize = 3;
const REMIND_TOP: f32 = 120.0;
const REMIND_ROW: f32 = 16.0;
const REMIND_CANCEL: f32 = 28.0;
/// The panel height for `count` reminders; 0 with none, which leaves the plain panel.
pub fn reminders_height(count: usize) -> u16 {
    match count.min(REMIND_ROWS) {
        0 => 0,
        rows => (REMIND_TOP + REMIND_ROW * rows as f32) as u16 + 22,
    }
}
/// Row `index`, across the width left of that button, in pixels from the body's left and top edges.
pub fn remind_row(index: usize, dpi: u32) -> Bounds {
    let top = REMIND_TOP + REMIND_ROW * index as f32;
    let width = MEDIA_EXPANDED.width - 2.0 * PAD;
    scaled_bounds((PAD, top, width, REMIND_ROW), dpi)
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

/// Two 160 x 32 DIP file capsules share one focal row, with the pager below.
const SHELF_CELL_W: f32 = 160.0;
const SHELF_CELL_H: f32 = 32.0;
/// The origin of grid cell `index`.
fn shelf_cell(index: usize) -> (f32, f32) {
    (PAD + (SHELF_CELL_W + GUTTER) * (index % 2) as f32, BODY_Y)
}

/// A shelf slot in pixels from the body's left and top edges.
pub fn shelf_slot(_media: bool, index: usize, dpi: u32) -> Bounds {
    if index == crate::shelf::VISIBLE - 1 {
        return scaled_bounds((PAD, 86.0, 80.0, 24.0), dpi);
    }
    let (x, y) = shelf_cell(index);
    scaled_bounds((x, y, SHELF_CELL_W, SHELF_CELL_H), dpi)
}

/// A file capsule's remove target, its right-most 26 DIPs, or with `share` its Share target left of that.
pub fn shelf_remove(index: usize, dpi: u32, share: bool) -> Bounds {
    let (x, y) = shelf_cell(index);
    let right = if share { 52.0 } else { 26.0 };
    scaled_bounds((x + SHELF_CELL_W - right, y, 26.0, SHELF_CELL_H), dpi)
}

/// The shelf slot whose remove (or `share`) target is under a window point; the caller ignores non-files.
pub fn shelf_remove_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    share: bool,
    x: i32,
    y: i32,
) -> Option<usize> {
    (0..crate::shelf::VISIBLE - 1).find(|&index| {
        let target = shelf_remove(index, dpi, share);
        on_slot(target, window_width, dpi, progress, false, x, y)
    })
}

/// The shelf slot under a window point at `progress`; none while the panel rows are not drawn. The caller
/// ignores slots past the entries it has.
pub fn shelf_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    empty: bool,
    x: i32,
    y: i32,
) -> Option<usize> {
    if motion::reveal(progress) <= 0.0 {
        return None;
    }
    let body = notch_body(window_width, dpi, notch_shape(progress, media));
    // The empty shelf's whole drop zone is its one add slot.
    if empty {
        let zone = shelf_zone(dpi);
        return ((zone.x..zone.x + zone.width).contains(&(x - body.left))
            && (zone.y..zone.y + zone.height).contains(&y))
        .then_some(0);
    }
    (0..crate::shelf::VISIBLE).find(|&index| {
        let slot = shelf_slot(media, index, dpi);
        let (x, y) = (x - body.left - slot.x, y - slot.y);
        (0..slot.width).contains(&x) && (0..slot.height.min(body.height - slot.y)).contains(&y)
    })
}

/// The progress bar's target in the media panel (slice 4, provisional), in DIPs from the body's
/// left and top edges: the drawn 4 DIP bar is centred in it, between the elapsed and total times.
const MEDIA_PROGRESS: (f32, f32, f32, f32) = (148.0, 64.0, 156.0, 14.0);
/// The elapsed and total time slots either side of the bar, same row.
pub const MEDIA_TIMES: [(f32, f32, f32, f32); 2] =
    [(MEDIA_COLUMN, 64.0, 36.0, 14.0), (308.0, 64.0, 36.0, 14.0)];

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
        .enumerate()
        .position(|(index, control)| {
            let target = if index == 3 {
                scaled_bounds((240.0, 86.0, 32.0, 24.0), dpi)
            } else {
                control
            };
            panel_offset(window_width, dpi, progress, target, (x, y)).is_some()
        })
}

/// Where a window point falls along the progress bar, from 0 at its left edge towards 1.
pub fn media_seek_at(window_width: i32, dpi: u32, progress: f32, x: i32, y: i32) -> Option<f64> {
    let bar = media_progress(dpi);
    panel_offset(window_width, dpi, progress, bar, (x, y))
        .map(|offset| f64::from(offset) / f64::from(bar.width))
}

/// A centred row of dots below the panel, with space borrowed only during hover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    pub count: usize,
    pub active: usize,
    /// Per-tab hover expansion, sampled on the host frame clock.
    pub expansion: [f32; 7],
}

pub const RAIL_EARS: f32 = 3.0;
const RAIL_PAD_X: f32 = 8.0;
const RAIL_PAD_Y: f32 = 4.0;
const RAIL_GAP: f32 = 10.0;
const RAIL_HEIGHT: f32 = 24.0;

fn rail_width(rail: Rail, index: usize) -> f32 {
    // A resting tab is its 14 DIP glyph in a 16 wide slot (`cook/design/lumabar-redesign.md`).
    let rest = 16.0;
    rest + (86.0 - rest) * rail.expansion[index].clamp(0.0, 1.08)
}

fn rail_height(rail: Rail) -> f32 {
    7.0 + (RAIL_HEIGHT - 7.0)
        * rail.expansion[..rail.count]
            .iter()
            .copied()
            .fold(0.0, f32::max)
            .clamp(0.0, 1.0)
}

/// Only the hovered dot borrows room for a name; neighbours move with its width.
fn rail_size(rail: Rail) -> (f32, f32) {
    (
        2.0 * RAIL_PAD_X
            + (0..rail.count).map(|i| rail_width(rail, i)).sum::<f32>()
            + rail.count.saturating_sub(1) as f32 * RAIL_GAP,
        2.0 * RAIL_PAD_Y + rail_height(rail),
    )
}

/// The compact rail's capsule radius, kept inside its silhouette.
pub fn rail_radius(shape: NotchBody, dpi: u32) -> f32 {
    scaled(16.0, dpi)
        .min(shape.height / 2)
        .min(shape.height - shape.ears)
        .min(shape.width / 2)
        .max(0) as f32
}

/// The handle in window pixels, hanging from the body's bottom edge and growing with the panel's reveal;
/// none while the panel is not drawn or fewer than two tabs show.
pub fn rail_bounds(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    rail: Rail,
) -> Option<Bounds> {
    let reveal = motion::reveal(progress);
    if reveal <= 0.0 || rail.count < 2 {
        return None;
    }
    let body = notch_body(window_width, dpi, notch_shape(progress, media));
    let (width, height) = rail_size(rail);
    let width = scaled(width, dpi);
    let height = (scaled(height, dpi) as f32 * reveal).round() as i32;
    (height > 0).then_some(Bounds {
        x: (window_width - width).div_euclid(2),
        y: body.height,
        width,
        height,
    })
}

/// Handle item `index` in window pixels; they sit left to right inside the handle.
pub fn rail_item(handle: Bounds, dpi: u32, rail: Rail, index: usize) -> Bounds {
    let x = RAIL_PAD_X
        + (0..index)
            .map(|i| rail_width(rail, i) + RAIL_GAP)
            .sum::<f32>();
    let height = 7.0 + (RAIL_HEIGHT - 7.0) * rail.expansion[index].clamp(0.0, 1.0);
    Bounds {
        x: handle.x + scaled(x, dpi),
        y: handle.y + scaled(RAIL_PAD_Y + (rail_height(rail) - height) / 2.0, dpi),
        width: scaled(rail_width(rail, index), dpi),
        height: scaled(height, dpi),
    }
}

/// Interpolate the existing sliding indicator through the moving dot centres.
pub fn rail_slot(handle: Bounds, dpi: u32, rail: Rail, position: f32) -> Bounds {
    let position = position.clamp(0.0, rail.count.saturating_sub(1) as f32);
    let index = position.floor() as usize;
    let a = rail_item(handle, dpi, rail, index);
    let b = rail_item(handle, dpi, rail, (index + 1).min(rail.count - 1));
    let t = position.fract();
    let lerp = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t).round() as i32;
    let width = lerp(a.width, b.width).max(scaled(18.0, dpi));
    Bounds {
        x: lerp(a.x + a.width / 2, b.x + b.width / 2) - width / 2,
        y: lerp(a.y, b.y),
        width,
        height: lerp(a.height, b.height),
    }
}

/// The tab position under a window point. The gap beside an item belongs to it, so a click between two
/// cells still lands; a point outside the item row hits none.
pub fn rail_tab_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    rail: Rail,
    (x, y): (i32, i32),
) -> Option<usize> {
    let hang = rail_bounds(window_width, dpi, progress, media, rail)?;
    // The whole handle height is a target, not only the cells.
    if !(hang.y..hang.y + hang.height).contains(&y) {
        return None;
    }
    let half_gap = scaled(RAIL_GAP, dpi) / 2;
    (0..rail.count).find(|&index| {
        let item = rail_item(hang, dpi, rail, index);
        (item.x - half_gap..item.x + item.width + half_gap).contains(&x)
    })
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
            pill(MEDIA_NOTCH, MEDIA_EXPANDED, 150).width,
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
                    Buttons::of([true; 7])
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
                Buttons::of([true; 7]),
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
                x: 1480,
                y: 0,
                width: 880,
                height: 576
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
            (96, (440, 288), (262, 30), (360, 128)),
            (144, (660, 432), (393, 45), (540, 192)),
            (192, (880, 576), (524, 60), (720, 256)),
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
        // 360 x 128 panel centred in the 440 DIP window: body x 40..400, the transport row y 84..112.
        let at = |progress, x, y| media_control_at(440, 96, progress, x, y);
        assert_eq!(at(1.0, 148, 84), Some(0));
        assert_eq!(at(1.0, 179, 111), Some(0));
        assert_eq!(at(1.0, 180, 100), None); // The gap between previous and play/pause.
        assert_eq!(at(1.0, 186, 100), Some(1));
        assert_eq!(at(1.0, 233, 100), Some(1));
        assert_eq!(at(1.0, 240, 100), Some(2));
        assert_eq!(at(1.0, 271, 100), Some(2));
        assert_eq!(at(1.0, 272, 100), None);
        assert_eq!(at(1.0, 240, 83), None);
        assert_eq!(at(1.0, 240, 112), None);
        // Collapsed, swelling or barely open: the row is not drawn, so nothing is hit.
        for progress in [0.0, 0.07, 0.35] {
            assert_eq!(at(progress, 188, 15), None);
        }
        // Opening: only the part of a chip the body already shows is a target.
        let body = notch_body(440, 96, notch_shape(0.6, true));
        assert!(body.height > 84 && body.height < 112);
        let left = body.left + 146;
        assert_eq!(at(0.6, left + 1, body.height - 1), Some(1));
        assert_eq!(at(0.6, left + 1, body.height), None);
        // Scaled with the notch DPI, which includes the text-size factor.
        for dpi in [144, 192, 240] {
            let window = scaled(440.0, dpi);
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
        // Body x 40..400 at 100 %: bar from 188 to 344, rows 64..78; controls from 84.
        let seek = |progress, x, y| media_seek_at(440, 96, progress, x, y);
        assert_eq!(seek(1.0, 188, 71), Some(0.0));
        assert_eq!(seek(1.0, 227, 64), Some(0.25));
        assert_eq!(seek(1.0, 343, 77), Some(155.0 / 156.0));
        for (x, y) in [(187, 71), (344, 71), (227, 63), (227, 78), (188, 100)] {
            assert_eq!(seek(1.0, x, y), None, "{x} {y}");
        }
        // No point is both a control and the bar, at any scale.
        for dpi in [96, 144, 192] {
            let window = scaled(440.0, dpi);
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
        let body = notch_body(440, 96, notch_shape(0.36, true));
        assert!(body.height > 64 && body.height < 78);
        let left = body.left + 148;
        assert_eq!(seek(0.36, left, body.height - 1), Some(0.0));
        assert_eq!(seek(0.36, left, body.height), None);
    }

    #[test]
    fn a_drag_clamps_to_the_bar_and_the_notch_has_no_gear() {
        // Body x 40..400: the bar spans 312..384. Left of it is silent, right of it full, whatever the row.
        let drag = |progress, x| volume_fraction(440, 96, progress, x);
        assert_eq!(drag(1.0, 0), Some(0.0));
        assert_eq!(drag(1.0, 312), Some(0.0));
        assert_eq!(drag(1.0, 383), Some(1.0));
        assert_eq!(drag(1.0, 435), Some(1.0));
        assert_eq!(drag(0.0, 200), None, "closed");
        let middle = drag(1.0, 348).unwrap();
        assert!((middle - 36.0 / 71.0).abs() < 1e-6);
        // The corner is free: the volume bar ends at the right margin, clear of the controls, in both DPIs.
        for dpi in [96, 144, 192] {
            let bar = volume_bar(dpi);
            assert_eq!(bar.x + bar.width, scaled(MEDIA_EXPANDED.width - PAD, dpi));
            assert!(media_controls(dpi).iter().all(|c| c.x + c.width <= bar.x));
        }
    }

    /// Distance in DIPs from `(x, y)` (panel coordinates) to the glass backing's edge: positive inside.
    /// The backing is the open body inset by `BACKING_INSET`, its bottom corners rounded to the body's radius less that.
    fn backing_depth(shape: NotchShape, x: f32, y: f32) -> f32 {
        let (left, right, bottom) = (
            BACKING_INSET,
            shape.width - BACKING_INSET,
            shape.height - BACKING_INSET,
        );
        let r = shape.radius - BACKING_INSET;
        let straight = (x - left).min(right - x).min(bottom - y);
        let (cx, cy) = (x.clamp(left + r, right - r), bottom - r);
        if y > cy {
            r - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
        } else {
            straight
        }
    }

    #[test]
    fn every_footer_sits_six_dips_inside_the_glass_backing() {
        for media in [false, true] {
            let shape = if media {
                MEDIA_EXPANDED
            } else {
                NOTCH_EXPANDED
            };
            // The line's glyphs, 2 inside its box: the box's own corner on the band's last line is 4 deep.
            let (x, y, w, h) = footer(media);
            let (x, y, w, h) = (x + 2.0, y + 2.0, w - 4.0, h - 4.0);
            for corner in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                assert!(
                    backing_depth(shape, corner.0, corner.1) >= 6.0,
                    "{media} footer {corner:?}"
                );
            }
        }
        // The check itself: a point on the bottom curve's edge is not inside.
        assert!(backing_depth(NOTCH_EXPANDED, 16.0, NOTCH_EXPANDED.height - 1.0) < 6.0);
    }

    #[test]
    fn a_notice_grows_the_plain_panel_by_its_row_and_leaves_padding() {
        assert_eq!(with_notice(92.0, 0.0), 92.0);
        assert_eq!(with_notice(92.0, 0.5), 100.0);
        assert_eq!(with_notice(92.0, 1.0), 92.0 + NOTICE_ROOM);
        assert_eq!(with_notice(92.0, 3.0), 92.0 + NOTICE_ROOM, "clamped");
        let (_, y, _, h) = (0.0, NOTCH_EXPANDED.height - 8.0, 0.0, 14.0);
        let notice = power_notice(false, 96);
        assert_eq!((notice.y as f32, notice.height as f32), (y, h));
        // Pills end at 92: well above the row; 10 below it once the panel has grown.
        let pill = page_button(0, 0, 96);
        assert!(notice.y - (pill.y + pill.height) >= 6);
        assert_eq!(NOTCH_EXPANDED.height + NOTICE_ROOM - (y + h), 10.0);
        // Grown, with the rail below and the open overshoot, it still fits the window.
        let tallest = NOTCH.height + (NOTCH_EXPANDED.height + NOTICE_ROOM - NOTCH.height) * 1.07;
        assert!(
            tallest
                + rail_size(Rail {
                    count: 6,
                    active: 0,
                    expansion: [0.0; 7]
                })
                .1
                <= NOTCH_WINDOW.1 as f32
        );
    }

    #[test]
    fn volume_bar_maps_its_first_and_last_pixel_to_silent_and_full() {
        // Body x 40..400: the bar spans 312..384 and 88..108 at 100 %, beside the mute toggle.
        let at = |progress, x, y| volume_at(440, 96, progress, x, y);
        assert_eq!(at(1.0, 312, 88), Some(0.0));
        assert_eq!(at(1.0, 383, 107), Some(1.0));
        assert_eq!(at(1.0, 312 + 36, 98), Some(36.0 / 71.0));
        for (x, y) in [(311, 98), (384, 98), (330, 87), (330, 108)] {
            assert_eq!(at(1.0, x, y), None, "{x}, {y}");
        }
        assert_eq!(media_control_at(440, 96, 1.0, 290, 100), Some(3));
        assert_eq!(media_control_at(440, 96, 1.0, 330, 100), None);
        // Collapsed or barely open, the row is not drawn.
        for progress in [0.0, 0.07, 0.35] {
            assert_eq!(at(progress, 200, 108), None);
        }
        for dpi in [144, 192, 240] {
            let window = scaled(440.0, dpi);
            let body = notch_body(window, dpi, notch_shape(1.0, true));
            let bar = volume_bar(dpi);
            let (left, right) = (body.left + bar.x, body.left + bar.x + bar.width - 1);
            assert_eq!(volume_at(window, dpi, 1.0, left, bar.y), Some(0.0));
            assert_eq!(volume_at(window, dpi, 1.0, right, bar.y), Some(1.0));
            assert!(right < body.left + body.width && bar.y + bar.height <= body.height);
        }
        // Controls, the progress bar and the volume bar never share a point, so hit order is moot.
        for dpi in [96, 144, 192] {
            let window = scaled(440.0, dpi);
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
                width: scaled(440.0, dpi),
                height: scaled(NOTCH_WINDOW.1 as f32, dpi),
            };
            for progress in [-0.09, 0.0, 0.07, 0.3, 0.7, 1.0, 1.07] {
                let shape = notch_shape(progress, media);
                let body = notch_body(window.width, dpi, shape);
                let rows = notch_rows(window, dpi, progress, media, None);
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
                    None,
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
                    None,
                    side_x,
                    side_y
                ));
                assert!(!contains(body.left, body.height - 1));
                assert!(!notch_hit(
                    window.width,
                    dpi,
                    progress,
                    media,
                    None,
                    body.left - scaled(5.0, dpi),
                    body.height - 1
                ));
                assert!(!contains(middle, body.height + scaled(10.0, dpi)));
            }
        }
        // Independent review's concrete regression point, 10 px beside the plain panel, moved with
        // the window's 20 px wider sides.
        assert!(!notch_hit(440, 96, 1.0, false, None, 30, 40));
        assert!(
            !notch_rows(
                Bounds {
                    x: 0,
                    y: 0,
                    width: 440,
                    height: NOTCH_WINDOW.1
                },
                96,
                1.0,
                false,
                None
            )
            .iter()
            .any(|r| r.y == 40 && r.x <= 30)
        );
    }

    #[test]
    fn meter_bars_quantize_to_whole_pixels_and_fit_beside_the_controls() {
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
        for dpi in [96, 144, 192, 240] {
            let (slot, bar) = meter(dpi);
            let body = notch_body(scaled(440.0, dpi), dpi, notch_shape(1.0, true));
            assert!(slot.x + slot.width <= body.width && slot.y + slot.height <= body.height);
            assert!(bar * BARS as i32 <= slot.width);
            let overlaps = |other: Bounds| {
                slot.x < other.x + other.width
                    && other.x < slot.x + slot.width
                    && slot.y < other.y + other.height
                    && other.y < slot.y + slot.height
            };
            let mut targets = media_controls(dpi)
                .into_iter()
                .chain([media_progress(dpi), volume_bar(dpi)]);
            assert!(!targets.any(overlaps), "{dpi}");
        }
    }

    fn hit(a: Bounds, b: Bounds) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn page_slots_stay_inside_their_body_and_overlap_nothing_on_the_page() {
        for dpi in [96, 144, 192, 240] {
            for media in [false, true] {
                let shape = if media {
                    NotchShape {
                        height: MEDIA_EXPANDED.height + MEDIA_NOTICE_ROOM,
                        ..MEDIA_EXPANDED
                    }
                } else {
                    NotchShape {
                        height: NOTCH_EXPANDED.height + NOTICE_ROOM,
                        ..NOTCH_EXPANDED
                    }
                };
                let body = notch_body(scaled(440.0, dpi), dpi, shape);
                let fits = |slot: Bounds| {
                    slot.x >= 0
                        && slot.y >= 0
                        && slot.x + slot.width <= body.width
                        && slot.y + slot.height <= body.height
                };
                let (title, value, clock) =
                    (page_title(dpi), page_value(dpi), page_tune(media, dpi));
                let notice = power_notice(media, dpi);
                let shelf = shelf_slot(media, 0, dpi);
                for slot in [title, value, clock, notice, shelf] {
                    assert!(fits(slot), "{dpi} {media}");
                }
                // Timer page: title, value, clock and the notice row never share a pixel.
                let timer_page = [title, value, clock, notice];
                for (a, first) in timer_page.iter().enumerate() {
                    for second in &timer_page[a + 1..] {
                        assert!(!hit(*first, *second), "{dpi} {media}");
                    }
                }
                // The Timer page's buttons, idle (five) or beside the digits (three), clear of the rest.
                for (count, beside) in [(5, false), (3, true)] {
                    for index in 0..count {
                        let button = page_button(index, if beside { count } else { 0 }, dpi);
                        assert!(fits(button), "{dpi} {media}");
                        for other in [title, clock] {
                            assert!(!hit(button, other), "{dpi} {media} {index}");
                        }
                        assert!(!beside || !hit(button, value), "{dpi} {media}");
                    }
                }
                // The idle Timer page's Stopwatch chip clears the title and the clock.
                let watch = watch_button(dpi);
                assert!(fits(watch), "{dpi} {media}");
                for other in [title, clock] {
                    assert!(!hit(watch, other), "{dpi} {media}");
                }
                // Shelf page: the first file capsule, the title and the clock.
                let shelf_page = [title, clock, shelf];
                for (a, first) in shelf_page.iter().enumerate() {
                    for second in &shelf_page[a + 1..] {
                        assert!(!hit(*first, *second), "{dpi} {media}");
                    }
                }
            }
            // Plain pill: right of the centred clock (about x 47-103 of 150).
            let pill = timer_pill(dpi);
            let body = notch_body(scaled(440.0, dpi), dpi, NOTCH);
            assert!(
                pill.x + pill.width <= body.width && pill.x >= scaled(105.0, dpi),
                "{dpi}"
            );
        }
    }

    #[test]
    fn the_today_tiles_sit_on_the_page_grid_with_the_plus_inside_the_water_tile() {
        let [water, date, system] = TODAY_TILES;
        assert_eq!(water.0, PAD);
        assert_eq!(water.0 + water.2 + GUTTER, date.0);
        assert_eq!(date.0 + date.2 + GUTTER, system.0);
        assert_eq!(system.0 + system.2, NOTCH_EXPANDED.width - PAD);
        assert!(water.1 + water.3 < NOTCH_EXPANDED.height);
        let plus = TODAY_PLUS;
        assert!(plus.0 >= water.0 && plus.0 + plus.2 <= water.0 + water.2);
        assert!(plus.1 >= water.1 && plus.1 + plus.3 <= water.1 + water.3);
    }

    /// A page taller than the plain panel, as the reminder list makes one.
    const TALL_PAGE: u16 = 164;

    #[test]
    fn notices_stay_inside_the_right_margin() {
        for (media, page, width) in [
            (false, 0, NOTCH_EXPANDED.width),
            (true, 0, MEDIA_EXPANDED.width),
            (true, TALL_PAGE, MEDIA_EXPANDED.width),
        ] {
            for dpi in [96, 120, 144, 192, 240] {
                let notice = notice_slot(media, page, false, false, dpi);
                let margin = scaled(width - PAD, dpi);
                assert!(notice.x + notice.width <= margin, "{media} {page} {dpi}");
            }
        }
    }

    #[test]
    fn the_mode_chips_sit_clear_of_every_media_element_with_one_player_or_several() {
        let hit = |a: Bounds, b: Bounds| {
            a.x < b.x + b.width
                && b.x < a.x + a.width
                && a.y < b.y + b.height
                && b.y < a.y + a.height
        };
        for dpi in [96, 120, 144, 192, 240] {
            let cover = scaled_bounds((16.0, 24.0, 80.0, 80.0), dpi);
            let fixed: Vec<Bounds> = media_controls(dpi)
                .into_iter()
                .chain([cover, media_progress(dpi), volume_bar(dpi)])
                .collect();
            let body = (
                scaled(MEDIA_EXPANDED.width, dpi),
                scaled(MEDIA_EXPANDED.height, dpi),
            );
            for players in [0, 1, 2, 3, 4] {
                let chips: Vec<Bounds> =
                    (0..2).map(|index| mode_chip(dpi, players, index)).collect();
                assert!(!hit(chips[0], chips[1]), "{players} {dpi}");
                let others: Vec<Bounds> = if players < 2 {
                    Vec::new()
                } else {
                    (0..players)
                        .map(|index| player_chip(dpi, players, index))
                        .collect()
                };
                for chip in &chips {
                    assert!(
                        chip.x >= 0 && chip.x + chip.width <= body.0,
                        "{players} {dpi}"
                    );
                    assert!(
                        chip.y + chip.height <= body.1 - scaled(2.0, dpi),
                        "{players} {dpi}"
                    );
                    for other in &fixed {
                        assert!(!hit(*chip, *other), "{players} {dpi}: {chip:?} {other:?}");
                    }
                    assert!(
                        others.iter().all(|other| !hit(*chip, *other)),
                        "{players} {dpi}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_reminder_rows_stack_under_the_presets_and_leave_the_notice_room() {
        assert_eq!(reminders_height(0), 0);
        assert!(reminders_height(1) < reminders_height(2));
        assert_eq!(
            reminders_height(9),
            reminders_height(REMIND_ROWS),
            "three rows at most"
        );
        let tallest = NOTCH.height
            + (f32::from(reminders_height(REMIND_ROWS)) + NOTICE_ROOM - NOTCH.height) * 1.07;
        let rail = Rail {
            count: 6,
            active: 0,
            expansion: [0.0; 7],
        };
        assert!(tallest + rail_size(rail).1 <= NOTCH_WINDOW.1 as f32);
        for dpi in [96, 144, 192, 240] {
            let preset = page_button(0, 0, dpi);
            let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
            let body = notch_body(width, dpi, NOTCH_EXPANDED);
            for index in 0..REMIND_ROWS {
                let (row, cancel) = (remind_row(index, dpi), remind_cancel(index, dpi));
                assert!(
                    row.y >= preset.y + preset.height + scaled(4.0, dpi),
                    "{dpi}"
                );
                assert_eq!((cancel.y, cancel.height), (row.y, row.height));
                assert_eq!(cancel.x + cancel.width, row.x + row.width);
                assert!(cancel.x + cancel.width <= scaled(MEDIA_EXPANDED.width - PAD, dpi));
                if index > 0 {
                    let above = remind_row(index - 1, dpi);
                    assert!(row.y >= above.y + above.height, "rows never overlap");
                }
                // The notice row of the grown page starts 6 DIP under this row at least when it is the last.
                let page = reminders_height(index + 1);
                let notice = notice_slot(false, page, false, false, dpi);
                assert!(
                    notice.y >= row.y + row.height + scaled(6.0, dpi) - 1,
                    "{dpi}"
                );
                // Its cancel is a hit target; the words are not.
                let at = |x: i32| {
                    remind_cancel_at(
                        width,
                        dpi,
                        1.0,
                        false,
                        REMIND_ROWS,
                        (body.left + x, cancel.y + 1),
                    )
                };
                assert_eq!(at(cancel.x + 1), Some(index));
                assert_eq!(at(row.x + 4), None);
                assert_eq!(
                    remind_cancel_at(
                        width,
                        dpi,
                        1.0,
                        false,
                        index,
                        (body.left + cancel.x + 1, cancel.y + 1)
                    ),
                    None,
                    "only the rows shown"
                );
            }
        }
    }

    #[test]
    fn a_question_row_is_two_lines_inside_its_grown_panel_with_its_buttons_centred() {
        for dpi in [96, 144, 192] {
            for (media, page, room, body) in [
                (false, 0, NOTICE_ROOM, NOTCH_EXPANDED.height),
                (true, 0, MEDIA_NOTICE_ROOM, MEDIA_EXPANDED.height),
                (true, TALL_PAGE, NOTICE_ROOM, f32::from(TALL_PAGE)),
            ] {
                let (one, two) = (
                    notice_slot(media, page, false, false, dpi),
                    notice_slot(media, page, true, false, dpi),
                );
                assert_eq!((two.x, two.y, two.width), (one.x, one.y, one.width));
                assert_eq!(two.height, one.height + scaled(ASK_ROOM, dpi), "two lines");
                // The room it grows by keeps the single row's 10 DIP of padding under it.
                let panel = scaled(body + room + ASK_ROOM, dpi);
                assert!(
                    panel - (two.y + two.height) >= scaled(10.0, dpi) - 1,
                    "{media} {dpi}"
                );
            }
        }
    }

    #[test]
    fn prayer_notice_buttons_stay_below_the_selection_dash_with_and_without_media() {
        // The dash ends at y 124 DIP; Eject (one line) and Allow/Deny (two) sit in the notice slot.
        for dpi in [96, 144, 192] {
            for (media, ask) in [(false, false), (false, true), (true, false), (true, true)] {
                let slot = notice_slot(media, 0, ask, true, dpi);
                let button_top = slot.y + (slot.height - scaled(22.0, dpi)) / 2;
                assert!(button_top >= scaled(126.0, dpi) - 1, "{media} {ask} {dpi}");
                let room = if media {
                    MEDIA_NOTICE_ROOM
                } else {
                    NOTICE_ROOM + DASH_ROOM
                };
                let panel = scaled(
                    NOTCH_EXPANDED.height + room + if ask { ASK_ROOM } else { 0.0 },
                    dpi,
                );
                // The grown panel keeps the row's bottom clearance.
                assert!(
                    panel - (button_top + scaled(22.0, dpi)) >= scaled(6.0, dpi) - 1,
                    "{media} {ask} {dpi}"
                );
            }
            // Media already clears it; only the plain panel moves.
            assert_eq!(
                notice_slot(true, 0, false, true, dpi),
                notice_slot(true, 0, false, false, dpi)
            );
            let old = notice_slot(false, 0, false, false, dpi);
            assert!(
                old.y + (old.height - scaled(22.0, dpi)) / 2 < scaled(124.0, dpi),
                "without the move the plain row collides"
            );
        }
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
    fn a_tall_page_gets_its_notice_row_under_its_content_inside_the_grown_panel() {
        let page = TALL_PAGE;
        let notice = notice_slot(true, page, false, false, 96);
        // 10 above the grown panel's bottom.
        assert_eq!(notice.y, i32::from(page) - 8);
        assert_eq!(
            f32::from(page) + NOTICE_ROOM - (notice.y + notice.height) as f32,
            10.0
        );
        assert!(notice.x + notice.width <= MEDIA_EXPANDED.width as i32);
        assert_eq!(
            notice_slot(false, 0, false, false, 96),
            power_notice(false, 96),
            "plain panel unchanged"
        );
        // Grown by the notice, with the open overshoot and the rail below, it stays inside the window.
        let tallest = NOTCH.height + (f32::from(page) + NOTICE_ROOM - NOTCH.height) * 1.07;
        assert!(
            tallest
                + rail_size(Rail {
                    count: 6,
                    active: 0,
                    expansion: [0.0; 7]
                })
                .1
                <= NOTCH_WINDOW.1 as f32
        );
    }

    #[test]
    fn the_power_notice_fits_its_panel_and_overlaps_no_media_element() {
        let hit = |a: Bounds, b: Bounds| {
            a.x < b.x + b.width
                && b.x < a.x + a.width
                && a.y < b.y + b.height
                && b.y < a.y + a.height
        };
        for dpi in [96, 144, 192, 240] {
            let fits = |slot: Bounds, shape: NotchShape| {
                slot.x >= 0
                    && slot.y >= 0
                    && slot.x + slot.width <= scaled(shape.width, dpi)
                    && slot.y + slot.height <= scaled(shape.height, dpi)
            };
            let grown = NotchShape {
                height: NOTCH_EXPANDED.height + NOTICE_ROOM,
                ..NOTCH_EXPANDED
            };
            assert!(fits(power_notice(false, dpi), grown), "{dpi}");
            let media = power_notice(true, dpi);
            assert!(
                fits(
                    media,
                    NotchShape {
                        height: MEDIA_EXPANDED.height + MEDIA_NOTICE_ROOM,
                        ..MEDIA_EXPANDED
                    }
                ),
                "{dpi}"
            );
            let cover = scaled_bounds((16.0, 14.0, 72.0, 72.0), dpi);
            let others = media_controls(dpi).into_iter().chain([
                cover,
                media_progress(dpi),
                volume_bar(dpi),
                meter(dpi).0,
            ]);
            assert!(!others.into_iter().any(|other| hit(media, other)), "{dpi}");
        }
    }

    #[test]
    fn the_idle_timer_has_presets_alone_on_row_one_and_the_modes_on_row_two() {
        for dpi in [96, 144, 192] {
            let presets: Vec<Bounds> = (0..4).map(|i| page_button(i, 0, dpi)).collect();
            let modes = [
                page_button(4, 0, dpi),
                remind_button(dpi),
                watch_button(dpi),
            ];
            let all: Vec<Bounds> = presets.iter().chain(&modes).copied().collect();
            for (a, first) in all.iter().enumerate() {
                for second in &all[a + 1..] {
                    assert!(!hit(*first, *second), "{dpi}: {first:?} {second:?}");
                }
            }
            let bottom = modes.iter().map(|m| m.y + m.height).max().unwrap();
            assert!(presets.iter().all(|p| p.y + p.height < modes[0].y), "{dpi}");
            assert!(bottom <= scaled(BODY_END, dpi), "{dpi}");
            assert!(modes.iter().all(|m| m.height == scaled(CHIP_H, dpi)));
        }
    }

    #[test]
    fn shelf_slots_stay_inside_their_body_overlap_no_other_element_and_hit_one_target() {
        let hit = |a: Bounds, b: Bounds| {
            a.x < b.x + b.width
                && b.x < a.x + a.width
                && a.y < b.y + b.height
                && b.y < a.y + a.height
        };
        for dpi in [96, 144, 192, 240] {
            let width = scaled(440.0, dpi);
            for media in [false, true] {
                let shape = if media {
                    MEDIA_EXPANDED
                } else {
                    NOTCH_EXPANDED
                };
                let body = notch_body(width, dpi, shape);
                let slots: Vec<Bounds> = (0..crate::shelf::VISIBLE)
                    .map(|index| shelf_slot(media, index, dpi))
                    .collect();
                for slot in &slots {
                    assert!(slot.x >= 0 && slot.y >= 0, "{dpi} {media}");
                    // Whole slot and a 12 DIP right margin inside the body.
                    assert!(
                        slot.x + slot.width <= body.width - scaled(12.0, dpi),
                        "{dpi} {media}"
                    );
                    assert!(slot.y + slot.height <= body.height, "{dpi} {media}");
                }
                // The page's own title, clock and notice row; the Media page's elements are not drawn here.
                let others = [
                    page_title(dpi),
                    page_tune(media, dpi),
                    power_notice(media, dpi),
                ];
                for slot in &slots {
                    assert!(
                        !others.iter().any(|&other| hit(*slot, other)),
                        "{dpi} {media}"
                    );
                }
                // A point in a slot's middle hits that slot only: no media control, seek or volume
                // target shares it, and no pixel of one slot belongs to another.
                for (index, slot) in slots.iter().enumerate() {
                    let (x, y) = (
                        body.left + slot.x + slot.width / 2,
                        slot.y + slot.height / 2,
                    );
                    assert_eq!(shelf_at(width, dpi, 1.0, media, false, x, y), Some(index));
                    assert_eq!(media_control_at(width, dpi, 1.0, x, y), None);
                    assert_eq!(media_seek_at(width, dpi, 1.0, x, y), None);
                    assert_eq!(volume_at(width, dpi, 1.0, x, y), None);
                    // Just outside either edge, and above or below.
                    assert_ne!(
                        shelf_at(width, dpi, 1.0, media, false, body.left + slot.x - 1, y),
                        Some(index)
                    );
                    assert_eq!(shelf_at(width, dpi, 1.0, media, false, x, slot.y - 1), None);
                    assert_eq!(
                        shelf_at(width, dpi, 1.0, media, false, x, slot.y + slot.height),
                        None
                    );
                    // Not drawn while the panel is closed.
                    assert_eq!(shelf_at(width, dpi, 0.0, media, false, x, y), None);
                }
            }
        }
    }

    fn rail(count: usize, active: usize) -> Rail {
        Rail {
            count,
            active,
            expansion: [0.0; 7],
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
        let rail = rail(7, 0);
        let row = rail_bounds(window.width, dpi, 1.0, true, rail).unwrap();
        for index in 0..rail.count {
            let cell = rail_item(row, dpi, rail, index);
            assert!(cell.x >= 0 && cell.x + cell.width <= window.width);
            assert!(cell.y >= 0 && cell.y + cell.height <= window.height);
        }
    }

    #[test]
    fn the_glyph_rail_reserves_only_its_resting_width() {
        let (six_w, six_h) = rail_size(rail(6, 0));
        assert_eq!((six_w, six_h), (162.0, 15.0));
        let (seven_w, seven_h) = rail_size(rail(7, 0));
        assert_eq!((seven_w, seven_h), (188.0, 15.0));
        assert!(seven_w < NOTCH_WINDOW.0 as f32);
        assert!(rail_size(rail(3, 0)).0 < rail_size(rail(5, 0)).0);
    }

    #[test]
    fn the_handle_hangs_from_the_open_panel_and_stays_inside_the_window() {
        for dpi in [96, 144, 192, 240] {
            let window = Bounds {
                x: 0,
                y: 0,
                width: scaled(440.0, dpi),
                height: scaled(NOTCH_WINDOW.1 as f32, dpi),
            };
            for media in [false, true] {
                let r = rail(7, 2);
                // Collapsed or barely open: no handle.
                for progress in [-0.09, 0.0, 0.07, 0.35] {
                    assert_eq!(rail_bounds(window.width, dpi, progress, media, r), None);
                }
                for progress in [0.8, 1.0, 1.07] {
                    let body = notch_body(window.width, dpi, notch_shape(progress, media));
                    let hang = rail_bounds(window.width, dpi, progress, media, r).unwrap();
                    assert_eq!(hang.y, body.height, "joined to the panel's bottom edge");
                    assert!(hang.x >= 0 && hang.x + hang.width <= window.width);
                    assert!(
                        hang.y + hang.height <= window.height,
                        "{dpi} {media} {progress}"
                    );
                    // Centred like the body (to a pixel).
                    assert!((hang.x + hang.width / 2).abs_diff(window.width / 2) <= 1);
                    // The region takes its rows, and only those rows hold the pointer.
                    let rows = notch_rows(window, dpi, progress, media, Some(r));
                    let below = rows.iter().filter(|row| row.y >= body.height).count() as i32;
                    assert_eq!(below, hang.height.min(window.height - hang.y));
                    assert!(notch_hit(
                        window.width,
                        dpi,
                        progress,
                        media,
                        Some(r),
                        window.width / 2,
                        hang.y + hang.height / 2
                    ));
                    assert!(!notch_hit(
                        window.width,
                        dpi,
                        progress,
                        media,
                        None,
                        window.width / 2,
                        hang.y + hang.height / 2
                    ));
                    // Beside the handle, under the panel, is transparent again.
                    assert!(!notch_hit(
                        window.width,
                        dpi,
                        progress,
                        media,
                        Some(r),
                        hang.x - scaled(30.0, dpi),
                        hang.y + scaled(10.0, dpi)
                    ));
                }
                // It grows out of the panel with the reveal.
                let part = rail_bounds(window.width, dpi, 0.5, media, r).unwrap();
                let full = rail_bounds(window.width, dpi, 1.0, media, r).unwrap();
                assert!(part.height < full.height);
            }
        }
    }

    #[test]
    fn a_single_tab_has_no_handle() {
        let window = 440;
        assert_eq!(rail_bounds(window, 96, 1.0, true, rail(1, 0)), None);
        assert_eq!(rail_bounds(window, 96, 1.0, true, rail(0, 0)), None);
        let rows = notch_rows(
            Bounds {
                x: 0,
                y: 0,
                width: window,
                height: NOTCH_WINDOW.1,
            },
            96,
            1.0,
            true,
            Some(rail(1, 0)),
        );
        assert_eq!(rows.len(), 128, "just the panel");
    }

    #[test]
    fn handle_items_lie_inside_it_in_order_and_each_point_picks_one_tab() {
        for dpi in [96, 144, 192] {
            let width = scaled(440.0, dpi);
            let r = rail(6, 1);
            let hang = rail_bounds(width, dpi, 1.0, true, r).unwrap();
            let items: Vec<Bounds> = (0..6).map(|i| rail_item(hang, dpi, r, i)).collect();
            for (i, item) in items.iter().enumerate() {
                assert!(
                    item.x >= hang.x && item.x + item.width <= hang.x + hang.width,
                    "{dpi} {i}"
                );
                assert!(
                    item.y >= hang.y && item.y + item.height <= hang.y + hang.height,
                    "{dpi} {i}"
                );
                assert!(
                    i == 0 || item.x >= items[i - 1].x + items[i - 1].width,
                    "ordered, no overlap"
                );
                let middle = (item.x + item.width / 2, item.y + item.height / 2);
                assert_eq!(rail_tab_at(width, dpi, 1.0, true, r, middle), Some(i));
            }
            // Above the item row, or outside the handle, picks nothing.
            assert_eq!(
                rail_tab_at(width, dpi, 1.0, true, r, (items[2].x, hang.y - 1)),
                None
            );
            assert_eq!(
                rail_tab_at(width, dpi, 1.0, true, r, (hang.x - 1, items[0].y)),
                None
            );
        }
    }

    #[test]
    fn hover_expansion_moves_neighbours_and_keeps_every_hit_target_in_order() {
        for dpi in [96, 120, 144, 192, 240, 432] {
            let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
            for selected in 0..7 {
                for hovered in 0..7 {
                    let resting = rail(7, selected);
                    let rest = rail_bounds(width, dpi, 1.0, false, resting).unwrap();
                    for amount in [0.0, 0.35, 1.0, 1.08] {
                        let mut r = resting;
                        r.expansion[hovered] = amount;
                        let bounds = rail_bounds(width, dpi, 1.0, false, r).unwrap();
                        assert!(bounds.width >= rest.width);
                        assert!(bounds.width <= scaled(266.0, dpi));
                        assert!((bounds.x + bounds.width / 2).abs_diff(width / 2) <= 1);
                        let mut right = bounds.x;
                        for index in 0..r.count {
                            let cell = rail_item(bounds, dpi, r, index);
                            assert!(
                                cell.x >= right && cell.x + cell.width <= bounds.x + bounds.width
                            );
                            assert!(
                                cell.y >= bounds.y
                                    && cell.y + cell.height <= bounds.y + bounds.height
                            );
                            right = cell.x + cell.width;
                            let centre = (cell.x + cell.width / 2, cell.y + cell.height / 2);
                            assert_eq!(rail_tab_at(width, dpi, 1.0, false, r, centre), Some(index));
                        }
                        // Growing a dot keeps its original centre inside its own target.
                        let original = rail_item(rest, dpi, resting, hovered);
                        assert_eq!(
                            rail_tab_at(
                                width,
                                dpi,
                                1.0,
                                false,
                                r,
                                (
                                    original.x + original.width / 2,
                                    original.y + original.height / 2
                                )
                            ),
                            Some(hovered)
                        );
                        if amount == 1.0 {
                            let cell = rail_item(bounds, dpi, r, hovered);
                            assert_eq!(
                                (cell.width, cell.height),
                                (scaled(86.0, dpi), scaled(24.0, dpi))
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn shelf_pagination_and_undo_clear_the_focal_row_and_header() {
        for dpi in [96, 120, 144, 192, 240] {
            let pager = dips(shelf_slot(false, crate::shelf::VISIBLE - 1, dpi), dpi);
            let undo = dips(shelf_action(dpi, true), dpi);
            assert!(!overlap(pager, undo));
            let mut slots: Vec<Rect> = (0..crate::shelf::VISIBLE - 1)
                .map(|i| dips(shelf_slot(false, i, dpi), dpi))
                .collect();
            slots.extend([
                dips(shelf_switch(dpi, 0), dpi),
                dips(shelf_switch(dpi, 1), dpi),
                dips(shelf_action(dpi, false), dpi),
                dips(page_tune(false, dpi), dpi),
                dips(shelf_take_all(dpi, true), dpi),
            ]);
            for slot in slots {
                assert!(!overlap(pager, slot));
                assert!(!overlap(undo, slot));
            }
        }
    }

    type Rect = (f32, f32, f32, f32);
    #[test]
    fn prayer_chips_clear_each_other_the_header_and_span_the_content_width() {
        for dpi in [96, 120, 144, 192, 240] {
            let header = page_tune(false, dpi);
            let first = prayer_chip(0, dpi);
            let last = prayer_chip(4, dpi);
            assert_eq!(first.x, scaled(PAD, dpi));
            assert!((last.x + last.width - scaled(NOTCH_EXPANDED.width - PAD, dpi)).abs() <= 1);
            for index in 0..5 {
                let chip = prayer_chip(index, dpi);
                assert_eq!(chip.height, scaled(28.0, dpi));
                assert!(
                    !overlap(dips(chip, dpi), dips(header, dpi)),
                    "{dpi}: {index}"
                );
                assert!(chip.x >= scaled(PAD, dpi));
                if index > 0 {
                    let previous = prayer_chip(index - 1, dpi);
                    assert!(previous.x + previous.width < chip.x);
                }
            }
        }
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }
    fn dips(slot: Bounds, dpi: u32) -> Rect {
        let k = dpi as f32 / 96.0;
        (
            slot.x as f32 / k,
            slot.y as f32 / k,
            slot.width as f32 / k,
            slot.height as f32 / k,
        )
    }

    #[test]
    fn the_header_row_is_one_grid_with_no_overlap_on_every_page_width() {
        for width in [NOTCH_EXPANDED.width] {
            let rects = header_rects(width);
            for (a, first) in rects.iter().enumerate() {
                // Inside the panel's margins and above the content.
                assert!(
                    first.0 >= PAD && first.0 + first.2 <= width - PAD + 0.01,
                    "{width} {a}"
                );
                assert!(first.1 >= 0.0 && first.1 + first.3 <= BODY_Y, "{width} {a}");
                for second in &rects[a + 1..] {
                    assert!(!overlap(*first, *second), "{width}: {first:?} {second:?}");
                }
            }
        }
    }

    #[test]
    fn the_media_panel_places_cover_text_progress_transport_and_volume_without_overlap() {
        let panel = |shape: NotchShape| (0.0, 0.0, shape.width, shape.height);
        let controls = MEDIA_CONTROLS;
        let mut rects: Vec<Rect> = controls.to_vec();
        rects.extend([VOLUME_BAR, MEDIA_PROGRESS, MEDIA_TIMES[0], MEDIA_TIMES[1]]);
        for (a, first) in rects.iter().enumerate() {
            let outer = panel(MEDIA_EXPANDED);
            assert!(
                first.0 >= 0.0
                    && first.1 >= 0.0
                    && first.0 + first.2 <= outer.2
                    && first.1 + first.3 <= outer.3,
                "{first:?}"
            );
            for second in &rects[a + 1..] {
                assert!(!overlap(*first, *second), "{first:?} {second:?}");
            }
        }
    }

    #[test]
    fn shelf_capsules_form_a_grid_whose_remove_targets_are_their_own() {
        let window = scaled(440.0, 96);
        for index in 0..crate::shelf::VISIBLE - 1 {
            let cell = shelf_slot(false, index, 96);
            let cross = shelf_remove(index, 96, false);
            assert!(cross.x >= cell.x && cross.x + cross.width <= cell.x + cell.width);
            assert!(cross.y == cell.y && cross.height == cell.height);
            let body = notch_body(window, 96, notch_shape(1.0, false));
            let (x, y) = (
                body.left + cross.x + cross.width / 2,
                cross.y + cross.height / 2,
            );
            let at = |share, x| shelf_remove_at(window, 96, 1.0, share, x, y);
            assert_eq!(at(false, x), Some(index));
            // Share sits left of the cross inside the capsule, and is its own target.
            let share = shelf_remove(index, 96, true);
            assert!(share.x >= cell.x && share.x + share.width <= cross.x && share.y == cell.y);
            assert_eq!(at(true, body.left + share.x + 1), Some(index));
            // The capsule's name side is not a remove target.
            assert_eq!(at(false, body.left + cell.x + 40), None);
            // Undo takes the grid's free cell.
            let undo = shelf_action(96, true);
            assert!(!hit(undo, cell));
        }
        // An empty shelf is one zone: any point in it adds.
        let zone = shelf_zone(96);
        let body = notch_body(window, 96, notch_shape(1.0, false));
        let (x, y) = (
            body.left + zone.x + zone.width - 4,
            zone.y + zone.height - 4,
        );
        assert_eq!(shelf_at(window, 96, 1.0, false, true, x, y), Some(0));
        assert_eq!(shelf_at(window, 96, 1.0, false, true, x, zone.y - 2), None);
    }
}
