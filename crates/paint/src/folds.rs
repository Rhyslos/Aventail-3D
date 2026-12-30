//! How the triangles of a dense shape fold over onto each other, for laying
//! its surface out flat quickly ([`crate::wrap`],
//! [decision 0361](../../../docs/decisions/0361-big-dabs-on-heavy-models.md)):
//! what [`crate::wrap::Unfolder`] works out at every edge it crosses, kept
//! side by side for the whole shape. It gives the same to the bit.

use crate::links::Links;
use crate::surface::PaintSurface;
use glam::{Mat4, Vec3};

/// Where a triangle's far corner lies past the edge it is reached across.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fold {
    /// The triangle reached, and which of its edges lies there.
    pub(crate) beside: usize,
    pub(crate) edge: usize,
    /// Whether that edge runs the other way round there.
    pub(crate) turned: bool,
    /// Whether the shortest way can bend at the edge's start and its end
    /// there.
    pub(crate) bends: [bool; 2],
    /// How far along the edge its far corner is, and how far from it.
    pub(crate) run: f32,
    pub(crate) rise: f32,
}

impl Fold {
    /// Over edge `k` of the triangle at `world` onto edge `edge` of triangle
    /// `beside`, at `other`.
    #[inline]
    pub(crate) fn over(
        links: &Links,
        (world, k): (&[Vec3; 3], usize),
        (beside, edge, other): (usize, usize, &[Vec3; 3]),
    ) -> Self {
        // The same edge, whichever way round it runs there.
        let turned = other[edge].distance_squared(world[k])
            > other[edge].distance_squared(world[(k + 1) % 3]);
        let along = (other[(edge + 1) % 3] - other[edge]).normalize_or_zero();
        let to = other[(edge + 2) % 3] - other[edge];
        let run = to.dot(along);
        let rise = (to - along * run).length();
        Self {
            beside,
            edge,
            turned,
            bends: [0, 1].map(|n| links.bends_at(beside, (edge + n) % 3)),
            run,
            rise,
        }
    }
}

/// An edge that leads to no triangle, and one that leads to several.
const ALONE: u32 = u32::MAX;
const SEVERAL: u32 = u32::MAX - 1;

/// One triangle's three edges, each leading over to one other triangle.
#[derive(Debug, Clone, Copy)]
struct Edges {
    /// The triangle there × 4, and which of its edges.
    to: [u32; 3],
    run: [f32; 3],
    rise: [f32; 3],
    /// Bit `k`: whether the edge is turned there; the two at 3 + 2 × `k`:
    /// where the way can bend.
    bits: u32,
}

/// What lies over an edge.
pub(crate) enum Over {
    Nothing,
    One(Fold),
    /// Three or more triangles meet there.
    Several,
}

/// Every edge of a shape as it is placed in the world.
#[derive(Debug)]
pub(crate) struct Folds {
    model: Mat4,
    edges: Vec<Edges>,
}

/// Shapes with fewer triangles than this are laid out quickly as they are.
const DENSE: usize = 20_000;

/// And with more than this they take too much room (40 bytes each).
const MOST: usize = 1_000_000;

/// The part of a shape a dab lays out for all of its folds to be worth
/// keeping: one of so many.
const PART: usize = 8;

impl Folds {
    /// Whether they are worth having for a dab that laid out `laid`
    /// triangles of `all`.
    pub(crate) fn worth(laid: usize, all: usize) -> bool {
        all <= MOST && laid > DENSE.max(all / PART)
    }

    pub(crate) fn of(surface: &PaintSurface, model: Mat4) -> Self {
        let links = surface.links();
        let triangles = surface.triangles();
        let place = |i: usize| triangles[i].points.map(|p| model.transform_point3(p));
        let one = |i: usize| {
            let world = place(i);
            let mut edges = Edges {
                to: [ALONE; 3],
                run: [0.0; 3],
                rise: [0.0; 3],
                bits: 0,
            };
            for k in 0..3 {
                let mut beside = links.beside(i, k);
                let Some((b, e)) = beside.next() else {
                    continue;
                };
                if beside.next().is_some() {
                    edges.to[k] = SEVERAL;
                    continue;
                }
                let fold = Fold::over(links, (&world, k), (b, e, &place(b)));
                edges.to[k] = b as u32 * 4 + e as u32;
                (edges.run[k], edges.rise[k]) = (fold.run, fold.rise);
                let bends = u32::from(fold.bends[0]) | u32::from(fold.bends[1]) << 1;
                edges.bits |= u32::from(fold.turned) << k | bends << (3 + 2 * k);
            }
            edges
        };
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let share = triangles.len().div_ceil(cores).max(1);
        let mut edges = Vec::with_capacity(triangles.len());
        std::thread::scope(|scope| {
            let parts: Vec<_> = (0..triangles.len())
                .step_by(share)
                .map(|from| {
                    let part = from..(from + share).min(triangles.len());
                    let work = part.clone();
                    (part, scope.spawn(move || work.map(one).collect::<Vec<_>>()))
                })
                .collect();
            for (part, work) in parts {
                match work.join() {
                    Ok(done) => edges.extend(done),
                    Err(_) => edges.extend(part.map(one)),
                }
            }
        });
        Self { model, edges }
    }

    /// Whether they are of the shape placed by `model`.
    pub(crate) fn is_for(&self, model: Mat4) -> bool {
        self.model == model
    }

    /// What lies over edge `k` of `triangle`.
    #[inline]
    pub(crate) fn over(&self, triangle: usize, k: usize) -> Over {
        let Some(edges) = self.edges.get(triangle) else {
            return Over::Nothing;
        };
        match edges.to[k] {
            ALONE => Over::Nothing,
            SEVERAL => Over::Several,
            to => Over::One(Fold {
                beside: (to / 4) as usize,
                edge: (to % 4) as usize,
                turned: edges.bits & (1 << k) != 0,
                bends: [0, 1].map(|n| edges.bits & (1 << (3 + 2 * k + n)) != 0),
                run: edges.run[k],
                rise: edges.rise[k],
            }),
        }
    }

    /// About how many bytes it holds.
    pub(crate) fn memory_size(&self) -> usize {
        std::mem::size_of_val(self.edges.as_slice())
    }
}
