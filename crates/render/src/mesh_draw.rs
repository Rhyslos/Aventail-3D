//! Shapes kept on the GPU one object at a time, each in its own space and
//! placed in the world when drawn ([decision 0035](../../../docs/decisions/0035-heavy-meshes.md)).
//!
//! A [`MeshGeometry`] is a mesh turned into what the GPU draws: one vertex
//! per smooth group at each point (so soft edges share a vertex and hard
//! edges split it), triangles and edges as lists of vertex numbers, and
//! enough bookkeeping to update only the vertices around points that
//! moved ([`MeshGeometry::moved`]). Selecting, moving an object or
//! changing what is selected never rebuilds it: those only change how it
//! is drawn ([`MeshDraw`]).

use crate::chunks::{Chunking, Chunks, Refit};
use crate::simplified::{SIMPLIFY_FROM_TRIANGLES, Simplifying};
use crate::streams::{ColdVertex, HotVertex, Marks, VertexUpdate};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};
use mesh::{Mesh, VertexId};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// A move that writes at most this many vertices (dragging points, edges
/// or polygons, a small brush) has the boxes of its chunks fitted exactly
/// at once; a bigger one (a sculpting dab) leaves them loose where that
/// would cost it time ([`MeshGeometry::settle_boxes`]).
const EXACT_UP_TO: usize = 4096;

/// Below this many vertices per core, shading every vertex's mask stays
/// on one core.
const MASK_PER_THREAD: usize = 100_000;

/// One whole vertex of a mesh, in the mesh's own space: what its two
/// streams hold for it ([`HotVertex`] and [`ColdVertex`]), put together
/// for reading ([`MeshGeometry::vertex`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshVertex {
    /// Position in centimetres.
    pub position: [f32; 3],
    /// The shading direction; unit length.
    pub normal: [f32; 3],
    /// The material slot of the polygons it belongs to: its colour comes
    /// from the object's palette ([`MeshDraw::palette`]).
    pub material: u32,
    /// Its UV (decision 0102): vertices split where the UVs do.
    pub uv: [f32; 2],
    /// Its vertex colour (decision 0205), sRGB bytes with alpha: white
    /// where never painted. Vertices split where the colours do.
    pub colour: [u8; 4],
}

impl MeshVertex {
    fn hot(&self) -> HotVertex {
        HotVertex {
            position: self.position,
            normal: self.normal,
        }
    }

    fn cold(&self) -> ColdVertex {
        ColdVertex {
            material: self.material,
            uv: self.uv,
            colour: self.colour,
        }
    }
}

/// A mesh ready to upload: vertices (as two streams), triangles and
/// edges.
#[derive(Debug, Clone, Default)]
pub struct MeshGeometry {
    /// Each vertex's place and shading direction: the stream uploaded
    /// when points move.
    pub hot: Vec<HotVertex>,
    /// Each vertex's material, UV and colour, in the same order.
    pub cold: Vec<ColdVertex>,
    /// Triangles, three vertex numbers each, grouped by material slot,
    /// and inside each slot's part by chunk ([`Self::chunks`]).
    pub triangles: Vec<u32>,
    /// Which part of `triangles` (in vertex numbers, so three a triangle)
    /// each material slot's triangles take, in slot order: a painted
    /// surface binds each slot's texture set for its part (decision 0177).
    pub slot_ranges: Vec<(u32, Range<u32>)>,
    /// Edges, two vertex numbers each, grouped by chunk.
    pub edges: Vec<u32>,
    /// The average edge length, in the mesh's own space: how dense its
    /// wireframe is, so a dense one can fade when seen from afar.
    pub edge_length: f32,
    /// The smooth group of each face corner (see [`mesh::smooth_groups`]).
    groups: Vec<u32>,
    /// The vertex of each face corner. Shared, not copied, with the
    /// thread that makes the simplified copy ([`Self::simplifying`]): it
    /// never changes while points move.
    corner_vertex: Arc<Vec<u32>>,
    /// One vertex at each point, by point id number (`u32::MAX` for none).
    point_vertex: Vec<u32>,
    /// Whether any point is used by no polygon (and so has a vertex with
    /// no shading to work out).
    loose_points: bool,
    /// The point each vertex is at, by its id number: a mask over many
    /// points is shaded a vertex at a time, on every core. Shared like
    /// `corner_vertex`.
    vertex_point: Arc<Vec<u32>>,
    /// How many triangles it has (the list itself may be let go of,
    /// [`Self::forget_indices`]).
    triangle_count: usize,
    /// The further vertices of smooth groups that span polygons of more
    /// than one material (one vertex per material), by the group's first
    /// corner. Usually empty.
    split_vertices: HashMap<u32, Vec<u32>>,
    /// What decided where the shading breaks.
    hardness: mesh::Hardness,
    /// What each polygon's vertices bring along of how it lies
    /// ([`crate::layers`]), 0 for nothing; empty where none has any.
    lies: Vec<u32>,
    /// Its triangles and edges in chunks, each with the box round it:
    /// only what is in view is drawn (decision 0316).
    chunks: Chunks,
    /// The mesh's texel density as a length ratio (texture widths per
    /// centimetre), 0 without UVs: what the Stretch view compares each
    /// spot with.
    pub uv_density: f32,
}

