//! Finding an edit's elements again after the shape under it changed
//! ([decision 0032](../../../docs/decisions/0032-edits-find-their-points-again.md),
//! [decision 0324](../../../docs/decisions/0324-edits-keep-their-place.md)).
//!
//! Recorded edits name their elements by ID. That is exact and fast, but
//! IDs are handed out in order: give a cube more segments, or switch off an
//! earlier edit that made points, and the IDs land on different elements.
//! So an edit also keeps [`Anchors`]: which points, edges or polygons it was
//! made on, their stable names ([`crate::names`]), and where they were.
//! [`Anchors::refind`] says what became of them, element by element:
//!
//! 1. **The shape has the structure the edit was made on**
//!    ([decision 0044](../../../docs/decisions/0044-edits-that-hold.md),
//!    [`Mesh::structure_fingerprint`]): the IDs are right as they are,
//!    wherever the points now are.
//! 2. **The same number and the same name:** the same element. Edits below
//!    that never touched it leave both alone.
//! 3. **The same name under another number** (an edit below makes more or
//!    fewer points than it did): the element is followed there. A polygon
//!    whose corners are all still there, but that is now cut into several,
//!    is every polygon inside those corners; an edge likewise.
//! 4. **By place**, where the names are gone (a primitive with other
//!    segments has other points): the point at the place, every edge along
//!    the edge, every polygon inside the polygon. Places are looked for
//!    exactly where they were; only a primitive that was itself resized
//!    stretches them, by as much as it was.
//!
//! What none of these finds is missing, and is said to be: nothing else is
//! taken in its place.
//!
//! Anchors from files before version 116 don't know the primitive's size
//! ([`Anchors::base`]) and carry names from before they followed an element
//! (or none). For those, both readings are tried, the places as they were
//! and stretched with the shape's whole box (as before decision 0324), and
//! the one the names, numbers and places bear out best is used.

use crate::names::BaseBox;
use crate::{Bounds, EdgeKey, Element, ElementKind, FaceId, Mesh, VertexId};
use glam::{Vec2, Vec3};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Which elements an edit was made on: their stable names and where they
/// were, in the shape it was made on. Two anchors are equal when they hold
/// the same places, whatever names they carry: names are worked out again
/// from the edits, like a mesh's.
#[derive(Debug, Clone)]
pub struct Anchors {
    /// The box around that shape.
    pub bounds: Bounds,
    /// Each point the edit names, and where it was.
    pub points: Vec<(VertexId, Vec3)>,
    /// The elements the edit was made on, by their points.
    pub shape: AnchorShape,
    /// The structure of the shape the edit was made on
    /// ([`Mesh::structure_fingerprint`]); `None` in older files.
    pub structure: Option<u64>,
    /// The stable names of `points`, in the same order
    /// ([decision 0090](../../../docs/decisions/0090-stable-element-names.md)),
    /// when every one had a trusted name; `None` otherwise, and in older
    /// files.
    pub names: Option<Vec<u64>>,
    /// For polygons, each one's number and stable name (0 for none), in
    /// the order of `shape`; `None` for other elements and in files before
    /// version 116.
    pub faces: Option<Vec<(FaceId, u64)>>,
    /// The box of the base shape under the edits (a primitive's size), so
    /// places move only when the primitive itself is resized; `None` in
    /// files before version 116.
    pub base: Option<BaseBox>,
}

impl PartialEq for Anchors {
    fn eq(&self, other: &Self) -> bool {
        self.bounds == other.bounds
            && self.points == other.points
            && self.shape == other.shape
            && self.structure == other.structure
    }
}

/// The elements an edit was made on, each by its points: numbers into
/// [`Anchors::points`], kept in one list so many elements stay small.
#[derive(Debug, Clone, PartialEq)]
pub struct AnchorShape {
    kind: ElementKind,
    /// Every element's points, one element after another: one for a point,
    /// two for an edge, a polygon's corners in order.
    corners: Vec<u32>,
    /// Where each polygon ends in `corners`; empty for points and edges.
    ends: Vec<u32>,
}

impl AnchorShape {
    /// Elements of `kind`, each a list of numbers into the anchored points.
    /// `None` if one has the wrong number of points for its kind.
    pub fn new(
        kind: ElementKind,
        elements: impl IntoIterator<Item = impl AsRef<[u32]>>,
    ) -> Option<Self> {
        let mut out = Self {
            kind,
            corners: Vec::new(),
            ends: Vec::new(),
        };
        for element in elements {
            let element = element.as_ref();
            let fits = match kind {
                ElementKind::Points => element.len() == 1,
                ElementKind::Edges => element.len() == 2,
                ElementKind::Polygons => element.len() >= 3,
            };
            if !fits {
                return None;
            }
            out.corners.extend_from_slice(element);
            if kind == ElementKind::Polygons {
                out.ends.push(u32::try_from(out.corners.len()).ok()?);
            }
        }
        Some(out)
    }

