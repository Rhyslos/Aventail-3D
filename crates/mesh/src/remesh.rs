//! Voxel remesh ([decision 0142](../../../docs/decisions/0142-modifier-stack-and-remesh.md)):
//! a closed shape rebuilt as an even surface of quads, whatever its
//! polygons were before.
//!
//! The shape is sampled on a grid of points [`RemeshOptions::voxel_size`]
//! apart: each point is inside or outside the shape (found by counting
//! how often a line along X goes into and out of the surface, so shapes
//! that overlap count as one solid), and knows how far it is from the
//! surface near it. A new surface is then made between the
//! inside and outside points with *surface nets*: one point in each grid
//! cell the surface passes through (the middle of where it crosses the
//! cell's edges), and one quad across each grid edge it crosses. Before
//! that, places where the inside and outside points touch only at a
//! corner are filled in, so the new surface is always a clean closed
//! solid (every edge shared by exactly two quads). Optional relax passes
//! ([`RemeshOptions::smooth`]) even it out without shrinking it.
//!
//! The new surface keeps each polygon's material from the nearest
//! original polygon. Its UVs can't follow from the old ones, so it gets a
//! simple box projection (each polygon seen from the side it faces most),
//! with seams where the projection changes side; its other UV sets are gone
//! ([`crate::uv_sets::other_names`] says which there were). Vertex colours
//! come from the nearest place on the old surface.
//!
//! Only closed shapes can be remeshed: a shape with holes in its surface
//! has no inside. Points at the same place count as one, so separate
//! pieces that meet still close up.
//!
//! The grid's values are kept only in blocks near the surface and worked
//! out on every core ([decision 0312](../../../docs/decisions/0312-remesh-for-sculpting.md)),
//! so remeshing costs what the new surface costs, not the box round it.
//! [`remesh_for_sculpting`] uses it for sculpting: a limit by the
//! polygons it would make rather than the grid, holes closed first, the
//! new surface laid back on the old one's detail, labels (sculpt groups)
//! carried over, progress told and a way to stop it.

mod field;
mod holes;
mod nets;
#[cfg(test)]
mod sculpt_tests;
mod sculpting;
mod sparse;
#[cfg(test)]
mod tests;

use crate::{Bounds, Mesh};
pub(crate) use field::parity;
use glam::Vec3;
pub use sculpting::{
    HEAVY_POLYGONS, MAX_SCULPT_POLYGONS, Progress, Remeshed, SculptRemeshOptions, polygons_from,
    projected_area, remesh_for_sculpting, voxel_for,
};
use std::collections::HashMap;
use words::{tr, trf};

/// A remesh's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemeshOptions {
    /// How far apart the grid's points are, in centimetres: the size of
    /// the new polygons, roughly.
    pub voxel_size: f32,
    /// Relax passes evening out the new surface (0 for none).
    pub smooth: u32,
}

impl RemeshOptions {
    /// The standard voxel size: 2 cm.
    pub const STANDARD_VOXEL: f32 = 2.0;
    /// The smallest voxel size: 0.1 mm.
    pub const MIN_VOXEL: f32 = 0.01;
    /// The largest voxel size: 100 m.
    pub const MAX_VOXEL: f32 = 10_000.0;
    /// The standard number of relax passes.
    pub const STANDARD_SMOOTH: u32 = 2;
    /// The most relax passes.
    pub const MAX_SMOOTH: u32 = 20;
    /// The most grid points a remesh may use: past this it is refused,
    /// with the smallest voxel size that would fit.
    pub const MAX_VOXELS: u64 = 2_000_000;

    /// The settings brought within limits: a voxel size that isn't a real
    /// number becomes the standard one.
    pub fn clamped(self) -> Self {
        let voxel_size = if self.voxel_size.is_finite() {
            self.voxel_size.clamp(Self::MIN_VOXEL, Self::MAX_VOXEL)
        } else {
            Self::STANDARD_VOXEL
        };
        Self {
            voxel_size,
            smooth: self.smooth.min(Self::MAX_SMOOTH),
        }
    }
}