impl MeshGeometry {
    /// The geometry of `mesh`, shaded by its hard edges.
    pub fn new(mesh: &Mesh) -> Self {
        Self::shaded(mesh, mesh::Hardness::Marked)
    }

    /// How many vertices it has: both streams hold this many.
    pub fn vertex_count(&self) -> usize {
        self.hot.len()
    }

    /// Vertex `i` whole, from both streams.
    pub fn vertex(&self, i: usize) -> Option<MeshVertex> {
        let (hot, cold) = (self.hot.get(i)?, self.cold.get(i)?);
        Some(MeshVertex {
            position: hot.position,
            normal: hot.normal,
            material: cold.material,
            uv: cold.uv,
            colour: cold.colour,
        })
    }

    /// Every vertex whole, in order.
    pub fn vertices(&self) -> impl Iterator<Item = MeshVertex> + '_ {
        (0..self.vertex_count()).filter_map(|i| self.vertex(i))
    }

    /// The geometry of `mesh`, with the shading breaking where `hardness`
    /// says (by angle while Automatic hard edges is on,
    /// [decision 0064](../../../docs/decisions/0064-automatic-hard-edges.md)).
    pub fn shaded(mesh: &Mesh, hardness: mesh::Hardness) -> Self {
        Self::shaded_in_chunks(mesh, hardness, Chunking::STANDARD)
    }

    /// Its triangles and edges in chunks, each with the box round its
    /// vertices in the mesh's own space, kept right as points move
    /// ([`Self::moved`]): a frame draws only the chunks in view. A light
    /// mesh is one chunk.
    pub fn chunks(&self) -> &Chunks {
        &self.chunks
    }

    /// [`Self::shaded`] with the mesh cut into chunks as `chunking` says
    /// (the app uses [`Chunking::STANDARD`]; tests cut small meshes).
    pub fn shaded_in_chunks(mesh: &Mesh, hardness: mesh::Hardness, chunking: Chunking) -> Self {
        let (groups, normals) = mesh::corner_shading_with(mesh, hardness);
        let (starts, corners) = mesh.face_layout();
        let has_materials = mesh.attributes().any(|(name, domain, _)| {
            name == mesh::material::MATERIAL && domain == mesh::Domain::Face
        });
        let lies = crate::layers::of(mesh);
        let mut brought = vec![0; lies.len()];
        let uvs = mesh::uvs::Uvs::of(mesh);
        let uv_at = |k: usize| uvs.as_ref().map_or([0.0; 2], |u| u.at(k).to_array());
        // Vertex colours (decision 0205): white without any.
        let colours = mesh::colours::colours(mesh);
        let colour_at = |k: usize| colours.as_ref().map_or([255; 4], |c| c[k]);
        let mut made = Streams::default();
        // The vertex made for each group's first corner, its material and
        // its UV.
        let mut group_vertex = vec![u32::MAX; corners.len()];
        let mut group_material = vec![0u32; corners.len()];
        let mut group_uv = vec![[0.0f32; 2]; corners.len()];
        let mut group_colour = vec![[255u8; 4]; corners.len()];
        // A group's vertices for its other materials, UVs and colours.
        let mut split: HashMap<(u32, u32, [u32; 2], [u8; 4]), u32> = HashMap::new();
        let mut split_vertices: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut corner_vertex = vec![0u32; corners.len()];
        let mut point_vertex = vec![u32::MAX; mesh.point_slot_count()];
        for (f, pair) in starts.windows(2).enumerate() {
            let slot = if has_materials {
                mesh::material::slot_of(mesh, mesh::FaceId::from_raw(f as u32))
            } else {
                0
            };
            // A polygon that brings along how it lies has vertices of its
            // own, as one of another material has.
            let corners_of = pair[0] as usize..pair[1] as usize;
            let lie = lies.get(f).map_or(0, |lie| {
                lie.for_corners(normals[corners_of.clone()].iter().copied())
            });
            if let Some(brought) = brought.get_mut(f) {
                *brought = lie;
            }
            let material = slot | lie << ColdVertex::SLOT_BITS;
            for k in pair[0] as usize..pair[1] as usize {
                let rep = groups[k] as usize;
                let uv = uv_at(k);
                let colour = colour_at(k);
                let make = |made: &mut Streams| {
                    let position = mesh.position(corners[k]).unwrap_or(Vec3::ZERO);
                    made.push(
                        corners[k],
                        MeshVertex {
                            position: position.to_array(),
                            normal: normals[k].to_array(),
                            material,
                            uv,
                            colour,
                        },
                    )
                };
                let vertex = if group_vertex[rep] == u32::MAX {
                    group_vertex[rep] = make(&mut made);
                    group_material[rep] = material;
                    group_uv[rep] = uv;
                    group_colour[rep] = colour;
                    group_vertex[rep]
                } else if group_material[rep] == material
                    && group_uv[rep] == uv
                    && group_colour[rep] == colour
                {
                    group_vertex[rep]
                } else {
                    // Where materials, UVs or colours meet on a soft edge:
                    // the same shading, a vertex for each.
                    let key = (rep as u32, material, uv.map(f32::to_bits), colour);
                    *split.entry(key).or_insert_with(|| {
                        let vertex = make(&mut made);
                        split_vertices.entry(rep as u32).or_default().push(vertex);
                        vertex
                    })
                };
                corner_vertex[k] = vertex;
                let slot = &mut point_vertex[corners[k].get() as usize];
                if *slot == u32::MAX {
                    *slot = vertex;
                }
            }
        }
        // Points no face uses still get a vertex, so they can be shown.
        let mut loose_points = false;
        for (v, p) in mesh.vertices() {
            let slot = &mut point_vertex[v.get() as usize];
            if *slot == u32::MAX {
                loose_points = true;
                *slot = made.push(
                    v,
                    MeshVertex {
                        position: p.to_array(),
                        normal: [0.0, 0.0, 1.0],
                        material: 0,
                        uv: [0.0; 2],
                        colour: [255; 4],
                    },
                );
            }
        }
        let Streams {
            hot,
            cold,
            vertex_point,
        } = made;
        // Triangles grouped by material slot, each group in face order.
        let mut by_slot: std::collections::BTreeMap<u32, Vec<u32>> = Default::default();
        for pair in starts.windows(2) {
            let (a, b) = (pair[0] as usize, pair[1] as usize);
            if a == b {
                continue;
            }
            let slot = cold[corner_vertex[a] as usize].slot();
            let triangles = by_slot.entry(slot).or_default();
            // Bent and dented polygons are cut along lines inside them.
            mesh::face_triangles(mesh, &corners[a..b], |[i, j, k]| {
                triangles.extend([
                    corner_vertex[a + i],
                    corner_vertex[a + j],
                    corner_vertex[a + k],
                ]);
            });
        }
        let mut triangles = Vec::with_capacity(corners.len() * 3);
        let mut slot_ranges = Vec::with_capacity(by_slot.len());
        for (slot, list) in by_slot {
            let start = triangles.len() as u32;
            triangles.extend(list);
            slot_ranges.push((slot, start..triangles.len() as u32));
        }
        let mut edges = Vec::with_capacity(mesh.edges().len() * 2);
        let mut total_length = 0.0f64;
        for edge in mesh.edges() {
            let (a, b) = edge.ends();
            let (va, vb) = (
                point_vertex[a.get() as usize],
                point_vertex[b.get() as usize],
            );
            if va != u32::MAX && vb != u32::MAX {
                edges.extend([va, vb]);
                let (pa, pb) = (hot[va as usize].position, hot[vb as usize].position);
                total_length += f64::from(Vec3::from(pa).distance(Vec3::from(pb)));
            }
        }
        let edge_length = (total_length / (edges.len() / 2).max(1) as f64) as f32;
        // A heavy mesh's triangles and edges grouped by place, so only
        // the chunks in view need drawing (decision 0316).
        let chunks = Chunks::build(&hot, &mut triangles, &slot_ranges, &mut edges, chunking);
        Self {
            hot,
            cold,
            triangle_count: triangles.len() / 3,
            triangles,
            slot_ranges,
            edges,
            edge_length,
            groups,
            corner_vertex: Arc::new(corner_vertex),
            point_vertex,
            loose_points,
            vertex_point: Arc::new(vertex_point),
            split_vertices,
            hardness,
            lies: brought,
            chunks,
            uv_density: mesh::uvs::average_density(mesh).unwrap_or(0.0),
        }
    }

    /// How many layers of polygons lie over each other in one plane, less
    /// one: 0 in nearly every mesh ([`crate::layers`]).
    pub(crate) fn highest_layer(&self) -> u8 {
        let layers = self.lies.iter().map(|lie| (lie & 3) as u8);
        layers.max().unwrap_or(0)
    }

    /// Whether the polygons of `mesh`, whose points have moved, still lie
    /// as their vertices say, those over each other in one plane above
    /// all: if not, build it afresh, or two flicker while the view turns ([decision 0372](../../../docs/decisions/0372-marks-seen-on-any-model.md)).
    /// Looks through every polygon, so for a heavier mesh ask only once
    /// its points stay still; [`Self::can_follow`] asks for a light one.
    pub fn layers_still_right(&self, mesh: &Mesh) -> bool {
        self.lie_as(mesh, true)
    }

    /// [`Self::layers_still_right`]; the directions corners are shaded by
    /// are only looked at when they are `up_to_date` with the points.
    fn lie_as(&self, mesh: &Mesh, up_to_date: bool) -> bool {
        let lies = crate::layers::of(mesh);
        let (starts, _) = mesh.face_layout();
        let shaded = |k: usize| {
            let vertex = self.corner_vertex.get(k).map(|v| *v as usize);
            let hot = vertex.and_then(|v| self.hot.get(v));
            hot.map_or(Vec3::ZERO, |hot| Vec3::from(hot.normal))
        };
        (0..lies.len().max(self.lies.len())).all(|f| {
            let brought = self.lies.get(f).copied().unwrap_or(0);
            let lie = lies.get(f).copied().unwrap_or_default();
            if brought != 0 {
                return lie.whole() == brought;
            }
            let Some(pair) = starts.get(f..f + 2).filter(|_| up_to_date) else {
                return lie.layer() == 0;
            };
            let corners = (pair[0] as usize..pair[1] as usize).map(shaded);
            lie.for_corners(corners) == 0
        })
    }

    /// What decided where its shading breaks.
    pub fn hardness(&self) -> mesh::Hardness {
        self.hardness
    }

    /// How many triangles it has, whether or not the list is still held.
    pub fn triangle_count(&self) -> usize {
        self.triangle_count
    }

    /// What a simplified copy for drawing from afar is made from
    /// (decision 0316; see `simplified`), for a mesh heavy enough to
    /// gain from one: `mesh` is the shape the geometry shows now. Cheap
    /// (nothing is copied): the work is [`Simplifying::run`], on another
    /// thread. `None` for a lighter mesh.
    pub fn simplifying(&self, mesh: &Arc<Mesh>) -> Option<Simplifying> {
        self.simplifying_from(mesh, SIMPLIFY_FROM_TRIANGLES)
    }

    /// [`Self::simplifying`] for a mesh of `from_triangles` or more (the
    /// app's is [`SIMPLIFY_FROM_TRIANGLES`]; tests simplify small ones).
    pub fn simplifying_from(&self, mesh: &Arc<Mesh>, from_triangles: usize) -> Option<Simplifying> {
        let sized = self.edge_length.is_finite() && self.edge_length > 0.0;
        if self.triangle_count < from_triangles.max(1) || !sized {
            return None;
        }
        Some(Simplifying {
            mesh: Arc::clone(mesh),
            corner_vertex: Arc::clone(&self.corner_vertex),
            vertex_point: Arc::clone(&self.vertex_point),
            cell: self.edge_length * crate::simplified::CELL_EDGES,
            full_triangles: self.triangle_count,
        })
    }

    /// Whether moving points from where they are in `before` to `after`
    /// can be brought up to date with [`Self::moved`]: always for shading
    /// by the marks; by angle, only while no edge around them turns
    /// sharp or soft (otherwise build it afresh); never with custom
    /// normals.
    pub fn can_follow(&self, before: &Mesh, after: &Mesh, moved: &[VertexId]) -> bool {
        // Custom normals (decision 0148) are set, not worked out from the
        // points round them: build afresh.
        if mesh::custom_normals::has_custom_normals(after) {
            return false;
        }
        if after.face_count() <= LAYERS_AT_ONCE && !self.lie_as(after, false) {
            return false;
        }
        match self.hardness {
            mesh::Hardness::Marked => true,
            mesh::Hardness::ByAngle(angle) => {
                !mesh::moving_changes_hardness(before, after, moved, angle)
            }
        }
    }

    /// Brings the geometry up to date after `moved` points of the mesh it
    /// was made from moved to where they are in `mesh` (which must have
    /// the same faces: [`Mesh::same_structure`]). Only the vertices around
    /// them are worked out again, in the hot stream alone; returns the
    /// ranges of it to upload. The boxes of the chunks they reach follow
    /// ([`Self::chunks`]): exactly after a small move; after a big one (a
    /// sculpting dab) a box may be left a little too big, never too
    /// small, until [`Self::settle_boxes`]. Shaded by angle, check
    /// [`Self::can_follow`] first.
    pub fn moved(&mut self, mesh: &Mesh, moved: &[VertexId]) -> VertexUpdate {
        self.moved_exact_up_to(mesh, moved, EXACT_UP_TO)
    }

    /// Fits the boxes a big move left loose again, exactly
    /// ([`Chunks::loose`]): for when the points have stopped moving.
    /// Says whether any box was loose; the renderer then wants the boxes
    /// again ([`crate::ViewportRenderer::update_boxes`]).
    pub fn settle_boxes(&mut self) -> bool {
        self.chunks.settle(&self.hot)
    }

    /// [`Self::moved`], fitting the chunks' boxes exactly at once when at
    /// most `exact_up_to` vertices are written.
    pub(crate) fn moved_exact_up_to(
        &mut self,
        mesh: &Mesh,
        moved: &[VertexId],
        exact_up_to: usize,
    ) -> VertexUpdate {
        let (corner_vertex, split) = (&self.corner_vertex, &self.split_vertices);
        let chunks = &self.chunks;
        // Every point whose shading changes (the moved ones and those that
        // share a polygon with one), each turned polygon looked at once,
        // on every core ([`mesh::reshade_moved_in_parts`]): each of its
        // smooth groups' vertices with its place and new normal. Each
        // core also gathers where its vertices are now for the boxes of
        // their chunks, which follow them (decision 0316).
        let parts = mesh::reshade_moved_in_parts(
            mesh,
            &self.groups,
            moved,
            |points| (Vec::with_capacity(points), chunks.refitting()),
            |(out, refit): &mut (Vec<(u32, HotVertex)>, Refit), v, rep, normal| {
                let (Some(&vertex), Some(place)) =
                    (corner_vertex.get(rep as usize), mesh.position(v))
                else {
                    return;
                };
                let hot = HotVertex {
                    position: place.to_array(),
                    normal: normal.to_array(),
                };
                out.push((vertex, hot));
                chunks.moved(refit, vertex, hot.position);
                if !split.is_empty() {
                    for vertex in split.get(&rep).into_iter().flatten() {
                        out.push((*vertex, hot));
                        chunks.moved(refit, *vertex, hot.position);
                    }
                }
            },
        );
        let mut refit = chunks.refitting();
        let mut written = 0;
        let mut marks = Marks::new(self.hot.len());
        for (part, gathered) in parts {
            refit.join(&gathered);
            written += part.len();
            for (vertex, hot) in part {
                if let Some(slot) = self.hot.get_mut(vertex as usize) {
                    *slot = hot;
                    marks.set(vertex as usize);
                }
            }
        }
        // A moved point that no polygon uses has no shading: only its
        // place.
        if self.loose_points {
            let topology = mesh.topology();
            for v in moved {
                if !topology.vertex_faces(*v).is_empty() {
                    continue;
                }
                let vertex = self.point_vertex.get(v.get() as usize).copied();
                if let (Some(vertex), Some(place)) = (vertex, mesh.position(*v))
                    && let Some(slot) = self.hot.get_mut(vertex as usize)
                {
                    slot.position = place.to_array();
                    marks.set(vertex as usize);
                    self.chunks.moved(&mut refit, vertex, slot.position);
                    written += 1;
                }
            }
        }
        // A small move's boxes are fitted exactly at once; a dab's are
        // left loose where that would mean reading the vertices that
        // stayed ([`Self::settle_boxes`]).
        self.chunks
            .refit(&self.hot, &marks, &refit, written <= exact_up_to);
        VertexUpdate {
            hot: marks.ranges(std::mem::size_of::<HotVertex>()),
            cold: Vec::new(),
        }
    }

    /// Shows each point's mask (decision 0310), `shade` by point slot (0
    /// free to 255 fully masked), in its vertices' colour's alpha, which
    /// a matcap darkens by ([`SurfaceDraw::Matcap`]'s `masked`): for every
    /// point, or only `points` (those whose value changed). `mesh` is the
    /// shape it was made from. Only the cold stream changes; returns the
    /// ranges of it to upload.
    pub fn shade_points(
        &mut self,
        mesh: &Mesh,
        shade: &[u8],
        points: Option<&[VertexId]>,
    ) -> VertexUpdate {
        let alpha = |point: u32| 255 - shade.get(point as usize).copied().unwrap_or(0);
        // Many points (a mask inverted): every vertex in one pass, on
        // every core, is quicker than finding each one's (decision 0313).
        let points = points.filter(|p| p.len() <= mesh.point_slot_count() / 8);
        let Some(points) = points else {
            let vertex_point = &self.vertex_point;
            mesh::parallel::each_part_mut(&mut self.cold, MASK_PER_THREAD, |first, part| {
                let points = vertex_point.get(first..).unwrap_or_default();
                for (cold, point) in part.iter_mut().zip(points) {
                    cold.colour[3] = alpha(*point);
                }
            });
            return VertexUpdate {
                hot: Vec::new(),
                cold: std::iter::once(0..self.cold.len()).collect(),
            };
        };
        let (starts, corners) = mesh.face_layout();
        let topology = mesh.topology();
        let mut marks = Marks::new(self.cold.len());
        let mut shade_vertex = |vertex: u32, point: VertexId| {
            if let Some(cold) = self.cold.get_mut(vertex as usize) {
                cold.colour[3] = alpha(point.get());
                marks.set(vertex as usize);
            }
        };
        for v in points {
            for face in topology.vertex_faces(*v) {
                let f = face.get() as usize;
                let range = starts[f] as usize..starts[f + 1] as usize;
                for (k, corner) in corners[range.clone()].iter().enumerate() {
                    if corner == v {
                        shade_vertex(self.corner_vertex[range.start + k], *v);
                    }
                }
            }
            if let Some(&vertex) = self.point_vertex.get(v.get() as usize)
                && vertex != u32::MAX
            {
                shade_vertex(vertex, *v);
            }
        }
        VertexUpdate {
            hot: Vec::new(),
            cold: marks.ranges(std::mem::size_of::<ColdVertex>()),
        }
    }

    /// Lets go of the triangle and edge lists once they are on the GPU:
    /// moving points never changes them, and on a heavy shape they take
    /// a lot of memory.
    pub fn forget_indices(&mut self) {
        self.triangles = Vec::new();
        self.edges = Vec::new();
    }
}

