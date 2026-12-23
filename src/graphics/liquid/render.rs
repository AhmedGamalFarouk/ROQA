//! Render the current desktop crop through rust-glass. A shared render target
//! keeps the device and pipelines alive across hover, resize and notch motion.
use super::{Lens, Profile};
use crate::icons::IconPixels;
use rust_glass::{
    App, Color, Context, Corner, FrameInfo, Glass, GlassShape, ImageId, Material,
    headless::Headless, rect,
};

const WIDTH: u32 = 768;
const HEIGHT: u32 = 448;

// Like iOS glass, show only the bent image (no straight-through copy that would
// ghost at the edge). Lift black to a faint milk and cap white for label contrast.
pub(super) fn glass_pixel([r, g, b, _]: [u8; 4]) -> [u8; 4] {
    const MILK: u8 = 14;
    const SPAN: u16 = (crate::theme::GLASS_PEAK - MILK) as u16;
    let transmit = |v: u8| MILK + (u16::from(v) * SPAN / 255) as u8;
    [transmit(b), transmit(g), transmit(r), 255]
}

// Frosted tint: the blurred desktop under a graphite wash, so white labels read
// without the shadow doing all the work. 45% of the backdrop comes through.
pub(super) fn frost_pixel([r, g, b, _]: [u8; 4]) -> [u8; 4] {
    const SEEN: u16 = 115;
    let wash = |v: u8, tint: u16| (u16::from(v) * SEEN / 255 + tint * (255 - SEEN) / 255) as u8;
    [wash(b, 27), wash(g, 23), wash(r, 21), 255]
}
pub(super) struct Renderer {
    gpu: Headless,
    image: Option<ImageId>,
}

impl Renderer {
    pub(super) fn new() -> Result<Self, String> {
        let mut gpu = Headless::new(WIDTH, HEIGHT, 1.0)?;
        gpu.set_half_resolution(false);
        Ok(Self { gpu, image: None })
    }

    pub(super) fn render(&mut self, lens: Lens, mut bgra: Vec<u8>) -> IconPixels {
        let w = lens.bounds.width as u32;
        let h = lens.bounds.height as u32;
        for pixel in bgra.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        if let Some(old) = self.image.take() {
            self.gpu.ctx.remove_image(old);
        }
        let image = self.gpu.ctx.add_image(w, h, bgra);
        self.image = Some(image);
        let scale = (WIDTH as f32 / w as f32)
            .min(HEIGHT as f32 / h as f32)
            .min(1.0);
        let width = (w as f32 * scale).round().max(1.0) as u32;
        let height = (h as f32 * scale).round().max(1.0) as u32;
        let mut scene = Scene {
            image,
            width,
            height,
            profile: lens.profile,
            reduction: scale,
            scale: scale * lens.dpi as f32 / 96.0,
            hover: lens.hover as f32 / 16.0,
            frost: lens.frost,
        };
        self.gpu.step(&mut scene, 1.0 / 30.0, &[]);
        let frame = self.gpu.pixels();
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in frame.chunks_exact(WIDTH as usize * 4).take(height as usize) {
            for &texel in row[..width as usize * 4].as_chunks::<4>().0 {
                pixels.extend_from_slice(&if lens.frost {
                    frost_pixel(texel)
                } else {
                    glass_pixel(texel)
                });
            }
        }
        IconPixels {
            width,
            height,
            pixels,
            mono: None,
        }
    }
}

struct Scene {
    image: ImageId,
    width: u32,
    height: u32,
    profile: Profile,
    reduction: f32,
    scale: f32,
    hover: f32,
    frost: bool,
}

