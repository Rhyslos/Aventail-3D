//! Unwrap History ([decision 0346](../../../docs/decisions/0346-unwrap-history.md)):
//! versions of the unwrap and of the painting on it, kept in the project,
//! to look at beside the unwrap now or go back to.
//!
//! A version holds, for each object it is of, the shape as its UVs and its
//! paint lay on it ([`KeptObject`]), and the painting of each painted
//! material as it looked then ([`KeptPainting`]). It is **kept by hand**, or
//! made **by itself** when the unwrap changes in a big way: those make room
//! for newer ones ([`make_room`]), the others never go by themselves.
//!
//! Keeping, naming and deleting versions are steps to undo
//! ([`crate::Command::SetVersions`]). Going back to one is recorded edits on
//! the objects ([`crate::Operation::RestoreUvs`]), so it is undone like any
//! UV edit and never loses what the shape went through.
//!
//! Versions share what they hold with the scene until it is put away on
//! another thread ([`UvVersion::put_away`]), so keeping one takes no time.

use crate::{ObjectId, ObjectKind, Operation, Scene};
use mesh::Mesh;
use mesh::kept::{FlatShape, KeptShape, same_faces};
use mesh::uv_sets::{SetChange, active_name};
use mesh::uvs::UvLayout;
use paint::TextureSet;
use paint::kept::{KeptPaint, Packed};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use words::tr;

/// The most versions a project keeps by hand.
pub const MAX_KEPT_BY_HAND: usize = 32;

/// The most versions made by themselves a project keeps.
pub const MAX_AUTOMATIC: usize = 10;

/// How many bytes the versions made by themselves may take together, as
/// saved; the newest stays whatever it takes.
pub const AUTOMATIC_ROOM: usize = 100 << 20;

/// The longest name a version keeps, in bytes.
pub const MAX_VERSION_NAME: usize = 64;

/// What a version knows of an object's unwrap.
#[derive(Debug, Clone)]
pub enum KeptUnwrap {
    /// The object's shape with its UVs.
    Shape(Arc<KeptShape>),
    /// Its UVs alone, by polygon: versions from projects saved before
    /// Unwrap History (decision 0114).
    Layout(Arc<UvLayout>),
}

impl PartialEq for KeptUnwrap {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Shape(a), Self::Shape(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Layout(a), Self::Layout(b)) => Arc::ptr_eq(a, b) || a == b,
            _ => false,
        }
    }
}

/// One object in a version.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptObject {
    /// The object.
    pub id: ObjectId,
    /// What it was called.
    pub name: String,
    /// Its unwrap.
    pub unwrap: KeptUnwrap,
    /// The shape its paint lay on, where that is another than the one its
    /// UVs are recorded on (after its modifiers).
    pub painted: Option<Arc<KeptShape>>,
    /// The names of its materials, by slot.
    pub materials: Vec<String>,
}

/// One material's painting in a version.
#[derive(Debug, Clone)]
pub struct KeptPainting {
    /// The material's name.
    pub material: String,
    /// Its texture set.
    pub paint: Arc<KeptPaint>,
}

impl PartialEq for KeptPainting {
    fn eq(&self, other: &Self) -> bool {
        self.material == other.material
            && (Arc::ptr_eq(&self.paint, &other.paint) || self.paint == other.paint)
    }
}

/// One version of the unwrap.
#[derive(Debug, Clone, PartialEq)]
pub struct UvVersion {
    /// Its number, its own in the project.
    pub id: u64,
    /// Its name ("Before Pack").
    pub name: String,
    /// When it was kept, in seconds since 1970; none for one from a project
    /// saved before versions knew.
    pub when: Option<u64>,
    /// Whether it was kept by hand, rather than made by itself.
    pub by_hand: bool,
    /// The objects it is of.
    pub objects: Vec<KeptObject>,
    /// The painting on them.
    pub paint: Vec<KeptPainting>,
}

/// How a version fits the model as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fit {
    /// Polygons it knows that are still there: these can go back.
    pub known: usize,
    /// Polygons it knows that are gone, or have other points now.
    pub gone: usize,
    /// Polygons of its objects it doesn't know: made since.
    pub new: usize,
    /// Objects it is of that are gone.
    pub objects_gone: usize,
}