/// Up to this many polygons a mesh's layers are looked at with every move
/// of its points ([`MeshGeometry::can_follow`]).
pub const LAYERS_AT_ONCE: usize = 2_000;

/// The two streams while a geometry is being made, with the point each
/// vertex is at.
#[derive(Default)]
struct Streams {
    hot: Vec<HotVertex>,
    cold: Vec<ColdVertex>,
    vertex_point: Vec<u32>,
}

impl Streams {
    /// Adds a vertex at `point`; gives its number.
    fn push(&mut self, point: VertexId, vertex: MeshVertex) -> u32 {
        self.hot.push(vertex.hot());
        self.cold.push(vertex.cold());
        self.vertex_point.push(point.get());
        self.hot.len() as u32 - 1
    }
}

/// How one object's mesh is drawn this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshDraw {
    /// Which mesh (as given to [`crate::ViewportRenderer::set_mesh`]).
    pub key: u64,
    /// Where it is in the world.
    pub model: Mat4,
    /// Its edges' colour, linear space with alpha.
    pub edge_color: [f32; 4],
    /// Whether to draw its edges at all (they can be left out when they
    /// would be too dense to see).
    pub edges: bool,
    /// Whether to draw its faces (and find them under the mouse). Off for
    /// a cutter, drawn as an outline only (decision 0135).
    pub faces: bool,
    /// Whether to show every point as a small dot, and how: colour (linear,
    /// with alpha) and size in pixels.
    pub points: Option<([f32; 4], f32)>,
    /// How faint a dense wireframe may fade, seen from afar (0: away
    /// entirely; a selected object keeps a little of its colour).
    pub faintest: f32,
    /// Its materials' colours by slot ([`palette`]): all 0 for the
    /// standard surface colour.
    pub palette: Palette,
    /// What its surface shows (decision 0102).
    pub surface: SurfaceDraw,
    /// Its outline (decision 0201): colour (linear, with alpha) and width
    /// in centimetres, drawn from the shell given to
    /// [`crate::ViewportRenderer::set_outline`] under the same key.
    pub outline: Option<([f32; 4], f32)>,
    /// Whether the object is selected and outlined round its surfaces
    /// (decision 0220; [`crate::FrameSetup::selection_outline`]).
    pub selected: bool,
    /// Always drawn from its full shape, never from its simplified copy
    /// (decision 0316, [`crate::FrameSetup::simplified_below`]): for an object
    /// whose points, edges or polygons are picked out or worked on, so
    /// that what the overlay draws on its surface lies on the surface
    /// drawn.
    pub full_detail: bool,
}