impl App for Scene {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let panel = rect(0.0, 0.0, self.width as f32, self.height as f32);
        let mut paint = ctx.background();
        paint.image(
            panel,
            0.0,
            self.image,
            rect(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
        );
        // iOS-style clear glass: a sharp lens at the curved edge, almost no
        // frost, colour fringes and a specular rim that catches the light.
        let material = Material {
            depth: 20.0 * self.scale,
            refraction: (26.0 + self.hover * 6.0) * self.scale,
            outer_depth: 3.0 * self.scale,
            outer_refraction: 4.0 * self.scale,
            dispersion: 0.22,
            corner_dispersion: 0.4,
            blur: 0.8 * self.scale,
            magnify: 1.04 + self.hover * 0.03,
            light_range: (0.0, 1.0),
            saturation: 1.3,
            rim: 1.0,
            rim_width: 0.9 * self.scale,
            rim_base: 0.18,
            dark_edge: 0.0,
            light_spill: 0.3,
            inner_glow: 0.18,
            shadow: 0.0,
            ..Material::CLEAR
        };
        // Frosted: thick glass, a soft lens and a deep blur, like a frosted sheet.
        let frost = Material {
            depth: 22.0 * self.scale,
            refraction: (12.0 + self.hover * 4.0) * self.scale,
            outer_depth: 3.0 * self.scale,
            outer_refraction: 2.0 * self.scale,
            dispersion: 0.06,
            blur: 16.0 * self.scale,
            magnify: 1.0 + self.hover * 0.02,
            light_range: (0.0, 1.0),
            saturation: 1.5,
            rim: 0.7,
            rim_width: 0.9 * self.scale,
            rim_base: 0.3,
            dark_edge: 0.0,
            light_spill: 0.2,
            shadow: 0.0,
            ..Material::THICK
        };
        let material = if self.frost { frost } else { material };
        paint.glass(&lens_glass(self.profile, panel, self.reduction, material));
    }
}

/// Direct2D clips the final pixels. Give the optical model the same sides and
/// lower corners, with the upper corners hidden behind the screen edge.
fn lens_glass(profile: Profile, panel: rust_glass::Rect, scale: f32, material: Material) -> Glass {
    let surface = match profile {
        Profile::Rounded(radius) => {
            return Glass::new(panel, Corner::Circular(radius * scale), material);
        }
        Profile::Notch(surface) => surface,
    };
    // Extend the top past the screen edge. The only bottom bevel is
    // below the tabs, so no internal field can refract across the labels.
    let radius = surface.radius * scale;
    let ears = surface.ears as f32 * scale;
    let mut parts = Vec::with_capacity(2);
    parts.push(GlassShape::new(
        rect(
            ears,
            -radius,
            panel.width() - 2. * ears,
            panel.height() + radius,
        ),
        Corner::Circular(radius),
    ));
    // Fuse with an offscreen strip to bend light outwards into the concave ears.
    if ears > 0.0 {
        parts.push(GlassShape::new(
            rect(-ears, -ears, panel.width() + 2. * ears, ears),
            Corner::Circular(0.),
        ));
    }
    // At the diagonal the smooth union extends by fuse / 4 on each
    // axis. Match the quarter circle there (r - r / sqrt(2)).
    Glass::group(parts, material).fuse(4.0 * ears * (1.0 - std::f32::consts::FRAC_1_SQRT_2))
}

#[test]
fn frost_tints_graphite_and_keeps_white_below_the_peak() {
    assert_eq!(frost_pixel([0, 0, 0, 255]), [14, 12, 11, 255]);
    let [b, g, r, a] = frost_pixel([255; 4]);
    assert_eq!(a, 255);
    assert!(r.max(g).max(b) <= crate::theme::GLASS_PEAK && r > 100);
}

#[test]
fn glass_is_opaque_refraction_with_milky_black_and_capped_white() {
    assert_eq!(glass_pixel([0, 0, 0, 255]), [14, 14, 14, 255]);
    assert_eq!(glass_pixel([255; 4])[0], crate::theme::GLASS_PEAK);
    for value in 0..=255 {
        let [b, g, r, a] = glass_pixel([value, value, value, 255]);
        assert_eq!((a, b), (255, g));
        assert!(r <= crate::theme::GLASS_PEAK && u16::from(r) + 60 >= u16::from(value));
    }
}
