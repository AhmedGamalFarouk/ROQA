//! Extra room in the notch: synced lyrics (`lyrics.rs`) widen the media pill to 340 and grow the panel by
//! `LYRIC_BAND` for the line, 0 to 1 in permille. Set by the host before each paint, like the page height.

use super::*;

static LYRIC_AT: AtomicU16 = AtomicU16::new(0);
pub const LYRIC_BAND: f32 = 32.0;
const LYRIC_PILL: f32 = 340.0;

pub fn set_lyric(shown: f32) {
    LYRIC_AT.store((shown.clamp(0.0, 1.0) * 1000.0).round() as u16, Relaxed);
}

/// The lyric band's height now, in DIPs.
pub fn lyric_room() -> f32 {
    LYRIC_BAND * f32::from(LYRIC_AT.load(Relaxed)) / 1000.0
}

/// The media pill and open panel with the lyric room now.
pub(super) fn media_shapes() -> (NotchShape, NotchShape) {
    let room = lyric_room();
    let pill = NotchShape {
        width: MEDIA_NOTCH.width + (LYRIC_PILL - MEDIA_NOTCH.width) * room / LYRIC_BAND,
        ..MEDIA_NOTCH
    };
    let panel = NotchShape {
        height: MEDIA_EXPANDED.height + room,
        ..MEDIA_EXPANDED
    };
    (pill, tall(panel, false))
}