/// What a surface shows: its colours, a checker laid on by its UVs, or
/// how much its UVs stretch (decision 0102), or its painting (decision
/// 0177).
// The painted variant carries a key per material slot; copying it with
// each draw costs nothing next to drawing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SurfaceDraw {
    /// Its materials' colours.
    #[default]
    Plain,
    /// A checker of `squares` squares across the texture.
    Checker {
        /// How many squares across.
        squares: f32,
    },
    /// Green where the UVs are even, through yellow to red where they
    /// stretch one way or are twice too big or small against `density`
    /// (the object's texel density, texture widths per centimetre).
    Stretch {
        /// What each spot's density is compared with.
        density: f32,
        /// Which part is shown (decision 0244): 0 both, 1 how much it
        /// stretches one way more than the other (its angles), 2 how far
        /// its size is off.
        part: u32,
    },
    /// The numbered checker image (decision 0107), laid on by the UVs:
    /// the image given to `ViewportRenderer::set_grid_image`, its colours
    /// turned `hue` of the way round the colour wheel (0 as given; decision
    /// 0243 gives each object its own).
    NumberedChecker {
        /// How far round the colour wheel, 0 to 1.
        hue: f32,
    },
    /// The painted textures (decision 0177), laid on by the UVs over the
    /// materials' colours: each material slot's texture by its key (as
    /// given to `ViewportRenderer::set_paint_texture`), 0 for none.
    Painted {
        /// The texture key of each material slot, 0 for none.
        textures: [u64; PALETTE_SIZE],
        /// How the painting is lit (decision 0198).
        preview: PaintPreview,
        /// How far the light is turned round the model, in radians: the
        /// realistic preview's sun (decision 0207), and the Lit and Toon
        /// key light too (the Material mode's preview, decision 0291).
        light: f32,
        /// How deep the height channel's full range is, in the world
        /// (decision 0211): 0 shows no bumps.
        bump: f32,
        /// How bright the glow is, 1 as painted (the texture set's glow
        /// strength).
        glow: f32,
        /// What surrounds the model in the realistic preview: 0 studio
        /// lights, 1 outdoors, 2 sunset.
        environment: u32,
        /// The realistic preview's exposure, in stops.
        exposure: f32,
        /// Whether the surface is cut away where the painted texture's
        /// alpha is under a half: an alpha card in the Material mode's
        /// preview (decision 0276). Painted sets in the scene aren't (their
        /// alpha is where paint is).
        cut_out: bool,
    },
    /// The vertex colours (decision 0205) over the materials' colours.
    VertexColours,
    /// A matcap (decision 0304): lit as a small ball of one material seen
    /// from the front, so a sculpt's forms read clearly. `look`: 0 clay,
    /// 1 red wax, 2 pale stone, 3 studio clay, 4 warm skin (`matcaps`).
    Matcap {
        /// Which matcap.
        look: u8,
        /// Whether its vertices' colour alpha holds a mask to darken by
        /// (decision 0310, [`MeshGeometry::shade_points`]).
        masked: bool,
    },
}

