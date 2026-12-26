//! Which texels of a texture its shapes' UV pieces cover ([decision 0334](../../../docs/decisions/0334-paint-has-one-colour-everywhere.md)):
//! what the export pads round, and what the views' smaller copies count.

use crate::image::{TILE, tiles_across};
use crate::surface::tile_shifts;
use glam::Vec2;
use std::ops::RangeInclusive;

/// How far outside a triangle a texel's middle still counts as covered
/// (texels): those its edge runs through, whichever way it runs.
const EDGE: f32 = 0.71;

/// The texels UV pieces cover, one bit each.
#[derive(Clone, PartialEq, Eq)]
pub struct Coverage {
    size: u32,
    across: usize,
    /// Row by row from the top, [`TILE`] texels to a word (the leftmost
    /// texel the lowest bit), so a word is one row of one tile.
    words: Vec<u64>,
}

impl std::fmt::Debug for Coverage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count: u32 = self.words.iter().map(|w| w.count_ones()).sum();
        f.debug_struct("Coverage")
            .field("size", &self.size)
            .field("covered", &count)
            .finish()
    }
}

/// The bits `from` to `to` of a word, both counted in.
fn bits(from: u32, to: u32) -> u64 {
    (u64::MAX << from) & (u64::MAX >> (63 - to))
}

impl Coverage {
    /// Nothing covered yet, on a texture `size` texels across.
    pub fn new(size: u32) -> Self {
        let across = tiles_across(size) as usize;
        Self {
            size,
            across,
            words: vec![0; across * size as usize],
        }
    }

    /// Texels across.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// About how many bytes it takes.
    pub fn memory_size(&self) -> usize {
        std::mem::size_of_val(self.words.as_slice())
    }

    /// Covers the triangle with its corners at `uvs`, where the texture
    /// repeats too.
    pub fn add(&mut self, uvs: [Vec2; 3]) {
        let (size, side) = (self.size, self.size as f32);
        let whole = uvs.map(|uv| Vec2::new(uv.x * side, (1.0 - uv.y) * side));
        for shift in tile_shifts(&whole, side) {
            covered_rows(size, whole.map(|p| p + shift), |y, row| self.cover(y, row));
        }
    }

    /// Covers texels `row` of row `y`.
    fn cover(&mut self, y: u32, row: RangeInclusive<u32>) {
        let (from, to) = (*row.start(), (*row.end()).min(self.size - 1));
        if y >= self.size || from > to {
            return;
        }
        let start = y as usize * self.across;
        for tile in from / TILE..=to / TILE {
            let left = tile * TILE;
            let word = bits(from.max(left) - left, (to - left).min(TILE - 1));
            self.words[start + tile as usize] |= word;
        }
    }

    /// Whether texel (`x`, `y`) is covered. Past the edges the texture
    /// goes on from its other side.
    pub fn at(&self, x: i64, y: i64) -> bool {
        let size = i64::from(self.size);
        let (x, y) = (x.rem_euclid(size) as usize, y.rem_euclid(size) as usize);
        let tile = TILE as usize;
        self.words[y * self.across + x / tile] >> (x % tile) & 1 == 1
    }

    /// Row `y` (0 to 63) of tile `index`: a bit a texel, the leftmost the
    /// lowest. Empty past the texture's edge.
    pub(crate) fn row(&self, index: usize, y: usize) -> u64 {
        let (column, row) = (index % self.across, index / self.across);
        let at = (row * TILE as usize + y) * self.across + column;
        self.words.get(at).copied().unwrap_or(0)
    }

    /// Whether tile `index` is covered alike in both (of one size).
    pub(crate) fn same_tile(&self, other: &Self, index: usize) -> bool {
        self.size == other.size
            && (0..TILE as usize).all(|y| self.row(index, y) == other.row(index, y))
    }

    /// The same, `times` smaller (a power of two up to [`TILE`]): a texel
    /// is covered where any of those it stands for is.
    pub fn smaller(&self, times: u32) -> Self {
        let mut out = Self::new(self.size / times.max(1));
        if !times.is_power_of_two() || times > TILE {
            return out;
        }
        let part = bits(0, times - 1);
        let each = TILE / times;
        for (y, rows) in self
            .words
            .chunks(self.across * times as usize)
            .take(out.size as usize)
            .enumerate()
        {
            for column in 0..self.across {
                let word = rows.chunks(self.across).fold(0, |all, r| all | r[column]);
                if word == 0 {
                    continue;
                }
                for i in (0..each).filter(|i| word >> (i * times) & part != 0) {
                    let x = column as u32 * each + i;
                    if x < out.size {
                        out.cover(y as u32, x..=x);
                    }
                }
            }
        }
        out
    }
}

/// Hands the texels a triangle covers (`t`, its corners in texels) to
/// `visit`, a row and its columns at a time: those whose middles it holds
/// and those its edges run through.
pub fn covered_rows(size: u32, t: [Vec2; 3], visit: impl FnMut(u32, RangeInclusive<u32>)) {
    rows_within(size, t, EDGE, visit);
}

