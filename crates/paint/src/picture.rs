//! A picture in colour, with ever smaller copies of itself, so it is read
//! smoothly whether it is enlarged or shrunk: what the projection brush
//! paints, what a stencil lets paint through, and what a decal is
//! ([decision 0353](../../../docs/decisions/0353-stencils-and-decals.md)).

use crate::stroke::{premultiplied, straight};
use glam::{Vec2, Vec4};
use std::sync::Arc;

/// The most pixels a decal's picture has across or down: a bigger one is
/// made smaller when it is brought in ([`Picture::fitted`]).
pub const MOST_ACROSS: u32 = 2048;

/// A picture's pixels, in one of its sizes.
#[derive(Debug, Clone, PartialEq)]
struct Pixels {
    width: u32,
    height: u32,
    /// RGBA (sRGB, straight alpha), row 0 at the top.
    rgba: Arc<Vec<u8>>,
}

impl Pixels {
    /// A pixel, colour multiplied by coverage; past an edge, the one
    /// there.
    fn at(&self, x: i64, y: i64) -> Vec4 {
        let x = x.clamp(0, i64::from(self.width) - 1);
        let y = y.clamp(0, i64::from(self.height) - 1);
        let i = (y as usize * self.width as usize + x as usize) * 4;
        match self.rgba.get(i..i + 4) {
            Some(p) => premultiplied([p[0], p[1], p[2], p[3]]),
            None => Vec4::ZERO,
        }
    }

    /// Between the four pixels round `p` (in pixels).
    fn smooth(&self, p: Vec2) -> Vec4 {
        let p = p - 0.5;
        let corner = p.floor();
        let t = p - corner;
        let (x, y) = (corner.x as i64, corner.y as i64);
        let top = self.at(x, y).lerp(self.at(x + 1, y), t.x);
        let bottom = self.at(x, y + 1).lerp(self.at(x + 1, y + 1), t.x);
        top.lerp(bottom, t.y)
    }

    /// The same picture half as wide and high.
    fn halved(&self) -> Self {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (i64::from(x) * 2, i64::from(y) * 2);
                let row = |y: i64| self.at(x, y) + self.at(x + 1, y);
                let sum = row(y) + row(y + 1);
                rgba.extend(straight(sum * 0.25).map(|v| v.round().clamp(0.0, 255.0) as u8));
            }
        }
        Self {
            width,
            height,
            rgba: Arc::new(rgba),
        }
    }
}

/// A picture and its smaller copies. Copying it shares its pixels.
#[derive(Clone)]
pub struct Picture {
    /// The picture, then ever smaller copies of it, each half the last.
    sizes: Arc<Vec<Pixels>>,
    key: u64,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("size", &self.size())
            .field("key", &self.key)
            .finish()
    }
}

impl PartialEq for Picture {
    /// (Quick for the same one, which is asked many times a frame.)
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sizes, &other.sizes)
            || (self.key == other.key && self.size() == other.size() && self.rgba() == other.rgba())
    }
}

impl Eq for Picture {}