/// How a painted surface is lit and shown (decision 0198): the ways a
/// painter checks a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaintPreview {
    /// The viewport's soft studio light.
    #[default]
    Lit,
    /// The texture's own colours, no light: as most hand-painted games
    /// show them.
    Unlit,
    /// Cel shading: a lit band and a shaded band with a hard edge.
    Toon,
    /// Close to Godot's standard look: a sun, the sky's light and its
    /// Filmic tone mapping.
    Godot,
    /// The texture's colours as greys, to check light and dark.
    Values,
    /// The texture's colours blurred, as if squinting: big shapes and
    /// colours only.
    Squint,
    /// Godot's look with its toon diffuse: the sun's light in a step.
    GodotToon,
    /// Realistic: lit by a turnable light and the sky, with the realism
    /// channels (roughness, metal, glow; decision 0207).
    Realistic,
    /// The roughness channel as greys (white rough, black smooth).
    Roughness,
    /// The metal channel as greys (white metal).
    Metal,
    /// The height channel as greys (white raised, mid-grey flat, black
    /// sunk; decision 0213).
    Height,
    /// Only the glow, its colour on black (decision 0213).
    Glow,
}

impl PaintPreview {
    /// Whether painted glow spills round itself in it (decision 0316):
    /// where the light is an engine's, Realistic and both Godot looks.
    pub fn spreads_glow(self) -> bool {
        matches!(self, Self::Godot | Self::GodotToon | Self::Realistic)
    }

