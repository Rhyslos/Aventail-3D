//! What a recorded edit works on in the shape as it is now
//! ([decision 0324](../../../docs/decisions/0324-edits-keep-their-place.md)).
//!
//! [`mesh::Anchors::refind`] says what became of the elements an edit was
//! made on. Here that is turned into the edit to apply: the same edit
//! naming those elements ([`Operation::found_in`]), so the code that applies
//! edits never needs to know they were looked for. Edits that carry a value
//! for each polygon corner (vertex colours, UVs laid by hand) or point (the
//! baker's cage) give every corner the value its place in the old polygon
//! had, so a polygon cut into four shows what the one did.
//!
//! An edit none of whose elements are left is left out: many edits take an
//! empty list to mean the whole shape.

use crate::displace::DisplaceSettings;
use crate::modifier::ModifierKind;
use crate::object::ObjectId;
use crate::scatter::ScatterSettings;
use crate::stack::{Operation, Stack};
use crate::tree::Scene;
use crate::wrap::ShrinkwrapSettings;
use glam::{Mat3, Vec2, Vec3, Vec4};
use mesh::{Anchors, EdgeKey, Element, ElementKind, FaceId, Mesh, Refound, VertexId};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

/// An edit as it is to be applied to one shape.
pub(crate) struct Found<'a> {
    /// The edit, naming the shape's own elements; `None` when none of those
    /// it was made on are left.
    pub(crate) operation: Option<Cow<'a, Operation>>,
    /// How many of its elements weren't found.
    pub(crate) missing: usize,
    /// Whether its elements had to be looked for: its recorded numbers no
    /// longer name them.
    pub(crate) again: bool,
}