impl KeptObject {
    /// Object `id` of `scene` as it is, its UVs on `mesh`; `None` when that
    /// has none. `painted`: the shape its paint lies on, if another.
    pub fn of(
        scene: &Scene,
        id: ObjectId,
        mesh: &Arc<Mesh>,
        painted: Option<&Arc<Mesh>>,
    ) -> Option<Self> {
        let painted = painted.filter(|p| !Arc::ptr_eq(p, mesh));
        Some(Self {
            id,
            name: scene.object(id)?.name.clone(),
            unwrap: KeptUnwrap::Shape(Arc::new(KeptShape::of(Arc::clone(mesh))?)),
            painted: painted.and_then(|p| KeptShape::of(Arc::clone(p)).map(Arc::new)),
            materials: scene
                .material_list(id)
                .into_iter()
                .map(|m| m.name)
                .collect(),
        })
    }

    /// The slots whose material is called `material`.
    pub fn slots(&self, material: &str) -> Vec<u32> {
        let slots = self.materials.iter().enumerate();
        slots
            .filter(|(_, name)| *name == material)
            .map(|(slot, _)| slot as u32)
            .collect()
    }

    /// Its shape with the UVs it had; `None` when that isn't known any more
    /// (the object is gone, for one that only has its UVs, or the file was
    /// damaged).
    pub fn mesh(&self, scene: &Scene) -> Option<Arc<Mesh>> {
        match &self.unwrap {
            KeptUnwrap::Shape(shape) => shape.mesh(),
            KeptUnwrap::Layout(_) => self.mesh_beside(Some(&scene.evaluated(self.id)?.mesh)),
        }
    }

    /// [`Self::mesh`], for work away from the scene: `now` is the object's
    /// shape as it is.
    pub fn mesh_beside(&self, now: Option<&Mesh>) -> Option<Arc<Mesh>> {
        match &self.unwrap {
            KeptUnwrap::Shape(shape) => shape.mesh(),
            KeptUnwrap::Layout(layout) => {
                let mut mesh = now?.clone();
                let put_back = mesh::uvs::restore_layout(&mut mesh, layout);
                (put_back.matched > 0).then(|| Arc::new(mesh))
            }
        }
    }

    /// The shape its paint lay on.
    pub fn painted_mesh(&self, scene: &Scene) -> Option<Arc<Mesh>> {
        match &self.painted {
            Some(shape) => shape.mesh(),
            None => self.mesh(scene),
        }
    }

    /// Its layout as far as the object's shape is still the same: each
    /// polygon with the points it had then; and what is gone and new.
    pub fn fitting(&self, now: &Mesh) -> Option<(UvLayout, Fit)> {
        let (layout, total) = match &self.unwrap {
            KeptUnwrap::Shape(shape) => {
                let then = shape.mesh()?;
                let same: BTreeSet<_> = same_faces(&then, now).collect();
                let mut layout = UvLayout::of(&then)?;
                let total = layout.faces.len();
                layout.faces.retain(|(f, _)| same.contains(f));
                (layout, total)
            }
            // Only how many corners a polygon had is known.
            KeptUnwrap::Layout(layout) => {
                let mut fits = (**layout).clone();
                let total = fits.faces.len();
                fits.faces
                    .retain(|(f, uvs)| now.face(*f).is_some_and(|l| l.len() == uvs.len()));
                (fits, total)
            }
        };
        let known = layout.faces.len();
        let fit = Fit {
            known,
            gone: total - known,
            new: now.face_count() - known,
            objects_gone: 0,
        };
        Some((layout, fit))
    }

    /// The name of the UV set it had, if known.
    fn set(&self) -> Option<String> {
        match &self.unwrap {
            KeptUnwrap::Shape(shape) => Some(match shape.if_flat() {
                Some(flat) => flat.set.clone(),
                None => active_name(&*shape.mesh()?),
            }),
            KeptUnwrap::Layout(_) => None,
        }
    }

