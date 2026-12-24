//! A heavy mesh's simplified copy, for drawing it from afar (the
//! viewport overhaul, milestone 4,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)).
//!
//! A shape of millions of polygons that is small on screen costs the GPU
//! as much as when it fills the view: the cost is its triangles, not its
//! pixels. So a mesh of [`SIMPLIFY_FROM_TRIANGLES`] or more gets a copy
//! with about a seventh of its triangles, drawn in its place **only
//! where the difference can't be seen**: when the copy's own edges would
//! be under [`SIMPLIFIED_BELOW`] pixels apart everywhere on it
//! ([`spacing_on_screen`]). The full shape's triangles are then smaller
//! than the gaps between the four places a pixel is sampled at, so its
//! own drawing is partly chance; the copy, whose triangles a pixel does
//! sample, is at least as near the true picture. It is never used for an
//! object whose points, edges or polygons are shown or worked on
//! ([`crate::MeshDraw`]'s `full_detail`, edges and dots), nor for
//! finding what is under the mouse.
//!
//! **How it is made** ([`Simplifying::run`], on another thread): the
//! shape's points are merged on a grid whose cells are [`CELL_EDGES`]
//! average edge lengths wide, which works for any shape, open, closed or
//! broken. Points are only merged along the surface: two in the same cell
//! become one only if edges inside that cell join them, so the two sides
//! of a thin wall stay apart.
//!
//! **The copy's points are some of the shape's own points**, never moved
//! (as the decimator's are, decision 0145): of each set of merged points
//! the one is kept that strays least from the planes of the polygons
//! round the set, measured with the decimator's error quadrics
//! ([`mesh::decimate::Quadric`]). So a set on a hard edge keeps a point
//! of the edge, a set at a corner keeps the corner, and a set on a
//! smooth patch keeps the point nearest its middle. Each of the copy's
//! vertices stands for one of the full shape's vertices: when the copy
//! is uploaded, its material, UV and colour (and a sculpting mask) are
//! read from that vertex ([`crate::ViewportRenderer::set_simplified`]),
//! so the copy textures and colours exactly as the shape does there. It
//! faces as the surface merged into it does on average (each polygon by
//! its area), which is what smoothing makes of the full shape's many
//! small faces in a pixel; a shape with custom normals (decision 0148)
//! keeps its vertex's own. Vertices the full shape keeps apart at one
//! point (hard edges, seams, materials, colours) stay apart. Polygons
//! that end up with fewer than three points are gone.
//!
//! **It never goes stale.** The copy is made from one shape, and the
//! renderer lets go of it the moment that shape's vertices change
//! ([`crate::ViewportRenderer::update_mesh`]): a copy can only be handed
//! in for the shape it was made from. The app makes a new one once the
//! shape has stayed still a moment; until it is ready the full shape is
//! drawn, which looks the same.
//!
//! The app's own decimator (quadric edge collapse) gives better shapes
//! for the same count, and is what game levels of detail are made with.
//! It takes about half a second for 100 000 triangles, so half a minute
//! for the heavy test shape; merging on a grid takes about a second, and
//! its result is only ever seen where its triangles are about a pixel
//! across.

use crate::chunks::{Chunking, Chunks};
use crate::mesh_draw::MeshGeometry;
use crate::streams::{ColdVertex, HotVertex};
use glam::{DVec3, Mat4, Vec3};
use mesh::decimate::Quadric;
use mesh::{Bounds, FaceId, Mesh};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// A mesh of at least this many triangles gets a simplified copy (as
/// many as are drawn in chunks, [`Chunking::STANDARD`]).
pub const SIMPLIFY_FROM_TRIANGLES: usize = 200_000;

/// The simplified copy is drawn when its own edges (the cells of the
/// grid its points were merged on) would be under this many pixels
/// apart, everywhere on it: the full shape's are then under half a
/// pixel apart. Measured (`tests/far.rs`): from here on the copy is as
/// near the true picture, drawn with 64 samples a pixel, as the full
/// shape's own drawing with 4, whose samples fall between its
/// triangles; with cells three times as big (the full shape's edges a
/// pixel and a half apart) the copy is visibly lumpier.
pub const SIMPLIFIED_BELOW: f32 = 1.5;

/// How many average edge lengths wide a cell of the grid is: about seven
/// points of an even mesh fall in each.
pub(crate) const CELL_EDGES: f32 = 3.0;

