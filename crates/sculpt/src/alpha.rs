//! Alphas (decision 0308): greyscale pictures a sculpting brush stamps or
//! drags. White works fully, black not at all, and the greys in between
//! partly, so a dab of Draw with the Stones alpha raises stones instead of
//! a round lump.
//!
//! An [`Alpha`] keeps one byte a pixel, row by row from the top, at most
//! [`MAX_ALPHA_SIDE`] pixels across or down. The crate never reads image
//! files: whoever brings an alpha in (`fileio`) decodes it and hands over
//! the bytes. A set is made in code ([`Made`], [`made`]), so the app has
//! alphas to try from the start without any pictures to keep.
//!
//! A dab lays its alpha flat on the plane under the brush ([`DabAlpha`]),
//! the picture's top turned towards a way the interface gives (the view's
//! up, the stroke's way, or the way a stamp was dragged), and the live
//! sculpt scales each point's move by the alpha under it.

use glam::{Quat, Vec2, Vec3};
use std::sync::{Arc, Once, OnceLock};
use words::text;

/// The widest or tallest an alpha is kept, in pixels: bigger pictures are
/// made smaller when brought in.
pub const MAX_ALPHA_SIDE: u32 = 1024;

/// The most characters an alpha's name keeps.
pub const MAX_ALPHA_NAME: usize = 80;

/// The side of the alphas made in code, in pixels.
pub const MADE_SIDE: u32 = 256;

/// A greyscale picture a brush stamps or drags.
#[derive(Clone)]
pub struct Alpha {
    width: u32,
    height: u32,
    values: Arc<Vec<u8>>,
    name: String,
    key: u64,
    made: Option<Made>,
}

impl std::fmt::Debug for Alpha {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Alpha")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("name", &self.name)
            .field("made", &self.made)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Alpha {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.width == other.width
            && self.height == other.height
            && self.name == other.name
            && self.made == other.made
            && (Arc::ptr_eq(&self.values, &other.values) || self.values == other.values)
    }
}

impl Alpha {
    /// An alpha `width` × `height` pixels from one byte a pixel `values`
    /// (0 black … 255 white, row by row from the top) named `name` (cut
    /// to [`MAX_ALPHA_NAME`] characters); or why it can't be one.
    pub fn new(width: u32, height: u32, values: Vec<u8>, name: &str) -> Result<Self, &'static str> {
        if width == 0 || height == 0 || width > MAX_ALPHA_SIDE || height > MAX_ALPHA_SIDE {
            return Err(text!(
                "an alpha is bigger than the app keeps, or has no pixels"
            ));
        }
        if values.len() != width as usize * height as usize {
            return Err(text!("an alpha has the wrong number of pixels"));
        }
        if values.iter().all(|v| *v == 0) {
            return Err(text!(
                "an alpha is black everywhere, so a brush would do nothing with it"
            ));
        }
        let key = sum(width, height, &values);
        Ok(Self {
            width,
            height,
            values: Arc::new(values),
            name: name.chars().take(MAX_ALPHA_NAME).collect(),
            key,
            made: None,
        })
    }

    /// Pixels across.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Pixels down.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Its pixels, one byte each, row by row from the top.
    pub fn values(&self) -> &[u8] {
        &self.values
    }

    /// Its name: the file it came from, or the made alpha's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A number that changes when its pixels do, for keeping pictures of
    /// it and for telling it by: the same on every computer and in every
    /// version of the app, as brushes kept with a picture name it so.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Which alpha made in code it is, if it is one.
    pub fn made(&self) -> Option<Made> {
        self.made
    }

    /// Roughly how many bytes it holds.
    pub fn memory_size(&self) -> usize {
        self.values.len() + self.name.len() + std::mem::size_of::<Self>()
    }

    /// The alpha at `x`, `y`, each −1 to 1 across the square the picture
    /// is centred in (`y` up: 1 is the picture's top), 0 to 1, blended
    /// between pixels; 0 outside the picture.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        if !(x.is_finite() && y.is_finite()) || x.abs() > 1.0 || y.abs() > 1.0 {
            return 0.0;
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let side = w.max(h);
        // Pixel centres at whole numbers plus a half.
        let px = (x + 1.0) * 0.5 * side - (side - w) * 0.5 - 0.5;
        let py = (1.0 - y) * 0.5 * side - (side - h) * 0.5 - 0.5;
        if px < -0.5 || py < -0.5 || px > w - 0.5 || py > h - 0.5 {
            return 0.0;
        }
        let px = px.clamp(0.0, w - 1.0);
        let py = py.clamp(0.0, h - 1.0);
        let (x0, y0) = (px.floor() as u32, py.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (tx, ty) = (px - x0 as f32, py - y0 as f32);
        let v = |x: u32, y: u32| f32::from(self.values[(y * self.width + x) as usize]) / 255.0;
        let top = v(x0, y0) * (1.0 - tx) + v(x1, y0) * tx;
        let bottom = v(x0, y1) * (1.0 - tx) + v(x1, y1) * tx;
        top * (1.0 - ty) + bottom * ty
    }
}

