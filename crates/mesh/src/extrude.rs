//! Extruding and insetting: the first operations that add points and
//! polygons rather than only moving them ([decision 0038](../../../docs/decisions/0038-extrude-and-inset.md)).
//!
//! - **Extrude polygons** ([`extrude_polygons`]): the polygons move out
//!   along their facing, and a wall of new four-sided polygons joins
//!   their old border to the new one.
//! - **Extrude edges** ([`extrude_edges`]): edges on an open border grow
//!   a new strip of polygons outward, flat with the polygon they belong
//!   to, like pulling more cloth off the edge of a sheet.
//! - **Inset** ([`inset_polygons`]): the polygons shrink inward, flat
//!   where they are, leaving a ring of new polygons around them.
//!
//! [`Grouping`] says whether neighbouring polygons (or edges joined at a
//! point) work as one piece or each on its own.
//!
//! **Ids stay put.** Each extruded or inset polygon keeps its id (it gets
//! new corners), so what was selected is still selected afterwards and
//! pressing the key again carries on from there. New points and polygons
//! get the next free ids, in a fixed order, so replaying an edit gives
//! exactly the same ids.
//!
//! **Even thickness.** Where several polygons meet at a point, the point
//! moves along their average facing, a little further where they meet at
//! an angle, so every polygon ends up the full distance away (at most
//! four times as far, at very sharp corners).
//!
//! **Hard edges carry over.** The new border copies the old border's hard
//! edges, and a wall's upright edge is hard where a hard border edge meets
//! it, so an extruded cube stays crisp and an extruded sphere stays smooth.
//!
//! **Attributes carry over** through the [`Builder`]: new points copy the
//! point they came from, walls are like the polygon they came from (its
//! material slot, say), their corners copy that polygon's corners, and the
//! new border takes the old border's edge values (seams as well as hard
//! edges).

use crate::builder::{Builder, CornerFrom, PointFrom};
use crate::edit::Outcome;
use crate::polygon::sides;
use crate::topology::Topology;
use crate::{EdgeKey, FaceId, Mesh, VertexId};
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Whether neighbouring polygons (or edges) work as one piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Grouping {
    /// Polygons that share an edge (or edges that share a point) move as
    /// one piece: a block pulled out of a wall.
    #[default]
    Together,
    /// Every polygon (or edge) on its own: a separate bump for each.
    Separate,
}

/// The smallest cosine used when keeping thickness even: a point never
/// moves more than four times the distance.
const MIN_COS: f32 = 0.25;

/// The direction a point moves so that each of `directions` (unit
/// vectors: the facings of the polygons around it, say) ends up a whole
/// step away: their average, lengthened where they spread apart. Zero if
/// there is no direction to go.
fn even_direction(directions: &[Vec3]) -> Vec3 {
    let sum: Vec3 = directions.iter().copied().sum();
    let Some(direction) = sum.try_normalize() else {
        // They cancel out (a sliver folded flat): take any one of them.
        return directions
            .iter()
            .find_map(|d| d.try_normalize())
            .unwrap_or(Vec3::ZERO);
    };
    let cos = directions
        .iter()
        .filter(|d| d.length_squared() > 0.0)
        .map(|d| direction.dot(*d))
        .fold(1.0_f32, f32::min);
    direction / cos.max(MIN_COS)
}

/// The polygons of `faces` that are in the mesh, sorted and each once, and
/// how many listed weren't.
fn existing_faces(mesh: &Mesh, faces: &[FaceId]) -> (Vec<FaceId>, usize) {
    let mut found = BTreeSet::new();
    let mut missing = 0;
    for face in faces {
        if mesh.face(*face).is_some() {
            found.insert(*face);
        } else if !found.contains(face) {
            missing += 1;
        }
    }
    (found.into_iter().collect(), missing)
}

/// `faces` split into the pieces that work together: polygons joined by
/// an edge (`Together`), or each alone (`Separate`).
fn face_regions(topology: &Topology, faces: &[FaceId], grouping: Grouping) -> Vec<Vec<FaceId>> {
    if grouping == Grouping::Separate {
        return faces.iter().map(|f| vec![*f]).collect();
    }
    let chosen: BTreeSet<FaceId> = faces.iter().copied().collect();
    let mut seen = BTreeSet::new();
    let mut regions = Vec::new();
    for start in faces {
        if !seen.insert(*start) {
            continue;
        }
        let mut region = Vec::new();
        let mut stack = vec![*start];
        while let Some(face) = stack.pop() {
            region.push(face);
            for edge in topology.face_edges(face) {
                for other in topology.edge_faces(*edge) {
                    if chosen.contains(&other) && seen.insert(other) {
                        stack.push(other);
                    }
                }
            }
        }
        region.sort_unstable();
        regions.push(region);
    }
    regions
}

/// How a piece of polygons is put together.
struct Region {
    faces: Vec<FaceId>,
    /// The sides on the piece's border, each as its polygon runs along it.
    border: Vec<(FaceId, VertexId, VertexId)>,
    /// Edges with the piece on both sides.
    inner: Vec<EdgeKey>,
    /// Every corner point of the piece, and whether it lies on the border.
    points: BTreeMap<VertexId, bool>,
}