impl Operation {
    /// This edit naming its elements as they are in `mesh`.
    pub(crate) fn found_in(&self, mesh: &Mesh) -> Found<'_> {
        let as_is = Found {
            operation: Some(Cow::Borrowed(self)),
            missing: 0,
            again: false,
        };
        let Some(anchors) = self.anchors() else {
            return as_is;
        };
        let Some(refound) = anchors.refind(mesh) else {
            return as_is;
        };
        let missing = refound.missing;
        if refound.is_empty() && anchors.element_count() > 0 {
            return Found {
                operation: None,
                missing,
                again: true,
            };
        }
        let operation = self.naming(anchors, &refound, mesh);
        // A packed piece goes whole, however its polygons were cut or
        // joined: only a piece with none of them left is missing.
        let missing = match &operation {
            Self::PackUvs { islands, .. } => {
                islands.iter().filter(|(faces, _)| faces.is_empty()).count()
            }
            _ => missing,
        };
        Found {
            operation: Some(Cow::Owned(operation)),
            missing,
            again: true,
        }
    }

    /// This edit with the elements `refound` names. Its anchors stay as
    /// they were recorded.
    fn naming(&self, anchors: &Anchors, refound: &Refound, mesh: &Mesh) -> Operation {
        let mut op = self.clone();
        match &mut op {
            Self::MovePoints { points, .. }
            | Self::TransformPoints { points, .. }
            | Self::BevelPoints { points, .. }
            | Self::FillHoles { points, .. }
            | Self::WeldByDistance { points, .. } => *points = refound.points(mesh),
            Self::ExtrudePolygons { faces, .. }
            | Self::ExtrudeBent { faces, .. }
            | Self::InsetPolygons { faces, .. }
            | Self::FlipPolygons { faces, .. }
            | Self::SetMaterial { faces, .. }
            | Self::Unwrap { faces, .. }
            | Self::StraightenUvs { faces, .. }
            | Self::ProjectUvs { faces, .. }
            | Self::RelaxUvs { faces, .. }
            | Self::SetTexelDensity { faces, .. }
            | Self::SetStretchBudget { faces, .. }
            | Self::SetUvLock { faces, .. }
            | Self::SetPieceSettings { faces, .. }
            | Self::SetPackValues { faces, .. }
            | Self::SetUvIntent { faces, .. }
            | Self::PlaceOnTrim { faces, .. }
            | Self::Quadify { faces, .. } => *faces = refound.faces(),
            Self::ExtrudeEdges { edges, .. }
            | Self::BevelEdges { edges, .. }
            | Self::Groove { edges, .. }
            | Self::SetSeams { edges, .. }
            | Self::SetSeamPreference { edges, .. }
            | Self::SetHardEdges { edges, .. }
            | Self::SetCreases { edges, .. }
            | Self::SetBevelWeights { edges, .. } => *edges = refound.edges(),
            Self::TransformUvs { faces, points, .. } | Self::SetUvPins { faces, points, .. } => {
                // The anchors hold the polygons, or, with none, the points.
                if faces.is_empty() {
                    *points = refound.points(mesh);
                } else {
                    *faces = refound.faces();
                    points.clear();
                }
            }
            Self::Connect { points, edges, .. } => {
                if edges.is_empty() {
                    *points = refound.points(mesh);
                } else {
                    *edges = refound.edges();
                }
            }
            Self::Bridge { edges, faces, .. } => {
                if faces.is_empty() {
                    *edges = refound.edges();
                } else {
                    *faces = refound.faces();
                }
            }
            Self::DeleteElements {
                points,
                edges,
                faces,
                ..
            }
            | Self::Dissolve {
                points,
                edges,
                faces,
                ..
            } => {
                if !faces.is_empty() {
                    (*points, *edges, *faces) = (Vec::new(), Vec::new(), refound.faces());
                } else if !edges.is_empty() {
                    (*points, *edges) = (Vec::new(), refound.edges());
                } else {
                    *points = refound.points(mesh);
                }
            }
            Self::LoopCut { edge, position, .. } => {
                if let Some(found) = refound.edges().first().copied() {
                    *edge = found;
                    // Measured from the end nearest where the edge's lower
                    // point was, so the cut stays on the same side.
                    let was = refound.corners(0).first().map(|(_, p)| *p);
                    let (low, high) = found.ends();
                    if let (Some(was), Some(l), Some(h)) =
                        (was, mesh.position(low), mesh.position(high))
                        && h.distance(was) < l.distance(was)
                    {
                        *position = 1.0 - *position;
                    }
                }
            }
            Self::Weld { points, target, .. } => {
                *points = refound.points(mesh);
                if target.is_some() {
                    // The last anchored point; if it is gone, the one of
                    // those left nearest where it was.
                    let last = anchors.element_count().saturating_sub(1);
                    let was = refound.corners(last).first().map(|(_, p)| *p);
                    *target = point_of(refound, last).or_else(|| {
                        let was = was?;
                        let d =
                            |v: &VertexId| mesh.position(*v).map_or(f32::MAX, |p| p.distance(was));
                        points.iter().copied().min_by(|a, b| d(a).total_cmp(&d(b)))
                    });
                }
            }
            Self::SlidePoints { slides, .. } => {
                // The points, then the neighbours they slide towards.
                let n = slides.len();
                *slides = slides
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| {
                        Some(mesh::edit::Slide {
                            point: point_of(refound, i)?,
                            towards: point_of(refound, n + i)?,
                            amount: s.amount,
                        })
                    })
                    .collect();
            }
            Self::PaintColours { corners, .. } => {
                *corners = spots(anchors, refound, mesh, corners)
                    .into_iter()
                    .filter_map(|(f, v, spot)| Some((f, v, colour_at(&spot)?)))
                    .collect();
            }
            Self::SetUvs { corners, .. } => {
                let uvs = mesh::uvs::Uvs::of(mesh);
                let uv_now = |f: FaceId, v: VertexId| {
                    let k = mesh.face(f)?.iter().position(|c| *c == v)?;
                    uvs.as_ref()?.corner(mesh, f, k)
                };
                *corners = spots(anchors, refound, mesh, corners)
                    .into_iter()
                    .filter_map(|(f, v, spot)| Some((f, v, uv_at(&spot, || uv_now(f, v))?)))
                    .collect();
            }
            Self::SetCagePush { points, .. } => {
                let pushes: HashMap<VertexId, f32> = points.iter().copied().collect();
                *points = (0..anchors.element_count())
                    .filter_map(|i| {
                        let was = *anchors.shape.element(i).first()? as usize;
                        let push = pushes.get(&anchors.points.get(was)?.0)?;
                        Some((point_of(refound, i)?, *push))
                    })
                    .collect();
            }
            Self::PackUvs { islands, .. } => {
                let of: HashMap<FaceId, usize> = (islands.iter().enumerate())
                    .flat_map(|(i, (faces, _))| faces.iter().map(move |f| (*f, i)))
                    .collect();
                let mut now: Vec<BTreeSet<FaceId>> = vec![BTreeSet::new(); islands.len()];
                for (k, (was, _)) in anchors.faces.iter().flatten().enumerate() {
                    if let Some(i) = of.get(was) {
                        now[*i].extend(faces_of(refound, k));
                    }
                }
                for ((faces, _), now) in islands.iter_mut().zip(now) {
                    *faces = now.into_iter().collect();
                }
                uv::pack::whole_islands(mesh, islands);
            }
            // These name no elements, or are worked out for each side.
            Self::Mirrored { .. }
            | Self::FixFacing
            | Self::UvSet { .. }
            | Self::MakeLightmap { .. }
            | Self::PlaceShape { .. }
            | Self::RestoreUvs { .. }
            | Self::HardEdgesByAngle { .. }
            | Self::Slit { .. }
            | Self::WeldMiddle { .. }
            | Self::Sculpt { .. } => {}
        }
        op
    }

    /// Whether this is an edit that can be recorded without keeping where
    /// its elements are (vertex colours, UVs laid by hand, packing, the
    /// baker's cage), and was: recording it adds that.
    pub(crate) fn wants_anchors(&self) -> bool {
        matches!(
            self,
            Self::PaintColours { anchors: None, .. }
                | Self::SetUvs { anchors: None, .. }
                | Self::SetCagePush { anchors: None, .. }
                | Self::PackUvs { anchors: None, .. }
        )
    }

    /// This edit, which names elements of `mesh`, with its anchors recorded
    /// afresh in `mesh`.
    #[must_use]
    pub(crate) fn anchored_again(mut self, mesh: &Mesh) -> Self {
        // The kinds that can name every polygon of a heavy shape.
        let faces: Option<Vec<FaceId>> = match &self {
            Self::PaintColours { corners, .. } => {
                Some(first_faces(corners.iter().map(|c| c.0), mesh).collect())
            }
            Self::SetUvs { corners, .. } => {
                Some(first_faces(corners.iter().map(|c| c.0), mesh).collect())
            }
            _ => None,
        };
        let fresh = match faces {
            Some(faces) => Anchors::record_faces(mesh, &faces),
            None => match self.elements(mesh) {
                Some((kind, elements)) => Anchors::record(mesh, kind, &elements),
                None => return self,
            },
        };
        if let Some(anchors) = self.anchors_slot() {
            *anchors = fresh;
        }
        self
    }

    /// The elements of `mesh` this edit names, each by its points, in the
    /// order its anchors keep them. `None` for an edit that names none.
    fn elements(&self, mesh: &Mesh) -> Option<(ElementKind, Vec<Vec<VertexId>>)> {
        let of_points = |points: &[VertexId]| points.iter().map(|v| vec![*v]).collect();
        let of_edges = |edges: &[EdgeKey]| {
            edges
                .iter()
                .map(|e| vec![e.ends().0, e.ends().1])
                .collect::<Vec<_>>()
        };
        let of_faces = |faces: &mut dyn Iterator<Item = FaceId>| {
            faces
                .map(|f| mesh.face(f).unwrap_or_default().to_vec())
                .collect::<Vec<_>>()
        };
        use ElementKind::{Edges, Points, Polygons};
        Some(match self {
            Self::BevelPoints { points, .. }
            | Self::FillHoles { points, .. }
            | Self::WeldByDistance { points, .. } => (Points, of_points(points)),
            // Selected as points, edges or polygons: kept as they were
            // chosen.
            Self::MovePoints {
                points, anchors, ..
            }
            | Self::TransformPoints {
                points, anchors, ..
            } => match anchors {
                Some(a) => {
                    let ids = |i: usize| {
                        let element = a.shape.element(i).iter();
                        element
                            .filter_map(|p| Some(a.points.get(*p as usize)?.0))
                            .collect()
                    };
                    match a.refind(mesh) {
                        None => (a.kind(), (0..a.element_count()).map(ids).collect()),
                        Some(r) => (a.kind(), refound_points(&r, a.element_count(), mesh)),
                    }
                }
                None => (Points, of_points(points)),
            },
            Self::ExtrudePolygons { faces, .. }
            | Self::ExtrudeBent { faces, .. }
            | Self::InsetPolygons { faces, .. }
            | Self::FlipPolygons { faces, .. }
            | Self::SetMaterial { faces, .. }
            | Self::Unwrap { faces, .. }
            | Self::StraightenUvs { faces, .. }
            | Self::ProjectUvs { faces, .. }
            | Self::RelaxUvs { faces, .. }
            | Self::SetTexelDensity { faces, .. }
            | Self::SetStretchBudget { faces, .. }
            | Self::SetUvLock { faces, .. }
            | Self::SetPieceSettings { faces, .. }
            | Self::SetPackValues { faces, .. }
            | Self::SetUvIntent { faces, .. }
            | Self::PlaceOnTrim { faces, .. }
            | Self::Quadify { faces, .. } => (Polygons, of_faces(&mut faces.iter().copied())),
            Self::ExtrudeEdges { edges, .. }
            | Self::BevelEdges { edges, .. }
            | Self::Groove { edges, .. }
            | Self::SetSeams { edges, .. }
            | Self::SetSeamPreference { edges, .. }
            | Self::SetHardEdges { edges, .. }
            | Self::SetCreases { edges, .. }
            | Self::SetBevelWeights { edges, .. } => (Edges, of_edges(edges)),
            Self::LoopCut { edge, .. } => (Edges, of_edges(&[*edge])),
            Self::TransformUvs { faces, points, .. } | Self::SetUvPins { faces, points, .. } => {
                if faces.is_empty() {
                    (Points, of_points(points))
                } else {
                    (Polygons, of_faces(&mut faces.iter().copied()))
                }
            }
            Self::Connect { points, edges, .. } => {
                if edges.is_empty() {
                    (Points, of_points(points))
                } else {
                    (Edges, of_edges(edges))
                }
            }
            Self::Bridge { edges, faces, .. } => {
                if faces.is_empty() {
                    (Edges, of_edges(edges))
                } else {
                    (Polygons, of_faces(&mut faces.iter().copied()))
                }
            }
            Self::DeleteElements {
                points,
                edges,
                faces,
                ..
            }
            | Self::Dissolve {
                points,
                edges,
                faces,
                ..
            } => {
                if !faces.is_empty() {
                    (Polygons, of_faces(&mut faces.iter().copied()))
                } else if !edges.is_empty() {
                    (Edges, of_edges(edges))
                } else {
                    (Points, of_points(points))
                }
            }
            Self::Weld { points, target, .. } => {
                // The target last.
                let mut list: Vec<Vec<VertexId>> = of_points(points);
                list.extend(target.map(|t| vec![t]));
                (Points, list)
            }
            Self::SlidePoints { slides, .. } => (
                Points,
                slides
                    .iter()
                    .map(|s| vec![s.point])
                    .chain(slides.iter().map(|s| vec![s.towards]))
                    .collect(),
            ),
            Self::PaintColours { corners, .. } => {
                let mut faces = first_faces(corners.iter().map(|c| c.0), mesh);
                (Polygons, of_faces(&mut faces))
            }
            Self::SetUvs { corners, .. } => {
                let mut faces = first_faces(corners.iter().map(|c| c.0), mesh);
                (Polygons, of_faces(&mut faces))
            }
            Self::SetCagePush { points, .. } => {
                (Points, points.iter().map(|(v, _)| vec![*v]).collect())
            }
            Self::PackUvs { islands, .. } => (
                Polygons,
                of_faces(&mut islands.iter().flat_map(|(f, _)| f.iter().copied())),
            ),
            Self::Mirrored { .. }
            | Self::FixFacing
            | Self::UvSet { .. }
            | Self::MakeLightmap { .. }
            | Self::PlaceShape { .. }
            | Self::RestoreUvs { .. }
            | Self::HardEdgesByAngle { .. }
            | Self::Slit { .. }
            | Self::WeldMiddle { .. }
            | Self::Sculpt { .. } => return None,
        })
    }
}