/// A steady sum of a picture's size and pixels, taken eight at a time.
fn sum(width: u32, height: u32, values: &[u8]) -> u64 {
    let mut sum = 0xCBF2_9CE4_8422_2325u64;
    let mut add = |v: u64| {
        sum = (sum ^ v).wrapping_mul(0x0000_0100_0000_01B3);
        sum ^= sum >> 32;
    };
    add((u64::from(width) << 32) | u64::from(height));
    for part in values.chunks(8) {
        add(part.iter().fold(0, |v, b| (v << 8) | u64::from(*b)));
    }
    sum
}

/// An alpha laid on a dab: the picture, and which way its top points.
#[derive(Debug, Clone, Copy)]
pub struct DabAlpha<'a> {
    /// The picture.
    pub alpha: &'a Alpha,
    /// Which way the picture's top points, in the object's own space
    /// (laid on the plane under the brush): the view's up for a fixed
    /// alpha, the way a stamp was dragged.
    pub up: Vec3,
    /// The picture turned this far further round the plane's facing, in
    /// radians (anticlockwise seen from the front).
    pub angle: f32,
    /// Whether the picture's top follows the stroke's way instead of
    /// `up` (once the stroke has moved).
    pub follow: bool,
}

/// How a dab's alpha lies on the plane under the brush.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Laid<'a> {
    alpha: &'a Alpha,
    centre: Vec3,
    up: Vec3,
    right: Vec3,
    radius: f32,
}

impl<'a> Laid<'a> {
    /// `alpha` laid on a dab at `centre` of `radius` whose plane faces
    /// `normal`; `way` is the stroke's way since its last dab, if any.
    pub(crate) fn new(
        alpha: &DabAlpha<'a>,
        centre: Vec3,
        radius: f32,
        normal: Vec3,
        way: Option<Vec3>,
    ) -> Self {
        let on_plane = |v: Vec3| (v - normal * v.dot(normal)).try_normalize();
        let followed = way.filter(|_| alpha.follow).and_then(on_plane);
        let up = followed
            .or_else(|| on_plane(alpha.up))
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        let turn = if alpha.angle.is_finite() {
            alpha.angle
        } else {
            0.0
        };
        let up = (Quat::from_axis_angle(normal, turn) * up).normalize_or(up);
        let right = up
            .cross(normal)
            .normalize_or(normal.any_orthonormal_vector());
        Self {
            alpha: alpha.alpha,
            centre,
            up,
            right,
            radius: radius.max(1e-12),
        }
    }

    /// The same alpha turned over left to right: a reflected dab's
    /// (symmetry), so the picture lands as the mirror image.
    pub(crate) fn mirrored(self) -> Self {
        Self {
            right: -self.right,
            ..self
        }
    }

    /// The alpha under the point `p`.
    pub(crate) fn at(&self, p: Vec3) -> f32 {
        let d = p - self.centre;
        self.alpha.at(
            d.dot(self.right) / self.radius,
            d.dot(self.up) / self.radius,
        )
    }
}

/// The alphas made in code: the textures stylised sculpts use most, and
/// the shapes hand-painted textures do (decision 0349). Sculpt mode's
/// brushes and the paint brush's tips share them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Made {
    /// Rounded stones packed together, with grooves between.
    Stones,
    /// Long grooves running up and down, like tree bark.
    Bark,
    /// Rows of overlapping rounded scales.
    Scales,
    /// A seam of short slanted stitches.
    Stitches,
    /// Round rivet heads in a grid.
    Rivets,
    /// Thin cracks branching across.
    Cracks,
    /// Rows of half-round ridges, like roof tiles or shell edges.
    Scallops,
    /// One leaf with its veins, its point at the top.
    Leaf,
    /// One sharp-cornered chip.
    Chip,
    /// One rivet's head, a glint on it.
    Rivet,
    /// One crack with branches, running up.
    Crack,
    /// A tuft of grass, its blades fanning out upwards.
    Grass,
    /// A band of woven cloth two threads deep: a stroke with one every
    /// quarter of its width is a strip of cloth.
    Weave,
    /// A splash of paint with drops round it.
    Splatter,
    /// Many small dots, thinning out towards the rim.
    Stipple,
}