impl Region {
    fn new(mesh: &Mesh, faces: Vec<FaceId>) -> Self {
        let mut uses: BTreeMap<EdgeKey, usize> = BTreeMap::new();
        let mut points = BTreeMap::new();
        for face in &faces {
            let corners = mesh.face(*face).unwrap_or_default();
            for (a, b) in sides(corners) {
                *uses.entry(EdgeKey::new(a, b)).or_default() += 1;
            }
            for v in corners {
                points.insert(*v, false);
            }
        }
        let mut border = Vec::new();
        for face in &faces {
            for (a, b) in sides(mesh.face(*face).unwrap_or_default()) {
                if uses.get(&EdgeKey::new(a, b)) == Some(&1) {
                    border.push((*face, a, b));
                    points.insert(a, true);
                    points.insert(b, true);
                }
            }
        }
        let inner = uses
            .into_iter()
            .filter(|(_, n)| *n >= 2)
            .map(|(e, _)| e)
            .collect();
        Self {
            faces,
            border,
            inner,
            points,
        }
    }

    /// Gives the piece's polygons their new corners (`map`), and carries
    /// hard edges inside the piece over to the new corners.
    fn rewire(&self, build: &mut Builder, map: &BTreeMap<VertexId, VertexId>) {
        let to = |v: VertexId| map.get(&v).copied().unwrap_or(v);
        for face in &self.faces {
            let corners: Vec<VertexId> = build
                .original()
                .face(*face)
                .unwrap_or_default()
                .iter()
                .map(|v| to(*v))
                .collect();
            // Can't fail: the same number of distinct, existing corners.
            // Corner values stay with their corners.
            let _ = build.mesh().replace_corners(*face, &corners);
        }
        for edge in &self.inner {
            let (a, b) = edge.ends();
            build.move_edge(*edge, to(a), to(b));
        }
    }

    /// Adds a four-sided polygon along each border side, from the old
    /// border to the new one, and copies the border's hard edges to the
    /// new border. With `hard_uprights`, a wall's upright edge is hard
    /// where a hard border edge meets it.
    fn walls(&self, build: &mut Builder, map: &BTreeMap<VertexId, VertexId>, hard_uprights: bool) {
        let mut hard_points = BTreeSet::new();
        for (face, a, b) in &self.border {
            let (Some(x), Some(y)) = (map.get(a), map.get(b)) else {
                continue;
            };
            // The wall is like the polygon it grew from; its corners copy
            // that polygon's corners at the same points.
            let corners = [
                (*a, CornerFrom::Copy(*face, *a)),
                (*b, CornerFrom::Copy(*face, *b)),
                (*y, CornerFrom::Copy(*face, *b)),
                (*x, CornerFrom::Copy(*face, *a)),
            ];
            build.face(&corners, Some(*face));
            build.copy_edge(EdgeKey::new(*a, *b), *x, *y);
            if build.original().is_hard(*a, *b) {
                hard_points.insert(*a);
                hard_points.insert(*b);
            }
        }
        if hard_uprights {
            for v in hard_points {
                if let Some(copy) = map.get(&v) {
                    build.mesh().set_hard(v, *copy, true);
                }
            }
        }
    }
}

/// Extrudes `faces` by `distance` (in the mesh's own units; negative
/// pushes them in), as one piece where they touch or each on its own
/// (`grouping`). The polygons keep their ids; the walls are new.
///
/// With [`Grouping::Together`], a point inside the piece (every polygon
/// around it chosen, and not on its border) simply moves; points on the
/// border get a copy that moves, and the old point stays for the walls.
/// A piece covering a whole closed shape has no border, so it grows (or
/// shrinks) instead.
///
/// Polygons not in the mesh are counted as missing. A distance that isn't
/// a number changes nothing.
pub fn extrude_polygons(
    mesh: &mut Mesh,
    faces: &[FaceId],
    distance: f32,
    grouping: Grouping,
) -> Outcome {
    let (faces, missing) = existing_faces(mesh, faces);
    let outcome = Outcome {
        matched: faces.len(),
        missing,
        skipped: 0,
    };
    if faces.is_empty() || !distance.is_finite() {
        return outcome;
    }
    let original = mesh.clone();
    let topology = original.topology();
    let mut build = Builder::new(&original, mesh);
    for faces in face_regions(topology, &faces, grouping) {
        let region = Region::new(&original, faces);
        let chosen: BTreeSet<FaceId> = region.faces.iter().copied().collect();
        // Each point's facings, from the piece's polygons around it.
        let mut facings: BTreeMap<VertexId, Vec<Vec3>> = BTreeMap::new();
        for face in &region.faces {
            let normal = original.face_normal(*face);
            for v in original.face(*face).unwrap_or_default() {
                facings.entry(*v).or_default().push(normal);
            }
        }
        let mut map = BTreeMap::new();
        for (v, on_border) in &region.points {
            let Some(at) = original.position(*v) else {
                continue;
            };
            let offset = even_direction(facings.get(v).map_or(&[][..], Vec::as_slice)) * distance;
            let to = if (at + offset).is_finite() {
                at + offset
            } else {
                at
            };
            // A point shared with a polygon outside the piece must stay
            // for that polygon.
            let shared = topology
                .vertex_faces(*v)
                .iter()
                .any(|f| !chosen.contains(f));
            if *on_border || shared {
                map.insert(*v, build.point(to, PointFrom::Copy(*v)));
            } else {
                build.mesh().set_position(*v, to);
            }
        }
        region.rewire(&mut build, &map);
        region.walls(&mut build, &map, true);
    }
    outcome
}