impl Default for RemeshOptions {
    fn default() -> Self {
        Self {
            voxel_size: Self::STANDARD_VOXEL,
            smooth: Self::STANDARD_SMOOTH,
        }
    }
}

/// Why a shape can't be remeshed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemeshProblem {
    /// The shape has no polygons.
    Empty,
    /// A point isn't at a real position.
    NotANumber,
    /// The shape isn't closed: it has holes in its surface (or edges
    /// shared by three polygons), so it has no inside.
    NotClosed,
    /// The grid would need `voxels` points, more than
    /// [`RemeshOptions::MAX_VOXELS`]; `smallest` is the smallest voxel
    /// size that fits.
    TooFine {
        /// The grid points needed.
        voxels: u64,
        /// The smallest voxel size that fits, in centimetres.
        smallest: f32,
    },
    /// Nothing was left: the shape is thinner than a voxel everywhere.
    NothingLeft,
    /// The new surface would have more polygons than a mesh can hold.
    TooBig,
    /// Remeshing for sculpting would make about `polygons` polygons, more
    /// than [`MAX_SCULPT_POLYGONS`]; `smallest` is the smallest voxel
    /// size that fits.
    TooManyPolygons {
        /// The polygons it would make, about.
        polygons: u64,
        /// The smallest voxel size that fits, in centimetres.
        smallest: f32,
    },
    /// The pieces are too far apart for voxels this small: the grid round
    /// them would be too big even kept only near the surface.
    TooSpread,
    /// It was stopped before it finished.
    Cancelled,
}

impl std::fmt::Display for RemeshProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str(tr("the shape has no polygons")),
            Self::NotANumber => f.write_str(tr("a point of the shape isn't at a real position")),
            Self::NotClosed => f.write_str(tr(
                "the shape isn't closed: it has holes in its surface, or edges shared by more \
                 than two polygons, so it has no inside",
            )),
            Self::TooFine { voxels, smallest } => f.write_str(&trf!(
                "the voxels are too small for this shape: it would take {} million of them, and \
                 the most is 2 million. Make Voxel size {:.2} cm or more",
                format!("{:.1}", *voxels as f64 / 1e6),
                smallest
            )),
            Self::NothingLeft => f.write_str(tr(
                "nothing is left: the shape is thinner than a voxel. Make Voxel size smaller",
            )),
            Self::TooBig => f.write_str(tr("the new surface would have too many polygons")),
            Self::TooManyPolygons { polygons, smallest } => f.write_str(&trf!(
                "the voxels are too small: it would make about {} million polygons, and the \
                 most is {} million. Make Voxel size {:.2} cm or more",
                format!("{:.1}", *polygons as f64 / 1e6),
                MAX_SCULPT_POLYGONS / 1_000_000,
                smallest
            )),
            Self::TooSpread => f.write_str(tr(
                "the pieces are too far apart for voxels this small. Make Voxel size bigger, or \
                 remesh the pieces apart",
            )),
            Self::Cancelled => f.write_str(tr("it was stopped")),
        }
    }
}

impl std::error::Error for RemeshProblem {}

/// The shape's triangles, each with the material slot of the polygon it
/// came from, and that polygon.
pub(crate) struct Soup {
    pub(crate) triangles: Vec<[Vec3; 3]>,
    pub(crate) slots: Vec<u32>,
    /// The polygon (its id number) each triangle came from.
    pub(crate) faces: Vec<u32>,
    /// Whether any polygon has a material other than the first.
    pub(crate) has_materials: bool,
}