/// A copy with more than this share of the full shape's triangles isn't
/// worth its memory.
const WORTH_UNDER: f64 = 0.5;

/// Among a set's points that stray equally little from its planes (all
/// of them, on a flat patch), the one nearest the set's middle is kept:
/// how much a point's distance from the middle counts beside its
/// straying.
const TOWARDS_MIDDLE: f64 = 1e-3;

/// No vertex, in the tables below.
const NONE: u32 = u32::MAX;

/// Everything a simplified copy is made from, ready to hand to another
/// thread ([`crate::MeshGeometry::simplifying`]).
#[derive(Debug, Clone)]
pub struct Simplifying {
    pub(crate) mesh: Arc<Mesh>,
    /// The vertex of each face corner, and the point each vertex is at:
    /// the full geometry's, which never change while its points move.
    pub(crate) corner_vertex: Arc<Vec<u32>>,
    pub(crate) vertex_point: Arc<Vec<u32>>,
    /// How wide a cell of the grid is, in the mesh's own space.
    pub(crate) cell: f32,
    /// How many triangles the full shape has.
    pub(crate) full_triangles: usize,
}

/// A mesh's simplified copy, ready to upload
/// ([`crate::ViewportRenderer::set_simplified`]).
#[derive(Debug, Clone)]
pub struct Simplified {
    /// Each vertex's place, and the way the surface merged into it
    /// faces on average.
    pub(crate) places: Vec<HotVertex>,
    /// Which of the full shape's vertices each vertex stands for: its
    /// material, UV and colour are that one's, read when the copy is
    /// uploaded.
    pub sources: Vec<u32>,
    /// Triangles, grouped by material slot, and by chunk in a slot.
    pub triangles: Vec<u32>,
    /// Each material slot's part of `triangles`.
    pub slot_ranges: Vec<(u32, Range<u32>)>,
    pub(crate) chunks: Chunks,
    /// How many triangles the full shape has.
    pub full_triangles: usize,
    /// How wide a cell of the grid its points were merged on is, in the
    /// mesh's own space: about how far apart the copy's edges are.
    pub cell: f32,
    /// Whether each vertex shades with its own vertex's direction (a
    /// shape with custom normals, decision 0148, which are set and not
    /// worked out) instead of the average over what was merged into it.
    pub(crate) own_normals: bool,
}

impl Simplified {
    /// How many triangles the copy has.
    pub fn triangle_count(&self) -> usize {
        self.triangles.len() / 3
    }

    /// How many vertices the copy has.
    pub fn vertex_count(&self) -> usize {
        self.sources.len()
    }

    /// Its triangles in chunks with their boxes, as the full shape's.
    pub fn chunks(&self) -> &Chunks {
        &self.chunks
    }

    /// The bytes it takes on the graphics card.
    pub fn gpu_bytes(&self) -> u64 {
        (self.sources.len()
            * (std::mem::size_of::<HotVertex>() + std::mem::size_of::<ColdVertex>())
            + std::mem::size_of_val(self.triangles.as_slice())) as u64
    }

    /// Its vertices as they are uploaded, read from `geometry`, the full
    /// shape's (the one it was made from): each one's own place and
    /// shading direction, and the material, UV and colour of the full
    /// shape's vertex it stands for. `None` if `geometry` is another
    /// shape's.
    pub fn vertices(&self, geometry: &MeshGeometry) -> Option<(Vec<HotVertex>, Vec<ColdVertex>)> {
        let mut hot = Vec::with_capacity(self.sources.len());
        let mut cold = Vec::with_capacity(self.sources.len());
        for (place, source) in self.places.iter().zip(&self.sources) {
            let from = geometry.hot.get(*source as usize)?;
            hot.push(HotVertex {
                position: place.position,
                normal: if self.own_normals {
                    from.normal
                } else {
                    place.normal
                },
            });
            cold.push(*geometry.cold.get(*source as usize)?);
        }
        Some((hot, cold))
    }
}

/// Sets of vertices that grow by joining (each set known by its lowest
/// vertex, so the result never depends on the order of joining).
struct Sets {
    parent: Vec<u32>,
}