impl Picture {
    /// The picture of `width` × `height` pixels `rgba` (sRGB, straight
    /// alpha, row 0 at the top); `None` if they don't fit together.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let count = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if count == 0 || rgba.len() != count {
            return None;
        }
        let key = sum(width, height, &rgba);
        let mut sizes = vec![Pixels {
            width,
            height,
            rgba: Arc::new(rgba),
        }];
        while let Some(last) = sizes.last()
            && last.width.max(last.height) > 1
        {
            let half = last.halved();
            sizes.push(half);
        }
        Some(Self {
            sizes: Arc::new(sizes),
            key,
        })
    }

    /// Its width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.sizes.first().map_or((0, 0), |p| (p.width, p.height))
    }

    /// Its pixels, RGBA.
    pub fn rgba(&self) -> &[u8] {
        self.sizes.first().map_or(&[], |p| &p.rgba)
    }

    /// A number that goes with its pixels: the same on every computer, as
    /// project files name a picture by it.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Roughly how many bytes it holds.
    pub fn memory_size(&self) -> usize {
        self.sizes.iter().map(|p| p.rgba.len()).sum()
    }

    /// The picture, at most `most` pixels across and down: itself, or its
    /// first copy that small.
    pub fn fitted(&self, most: u32) -> Self {
        let fits = |p: &Pixels| p.width.max(p.height) <= most.max(1);
        match self.sizes.iter().position(fits) {
            None | Some(0) => self.clone(),
            Some(at) => {
                let sizes = self.sizes[at..].to_vec();
                let first = &sizes[0];
                Self {
                    key: sum(first.width, first.height, &first.rgba),
                    sizes: Arc::new(sizes),
                }
            }
        }
    }

    /// Its colour at `p` (in pixels from its top left), for a texel `wide`
    /// pixels across and down; its own edge is smoothed over it, and it is
    /// transparent outside.
    pub fn within(&self, p: Vec2, wide: Vec2) -> [u8; 4] {
        let shown = self.covers(p, wide);
        if shown.is_nan() || shown <= 0.0 {
            return [0; 4];
        }
        let [r, g, b, a] = self.read(p, (wide.x + wide.y) * 0.5);
        [r, g, b, (f32::from(a) * shown).round() as u8]
    }

    /// How much of a texel `wide` pixels across and down at `p` lies on it.
    fn covers(&self, p: Vec2, wide: Vec2) -> f32 {
        let (width, height) = self.size();
        // Its own edge smoothed over the texel, as a brush's is.
        let within = |p: f32, side: u32, wide: f32| {
            let far = (p - side as f32 * 0.5).abs();
            crate::brush::edge(far, side as f32 * 0.5, side as f32 * 0.5, wide.max(1e-6))
        };
        within(p.x, width, wide.x) * within(p.y, height, wide.y)
    }

    /// Its colour at pixel `p`, over `wide` pixels: between the pixels, of
    /// a smaller copy when that is more than one, so that a shrunk picture
    /// shows no patterns of its own.
    pub(crate) fn read(&self, p: Vec2, wide: f32) -> [u8; 4] {
        if !p.is_finite() || self.sizes.is_empty() {
            return [0; 4];
        }
        let level = if wide.is_finite() {
            wide.max(1.0).log2()
        } else {
            0.0
        };
        let level = level.min(self.sizes.len() as f32 - 1.0);
        let of = |level: usize| {
            let pixels = &self.sizes[level.min(self.sizes.len() - 1)];
            pixels.smooth(p / (1u32 << level.min(31)) as f32)
        };
        let low = level.floor();
        let mut out = of(low as usize);
        if level > low {
            out = out.lerp(of(low as usize + 1), level - low);
        }
        straight(out).map(|v| v.round().clamp(0.0, 255.0) as u8)
    }
}

/// A steady sum of a picture's size and pixels, taken eight at a time.
fn sum(width: u32, height: u32, rgba: &[u8]) -> u64 {
    let mut sum = 0xCBF2_9CE4_8422_2325u64;
    let mut add = |v: u64| {
        sum = (sum ^ v).wrapping_mul(0x0000_0100_0000_01B3);
        sum ^= sum >> 32;
    };
    add((u64::from(width) << 32) | u64::from(height));
    for part in rgba.chunks(8) {
        add(part.iter().fold(0, |v, b| (v << 8) | u64::from(*b)));
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_picture_is_made_smaller_and_a_small_one_kept() {
        let rgba: Vec<u8> = (0..64 * 32).flat_map(|i| [i as u8, 90, 20, 255]).collect();
        let big = Picture::new(64, 32, rgba).unwrap();
        assert_eq!(big.fitted(64), big);
        let small = big.fitted(20);
        assert_eq!(small.size(), (16, 8));
        // As if it had been that size from the start.
        let same = Picture::new(16, 8, small.rgba().to_vec()).unwrap();
        assert_eq!((same.key(), &same), (small.key(), &small));
        assert_ne!(small.key(), big.key());
        assert_eq!(big.fitted(0).size(), (1, 1));
    }

    #[test]
    fn its_key_goes_with_its_pixels() {
        let one = Picture::new(2, 1, vec![9; 8]).unwrap();
        let same = Picture::new(2, 1, vec![9; 8]).unwrap();
        assert_eq!((one.key(), &one), (same.key(), &same));
        assert_ne!(one.key(), Picture::new(1, 2, vec![9; 8]).unwrap().key());
        let mut other = vec![9; 8];
        other[7] = 8;
        assert_ne!(one, Picture::new(2, 1, other).unwrap());
    }
}
