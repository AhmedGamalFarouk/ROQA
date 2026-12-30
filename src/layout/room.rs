//! Extra room in the notch: what the closed one says makes it wider, and synced lyrics (`lyrics.rs`) make it taller, as
//! they do the open Media page. Set by the host before each paint.

use super::*;

/// How far the lyric line has come in, in permille, and whether the open page has a band for it.
static LYRIC_AT: AtomicU16 = AtomicU16::new(0);
static LYRIC_PAGE: AtomicBool = AtomicBool::new(false);
const LYRIC_BAND: f32 = 32.0;
/// The line's row under the closed notch's clock, and what it adds to the corners.
const LYRIC_LINE: (f32, f32) = (18.0, 5.0);

pub fn set_lyric(shown: f32, page: bool) {
    LYRIC_AT.store((shown.clamp(0.0, 1.0) * 1000.0).round() as u16, Relaxed);
    LYRIC_PAGE.store(page, Relaxed);
}
fn lyric_shown() -> f32 {
    f32::from(LYRIC_AT.load(Relaxed)) / 1000.0
}

/// The open page's lyric band now, in DIPs.
pub fn lyric_room() -> f32 {
    if LYRIC_PAGE.load(Relaxed) {
        LYRIC_BAND * lyric_shown()
    } else {
        0.0
    }
}

/// Where the lyric line's 24 high row starts, under the media page's content.
pub fn lyric_top() -> f32 {
    notice_top(page_base(true) - lyric_room())
}

/// The volume row's output button, shown while two or more outputs exist, and whether nothing plays: the row then has
/// no controls before it.
static OUTPUT_SHOWN: AtomicBool = AtomicBool::new(false);
static IDLE: AtomicBool = AtomicBool::new(false);
pub fn set_volume_row(output: bool, idle: bool) {
    OUTPUT_SHOWN.store(output, Relaxed);
    IDLE.store(idle, Relaxed);
}
pub fn output_shown() -> bool {
    OUTPUT_SHOWN.load(Relaxed)
}
pub(super) fn media_idle() -> bool {
    IDLE.load(Relaxed)
}

/// The system capsule's width in DIPs (`sysbar.rs`), measured from the widest readings when drawn (like the screenshot
/// chip's width).
static SYS_W: AtomicU16 = AtomicU16::new(320);
pub fn set_sysbar_width(dips: u16) {
    SYS_W.store(dips, Relaxed);
}
pub fn sysbar_width() -> f32 {
    SYS_W.load(Relaxed).into()
}

/// The closed notch's width now, in tenths of a DIP: room for what the closed notch says (`host::closed_pill`).
static PILL_W: AtomicU16 = AtomicU16::new(0);
pub fn set_pill_width(dips: f32) {
    PILL_W.store((dips * 10.0).round() as u16, Relaxed);
}

/// The closed notch and the open panel now. `media`: a track is there, so its lyric line has room.
pub(super) fn shapes(media: bool) -> (NotchShape, NotchShape) {
    let line = if media { lyric_shown() } else { 0.0 };
    let pill = NotchShape {
        width: (f32::from(PILL_W.load(Relaxed)) / 10.0).max(NOTCH.width),
        height: NOTCH.height + LYRIC_LINE.0 * line,
        radius: NOTCH.radius + LYRIC_LINE.1 * line,
        ..NOTCH
    };
    let panel = NotchShape {
        height: page_base(media),
        ..NOTCH_EXPANDED
    };
    (pill, tall(panel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_button_takes_the_end_of_the_volume_row_from_the_bar() {
        for dpi in [96, 144, 192, 240] {
            let button = output_button(dpi);
            let margin = scaled(NOTCH_EXPANDED.width - PAD, dpi);
            assert_eq!(button.x + button.width, margin, "right margin");
            for idle in [false, true] {
                let bar = volume_bar(dpi, true, idle);
                assert_eq!((button.y, button.height), (bar.y, bar.height));
                assert!(bar.x + bar.width < button.x);
                let alone = volume_bar(dpi, false, idle);
                assert_eq!((alone.x, alone.x + alone.width), (bar.x, margin));
            }
        }
    }
}