impl Scene {
    /// `operation`, about to be recorded in layer `layer` of `id` (at the
    /// end, or in place of edit `index`), keeping where its elements are if
    /// it is of a kind that comes without ([`Operation::wants_anchors`]).
    pub(crate) fn anchored(
        &self,
        id: ObjectId,
        layer: usize,
        index: Option<usize>,
        operation: &Operation,
    ) -> Operation {
        let operation = operation.clone();
        if !operation.wants_anchors() {
            return operation;
        }
        let Some(object) = self.object(id) else {
            return operation;
        };
        let layers = object.stack.layers();
        let last = |i: usize| {
            layers.get(layer).is_some_and(|l| i + 1 == l.entries.len())
                && layers[layer + 1..].iter().all(|l| !l.enabled)
        };
        // These kinds leave the shape's elements as they are, so the shape
        // after one will do as well as the shape before it.
        let mesh = match index {
            Some(i) if !last(i) => {
                let mut below = layers[..=layer.min(layers.len().saturating_sub(1))].to_vec();
                if let Some(l) = below.last_mut() {
                    l.entries.truncate(i);
                }
                let below = Stack::from_layers(below);
                crate::stack::evaluate_once(&object.kind, &below, &self.eval_context())
            }
            _ => self.evaluated(id),
        };
        match mesh {
            Some(shape) => operation.anchored_again(&shape.mesh),
            None => operation,
        }
    }
}

