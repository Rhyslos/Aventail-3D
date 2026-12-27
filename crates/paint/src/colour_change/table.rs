//! What each colour becomes, worked out ahead for a grid of colours.
//!
//! A 4096 texture has 16 million texels, and working one out takes a few
//! hundred times as long as reading it between the eight nearest of a grid.
//! The grid is fine enough that what is read is within a level of the sums
//! almost everywhere, and as it is the only thing ever read, all that shows
//! or exports a painting has the very same colours.

use super::ColourChange;
use super::sums::{Point, Sums};
use glam::Vec4;
use std::sync::LazyLock;

/// How many colours the grid has each way.
const SIDE: usize = 33;

/// Levels between two of them.
const STEP: f32 = 255.0 / (SIDE - 1) as f32;

/// A grid of colours, each as what it becomes.
pub(crate) struct Table(Vec<Vec4>);

/// The grid's colours as they are, ready to be changed: the same for every
/// table.
static GRID: LazyLock<Vec<Point>> = LazyLock::new(|| {
    let level = |i: usize| i as f32 / (SIDE - 1) as f32;
    (0..SIDE * SIDE * SIDE)
        .map(|i| {
            let (r, g, b) = (i / (SIDE * SIDE), i / SIDE % SIDE, i % SIDE);
            Point::of([level(r), level(g), level(b)])
        })
        .collect()
});

impl Table {
    /// How many bytes one takes.
    pub(crate) const SIZE: usize = SIDE * SIDE * SIDE * size_of::<Vec4>();

    /// The table of `settings`, on every core.
    pub(super) fn of(settings: &ColourChange) -> Self {
        let sums = Sums::of(settings);
        let grid = &*GRID;
        let parts = mesh::parallel::in_parallel_from(grid.len(), SIDE * SIDE, |range| {
            grid[range]
                .iter()
                .map(|p| {
                    let [r, g, b] = sums.changed(*p);
                    Vec4::new(r * 255.0, g * 255.0, b * 255.0, 1.0)
                })
                .collect::<Vec<_>>()
        });
        Self(parts.into_iter().flatten().collect())
    }

    /// What the colour `c` (sRGB, 0 to 255; its fourth number doesn't
    /// count) becomes, with 1 as its fourth.
    ///
    /// Between the grid's colours it goes along the way from the darkest
    /// corner of the cell to the lightest, so greys are read from greys
    /// alone.
    #[inline]
    pub(crate) fn read(&self, c: Vec4) -> Vec4 {
        let at = (c / STEP).clamp(Vec4::ZERO, Vec4::splat((SIDE - 1) as f32));
        let low = at.min(Vec4::splat((SIDE - 2) as f32)).floor();
        let part = at - low;
        const R: usize = SIDE * SIDE;
        const G: usize = SIDE;
        const B: usize = 1;
        let (r, g, b) = (part.x, part.y, part.z);
        let first = low.x as usize * R + low.y as usize * G + low.z as usize;
        // The furthest first.
        let (steps, parts) = if r >= g {
            if g >= b {
                ([R, G], [r, g, b])
            } else if r >= b {
                ([R, B], [r, b, g])
            } else {
                ([B, R], [b, r, g])
            }
        } else if r >= b {
            ([G, R], [g, r, b])
        } else if g >= b {
            ([G, B], [g, b, r])
        } else {
            ([B, G], [b, g, r])
        };
        let corner = |step: usize| self.0.get(first + step).copied().unwrap_or(c);
        corner(0) * (1.0 - parts[0])
            + corner(steps[0]) * (parts[0] - parts[1])
            + corner(steps[0] + steps[1]) * (parts[1] - parts[2])
            + corner(R + G + B) * parts[2]
    }
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Table")
    }
}