    /// Its number in the shader.
    fn index(self) -> f32 {
        match self {
            Self::Lit => 0.0,
            Self::Unlit => 1.0,
            Self::Toon => 2.0,
            Self::Godot => 3.0,
            Self::Values => 4.0,
            Self::Squint => 5.0,
            Self::GodotToon => 6.0,
            Self::Realistic => 7.0,
            Self::Roughness => 8.0,
            Self::Metal => 9.0,
            Self::Height => 10.0,
            Self::Glow => 11.0,
        }
    }
}

impl SurfaceDraw {
    fn uniform(self) -> [f32; 4] {
        match self {
            Self::Plain => [0.0; 4],
            Self::Checker { squares } => [1.0, squares, 0.0, 0.0],
            Self::Stretch { density, part } => [2.0, 0.0, density, part.min(2) as f32],
            Self::NumberedChecker { hue } => [
                3.0,
                if hue.is_finite() {
                    hue.rem_euclid(1.0)
                } else {
                    0.0
                },
                0.0,
                0.0,
            ],
            Self::Painted {
                preview,
                light,
                bump,
                ..
            } => [4.0, light, bump, preview.index()],
            Self::VertexColours => [5.0, 0.0, 0.0, 0.0],
            Self::Matcap { look, masked } => [
                6.0,
                f32::from(look.min(crate::matcaps::MATCAPS - 1)),
                if masked { 1.0 } else { 0.0 },
                0.0,
            ],
        }
    }
}

