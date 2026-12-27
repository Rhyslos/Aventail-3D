//! A greyscale picture as a brush's tip ([decision 0349](../../../docs/decisions/0349-better-brushes.md)):
//! white lays paint fully, black none. The pictures are sculpting's alphas
//! ([`sculpt::Alpha`]): the set made in code, and the person's own library.
//!
//! It is read smoothly whether it is enlarged or shrunk: from ever smaller
//! copies where a texel covers more than one of its pixels, and a small
//! picture is drawn out to a bigger one first, along smooth curves, so its
//! pixels don't show.

use crate::grow::Foot;
use glam::Vec2;
use sculpt::Alpha;
use sculpt::alpha::Made;
use std::sync::Arc;

/// A picture is drawn out to at least this many pixels across.
const LEAST: usize = 512;

/// How strong a pixel must be to count as part of the picture's shape.
const COUNTS: u8 = 40;

/// How many ways the picture's outline is measured.
const WAYS: usize = 16;

/// One size of the picture, square.
#[derive(Clone)]
struct Grey {
    side: usize,
    values: Vec<u8>,
}

impl Grey {
    #[inline]
    fn at(&self, x: usize, y: usize) -> f32 {
        f32::from(self.values[y * self.side + x])
    }

    /// Between the four pixels round `p`, 0 to 1 across the square; past an
    /// edge, the pixel there.
    #[inline]
    fn smooth(&self, p: Vec2) -> f32 {
        let last = (self.side - 1) as f32;
        let p = (p * self.side as f32 - 0.5).clamp(Vec2::ZERO, Vec2::splat(last));
        let (x, y) = (p.x as usize, p.y as usize);
        let t = p - Vec2::new(x as f32, y as f32);
        let (x1, y1) = ((x + 1).min(self.side - 1), (y + 1).min(self.side - 1));
        let top = self.at(x, y) + (self.at(x1, y) - self.at(x, y)) * t.x;
        let bottom = self.at(x, y1) + (self.at(x1, y1) - self.at(x, y1)) * t.x;
        top + (bottom - top) * t.y
    }

    fn halved(&self) -> Self {
        let side = self.side.div_ceil(2);
        let last = self.side - 1;
        let mut values = Vec::with_capacity(side * side);
        for y in 0..side {
            for x in 0..side {
                let (x0, y0) = (x * 2, y * 2);
                let (x1, y1) = ((x0 + 1).min(last), (y0 + 1).min(last));
                let sum = self.at(x0, y0) + self.at(x1, y0) + self.at(x0, y1) + self.at(x1, y1);
                values.push((sum * 0.25).round() as u8);
            }
        }
        Self { side, values }
    }

    /// Twice as many pixels across, along curves through its own.
    fn doubled(&self) -> Self {
        let n = self.side;
        // How much the four pixels round a place a quarter past one count.
        const SHARES: [f32; 4] = [-0.070_312_5, 0.867_187_5, 0.226_562_5, -0.023_437_5];
        let along = |values: &[f32], across: bool, wide: usize| {
            let (w, h) = if across { (n * 2, wide) } else { (wide, n * 2) };
            let mut out = Vec::with_capacity(w * h);
            for y in 0..h {
                for x in 0..w {
                    let i = (if across { x } else { y }) as i64;
                    let (from, step) = if i % 2 == 1 { (i / 2, 1) } else { (i / 2, -1) };
                    let at = |k: i64| {
                        let j = (from + k * step).clamp(0, n as i64 - 1) as usize;
                        if across {
                            values[y * n + j]
                        } else {
                            values[j * wide + x]
                        }
                    };
                    out.push((0..4).map(|k| at(k as i64 - 1) * SHARES[k]).sum::<f32>());
                }
            }
            out
        };
        let own: Vec<f32> = self.values.iter().map(|v| f32::from(*v)).collect();
        let wide = along(&own, true, n);
        let whole = along(&wide, false, n * 2);
        Self {
            side: n * 2,
            values: whole
                .into_iter()
                .map(|v| v.round().clamp(0.0, 255.0) as u8)
                .collect(),
        }
    }
}

/// How closely a picture is read: which of its sizes, and how far on to the
/// next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Level {
    size: usize,
    on: f32,
}

/// A brush tip's picture, ready to read.
#[derive(Clone)]
pub struct TipPicture {
    alpha: Arc<Alpha>,
    /// Square, the picture in the middle, each half as big as the last.
    sizes: Vec<Grey>,
    /// How far out it reaches, each of [`WAYS`] ways round.
    far: [f32; WAYS],
}

impl std::fmt::Debug for TipPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("TipPicture").field(&self.alpha).finish()
    }
}