impl ModifierKind {
    /// This modifier, whose settings name points or polygons of `mesh` (the
    /// shape as modelled), keeping where they are, unless it does already.
    #[must_use]
    pub(crate) fn anchored_in(mut self, mesh: &Mesh) -> Self {
        if self.anchors().is_some() {
            return self;
        }
        match &mut self {
            Self::Displace(DisplaceSettings {
                points, anchors, ..
            })
            | Self::Shrinkwrap(ShrinkwrapSettings {
                points, anchors, ..
            }) => {
                let list: Vec<Vec<VertexId>> = points.iter().map(|v| vec![*v]).collect();
                *anchors = (!list.is_empty())
                    .then(|| Anchors::record(mesh, ElementKind::Points, &list))
                    .flatten();
            }
            Self::Scatter(ScatterSettings {
                polygons, anchors, ..
            }) => {
                let list: Vec<Vec<VertexId>> = polygons
                    .iter()
                    .map(|f| mesh.face(*f).unwrap_or_default().to_vec())
                    .collect();
                *anchors = (!list.is_empty())
                    .then(|| Anchors::record(mesh, ElementKind::Polygons, &list))
                    .flatten();
            }
            _ => {}
        }
        self
    }

    /// Where its chosen points or polygons were, if it has any and keeps
    /// that. Places kept for another choice than the one it has now don't
    /// count.
    pub(crate) fn anchors(&self) -> Option<&Anchors> {
        let of_points = |points: &[VertexId], anchors: &'_ Option<Anchors>| {
            anchors.as_ref().is_some_and(|a| {
                a.kind() == ElementKind::Points
                    && a.points.len() == points.len()
                    && a.points.iter().zip(points).all(|((v, _), p)| v == p)
            })
        };
        let (kept, anchors) = match self {
            Self::Displace(s) => (of_points(&s.points, &s.anchors), &s.anchors),
            Self::Shrinkwrap(s) => (of_points(&s.points, &s.anchors), &s.anchors),
            Self::Scatter(s) => {
                let faces = s.anchors.as_ref().and_then(|a| a.faces.as_ref());
                let kept = faces.is_some_and(|f| {
                    f.len() == s.polygons.len()
                        && f.iter().zip(&s.polygons).all(|((a, _), b)| a == b)
                });
                (kept, &s.anchors)
            }
            _ => return None,
        };
        anchors.as_ref().filter(|_| kept)
    }

    /// Forgets where its chosen points or polygons were, to be kept afresh.
    pub(crate) fn forget_places(&mut self) {
        match self {
            Self::Displace(s) => s.anchors = None,
            Self::Shrinkwrap(s) => s.anchors = None,
            Self::Scatter(s) => s.anchors = None,
            _ => {}
        }
    }

    /// This modifier with its chosen points or polygons named as they are
    /// in `mesh`, the shape as modelled now; `None` when they are named so
    /// already. With none of them left, it names one that isn't there, so
    /// it says so rather than taking the whole shape.
    pub(crate) fn found_in(&self, mesh: &Mesh) -> Option<Self> {
        let refound = self.anchors()?.refind(mesh)?;
        let mut kind = self.clone();
        match &mut kind {
            Self::Displace(DisplaceSettings { points, .. })
            | Self::Shrinkwrap(ShrinkwrapSettings { points, .. }) => {
                *points = refound.points(mesh);
                if points.is_empty() {
                    points.push(VertexId::from_raw(u32::MAX));
                }
            }
            Self::Scatter(ScatterSettings { polygons, .. }) => {
                *polygons = refound.faces();
                if polygons.is_empty() {
                    polygons.push(FaceId::from_raw(u32::MAX));
                }
            }
            _ => {}
        }
        Some(kind)
    }
}

