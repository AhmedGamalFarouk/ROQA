//! The tab row and the content above it share one silhouette and one optical profile.
use super::*;
use windows::Win32::Graphics::Direct2D::ID2D1Factory;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct NotchSurface {
    pub bounds: Bounds,
    pub radius: f32,
    pub ears: i32,
}

impl NotchSurface {
    pub fn new(body: layout::NotchBody, radius: f32) -> Self {
        Self {
            bounds: Bounds {
                x: body.left,
                y: 0,
                width: body.width,
                height: body.height,
            },
            radius,
            ears: body.ears,
        }
    }

    pub fn span(self) -> Bounds {
        Bounds {
            x: self.bounds.x - self.ears,
            width: self.bounds.width + 2 * self.ears,
            ..self.bounds
        }
    }

    pub fn outline(self, factory: &ID2D1Factory, origin: D2D_RECT_F) -> Result<ID2D1PathGeometry> {
        notch_outline(
            factory,
            &surface_rect(origin, self.bounds),
            self.radius,
            self.ears as f32,
        )
    }
}

/// Body with rounded bottom corners, plus concave quarter-circle ears flaring into the top edge.
fn notch_outline(
    factory: &ID2D1Factory,
    body: &D2D_RECT_F,
    radius: f32,
    ears: f32,
) -> Result<ID2D1PathGeometry> {
    let (left, top, right, bottom) = (body.left, body.top, body.right, body.bottom);
    let radius = radius
        .min(bottom - top - ears)
        .min((right - left) / 2.0)
        .max(0.0);
    let point = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let arc = |x: f32, y: f32, size: f32, clockwise: bool| D2D1_ARC_SEGMENT {
        point: point(x, y),
        size: D2D_SIZE_F {
            width: size,
            height: size,
        },
        rotationAngle: 0.0,
        sweepDirection: if clockwise {
            D2D1_SWEEP_DIRECTION_CLOCKWISE
        } else {
            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
        },
        arcSize: D2D1_ARC_SIZE_SMALL,
    };
    // SAFETY: the factory, geometry and sink are local COM objects; the sink is closed before use.
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(point(left - ears, top), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddArc(&arc(left, top + ears, ears, true));
        sink.AddLine(point(left, bottom - radius));
        sink.AddArc(&arc(left + radius, bottom, radius, false));
        sink.AddLine(point(right - radius, bottom));
        sink.AddArc(&arc(right, bottom - radius, radius, false));
        sink.AddLine(point(right, top + ears));
        sink.AddArc(&arc(right + ears, top, ears, true));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct2D::{
        D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory,
    };

    #[test]
    fn one_rim_follows_the_ears_and_rail_without_a_line_through_the_join() -> Result<()> {
        let body = layout::notch_body(440, 96, layout::NOTCH_EXPANDED);
        let tabs = layout::Rail {
            count: 6,
            active: 0,
            expansion: [0.; 7],
        };
        let surface = NotchSurface::new(body.with_tabs(96, 1., Some(tabs)), 40.);
        // SAFETY: the factory and its path are used only on this test thread.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let path = surface.outline(&factory, D2D_RECT_F::default())?;
            let inside = |x, y| {
                path.FillContainsPoint(Vector2 { X: x, Y: y }, None, 0.1)
                    .unwrap()
                    .as_bool()
            };
            assert!(inside(35., 1.) && inside(405., 1.));
            assert!(!inside(35., 12.) && !inside(405., 12.));
            assert!(inside(220., 155.) && inside(100., 140.) && !inside(42., 155.));
            let rim = |x, y| {
                path.StrokeContainsPoint(Vector2 { X: x, Y: y }, 1., None, None, 0.1)
                    .unwrap()
                    .as_bool()
            };
            assert!(!rim(220., 128.));
            assert!(!rim(100., 128.) && rim(220., 160.));
        }
        Ok(())
    }

    #[test]
    fn closed_glass_crop_includes_both_flares() {
        let body = layout::notch_body(440, 96, layout::NOTCH);
        let closed = NotchSurface::new(body, 15.);
        assert_eq!(
            closed.span(),
            Bounds {
                x: 135,
                y: 0,
                width: 170,
                height: 30
            }
        );
    }
}