/// Which way an extrude goes ([decision 0070](../../../docs/decisions/0070-extrude-freedom.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ExtrudeDirection {
    /// Each piece goes straight out, every point the same way: along the
    /// piece's average facing (its polygons' facings weighted by their
    /// size). The end keeps the piece's shape.
    #[default]
    Straight,
    /// Each point moves along its own facing (the piece's polygons around
    /// it), so the end follows the surface's curve at an even thickness:
    /// the first extrude's way ([decision 0038](../../../docs/decisions/0038-extrude-and-inset.md)),
    /// and how extrudes saved before file format 17 still work.
    AlongNormals,
    /// Straight along the shape's own X axis, out the way the piece faces.
    AlongX,
    /// Straight along the shape's own Y axis, out the way the piece faces.
    AlongY,
    /// Straight along the shape's own Z axis, out the way the piece faces.
    AlongZ,
}

impl ExtrudeDirection {
    /// Every direction, in the order the interface lists them.
    pub const ALL: [Self; 5] = [
        Self::Straight,
        Self::AlongNormals,
        Self::AlongX,
        Self::AlongY,
        Self::AlongZ,
    ];

    /// The axis it goes along, if it goes along one.
    pub fn axis(self) -> Option<Vec3> {
        match self {
            Self::AlongX => Some(Vec3::X),
            Self::AlongY => Some(Vec3::Y),
            Self::AlongZ => Some(Vec3::Z),
            Self::Straight | Self::AlongNormals => None,
        }
    }
}

/// The most rows (steps) one extrude makes.
pub const MAX_EXTRUDE_STEPS: u32 = 64;
/// The largest end size, as a share of the start (1000%).
pub const MAX_END_SIZE: f32 = 10.0;

/// How an extrude is shaped beyond its distance (decision 0070): which way
/// it goes, how big its end is, how many rows its walls have, and whether
/// its end is made flat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtrudeShape {
    /// Which way it goes.
    pub direction: ExtrudeDirection,
    /// The end's size across the way it goes, as a share of the start's
    /// (1 the same, 0.5 half, 0 a point), around the end's middle.
    pub end_size: f32,
    /// How many rows the walls have, 1 to [`MAX_EXTRUDE_STEPS`].
    pub steps: u32,
    /// Whether the end is laid flat, square to the way it goes.
    pub flat_end: bool,
}

impl Default for ExtrudeShape {
    /// Straight out, the end the same size, one row, not flattened.
    fn default() -> Self {
        Self {
            direction: ExtrudeDirection::Straight,
            end_size: 1.0,
            steps: 1,
            flat_end: false,
        }
    }
}

impl ExtrudeShape {
    /// How every extrude worked before decision 0070: each point along
    /// its own facing, nothing else. Extrudes saved before file format 17
    /// keep it, so they keep their shape.
    pub const EARLIER: Self = Self {
        direction: ExtrudeDirection::AlongNormals,
        end_size: 1.0,
        steps: 1,
        flat_end: false,
    };

    /// The same shape with its numbers brought into range: an end size of
    /// 0 to [`MAX_END_SIZE`] (1 if not a number), 1 to
    /// [`MAX_EXTRUDE_STEPS`] steps.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            end_size: if self.end_size.is_finite() {
                self.end_size.clamp(0.0, MAX_END_SIZE)
            } else {
                1.0
            },
            steps: self.steps.clamp(1, MAX_EXTRUDE_STEPS),
            ..self
        }
    }
}

/// Twice a polygon's area, along its facing (Newell's method).
fn facing_by_size(mesh: &Mesh, face: FaceId) -> Vec3 {
    let points: Vec<Vec3> = mesh
        .face(face)
        .unwrap_or_default()
        .iter()
        .filter_map(|v| mesh.position(*v))
        .collect();
    let middle = points.iter().copied().sum::<Vec3>() / points.len().max(1) as f32;
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| (*a - middle).cross(*b - middle))
        .sum()
}

/// Where each point of a piece ends up when extruded by `distance` with
/// `shape`, worked out on the shape before the extrude.
fn piece_ends(
    mesh: &Mesh,
    piece: &[FaceId],
    distance: f32,
    shape: &ExtrudeShape,
) -> BTreeMap<VertexId, Vec3> {
    let sum = piece.iter().map(|f| facing_by_size(mesh, *f)).sum::<Vec3>();
    let total: f32 = piece
        .iter()
        .map(|f| facing_by_size(mesh, *f).length())
        .sum();
    // A piece whose facings cancel out (a closed band round a cylinder,
    // a whole shape) has no way "straight out": its average points
    // nowhere in particular, and the piece would slide sideways. It goes
    // out along its normals instead.
    let no_way_out = shape.direction == ExtrudeDirection::Straight && sum.length() < 0.15 * total;
    let facing = sum
        .try_normalize()
        .or_else(|| piece.first().map(|f| mesh.face_normal(*f)))
        .unwrap_or(Vec3::Z);
    // The way the end goes as a whole (for its size and flattening).
    let way = match shape.direction.axis() {
        Some(axis) if axis.dot(facing) < 0.0 => -axis,
        Some(axis) => axis,
        None => facing,
    };
    let mut facings: BTreeMap<VertexId, Vec<Vec3>> = BTreeMap::new();
    for face in piece {
        let normal = mesh.face_normal(*face);
        for v in mesh.face(*face).unwrap_or_default() {
            facings.entry(*v).or_default().push(normal);
        }
    }
    let moved: BTreeMap<VertexId, (Vec3, Vec3)> = facings
        .iter()
        .filter_map(|(v, around)| {
            let at = mesh.position(*v)?;
            let offset = match shape.direction {
                ExtrudeDirection::AlongNormals => even_direction(around) * distance,
                _ if no_way_out => even_direction(around) * distance,
                _ => way * distance,
            };
            Some((*v, (at, at + offset)))
        })
        .collect();
    if moved.is_empty() {
        return BTreeMap::new();
    }
    let centre = moved.values().map(|(_, end)| *end).sum::<Vec3>() / moved.len() as f32;
    moved
        .into_iter()
        .map(|(v, (at, end))| {
            let q = end - centre;
            let along = q.dot(way);
            let across = q - way * along;
            let along = if shape.flat_end { 0.0 } else { along };
            let shaped = centre + across * shape.end_size + way * along;
            let place = if shaped.is_finite() {
                shaped
            } else if end.is_finite() {
                end
            } else {
                at
            };
            (v, place)
        })
        .collect()
}

