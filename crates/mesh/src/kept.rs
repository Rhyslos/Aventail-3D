//! A shape put away flat, as Unwrap History keeps the shape each version
//! of the unwrap lay on ([decision 0346](../../../docs/decisions/0346-unwrap-history.md)):
//! its points and polygons by their ids, their UVs, seams and material
//! slots, and nothing else.
//!
//! Keeping one costs nothing at first: the mesh is shared. Once put away
//! ([`KeptShape::put_away`], on a thread of its own) it takes a few bytes a
//! corner, and versions made before and after an unwrap share all but the
//! UVs. The mesh is made again when it is looked at.

use crate::attributes::{AttributeValues, Domain, SEAM, UV, Value};
use crate::material::MATERIAL;
use crate::uvs::Uvs;
use crate::{EdgeKey, FaceId, Mesh, VertexId, uv_sets};
use glam::{Vec2, Vec3};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A shape's points and polygons, laid out in lists.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Form {
    /// Each point's id, going up.
    pub point_ids: Vec<u32>,
    /// Each point's place, in the same order.
    pub points: Vec<Vec3>,
    /// Each polygon's id, going up.
    pub face_ids: Vec<u32>,
    /// How many corners each has, in the same order.
    pub counts: Vec<u32>,
    /// Every polygon's corners, one polygon after the other: point ids.
    pub corners: Vec<u32>,
    /// Each polygon's material slot; none when all use the first.
    pub slots: Vec<u32>,
}

impl Form {
    fn of(mesh: &Mesh) -> Self {
        let mut out = Self::default();
        for (v, p) in mesh.vertices() {
            out.point_ids.push(v.get());
            out.points.push(p);
        }
        for (f, list) in mesh.faces() {
            out.face_ids.push(f.get());
            out.counts.push(list.len() as u32);
            out.corners.extend(list.iter().map(|v| v.get()));
            out.slots.push(crate::material::slot_of(mesh, f));
        }
        if out.slots.iter().all(|s| *s == 0) {
            out.slots.clear();
        }
        out
    }

    /// Whether the lists fit together: ids going up, a slot for each
    /// polygon or none, as many corners as the polygons say.
    fn is_sound(&self) -> bool {
        let up = |ids: &[u32]| ids.windows(2).all(|w| w[0] < w[1]);
        let corners: u64 = self.counts.iter().map(|c| u64::from(*c)).sum();
        up(&self.point_ids)
            && up(&self.face_ids)
            && self.points.len() == self.point_ids.len()
            && self.counts.len() == self.face_ids.len()
            && (self.slots.is_empty() || self.slots.len() == self.face_ids.len())
            && self.slots.iter().all(|s| *s < crate::material::MAX_SLOTS)
            && corners == self.corners.len() as u64
    }

    /// Roughly how many bytes the mesh takes at least while it is made
    /// again: room for every id up to the last. For a reader of files to
    /// check before it is.
    pub fn room(&self) -> usize {
        let up_to = |ids: &[u32]| ids.last().map_or(0, |last| *last as usize + 1);
        up_to(&self.point_ids)
            .saturating_mul(size_of::<Option<Vec3>>())
            .saturating_add(
                up_to(&self.face_ids).saturating_mul(size_of::<Option<Vec<VertexId>>>()),
            )
    }

    fn memory_size(&self) -> usize {
        size_of_val(self.points.as_slice())
            + [
                &self.point_ids,
                &self.face_ids,
                &self.counts,
                &self.corners,
                &self.slots,
            ]
            .iter()
            .map(|l| size_of_val(l.as_slice()))
            .sum::<usize>()
    }
}

/// A shape laid out in lists.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatShape {
    /// Its points and polygons, shared with the versions whose shape was
    /// the same.
    pub form: Arc<Form>,
    /// The UV of each corner, in the form's order.
    pub uvs: Vec<Vec2>,
    /// The edges marked as seams, by their two points.
    pub seams: Vec<[u32; 2]>,
    /// The name of the UV set these are.
    pub set: String,
}