impl Soup {
    /// `mesh` cut into triangles, polygon by polygon in id order, on
    /// several threads for a heavy shape (decision 0313).
    pub(crate) fn of(mesh: &Mesh) -> Result<Self, RemeshProblem> {
        let count = mesh.face_slots().len();
        // Material slots are looked up only when the shape has them.
        let materials = mesh.attributes().any(|(name, domain, _)| {
            name == crate::material::MATERIAL && domain == crate::Domain::Face
        });
        let parts = crate::parallel::in_parallel(count, |range| {
            let mut part = Self {
                triangles: Vec::with_capacity(range.len() * 2),
                slots: Vec::with_capacity(range.len() * 2),
                faces: Vec::with_capacity(range.len() * 2),
                has_materials: false,
            };
            let mut points = Vec::new();
            for f in range {
                let face = crate::FaceId::from_raw(f as u32);
                let Some(corners) = mesh.face(face) else {
                    continue;
                };
                let slot = if materials {
                    crate::material::slot_of(mesh, face)
                } else {
                    0
                };
                part.has_materials |= slot != 0;
                points.clear();
                for v in corners {
                    let p = mesh.position(*v).ok_or(RemeshProblem::NotANumber)?;
                    if !p.is_finite() {
                        return Err(RemeshProblem::NotANumber);
                    }
                    points.push(p);
                }
                crate::face_triangles(mesh, corners, |[a, b, c]| {
                    part.triangles.push([points[a], points[b], points[c]]);
                    part.slots.push(slot);
                    part.faces.push(face.get());
                });
            }
            Ok(part)
        });
        let mut soup = Self {
            triangles: Vec::new(),
            slots: Vec::new(),
            faces: Vec::new(),
            has_materials: false,
        };
        for part in parts {
            let part = part?;
            soup.triangles.extend(part.triangles);
            soup.slots.extend(part.slots);
            soup.faces.extend(part.faces);
            soup.has_materials |= part.has_materials;
        }
        if soup.triangles.is_empty() {
            return Err(RemeshProblem::Empty);
        }
        Ok(soup)
    }

    pub(crate) fn bounds(&self) -> Option<Bounds> {
        Bounds::around(self.triangles.iter().flatten().copied())
    }
}

/// Points closer than this (in centimetres) are one point when telling
/// whether a shape is closed.
const SAME_SPOT: f32 = 1e-3;

/// Whether `mesh` is closed: every edge, with points at the same place
/// counted as one, is used by an even number of polygons (two, usually).
pub fn is_closed(mesh: &Mesh) -> bool {
    let key = |p: Vec3| {
        let q = (p / SAME_SPOT).round();
        [q.x as i64, q.y as i64, q.z as i64]
    };
    let mut uses: HashMap<([i64; 3], [i64; 3]), u32> = HashMap::new();
    for (_, corners) in mesh.faces() {
        let n = corners.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (
                mesh.position(corners[i]),
                mesh.position(corners[(i + 1) % n]),
            ) else {
                return false;
            };
            let (a, b) = (key(a), key(b));
            if a == b {
                // No length: not really an edge.
                continue;
            }
            *uses.entry(if a < b { (a, b) } else { (b, a) }).or_insert(0) += 1;
        }
    }
    !uses.is_empty() && uses.values().all(|n| n % 2 == 0)
}

/// The grid of sample points round a shape.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    /// Where point (0, 0, 0) is.
    pub(crate) origin: Vec3,
    /// How far apart the points are.
    pub(crate) step: f32,
    /// How many points along X, Y and Z.
    pub(crate) size: [usize; 3],
}

/// Empty grid points kept round the shape on every side, so the surface
/// never reaches the grid's edge.
const PADDING: usize = 2;

impl Grid {
    /// How many points along each axis a grid of `step` round `bounds`
    /// has, as real numbers (so a huge count can't overflow).
    fn counts(bounds: Bounds, step: f32) -> [f64; 3] {
        let size = bounds.size();
        [size.x, size.y, size.z]
            .map(|s| (f64::from(s) / f64::from(step)).ceil() + 1.0 + 2.0 * PADDING as f64)
    }

    fn total(bounds: Bounds, step: f32) -> f64 {
        Self::counts(bounds, step).iter().product()
    }

    /// The grid round `bounds`, centred on it, or why it would be too
    /// big.
    fn around(bounds: Bounds, step: f32) -> Result<Self, RemeshProblem> {
        let total = Self::total(bounds, step);
        if total > RemeshOptions::MAX_VOXELS as f64 {
            return Err(RemeshProblem::TooFine {
                voxels: total as u64,
                smallest: smallest_step(bounds, step),
            });
        }
        Ok(Self::spanning(bounds, step))
    }

