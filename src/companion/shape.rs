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
/// How far the root runs under the notch along that diagonal, so a frame that lands late shows a piece of the
/// old corner and never a gap.
const ROOT: f32 = 48.0;
/// The neck covers the notch's edge this far from the corner's middle, both ways.
const SEAM: f32 = 16.0;

/// The notch as it is painted now. Only its lower right corner matters; upwards it has no end.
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
    /// How far along the bottom and up the right side the creature's neck hides this edge.
    pub fn seam(&self) -> Point {
        let (x, y) = self.corner(0.0);
        (x - SEAM, y - SEAM)
    }
    /// The point `inset` DIPs inside the corner's arc, on its diagonal.
    pub fn corner(&self, inset: f32) -> Point {
        let reach = (self.radius - inset) * DIAGONAL;
        (
            self.right - self.radius + reach,
            self.bottom - self.radius + reach,
        )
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
    pub to: Point,
    /// 1, and down to 0 as it goes back in, so the corner does not jump.
    pub size: f32,
    pub home: Outline,
}

/// One eye: its size, the shares of its height a flat lid covers from above and below, the top lid's slant (above 0
/// it falls towards the nose), how far it is open (0 is a closed arc) and which way that arc bends (-1 up and happy,
/// 0 level, 1 down and asleep).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub w: f32,
    pub h: f32,
    pub dy: f32,
    pub top: f32,
    pub bottom: f32,
    pub slant: f32,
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
    /// The eyes' own opacity (the prayer mood's slow glow) and the whole creature's.
    pub glow: f32,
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

    /// It covers the corner of the notch it hangs from.
    pub fn joined(&self) -> bool {
        self.home().is_some() && self.grow > 0.6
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
        let mut grow = |(x, y): Point, r: f32| {
            area[0] = area[0].min(x - r);
            area[1] = area[1].min(y - r);
            area[2] = area[2].max(x + r);
            area[3] = area[3].max(y + r);
        };
        // The stretch and squash of the head, plus what the smooth joins add.
        grow(self.head, self.radius * 1.25 + 4.0);
        match self.body {
            Body::Hang {
                root, mid, home, ..
            } => {
                grow(root, 14.0);
                grow(mid, 12.0);
                if let Some(home) = home {
                    let (x, y) = home.corner(0.0);
                    let deep = ROOT * DIAGONAL;
                    grow((x - deep + 14.0, y - deep + 14.0), 14.0);
                    // The fillet runs a little along both of the notch's sides.
                    grow((x, y), 18.0);
                }
            }
            Body::Sit {
                x,
                floor,
                toe,
                width,
            } => {
                grow((x - toe - width + 9.0, floor - 8.5), 13.0);
                grow((x - toe * 0.4 + width - 8.0, floor - 6.5), 11.0);
            }
            Body::Air { belly, tail } => {
                grow((self.head.0 + belly.0, self.head.1 + belly.1), 13.0);
                grow((self.head.0 + tail.0, self.head.1 + tail.1), 5.0);
            }
        }
        for (_, hand) in self.arms.into_iter().flatten() {
            grow(hand, 5.0);
        }
        let drip = self.drip.map(|drip| {
            let (x, y) = drip.home.corner(0.0);
            let deep = ROOT * DIAGONAL;
            [
                (x - deep).min(drip.to.0 - 8.0),
                (y - deep).min(drip.to.1 - 8.0),
                (x + 18.0).max(drip.to.0 + 8.0),
                (y + 18.0).max(drip.to.1 + 8.0),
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
            best = best.min(eye.distance((u - side * self.spread, v - eye.dy), side));
        }
        (0.5 - best / px).clamp(0.0, 1.0)
    }
}

/// Below this an eye is an arc, not an opening.
const SHUT: f32 = 0.22;

impl Eye {
    fn distance(&self, (x, y): Point, side: f32) -> f32 {
        if self.open <= SHUT {
            // A quadratic curve, near enough as six straight pieces at this size.
            let bend = self.bend * 2.4 * (1.0 - self.open / SHUT);
            let at = |t: f32| {
                let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
                (3.1 * (c - a), -bend * 0.4 * (a + c) + bend * 1.3 * b)
            };
            return (0..6)
                .map(|i| {
                    cone(
                        (x, y),
                        at(i as f32 / 6.0),
                        at((i + 1) as f32 / 6.0),
                        1.25,
                        1.25,
                    )
                })
                .fold(f32::MAX, f32::min);
        }
        let (w, h) = (
            mix(self.w * 1.32, self.w, self.open),
            (self.h * self.open).max(1.8),
        );
        let r = w.min(h) / 2.0;
        let (qx, qy) = (x.abs() - w / 2.0 + r, y.abs() - h / 2.0 + r);
        let round = length((qx.max(0.0), qy.max(0.0))) + qx.max(qy).min(0.0) - r;
        // Flat lids with soft corners.
        let cut = |d: f32, lid: f32| -melt(-d, -lid, 1.8);
        let mut d = round;
        if self.top > 0.0 {
            d = cut(d, h * (self.top - 0.5) - y - self.slant * side * x);
        }
        if self.bottom > 0.0 {
            d = cut(d, y - h * (0.5 - self.bottom));
        }
        d
    }
}

/// The colours one frame is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub body: Rgba,
    pub eyes: Rgb,
    /// The light along the edge and its strength.
    pub rim: (Rgb, f32),
    /// High contrast: a solid line of one pixel instead of the soft rim.
    pub line: bool,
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
            rim: if p.ink.0 < 128 || p.sheen.is_some() {
                (p.ink, 0.22)
            } else {
                ((122, 138, 172), 0.25)
            },
            line: p.high_contrast.is_some(),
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
        let root = drip.home.corner(7.0);
        let field = |p| {
            melt(
                cone(p, root, drip.to, 8.0 * drip.size, 4.0 * drip.size),
                drip.home.distance(p),
                14.0 * drip.size,
            )
        };
        fill(part, scale, field, |p, d, i| {
            let pixel = &mut out[at(bounds, i)..][..4];
            surface(pixel, skin, Some(drip.home), &field, (p, d, px), look.alpha);
        });
    }
    if let Some(part) = body.and_then(|part| look.pixels(part, scale)) {
        let field = |p| look.distance(p);
        fill(part, scale, field, |p, d, i| {
            let pixel = &mut out[at(bounds, i)..][..4];
            let cover = surface(pixel, skin, home, &field, (p, d, px), look.alpha);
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
    alpha: f32,
) -> f32 {
    let cover = (0.5 - d / px).clamp(0.0, 1.0) * alpha;
    let away = away(home, p);
    let Some(clear) = skin.glass else {
        blend(pixel, shade(skin, d, px, away), skin.body.3, cover);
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
        let lit = smooth((d + 1.8) / 1.4) * mix(0.18, 0.75, facing * facing) * away;
        blend(pixel, skin.rim.0, lit, cover);
    }
    cover
}

fn at(bounds: Bounds, (x, y): (i32, i32)) -> usize {
    (((y - bounds.y) * bounds.width + x - bounds.x) * 4) as usize
}

/// 0 where the creature joins its home, 1 a little away from it.
fn away(home: Option<Outline>, p: Point) -> f32 {
    home.map_or(1.0, |home| {
        ((home.distance(p) - 3.0) / 12.0).clamp(0.0, 1.0)
    })
}

/// A breath of light along the edge, so it reads on a dark wallpaper.
fn shade(skin: &Skin, d: f32, px: f32, away: f32) -> Rgb {
    let Rgba(r, g, b, _) = skin.body;
    let (light, strength) = skin.rim;
    let t = if skin.line {
        f32::from(d > -px && away > 0.0)
    } else if d > -2.2 {
        smooth((d + 2.2) / 1.8) * away * strength
    } else {
        return (r, g, b);
    };
    let tone = |from: u8, to: u8| mix(f32::from(from), f32::from(to), t).round() as u8;
    let light = if skin.line { skin.eyes } else { light };
    (tone(r, light.0), tone(g, light.1), tone(b, light.2))
}

/// `color` at `alpha` times `cover` over one premultiplied BGRA pixel.
fn blend(pixel: &mut [u8], (r, g, b): Rgb, alpha: f32, cover: f32) {
    let a = alpha * cover;
    for (value, top) in pixel.iter_mut().zip([b, g, r, 255]) {
        *value = (f32::from(top) * a + f32::from(*value) * (1.0 - a)).round() as u8;
    }
}

/// Calls `paint` for every pixel of `part` that is not surely outside `field`. A block whose middle is further out
/// than its own size is skipped: no field here is steeper than 1.3.
fn fill(
    [left, top, right, bottom]: [i32; 4],
    scale: f32,
    field: impl Fn(Point) -> f32,
    mut paint: impl FnMut(Point, f32, (i32, i32)),
) {
    const BLOCK: i32 = 8;
    let px = 1.0 / scale;
    let reach = BLOCK as f32 * px * DIAGONAL * 1.3 + px;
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
                    if d < 0.5 * px {
                        paint(p, d, (x, y));
                    }
                }
            }
        }
    }
}