/// How many material slots an object's palette holds
/// ([`mesh::material::MAX_SLOTS`]).
pub const PALETTE_SIZE: usize = mesh::material::MAX_SLOTS as usize;

/// An object's material colours by slot, each as sRGB bytes (red in the
/// lowest byte, then green, blue and 255): small enough to send with
/// every drawn object. 0 means the standard surface colour.
pub type Palette = [u32; PALETTE_SIZE];

/// The palette for materials of `colors` (sRGB, 0 to 1, by slot). Slots
/// past the last use the first colour, as an export does. No colours:
/// the standard surface colour everywhere.
pub fn palette(colors: &[[f32; 3]]) -> Palette {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u32;
    let pack = |[r, g, b]: [f32; 3]| byte(r) | byte(g) << 8 | byte(b) << 16 | 255 << 24;
    let mut out = [0; PALETTE_SIZE];
    if let Some(first) = colors.first() {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = pack(*colors.get(i).unwrap_or(first));
        }
    }
    out
}

/// What the shaders read about one drawn object.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct ObjectUniforms {
    model: [[f32; 4]; 4],
    /// The model matrix's inverse transposed, for normals.
    normal: [[f32; 4]; 4],
    edge_color: [f32; 4],
    point_color: [f32; 4],
    /// x: point size in pixels; y: -1 when the placement mirrors the
    /// shape (turning its faces inside out), else 1; z: the average edge
    /// length in the world (for fading dense wireframes); w: how faint
    /// they may fade.
    options: [f32; 4],
    /// What the surface shows (`SurfaceDraw`): x: 0 plain, 1 checker, 2
    /// stretch, 3 the numbered checker, 4 painted; y: checker squares
    /// across; z: the density compared with; w: the paint preview.
    surface: [f32; 4],
    /// The outline (decision 0201): its colour (rgb) and width in
    /// centimetres (w).
    outline: [f32; 4],
    /// x: 1 for a selected object, outlined (decision 0220), plus 2 for
    /// a painted surface cut out by its alpha (decision 0276); y: how
    /// bright a painted glow is; z: the realistic preview's surroundings;
    /// w: its exposure in stops.
    marks: [f32; 4],
    /// x: its level (`leads`): how many times over its faces are brought a
    /// hair nearer.
    lead: [f32; 4],
    /// The material colours, four slots to a row.
    materials: [[u32; 4]; PALETTE_SIZE / 4],
}