impl Sets {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count as u32).collect(),
        }
    }

    fn find(&mut self, mut x: u32) -> u32 {
        loop {
            let up = self.parent[x as usize];
            if up == x {
                return x;
            }
            let above = self.parent[up as usize];
            self.parent[x as usize] = above;
            x = above;
        }
    }

    /// Joins the sets of `a` and `b`.
    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            let (low, high) = if a < b { (a, b) } else { (b, a) };
            self.parent[high as usize] = low;
        }
    }

    /// Each vertex's set as a number from 0, in the order of the sets'
    /// lowest vertices, and how many sets there are.
    fn numbered(&mut self) -> (Vec<u32>, u32) {
        let mut number = vec![NONE; self.parent.len()];
        let mut count = 0;
        for v in 0..self.parent.len() as u32 {
            let root = self.find(v);
            // A set's lowest vertex is met first.
            if root == v {
                number[v as usize] = count;
                count += 1;
            } else {
                number[v as usize] = number[root as usize];
            }
        }
        (number, count)
    }
}

/// The cell of the grid a place is in, as one number; `None` for a place
/// that isn't a real number or lies too far out to number.
fn cell_of(place: Vec3, cell: f64) -> Option<u64> {
    const HALF: f64 = (1u64 << 20) as f64;
    let mut key = 0u64;
    for v in place.to_array() {
        let at = (f64::from(v) / cell).floor() + HALF;
        if !(0.0..2.0 * HALF).contains(&at) {
            return None;
        }
        key = key << 21 | at as u64;
    }
    Some(key)
}