    /// Elements of `kind` from one list of every element's points and, for
    /// polygons, where each ends in it (as [`Self::lists`] gives them).
    /// `None` if they don't fit together.
    pub fn from_lists(kind: ElementKind, corners: Vec<u32>, ends: Vec<u32>) -> Option<Self> {
        let fits = match kind {
            ElementKind::Points => ends.is_empty(),
            ElementKind::Edges => ends.is_empty() && corners.len().is_multiple_of(2),
            ElementKind::Polygons => {
                ends.first().is_none_or(|e| *e >= 3)
                    && ends.windows(2).all(|w| w[1] >= w[0].saturating_add(3))
                    && ends.last().map_or(0, |e| *e as usize) == corners.len()
            }
        };
        fits.then_some(Self {
            kind,
            corners,
            ends,
        })
    }

    /// Every element's points in one list, and where each polygon ends in
    /// it.
    pub fn lists(&self) -> (&[u32], &[u32]) {
        (&self.corners, &self.ends)
    }

    /// Whether they are points, edges or polygons.
    pub fn kind(&self) -> ElementKind {
        self.kind
    }

    /// How many elements there are.
    pub fn len(&self) -> usize {
        match self.kind {
            ElementKind::Points => self.corners.len(),
            ElementKind::Edges => self.corners.len() / 2,
            ElementKind::Polygons => self.ends.len(),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.corners.is_empty()
    }

    /// Element `i`'s points (empty past the last).
    pub fn element(&self, i: usize) -> &[u32] {
        let (start, end) = match self.kind {
            ElementKind::Points => (i, i + 1),
            ElementKind::Edges => (i * 2, i * 2 + 2),
            ElementKind::Polygons => (
                i.checked_sub(1)
                    .map_or(0, |b| self.ends.get(b).map_or(usize::MAX, |e| *e as usize)),
                self.ends.get(i).map_or(usize::MAX, |e| *e as usize),
            ),
        };
        self.corners.get(start..end).unwrap_or_default()
    }

    /// Every element's points, in order.
    pub fn elements(&self) -> impl Iterator<Item = &[u32]> {
        (0..self.len()).map(|i| self.element(i))
    }

    /// The highest number an element holds, if there are any.
    pub fn highest(&self) -> Option<u32> {
        self.corners.iter().copied().max()
    }
}

/// What became of an edit's elements ([`Anchors::refind`]): for each, the
/// elements of the shape as it is now (none, one, or the several it was cut
/// into).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Refound {
    found: Vec<Element>,
    /// Where each anchored element ends in `found`.
    ends: Vec<usize>,
    /// How many of the anchored elements weren't found at all.
    pub missing: usize,
    /// Every anchored element's corners, one element after another: which
    /// point each is now, if it is still there, and its place now.
    corners: Vec<(Option<VertexId>, Vec3)>,
    /// Where each anchored element ends in `corners`.
    corner_ends: Vec<usize>,
}

impl Refound {
    fn push(
        &mut self,
        elements: impl IntoIterator<Item = Element>,
        corners: impl IntoIterator<Item = (Option<VertexId>, Vec3)>,
    ) {
        let before = self.found.len();
        self.found.extend(elements);
        self.missing += usize::from(self.found.len() == before);
        self.ends.push(self.found.len());
        self.corners.extend(corners);
        self.corner_ends.push(self.corners.len());
    }

    /// Anchored element `i`'s own corners: which point each is now, if it
    /// is still there, and where it is (or would be).
    pub fn corners(&self, i: usize) -> &[(Option<VertexId>, Vec3)] {
        part(&self.corners, &self.corner_ends, i)
    }

    /// Whether nothing was found at all.
    pub fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    /// What became of anchored element `i`.
    pub fn of(&self, i: usize) -> &[Element] {
        part(&self.found, &self.ends, i)
    }

