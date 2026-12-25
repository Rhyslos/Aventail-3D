//! Version 116 of the project file ([decision 0324](../../../../docs/decisions/0324-edits-keep-their-place.md)):
//! version 115's, with more kept about where each edit's elements were, so
//! an edit finds them again whatever becomes of the edits below it:
//!
//! - beside the anchors versions 2, 5 and 27 store: the box of the
//!   primitive under the edits, and each polygon's number and stable name
//!   ([`MoreV116`]);
//! - whole anchors ([`AnchorsV116`]) for the edits that had none (vertex
//!   colours, UVs laid by hand, packing, the baker's cage) and for the
//!   chosen points and polygons of Displace, Shrinkwrap and Scatter.
//!
//! Older files hold none of it: their edits find their elements as they
//! did, or better, by their places as they were
//! ([`mesh::Anchors::refind`]), and those without anchors by number.

use super::v1::Problem;
use crate::limits::Bounded;
use mesh::{AnchorShape, Anchors, BaseBox, Bounds, ElementKind};
use scene::{Document, EditId, FaceId, ObjectId, VertexId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use words::{tr, trf};

/// What is kept about one edit's elements beyond version 115.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct EditV116 {
    /// The object.
    pub(crate) object: u64,
    /// The edit.
    pub(crate) edit: u64,
    /// More about the anchors stored with the edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) more: Option<MoreV116>,
    /// The anchors of an edit stored without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) whole: Option<AnchorsV116>,
}

/// More about anchors stored by an older version's model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct MoreV116 {
    /// The primitive's box; none for a plain mesh.
    pub(crate) base: Option<[[f32; 3]; 2]>,
    /// Each polygon's number and name (0 for none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) faces: Option<Bounded<(u32, u64)>>,
    /// Every element's points, by their place in the list of points, where
    /// two of those are on one spot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) corners: Option<Bounded<u32>>,
}

/// Anchors, whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct AnchorsV116 {
    /// The shape's box.
    pub(crate) bounds: [[f32; 3]; 2],
    /// Each point and where it was.
    pub(crate) points: Bounded<(u32, [f32; 3])>,
    /// The points' names, if every one had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) names: Option<Bounded<u64>>,
    /// The structure's fingerprint.
    pub(crate) structure: Option<u64>,
    /// Whether they are polygons, rather than points.
    pub(crate) polygons: bool,
    /// Every element's points, by their place in `points`.
    pub(crate) corners: Bounded<u32>,
    /// Where each polygon ends in `corners`.
    #[serde(default = "Bounded::new", skip_serializing_if = "no_ends")]
    pub(crate) ends: Bounded<u32>,
    /// See [`MoreV116`].
    pub(crate) base: Option<[[f32; 3]; 2]>,
    /// See [`MoreV116`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) faces: Option<Bounded<(u32, u64)>>,
}

fn no_ends(ends: &Bounded<u32>) -> bool {
    ends.is_empty()
}

fn box_of(base: BaseBox) -> Option<[[f32; 3]; 2]> {
    match base {
        BaseBox::Fixed => None,
        BaseBox::Sized(b) => Some([b.min.to_array(), b.max.to_array()]),
    }
}

fn bounds_from(corners: [[f32; 3]; 2]) -> Result<Bounds, Problem> {
    Bounds::new(corners[0].into(), corners[1].into())
        .filter(|b| b.min.is_finite() && b.max.is_finite())
        .ok_or_else(|| tr("its recorded box isn't a real box").to_string())
}

fn base_from(base: Option<[[f32; 3]; 2]>) -> Result<BaseBox, Problem> {
    Ok(match base {
        None => BaseBox::Fixed,
        Some(b) => BaseBox::Sized(bounds_from(b)?),
    })
}

fn faces_of(faces: &[(FaceId, u64)]) -> Bounded<(u32, u64)> {
    faces.iter().map(|(f, name)| (f.get(), *name)).collect()
}

/// The polygons' numbers and names, checked against the elements they go
/// with.
fn faces_from(
    faces: Option<Bounded<(u32, u64)>>,
    shape: &AnchorShape,
) -> Result<Option<Vec<(FaceId, u64)>>, Problem> {
    let Some(faces) = faces else {
        return Ok(None);
    };
    if shape.kind() != ElementKind::Polygons || faces.len() != shape.len() {
        return Err(tr("an edit's polygons don't fit its recorded places").into());
    }
    Ok(Some(
        faces
            .into_iter()
            .map(|(f, name)| (FaceId::from_raw(f), name))
            .collect(),
    ))
}

/// Whether two of the anchored points are on one spot, so the elements'
/// places don't say which they mean.
fn on_one_spot(anchors: &Anchors) -> bool {
    let mut seen = HashSet::new();
    anchors
        .points
        .iter()
        .any(|(_, p)| !seen.insert(p.to_array().map(f32::to_bits)))
}

impl MoreV116 {
    fn of(anchors: &Anchors) -> Option<Self> {
        Some(Self {
            base: box_of(anchors.base?),
            faces: anchors.faces.as_deref().map(faces_of),
            corners: on_one_spot(anchors)
                .then(|| anchors.shape.lists().0.iter().copied().collect()),
        })
    }

    fn add_to(self, anchors: &mut Anchors) -> Result<(), Problem> {
        if let Some(corners) = self.corners {
            let damaged = || -> Problem { tr("an edit's recorded places are damaged").into() };
            let points = anchors.points.len();
            if corners.iter().any(|c| *c as usize >= points) {
                return Err(damaged());
            }
            let (kind, ends) = (anchors.kind(), anchors.shape.lists().1.to_vec());
            anchors.shape = AnchorShape::from_lists(kind, corners.into_iter().collect(), ends)
                .ok_or_else(damaged)?;
        }
        anchors.faces = faces_from(self.faces, &anchors.shape)?;
        anchors.base = Some(base_from(self.base)?);
        Ok(())
    }
}