/// The points of each of `count` anchored elements as they are now, those
/// not found left out.
fn refound_points(refound: &Refound, count: usize, mesh: &Mesh) -> Vec<Vec<VertexId>> {
    (0..count)
        .flat_map(|i| refound.of(i))
        .map(|e| match e {
            Element::Point(v) => vec![*v],
            Element::Edge(e) => vec![e.ends().0, e.ends().1],
            Element::Polygon(f) => mesh.face(*f).unwrap_or_default().to_vec(),
        })
        .collect()
}

/// The point anchored point `i` is now.
fn point_of(refound: &Refound, i: usize) -> Option<VertexId> {
    match refound.of(i) {
        [Element::Point(v), ..] => Some(*v),
        _ => None,
    }
}

/// The polygons corners are listed for, each once, in the order first
/// listed, leaving out those not in `mesh`.
fn first_faces<'a>(
    faces: impl Iterator<Item = FaceId> + 'a,
    mesh: &'a Mesh,
) -> impl Iterator<Item = FaceId> + 'a {
    let mut seen: Vec<bool> = Vec::new();
    faces.filter(move |f| {
        if mesh.face(*f).is_none() {
            return false;
        }
        let slot = f.get() as usize;
        if slot >= seen.len() {
            seen.resize((slot + 1).max(seen.len() * 2), false);
        }
        !std::mem::replace(&mut seen[slot], true)
    })
}