impl Simplifying {
    /// How wide a cell of its grid is, in the mesh's own space: no point
    /// of the shape is further than its diagonal from the copy's point
    /// that stands for it.
    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Makes the copy. `None` when there is nothing to gain: the shape
    /// simplifies to nothing (all of it in one cell), keeps more than
    /// half its triangles, has a place that isn't a real number, or isn't
    /// the shape the geometry was made for. Heavy work, for a thread of
    /// its own; the result is the same on any computer, whatever its
    /// number of cores.
    pub fn run(&self) -> Option<Simplified> {
        let mesh = &*self.mesh;
        let (starts, corners) = mesh.face_layout();
        let (corner_vertex, vertex_point) = (&**self.corner_vertex, &**self.vertex_point);
        let vertices = vertex_point.len();
        let cell = f64::from(self.cell);
        // (A cell that isn't a number is no cell either.)
        let usable = cell.is_finite() && cell > 0.0;
        if corners.len() != corner_vertex.len() || vertices == 0 || !usable {
            return None;
        }
        if corner_vertex.iter().any(|v| *v as usize >= vertices) {
            return None;
        }
        // Each vertex's place and its cell.
        let mut places = Vec::with_capacity(vertices);
        let mut cells = Vec::with_capacity(vertices);
        for point in vertex_point {
            let place = mesh.position(mesh::VertexId::from_raw(*point))?;
            cells.push(cell_of(place, cell)?);
            places.push(place);
        }
        // Vertices joined along the edges that stay inside one cell:
        // each set becomes one vertex of the copy. Vertices the full
        // shape keeps apart at one point (a hard edge, a seam, another
        // material) are never joined by an edge, so they stay apart.
        let mut vertex_sets = Sets::new(vertices);
        let faces = || starts.windows(2).map(|p| p[0] as usize..p[1] as usize);
        for face in faces() {
            let Some(last) = face.clone().next_back() else {
                continue;
            };
            let mut before = corner_vertex[last];
            for k in face {
                let vertex = corner_vertex[k];
                if cells[before as usize] == cells[vertex as usize] {
                    vertex_sets.join(before, vertex);
                }
                before = vertex;
            }
        }
        drop(cells);
        // The sets that share a point share a place, or the copy would
        // gape along every hard edge and seam.
        let mut place_sets = Sets {
            parent: vertex_sets.parent.clone(),
        };
        let mut first_at = vec![NONE; mesh.point_slot_count()];
        for (v, point) in vertex_point.iter().enumerate() {
            let first = first_at.get_mut(*point as usize)?;
            if *first == NONE {
                *first = v as u32;
            } else {
                place_sets.join(*first, v as u32);
            }
        }
        drop(first_at);
        let (set_of, sets) = vertex_sets.numbered();
        let (place_of_vertex, place_count) = place_sets.numbered();
        drop((vertex_sets, place_sets));
        let mut place_of = vec![0u32; sets as usize];
        for (set, place) in set_of.iter().zip(&place_of_vertex) {
            place_of[*set as usize] = *place;
        }
        drop(place_of_vertex);
        let place_of_vertex = |v: usize| place_of[set_of[v] as usize] as usize;
        // Where each place's vertices are, on average.
        let mut middles = vec![(DVec3::ZERO, 0u32); place_count as usize];
        for (v, place) in places.iter().enumerate() {
            let middle = &mut middles[place_of_vertex(v)];
            middle.0 += place.as_dvec3();
            middle.1 += 1;
        }
        // Each polygon's plane, weighted by its area, added up for every
        // place it has a corner at; and its facing, as much as its area,
        // for every set it has a corner in: the set's vertices face as
        // the surface merged into them does on average.
        let mut quadrics = vec![Quadric::default(); place_count as usize];
        let mut facings = vec![DVec3::ZERO; sets as usize];
        for face in faces() {
            if face.len() < 3 {
                continue;
            }
            let at = |k: usize| places[corner_vertex[k] as usize].as_dvec3();
            let (mut facing, mut middle) = (DVec3::ZERO, DVec3::ZERO);
            let mut before = at(face.end - 1);
            for k in face.clone() {
                let here = at(k);
                facing += before.cross(here);
                middle += here;
                before = here;
            }
            let area = facing.length() * 0.5;
            if !(area > 0.0 && area.is_finite()) {
                continue;
            }
            let plane = Quadric::plane(facing / (area * 2.0), middle / face.len() as f64, area);
            let mut last = usize::MAX;
            for k in face {
                let set = set_of[corner_vertex[k] as usize] as usize;
                facings[set] += facing;
                let place = place_of[set] as usize;
                if place != last {
                    quadrics[place].add(&plane);
                    last = place;
                }
            }
        }
        // Of each place's vertices, the one that strays least from its
        // planes is kept, exactly where it is; among equals, the one
        // nearest the middle; then the lowest.
        let mut kept = vec![(f64::INFINITY, NONE); place_count as usize];
        for (v, place) in places.iter().enumerate() {
            let p = place_of_vertex(v);
            let (sum, count) = middles[p];
            let middle = sum / f64::from(count.max(1));
            let at = place.as_dvec3();
            let q = &quadrics[p];
            let score = q.error(at) + TOWARDS_MIDDLE * q.weight() * at.distance_squared(middle);
            if score < kept[p].0 || kept[p].1 == NONE {
                kept[p] = (score, v as u32);
            }
        }
        drop((middles, quadrics));
        // Each set's vertex of the full shape: the one at the kept
        // point, or the one nearest it (a set the kept point isn't in
        // still shades and colours as its own vertices do).
        let mut source = vec![(f32::INFINITY, NONE); sets as usize];
        for (v, place) in places.iter().enumerate() {
            let keeper = kept[place_of_vertex(v)].1 as usize;
            let away = if vertex_point[v] == vertex_point[keeper] {
                -1.0
            } else {
                place.distance_squared(places[keeper])
            };
            let best = &mut source[set_of[v] as usize];
            if away < best.0 || best.1 == NONE {
                *best = (away, v as u32);
            }
        }
        // What is left of each polygon once its corners are merged, as
        // triangles.
        let has_materials = mesh.attributes().any(|(name, domain, _)| {
            name == mesh::material::MATERIAL && domain == mesh::Domain::Face
        });
        let mut made = vec![NONE; sets as usize];
        let mut sources: Vec<u32> = Vec::new();
        let mut out_places: Vec<HotVertex> = Vec::new();
        let mut by_slot: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut ring: Vec<(u32, u32)> = Vec::new();
        for (f, face) in faces().enumerate() {
            if face.len() < 3 {
                continue;
            }
            ring.clear();
            let mut last = NONE;
            for k in face {
                let set = set_of[corner_vertex[k] as usize];
                let place = place_of[set as usize];
                if place != last {
                    ring.push((set, place));
                    last = place;
                }
            }
            // Round the polygon, the last corner is beside the first.
            if ring.len() > 1 && ring.first().map(|c| c.1) == ring.last().map(|c| c.1) {
                ring.pop();
            }
            if ring.len() < 3 {
                continue;
            }
            let slot = if has_materials {
                mesh::material::slot_of(mesh, FaceId::from_raw(f as u32))
            } else {
                0
            };
            let triangles = by_slot.entry(slot).or_default();
            let place_at = |place: u32| places[kept[place as usize].1 as usize];
            // Cut as the full shape's polygons are (a bent or dented
            // one along lines inside it).
            mesh::triangulate(
                ring.len(),
                |i| place_at(ring[i].1),
                |[i, j, k]| {
                    let (a, b, c) = (ring[i], ring[j], ring[k]);
                    if a.1 == b.1 || b.1 == c.1 || a.1 == c.1 {
                        return;
                    }
                    for (set, place) in [a, b, c] {
                        let vertex = &mut made[set as usize];
                        if *vertex == NONE {
                            *vertex = sources.len() as u32;
                            sources.push(source[set as usize].1);
                            let facing = facings[set as usize].try_normalize();
                            out_places.push(HotVertex {
                                position: place_at(place).to_array(),
                                normal: facing.unwrap_or(DVec3::Z).as_vec3().to_array(),
                            });
                        }
                        triangles.push(*vertex);
                    }
                },
            );
        }
        drop((places, set_of, made, kept, source, facings));
        let count: usize = by_slot.values().map(|t| t.len() / 3).sum();
        if count == 0 || count as f64 > self.full_triangles as f64 * WORTH_UNDER {
            return None;
        }
        let mut triangles = Vec::with_capacity(count * 3);
        let mut slot_ranges = Vec::with_capacity(by_slot.len());
        for (slot, list) in by_slot {
            let start = triangles.len() as u32;
            triangles.extend(list);
            slot_ranges.push((slot, start..triangles.len() as u32));
        }
        let chunks = Chunks::build(
            &out_places,
            &mut triangles,
            &slot_ranges,
            &mut Vec::new(),
            Chunking::STANDARD,
        );
        Some(Simplified {
            places: out_places,
            sources,
            triangles,
            slot_ranges,
            chunks,
            full_triangles: self.full_triangles,
            cell: self.cell,
            own_normals: mesh::custom_normals::has_custom_normals(mesh),
        })
    }
}