impl FlatShape {
    /// `mesh` laid out; `None` without UVs. Shares its form with one of
    /// `others` that has the same.
    fn of(mesh: &Mesh, others: &[Arc<FlatShape>]) -> Option<Self> {
        let uvs = Uvs::of(mesh)?;
        let form = Form::of(mesh);
        let known = others.iter().find(|o| *o.form == form);
        let form = known.map_or_else(|| Arc::new(form), |o| Arc::clone(&o.form));
        let (starts, _) = mesh.face_layout();
        let uvs = mesh
            .faces()
            .flat_map(|(f, list)| {
                let start = starts[f.get() as usize] as usize;
                (start..start + list.len()).map(|i| uvs.at(i))
            })
            .collect();
        let mut seams: Vec<[u32; 2]> = crate::uvs::seams(mesh)
            .into_iter()
            .map(|e| {
                let (a, b) = e.ends();
                [a.get(), b.get()]
            })
            .collect();
        seams.sort_unstable();
        Some(Self {
            form,
            uvs,
            seams,
            set: uv_sets::active_name(mesh),
        })
    }

    /// Whether its lists fit together and its UVs are real numbers.
    /// (Whether its polygons make a mesh is found out when it is made,
    /// [`Self::mesh`].)
    pub fn is_valid(&self) -> bool {
        self.form.is_sound()
            && self.uvs.len() == self.form.corners.len()
            && self.uvs.iter().all(|uv| uv.is_finite())
            && uv_sets::is_name(&self.set)
    }

    /// The shape as a mesh, its ids as they were; `None` when its polygons
    /// make none.
    pub fn mesh(&self) -> Option<Mesh> {
        let form = &*self.form;
        let slots = |ids: &[u32]| ids.last().map_or(0, |last| *last as usize + 1);
        let mut points = vec![None; slots(&form.point_ids)];
        for (id, p) in form.point_ids.iter().zip(&form.points) {
            *points.get_mut(*id as usize)? = Some(*p);
        }
        let mut faces = vec![None; slots(&form.face_ids)];
        let mut at = 0;
        for (id, count) in form.face_ids.iter().zip(&form.counts) {
            let list = form.corners.get(at..at + *count as usize)?;
            at += list.len();
            let list = list.iter().map(|v| VertexId::from_raw(*v)).collect();
            *faces.get_mut(*id as usize)? = Some(list);
        }
        let mut mesh = Mesh::from_slots(points, faces, []).ok()?;
        let uvs = AttributeValues::Vec2(self.uvs.clone());
        let zero = Value::Vec2(Vec2::ZERO);
        mesh.set_attribute_values(UV, Domain::Corner, zero, uvs)
            .ok()?;
        // (Those that aren't edges mean nothing: left out.)
        let seams = self
            .seams
            .iter()
            .map(|[a, b]| EdgeKey::new(VertexId::from_raw(*a), VertexId::from_raw(*b)))
            .filter(|e| mesh.has_element(crate::AttributeElement::Edge(*e)))
            .map(|e| (e, Value::Bool(true)))
            .collect();
        let no = Value::Bool(false);
        mesh.set_attribute_values(SEAM, Domain::Edge, no, AttributeValues::Edges(seams))
            .ok()?;
        if !form.slots.is_empty() {
            let mut by_id = vec![0; slots(&form.face_ids)];
            for (id, slot) in form.face_ids.iter().zip(&form.slots) {
                by_id[*id as usize] = *slot as i32;
            }
            let slots = AttributeValues::Int(by_id);
            mesh.set_attribute_values(MATERIAL, Domain::Face, Value::Int(0), slots)
                .ok()?;
        }
        uv_sets::name_active(&mut mesh, &self.set);
        Some(mesh)
    }

