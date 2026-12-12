//! The dock's widget strip (`dock_strip.rs`): the Group's tiles in a capsule of their own.
use super::*;

impl Canvas {
    /// The dock's fill in a capsule (radius = height / 2), each tile drawn as the dock draws it.
    pub fn paint_strip(&self, scene: &DockScene) -> Result<()> {
        let p = self.palette;
        self.draw(|context, rect| {
            let px = |dips: i32| dock::px(dips, scene.dpi) as f32;
            let radius = (rect.bottom - rect.top) / 2.0;
            self.rounded_body(context, rect, radius, p.dock_fill(scene.inside))?;
            for &(button, hover) in &scene.buttons {
                let hit = dock::Hit::Button(button);
                let (left, cell) = dock::span(scene.layout, self.width as i32, scene.dpi, hit);
                let at = D2D_RECT_F {
                    left: rect.left + left as f32,
                    right: rect.left + (left + cell) as f32,
                    ..rect
                };
                draw_button(context, &at, button, hover, scene, &px, &p)?;
            }
            Ok(())
        })
    }
}
