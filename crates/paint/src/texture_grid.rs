//! Which of a shape's triangles lie near a place on the texture: a grid
//! over the UVs, as the surface has one through space, so that painting in
//! the UV Editor doesn't go over every triangle for every dab
//! ([decision 0338](../../../docs/decisions/0338-quick-strokes-big-paintings.md)).
//!
//! UVs outside the square lie where the texture repeats, so the grid is
//! over one square and holds each triangle where it comes back to.

use crate::surface::PaintTriangle;
use glam::Vec2;

/// The most cells across.
const MOST_CELLS: usize = 256;

/// A shape's triangles by where they lie on the texture.
#[derive(Debug, Clone, Default)]
pub(crate) struct TextureGrid {
    /// Cells across and down.
    across: usize,
    /// For each cell, its triangles' numbers, rising.
    cells: Vec<Vec<u32>>,
}

/// The cells from `lo` to `hi` (texture widths) along one side of a grid
/// `across` cells wide: all of them for a whole texture width or more.
fn cells_of(lo: f32, hi: f32, across: usize) -> impl Iterator<Item = usize> + Clone {
    let n = across as f32;
    let (first, count) = if hi - lo >= 1.0 {
        (0, across)
    } else {
        let first = (lo * n).floor();
        let last = (hi * n).floor();
        let count = (last - first) as usize + 1;
        (first.rem_euclid(n) as usize, count.min(across))
    };
    (0..count).map(move |i| (first + i) % across)
}

impl TextureGrid {
    pub(crate) fn of(triangles: &[PaintTriangle]) -> Self {
        let across = ((triangles.len() as f32).sqrt() as usize).clamp(1, MOST_CELLS);
        let mut cells = vec![Vec::new(); across * across];
        for (i, t) in triangles.iter().enumerate() {
            if !t.uvs.iter().all(|uv| uv.is_finite()) {
                continue;
            }
            let lo = t.uvs[0].min(t.uvs[1]).min(t.uvs[2]);
            let hi = t.uvs[0].max(t.uvs[1]).max(t.uvs[2]);
            let columns = cells_of(lo.x, hi.x, across);
            for y in cells_of(lo.y, hi.y, across) {
                for x in columns.clone() {
                    cells[y * across + x].push(i as u32);
                }
            }
        }
        Self { across, cells }
    }

    /// The triangles that may lie within `reach` texture widths of `uv`,
    /// wherever the texture repeats: each once, in their order.
    pub(crate) fn near(&self, uv: Vec2, reach: f32) -> Vec<usize> {
        if self.cells.is_empty() || !uv.is_finite() || !reach.is_finite() {
            return Vec::new();
        }
        let (lo, hi) = (uv - reach, uv + reach);
        let columns = cells_of(lo.x, hi.x, self.across);
        let mut out: Vec<usize> = Vec::new();
        for y in cells_of(lo.y, hi.y, self.across) {
            for x in columns.clone() {
                out.extend(self.cells[y * self.across + x].iter().map(|i| *i as usize));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Triangles all over, some past the square and one across it all.
    fn triangles() -> Vec<PaintTriangle> {
        let hash = |a: u32, b: u32| crate::tip::hash(a, b);
        let mut out: Vec<PaintTriangle> = (0..600)
            .map(|i| {
                let at = Vec2::new(hash(i, 1), hash(i, 2)) * 3.0 - 1.0;
                let by = |k: u32| (Vec2::new(hash(i, k), hash(i, k + 1)) - 0.5) * 0.1;
                PaintTriangle {
                    points: [Vec3::ZERO, Vec3::X, Vec3::Y],
                    uvs: [at, at + by(3), at + by(5)],
                    normal: Vec3::Z,
                    slot: 0,
                    face: i,
                    corners: [0; 3],
                }
            })
            .collect();
        out[7].uvs = [Vec2::splat(-0.4), Vec2::new(1.7, 0.2), Vec2::new(0.3, 1.9)];
        out[9].uvs[1] = Vec2::splat(f32::NAN);
        out
    }

    #[test]
    fn everything_near_a_place_is_found_as_by_looking_at_each() {
        let triangles = triangles();
        let grid = TextureGrid::of(&triangles);
        for i in 0..300 {
            let uv = Vec2::new(crate::tip::hash(i, 91), crate::tip::hash(i, 92)) * 3.0 - 1.0;
            let reach = 0.002 * i as f32;
            let near = grid.near(uv, reach);
            assert!(near.windows(2).all(|w| w[0] < w[1]));
            // (One with a UV that is no number lies nowhere.)
            let real = |t: &PaintTriangle| t.uvs.iter().all(|uv| uv.is_finite());
            for (n, t) in triangles.iter().enumerate().filter(|(_, t)| real(t)) {
                let lo = t.uvs[0].min(t.uvs[1]).min(t.uvs[2]);
                let hi = t.uvs[0].max(t.uvs[1]).max(t.uvs[2]);
                let by = Vec2::splat(reach);
                if (lo - by).cmple(uv).all() && (hi + by).cmpge(uv).all() {
                    assert!(near.contains(&n), "{n} near {uv} by {reach}");
                }
            }
        }
        // Where the texture repeats, too.
        assert_eq!(
            grid.near(Vec2::new(0.25, 0.5), 0.01),
            grid.near(Vec2::new(-0.75, 1.5), 0.01)
        );
        // And not most of them.
        assert!(grid.near(Vec2::new(0.25, 0.5), 0.01).len() < 40);
    }

    #[test]
    fn odd_places_and_no_triangles_find_nothing() {
        let grid = TextureGrid::of(&triangles());
        assert!(grid.near(Vec2::splat(f32::NAN), 0.1).is_empty());
        assert!(grid.near(Vec2::ZERO, f32::INFINITY).is_empty());
        assert!(TextureGrid::of(&[]).near(Vec2::ZERO, 0.5).is_empty());
        assert_eq!(grid.near(Vec2::ZERO, 50.0).len(), 599);
    }
}