impl TipPicture {
    /// `alpha` as a tip.
    pub fn new(alpha: Arc<Alpha>) -> Self {
        let (w, h) = (alpha.width() as usize, alpha.height() as usize);
        let side = w.max(h);
        let mut values = vec![0u8; side * side];
        let (left, top) = ((side - w) / 2, (side - h) / 2);
        for (row, from) in alpha.values().chunks_exact(w).enumerate() {
            let at = (top + row) * side + left;
            values[at..at + w].copy_from_slice(from);
        }
        let mut first = Grey { side, values };
        let far = reaches(&first);
        while first.side < LEAST {
            first = first.doubled();
        }
        let mut sizes = vec![first];
        while let Some(last) = sizes.last()
            && last.side > 1
        {
            let half = last.halved();
            sizes.push(half);
        }
        Self { alpha, sizes, far }
    }

    /// Where it is held by when it grows from a stroke: a leaf's stalk, the
    /// root of a tuft of grass or of a crack, the drop a splash was thrown
    /// from. For any other, the middle of the bottom of what is in it.
    pub fn foot(&self) -> Foot {
        let made = self.alpha.made().and_then(own_foot);
        made.unwrap_or_else(|| Foot {
            at: Vec2::new(0.0, -self.far[WAYS * 3 / 4]),
            turned: 0.0,
        })
    }

    /// The picture it was made from.
    pub fn alpha(&self) -> &Arc<Alpha> {
        &self.alpha
    }

    /// How closely to read it for texels `texel` of the brush's radius
    /// across, the picture `flat` times as high as wide.
    pub(crate) fn level(&self, texel: f32, flat: f32) -> Level {
        // How many of its pixels a texel covers, on average both ways.
        let pixels = texel * 0.5 * self.sizes[0].side as f32 * (1.0 + 1.0 / flat.max(1e-3)) * 0.5;
        let most = (self.sizes.len() - 1) as f32;
        let level = pixels.max(1e-6).log2().clamp(0.0, most);
        let level = if level.is_finite() { level } else { 0.0 };
        Level {
            size: level as usize,
            on: level.fract(),
        }
    }

    /// How strong it is at `place`, each -1 to 1 across the square, right
    /// and up: 0 to 1.
    #[inline]
    pub(crate) fn read(&self, place: Vec2, level: Level) -> f32 {
        let p = Vec2::new(place.x + 1.0, 1.0 - place.y) * 0.5;
        let own = self.sizes[level.size].smooth(p);
        let next = self.sizes.get(level.size + 1).filter(|_| level.on > 0.0);
        let value = next.map_or(own, |n| own + (n.smooth(p) - own) * level.on);
        value / 255.0
    }

    /// How far `place` (as in [`Self::read`]) lies outside the picture's
    /// shape, less than 0 inside: a shape without hollows round all that
    /// counts of it.
    pub(crate) fn outside(&self, place: Vec2) -> f32 {
        (self.far.iter().zip(ways()))
            .map(|(far, way)| place.dot(way) - far)
            .fold(f32::MIN, f32::max)
    }
}

/// Where a picture made in code is held by, if it is of something that
/// grows: by how it is drawn (`sculpt::alpha`).
pub fn own_foot(made: Made) -> Option<Foot> {
    let (at, turned) = match made {
        Made::Leaf => (Vec2::new(-0.036, -0.94), 0.0),
        Made::Grass => (Vec2::new(0.0, -0.93), 0.0),
        Made::Crack => (Vec2::new(0.03, -0.92), 0.0),
        // Thrown up to the right.
        Made::Splatter => (Vec2::new(-0.24, -0.16), 0.55 - std::f32::consts::FRAC_PI_2),
        _ => return None,
    };
    Some(Foot { at, turned })
}

fn ways() -> impl Iterator<Item = Vec2> {
    (0..WAYS).map(|i| Vec2::from_angle(std::f32::consts::TAU * i as f32 / WAYS as f32))
}

/// How far out `picture` reaches each way, by its pixels' outer corners; a
/// faint one by all that is in it.
fn reaches(picture: &Grey) -> [f32; WAYS] {
    let most = picture.values.iter().copied().max().unwrap_or(0);
    let least = COUNTS.min(most / 2).max(1);
    let n = picture.side as f32;
    let mut far = [f32::MIN; WAYS];
    let ways: Vec<Vec2> = ways().collect();
    for (y, row) in picture.values.chunks_exact(picture.side).enumerate() {
        let counts = |v: &u8| *v >= least;
        // The row's ends say all there is to know of it.
        let ends = [row.iter().position(counts), row.iter().rposition(counts)];
        for x in ends.into_iter().flatten() {
            let p = Vec2::new(
                (x as f32 + 0.5) / n * 2.0 - 1.0,
                1.0 - (y as f32 + 0.5) / n * 2.0,
            );
            for (far, way) in far.iter_mut().zip(&ways) {
                *far = far.max(p.dot(*way) + 1.0 / n);
            }
        }
    }
    // The middle always counts, so the brush's place is inside its outline.
    far.map(|f| f.max(0.04))
}

#[cfg(test)]
mod tests;