impl Made {
    /// Every one, in Sculpt mode's shelf's order.
    pub const ALL: [Self; 15] = [
        Self::Stones,
        Self::Bark,
        Self::Scales,
        Self::Stitches,
        Self::Rivets,
        Self::Cracks,
        Self::Scallops,
        Self::Leaf,
        Self::Chip,
        Self::Rivet,
        Self::Crack,
        Self::Grass,
        Self::Weave,
        Self::Splatter,
        Self::Stipple,
    ];

    /// Every one, in the order Paint mode's shelf shows them: those made for
    /// painting first.
    pub const FOR_PAINTING: [Self; 15] = [
        Self::Leaf,
        Self::Grass,
        Self::Chip,
        Self::Crack,
        Self::Rivet,
        Self::Weave,
        Self::Splatter,
        Self::Stipple,
        Self::Stones,
        Self::Bark,
        Self::Scales,
        Self::Stitches,
        Self::Rivets,
        Self::Cracks,
        Self::Scallops,
    ];

    /// Its number where a kept brush names it: its place in [`Self::ALL`].
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0) as u8
    }

    /// The one numbered `index`, if there is one.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Its name (English: the key of its translation).
    pub fn name(self) -> &'static str {
        match self {
            Self::Stones => text!("Stones"),
            Self::Bark => text!("Bark"),
            Self::Scales => text!("Scales"),
            Self::Stitches => text!("Stitches"),
            Self::Rivets => text!("Rivets"),
            Self::Cracks => text!("Cracks"),
            Self::Scallops => text!("Scallops"),
            Self::Leaf => text!("Leaf"),
            Self::Chip => text!("Chip"),
            Self::Rivet => text!("Rivet"),
            Self::Crack => text!("Crack"),
            Self::Grass => text!("Grass"),
            Self::Weave => text!("Weave"),
            Self::Splatter => text!("Splatter"),
            Self::Stipple => text!("Stipple"),
        }
    }

    /// What it's good for, in plain words (English: the key of its
    /// translation).
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Stones => {
                text!("Rounded stones with grooves between: cobbles, rocky ground, castle walls")
            }
            Self::Bark => text!("Long wavy grooves: tree bark, wood grain, stringy muscle"),
            Self::Scales => text!("Overlapping rounded scales: dragons, fish, armour"),
            Self::Stitches => {
                text!("A seam of slanted stitches: leather, cloth, patched creatures")
            }
            Self::Rivets => text!("Round rivet heads in rows: metal plates, armour, chests"),
            Self::Cracks => text!(
                "Thin branching cracks: hold Ctrl to dig them into stone, dry earth or old wood"
            ),
            Self::Scallops => text!("Rows of half-round ridges: roof tiles, shells, feathers"),
            Self::Leaf => text!("One leaf: trees, hedges, ivy, a forest floor"),
            Self::Chip => text!("One sharp chip: worn paint, broken stone edges, gravel"),
            Self::Rivet => text!("One rivet's head: a row of them along a plate or a strap"),
            Self::Crack => text!("One crack with branches: old wood, plaster, dry earth"),
            Self::Grass => text!("A tuft of grass: meadows, moss edges, fur"),
            Self::Weave => {
                text!("A band of woven cloth, for strokes with 25% spacing: straps, sacks, hems")
            }
            Self::Splatter => text!("A splash with drops round it: mud, blood, spilt paint"),
            Self::Stipple => text!("Many small dots: rough stone, rust, skin, soft shading"),
        }
    }

    /// Its value, 0 to 1, at `x`, `y` (each −1 to 1, `y` up).
    fn value(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Stones => {
                let (f1, f2) = cells(x * 2.5, y * 2.5, 11);
                // Flat-topped stones that round off into the grooves.
                smoothstep(0.0, 0.35, f2 - f1) * (1.0 - 0.25 * f1)
            }
            Self::Bark => {
                let wave = (y * 3.0 + noise(x * 2.0, y * 1.5, 5) * 2.0).sin() * 0.12;
                let ridges = ((x + wave) * 6.0 * std::f32::consts::PI).sin();
                let grain = noise(x * 6.0, y * 1.2, 9) * 0.35;
                smoothstep(-0.35, 0.85, ridges + grain)
            }
            Self::Scales => {
                // Rows from the top down, each row under the one above,
                // so each scale shows as a rounded lump.
                let (across, down) = (0.4, 0.26);
                let row = ((1.0 - y) / down).floor() as i32;
                let mut best = 0.0f32;
                for r in (row - 1..=row + 2).rev() {
                    let shift = if r.rem_euclid(2) == 1 {
                        across * 0.5
                    } else {
                        0.0
                    };
                    let cy = 1.0 - r as f32 * down;
                    let cx = ((x - shift) / across).round() * across + shift;
                    let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / (across * 0.62);
                    if d < 1.0 {
                        best = (1.0 - d * d).sqrt();
                    }
                }
                best
            }
            Self::Stitches => {
                // Slanted dashes across a seam running up the middle.
                let period = 0.25;
                let p = Vec2::new(x, y - (y / period).round() * period);
                let (a, b) = (Vec2::new(-0.3, -0.08), Vec2::new(0.3, 0.08));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                let d = p.distance(a + (b - a) * t);
                1.0 - smoothstep(0.02, 0.07, d)
            }
            Self::Rivets => {
                let size = 0.5;
                let (cx, cy) = ((x / size).round() * size, (y / size).round() * size);
                let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / (size * 0.3);
                if d < 1.0 { (1.0 - d * d).sqrt() } else { 0.0 }
            }
            Self::Cracks => {
                let (f1, f2) = cells(x * 1.8, y * 1.8, 23);
                let wobble = noise(x * 8.0, y * 8.0, 3) * 0.04;
                1.0 - smoothstep(0.0, 0.07, f2 - f1 + wobble)
            }
            Self::Scallops => {
                let size = 0.5;
                let row = ((1.0 - y) / (size * 0.5)).floor();
                let shift = if (row as i32).rem_euclid(2) == 1 {
                    size * 0.5
                } else {
                    0.0
                };
                let cy = 1.0 - row * size * 0.5;
                let cx = ((x - shift) / size).round() * size + shift;
                let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / (size * 0.5);
                // A ridge rising towards each scallop's rounded rim.
                if d < 1.0 {
                    smoothstep(0.2, 0.95, d) * (1.0 - smoothstep(0.95, 1.0, d))
                } else {
                    0.0
                }
            }
            Self::Leaf => leaf(x, y),
            Self::Chip => chip(x, y),
            Self::Rivet => rivet(x, y),
            Self::Crack => crack(x, y),
            Self::Grass => grass(x, y),
            Self::Weave => weave(x, y),
            Self::Splatter => splatter(x, y),
            Self::Stipple => stipple(x, y),
        }
    }
}