impl AnchorsV116 {
    /// The stored form of `anchors` (of points or polygons; `None` for
    /// edges, which every edit stores with an older model).
    pub(crate) fn of(anchors: &Anchors) -> Option<Self> {
        let polygons = match anchors.kind() {
            ElementKind::Points => false,
            ElementKind::Polygons => true,
            ElementKind::Edges => return None,
        };
        let (corners, ends) = anchors.shape.lists();
        Some(Self {
            bounds: [anchors.bounds.min.to_array(), anchors.bounds.max.to_array()],
            points: anchors
                .points
                .iter()
                .map(|(v, p)| (v.get(), p.to_array()))
                .collect(),
            names: anchors.names.as_ref().map(|n| n.iter().copied().collect()),
            structure: anchors.structure,
            polygons,
            corners: corners.iter().copied().collect(),
            ends: ends.iter().copied().collect(),
            base: box_of(anchors.base.unwrap_or_default()),
            faces: anchors.faces.as_deref().map(faces_of),
        })
    }

    /// The anchors, every value checked.
    pub(crate) fn anchors(self) -> Result<Anchors, Problem> {
        let damaged = || -> Problem { tr("an edit's recorded places are damaged").into() };
        let points: Vec<(VertexId, glam::Vec3)> = self
            .points
            .into_iter()
            .map(|(v, p)| (VertexId::from_raw(v), glam::Vec3::from_array(p)))
            .collect();
        let names: Option<Vec<u64>> = self.names.map(|n| n.into_iter().collect());
        if points.iter().any(|(_, p)| !p.is_finite())
            || names
                .as_ref()
                .is_some_and(|n| n.len() != points.len() || n.contains(&0))
            || self.corners.iter().any(|c| *c as usize >= points.len())
        {
            return Err(damaged());
        }
        let kind = if self.polygons {
            ElementKind::Polygons
        } else {
            ElementKind::Points
        };
        let shape = AnchorShape::from_lists(
            kind,
            self.corners.into_iter().collect(),
            self.ends.into_iter().collect(),
        )
        .ok_or_else(damaged)?;
        Ok(Anchors {
            bounds: bounds_from(self.bounds)?,
            points,
            faces: faces_from(self.faces, &shape)?,
            shape,
            structure: self.structure,
            names,
            base: Some(base_from(self.base)?),
        })
    }
}

/// The stored form of a modifier's chosen elements' places.
pub(crate) fn places_of(anchors: &Option<Anchors>) -> Option<Box<AnchorsV116>> {
    AnchorsV116::of(anchors.as_ref()?).map(Box::new)
}

/// Those places read back. Damaged ones are left out: the modifier then
/// goes by its elements' numbers, as before version 116.
pub(crate) fn places_from(stored: &Option<Box<AnchorsV116>>) -> Option<Anchors> {
    (**stored.as_ref()?).clone().anchors().ok()
}

/// What is kept beside each edit of `document`.
pub(crate) fn edits_of(document: &Document) -> Bounded<EditV116> {
    let scene = document.scene();
    let mut out = Vec::new();
    for (id, _) in scene.walk() {
        let layers = scene.object(id).map_or(&[][..], |o| o.stack.layers());
        for entry in layers.iter().flat_map(|l| &l.entries) {
            let Some(anchors) = entry.operation.anchors() else {
                continue;
            };
            // The kinds whose stored form has no room for anchors.
            let alone = entry.operation.keeps_places_apart();
            let (more, whole) = if alone {
                (None, AnchorsV116::of(anchors))
            } else {
                (MoreV116::of(anchors), None)
            };
            if more.is_some() || whole.is_some() {
                out.push(EditV116 {
                    object: id.get(),
                    edit: entry.id.get(),
                    more,
                    whole,
                });
            }
        }
    }
    out.into()
}

/// `document` with what is kept beside each edit read back.
pub(crate) fn with_edits(
    mut document: Document,
    stored: Bounded<EditV116>,
) -> Result<Document, Problem> {
    let mut by_object: BTreeMap<u64, BTreeMap<EditId, EditV116>> = BTreeMap::new();
    for entry in stored.0 {
        let edits = by_object.entry(entry.object).or_default();
        if edits.insert(EditId::from_raw(entry.edit), entry).is_some() {
            return Err(tr("an edit's places are stored twice").into());
        }
    }
    for (object, mut edits) in by_object {
        let gone = || trf!("places are stored for object {}, which isn't there", object);
        let id = ObjectId::from_raw(object);
        document = document
            .with_edit_places(id, |edit, slot| {
                let Some(stored) = edits.remove(&edit) else {
                    return Ok(());
                };
                match (stored.more, stored.whole, slot) {
                    (Some(more), None, Some(anchors)) => more.add_to(anchors),
                    (None, Some(whole), slot @ None) => {
                        *slot = Some(whole.anchors()?);
                        Ok(())
                    }
                    _ => Err(tr("places are stored for an edit that doesn't keep them so").into()),
                }
            })
            .unwrap_or_else(|| Err(gone()))?;
        if let Some(edit) = edits.keys().next() {
            return Err(trf!(
                "places are stored for edit {}, which isn't there",
                edit.get()
            ));
        }
    }
    Ok(document)
}