/// Names the points of an extrude made ring by ring by where they are in
/// it, not by which ring was made first (decision 0324): the end has the
/// names an extrude of one ring gives it, and the rings between are named
/// after how far along they are: ring `k` is `k` of `parts` of the way (a
/// bend's rows come before its straight end, so they count on their own).
/// `follow` holds each piece's points in every ring, from the ring before;
/// `first` is the first new polygon.
fn name_rings(
    mesh: &mut Mesh,
    follow: &[Vec<BTreeMap<VertexId, VertexId>>],
    parts: usize,
    first: usize,
) {
    if !mesh.names.naming() {
        return;
    }
    let mut rows = Vec::new();
    for rings in follow {
        let Some((start, on)) = rings.split_first() else {
            continue;
        };
        if on.is_empty() {
            continue;
        }
        // A point that only moved is in every ring under one number.
        for (_, copy) in start.iter().filter(|(from, to)| from != to) {
            let mut id = *copy;
            let Some(end) = mesh.point_name(id) else {
                continue;
            };
            for (k, ring) in on.iter().enumerate() {
                let share = (k + 1) as f32 / parts.max(1) as f32;
                rows.push((id, end, Some(share)));
                id = ring.get(&id).copied().unwrap_or(id);
            }
            rows.push((id, end, None));
        }
    }
    if !rows.is_empty() {
        mesh.rename_rows(&rows, first);
    }
}

/// Extrudes `faces` by `distance` (in the mesh's own units; negative
/// pushes them in) shaped by `shape` ([decision 0070](../../../docs/decisions/0070-extrude-freedom.md)):
/// which way each piece goes, how big its end is, how many rows its walls
/// have, and whether its end is flat. Pieces are as in
/// [`extrude_polygons`] (`grouping`), and so are ids, values and hard
/// edges. With [`ExtrudeShape::EARLIER`] this is exactly
/// [`extrude_polygons`].
///
/// The walls are built as `steps` rings, then every point is placed: each
/// ring evenly between the start and the end, so a smaller end tapers
/// the walls in a straight line.
///
/// Polygons not in the mesh are counted as missing. A distance that isn't
/// a number changes nothing.
pub fn extrude_shaped(
    mesh: &mut Mesh,
    faces: &[FaceId],
    distance: f32,
    grouping: Grouping,
    shape: ExtrudeShape,
) -> Outcome {
    let shape = shape.clamped();
    if shape == ExtrudeShape::EARLIER {
        return extrude_polygons(mesh, faces, distance, grouping);
    }
    let (faces, missing) = existing_faces(mesh, faces);
    let outcome = Outcome {
        matched: faces.len(),
        missing,
        skipped: 0,
    };
    if faces.is_empty() || !distance.is_finite() {
        return outcome;
    }
    let original = mesh.clone();
    let pieces = face_regions(original.topology(), &faces, grouping);
    let ends: Vec<BTreeMap<VertexId, Vec3>> = pieces
        .iter()
        .map(|piece| piece_ends(&original, piece, distance, &shape))
        .collect();
    // Build the rings first (where they go is set afterwards), following
    // each piece's points to their copy in every ring through its
    // polygons' corners, which keep their order. Pieces are followed
    // apart: polygons extruded each on their own copy a shared point once
    // for each.
    let steps = shape.steps as usize;
    let mut follow: Vec<Vec<BTreeMap<VertexId, VertexId>>> =
        vec![Vec::with_capacity(steps); pieces.len()];
    for _ in 0..steps {
        let before: BTreeMap<FaceId, Vec<VertexId>> = faces
            .iter()
            .map(|f| (*f, mesh.face(*f).unwrap_or_default().to_vec()))
            .collect();
        extrude_polygons(mesh, &faces, 0.0, grouping);
        for (piece, rings) in pieces.iter().zip(&mut follow) {
            let mut step = BTreeMap::new();
            for face in piece {
                let old = before.get(face).map_or(&[][..], Vec::as_slice);
                for (a, b) in old.iter().zip(mesh.face(*face).unwrap_or_default()) {
                    step.insert(*a, *b);
                }
            }
            rings.push(step);
        }
    }
    name_rings(mesh, &follow, steps, original.face_slots().len());
    for (rings, ends) in follow.iter().zip(&ends) {
        for (v, end) in ends {
            let Some(at) = original.position(*v) else {
                continue;
            };
            let mut id = *v;
            for (k, step) in rings.iter().enumerate() {
                id = step.get(&id).copied().unwrap_or(id);
                let share = (k + 1) as f32 / steps as f32;
                mesh.set_position(id, at.lerp(*end, share));
            }
        }
    }
    outcome
}

