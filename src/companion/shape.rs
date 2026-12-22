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
/// The light edge around it, outside the shell.
const EDGE: f32 = 1.0;
/// The neck's and its fillets' reach to each side of where it hangs.
const SIDE: f32 = 30.0;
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
        let inset = self.radius + 14.0;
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
    /// Sits on the dock: the foot's x, the line it stands on, how far the toe slides, the foot's half width.
    Sit {
        x: f32,
        floor: f32,
        toe: f32,
        width: f32,
    },
    /// In the hand or falling: the belly trails behind the head, and a tail is what is left of the neck.
    Air { belly: Point, tail: Point },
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
    pub radius: f32,
    /// Wide and flat (0 is round).
    pub squash: f32,
    /// The way it moves (cosine, sine) and how much that stretches the head.
    pub rush: (f32, f32, f32),
    /// 1, and less while it melts into its home.
    pub grow: f32,
    pub body: Body,
    pub arms: Option<[(Point, Point); 2]>,
    pub drip: Option<Drip>,
    /// The middle between the eyes, their turn in radians, each eye's distance from the middle, and the eyes.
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
    fn head(&self, p: Point) -> f32 {
        let (cos, sin, stretch) = self.rush;
        let u = (p.0 - self.head.0) / (1.0 + self.squash);
        let v = (p.1 - self.head.1) / (1.0 - self.squash);
        let along = (u * cos + v * sin) / (1.0 + stretch);
        let across = (v * cos - u * sin) * (1.0 + stretch);
        (length((along, across)) - self.radius * self.grow) * (1.0 - self.squash)
    }

    /// Signed distance to the creature (its home counts as part of it); negative inside.
    pub fn distance(&self, p: Point) -> f32 {
        let g = self.grow;
        let mut d = self.head(p);
        match self.body {
            Body::Hang {
                root,
                mid,
                thin,
                home,
            } => {
                let neck = cone(p, root, mid, 10.0 * thin.sqrt() * g, 8.5 * thin * g).min(cone(
                    p,
                    mid,
                    self.head,
                    8.5 * thin * g,
                    (8.6 * thin + 1.5) * g,
                ));
                d = melt(neck, d, 9.0);
                if let Some(home) = home {
                    d = melt(d, home.distance(p), 15.0 * g);
                }
            }
            Body::Sit {
                x,
                floor,
                toe,
                width,
            } => {
                let foot = cone(
                    p,
                    (x - toe - width + 9.0, floor - 8.5),
                    (x - toe * 0.4 + width - 8.0, floor - 6.5),
                    9.5,
                    7.5,
                );
                let trunk = cone(p, (x - toe * 0.3, floor - 9.0), self.head, 8.5, 8.5);
                d = melt(melt(d, foot, 13.0), trunk, 8.0);
                d = self.reach(p, d);
                return d.max(p.1 - floor - 6.0);
            }
            Body::Air { belly, tail } => {
                let at = (self.head.0 + belly.0, self.head.1 + belly.1);
                d = melt(d, length(between(at, p)) - 9.5, 10.0);
                if length(tail) > 1.0 {
                    let end = (self.head.0 + tail.0, self.head.1 + tail.1);
                    d = melt(d, cone(p, self.head, end, 8.0, 2.0), 7.0);
                }
                d = self.reach(p, d);
            }
        }
        d
    }

    fn reach(&self, p: Point, d: f32) -> f32 {
        self.arms.map_or(d, |arms| {
            let [left, right] = arms.map(|(from, to)| cone(p, from, to, 2.4, 3.5));
            melt(d, left.min(right), 4.0)
        })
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
            Body::Sit { .. } | Body::Air { .. } => None,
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
        // The stretch and squash of the head, plus what the smooth joins and the edge add.
        let r = self.radius * 1.25 + 5.0;
        grow(self.head, r, r);
        match self.body {
            Body::Hang {
                root, mid, home, ..
            } => {
                grow(root, SIDE, SIDE);
                grow(mid, 14.0, 14.0);
                if let Some(home) = home {
                    grow((root.0, home.bottom - ROOT / 2.0), SIDE, ROOT / 2.0);
                    // The head is close enough to the edge to have a fillet of its own.
                    grow((self.head.0, home.bottom), SIDE, 4.0);
                }
            }
            Body::Sit {
                x,
                floor,
                toe,
                width,
            } => {
                grow((x - toe - width + 9.0, floor - 8.5), 14.0, 14.0);
                grow((x - toe * 0.4 + width - 8.0, floor - 6.5), 12.0, 12.0);
            }
            Body::Air { belly, tail } => {
                grow((self.head.0 + belly.0, self.head.1 + belly.1), 14.0, 14.0);
                grow((self.head.0 + tail.0, self.head.1 + tail.1), 6.0, 6.0);
            }
        }
        for (_, hand) in self.arms.into_iter().flatten() {
            grow(hand, 6.0, 6.0);
        }
        let drip = self.drip.map(|drip| {
            let (x, y) = (drip.root.0, drip.home.bottom);
            [
                (x - SIDE - 6.0).min(drip.to.0 - 9.0),
                (y - ROOT).min(drip.to.1 - 9.0),
                (x + SIDE + 6.0).max(drip.to.0 + 9.0),
                (y + SIDE + 6.0).max(drip.to.1 + 9.0),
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