/// Full inside a shape and nothing outside it, `off` being how far outside
/// its edge a place is (inside: less than 0), softly over a pixel or so.
fn inside(off: f32) -> f32 {
    const SOFT: f32 = 1.2 / MADE_SIDE as f32;
    1.0 - smoothstep(-SOFT, SOFT, off)
}

/// How far `p` lies from the line from `a` to `b`, and how far along it, 0
/// to 1.
fn from_line(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let way = b - a;
    let t = ((p - a).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (p.distance(a + way * t), t)
}

fn leaf(x: f32, y: f32) -> f32 {
    // From the stalk's end to the point.
    let t = (y + 0.62) / 1.56;
    let bend = 0.07 * (t * 2.6).sin();
    let x = x - bend;
    let blade = if (0.0..=1.0).contains(&t) {
        // Widest a third of the way up, drawn out to a point.
        let half = 0.46
            * (std::f32::consts::PI * t.powf(0.72))
                .sin()
                .max(0.0)
                .powf(0.85);
        inside(x.abs() - half)
    } else {
        0.0
    };
    let stalk = if (-0.94..=-0.5).contains(&y) {
        inside(x.abs() - 0.035)
    } else {
        0.0
    };
    // The veins let what is under them show a little.
    let middle = 1.0 - smoothstep(0.012, 0.04, x.abs() + 0.012 * t);
    let run = (y - x.abs() * 0.75 + 0.62) / 0.24;
    let side = (run - run.round()).abs() * 0.24;
    let sides = (1.0 - smoothstep(0.008, 0.028, side)) * smoothstep(0.03, 0.08, x.abs());
    blade.max(stalk) * (1.0 - 0.45 * middle.max(sides * 0.75) * blade)
}

fn chip(x: f32, y: f32) -> f32 {
    // Flat cuts at uneven angles, one corner knocked in.
    let wobble = noise(x * 5.0, y * 5.0, 31) * 0.025 + noise(x * 14.0, y * 14.0, 32) * 0.012;
    let p = Vec2::new(x, y);
    let cuts = [
        (0.35f32, 0.74f32),
        (1.35, 0.55),
        (2.5, 0.78),
        (3.5, 0.6),
        (4.4, 0.72),
        (5.45, 0.5),
    ];
    let off = cuts
        .iter()
        .map(|(angle, far)| p.dot(Vec2::from_angle(*angle)) - far)
        .fold(f32::MIN, f32::max);
    let notch = 0.2 - p.distance(Vec2::new(-0.72, 0.42));
    inside(off.max(notch) + wobble)
}

fn rivet(x: f32, y: f32) -> f32 {
    let d = Vec2::new(x, y).length();
    // A head lit from the upper left: whole paint where the light falls,
    // thinner round the other side, so what lies under it shades it.
    let from_light = Vec2::new(x + 0.28, y - 0.32).length();
    let light = 1.0 - 0.62 * smoothstep(0.12, 1.15, from_light);
    let head = inside(d - 0.74) * light;
    // And the rim of its seat, a thin line of shade between them.
    let ring = inside((d - 0.88).abs() - 0.055);
    head.max(ring * 0.3)
}

/// The corners of a crack's line from `from`, `steps` of `step` long,
/// setting off at `angle`.
fn crack_line(from: Vec2, angle: f32, (steps, step): (i32, f32), seed: u32) -> Vec<Vec2> {
    let (mut at, mut angle) = (from, angle);
    let mut out = vec![at];
    for i in 0..steps {
        let turn = (hash(i, 7, seed) - 0.5) * 1.5;
        at += Vec2::from_angle(angle + turn) * step * (0.7 + 0.6 * hash(i, 9, seed));
        angle += turn * 0.15;
        out.push(at);
    }
    out
}

/// How far `p` lies outside a crack along `line`, `wide` where it begins and
/// drawn out to its end.
fn off_crack(p: Vec2, line: &[Vec2], wide: f32) -> f32 {
    let parts = (line.len() - 1) as f32;
    line.windows(2)
        .enumerate()
        .map(|(i, ends)| {
            let (far, t) = from_line(p, ends[0], ends[1]);
            far - wide * (1.0 - (i as f32 + t) / parts * 0.85)
        })
        .fold(f32::MAX, f32::min)
}

fn crack(x: f32, y: f32) -> f32 {
    let p = Vec2::new(x, y);
    let up = std::f32::consts::FRAC_PI_2;
    let trunk = crack_line(Vec2::new(0.03, -0.92), up, (9, 0.21), 41);
    // Each branch sets off from a corner of the one it leaves.
    let right = crack_line(trunk[2], up - 0.95, (5, 0.17), 43);
    let left = crack_line(trunk[4], up + 1.0, (5, 0.16), 44);
    let twig = crack_line(right[2], up - 0.1, (3, 0.13), 47);
    let off = off_crack(p, &trunk, 0.055)
        .min(off_crack(p, &right, 0.036))
        .min(off_crack(p, &left, 0.034))
        .min(off_crack(p, &twig, 0.02));
    inside(off)
}

fn grass(x: f32, y: f32) -> f32 {
    let p = Vec2::new(x, y);
    let mut most = 0.0f32;
    for i in 0..9 {
        let of = |k: i32| hash(i, k, 53);
        let lean = (i as f32 - 4.0) / 4.0;
        let from = Vec2::new(lean * 0.16 + (of(1) - 0.5) * 0.06, -0.93);
        let tall = 1.15 + 0.68 * of(2) - 0.35 * lean.abs();
        let over = lean * 0.62 + (of(3) - 0.5) * 0.3;
        // Each blade a bend, drawn out to a point.
        let mut last = from;
        let mut off = f32::MAX;
        const PARTS: i32 = 10;
        for n in 1..=PARTS {
            let t = n as f32 / PARTS as f32;
            let to = from + Vec2::new(over * t * t, tall * (t - 0.12 * t * t * lean.abs()));
            let (far, along) = from_line(p, last, to);
            let gone = (n as f32 - 1.0 + along) / PARTS as f32;
            // Thin where it leaves the ground, and at its point.
            let wide = 0.066 * (1.0 - gone).powf(0.7) * (0.35 + 0.65 * (gone * 3.0).min(1.0));
            off = off.min(far - wide);
            last = to;
        }
        // Each a little stronger or weaker, so they stay apart.
        most = most.max(inside(off) * (0.7 + 0.3 * of(4)));
    }
    most
}

/// How far up and down the weave's band reaches: two threads.
const BAND: f32 = 0.25;

fn weave(x: f32, y: f32) -> f32 {
    if y.abs() < BAND { threads(x, y) } else { 0.0 }
}

/// Woven threads all over.
fn threads(x: f32, y: f32) -> f32 {
    // As many threads each way as go into the square evenly.
    const THREADS: f32 = 8.0;
    let (u, v) = ((x + 1.0) * 0.5 * THREADS, (y + 1.0) * 0.5 * THREADS);
    let (i, j) = (u.floor(), v.floor());
    let (a, b) = (u - i - 0.5, v - j - 0.5);
    let upright = (i as i32 + j as i32).rem_euclid(2) == 0;
    let (across, along) = if upright { (a, b) } else { (b, a) };
    // Round across, dipping under at its ends, with a gap beside it.
    let round = 1.0 - (across * 2.0).powi(2) * 0.55;
    let dips = 1.0 - (along * 2.0).powi(4) * 0.5;
    let gap = 1.0 - smoothstep(0.36, 0.47, across.abs());
    let tone = if upright { 1.0 } else { 0.72 };
    round * dips * gap * tone
}

fn splatter(x: f32, y: f32) -> f32 {
    /// Where the drop landed, and which way it was thrown.
    const DROP: Vec2 = Vec2::new(-0.24, -0.16);
    const THROWN: f32 = 0.55;
    let p = Vec2::new(x, y) - DROP;
    // One uneven drop, its rim in a few long waves (short ones look like
    // toes), drawn out the way it was thrown.
    let angle = p.to_angle();
    let rim = 0.225
        + 0.045 * (angle - THROWN).cos()
        + 0.026 * (angle * 2.0 + 0.9).sin()
        + 0.017 * (angle * 3.0 + 2.4).sin()
        + 0.007 * (angle * 5.0 + 0.4).sin();
    let mut off = p.length() - rim;
    // Thin streaks out of it to that side, each drawn out to nothing.
    for (turn, long, wide) in [
        (-0.44, 0.46, 0.016),
        (-0.12, 0.92, 0.026),
        (0.03, 0.55, 0.014),
        (0.36, 0.66, 0.019),
    ] {
        let way = Vec2::from_angle(THROWN + turn);
        let along = p.dot(way);
        let t = (along / long).clamp(0.0, 1.0);
        let nearest = way * (t * long);
        let streak = p.distance(nearest) - wide * (1.0 - t).powf(0.7) - 0.003;
        // Run together with the drop where they leave it.
        let near = (0.5 + 0.5 * (off - streak) / 0.035).clamp(0.0, 1.0);
        off = off + (streak - off) * near - 0.035 * near * (1.0 - near);
    }
    // Specks further out, most to that side, a few big and many tiny.
    for i in 0..110 {
        let of = |k: i32| hash(i, k, 61);
        let turn = 2.0 * of(1) - 1.0;
        let way = Vec2::from_angle(THROWN + turn * turn.abs().sqrt() * std::f32::consts::PI);
        let aside = turn.abs();
        let far = 0.32 + (0.9 - 0.45 * aside) * of(2);
        let size = 0.005 + 0.045 * of(3).powi(11) + 0.008 * of(4).powi(2);
        // (None is cut off at the picture's edge.)
        if (way * far + DROP).abs().max_element() > 0.9 {
            continue;
        }
        let d = p - way * far;
        // Longer the way it flew, each by its own share.
        let long = 1.0 + 1.6 * of(5) * (1.0 - aside);
        off = off.min(Vec2::new(d.dot(way) / long, d.perp_dot(way)).length() - size);
    }
    inside(off)
}

fn stipple(x: f32, y: f32) -> f32 {
    const ACROSS: f32 = 15.0;
    let p = Vec2::new(x, y) * ACROSS * 0.5;
    let (i, j) = (p.x.floor() as i32, p.y.floor() as i32);
    let mut most = 0.0f32;
    for b in j - 1..=j + 1 {
        for a in i - 1..=i + 1 {
            let of = |k: u32| hash(a, b, 71 + k);
            let at = Vec2::new(a as f32 + 0.2 + 0.6 * of(0), b as f32 + 0.2 + 0.6 * of(1));
            let out = at.length() / (ACROSS * 0.5);
            // Fewer and smaller towards the rim.
            if out > 0.94 || of(2) < out * out * 0.85 {
                continue;
            }
            let size = (0.16 + 0.24 * of(3)) * (1.0 - 0.35 * out);
            let off = (p.distance(at) - size) / (ACROSS * 0.5);
            most = most.max(inside(off) * (0.6 + 0.4 * of(4)));
        }
    }
    most
}

/// The alpha made in code `kind`: made once, then shared.
pub fn made(kind: Made) -> Arc<Alpha> {
    static MADE: [OnceLock<Arc<Alpha>>; Made::ALL.len()] =
        [const { OnceLock::new() }; Made::ALL.len()];
    let i = Made::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    Arc::clone(MADE[i].get_or_init(|| Arc::new(make(kind))))
}

/// Begins to make all of them on a thread of its own, once: together they
/// take a good part of a second, and Sculpt and Paint mode show every one as
/// they are entered ([decision 0361](../../../docs/decisions/0361-big-dabs-on-heavy-models.md)).
/// One that is wanted before it is made is made there and then.
pub fn make_ahead() {
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| {
        // (From the last, to meet whoever shows them from the first.)
        let all = || Made::ALL.into_iter().rev().map(made).for_each(drop);
        // (Without a thread they are made when they are wanted.)
        let thread = std::thread::Builder::new().name(r"made alphas".into());
        drop(thread.spawn(all));
    });
}