/// Insets `faces` by `distance` (in the mesh's own units, inward; negative
/// grows them outward), as one piece where they touch or each on its own
/// (`grouping`). The polygons keep their ids and their plane; the ring
/// around them is new.
///
/// Only the piece's border moves in: points inside a piece stay where they
/// are. Insetting further than a polygon is wide makes it cross over
/// itself, as in other modelling programs; the tool keeps the distance
/// sensible.
///
/// Polygons not in the mesh are counted as missing. A distance that isn't
/// a number changes nothing.
pub fn inset_polygons(
    mesh: &mut Mesh,
    faces: &[FaceId],
    distance: f32,
    grouping: Grouping,
) -> Outcome {
    let (faces, missing) = existing_faces(mesh, faces);
    let outcome = Outcome {
        matched: faces.len(),
        missing,
        skipped: 0,
    };
    if faces.is_empty() || !distance.is_finite() {
        return outcome;
    }
    let original = mesh.clone();
    let topology = original.topology();
    let mut build = Builder::new(&original, mesh);
    for faces in face_regions(topology, &faces, grouping) {
        let region = Region::new(&original, faces);
        // Each border point's inward directions, from the border sides
        // meeting there.
        let mut inward: BTreeMap<VertexId, Vec<Vec3>> = BTreeMap::new();
        for (face, a, b) in &region.border {
            let (Some(pa), Some(pb)) = (original.position(*a), original.position(*b)) else {
                continue;
            };
            let direction = original
                .face_normal(*face)
                .cross(pb - pa)
                .normalize_or_zero();
            inward.entry(*a).or_default().push(direction);
            inward.entry(*b).or_default().push(direction);
        }
        let mut map = BTreeMap::new();
        for (v, directions) in &inward {
            let Some(at) = original.position(*v) else {
                continue;
            };
            let offset = even_direction(directions) * distance;
            let to = if (at + offset).is_finite() {
                at + offset
            } else {
                at
            };
            map.insert(*v, build.point(to, PointFrom::Copy(*v)));
        }
        region.rewire(&mut build, &map);
        // The ring is flat with the polygons: no hard uprights.
        region.walls(&mut build, &map, false);
    }
    outcome
}

/// Extrudes `edges` by `distance` (in the mesh's own units): each edge on
/// an open border grows a new four-sided polygon outward, flat with the
/// polygon it belongs to. Edges joined at a point grow together
/// ([`Grouping::Together`]) or each on its own.
///
/// Edges not in the mesh are counted as missing; edges with polygons on
/// both sides (or none) are skipped, as there is no open side to grow
/// from. A distance that isn't a number changes nothing.
pub fn extrude_edges(
    mesh: &mut Mesh,
    edges: &[EdgeKey],
    distance: f32,
    grouping: Grouping,
) -> Outcome {
    let original = mesh.clone();
    let topology = original.topology();
    let mut outcome = Outcome::default();
    // Each border edge as its polygon runs along it, with the outward
    // direction.
    let mut border: BTreeMap<EdgeKey, (VertexId, VertexId, Vec3, FaceId)> = BTreeMap::new();
    for edge in edges.iter().copied().collect::<BTreeSet<_>>() {
        if !topology.has_edge(edge) {
            outcome.missing += 1;
            continue;
        }
        let [only] = topology.edge_uses(edge) else {
            outcome.skipped += 1;
            continue;
        };
        let (low, high) = edge.ends();
        let (a, b) = if only.forward {
            (low, high)
        } else {
            (high, low)
        };
        let (Some(pa), Some(pb)) = (original.position(a), original.position(b)) else {
            outcome.missing += 1;
            continue;
        };
        let outward = (pb - pa)
            .cross(original.face_normal(only.face))
            .normalize_or_zero();
        border.insert(edge, (a, b, outward, only.face));
        outcome.matched += 1;
    }
    if border.is_empty() || !distance.is_finite() {
        return outcome;
    }
    let mut build = Builder::new(&original, mesh);
    for group in edge_regions(&border, grouping) {
        let mut outward: BTreeMap<VertexId, Vec<Vec3>> = BTreeMap::new();
        for edge in &group {
            let (a, b, direction, _) = border[edge];
            outward.entry(a).or_default().push(direction);
            outward.entry(b).or_default().push(direction);
        }
        let mut map = BTreeMap::new();
        for (v, directions) in &outward {
            let Some(at) = original.position(*v) else {
                continue;
            };
            let offset = even_direction(directions) * distance;
            let to = if (at + offset).is_finite() {
                at + offset
            } else {
                at
            };
            map.insert(*v, build.point(to, PointFrom::Copy(*v)));
        }
        for edge in &group {
            let (a, b, _, face) = border[edge];
            // The polygon runs a → b, so the new one runs b → a. It is like
            // that polygon, and its corners copy that polygon's.
            let corners = [
                (b, CornerFrom::Copy(face, b)),
                (a, CornerFrom::Copy(face, a)),
                (map[&a], CornerFrom::Copy(face, a)),
                (map[&b], CornerFrom::Copy(face, b)),
            ];
            build.face(&corners, Some(face));
        }
    }
    outcome
}