    /// Every point found (of edges and polygons, their points in `mesh`),
    /// once each, in order.
    pub fn points(&self, mesh: &Mesh) -> Vec<VertexId> {
        let mut out = Vec::new();
        for element in &self.found {
            match element {
                Element::Point(v) => out.push(*v),
                Element::Edge(e) => out.extend([e.ends().0, e.ends().1]),
                Element::Polygon(f) => out.extend(mesh.face(*f).unwrap_or_default()),
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every edge found, once each, in order.
    pub fn edges(&self) -> Vec<EdgeKey> {
        let mut out: Vec<EdgeKey> = self
            .found
            .iter()
            .filter_map(|e| match e {
                Element::Edge(e) => Some(*e),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every polygon found, once each, in order.
    pub fn faces(&self) -> Vec<FaceId> {
        let mut out: Vec<FaceId> = self
            .found
            .iter()
            .filter_map(|e| match e {
                Element::Polygon(f) => Some(*f),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Part `i` of `list`, whose parts end at `ends` (empty past the last).
fn part<'a, T>(list: &'a [T], ends: &[usize], i: usize) -> &'a [T] {
    let start = i
        .checked_sub(1)
        .map_or(0, |b| ends.get(b).copied().unwrap_or(usize::MAX));
    let end = ends.get(i).copied().unwrap_or(usize::MAX);
    list.get(start..end).unwrap_or_default()
}

/// How far (as a part of the shape's box diagonal) a point may be from its
/// place and still be the same. Places are exact, so this only has to
/// allow for rounding.
const TOLERANCE: f32 = 1e-4;
/// The same for anchors from files before version 116, whose places are
/// stretched with the shape's whole box.
const OLD_TOLERANCE: f32 = 1e-3;

/// Where recorded places are in the shape as it is now.
#[derive(Debug, Clone, Copy)]
enum Places {
    /// Exactly where they were.
    Exact,
    /// Stretched with the primitive under the edits, from its box then to
    /// its box now. Beyond the box (what an edit pushed out of it) the
    /// distance from its side stays.
    Base(Bounds, Bounds),
    /// Stretched with the shape's whole box, from then to now (files
    /// before version 116).
    Whole(Bounds, Bounds),
}

impl Anchors {
    /// The anchors of `elements` of `kind` (point IDs, edge ends or
    /// polygon corners, as listed) in `mesh`. `None` for an empty mesh.
    pub fn record(mesh: &Mesh, kind: ElementKind, elements: &[Vec<VertexId>]) -> Option<Self> {
        let bounds = mesh.bounds()?;
        let mut ids: Vec<VertexId> = elements.iter().flatten().copied().collect();
        ids.sort_unstable();
        ids.dedup();
        ids.retain(|v| mesh.position(*v).is_some());
        let at = |v: &VertexId| ids.binary_search(v).ok().map(|i| i as u32);
        let list: Vec<Vec<u32>> = match kind {
            ElementKind::Points => elements
                .iter()
                .flatten()
                .filter_map(|v| Some(vec![at(v)?]))
                .collect(),
            ElementKind::Edges => elements
                .iter()
                .filter_map(|e| Some(vec![at(e.first()?)?, at(e.get(1)?)?]))
                .collect(),
            ElementKind::Polygons => elements
                .iter()
                .map(|corners| corners.iter().filter_map(at).collect::<Vec<_>>())
                .filter(|c| c.len() >= 3)
                .collect(),
        };
        let faces = (kind == ElementKind::Polygons)
            .then(|| {
                let topology = mesh.topology();
                list.iter()
                    .map(|corners| {
                        let corners: Vec<VertexId> =
                            corners.iter().map(|i| ids[*i as usize]).collect();
                        let face = topology
                            .vertex_faces(corners[0])
                            .iter()
                            .copied()
                            .find(|f| same_loop(mesh.face(*f).unwrap_or_default(), &corners))?;
                        Some((face, mesh.trusted_face_name(face).unwrap_or(0)))
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .flatten();
        let shape = AnchorShape::new(kind, &list)?;
        let names = ids.iter().map(|v| mesh.trusted_point_name(*v)).collect();
        let points = ids
            .iter()
            .filter_map(|v| Some((*v, mesh.position(*v)?)))
            .collect();
        Some(Self {
            bounds,
            points,
            shape,
            structure: Some(mesh.structure_fingerprint()),
            names,
            faces,
            base: Some(mesh.base_box()),
        })
    }

    /// The same as [`Self::record`] of the polygons `faces` (those that are
    /// there), much quicker for many of them: a stroke of vertex colours
    /// records every polygon it has painted, on every frame.
    pub fn record_faces(mesh: &Mesh, faces: &[FaceId]) -> Option<Self> {
        const NONE: u32 = u32::MAX;
        let bounds = mesh.bounds()?;
        let there = || {
            faces
                .iter()
                .filter_map(|f| Some((*f, mesh.face(*f).filter(|c| c.len() >= 3)?)))
        };
        // Each point's number among the anchored ones, in id order.
        let mut number = vec![NONE; mesh.point_slot_count()];
        for v in there().flat_map(|(_, corners)| corners) {
            number[v.get() as usize] = 0;
        }
        let mut points = Vec::new();
        let mut names = Some(Vec::new());
        for (slot, n) in number.iter_mut().enumerate().filter(|(_, n)| **n == 0) {
            let v = VertexId::from_raw(slot as u32);
            *n = points.len() as u32;
            points.push((v, mesh.position(v)?));
            match (&mut names, mesh.trusted_point_name(v)) {
                (Some(names), Some(name)) => names.push(name),
                _ => names = None,
            }
        }
        let mut corners = Vec::new();
        let mut ends = Vec::with_capacity(faces.len());
        let mut kept = Vec::with_capacity(faces.len());
        for (f, list) in there() {
            corners.extend(list.iter().map(|v| number[v.get() as usize]));
            ends.push(u32::try_from(corners.len()).ok()?);
            kept.push((f, mesh.trusted_face_name(f).unwrap_or(0)));
        }
        Some(Self {
            bounds,
            points,
            shape: AnchorShape {
                kind: ElementKind::Polygons,
                corners,
                ends,
            },
            structure: Some(mesh.structure_fingerprint()),
            names,
            faces: Some(kept),
            base: Some(mesh.base_box()),
        })
    }

    /// Whether they are points, edges or polygons.
    pub fn kind(&self) -> ElementKind {
        self.shape.kind
    }

    /// Element `i`'s places, in order.
    pub fn places(&self, i: usize) -> Vec<Vec3> {
        self.shape
            .element(i)
            .iter()
            .filter_map(|p| Some(self.points.get(*p as usize)?.1))
            .collect()
    }

    /// The anchors of the same elements' mirrors across `reflect` of
    /// `mirror`, in `mesh`, the shape the edit is about to be made on:
    /// every place mirrored, and each point id given as `partner` maps it
    /// (its mirror's id, where known).
    pub fn mirrored(
        &self,
        mesh: &Mesh,
        mirror: &crate::symmetry::Mirror,
        reflect: [bool; 3],
        partner: impl Fn(VertexId) -> Option<VertexId>,
    ) -> Self {
        let partners: Vec<Option<VertexId>> =
            self.points.iter().map(|(v, _)| partner(*v)).collect();
        // Points without a mirror have no name: they are looked for at
        // their mirrored places.
        let names = partners
            .iter()
            .map(|v| mesh.trusted_point_name((*v)?))
            .collect();
        Self {
            bounds: self.bounds,
            points: self
                .points
                .iter()
                .zip(&partners)
                .map(|((v, p), m)| (m.unwrap_or(*v), mirror.point(reflect, *p)))
                .collect(),
            shape: self.shape.clone(),
            structure: self.structure,
            names,
            faces: None,
            base: self.base,
        }
    }

    /// These anchors and `other`'s together (both recorded on the same
    /// shape, for the same kind of element); elements of another kind are
    /// left out.
    #[must_use]
    pub fn joined(&self, other: &Self) -> Self {
        let mut out = self.clone();
        if other.shape.kind != self.shape.kind {
            return out;
        }
        let mut at: HashMap<(VertexId, [u32; 3]), u32> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, (v, p))| ((*v, bits(*p)), i as u32))
            .collect();
        let mut number = Vec::with_capacity(other.points.len());
        for (i, (v, p)) in other.points.iter().enumerate() {
            number.push(*at.entry((*v, bits(*p))).or_insert_with(|| {
                out.points.push((*v, *p));
                let name = other.names.as_ref().and_then(|n| n.get(i)).copied();
                out.names = out.names.take().zip(name).map(|(mut names, name)| {
                    names.push(name);
                    names
                });
                (out.points.len() - 1) as u32
            }));
        }
        for element in other.shape.elements() {
            out.shape
                .corners
                .extend(element.iter().filter_map(|i| number.get(*i as usize)));
            if self.shape.kind == ElementKind::Polygons {
                out.shape.ends.push(out.shape.corners.len() as u32);
            }
        }
        out.faces = self.faces.clone().zip(other.faces.clone()).map(|(a, b)| {
            let mut all = a;
            all.extend(b);
            all
        });
        out
    }

    /// Whether `mesh` has the structure the edit was made on, so its ids
    /// can be trusted as they are, wherever the points now are.
    pub fn same_structure(&self, mesh: &Mesh) -> bool {
        self.structure == Some(mesh.structure_fingerprint())
    }

    /// What became of the edit's elements in `mesh`, or `None` when the
    /// ids it was recorded with still name them. See the module's
    /// description for how.
    pub fn refind(&self, mesh: &Mesh) -> Option<Refound> {
        if self.same_structure(mesh) {
            return None;
        }
        let Some(now) = mesh.bounds() else {
            let mut none = Refound::default();
            (0..self.element_count()).for_each(|_| none.push([], []));
            return Some(none);
        };
        if let Some(then) = self.base {
            let places = match (then, mesh.base_box()) {
                (BaseBox::Sized(a), BaseBox::Sized(b)) if a != b => Places::Base(a, b),
                _ => Places::Exact,
            };
            let finder = Finder::new(self, mesh, places, TOLERANCE, &now);
            return (!finder.all_as_recorded()).then(|| finder.find());
        }
        // From before version 116: as it was, or stretched?
        let exact = Finder::new(self, mesh, Places::Exact, OLD_TOLERANCE, &now);
        if exact.all_as_recorded() {
            return None;
        }
        if now == self.bounds {
            return Some(exact.find());
        }
        let whole = Places::Whole(self.bounds, now);
        let stretched = Finder::new(self, mesh, whole, OLD_TOLERANCE, &now);
        if stretched.all_as_recorded() {
            return None;
        }
        let (a, b) = (exact.find(), stretched.find());
        let better = (exact.evidence(), b.missing) > (stretched.evidence(), a.missing);
        Some(if better { a } else { b })
    }

    /// How many elements are anchored.
    pub fn element_count(&self) -> usize {
        self.shape.len()
    }

    /// Roughly how many bytes the anchors take, for the undo budget.
    pub fn memory_size(&self) -> usize {
        std::mem::size_of_val(self.points.as_slice())
            + std::mem::size_of_val(self.shape.corners.as_slice())
            + std::mem::size_of_val(self.shape.ends.as_slice())
            + self
                .names
                .as_ref()
                .map_or(0, |n| n.len() * size_of::<u64>())
            + self
                .faces
                .as_ref()
                .map_or(0, |f| f.len() * size_of::<(FaceId, u64)>())
    }
}

/// A place's exact bits, to tell places apart.
fn bits(p: Vec3) -> [u32; 3] {
    p.to_array().map(f32::to_bits)
}

/// Whether two polygons have the same corners in the same order round,
/// whichever comes first (or, turned over, in the opposite order).
fn same_loop(a: &[VertexId], b: &[VertexId]) -> bool {
    if a == b {
        return true;
    }
    let n = a.len();
    if n != b.len() {
        return false;
    }
    (0..n).any(|start| a[start] == b[0] && (0..n).all(|i| a[(start + i) % n] == b[i]))
        || (0..n).any(|start| a[start] == b[0] && (0..n).all(|i| a[(start + n - i) % n] == b[i]))
}

/// Looks for one edit's elements in one shape, reading its places one way.
struct Finder<'a> {
    anchors: &'a Anchors,
    mesh: &'a Mesh,
    places: Places,
    /// How close counts as "the same place".
    tolerance: f32,
    bounds: Bounds,
    /// Each anchored point as it is now, when its number still names it.
    direct: Vec<bool>,
    /// The shape's points by place, sorted when first needed.
    grid: OnceCell<PointGrid>,
    /// Points and polygons followed by name, when first needed.
    followed: OnceCell<Followed>,
}

/// Where the anchored names are now.
struct Followed {
    /// Each anchored point's number now, if its name is still there.
    points: Vec<Option<VertexId>>,
    /// Each anchored polygon's.
    faces: Vec<Option<FaceId>>,
}

impl<'a> Finder<'a> {
    fn new(
        anchors: &'a Anchors,
        mesh: &'a Mesh,
        places: Places,
        tolerance: f32,
        bounds: &Bounds,
    ) -> Self {
        let mut out = Self {
            anchors,
            mesh,
            places,
            tolerance: tolerance * bounds.size().length().max(1.0) + 1e-4,
            bounds: *bounds,
            direct: Vec::new(),
            grid: OnceCell::new(),
            followed: OnceCell::new(),
        };
        out.direct = anchors
            .points
            .iter()
            .enumerate()
            .map(|(i, (v, then))| {
                let Some(p) = mesh.position(*v) else {
                    return false;
                };
                let name = anchors.names.as_ref().and_then(|n| n.get(i)).copied();
                if name.is_some() && mesh.trusted_point_name(*v) == name {
                    return true;
                }
                // Without a name of its own to go by, a point is the one
                // it was when it is where it was.
                (name.is_none() || anchors.base.is_none())
                    && p.distance(out.moved(*then)) <= out.tolerance
            })
            .collect();
        out
    }

    /// Where a recorded place is now.
    fn moved(&self, p: Vec3) -> Vec3 {
        let (then, now, whole) = match &self.places {
            Places::Exact => return p,
            Places::Base(then, now) => (then, now, false),
            Places::Whole(then, now) => (then, now, true),
        };
        // An object's placement worked into its shape (decision 0089)
        // stands between the primitive's own space and the shape's.
        let frame = self.mesh.base_frame().filter(|_| !whole);
        let p = frame.map_or(p, |f| f.inverse().transform_point3(p));
        let mut out = Vec3::ZERO;
        for i in 0..3 {
            let size = then.size()[i];
            out[i] = if size <= 1e-6 {
                now.min[i] + (p[i] - then.min[i])
            } else if !whole && p[i] < then.min[i] {
                now.min[i] + (p[i] - then.min[i])
            } else if !whole && p[i] > then.max[i] {
                now.max[i] + (p[i] - then.max[i])
            } else {
                now.min[i] + (p[i] - then.min[i]) / size * now.size()[i]
            };
        }
        frame.map_or(out, |f| f.transform_point3(out))
    }

    /// Element `i`'s points by the numbers recorded, if each still names
    /// the same point.
    fn as_recorded(&self, i: usize) -> Option<Vec<VertexId>> {
        self.anchors
            .shape
            .element(i)
            .iter()
            .map(|p| {
                let p = *p as usize;
                (*self.direct.get(p)?).then(|| self.anchors.points[p].0)
            })
            .collect()
    }

    /// Whether every element is still exactly the one recorded.
    ///
    /// Older files' elements count as the ones recorded when their points
    /// are, as they always did, though an edit below may have cut them: a
    /// project that opens must show what it showed.
    fn all_as_recorded(&self) -> bool {
        self.direct.iter().all(|d| *d)
            && (self.anchors.base.is_none()
                || (0..self.anchors.element_count()).all(|i| {
                    self.as_recorded(i)
                        .is_some_and(|c| self.through(i, &c).is_some())
                }))
    }

    /// The element through exactly these points, if there is one (`i`: the
    /// anchored element it would be).
    fn through(&self, i: usize, points: &[VertexId]) -> Option<Element> {
        match (self.anchors.shape.kind, points) {
            (ElementKind::Points, [v]) => Some(Element::Point(*v)),
            (ElementKind::Edges, [a, b]) => {
                let edge = EdgeKey::new(*a, *b);
                (a != b && self.mesh.topology().has_edge(edge)).then_some(Element::Edge(edge))
            }
            (ElementKind::Polygons, [first, ..]) => {
                let is = |f: FaceId| same_loop(self.mesh.face(f).unwrap_or_default(), points);
                let recorded = self.anchors.faces.as_ref().and_then(|f| f.get(i));
                recorded
                    .map(|(f, _)| *f)
                    .filter(|f| is(*f))
                    .or_else(|| {
                        let topology = self.mesh.topology();
                        topology
                            .vertex_faces(*first)
                            .iter()
                            .copied()
                            .find(|f| is(*f))
                    })
                    .map(Element::Polygon)
            }
            _ => None,
        }
    }

    /// The anchored names, looked up in the shape as it is now. Names from
    /// before version 116 aren't followed to another number: they didn't
    /// always say which row of an extrude they meant.
    fn followed(&self) -> &Followed {
        self.followed.get_or_init(|| {
            let anchors = self.anchors;
            let mut points: Vec<Option<VertexId>> = anchors
                .points
                .iter()
                .zip(&self.direct)
                .map(|((v, _), direct)| direct.then_some(*v))
                .collect();
            let mut faces: Vec<Option<FaceId>> = anchors
                .faces
                .iter()
                .flatten()
                .map(|(f, name)| (self.mesh.trusted_face_name(*f) == Some(*name)).then_some(*f))
                .collect();
            if anchors.base.is_none() {
                return Followed { points, faces };
            }
            if let Some(names) = &anchors.names {
                let wanted: HashMap<u64, usize> = (points.iter().zip(names).enumerate())
                    .filter(|(_, (now, _))| now.is_none())
                    .map(|(i, (_, name))| (*name, i))
                    .collect();
                for (i, v) in self.mesh.points_named(&wanted) {
                    points[i] = Some(v);
                }
            }
            let wanted: HashMap<u64, usize> = faces
                .iter()
                .zip(anchors.faces.iter().flatten())
                .enumerate()
                .filter(|(_, (now, (_, name)))| now.is_none() && *name != 0)
                .map(|(i, (_, (_, name)))| (*name, i))
                .collect();
            for (i, f) in self.mesh.faces_named(&wanted) {
                faces[i] = Some(f);
            }
            Followed { points, faces }
        })
    }

    fn grid(&self) -> &PointGrid {
        self.grid
            .get_or_init(|| PointGrid::new(self.mesh, &self.bounds, self.tolerance))
    }

    /// Every element, found again.
    fn find(&self) -> Refound {
        let mut out = Refound::default();
        for i in 0..self.anchors.element_count() {
            if let Some((same, c)) = self
                .as_recorded(i)
                .and_then(|c| Some((self.through(i, &c)?, c)))
            {
                out.push([same], self.there(&c));
                continue;
            }
            let ids = self.anchors.shape.element(i);
            let now: Vec<Option<VertexId>> = ids
                .iter()
                .map(|p| self.followed().points.get(*p as usize).copied().flatten())
                .collect();
            let all: Option<Vec<VertexId>> = now.iter().copied().collect();
            if let Some(c) = &all
                && let Some(there) = self.through(i, c)
            {
                out.push([there], self.there(c));
                continue;
            }
            // Its points' places now: where those still there are, and
            // where the others were, moved as those were.
            let then: Vec<Vec3> = self.anchors.places(i);
            let mut moved: Vec<Vec3> = then.iter().map(|p| self.moved(*p)).collect();
            let known: Vec<(usize, Vec3)> = now
                .iter()
                .enumerate()
                .filter_map(|(k, v)| Some((k, self.mesh.position((*v)?)?)))
                .collect();
            if !known.is_empty() {
                let shift =
                    known.iter().map(|(k, p)| *p - moved[*k]).sum::<Vec3>() / known.len() as f32;
                moved.iter_mut().for_each(|p| *p += shift);
                known.iter().for_each(|(k, p)| moved[*k] = *p);
            }
            let found = match self.anchors.shape.kind {
                ElementKind::Points => self.point_at(ids, &moved).into_iter().collect(),
                ElementKind::Edges => self.edges_along(&moved),
                ElementKind::Polygons => {
                    let named = self.followed().faces.get(i).copied().flatten();
                    self.polygons_at(all.as_deref(), named, &moved)
                }
            };
            out.push(found, now.into_iter().zip(moved));
        }
        out
    }

    /// Points that are still there, with where they are.
    fn there(&self, points: &[VertexId]) -> Vec<(Option<VertexId>, Vec3)> {
        points
            .iter()
            .map(|v| (Some(*v), self.mesh.position(*v).unwrap_or_default()))
            .collect()
    }

    /// The point at `place`: of points on the same spot, the one with the
    /// anchored name (decision 0090), or else the recorded number.
    fn point_at(&self, ids: &[u32], place: &[Vec3]) -> Option<Element> {
        let (index, place) = (*ids.first()? as usize, *place.first()?);
        let recorded = self.anchors.points.get(index)?.0;
        let name = self
            .anchors
            .names
            .as_ref()
            .and_then(|n| n.get(index))
            .copied();
        let other = |v: VertexId| name.is_some() && self.mesh.trusted_point_name(v) != name;
        self.grid()
            .near(self.mesh, place, place, self.tolerance)
            .map(|(v, p)| (v, p.distance(place)))
            .filter(|(_, d)| *d <= self.tolerance)
            .min_by(|a, b| {
                other(a.0)
                    .cmp(&other(b.0))
                    .then((a.0 != recorded).cmp(&(b.0 != recorded)))
                    .then(a.1.total_cmp(&b.1))
                    .then(a.0.cmp(&b.0))
            })
            .map(|(v, _)| Element::Point(v))
    }

    /// Every edge lying along the line between two places.
    fn edges_along(&self, places: &[Vec3]) -> Vec<Element> {
        let [a, b] = *places else {
            return Vec::new();
        };
        let tolerance = tighter(self.tolerance, a.distance(b));
        let on: HashSet<VertexId> = self
            .grid()
            .near(self.mesh, a.min(b), a.max(b), tolerance)
            .filter(|(_, p)| distance_to_segment(*p, a, b) <= tolerance)
            .map(|(v, _)| v)
            .collect();
        let topology = self.mesh.topology();
        let found: BTreeSet<EdgeKey> = on
            .iter()
            .flat_map(|v| topology.vertex_edges(*v))
            .filter(|e| on.contains(&e.ends().0) && on.contains(&e.ends().1))
            .copied()
            .collect();
        found.into_iter().map(Element::Edge).collect()
    }

    /// What became of a polygon whose corners are now at `places` (`all`:
    /// its corners' numbers, when every one is still there), and that is
    /// polygon `named` if its name is still there: the polygons inside
    /// those places, with the one of its name.
    fn polygons_at(
        &self,
        all: Option<&[VertexId]>,
        named: Option<FaceId>,
        places: &[Vec3],
    ) -> Vec<Element> {
        // Only given more corners along its sides: the same polygon.
        if let (Some(f), Some(all)) = (named, all) {
            let corners = self.mesh.face(f).unwrap_or_default();
            if all.iter().all(|v| corners.contains(v)) {
                return vec![Element::Polygon(f)];
            }
        }
        let mut found = self.polygons_inside(places);
        if let Some(f) = named {
            // With corners gone, what now lies at the old places is only
            // the polygon's own if the polygon itself is among it.
            if all.is_none() && !found.contains(&f) {
                found.clear();
            }
            found.insert(f);
        }
        found.into_iter().map(Element::Polygon).collect()
    }

    /// Every polygon lying inside the polygon through `corners`, facing its
    /// way where some do and some don't.
    fn polygons_inside(&self, corners: &[Vec3]) -> BTreeSet<FaceId> {
        let Some(flat) = Flat::new(corners) else {
            return BTreeSet::new();
        };
        let shortest = (0..corners.len())
            .map(|i| corners[i].distance(corners[(i + 1) % corners.len()]))
            .fold(f32::INFINITY, f32::min);
        let tolerance = tighter(self.tolerance, shortest);
        let (lo, hi) = corners
            .iter()
            .fold((corners[0], corners[0]), |(lo, hi), c| {
                (lo.min(*c), hi.max(*c))
            });
        let inside: HashSet<VertexId> = self
            .grid()
            .near(self.mesh, lo, hi, tolerance)
            .filter(|(_, p)| flat.contains(*p, tolerance))
            .map(|(v, _)| v)
            .collect();
        let topology = self.mesh.topology();
        let faces: BTreeSet<FaceId> = inside
            .iter()
            .flat_map(|v| topology.vertex_faces(*v).iter().copied())
            .filter(|f| {
                let corners = self.mesh.face(*f).unwrap_or_default();
                !corners.is_empty() && corners.iter().all(|v| inside.contains(v))
            })
            .collect();
        let (same, turned): (BTreeSet<FaceId>, BTreeSet<FaceId>) = faces
            .into_iter()
            .partition(|f| self.mesh.face_normal(*f).dot(flat.normal) >= 0.0);
        if same.is_empty() { turned } else { same }
    }

    /// How many of the anchored points this reading of the places puts on
    /// a point with their own name or number: how much speaks for it.
    fn evidence(&self) -> usize {
        let mut at: BTreeMap<u64, VertexId> = BTreeMap::new();
        if let Some(names) = &self.anchors.names {
            let wanted: HashMap<u64, usize> =
                names.iter().enumerate().map(|(i, n)| (*n, i)).collect();
            for (i, v) in self.mesh.points_named(&wanted) {
                at.insert(names[i], v);
            }
        }
        let anchors = self.anchors;
        (anchors.points.iter().enumerate())
            .filter(|(i, (id, then))| {
                let named = anchors.names.as_ref().and_then(|n| at.get(n.get(*i)?));
                let place = self.moved(*then);
                [Some(id), named].into_iter().flatten().any(|v| {
                    self.mesh
                        .position(*v)
                        .is_some_and(|p| p.distance(place) <= self.tolerance)
                })
            })
            .count()
    }
}

/// "The same place" for an element whose shortest side is `shortest`: at
/// most a quarter of that side, so neighbouring elements on a dense mesh
/// don't count (a zero-length side keeps the shape-wide tolerance).
fn tighter(tolerance: f32, shortest: f32) -> f32 {
    if shortest.is_finite() && shortest > 1e-9 {
        tolerance.min(shortest * 0.25)
    } else {
        tolerance
    }
}

/// A mesh's points sorted into equal boxes, to find the points near a
/// place without looking at all of them.
struct PointGrid {
    min: Vec3,
    cell: f32,
    cells: HashMap<[i32; 3], Vec<VertexId>>,
    count: usize,
}

impl PointGrid {
    fn new(mesh: &Mesh, bounds: &Bounds, tolerance: f32) -> Self {
        let count = mesh.vertex_count();
        // About one box per point along the diagonal's cube root, never
        // smaller than the tolerance.
        let diagonal = bounds.size().length();
        let per_axis = (count.max(1) as f32).cbrt().max(1.0);
        let cell = (diagonal / per_axis).max(tolerance * 2.0).max(1e-6);
        let mut grid = Self {
            min: bounds.min,
            cell,
            cells: HashMap::new(),
            count,
        };
        for (v, p) in mesh.vertices() {
            grid.cells.entry(grid.key(p)).or_default().push(v);
        }
        grid
    }

    fn key(&self, p: Vec3) -> [i32; 3] {
        let k = ((p - self.min) / self.cell).floor();
        // Points that aren't numbers, or far outside, land in edge boxes.
        let clamp = |x: f32| {
            if x.is_finite() {
                x.clamp(-1e6, 1e6) as i32
            } else {
                0
            }
        };
        [clamp(k.x), clamp(k.y), clamp(k.z)]
    }

    /// The points (with where they are) in the box from `lo` to `hi`
    /// widened by `margin`, and perhaps a few more.
    fn near<'a>(
        &'a self,
        mesh: &'a Mesh,
        lo: Vec3,
        hi: Vec3,
        margin: f32,
    ) -> Box<dyn Iterator<Item = (VertexId, Vec3)> + 'a> {
        let (a, b) = (self.key(lo - margin), self.key(hi + margin));
        let boxes: i64 = (0..3)
            .map(|i| i64::from(b[i]) - i64::from(a[i]) + 1)
            .product();
        if boxes > self.count as i64 {
            // A big search: every point is quicker than every box.
            return Box::new(mesh.vertices());
        }
        Box::new(
            (a[0]..=b[0])
                .flat_map(move |x| {
                    (a[1]..=b[1]).flat_map(move |y| (a[2]..=b[2]).map(move |z| [x, y, z]))
                })
                .filter_map(|k| self.cells.get(&k))
                .flatten()
                .filter_map(|v| Some((*v, mesh.position(*v)?))),
        )
    }
}

/// A polygon laid flat: its plane, and its outline in that plane.
struct Flat {
    origin: Vec3,
    normal: Vec3,
    u: Vec3,
    v: Vec3,
    outline: Vec<Vec2>,
}

impl Flat {
    fn new(corners: &[Vec3]) -> Option<Self> {
        let origin = *corners.first()?;
        // Newell's method: a normal that works for any simple polygon.
        let mut normal = Vec3::ZERO;
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            normal += Vec3::new(
                (a.y - b.y) * (a.z + b.z),
                (a.z - b.z) * (a.x + b.x),
                (a.x - b.x) * (a.y + b.y),
            );
        }
        let normal = normal.try_normalize()?;
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let outline = corners
            .iter()
            .map(|c| Vec2::new((*c - origin).dot(u), (*c - origin).dot(v)))
            .collect();
        Some(Self {
            origin,
            normal,
            u,
            v,
            outline,
        })
    }

    /// Whether `p` lies in the polygon (on its plane, inside or on its
    /// outline), within `tolerance`.
    fn contains(&self, p: Vec3, tolerance: f32) -> bool {
        let d = p - self.origin;
        if d.dot(self.normal).abs() > tolerance {
            return false;
        }
        let q = Vec2::new(d.dot(self.u), d.dot(self.v));
        let n = self.outline.len();
        let on_outline = (0..n).any(|i| {
            distance_to_segment_2d(q, self.outline[i], self.outline[(i + 1) % n]) <= tolerance
        });
        on_outline || inside_outline(&self.outline, q)
    }
}

/// Whether `p` lies in the polygon through `corners` (on its plane, inside
/// or on its outline), allowing for rounding.
pub fn holds(corners: &[Vec3], p: Vec3) -> bool {
    let size = corners
        .iter()
        .map(|c| c.distance(corners[0]))
        .fold(0.0, f32::max);
    Flat::new(corners).is_some_and(|flat| flat.contains(p, size * 1e-3 + 1e-4))
}

fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let along = b - a;
    let length_squared = along.length_squared();
    let t = if length_squared > 1e-12 {
        ((p - a).dot(along) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + along * t).distance(p)
}

fn distance_to_segment_2d(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let length_squared = along.length_squared();
    let t = if length_squared > 1e-12 {
        ((p - a).dot(along) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + along * t).distance(p)
}

fn inside_outline(outline: &[Vec2], p: Vec2) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests;
