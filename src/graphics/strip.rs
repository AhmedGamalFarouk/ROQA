//! The dock's widget strip. Each icon and reading share a centre and a hover target.
use super::*;

pub(super) fn caption(cell: D2D_RECT_F, dpi: u32) -> (Font, D2D_RECT_F) {
    let scale = dpi as f32 / 96.0;
    let font = Font {
        family: TEXT_FONT,
        size: LABEL * scale,
        weight: DWRITE_FONT_WEIGHT_MEDIUM,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_CENTER,
    };
    let line = D2D_RECT_F {
        left: cell.left + 3.0 * scale,
        right: cell.right - 3.0 * scale,
        top: cell.top + 35.0 * scale,
        bottom: cell.bottom - 9.0 * scale,
    };
    (font, line)
}

impl Canvas {
    pub fn paint_strip(&self, scene: &DockScene) -> Result<()> {
        let p = self.palette;
        self.draw(|context, rect| {
            let px = |dips: i32| dock::px(dips, scene.dpi) as f32;
            self.rounded_body(context, rect, px(22), scene.inside)?;
            for (index, &(button, hover)) in scene.buttons.iter().enumerate() {
                let hit = dock::Hit::Button(button);
                let (left, cell) = dock::span(scene.layout, self.width as i32, scene.dpi, hit);
                let at = D2D_RECT_F {
                    left: rect.left + left as f32,
                    right: rect.left + (left + cell) as f32,
                    ..rect
                };
                if index > 0 {
                    let x = if scene.layout.rtl { at.right } else { at.left };
                    let line = D2D_RECT_F {
                        left: x,
                        right: x + 1.0,
                        top: at.top + px(18),
                        bottom: at.bottom - px(18),
                    };
                    draw_track(context, &p, &rounded(line, 0.5), SELECTED)?;
                }
                if hover > 0.0 {
                    let highlight = D2D_RECT_F {
                        left: at.left + px(2),
                        right: at.right - px(2),
                        top: at.top + px(6),
                        bottom: at.bottom - px(6),
                    };
                    draw_track(
                        context,
                        &p,
                        &rounded(highlight, px(16)),
                        HOVER * hover.min(1.0),
                    )?;
                }
                draw_button(
                    context,
                    &at,
                    button,
                    hover,
                    scene,
                    ButtonLayout::Stacked,
                    &p,
                )?;
            }
            Ok(())
        })
    }
}