    /// How many bytes its own part takes, its form left out.
    pub fn own_size(&self) -> usize {
        size_of_val(self.uvs.as_slice()) + size_of_val(self.seams.as_slice())
    }

    /// How many bytes it takes, form and all.
    pub fn memory_size(&self) -> usize {
        self.own_size() + self.form.memory_size()
    }
}

/// A shape put away.
pub struct KeptShape(Mutex<State>);

impl std::fmt::Debug for KeptShape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let polygons = match self.now() {
            State::Whole(mesh) => mesh.face_count(),
            State::Flat(flat) => flat.form.face_ids.len(),
        };
        f.debug_struct("KeptShape")
            .field("polygons", &polygons)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
enum State {
    /// The mesh itself, until it is put away.
    Whole(Arc<Mesh>),
    Flat(Arc<FlatShape>),
}

impl PartialEq for KeptShape {
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        if let (State::Whole(a), State::Whole(b)) = (self.now(), other.now())
            && Arc::ptr_eq(&a, &b)
        {
            return true;
        }
        let flat = |s: &Self| match s.now() {
            State::Whole(mesh) => FlatShape::of(&mesh, &[]).map(Arc::new),
            State::Flat(flat) => Some(flat),
        };
        flat(self) == flat(other)
    }
}

impl KeptShape {
    /// `mesh` kept as it is, nothing copied; `None` without UVs.
    pub fn of(mesh: Arc<Mesh>) -> Option<Self> {
        crate::uvs::has_uvs(&mesh).then(|| Self(Mutex::new(State::Whole(mesh))))
    }

    /// One read from a file; `None` when it isn't sound
    /// ([`FlatShape::is_valid`]).
    pub fn from_flat(flat: FlatShape) -> Option<Self> {
        flat.is_valid()
            .then(|| Self(Mutex::new(State::Flat(Arc::new(flat)))))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> State {
        self.state().clone()
    }

    /// It laid out, if it has been put away.
    pub fn if_flat(&self) -> Option<Arc<FlatShape>> {
        match self.now() {
            State::Flat(flat) => Some(flat),
            State::Whole(_) => None,
        }
    }

    /// Puts it away, if it hasn't been, and lets the mesh go. It shares
    /// its form with one of `others` that has the same. `None` never
    /// happens for one made with [`Self::of`].
    pub fn put_away(&self, others: &[Arc<FlatShape>]) -> Option<Arc<FlatShape>> {
        // (Not while holding on to it: the window may ask meanwhile.)
        let mesh = match self.now() {
            State::Flat(flat) => return Some(flat),
            State::Whole(mesh) => mesh,
        };
        let flat = Arc::new(FlatShape::of(&mesh, others)?);
        *self.state() = State::Flat(Arc::clone(&flat));
        Some(flat)
    }

    /// The shape as a mesh; `None` when a damaged file's polygons make
    /// none.
    pub fn mesh(&self) -> Option<Arc<Mesh>> {
        match self.now() {
            State::Whole(mesh) => Some(mesh),
            State::Flat(flat) => flat.mesh().map(Arc::new),
        }
    }

    /// Roughly how many bytes it holds that nothing else does: its UVs and
    /// seams (its points and polygons are shared with the shape, or with
    /// the version before).
    pub fn memory_size(&self) -> usize {
        match self.now() {
            State::Whole(mesh) => mesh.face_layout().1.len() * size_of::<Vec2>(),
            State::Flat(flat) => flat.own_size(),
        }
    }
}

/// The polygons of `now` that are still those of `then`: the same id and
/// the same points in the same order. What `then` knows of the others (a
/// UV, paint) belongs somewhere else.
pub fn same_faces<'a>(then: &'a Mesh, now: &'a Mesh) -> impl Iterator<Item = FaceId> + 'a {
    then.faces()
        .filter(|(f, list)| now.face(*f).is_some_and(|l| l == *list))
        .map(|(f, _)| f)
}

#[cfg(test)]
mod tests;
