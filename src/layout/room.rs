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

/// The media panel's output line (`cook/design/media-output.md`): one more row while two or more outputs exist.
static OUTPUT_SHOWN: AtomicBool = AtomicBool::new(false);
const OUTPUT_ROOM: f32 = 24.0;
pub fn set_output(shown: bool) {
    OUTPUT_SHOWN.store(shown, Relaxed);
}
/// The output line's row height now, in DIPs: 0 without the line.
pub fn output_room() -> f32 {
    if OUTPUT_SHOWN.load(Relaxed) {
        OUTPUT_ROOM
    } else {
        0.0
    }
}

/// The media pill and open panel with the lyric and output rooms now.
pub(super) fn media_shapes() -> (NotchShape, NotchShape) {
    let room = lyric_room();
    let pill = NotchShape {
        width: MEDIA_NOTCH.width + (LYRIC_PILL - MEDIA_NOTCH.width) * room / LYRIC_BAND,
        ..MEDIA_NOTCH
    };
    let panel = NotchShape {
        height: MEDIA_EXPANDED.height + output_room() + room,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: Bounds, b: Bounds) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn the_output_line_grows_the_media_panel_a_row_and_keeps_clear_of_every_control() {
        let grown = MEDIA_EXPANDED.height + OUTPUT_ROOM;
        assert_eq!(grown, 152.0);
        let rail = rail_size(Rail {
            count: 6,
            active: 0,
            expansion: [0.0; 7],
        });
        // With lyrics, a two-line notice and the rail at the open overshoot, it still fits the window.
        let tallest = grown + LYRIC_BAND + MEDIA_NOTICE_ROOM + ASK_ROOM;
        assert!(NOTCH.height + (tallest - NOTCH.height) * 1.07 + rail.1 <= NOTCH_WINDOW.1 as f32);
        for dpi in [96, 144, 192, 240] {
            for players in [1, 2, 3] {
                let row = output_row(dpi, players);
                assert!(
                    row.y >= scaled(112.0, dpi) && row.y + row.height <= scaled(grown - 12.0, dpi)
                );
                let modes = [0, 1].map(|index| mode_cell(dpi, players, index, true));
                let mut others = media_controls(dpi)
                    .into_iter()
                    .chain([volume_bar(dpi), media_progress(dpi)])
                    .chain(modes)
                    .chain((0..players).map(|index| player_chip(dpi, players, index)));
                assert!(!others.any(|other| overlaps(row, other)), "{players} {dpi}");
                // The modes end at the right margin on the line's row; one output leaves them where they were.
                if players > 1 {
                    assert_eq!(modes[1].x + modes[1].width, scaled(344.0, dpi), "{dpi}");
                    assert!(
                        row.y <= modes[0].y && modes[0].y + modes[0].height <= row.y + row.height
                    );
                    assert_eq!(
                        mode_cell(dpi, players, 0, false),
                        scaled_bounds(MODE_CHIPS, dpi)
                    );
                }
            }
        }
    }
}