impl ObjectUniforms {
    /// The same object at `level` (`leads`).
    pub(crate) fn at_level(mut self, level: u8) -> Self {
        self.lead[0] = f32::from(level);
        self
    }

    pub(crate) fn new(draw: &MeshDraw, edge_length: f32) -> Self {
        let scale = (draw.model.x_axis.truncate().length()
            + draw.model.y_axis.truncate().length()
            + draw.model.z_axis.truncate().length())
            / 3.0;
        let normal = Mat4::from_mat3(Mat3::from_mat4(draw.model).inverse().transpose());
        let (point_color, size) = draw.points.unwrap_or(([0.0; 4], 0.0));
        Self {
            model: draw.model.to_cols_array_2d(),
            normal: normal.to_cols_array_2d(),
            edge_color: draw.edge_color,
            point_color,
            options: [
                size,
                if draw.model.determinant() < 0.0 {
                    -1.0
                } else {
                    1.0
                },
                edge_length * scale,
                draw.faintest,
            ],
            surface: match draw.surface {
                // The density in the world: the placement's scale spreads it.
                SurfaceDraw::Stretch { density, part } => SurfaceDraw::Stretch {
                    density: density / scale.max(1e-9),
                    part,
                }
                .uniform(),
                other => other.uniform(),
            },
            outline: draw
                .outline
                .map_or([0.0; 4], |(c, width)| [c[0], c[1], c[2], width]),
            marks: [
                if draw.selected { 1.0 } else { 0.0 }
                    + match draw.surface {
                        SurfaceDraw::Painted { cut_out: true, .. } => 2.0,
                        _ => 0.0,
                    },
                match draw.surface {
                    SurfaceDraw::Painted { glow, .. } => glow.max(0.0),
                    _ => 1.0,
                },
                match draw.surface {
                    SurfaceDraw::Painted { environment, .. } => environment as f32,
                    _ => 0.0,
                },
                match draw.surface {
                    SurfaceDraw::Painted { exposure, .. } if exposure.is_finite() => exposure,
                    _ => 0.0,
                },
            ],
            lead: [0.0; 4],
            materials: std::array::from_fn(|row| {
                std::array::from_fn(|i| draw.palette[row * 4 + i])
            }),
        }
    }
}

#[cfg(test)]
mod heavy_check;
#[cfg(test)]
mod tests;
