//! Painting only here ([decision 0354](../../../docs/decisions/0354-paint-only-here.md)):
//! the triangles of the shapes a texture lies on, numbered by what belongs
//! together (a UV piece, a part, the selected polygons), and the texels of
//! some of them, which are all a stroke then changes.

use crate::coverage::rows_within;
use crate::image::{TILE, tiles_across};
use crate::surface::{PaintSurface, tile_shifts};
use glam::Vec2;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// How far outside a triangle its texels still belong to it, as when
/// painting.
pub(crate) const EDGE_REACH: f32 = 0.75;

/// Triangles in texels, each with the number of what it belongs to, found
/// by the tiles of the texture they reach.
#[derive(Debug)]
pub(crate) struct TexelGrid {
    pub(crate) size: u32,
    pub(crate) across: u32,
    triangles: Vec<([Vec2; 3], u32)>,
    by_tile: Vec<Vec<u32>>,
}

impl TexelGrid {
    pub(crate) fn new(size: u32) -> Self {
        let across = tiles_across(size);
        Self {
            size,
            across,
            triangles: Vec::new(),
            by_tile: vec![Vec::new(); (across * across) as usize],
        }
    }

    /// How many tiles the texture has.
    pub(crate) fn tiles(&self) -> usize {
        self.by_tile.len()
    }

    /// Puts in the triangle with its corners at `uvs`, wherever it shows on
    /// the texture, as part of `number`.
    pub(crate) fn add(&mut self, uvs: [Vec2; 3], number: u32) {
        let side = self.size as f32;
        let whole = uvs.map(|uv| Vec2::new(uv.x * side, (1.0 - uv.y) * side));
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
                    self.by_tile[(y * self.across + x) as usize].push(self.triangles.len() as u32);
                }
            }
            self.triangles.push((texel, number));
        }
    }

    /// Hands `visit` the texels of tile `index` whose middles lie on a
    /// triangle or up to `reach` texels beside it: the triangle's number, a
    /// row of the tile and its columns.
    pub(crate) fn rows(
        &self,
        index: usize,
        reach: f32,
        mut visit: impl FnMut(u32, u32, std::ops::RangeInclusive<u32>),
    ) {
        let corner = Vec2::new(
            (index as u32 % self.across * TILE) as f32,
            (index as u32 / self.across * TILE) as f32,
        );
        for i in &self.by_tile[index] {
            let (texel, number) = self.triangles[*i as usize];
            rows_within(TILE, texel.map(|p| p - corner), reach, |y, row| {
                visit(number, y, row);
            });
        }
    }

    /// Which tile and texel of it (`x`, `y`) is, on the texture.
    #[inline]
    pub(crate) fn place(&self, x: u32, y: u32) -> Option<(usize, usize)> {
        (x < self.size && y < self.size).then(|| {
            (
                ((y / TILE) * self.across + x / TILE) as usize,
                ((y % TILE) * TILE + x % TILE) as usize,
            )
        })
    }
}