    /// The shapes it holds.
    pub fn shapes(&self) -> impl Iterator<Item = &Arc<KeptShape>> {
        let own = match &self.unwrap {
            KeptUnwrap::Shape(shape) => Some(shape),
            KeptUnwrap::Layout(_) => None,
        };
        own.into_iter().chain(&self.painted)
    }
}

/// Whether `id` can have a UV layout put back on it: it has a shape of its
/// own.
fn takes_layout(scene: &Scene, id: ObjectId) -> bool {
    scene
        .object(id)
        .is_some_and(|o| matches!(o.kind, ObjectKind::Primitive(_) | ObjectKind::Mesh(_)))
}

impl UvVersion {
    /// The unwraps of `ids` in `scene` as they are, without any painting,
    /// called `name` (its number still to be given, [`next_id`]); `None`
    /// when none has UVs of its own.
    pub fn of(scene: &Scene, ids: &[ObjectId], name: &str) -> Option<Self> {
        let objects: Vec<KeptObject> = ids
            .iter()
            .filter(|id| takes_layout(scene, **id))
            .filter_map(|id| KeptObject::of(scene, *id, &scene.evaluated(*id)?.mesh, None))
            .collect();
        (!objects.is_empty()).then(|| Self {
            id: 0,
            name: name.to_string(),
            when: None,
            by_hand: true,
            objects,
            paint: Vec::new(),
        })
    }

    /// Object `id` in it.
    pub fn object(&self, id: ObjectId) -> Option<&KeptObject> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// The edits that put its unwrap back on object `id` as it is in
    /// `scene`, and how it fits: every polygon still as it was then gets
    /// its UVs, and the edges between those their seams. No edits when it
    /// lies so already, or nothing of it is left.
    pub fn restore(&self, scene: &Scene, id: ObjectId) -> (Vec<Operation>, Fit) {
        let Some(kept) = self.object(id) else {
            return Default::default();
        };
        let gone = Fit {
            objects_gone: 1,
            ..Fit::default()
        };
        if !takes_layout(scene, id) {
            return (Vec::new(), gone);
        }
        let Some(now) = scene.evaluated(id).map(|e| e.mesh) else {
            return (Vec::new(), gone);
        };
        let Some((layout, fit)) = kept.fitting(&now) else {
            return (Vec::new(), gone);
        };
        let mut operations = Vec::new();
        // The set it was, if the shape still has it.
        if let Some(set) = kept.set()
            && set != active_name(&now)
            && mesh::uv_sets::names(&now).contains(&set)
        {
            operations.push(Operation::UvSet {
                change: SetChange::MakeActive(set),
            });
        }
        let lies_so = operations.is_empty() && lies_as(&now, &layout);
        if fit.known > 0 && !lies_so {
            operations.push(Operation::RestoreUvs {
                layout: Arc::new(layout),
            });
        }
        (operations, fit)
    }

    /// How it fits the model in `scene`, all its objects together.
    pub fn fit(&self, scene: &Scene) -> Fit {
        let mut out = Fit::default();
        for kept in &self.objects {
            let now = scene.evaluated(kept.id).map(|e| e.mesh);
            let fit = now
                .filter(|_| scene.contains(kept.id))
                .and_then(|now| Some(kept.fitting(&now)?.1));
            let Some(fit) = fit else {
                out.objects_gone += 1;
                continue;
            };
            out.known += fit.known;
            out.gone += fit.gone;
            out.new += fit.new;
        }
        out
    }

    /// The painting of `material` in it.
    pub fn painting(&self, material: &str) -> Option<&Arc<KeptPaint>> {
        let found = self.paint.iter().find(|p| p.material == material);
        found.map(|p| &p.paint)
    }

    /// Puts away what it holds, on this thread, sharing what is the same in
    /// `others`: its shapes laid out flat, its paintings packed. It is the
    /// same version before and after.
    pub fn put_away(&self, others: &[UvVersion]) {
        let shapes = others.iter().flat_map(|v| &v.objects);
        let mut flat: Vec<Arc<FlatShape>> = shapes
            .flat_map(KeptObject::shapes)
            .filter_map(|s| s.if_flat())
            .collect();
        for shape in self.objects.iter().flat_map(KeptObject::shapes) {
            flat.extend(shape.put_away(&flat));
        }
        let packed: Vec<Arc<Packed>> = others
            .iter()
            .flat_map(|v| &v.paint)
            .filter_map(|p| p.paint.if_packed())
            .collect();
        for painting in &self.paint {
            painting.paint.pack(&packed);
        }
    }

