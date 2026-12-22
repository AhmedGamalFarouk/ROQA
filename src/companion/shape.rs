//! The creature's body: distance fields melted together by a smooth minimum, so it is the same substance as the
//! notch, and the rasteriser that turns one pose into premultiplied BGRA. Lengths are DIPs from the monitor's
//! top-left corner at the monitor's own scale; no Win32 here.
use crate::{
    layout::Bounds,
    motion::smooth,
    theme::{Palette, Rgb, Rgba, contrast},
};

pub type Point = (f32, f32);

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn length((x, y): Point) -> f32 {
    (x * x + y * y).sqrt()
}
pub fn between(a: Point, b: Point) -> Point {
    (b.0 - a.0, b.1 - a.1)
}

/// Half the square root of two: a corner's arc along its diagonal.
const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The shell is the logo's capsule at 42 x 27: the radius of its round ends, and from its middle to the middle of each.
pub const RADIUS: f32 = 13.5;
pub const HALF: f32 = 7.5;
/// The light edge around it, outside the shell.
const EDGE: f32 = 1.0;
/// Half the neck's width at rest: narrow enough to leave the shell's upper curve in sight.
const NECK: f32 = 6.0;
/// How far the creature is painted under the notch, so a frame that lands late shows a piece of the old notch and
/// never a gap.
const ROOT: f32 = 48.0;

/// The notch as it is painted now. Only its lower edge matters; upwards it has no end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub radius: f32,
}

impl Outline {
    pub fn distance(&self, (x, y): Point) -> f32 {
        let middle = (self.left + self.right) / 2.0;
        let qx = (x - middle).abs() - (self.right - self.left) / 2.0 + self.radius;
        let qy = y - self.bottom + self.radius;
        length((qx.max(0.0), qy.max(0.0))) + qx.max(qy).min(0.0) - self.radius
    }
    /// The part of the flat bottom edge a neck can hang from; its middle when the notch is too narrow for one.
    fn track(&self) -> (f32, f32) {
        let middle = (self.left + self.right) / 2.0;
        let inset = self.radius + NECK + 3.0;
        (
            (self.left + inset).min(middle),
            (self.right - inset).max(middle),
        )
    }
    /// The place `along` that part, 0 to 1, on a whole DIP: the shell's straight edges stay crisp.
    pub fn at(&self, along: f32) -> f32 {
        let (left, right) = self.track();
        mix(left, right, along).round()
    }
    pub fn along(&self, x: f32) -> f32 {
        let (left, right) = self.track();
        if right > left {
            ((x - left) / (right - left)).clamp(0.0, 1.0)
        } else {
            0.5
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    /// Hangs from the notch by a neck through `mid`; `thin` is 1 at rest and less while it stretches. `home` is
    /// the notch it melts into, `None` once that is off the screen.
    Hang {
        root: Point,
        mid: Point,
        thin: f32,
        home: Option<Outline>,
    },
    /// Sits on the dock, which is in front of its lower edge.
    Sit,
    /// In the hand or falling, with a tail of what is left of the neck.
    Air { tail: Point },
}

/// What is left on the notch after the neck snaps, or reaches out to a creature held near it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drip {
    pub root: Point,
    pub to: Point,
    /// 1, and down to 0 as it goes back in, so the edge does not jump.
    pub size: f32,
    pub home: Outline,
}

/// One eye: its size, the share of its height a flat lid covers from above, how far it is open (0 is a closed arc)
/// and which way that arc bends (-1 up and happy, 0 level, 1 down and asleep).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub top: f32,
    pub open: f32,
    pub bend: f32,
}

/// Everything one frame shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub head: Point,
    /// Wide and flat (0 is the logo's shape, below 0 is tall).
    pub squash: f32,
    /// The way it moves (cosine, sine) and how much that stretches the head.
    pub rush: (f32, f32, f32),
    /// 1, and less while it melts into its home.
    pub grow: f32,
    pub body: Body,
    pub drip: Option<Drip>,
    /// The middle between the eyes, the turn of the shell and the eyes in radians, each eye's distance from the middle,
    /// and the eyes.
    pub gaze: Point,
    pub turn: f32,
    pub spread: f32,
    pub eyes: [Eye; 2],
    /// The eyes' own opacity, how far the edge is lit in their colour (it needs you), and the whole creature's opacity.
    pub glow: f32,
    pub lit: f32,
    pub alpha: f32,
    /// Nothing is painted outside this area (left, top, right, bottom).
    pub area: [f32; 4],
}

fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// The distance to a tapered capsule from `a` (radius `ra`) to `b` (radius `rb`).
fn cone(p: Point, a: Point, b: Point, ra: f32, rb: f32) -> f32 {
    let (d, q) = (between(a, b), between(a, p));
    let square = d.0 * d.0 + d.1 * d.1;
    let t = if square > 0.0 {
        ((q.0 * d.0 + q.1 * d.1) / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    length((q.0 - d.0 * t, q.1 - d.1 * t)) - mix(ra, rb, t)
}

impl Look {
    fn shell(&self, p: Point) -> f32 {
        let turned = |(x, y): Point, cos: f32, sin: f32| (x * cos + y * sin, y * cos - x * sin);
        // Stretched the way it moves, then turned.
        let (cos, sin, stretch) = self.rush;
        let (along, across) = turned(between(self.head, p), cos, sin);
        let moved = turned(
            (along / (1.0 + stretch), across * (1.0 + stretch)),
            cos,
            -sin,
        );
        let (sin, cos) = self.turn.sin_cos();
        let (u, v) = turned(moved, cos, sin);
        let (u, v) = (u / (1.0 + self.squash * 0.5), v / (1.0 - self.squash));
        let end = (u.abs() - HALF * self.grow).max(0.0);
        (length((end, v)) - RADIUS * self.grow) * (1.0 - self.squash.max(0.0))
    }

    /// Signed distance to the creature (its home counts as part of it); negative inside.
    pub fn distance(&self, p: Point) -> f32 {
        let d = self.shell(p);
        match self.body {
            Body::Hang {
                root,
                mid,
                thin,
                home,
            } => {
                let neck = NECK * self.grow;
                let neck = cone(p, root, mid, neck, neck * thin).min(cone(
                    p,
                    mid,
                    self.head,
                    neck * thin,
                    neck * thin,
                ));
                // Tight at rest, so both shoulders of the shell show; soft like a drop once it stretches.
                let soft = mix(10.0, 3.0, thin);
                let d = melt(neck, d, soft);
                home.map_or(d, |home| melt(d, home.distance(p), soft))
            }
            Body::Sit => d,
            Body::Air { tail } if length(tail) > 1.0 => {
                let end = (self.head.0 + tail.0, self.head.1 + tail.1);
                melt(d, cone(p, self.head, end, 8.0, 2.0), 7.0)
            }
            Body::Air { .. } => d,
        }
    }

    /// The part of its notch's bottom edge it covers: no edge line runs across it.
    pub fn gap(&self) -> Option<(f32, f32)> {
        let Body::Hang {
            root,
            home: Some(home),
            ..
        } = self.body
        else {
            return None;
        };
        let covered = |x: &f32| self.distance((*x, home.bottom)) < -0.5;
        let end = |way: f32| {
            (0..32)
                .map(|i| root.0 + way * i as f32)
                .take_while(covered)
                .last()
        };
        end(-1.0).zip(end(1.0))
    }

    fn home(&self) -> Option<Outline> {
        match self.body {
            Body::Hang { home, .. } => home,
            Body::Sit | Body::Air { .. } => None,
        }
    }

    /// The parts of the screen that hold something, in DIPs: the body, and the drip when there is one.
    fn boxes(&self) -> [Option<[f32; 4]>; 2] {
        let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut grow = |(x, y): Point, across: f32, up: f32| {
            area[0] = area[0].min(x - across);
            area[1] = area[1].min(y - up);
            area[2] = area[2].max(x + across);
            area[3] = area[3].max(y + up);
        };
        // The stretch, squash and turn of the shell, plus what the smooth joins and the edge add.
        grow(self.head, (HALF + RADIUS) * 1.25 + 5.0, RADIUS * 1.25 + 7.0);
        // The neck's own width, its fillets on the notch and the edge.
        let side = NECK + 12.0;
        match self.body {
            Body::Hang {
                root, mid, home, ..
            } => {
                grow(root, side, side);
                grow(mid, side, side);
                if let Some(home) = home {
                    grow((root.0, home.bottom - ROOT / 2.0), side, ROOT / 2.0);
                }
            }
            Body::Sit => {}
            Body::Air { tail } => {
                grow((self.head.0 + tail.0, self.head.1 + tail.1), 6.0, 6.0);
            }
        }
        let drip = self.drip.map(|drip| {
            let (x, y) = (drip.root.0, drip.home.bottom);
            // It is thicker than the neck and joins more softly.
            let side = side + 6.0;
            [
                (x - side).min(drip.to.0 - 9.0),
                (y - ROOT).min(drip.to.1 - 9.0),
                (x + side).max(drip.to.0 + 9.0),
                (y + side).max(drip.to.1 + 9.0),
            ]
        });
        [Some(area), drip]
    }

    /// The window that holds the whole frame, in pixels from the monitor's corner; `None` when nothing shows.
    pub fn bounds(&self, scale: f32) -> Option<Bounds> {
        let parts = self.boxes().map(|part| self.pixels(part?, scale));
        parts
            .into_iter()
            .flatten()
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
            .map(|[left, top, right, bottom]| Bounds {
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            })
    }

    /// `part` cut to the allowed area, on whole pixels.
    fn pixels(&self, part: [f32; 4], scale: f32) -> Option<[i32; 4]> {
        let low = |i: usize| {
            ((part[i] * scale).floor() as i32).max((self.area[i] * scale).round() as i32)
        };
        let high =
            |i: usize| ((part[i] * scale).ceil() as i32).min((self.area[i] * scale).round() as i32);
        let cut = [low(0), low(1), high(2), high(3)];
        (cut[0] < cut[2] && cut[1] < cut[3]).then_some(cut)
    }

    /// How much of the pixel at `p` an eye covers, before the body's own edge; `px` is one pixel in DIPs.
    fn eye(&self, p: Point, px: f32) -> f32 {
        let (x, y) = between(self.gaze, p);
        if x.abs() > 14.0 || y.abs() > 14.0 {
            return 0.0;
        }
        let (sin, cos) = self.turn.sin_cos();
        let (u, v) = (x * cos + y * sin, y * cos - x * sin);
        let mut best = f32::MAX;
        for (eye, side) in self.eyes.iter().zip([-1.0, 1.0]) {
            best = best.min(eye.distance((u - side * self.spread, v - eye.dy)));
        }
        (0.5 - best / px).clamp(0.0, 1.0)
    }
}

/// Below this an eye is an arc, not an opening.
const SHUT: f32 = 0.22;

impl Eye {
    fn distance(&self, (x, y): Point) -> f32 {
        if self.open <= SHUT {
            // Half an ellipse, near enough as eight straight pieces at this size; level it is a short bar.
            let bend = self.bend * 4.0 * (1.0 - self.open / SHUT);
            let half = mix(2.25, 3.0, self.bend.abs());
            let at = |i: i32| {
                let (sin, cos) = (std::f32::consts::PI * i as f32 / 8.0).sin_cos();
                (-half * cos, bend * (0.85 * sin - 0.4))
            };
            return (0..8)
                .map(|i| cone((x, y), at(i), at(i + 1), 1.25, 1.25))
                .fold(f32::MAX, f32::min);
        }
        let (w, h) = (
            mix(self.w * 1.32, self.w, self.open),
            (self.h * self.open).max(1.8),
        );
        let r = w.min(h) / 2.0;
        let (qx, qy) = (x.abs() - w / 2.0 + r, y.abs() - h / 2.0 + r);
        let round = length((qx.max(0.0), qy.max(0.0))) + qx.max(qy).min(0.0) - r;
        if self.top > 0.0 {
            // A flat lid with soft corners.
            return -melt(-round, y - h * (self.top - 0.5), 1.8);
        }
        round
    }
}

/// The colours one frame is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub body: Rgba,
    pub eyes: Rgb,
    /// The line around it and its strength; none on glass, which lights its own rim.
    pub edge: (Rgb, f32),
    /// The light a glass rim catches.
    pub rim: Rgb,
    /// Glass themes: smoked glass that is this solid where it leaves its home and `body` in the head, behind the eyes.
    pub glass: Option<f32>,
}

impl Skin {
    pub fn new(p: &Palette) -> Self {
        let Rgba(r, g, b, _) = p.body;
        let body = (r, g, b);
        // Half-closed eyes are as readable as open ones: the lids cut them, they do not fade.
        let eyes = [p.accent, p.ink, p.on_ink]
            .into_iter()
            .find(|&eyes| contrast(eyes, body) >= 3.0)
            .unwrap_or(p.ink);
        Self {
            body: p.body,
            eyes,
            edge: if p.high_contrast.is_some() {
                (eyes, 1.0)
            } else if p.sheen.is_some() {
                (p.ink, 0.0)
            } else if p.ink.0 < 128 {
                (p.ink, 0.3)
            } else {
                // Over 3:1 on a dark app, and nearly gone on a light one.
                ((255, 233, 204), 0.5)
            },
            rim: p.ink,
            // About as clear as the lens of the notch it grows from.
            glass: p.sheen.map(|sheen| if sheen.frost { 0.55 } else { 0.25 }),
        }
    }
}

/// Paints `look` into `out` (premultiplied BGRA, top row first), a buffer of exactly `bounds`.
pub fn raster(look: &Look, scale: f32, skin: &Skin, bounds: Bounds, out: &mut [u8]) {
    out.fill(0);
    let px = 1.0 / scale;
    let [body, drip] = look.boxes();
    let home = look.home();
    if let Some(part) = drip.and_then(|part| look.pixels(part, scale))
        && let Some(drip) = look.drip
    {
        let field = |p| {
            melt(
                cone(p, drip.root, drip.to, 8.0 * drip.size, 4.0 * drip.size),
                drip.home.distance(p),
                14.0 * drip.size,
            )
        };
        fill(part, scale, field, |p, d, i| {
            let pixel = &mut out[at(bounds, i)..][..4];
            surface(
                pixel,
                skin,
                Some(drip.home),
                &field,
                (p, d, px),
                (look.alpha, 0.0),
            );
        });
    }
    if let Some(part) = body.and_then(|part| look.pixels(part, scale)) {
        let field = |p| look.distance(p);
        fill(part, scale, field, |p, d, i| {
            let pixel = &mut out[at(bounds, i)..][..4];
            let cover = surface(
                pixel,
                skin,
                home,
                &field,
                (p, d, px),
                (look.alpha, look.lit),
            );
            let eye = look.eye(p, px) * look.glow;
            if eye > 0.0 {
                blend(pixel, skin.eyes, 1.0, eye * cover);
            }
        });
    }
}

/// One pixel of the body, `d` DIPs from the edge of `field`; returns how much of the pixel it covers.
fn surface(
    pixel: &mut [u8],
    skin: &Skin,
    home: Option<Outline>,
    field: &impl Fn(Point) -> f32,
    (p, d, px): (Point, f32, f32),
    (alpha, lit): (f32, f32),
) -> f32 {
    let cover = (0.5 - d / px).clamp(0.0, 1.0) * alpha;
    let away = away(home, p);
    let line = (0.5 + d / px).min(0.5 + (EDGE - d) / px).clamp(0.0, 1.0) * alpha * away;
    let (light, strength) = skin.edge;
    blend(pixel, light, strength * (1.0 - lit), line);
    blend(pixel, skin.eyes, lit, line);
    let Some(clear) = skin.glass else {
        let Rgba(r, g, b, solid) = skin.body;
        blend(pixel, (r, g, b), solid, cover);
        return cover;
    };
    // Its home is glass too, and in front of it: behind that it would show as a dark patch.
    let cover = cover * home.map_or(1.0, |home| (0.5 + home.distance(p) / px).clamp(0.0, 1.0));
    let Rgba(r, g, b, solid) = skin.body;
    blend(pixel, (r, g, b), mix(clear, solid, away), cover);
    // Light catches the upper left and the lower right of the edge, as on the notch.
    if d > -1.8 {
        let e = 0.5;
        let slope = (
            field((p.0 + e, p.1)) - field((p.0 - e, p.1)),
            field((p.0, p.1 + e)) - field((p.0, p.1 - e)),
        );
        let facing = (slope.0 + slope.1) * DIAGONAL / length(slope).max(0.01);
        let shine = smooth((d + 1.8) / 1.4) * mix(0.18, 0.75, facing * facing) * away;
        blend(pixel, skin.rim, shine, cover);
    }
    cover
}

fn at(bounds: Bounds, (x, y): (i32, i32)) -> usize {
    (((y - bounds.y) * bounds.width + x - bounds.x) * 4) as usize
}

/// 0 where the creature joins its home, 1 a little away from it.
fn away(home: Option<Outline>, p: Point) -> f32 {
    home.map_or(1.0, |home| ((home.distance(p) - 1.0) / 6.0).clamp(0.0, 1.0))
}

/// `color` at `alpha` times `cover` over one premultiplied BGRA pixel.
fn blend(pixel: &mut [u8], (r, g, b): Rgb, alpha: f32, cover: f32) {
    let a = alpha * cover;
    for (value, top) in pixel.iter_mut().zip([b, g, r, 255]) {
        *value = (f32::from(top) * a + f32::from(*value) * (1.0 - a)).round() as u8;
    }
}

/// Calls `paint` for every pixel of `part` that is not surely outside `field` and its edge. A block whose middle is further out
/// than its own size is skipped: no field here is steeper than 1.3.
fn fill(
    [left, top, right, bottom]: [i32; 4],
    scale: f32,
    field: impl Fn(Point) -> f32,
    mut paint: impl FnMut(Point, f32, (i32, i32)),
) {
    const BLOCK: i32 = 8;
    let px = 1.0 / scale;
    let reach = BLOCK as f32 * px * DIAGONAL * 1.3 + px + EDGE;
    for by in (top..bottom).step_by(BLOCK as usize) {
        for bx in (left..right).step_by(BLOCK as usize) {
            let middle = BLOCK as f32 / 2.0;
            if field(((bx as f32 + middle) * px, (by as f32 + middle) * px)) > reach {
                continue;
            }
            for y in by..bottom.min(by + BLOCK) {
                for x in bx..right.min(bx + BLOCK) {
                    let p = ((x as f32 + 0.5) * px, (y as f32 + 0.5) * px);
                    let d = field(p);
                    if d < 0.5 * px + EDGE {
                        paint(p, d, (x, y));
                    }
                }
            }
        }
    }
}
