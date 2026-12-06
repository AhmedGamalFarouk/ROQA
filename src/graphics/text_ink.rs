//! Text paint carries its cached neutral backing separately from the animation fade.
use super::*;
#[derive(Clone, Copy)]
pub(super) struct TextPaint {
    pub color: D2D1_COLOR_F,
    pub backing: Option<D2D1_COLOR_F>,
}
impl From<D2D1_COLOR_F> for TextPaint {
    fn from(color: D2D1_COLOR_F) -> Self {
        Self {
            color,
            backing: None,
        }
    }
}
pub(super) fn text_ink(
    p: &Palette,
    alpha: f32,
    fade: f32,
    surface: crate::theme::TextSurface,
    disabled: bool,
) -> TextPaint {
    TextPaint {
        color: tint(p.text_ink(alpha, fade, surface, disabled)),
        backing: p
            .text_backing(surface, disabled)
            .map(|fill| with_alpha(fill, fade)),
    }
}