    /// Whether everything in it is put away.
    pub fn is_put_away(&self) -> bool {
        self.paint.iter().all(|p| p.paint.if_packed().is_some())
            && self
                .objects
                .iter()
                .flat_map(KeptObject::shapes)
                .all(|s| s.if_flat().is_some())
    }

    /// Roughly how many bytes it holds that nothing else does.
    pub fn memory_size(&self) -> usize {
        let layouts = self.objects.iter().map(|o| match &o.unwrap {
            KeptUnwrap::Shape(_) => 0,
            KeptUnwrap::Layout(layout) => layout.memory_size(),
        });
        let shapes = self.objects.iter().flat_map(KeptObject::shapes);
        size_of::<Self>()
            + self.name.len()
            + layouts.sum::<usize>()
            + shapes.map(|s| s.memory_size()).sum::<usize>()
            + self
                .paint
                .iter()
                .map(|p| p.material.len() + p.paint.memory_size())
                .sum::<usize>()
    }

    /// The same version with its material `from` called `to`.
    #[must_use]
    pub(crate) fn with_material_renamed(&self, from: &str, to: &str) -> Self {
        let mut out = self.clone();
        // One that has a painting of that name keeps both as they are.
        if self.painting(to).is_some() {
            return out;
        }
        let names = out.objects.iter_mut().flat_map(|o| &mut o.materials);
        for name in names.chain(out.paint.iter_mut().map(|p| &mut p.material)) {
            if name == from {
                *name = to.to_string();
            }
        }
        out
    }
}

/// Whether `mesh`'s UVs and seams are `layout`'s already, for the polygons
/// it holds.
fn lies_as(mesh: &Mesh, layout: &UvLayout) -> bool {
    let Some(now) = UvLayout::of(mesh) else {
        return false;
    };
    // Both go by polygon.
    let mut all = now.faces.iter();
    let same = layout
        .faces
        .iter()
        .all(|(f, uvs)| all.find(|(g, _)| g == f).is_some_and(|(_, now)| now == uvs));
    same && (now.seams == layout.seams || {
        let mut put_back = mesh.clone();
        mesh::uvs::restore_layout(&mut put_back, layout);
        UvLayout::of(&put_back).is_some_and(|l| l.seams == now.seams)
    })
}

/// Whether `name` is one a version can have: not blank, on one line, at
/// most [`MAX_VERSION_NAME`] bytes.
pub fn name_is_valid(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= MAX_VERSION_NAME && !name.chars().any(char::is_control)
}

/// Whether a project can keep `list`: each version with a number of its
/// own and a name, holding real UVs; no more by hand and by themselves than
/// [`MAX_KEPT_BY_HAND`] and [`MAX_AUTOMATIC`].
pub fn versions_are_valid(list: &[UvVersion]) -> bool {
    let by_hand = list.iter().filter(|v| v.by_hand).count();
    let mut ids = HashSet::new();
    by_hand <= MAX_KEPT_BY_HAND
        && list.len() - by_hand <= MAX_AUTOMATIC
        && list.iter().all(|v| {
            ids.insert(v.id)
                && name_is_valid(&v.name)
                && v.objects.iter().all(|o| match &o.unwrap {
                    KeptUnwrap::Layout(layout) => layout.is_real(),
                    KeptUnwrap::Shape(_) => true,
                })
                && v.paint
                    .iter()
                    .enumerate()
                    .all(|(i, p)| !v.paint[..i].iter().any(|q| q.material == p.material))
        })
}

/// A number for a new version that none in `list` has.
pub fn next_id(list: &[UvVersion]) -> u64 {
    let highest = list.iter().map(|v| v.id).max();
    match highest.unwrap_or(0).checked_add(1) {
        Some(id) => id,
        None => (1..)
            .find(|id| !list.iter().any(|v| v.id == *id))
            .unwrap_or(0),
    }
}