fn make(kind: Made) -> Alpha {
    let side = MADE_SIDE;
    let mut values = Vec::with_capacity((side * side) as usize);
    for py in 0..side {
        for px in 0..side {
            let x = (px as f32 + 0.5) / side as f32 * 2.0 - 1.0;
            let y = 1.0 - (py as f32 + 0.5) / side as f32 * 2.0;
            let v = kind.value(x, y);
            values.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    let mut alpha = Alpha::new(side, side, values, kind.name())
        .unwrap_or_else(|_| unreachable!("a made alpha has pixels"));
    alpha.made = Some(kind);
    alpha
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A steady pseudo-random number, 0 to 1, from two whole numbers and a
/// seed.
fn hash(a: i32, b: i32, seed: u32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise, −1 to 1.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (i, j) = (x0 as i32, y0 as i32);
    let c = |a: i32, b: i32| hash(a, b, seed);
    let top = c(i, j) + (c(i + 1, j) - c(i, j)) * sx;
    let bottom = c(i, j + 1) + (c(i + 1, j + 1) - c(i, j + 1)) * sx;
    (top + (bottom - top) * sy) * 2.0 - 1.0
}

/// The distances to the nearest and second nearest of a scatter of
/// points, one in each square of a grid (cell noise).
fn cells(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2) = (f32::MAX, f32::MAX);
    for b in j - 1..=j + 1 {
        for a in i - 1..=i + 1 {
            let px = a as f32 + 0.15 + 0.7 * hash(a, b, seed);
            let py = b as f32 + 0.15 + 0.7 * hash(a, b, seed ^ 0x5555);
            let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> Alpha {
        // Two by two: black, white on top; grey, white below.
        Alpha::new(2, 2, vec![0, 255, 128, 255], "steps").unwrap()
    }

    #[test]
    fn an_alpha_reads_its_pixels_with_y_up() {
        let a = steps();
        // Pixel centres sit at ±0.5.
        assert!(a.at(-0.5, 0.5) < 1e-6, "top left is black");
        assert!((a.at(0.5, 0.5) - 1.0).abs() < 1e-6, "top right white");
        assert!((a.at(-0.5, -0.5) - 128.0 / 255.0).abs() < 1e-6);
        // Blended between pixels.
        let mid = a.at(0.0, 0.5);
        assert!((mid - 0.5).abs() < 1e-3, "{mid}");
        // Outside the picture, nothing.
        assert_eq!(a.at(1.01, 0.0), 0.0);
        assert_eq!(a.at(0.0, -1.5), 0.0);
        assert_eq!(a.at(f32::NAN, 0.0), 0.0);
        // The edges keep their pixels' values.
        assert!((a.at(1.0, 1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_wide_alpha_is_centred_in_its_square() {
        // Four across, two down: the top and bottom quarters are empty.
        let a = Alpha::new(4, 2, vec![255; 8], "wide").unwrap();
        assert!((a.at(0.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((a.at(0.0, 0.45) - 1.0).abs() < 1e-6);
        assert_eq!(a.at(0.0, 0.8), 0.0);
        assert_eq!(a.at(0.0, -0.8), 0.0);
        assert!((a.at(-0.99, 0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn bad_alphas_are_refused() {
        assert!(Alpha::new(0, 4, vec![], "none").is_err());
        assert!(Alpha::new(MAX_ALPHA_SIDE + 1, 1, vec![1; 1025], "wide").is_err());
        assert!(Alpha::new(2, 2, vec![1; 3], "short").is_err());
        assert!(Alpha::new(2, 2, vec![0; 4], "black").is_err());
        let long = "x".repeat(500);
        assert_eq!(
            Alpha::new(1, 1, vec![9], &long).unwrap().name().len(),
            MAX_ALPHA_NAME
        );
    }

    #[test]
    fn every_made_alpha_has_a_picture_of_its_own() {
        let mut keys = std::collections::HashSet::new();
        for kind in Made::ALL {
            let a = made(kind);
            assert_eq!(a.made(), Some(kind));
            assert_eq!(a.name(), kind.name());
            assert!(!kind.explanation().is_empty());
            assert_eq!((a.width(), a.height()), (MADE_SIDE, MADE_SIDE));
            assert_eq!(Made::from_index(kind.index()), Some(kind));
            assert!(Made::FOR_PAINTING.contains(&kind));
            let lit = a.values().iter().filter(|v| **v > 128).count();
            let dark = a.values().iter().filter(|v| **v < 64).count();
            let all = a.values().len();
            // Each has both raised and empty parts: a texture, not a blob.
            assert!(lit > all / 50, "{kind:?} has too little white ({lit})");
            assert!(dark > all / 100, "{kind:?} has too little black ({dark})");
            assert!(keys.insert(a.key()), "{kind:?} is like another");
            // Made once, then shared.
            assert!(Arc::ptr_eq(&a, &made(kind)));
        }
    }

    #[test]
    fn those_made_ahead_are_the_ones_wanted_meanwhile() {
        make_ahead();
        // From the first, as they are made from the last; and asked again.
        let wanted: Vec<_> = Made::ALL.into_iter().map(made).collect();
        make_ahead();
        for (kind, a) in Made::ALL.into_iter().zip(&wanted) {
            assert_eq!(a.made(), Some(kind));
            assert!(Arc::ptr_eq(a, &made(kind)));
        }
    }

    #[test]
    fn the_weave_fits_beside_itself() {
        // Past each side of the band it goes on as it began at the other.
        for i in 0..200 {
            let (x, y) = (i as f32 * 0.0097 - 0.95, i as f32 * 0.0061 - 0.7);
            let here = threads(x, y);
            for (across, up) in [(2.0, 0.0), (0.0, 2.0 * BAND)] {
                let next = threads(x + across, y + up);
                assert!((here - next).abs() < 1e-3, "{x} {y}: {here} {next}");
            }
        }
    }

    #[test]
    fn single_shapes_keep_clear_of_the_pictures_edge() {
        use Made::*;
        for kind in [Leaf, Chip, Rivet, Crack, Grass, Splatter, Stipple] {
            let a = made(kind);
            let edge = MADE_SIDE as usize - 1;
            let at = |x: usize, y: usize| a.values()[y * MADE_SIDE as usize + x];
            for i in 0..=edge {
                for v in [at(i, 0), at(0, i), at(edge, i)] {
                    assert!(v < 8, "{kind:?} is cut off at {i}");
                }
            }
        }
    }

    #[test]
    fn a_key_is_the_same_everywhere() {
        // Kept brushes name their picture by it: it must never change.
        assert_eq!(steps().key(), 0xa47c_dcbc_1312_f424);
        let other = Alpha::new(2, 2, vec![0, 255, 128, 254], "steps").unwrap();
        assert_ne!(other.key(), steps().key());
        let wide = Alpha::new(4, 1, vec![0, 255, 128, 255], "steps").unwrap();
        assert_ne!(wide.key(), steps().key());
    }

    #[test]
    fn a_laid_alpha_turns_with_its_up_and_angle() {
        let a = steps();
        let alpha = DabAlpha {
            alpha: &a,
            up: Vec3::Y,
            angle: 0.0,
            follow: false,
        };
        let laid = Laid::new(&alpha, Vec3::ZERO, 2.0, Vec3::Z, None);
        // The top right pixel lies up and right of the middle.
        assert!((laid.at(Vec3::new(1.0, 1.0, 0.0)) - 1.0).abs() < 1e-6);
        assert!(laid.at(Vec3::new(-1.0, 1.0, 0.0)) < 1e-6);
        // Turned a quarter anticlockwise: the top points left, so the
        // black top left pixel now lies down and left.
        let turned = Laid::new(
            &DabAlpha {
                angle: std::f32::consts::FRAC_PI_2,
                ..alpha
            },
            Vec3::ZERO,
            2.0,
            Vec3::Z,
            None,
        );
        assert!(turned.at(Vec3::new(-1.0, -1.0, 0.0)) < 1e-6);
        assert!((turned.at(Vec3::new(-1.0, 1.0, 0.0)) - 1.0).abs() < 1e-6);
        // Following the stroke: the top points the way it went.
        let follow = Laid::new(
            &DabAlpha {
                follow: true,
                ..alpha
            },
            Vec3::ZERO,
            2.0,
            Vec3::Z,
            Some(Vec3::X * 3.0),
        );
        assert!(follow.at(Vec3::new(1.0, 1.0, 0.0)) < 1e-6, "top left now");
        // An up along the facing itself still lays the picture somehow.
        let edge = Laid::new(
            &DabAlpha {
                up: Vec3::Z,
                ..alpha
            },
            Vec3::ZERO,
            2.0,
            Vec3::Z,
            None,
        );
        assert!(edge.at(Vec3::ZERO).is_finite());
    }
}