/// The polygons anchored polygon `i` is now.
fn faces_of(refound: &Refound, i: usize) -> impl Iterator<Item = FaceId> + '_ {
    refound.of(i).iter().filter_map(|e| match e {
        Element::Polygon(f) => Some(*f),
        _ => None,
    })
}

/// Where a corner of a polygon as it is now sits in the polygon an edit was
/// made on, and the values that one's corners were given there (`None`: a
/// corner given none).
enum Spot<T> {
    /// On this corner, which was given this.
    On(T),
    /// Between corners: how much each counts, and what it was given.
    Between(Vec<(f32, Option<T>)>),
    /// Outside it, as the polygon has grown since: the place, and the
    /// corners given a value, where they were.
    Beyond(Vec3, Vec<(Vec3, T)>),
}

impl<T: Copy> Spot<T> {
    /// What the given corner nearest `at` was given.
    fn nearest(at: Vec3, given: &[(Vec3, T)]) -> Option<T> {
        given
            .iter()
            .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)))
            .map(|(_, v)| *v)
    }
}

/// The colour at a spot: blended between corners, left as it is where most
/// of what counts was given none.
fn colour_at(spot: &Spot<[u8; 4]>) -> Option<[u8; 4]> {
    match spot {
        Spot::On(c) => Some(*c),
        Spot::Beyond(at, given) => Spot::nearest(*at, given),
        Spot::Between(parts) => {
            let given = || parts.iter().filter_map(|(w, c)| Some((*w, (*c)?)));
            let share: f32 = given().map(|(w, _)| w).sum();
            let sum: Vec4 = given().map(|(w, c)| Vec4::from(c.map(f32::from)) * w).sum();
            (share > 0.5).then(|| {
                (sum / share)
                    .to_array()
                    .map(|x| x.round().clamp(0.0, 255.0) as u8)
            })
        }
    }
}

/// The UV at a spot: blended between corners, with the UV it has now for
/// those given none, and laid on flat beyond them.
fn uv_at(spot: &Spot<Vec2>, now: impl Fn() -> Option<Vec2>) -> Option<Vec2> {
    match spot {
        Spot::On(uv) => Some(*uv),
        Spot::Beyond(at, given) => laid_on(given, *at).or_else(|| Spot::nearest(*at, given)),
        Spot::Between(parts) => {
            let given = || parts.iter().filter_map(|(w, uv)| Some((*w, (*uv)?)));
            let share: f32 = given().map(|(w, _)| w).sum();
            let sum: Vec2 = given().map(|(w, uv)| uv * w).sum();
            if share <= 1e-4 {
                return None;
            }
            let whole = sum / share;
            Some(match now() {
                Some(now) if share < 1.0 - 1e-4 => sum + now * (1.0 - share),
                _ => whole,
            })
        }
    }
}