    /// The grid round `bounds`, centred on it, however big: for a grid
    /// kept only near the surface. Its counts along each axis must have
    /// been checked to be real and sensible.
    fn spanning(bounds: Bounds, step: f32) -> Self {
        let counts = Self::counts(bounds, step);
        let size = counts.map(|c| c as usize);
        let half = Vec3::new(
            (size[0] - 1) as f32,
            (size[1] - 1) as f32,
            (size[2] - 1) as f32,
        ) * step
            * 0.5;
        Self {
            origin: bounds.centre() - half,
            step,
            size,
        }
    }

    /// The number of points.
    pub(crate) fn len(&self) -> usize {
        self.size[0] * self.size[1] * self.size[2]
    }

    /// The index of point (i, j, k).
    pub(crate) fn index(&self, i: usize, j: usize, k: usize) -> usize {
        i + self.size[0] * (j + self.size[1] * k)
    }

    /// Where point (i, j, k) is.
    pub(crate) fn point(&self, i: usize, j: usize, k: usize) -> Vec3 {
        self.origin + Vec3::new(i as f32, j as f32, k as f32) * self.step
    }
}

/// The smallest voxel size (rounded up to 0.01 cm) that keeps a grid round
/// `bounds` within [`RemeshOptions::MAX_VOXELS`], from `step` up.
fn smallest_step(bounds: Bounds, step: f32) -> f32 {
    let fits = |s: f32| Grid::total(bounds, s) <= RemeshOptions::MAX_VOXELS as f64;
    let mut s = step.max(RemeshOptions::MIN_VOXEL);
    // Bounded: each pass grows it by 2%, and 2 000 passes is far past any
    // real shape (1.02^2000 is about 10^17).
    for _ in 0..2_000 {
        if fits(s) {
            break;
        }
        s *= 1.02;
    }
    let mut rounded = (s * 100.0).ceil() / 100.0;
    for _ in 0..100 {
        if fits(rounded) {
            break;
        }
        rounded += 0.01;
    }
    rounded
}

/// About how many grid points remeshing `mesh` at `voxel_size` would use,
/// or `None` for a shape with no polygons (or not at real positions).
/// Quick, for work estimates asked for every frame: it uses the box the
/// mesh keeps round all its points, so a point no polygon uses can make
/// it a little more than remeshing uses.
pub fn voxel_count(mesh: &Mesh, voxel_size: f32) -> Option<u64> {
    let options = RemeshOptions {
        voxel_size,
        smooth: 0,
    }
    .clamped();
    if mesh.face_count() == 0 {
        return None;
    }
    let bounds = mesh.bounds()?;
    if !(bounds.min.is_finite() && bounds.max.is_finite()) {
        return None;
    }
    Some(Grid::total(bounds, options.voxel_size) as u64)
}

/// `mesh` rebuilt as an even surface of quads `options.voxel_size` apart
/// (see the module notes), or why it can't be.
pub fn remesh(mesh: &Mesh, options: &RemeshOptions) -> Result<Mesh, RemeshProblem> {
    let options = options.clamped();
    let soup = Soup::of(mesh)?;
    if !is_closed(mesh) {
        return Err(RemeshProblem::NotClosed);
    }
    let bounds = soup.bounds().ok_or(RemeshProblem::NotANumber)?;
    let grid = Grid::around(bounds, options.voxel_size)?;
    let progress = Progress::default();
    let field = sparse::Sparse::new(grid, &soup, &progress, (0.0, 1.0))?;
    let mut surface = nets::Surface::extract(&field, &progress)?;
    if surface.quads.is_empty() {
        return Err(RemeshProblem::NothingLeft);
    }
    surface.relax(options.smooth, &progress)?;
    let mut new = surface.into_mesh(&soup, true)?;
    crate::colours::from_nearest(mesh, &mut new, 0);
    Ok(new)
}