/// How many pixels apart two points `length` apart in a mesh's own space
/// can appear at most, anywhere in `bounds` (the box round the mesh, in
/// its own space) placed by `model`, in a view drawn with
/// `view_projection` into an image of `size` pixels: measured where the
/// box is nearest the camera, and at the view's corner, where a
/// perspective view stretches things most. `None` when it can't be told
/// (the box reaches the camera or behind it, or a number isn't real):
/// the shape is then drawn in full.
pub(crate) fn spacing_on_screen(
    view_projection: &Mat4,
    size: [u32; 2],
    model: &Mat4,
    bounds: Bounds,
    length: f32,
) -> Option<f32> {
    let clip = *view_projection * *model;
    // How deep into the view the nearest corner is (1 everywhere in a
    // flat view).
    let mut nearest = f32::INFINITY;
    for corner in bounds.corners() {
        let depth = (clip * corner.extend(1.0)).w;
        if !depth.is_finite() {
            return None;
        }
        nearest = nearest.min(depth);
    }
    if nearest <= 0.0 {
        return None;
    }
    let row = |i: usize| {
        Vec3::new(
            view_projection.x_axis[i],
            view_projection.y_axis[i],
            view_projection.z_axis[i],
        )
        .length()
    };
    let [w, h] = size.map(|s| s.max(1) as f32 * 0.5);
    // Pixels a unit of the world takes at depth 1, face on; and how much
    // longer a length pointing at the camera gets towards the corner of
    // a perspective view.
    let face_on = (row(0) * w).max(row(1) * h);
    let stretched = row(3) * w.hypot(h);
    let pixels = face_on.hypot(stretched) / nearest;
    // The most the placement stretches a length.
    let axes = [model.x_axis, model.y_axis, model.z_axis].map(|a| a.truncate());
    let lengths = axes.map(Vec3::length);
    let square = |a: usize, b: usize| axes[a].dot(axes[b]).abs() <= 1e-3 * lengths[a] * lengths[b];
    let stretch = if square(0, 1) && square(0, 2) && square(1, 2) {
        lengths.into_iter().fold(0.0, f32::max)
    } else {
        // Sheared: no more than this.
        Vec3::from(lengths).length()
    };
    let spacing = length * stretch * pixels;
    spacing.is_finite().then_some(spacing)
}

#[cfg(test)]
mod tests;