/// The flat layout that fits `given` corners' UVs best, carried on to `at`.
fn laid_on(given: &[(Vec3, Vec2)], at: Vec3) -> Option<Vec2> {
    let origin = given.first()?.0;
    let normal = given
        .iter()
        .zip(given.iter().cycle().skip(1))
        .map(|(a, b)| (a.0 - origin).cross(b.0 - origin))
        .sum::<Vec3>()
        .try_normalize()?;
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let flat = |p: Vec3| Vec3::new((p - origin).dot(u), (p - origin).dot(v), 1.0);
    // Least squares: uv = M · (x, y, 1).
    let mut squares = Mat3::ZERO;
    let (mut to_u, mut to_v) = (Vec3::ZERO, Vec3::ZERO);
    for (p, uv) in given {
        let x = flat(*p);
        squares += Mat3::from_cols(x * x.x, x * x.y, x * x.z);
        to_u += x * uv.x;
        to_v += x * uv.y;
    }
    let scale = squares.x_axis.x.max(squares.y_axis.y);
    if squares.determinant().abs() <= 1e-6 * scale * scale {
        return None;
    }
    let inverse = squares.inverse();
    let x = flat(at);
    let uv = Vec2::new((inverse * to_u).dot(x), (inverse * to_v).dot(x));
    uv.is_finite().then_some(uv)
}

/// How much each corner of the polygon through `places` counts at `at`,
/// inside it: on a side, only that side's two ends do.
fn shares(places: &[Vec3], at: Vec3) -> Vec<f32> {
    let n = places.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, along) = (places[i], places[j] - places[i]);
        let length = along.length();
        let t = (at - a).dot(along) / (length * length).max(1e-12);
        if (0.0..=1.0).contains(&t) && (a + along * t).distance(at) <= length * 1e-4 {
            let mut out = vec![0.0; n];
            (out[i], out[j]) = (1.0 - t, t);
            return out;
        }
    }
    mesh::builder::shares_inside(places, at)
}

/// Every corner of the polygons `refound` names that has a value coming,
/// and where it sits in the polygon it was, whose corners' values are
/// `listed`.
fn spots<T: Copy>(
    anchors: &Anchors,
    refound: &Refound,
    mesh: &Mesh,
    listed: &[(FaceId, VertexId, T)],
) -> Vec<(FaceId, VertexId, Spot<T>)> {
    let mut given: HashMap<FaceId, Vec<(VertexId, T)>> = HashMap::new();
    for (f, v, value) in listed {
        given.entry(*f).or_default().push((*v, *value));
    }
    let mut out = Vec::new();
    for (i, (was, _)) in anchors.faces.iter().flatten().enumerate() {
        let Some(given) = given.get(was) else {
            continue;
        };
        let old = refound.corners(i);
        let places: Vec<Vec3> = old.iter().map(|(_, p)| *p).collect();
        let values: Vec<Option<T>> = anchors
            .shape
            .element(i)
            .iter()
            .map(|p| {
                let id = anchors.points.get(*p as usize)?.0;
                given.iter().find(|(v, _)| *v == id).map(|(_, t)| *t)
            })
            .collect();
        for face in faces_of(refound, i) {
            for v in mesh.face(face).unwrap_or_default() {
                let spot = if let Some(k) = old.iter().position(|(now, _)| *now == Some(*v)) {
                    match values.get(k).copied().flatten() {
                        Some(value) => Spot::On(value),
                        None => continue,
                    }
                } else {
                    let at = mesh.position(*v).unwrap_or_default();
                    if mesh::anchors::holds(&places, at) {
                        let shares = shares(&places, at);
                        Spot::Between(shares.into_iter().zip(values.iter().copied()).collect())
                    } else {
                        let given = places.iter().zip(&values);
                        Spot::Beyond(at, given.filter_map(|(p, v)| Some((*p, (*v)?))).collect())
                    }
                };
                out.push((face, *v, spot));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
