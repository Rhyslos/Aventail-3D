//! Which UV piece each texel lies on ([decision 0335](../../../docs/decisions/0335-paint-is-never-lost.md)):
//! for brushes that mix a texel with those round it (Blur, Blend, Smudge),
//! which must not take in the empty space beside a piece, nor the piece
//! across it.

use crate::coverage::rows_within;
use crate::image::{TILE, tiles_across};
use crate::surface::{PaintSurface, tile_shifts};
use glam::Vec2;
use std::sync::OnceLock;

/// How far outside a triangle its texels still belong to it, as when
/// painting.
const EDGE_REACH: f32 = 0.75;

/// The UV pieces of the shapes a texture lies on, texel by texel: worked
/// out a tile at a time, when a stroke first asks.
#[derive(Debug)]
pub struct PieceMap {
    size: u32,
    across: u32,
    /// The triangles in texels, and the piece each belongs to, from 1.
    triangles: Vec<([Vec2; 3], u32)>,
    /// Those that reach each tile.
    by_tile: Vec<Vec<u32>>,
    tiles: Vec<OnceLock<Box<[u32]>>>,
}

impl PieceMap {
    /// The pieces of each of `shapes` (its slots that show the texture) on
    /// a texture `size` texels across.
    pub fn of<'a>(
        shapes: impl IntoIterator<Item = (&'a PaintSurface, &'a [u32])>,
        size: u32,
    ) -> Self {
        let side = size as f32;
        let across = tiles_across(size);
        let count = (across * across) as usize;
        let mut triangles = Vec::new();
        let mut by_tile: Vec<Vec<u32>> = vec![Vec::new(); count];
        let mut first = 1;
        for (surface, slots) in shapes {
            let pieces = crate::fill::pieces(surface);
            for (t, piece) in surface.triangles().iter().zip(&pieces) {
                if !slots.contains(&t.slot) {
                    continue;
                }
                let whole = t.uvs.map(|uv| Vec2::new(uv.x * side, (1.0 - uv.y) * side));
                for shift in tile_shifts(&whole, side) {
                    let texel = whole.map(|p| p + shift);
                    let lo = texel[0].min(texel[1]).min(texel[2]) - 1.0;
                    let hi = texel[0].max(texel[1]).max(texel[2]) + 1.0;
                    let past = hi.cmplt(Vec2::ZERO).any() || lo.cmpge(Vec2::splat(side)).any();
                    if past || !lo.is_finite() || !hi.is_finite() {
                        continue;
                    }
                    let tile = |v: f32| (v.clamp(0.0, side - 1.0) as u32) / TILE;
                    for y in tile(lo.y)..=tile(hi.y) {
                        for x in tile(lo.x)..=tile(hi.x) {
                            by_tile[(y * across + x) as usize].push(triangles.len() as u32);
                        }
                    }
                    triangles.push((texel, first + *piece as u32));
                }
            }
            first += pieces.len() as u32;
        }
        Self {
            size,
            across,
            triangles,
            by_tile,
            tiles: std::iter::repeat_with(OnceLock::new).take(count).collect(),
        }
    }

    /// Texels across.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// The piece texel (`x`, `y`) lies on, a number of its own; 0 for none,
    /// or off the texture. Where pieces lie on each other, always the same
    /// one of them.
    #[inline]
    pub fn at(&self, x: u32, y: u32) -> u32 {
        if x >= self.size || y >= self.size {
            return 0;
        }
        let index = ((y / TILE) * self.across + x / TILE) as usize;
        let Some(tile) = self.tiles.get(index) else {
            return 0;
        };
        let tile = tile.get_or_init(|| self.tile(index));
        tile[((y % TILE) * TILE + x % TILE) as usize]
    }

    /// Tile `index`'s texels: first those whose middles lie on a triangle,
    /// then those its edges run through, where nothing else lies.
    fn tile(&self, index: usize) -> Box<[u32]> {
        let mut out = vec![0; (TILE * TILE) as usize].into_boxed_slice();
        let corner = Vec2::new(
            (index as u32 % self.across * TILE) as f32,
            (index as u32 / self.across * TILE) as f32,
        );
        let mut rim = Vec::new();
        for reach in [0.0, EDGE_REACH] {
            for i in &self.by_tile[index] {
                let (texel, piece) = self.triangles[*i as usize];
                rows_within(TILE, texel.map(|p| p - corner), reach, |y, row| {
                    for x in row {
                        let at = (y * TILE + x) as usize;
                        if reach > 0.0 {
                            rim.push((at, piece));
                        } else if out[at] == 0 || piece < out[at] {
                            out[at] = piece;
                        }
                    }
                });
            }
        }
        // The rim goes to the lowest piece too, but never over a middle.
        let inside: Vec<bool> = out.iter().map(|p| *p != 0).collect();
        for (at, piece) in rim {
            if !inside[at] && (out[at] == 0 || piece < out[at]) {
                out[at] = piece;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_texel_knows_its_piece() {
        let cube = PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
        let map = PieceMap::of([(&cube, &[0u32][..])], 256);
        let mut seen = std::collections::BTreeSet::new();
        for t in cube.triangles() {
            let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
            seen.insert(map.at((uv.x * 256.0) as u32, ((1.0 - uv.y) * 256.0) as u32));
        }
        assert_eq!(seen.len(), 6, "the cube's sides: {seen:?}");
        assert!(!seen.contains(&0));
        assert_eq!(map.at(256, 0), 0);
        // As covered as the painted texels are.
        let mut cover = crate::Coverage::new(256);
        cube.triangles().iter().for_each(|t| cover.add(t.uvs));
        for i in 0..256 * 256u32 {
            let (x, y) = (i % 256, i / 256);
            if cover.at(i64::from(x), i64::from(y)) {
                assert_ne!(map.at(x, y), 0, "{x} {y}");
            }
        }
        // Another slot's shape, and a shape twice on one place.
        assert_eq!(PieceMap::of([(&cube, &[3u32][..])], 256).at(20, 20), 0);
        let twice = PieceMap::of([(&cube, &[0u32][..]), (&cube, &[0u32][..])], 256);
        for i in 0..256 * 256u32 {
            assert_eq!(twice.at(i % 256, i / 256), map.at(i % 256, i / 256));
        }
    }
}
