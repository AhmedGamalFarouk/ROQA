//! The full-screen strip: the slim capsule a notch keeps over a full-screen app (Settings "In full screen").
use super::NotchShape;
use std::sync::atomic::{AtomicU16, Ordering::Relaxed};

pub const SLIM: NotchShape = NotchShape {
    width: 72.0,
    height: 6.0,
    radius: 3.0,
    ears: 0.0,
};
/// How far the notch being painted or hit-tested has shrunk to `SLIM` (0 to 1), in permille; set by the host
/// before each paint and hit test, like the notice row.
static SLIM_AT: AtomicU16 = AtomicU16::new(0);
pub fn set_slim(slim: f32) {
    SLIM_AT.store((slim.clamp(0.0, 1.0) * 1000.0).round() as u16, Relaxed);
}
/// `shape` shrunk toward the strip, after the spring so a close's undershoot never folds the tiny strip to
/// nothing; an open panel (`settled` 1, an alert over the strip) shows whole.
pub(super) fn slim(shape: NotchShape, settled: f32) -> NotchShape {
    slimmed(
        shape,
        f32::from(SLIM_AT.load(Relaxed)) / 1000.0 * (1.0 - settled),
    )
}
fn slimmed(from: NotchShape, slim: f32) -> NotchShape {
    let lerp = |a: f32, b: f32| a + (b - a) * slim;
    NotchShape {
        width: lerp(from.width, SLIM.width),
        height: lerp(from.height, SLIM.height),
        radius: lerp(from.radius, SLIM.radius),
        ears: lerp(from.ears, SLIM.ears),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_screen_strip_is_the_slim_capsule_and_rest_is_the_pill() {
        use crate::layout::NOTCH;
        assert_eq!(slimmed(NOTCH, 1.0), SLIM);
        assert_eq!(slimmed(NOTCH, 0.0), NOTCH);
        assert_eq!(SLIM.radius, SLIM.height / 2.0, "a capsule");
    }
}