/// Each triangle's part, as a number: triangles that share a point hang
/// together, such as those of one plank of a crate built as one object.
pub fn parts(surface: &PaintSurface) -> Vec<usize> {
    let triangles = surface.triangles();
    let mut parent: Vec<usize> = (0..triangles.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut first_at: HashMap<u32, usize> = HashMap::with_capacity(triangles.len());
    for (t, triangle) in triangles.iter().enumerate() {
        for corner in triangle.corners {
            let other = *first_at.entry(corner).or_insert(t);
            let (x, y) = (root(&mut parent, t), root(&mut parent, other));
            parent[x] = y;
        }
    }
    (0..triangles.len()).map(|t| root(&mut parent, t)).collect()
}

/// The shapes a texture lies on, each triangle with the number of what it
/// belongs to. Made once, for every [`Area`] of it.
#[derive(Debug)]
pub struct Areas {
    grid: TexelGrid,
    /// Each shape's triangles' numbers; 0 for one that doesn't show the
    /// texture.
    numbers: Vec<Vec<u32>>,
}

impl Areas {
    /// The triangles of `shapes` (each with its slots that show the texture,
    /// and what each of its triangles belongs to) on a texture `size` texels
    /// across. Two shapes' triangles never belong together, unless `joined`.
    pub fn of<'a>(
        shapes: impl IntoIterator<Item = (&'a PaintSurface, &'a [u32], Vec<usize>)>,
        size: u32,
        joined: bool,
    ) -> Self {
        let mut grid = TexelGrid::new(size);
        let mut numbers = Vec::new();
        let mut first = 1u32;
        for (surface, slots, belongs) in shapes {
            let mut own = Vec::with_capacity(belongs.len());
            for (t, to) in surface.triangles().iter().zip(&belongs) {
                let number = if slots.contains(&t.slot) {
                    first.saturating_add(*to as u32)
                } else {
                    0
                };
                if number > 0 {
                    grid.add(t.uvs, number);
                }
                own.push(number);
            }
            if !joined {
                first = first.saturating_add(belongs.iter().max().map_or(0, |m| *m as u32 + 1));
            }
            numbers.push(own);
        }
        Self { grid, numbers }
    }

    /// Texels across.
    pub fn size(&self) -> u32 {
        self.grid.size
    }

    /// What triangle `triangle` of shape `shape` belongs to.
    pub fn number(&self, shape: usize, triangle: usize) -> Option<u32> {
        let number = *self.numbers.get(shape)?.get(triangle)?;
        (number > 0).then_some(number)
    }

    /// The texels of what is numbered `of`.
    pub fn area(self: &Arc<Self>, of: Vec<u32>) -> Area {
        let tiles = self.grid.tiles();
        Area {
            areas: Arc::clone(self),
            of,
            tiles: std::iter::repeat_with(OnceLock::new).take(tiles).collect(),
        }
    }
}

/// A tile's texels, a bit each, row by row.
type Bits = [u64; TILE as usize];

/// The texels a stroke may change: those of some triangles, worked out a
/// tile at a time, when a stroke first asks.
///
/// A texel is theirs if its middle lies on one of them, whatever else lies
/// there; one their edges run through is too, unless its middle lies on
/// something else.
#[derive(Debug)]
pub struct Area {
    areas: Arc<Areas>,
    of: Vec<u32>,
    tiles: Vec<OnceLock<Box<Bits>>>,
}

impl Area {
    /// Texels across.
    pub fn size(&self) -> u32 {
        self.areas.size()
    }

    /// Whether texel (`x`, `y`) belongs to it.
    #[inline]
    pub fn holds(&self, x: u32, y: u32) -> bool {
        let Some((index, at)) = self.areas.grid.place(x, y) else {
            return false;
        };
        let Some(tile) = self.tiles.get(index) else {
            return false;
        };
        let bits = tile.get_or_init(|| self.tile(index));
        let across = TILE as usize;
        bits[at / across] >> (at % across) & 1 == 1
    }

    fn tile(&self, index: usize) -> Box<Bits> {
        let blank = || Box::new([0u64; TILE as usize]);
        let (mut mine, mut others, mut rim) = (blank(), blank(), blank());
        let bits = |row: &std::ops::RangeInclusive<u32>| {
            (u64::MAX << row.start()) & (u64::MAX >> (TILE - 1 - row.end()))
        };
        self.areas.grid.rows(index, 0.0, |number, y, row| {
            let to = if self.of.contains(&number) {
                &mut mine
            } else {
                &mut others
            };
            to[y as usize] |= bits(&row);
        });
        self.areas.grid.rows(index, EDGE_REACH, |number, y, row| {
            if self.of.contains(&number) {
                rim[y as usize] |= bits(&row);
            }
        });
        for y in 0..TILE as usize {
            mine[y] |= rim[y] & !others[y];
        }
        mine
    }
}

#[cfg(test)]
mod tests;
