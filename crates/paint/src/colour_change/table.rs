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
        let most = Vec4::splat((SIDE - 1) as f32);
        let at = (c * (1.0 / STEP)).clamp(Vec4::ZERO, most);
        let low = at.min(most - 1.0).as_ivec4();
        let part = at - low.as_vec4();
        let first = (low.x * (RED as i32) + low.y * (GREEN as i32) + low.z) as usize;
        let Some(cell) = self.0.get(first..=first + ACROSS) else {
            return c;
        };
        // Along the edge of the colour that is furthest on, then the next.
        // (Picked without branches: which it is changes from texel to texel.)
        let (r, g, b) = (part.x, part.y, part.z);
        let (red_green, green_blue, red_blue) = (r >= g, g >= b, r >= b);
        let furthest = if red_green & red_blue {
            RED
        } else if green_blue & !red_green {
            GREEN
        } else {
            BLUE
        };
        let least = if !red_green & !red_blue {
            RED
        } else if !green_blue & red_green {
            GREEN
        } else {
            BLUE
        };
        let (high, small) = (r.max(g).max(b), r.min(g).min(b));
        let middle = r + g + b - high - small;
        cell[0] * (1.0 - high)
            + cell[furthest] * (high - middle)
            + cell[ACROSS - least] * (middle - small)
            + cell[ACROSS] * small
    }
}

/// How far apart in the table two colours are that are a step of the grid
/// apart in one of red, green and blue, and in all three.
const RED: usize = SIDE * SIDE;
const GREEN: usize = SIDE;
const BLUE: usize = 1;
const ACROSS: usize = RED + GREEN + BLUE;

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Table")
    }
}
