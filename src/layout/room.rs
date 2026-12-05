//! Extra room in the notch: synced lyrics (`lyrics.rs`) widen the media pill to 340 and grow the panel by
//! `LYRIC_BAND` for the line, and the system capsule widens the plain pill. Set by the host before each paint.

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

/// The system capsule (`sysbar.rs`): how far the plain pill has widened to `SYS_W`, in permille, and that width
/// in DIPs, measured from the widest readings when drawn (like the screenshot chip's width).
static SYS_AT: AtomicU16 = AtomicU16::new(0);
static SYS_W: AtomicU16 = AtomicU16::new(320);
pub fn set_sysbar(shown: f32) {
    SYS_AT.store((shown.clamp(0.0, 1.0) * 1000.0).round() as u16, Relaxed);
}
pub fn set_sysbar_width(dips: u16) {
    SYS_W.store(dips, Relaxed);
}

/// The plain pill and open panel with the capsule's width now.
pub(super) fn plain_shapes() -> (NotchShape, NotchShape) {
    let at = f32::from(SYS_AT.load(Relaxed)) / 1000.0;
    let wide = f32::from(SYS_W.load(Relaxed)).max(NOTCH.width);
    let pill = NotchShape {
        width: NOTCH.width + (wide - NOTCH.width) * at,
        ..NOTCH
    };
    (pill, tall(NOTCH_EXPANDED, true))
}