/// Border edges split into the groups that grow together: joined at a
/// point (`Together`), or each alone (`Separate`).
fn edge_regions<T>(border: &BTreeMap<EdgeKey, T>, grouping: Grouping) -> Vec<Vec<EdgeKey>> {
    if grouping == Grouping::Separate {
        return border.keys().map(|e| vec![*e]).collect();
    }
    let mut at_point: BTreeMap<VertexId, Vec<EdgeKey>> = BTreeMap::new();
    for edge in border.keys() {
        let (a, b) = edge.ends();
        at_point.entry(a).or_default().push(*edge);
        at_point.entry(b).or_default().push(*edge);
    }
    let mut seen = BTreeSet::new();
    let mut groups = Vec::new();
    for start in border.keys() {
        if !seen.insert(*start) {
            continue;
        }
        let mut group = Vec::new();
        let mut stack = vec![*start];
        while let Some(edge) = stack.pop() {
            group.push(edge);
            let (a, b) = edge.ends();
            for point in [a, b] {
                for other in &at_point[&point] {
                    if seen.insert(*other) {
                        stack.push(*other);
                    }
                }
            }
        }
        group.sort_unstable();
        groups.push(group);
    }
    groups
}

// ------------------------------------------------------------ bending ---

/// The most rows a bend can have in one turn (or in the whole bend, for
/// a bend of one turn or less).
pub const MAX_BEND_SEGMENTS: u32 = 64;
/// The furthest a bend with a radius can turn, in degrees: ten turns, a
/// long spiral ([decision 0062](../../../docs/decisions/0062-spirals.md)).
pub const MAX_BEND_ANGLE: f32 = 3600.0;
/// The most rows a whole spiral can have, so changing a long spiral stays
/// quick: enough for 64 rows a turn over four turns, or 25 over ten.
pub const MAX_BEND_ROWS: usize = 256;
/// How much room a spiral leaves between its loops, as a share of the
/// pipe's width, so the loops don't touch.
pub const SPIRAL_GAP: f32 = 0.05;
/// The sharpest a joint without a bend radius can turn, in degrees: a
/// mitre joint stretches its ring by 1 / cos(half the angle), which grows
/// without limit towards 180°.
pub const MAX_MITRE_ANGLE: f32 = 150.0;

/// A bend at the start of an extrude, so a pipe turns a corner and keeps
/// its full width ([decision 0050](../../../docs/decisions/0050-pipe-bends.md)).
///
/// With a radius it can turn past a full circle into a spiral
/// ([decision 0062](../../../docs/decisions/0062-spirals.md)): each loop
/// climbs along the turn's axis just far enough to clear the one before,
/// plus `rise`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bend {
    /// How far it turns, in degrees: 0 (straight) to 180 for a sharp
    /// corner, up to [`MAX_BEND_ANGLE`] with a radius.
    pub angle: f32,
    /// Which way round it turns, in degrees: 0 turns up (an upright pipe
    /// turns towards +X), and it goes round the pipe from there.
    pub direction: f32,
    /// How far the middle of the turn is from the middle of the pipe, in
    /// the mesh's own units: 0 is a sharp corner (a mitre joint).
    pub radius: f32,
    /// How many rows a rounded turn has (1 to [`MAX_BEND_SEGMENTS`]); for a
    /// spiral, how many each full turn has.
    pub segments: u32,
    /// How much further each full turn climbs along the turn's axis, in
    /// the mesh's own units (0 or more): past one turn on top of what
    /// clears the loop before, under one turn on its own. Needs a radius.
    pub rise: f32,
    /// Whether it climbs the other way along its axis: set on a mirrored
    /// copy, so the copy is the spiral's mirror image (a mirror turns a
    /// right-handed spiral into a left-handed one).
    pub mirrored: bool,
}

impl Default for Bend {
    fn default() -> Self {
        Self {
            angle: 0.0,
            direction: 0.0,
            radius: 0.0,
            segments: 8,
            rise: 0.0,
            mirrored: false,
        }
    }
}

impl Bend {
    /// The same bend with every number in range (and numbers that aren't
    /// real made straight).
    #[must_use]
    pub fn clamped(self) -> Self {
        let real = |x: f32, or: f32| if x.is_finite() { x } else { or };
        let radius = real(self.radius, 0.0).max(0.0);
        let most = if radius > 0.0 {
            MAX_BEND_ANGLE
        } else {
            MAX_MITRE_ANGLE
        };
        Self {
            angle: real(self.angle, 0.0).clamp(0.0, most),
            direction: real(self.direction, 0.0).rem_euclid(360.0),
            radius,
            segments: self.segments.clamp(1, MAX_BEND_SEGMENTS),
            rise: real(self.rise, 0.0).max(0.0),
            mirrored: self.mirrored,
        }
    }

    /// Whether it turns past a full circle, into a spiral whose loops
    /// climb clear of each other.
    pub fn spirals(&self) -> bool {
        let bend = self.clamped();
        bend.radius > 0.0 && bend.angle > 360.0 + 1e-3
    }