/// `wanted` as a name a version can have: on one line, not too long, and
/// "Version" when nothing is left.
pub fn fit_name(wanted: &str) -> String {
    let mut name: String = wanted
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    while name.len() > MAX_VERSION_NAME {
        name.pop();
    }
    if name.trim().is_empty() {
        tr("Version").into()
    } else {
        name
    }
}

/// Lets go of the oldest versions made by themselves until those left are
/// at most `most` (never more than [`MAX_AUTOMATIC`]) and take at most `room` bytes together, as far
/// as is known (one not packed yet is counted once it is). The newest of
/// them stays whatever it takes, and those kept by hand always. `list` goes
/// from the oldest to the newest.
pub fn make_room(list: &mut Vec<UvVersion>, room: usize, most: usize) {
    let most = most.clamp(1, MAX_AUTOMATIC);
    let mut kept = 0;
    let mut taken = 0;
    let mut full = false;
    let mut seen: HashSet<*const u8> = HashSet::new();
    let mut stays: Vec<bool> = list
        .iter()
        .rev()
        .map(|v| {
            if v.by_hand {
                return true;
            }
            taken += own_bytes(v, &mut seen);
            full |= kept > 0 && (kept == most || taken > room);
            kept += usize::from(!full);
            !full
        })
        .collect();
    stays.reverse();
    let mut stays = stays.into_iter();
    list.retain(|_| stays.next().unwrap_or(true));
}

/// Roughly how many bytes `list` takes in the project file.
pub fn bytes_taken(list: &[UvVersion]) -> usize {
    let mut seen = HashSet::new();
    list.iter().map(|v| own_bytes(v, &mut seen)).sum()
}

/// The bytes of `version` that aren't among those `seen` (by where they
/// are), which are added to them.
fn own_bytes(version: &UvVersion, seen: &mut HashSet<*const u8>) -> usize {
    let mut taken = 0;
    for painting in &version.paint {
        match painting.paint.if_packed() {
            Some(packed) => {
                for tile in packed.tiles() {
                    if seen.insert(Arc::as_ptr(tile).cast()) {
                        taken += tile.len();
                    }
                }
            }
            None => taken += painting.paint.memory_size(),
        }
    }
    for shape in version.objects.iter().flat_map(KeptObject::shapes) {
        match shape.if_flat() {
            Some(flat) => {
                if seen.insert(Arc::as_ptr(&flat).cast()) {
                    taken += flat.own_size();
                }
                if seen.insert(Arc::as_ptr(&flat.form).cast()) {
                    taken += flat.memory_size() - flat.own_size();
                }
            }
            None => taken += shape.memory_size(),
        }
    }
    taken
}

/// What `operation` does to the unwrap, in a word or two ("Pack"), when it
/// changes it in a big way: lays pieces out anew, or puts them elsewhere.
/// `None` for one that doesn't, or only as far as somebody pulls it, and
/// for corners set one by one, which many tools do
/// ([`Operation::SetUvs`]).
pub fn big_change(operation: &Operation) -> Option<&'static str> {
    match operation {
        Operation::Unwrap { .. } => Some(tr("Unwrap")),
        Operation::ProjectUvs { .. } => Some(tr("Project")),
        Operation::StraightenUvs { .. } => Some(tr("Straighten")),
        Operation::RelaxUvs { .. } => Some(tr("Relax")),
        Operation::PackUvs { .. } => Some(tr("Pack")),
        Operation::PlaceOnTrim { .. } => Some(tr("Put on trim row")),
        Operation::SetTexelDensity { .. } => Some(tr("Texel density")),
        Operation::UvSet {
            change: SetChange::MakeActive(_) | SetChange::Delete(_),
        } => Some(tr("another UV set")),
        Operation::RestoreUvs { .. } => Some(tr("going back")),
        Operation::Mirrored { op, .. } => big_change(op),
        _ => None,
    }
}

/// A texture set as a version keeps it.
pub fn painting(material: &str, set: &Arc<TextureSet>) -> KeptPainting {
    KeptPainting {
        material: material.to_string(),
        paint: Arc::new(KeptPaint::of(Arc::clone(set))),
    }
}

#[cfg(test)]
mod tests;
