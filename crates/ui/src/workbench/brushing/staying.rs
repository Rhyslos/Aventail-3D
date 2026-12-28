//! Painting only here ([decision 0354](../../../../../docs/decisions/0354-paint-only-here.md)):
//! the texels a stroke may change, by what the Paint tab's Stay on list
//! says: the UV piece or the part it begins on, or the selected polygons.

use super::super::Workbench;
use super::{StrokePlace, mirroring};
use crate::attributes::StayOn;
use crate::text::tr;
use glam::Vec2;
use paint::surface::{PaintTriangle, barycentric};
use paint::{Area, Areas, PaintSurface};
use scene::ObjectId;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Why nothing is painted with Selected polygons and none selected.
pub(in crate::workbench) const NONE_SELECTED: &str = crate::text!(
    "No polygons are selected here. Select some in the Polygons mode, or set Stay on in the \
     Paint tab to Everything."
);

/// What the last stroke stayed on, for the next one.
#[derive(Debug)]
pub(super) struct Stayed {
    on: StayOn,
    /// The shapes, their slots, and their selected polygons, if those
    /// matter.
    shapes: Vec<(Arc<PaintSurface>, Vec<u32>, BTreeSet<u32>)>,
    areas: Arc<Areas>,
    /// The numbers of what it stayed on, and its texels.
    area: Option<(Vec<u32>, Arc<Area>)>,
}

impl Stayed {
    fn is(
        &self,
        (on, size): (StayOn, u32),
        shapes: &[(Arc<PaintSurface>, Vec<u32>, BTreeSet<u32>)],
    ) -> bool {
        self.on == on
            && self.areas.size() == size
            && self.shapes.len() == shapes.len()
            && (self.shapes.iter().zip(shapes))
                .all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1 && a.2 == b.2)
    }
}

/// What each of `surface`'s triangles belongs to.
fn belongs(on: StayOn, surface: &PaintSurface, selected: &BTreeSet<u32>) -> Vec<usize> {
    match on {
        StayOn::Piece => paint::fill::pieces(surface),
        StayOn::Part => paint::area::parts(surface),
        StayOn::Everything => vec![0; surface.triangles().len()],
        StayOn::Selected => (surface.triangles().iter())
            .map(|t| usize::from(selected.contains(&t.face)))
            .collect(),
    }
}

/// The number [`belongs`] gives the selected polygons, among all shapes'.
const SELECTED: u32 = 2;

impl Workbench {
    /// The texels a stroke at `place` may change, on a texture `size` texels
    /// across, begun at `uv` on `triangle`; `None` for all, or why it can
    /// change none.
    pub(super) fn stays_on(
        &mut self,
        place: &StrokePlace,
        (uv, triangle): (Vec2, &PaintTriangle),
        size: u32,
    ) -> Result<Option<Arc<Area>>, String> {
        let on = self.attributes.brush.stay_on;
        if on == StayOn::Everything || matches!(place, StrokePlace::Flat { repeats: true, .. }) {
            return Ok(None);
        }
        let selected = |id: ObjectId| -> BTreeSet<u32> {
            let chosen = self
                .document
                .elements(id)
                .filter(|_| on == StayOn::Selected);
            chosen.map_or_else(BTreeSet::new, |s| s.polygons().map(|f| f.get()).collect())
        };
        let shapes: Vec<(Arc<PaintSurface>, Vec<u32>, BTreeSet<u32>)> = match place {
            StrokePlace::Model {
                id, surface, slots, ..
            } => vec![(Arc::clone(surface), slots.clone(), selected(*id))],
            StrokePlace::Flat { targets, ids, .. } => (targets.iter().zip(ids))
                .map(|((surface, slots), id)| (Arc::clone(surface), slots.clone(), selected(*id)))
                .collect(),
        };
        if on == StayOn::Selected && shapes.iter().all(|(_, _, chosen)| chosen.is_empty()) {
            return Err(tr(NONE_SELECTED).to_string());
        }
        let kept = (self.brushing.stayed.take()).filter(|s| s.is((on, size), &shapes));
        let mut stayed = kept.unwrap_or_else(|| {
            let parts = (shapes.iter()).map(|(surface, slots, chosen)| {
                (&**surface, &slots[..], belongs(on, surface, chosen))
            });
            let areas = Arc::new(Areas::of(parts, size, on == StayOn::Selected));
            Stayed {
                on,
                shapes,
                areas,
                area: None,
            }
        });
        let of = if on == StayOn::Selected {
            vec![SELECTED]
        } else {
            begun_on(&stayed, place, (uv, triangle))
        };
        let area = match stayed.area.take() {
            Some((was, area)) if was == of => area,
            _ => Arc::new(stayed.areas.area(of.clone())),
        };
        stayed.area = Some((of, Arc::clone(&area)));
        self.brushing.stayed = Some(stayed);
        Ok(Some(area))
    }
}

/// The numbers of what a stroke begun at `uv` on `triangle` begins on, and
/// of what its other side does, when it mirrors.
fn begun_on(
    stayed: &Stayed,
    place: &StrokePlace,
    (uv, triangle): (Vec2, &PaintTriangle),
) -> Vec<u32> {
    let number = |shape: usize, at: usize| stayed.areas.number(shape, at);
    let first = stayed
        .shapes
        .iter()
        .enumerate()
        .find_map(|(i, (surface, ..))| {
            let at = surface.triangles().iter().position(|t| t == triangle)?;
            number(i, at)
        });
    let mut of: Vec<u32> = first.into_iter().collect();
    match place {
        StrokePlace::Model {
            surface,
            slots,
            mirror: Some(mirror),
            ..
        } => {
            let w = barycentric(uv, triangle.uvs).unwrap_or([1.0 / 3.0; 3]);
            let p = triangle.points;
            let there = p[0] * w[0] + p[1] * w[1] + p[2] * w[2];
            let other = surface.closest(mirror.reflect.transform_point3(there), slots);
            of.extend(other.and_then(|(at, _)| number(0, at)));
        }
        StrokePlace::Flat { mirror: true, .. } => {
            let there = mirroring::flipped_uv(uv);
            of.extend(
                stayed
                    .shapes
                    .iter()
                    .enumerate()
                    .find_map(|(i, (surface, ..))| {
                        number(i, paint::flat::triangle_at(surface, there)?)
                    }),
            );
        }
        _ => {}
    }
    of.sort_unstable();
    of.dedup();
    of
}