    /// How many rows its turn has: the segments, or for a spiral the
    /// segments in each turn (at most [`MAX_BEND_ROWS`]).
    pub fn rows(&self) -> usize {
        let bend = self.clamped();
        if !bend.bends() || bend.radius <= 0.0 {
            0
        } else if bend.spirals() {
            let rows = (bend.segments as f32 * bend.angle / 360.0).ceil() as usize;
            rows.min(MAX_BEND_ROWS)
        } else {
            bend.segments as usize
        }
    }

    /// How far it climbs along its axis in each full turn, for a pipe
    /// `width` wide along that axis: past one turn, the width and a small
    /// gap so the loops clear each other; plus the rise.
    pub fn climb_per_turn(&self, width: f32) -> f32 {
        let bend = self.clamped();
        if bend.radius <= 0.0 {
            return 0.0;
        }
        let clear = if bend.spirals() {
            width.max(0.0) * (1.0 + SPIRAL_GAP)
        } else {
            0.0
        };
        clear + bend.rise
    }

    /// Whether it turns at all.
    pub fn bends(&self) -> bool {
        self.clamped().angle > 1e-3
    }

    /// How many rings of new points an extrude with this bend makes: one
    /// per row of the turn, and one more for a straight part after it.
    pub fn rings(&self, distance: f32) -> usize {
        let turn = self.rows();
        let straight = usize::from(distance > 1e-4 || turn == 0);
        turn + straight
    }
}

/// Where a bend's direction 0° points for a piece facing `facing` (unit):
/// up, or +X for a piece facing straight up or down.
fn bend_reference(facing: Vec3) -> Option<Vec3> {
    let reference = if facing.z.abs() < 0.99 {
        Vec3::Z
    } else {
        Vec3::X
    };
    (reference - facing * reference.dot(facing)).try_normalize()
}

/// The way a bend with `direction` (degrees) turns a piece facing
/// `facing` (unit): a unit direction across the facing.
pub fn bend_towards(facing: Vec3, direction: f32) -> Option<Vec3> {
    let first = bend_reference(facing)?;
    Some(glam::Quat::from_axis_angle(facing, direction.to_radians()) * first)
}

/// The bend direction (degrees, 0 to 360) that turns a piece facing
/// `facing` (unit) towards `towards`: the opposite of [`bend_towards`].
/// Symmetry uses it to turn a mirrored pipe the mirrored way.
pub fn bend_direction(facing: Vec3, towards: Vec3) -> f32 {
    let Some(first) = bend_reference(facing) else {
        return 0.0;
    };
    let across = (towards - facing * towards.dot(facing)).normalize_or_zero();
    let angle = facing.dot(first.cross(across)).atan2(first.dot(across));
    angle.to_degrees().rem_euclid(360.0)
}

/// The way a piece faces and turns: its middle, its facing, the way the
/// bend turns towards, and the axis it turns around.
struct Turn {
    middle: Vec3,
    facing: Vec3,
    towards: Vec3,
    axis: Vec3,
}

impl Turn {
    fn of(mesh: &Mesh, faces: &[FaceId], direction: f32) -> Option<Self> {
        let points: BTreeSet<VertexId> = faces
            .iter()
            .flat_map(|f| mesh.face(*f).unwrap_or_default().iter().copied())
            .collect();
        let places: Vec<Vec3> = points.iter().filter_map(|v| mesh.position(*v)).collect();
        if places.is_empty() {
            return None;
        }
        let middle = places.iter().copied().sum::<Vec3>() / places.len() as f32;
        let facing = faces
            .iter()
            .map(|f| mesh.face_normal(*f))
            .sum::<Vec3>()
            .try_normalize()?;
        let towards = bend_towards(facing, direction)?;
        Some(Self {
            middle,
            facing,
            towards,
            axis: facing.cross(towards),
        })
    }

    /// `p` turned by `angle` (radians) around the turn's axis through
    /// `pivot`.
    fn turned(&self, pivot: Vec3, angle: f32, p: Vec3) -> Vec3 {
        pivot + glam::Quat::from_axis_angle(self.axis, angle) * (p - pivot)
    }

    /// Where `p`, on the piece's border, goes in a mitre joint turning by
    /// `angle` (radians): onto the plane halfway between the two
    /// directions, stretched across the turn so the pipe keeps its width.
    fn mitred(&self, angle: f32, p: Vec3) -> Vec3 {
        let q = p - self.middle;
        let (x, y, z) = (q.dot(self.towards), q.dot(self.axis), q.dot(self.facing));
        let half = angle * 0.5;
        let flat = self.towards * (x / half.cos()) + self.axis * y;
        self.middle + glam::Quat::from_axis_angle(self.axis, half) * flat + self.facing * z
    }
}