/// [`covered_rows`], for texels whose middles lie up to `reach` texels (no
/// more than one) outside the triangle's edges.
pub(crate) fn rows_within(
    size: u32,
    t: [Vec2; 3],
    reach: f32,
    mut visit: impl FnMut(u32, RangeInclusive<u32>),
) {
    let side = size as f32;
    let lo = (t[0].min(t[1]).min(t[2]) - Vec2::splat(0.5)).max(Vec2::ZERO);
    let hi = (t[0].max(t[1]).max(t[2]) + Vec2::splat(0.5)).min(Vec2::splat(side));
    if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
        return;
    }
    let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
    if area.abs() < 1e-9 {
        return;
    }
    let sign = area.signum();
    let edges = [(0, 1), (1, 2), (2, 0)].map(|(a, b)| {
        let e = t[b] - t[a];
        (t[a], Vec2::new(-e.y, e.x).normalize_or_zero() * sign)
    });
    let (first, last) = (lo.x.floor() as u32, (hi.x.ceil() as u32).min(size - 1));
    for y in lo.y.floor() as u32..=(hi.y.ceil() as u32).min(size - 1) {
        let inside = |x: u32| {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            edges
                .iter()
                .all(|(on, inside)| (p - *on).dot(*inside) >= -reach)
        };
        // Where each edge cuts the row leaves one stretch of it; its two
        // ends are then settled texel by texel.
        let (mut from, mut to) = (first as f32, last as f32);
        for (on, inside) in &edges {
            let past = -reach - (y as f32 + 0.5 - on.y) * inside.y;
            if inside.x > 1e-3 {
                from = from.max(on.x + past / inside.x - 0.5);
            } else if inside.x < -1e-3 {
                to = to.min(on.x + past / inside.x - 0.5);
            }
        }
        if from > to + 2.0 {
            continue;
        }
        let from = (from.floor() as u32).saturating_sub(1).max(first);
        let to = ((to.max(0.0).ceil() as u32) + 1).min(last);
        let Some(start) = (from..=to).find(|x| inside(*x)) else {
            continue;
        };
        let end = (start..=to).rev().find(|x| inside(*x)).unwrap_or(start);
        visit(y, start..=end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texels a triangle covers, each tried by itself.
    fn one_by_one(size: u32, t: [Vec2; 3]) -> Vec<(u32, u32)> {
        let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
        let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        let mut out = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let held = [(0, 1), (1, 2), (2, 0)].iter().all(|&(a, b)| {
                    let e = t[b] - t[a];
                    let inside = Vec2::new(-e.y, e.x).normalize_or_zero() * area.signum();
                    (p - t[a]).dot(inside) >= -EDGE
                });
                let (fx, fy) = (x as f32, y as f32);
                let boxed = fx >= (lo.x - 0.5).max(0.0).floor()
                    && fy >= (lo.y - 0.5).max(0.0).floor()
                    && fx <= (hi.x + 0.5).min(size as f32 - 1.0).ceil()
                    && fy <= (hi.y + 0.5).min(size as f32 - 1.0).ceil();
                if held && boxed && area.abs() >= 1e-9 {
                    out.push((x, y));
                }
            }
        }
        out
    }

    #[test]
    fn rows_hold_exactly_the_texels_tried_one_by_one() {
        let mut seed = 7u32;
        let mut next = |to: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * to
        };
        for round in 0..400 {
            let reach = if round % 3 == 0 { 6.0 } else { 80.0 };
            let at = Vec2::new(next(70.0) - 5.0, next(70.0) - 5.0);
            let t = [0; 3].map(|_| at + Vec2::new(next(reach), next(reach)));
            let mut rows = Vec::new();
            covered_rows(70, t, |y, row| rows.extend(row.map(|x| (x, y))));
            assert_eq!(rows, one_by_one(70, t), "{t:?}");
        }
        // Straight along the rows and columns, and nothing at all.
        let square = [
            Vec2::new(8.0, 8.0),
            Vec2::new(24.0, 8.0),
            Vec2::new(24.0, 24.0),
        ];
        let mut rows = Vec::new();
        covered_rows(70, square, |y, row| rows.extend(row.map(|x| (x, y))));
        assert_eq!(rows, one_by_one(70, square));
        covered_rows(70, [Vec2::splat(3.0); 3], |_, _| panic!("no area"));
        covered_rows(70, [Vec2::NAN; 3], |_, _| panic!("nowhere"));
    }

    #[test]
    fn repeating_pieces_cover_the_square_they_repeat_in() {
        let piece = [
            Vec2::new(0.25, 0.25),
            Vec2::new(0.75, 0.25),
            Vec2::new(0.75, 0.75),
        ];
        let mut inside = Coverage::new(128);
        inside.add(piece);
        let mut outside = Coverage::new(128);
        outside.add(piece.map(|uv| uv + Vec2::new(3.0, -2.0)));
        assert_eq!(inside, outside);
        assert!(inside.at(90, 80) && !inside.at(2, 2));
        assert!(inside.at(90 - 128, 80 + 256), "goes on past the edges");
    }

    #[test]
    fn a_smaller_one_covers_whatever_the_big_one_does() {
        for size in [1024, 1000] {
            let mut big = Coverage::new(size);
            big.add([
                Vec2::new(0.1, 0.1),
                Vec2::new(0.13, 0.9),
                Vec2::new(0.9, 0.12),
            ]);
            let small = big.smaller(4);
            assert_eq!(small.size(), size / 4);
            for y in 0..i64::from(size / 4) {
                for x in 0..i64::from(size / 4) {
                    let any = (0..16).any(|i| big.at(x * 4 + i % 4, y * 4 + i / 4));
                    assert_eq!(small.at(x, y), any, "{x} {y} of {size}");
                }
            }
        }
    }
}