/// Extrudes `faces` with a bend: each piece (see [`Grouping`]) first
/// turns by the bend's angle, in its direction, around a point `radius`
/// away from the piece's middle, then goes on straight for `distance`
/// (negative counts as 0). The turn is made of rings that keep the piece's
/// full size, so a pipe bends without pinching. With no radius the turn
/// is a sharp mitre joint: the piece's old border moves onto the plane
/// halfway between the two directions, stretched so the pipe stays round
/// through the corner.
///
/// A bend that doesn't turn is a plain [`extrude_polygons`]. Polygons keep
/// their ids, new points and polygons take the next ids, and values come
/// along as with every extrude. Polygons not in the mesh are counted as
/// missing; numbers that aren't real change nothing.
pub fn extrude_bent(
    mesh: &mut Mesh,
    faces: &[FaceId],
    distance: f32,
    grouping: Grouping,
    bend: Bend,
) -> Outcome {
    let bend = bend.clamped();
    if !bend.bends() || !distance.is_finite() {
        return extrude_polygons(mesh, faces, distance, grouping);
    }
    let (faces, missing) = existing_faces(mesh, faces);
    let outcome = Outcome {
        matched: faces.len(),
        missing,
        skipped: 0,
    };
    if faces.is_empty() {
        return outcome;
    }
    let distance = distance.max(0.0);
    let original = mesh.clone();
    let pieces: Vec<(Vec<FaceId>, Turn)> = face_regions(original.topology(), &faces, grouping)
        .into_iter()
        .filter_map(|piece| {
            let turn = Turn::of(&original, &piece, bend.direction)?;
            Some((piece, turn))
        })
        .collect();
    // Extrude ring after ring (where they go is set afterwards), following
    // each original point to its copy in every ring through the polygons'
    // corners, which keep their order. Pieces are followed apart:
    // polygons extruded each on their own copy a shared point once for
    // each, and each copy goes round with its own piece.
    let rings = bend.rings(distance);
    let mut follow: Vec<Vec<BTreeMap<VertexId, VertexId>>> =
        vec![Vec::with_capacity(rings); pieces.len()];
    for _ in 0..rings {
        let before: BTreeMap<FaceId, Vec<VertexId>> = faces
            .iter()
            .map(|f| (*f, mesh.face(*f).unwrap_or_default().to_vec()))
            .collect();
        extrude_polygons(mesh, &faces, 1.0, grouping);
        for ((piece, _), steps) in pieces.iter().zip(&mut follow) {
            let mut step = BTreeMap::new();
            for face in piece {
                let old = before.get(face).map_or(&[][..], Vec::as_slice);
                for (a, b) in old.iter().zip(mesh.face(*face).unwrap_or_default()) {
                    step.insert(*a, *b);
                }
            }
            steps.push(step);
        }
    }
    let parts = if bend.radius > 0.0 { bend.rows() } else { 1 };
    name_rings(mesh, &follow, parts as usize, original.face_slots().len());
    let angle = bend.angle.to_radians();
    let rows = bend.rows();
    for ((piece, turn), follow) in pieces.iter().zip(&follow) {
        let points: BTreeSet<VertexId> = piece
            .iter()
            .flat_map(|f| original.face(*f).unwrap_or_default().iter().copied())
            .collect();
        let ahead = glam::Quat::from_axis_angle(turn.axis, angle) * turn.facing;
        // A spiral climbs along the turn's axis as it goes round, by its
        // climb for each full turn.
        let across: Vec<f32> = points
            .iter()
            .filter_map(|v| original.position(*v))
            .map(|p| (p - turn.middle).dot(turn.axis))
            .collect();
        let width = across.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            - across.iter().copied().fold(f32::INFINITY, f32::min);
        let up = if bend.mirrored { -turn.axis } else { turn.axis };
        let climb = |turned: f32| up * bend.climb_per_turn(width) * turned / std::f32::consts::TAU;
        for v in points {
            let Some(at) = original.position(v) else {
                continue;
            };
            // The point in each ring.
            let mut id = v;
            let mut ids = Vec::with_capacity(rings);
            for step in follow {
                id = step.get(&id).copied().unwrap_or(id);
                ids.push(id);
            }
            let on_border = ids.first().is_some_and(|first| *first != v);
            let mut places = Vec::with_capacity(rings);
            if bend.radius > 0.0 {
                let pivot = turn.middle + turn.towards * bend.radius;
                for k in 1..=rows {
                    let share = k as f32 / rows as f32;
                    places.push(turn.turned(pivot, angle * share, at) + climb(angle * share));
                }
            } else if on_border {
                // The old border becomes the mitre joint.
                mesh.set_position(v, turn.mitred(angle, at));
            }
            if places.len() < rings {
                let end = turn.turned(turn.middle, angle, at);
                let end = if bend.radius > 0.0 {
                    places.last().copied().unwrap_or(end)
                } else {
                    end
                };
                places.push(end + ahead * distance);
            }
            for (id, place) in ids.iter().zip(&places) {
                if place.is_finite() {
                    mesh.set_position(*id, *place);
                }
            }
        }
    }
    outcome
}

/// [`extrude_bent`] on an object that is stretched unevenly
/// ([decision 0081](../../../docs/decisions/0081-bends-keep-their-shape-on-stretched-objects.md)):
/// `stretch` is how much the object is stretched along its own X, Y and
/// Z (its scale on each axis divided by their average). The bend is
/// worked out as the object is seen, stretched, so the pipe turns and
/// keeps its round shape on screen; the result is then taken back into
/// the object's own space. `distance` and the bend's radius count as
/// seen at the average scale.
///
/// With no stretch ([`Vec3::ONE`], or one that isn't usable, see
/// [`crate::stretch::usable`]) this is exactly [`extrude_bent`]. Points the bend
/// doesn't move keep exactly where they were.
pub fn extrude_bent_stretched(
    mesh: &mut Mesh,
    faces: &[FaceId],
    distance: f32,
    grouping: Grouping,
    bend: Bend,
    stretch: Vec3,
) -> Outcome {
    crate::stretch::as_seen(mesh, stretch, |mesh| {
        extrude_bent(mesh, faces, distance, grouping, bend)
    })
}

#[cfg(test)]
mod shaped_tests;
#[cfg(test)]
mod tests;
