//! Live booleans ([decision 0135](../../../docs/decisions/0135-live-booleans.md)):
//! an object can be cut by other objects, its *cutters*, which stay
//! objects of their own. The kept object lists its booleans (each a
//! kind and the cutters that do it, in order); the cut is worked out when
//! its shape is shown, from the cutters' shapes and places at that
//! moment, so moving or editing a cutter moves the cut.
//!
//! The kept object's own edits still work on its uncut shape
//! ([`Scene::evaluated`]); [`Scene::shown_shape`] is the cut one, with
//! its live mirror after the cut.

use crate::object::{ObjectId, ObjectKind};
use crate::tree::Scene;
use glam::Mat4;
use mesh::Mesh;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use words::{text, tr, trf};

pub use booleans::Kind as BooleanKind;

/// The most cutters one object can have, across its booleans.
pub const MAX_CUTTERS: usize = 64;

/// One boolean on an object: what it does, and the objects that do it
/// (each in turn, in order).
#[derive(Debug, Clone, PartialEq)]
pub struct Boolean {
    /// Union, Subtract or Intersect.
    pub kind: BooleanKind,
    /// The cutters. Never empty in a scene.
    pub cutters: Vec<ObjectId>,
}

/// Why an object's booleans can't be set up, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanRefusal {
    /// No cutter was given.
    NoCutter,
    /// An object can't cut itself.
    CutsItself,
    /// The cutter's shape already depends on the kept object (it is cut
    /// by it, or shows it): the two would wait on each other forever.
    Loop,
    /// A group has no shape to cut with or be cut.
    NotAShape,
    /// An instance shows its original's shape and has no booleans of its
    /// own.
    Instance,
    /// More than [`MAX_CUTTERS`] cutters.
    TooMany,
}

impl std::fmt::Display for BooleanRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let why = match self {
            Self::NoCutter => text!("select the shape to keep, then Ctrl + click the cutters"),
            Self::CutsItself => text!("a shape can't cut itself"),
            Self::Loop => text!(
                "the cutter is already cut by this shape (or shows it), so each would wait for \
                 the other"
            ),
            Self::NotAShape => text!("a group has no shape: pick shapes"),
            Self::Instance => text!(
                "it's an instance: give its original the boolean, or bake it into a shape first"
            ),
            Self::TooMany => text!("a shape can have at most 64 cutters"),
        };
        f.write_str(tr(why))
    }
}

/// Why a boolean couldn't be worked out: the kept object then shows its
/// shape uncut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BooleanProblem {
    /// The kept shape isn't a closed solid (or another problem with it).
    Kept(booleans::Problem),
    /// A cutter isn't a closed solid, or is squashed flat.
    Cutter(ObjectId, booleans::Problem),
    /// The objects cut each other in a loop (only in a damaged file).
    Loop,
}

/// A result worked out before, with what it was worked out from.
#[derive(Clone)]
struct Cut {
    kept: Arc<Mesh>,
    cutters: Vec<(BooleanKind, Arc<Mesh>, Mat4)>,
    seam_angle: f32,
    result: Result<Arc<Mesh>, booleans::Problem>,
}

/// The booleans' results, by kept object (not part of what the scene is:
/// copies start empty, and it never affects equality).
#[derive(Default)]
pub(crate) struct CutCache(Mutex<HashMap<ObjectId, Cut>>);

impl CutCache {
    /// Forgets the result for `id` (deleted).
    pub(crate) fn forget(&mut self, id: ObjectId) {
        self.0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id);
    }
}

impl CutCache {
    /// A copy holding the same results, for
    /// [`crate::Scene::copy_with_results`].
    pub(crate) fn copied(&self) -> Self {
        Self(Mutex::new(
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        ))
    }
}

impl Clone for CutCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for CutCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for CutCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CutCache").finish_non_exhaustive()
    }
}

/// From this much work ([`CutJob::work`]), the interface works a cut out on
/// another thread, showing the last result meanwhile (decision 0135, as
/// decision 0035 for heavy shapes): about 20 ms on the machine it was
/// measured on.
pub const CUT_IN_BACKGROUND_FROM: usize = 5_000;

/// Whether an object's cut is ready.
#[derive(Debug, Clone)]
pub enum CutState {
    /// Worked out for its shapes and places as they are now.
    Ready(Result<Arc<Mesh>, BooleanProblem>),
    /// Still to be worked out: [`CutJob::run`] does it, on any thread.
    Needed(CutJob),
}

/// Everything a cut is worked out from, gathered from the scene so it can
/// be worked out on another thread (it holds only shared shapes).
#[derive(Debug, Clone)]
pub struct CutJob {
    id: ObjectId,
    kept: Arc<Mesh>,
    cutters: Vec<(BooleanKind, Arc<Mesh>, Mat4)>,
    /// The object each cutter belongs to, to name it in a problem.
    owners: Vec<ObjectId>,
    seam_angle: f32,
}

/// A cut worked out: hand it back with [`Scene::store_cut`].
#[derive(Debug, Clone)]
pub struct CutDone {
    job: CutJob,
    result: Result<Arc<Mesh>, booleans::Problem>,
}

impl CutJob {
    /// The object cut.
    pub fn object(&self) -> ObjectId {
        self.id
    }

    /// How many polygons go into it: the kept shape's and its cutters'.
    pub fn polygons(&self) -> usize {
        self.kept.face_count() + self.cutters.iter().map(|c| c.1.face_count()).sum::<usize>()
    }

    /// How much work it is, in polygons gone through: every cutter goes
    /// through the whole kept shape and itself, so a light shape with many
    /// cutters is as slow as a heavy one with a single cutter.
    pub fn work(&self) -> usize {
        let kept = self.kept.face_count();
        self.cutters.iter().map(|c| kept + c.1.face_count()).sum()
    }

    /// Works the cut out. Slow for heavy shapes: run it away from the
    /// interface thread.
    pub fn run(self) -> CutDone {
        let list: Vec<booleans::Cutter> = self
            .cutters
            .iter()
            .map(|(kind, mesh, matrix)| booleans::Cutter {
                kind: *kind,
                mesh,
                matrix: *matrix,
            })
            .collect();
        let options = booleans::Options {
            seam_angle: self.seam_angle,
            max_polygons: crate::MAX_SHAPE_POLYGONS,
        };
        let result = crate::caught(|| booleans::apply(&self.kept, &list, &options))
            .unwrap_or_else(|why| Err(booleans::Problem::Failed(why)))
            .map(Arc::new);
        CutDone { job: self, result }
    }

    /// The problem as the scene names it: a cutter by its object.
    fn problem_of(
        &self,
        result: Result<Arc<Mesh>, booleans::Problem>,
    ) -> Result<Arc<Mesh>, BooleanProblem> {
        result.map_err(|problem| match problem {
            booleans::Problem::CutterNotClosed(i) | booleans::Problem::CutterFlat(i) => {
                let cutter = self.owners.get(i).copied().unwrap_or(self.id);
                BooleanProblem::Cutter(cutter, problem)
            }
            other => BooleanProblem::Kept(other),
        })
    }
}

impl CutDone {
    /// The object cut.
    pub fn object(&self) -> ObjectId {
        self.job.id
    }

    /// The cut, or why it couldn't be made.
    pub fn result(&self) -> Result<Arc<Mesh>, BooleanProblem> {
        self.job.problem_of(self.result.clone())
    }

    fn into_cut(self) -> Cut {
        Cut {
            kept: self.job.kept,
            cutters: self.job.cutters,
            seam_angle: self.job.seam_angle,
            result: self.result,
        }
    }
}

/// Whether two shapes are the same: the same one, or equal.
fn same(a: &Arc<Mesh>, b: &Arc<Mesh>) -> bool {
    Arc::ptr_eq(a, b) || **a == **b
}

impl Cut {
    fn made_from(
        &self,
        kept: &Arc<Mesh>,
        cutters: &[(BooleanKind, Arc<Mesh>, Mat4)],
        seam_angle: f32,
    ) -> bool {
        self.seam_angle == seam_angle
            && same(&self.kept, kept)
            && self.cutters.len() == cutters.len()
            && self
                .cutters
                .iter()
                .zip(cutters)
                .all(|(a, b)| a.0 == b.0 && a.2 == b.2 && same(&a.1, &b.1))
    }
}

impl Scene {
    /// The object's booleans (empty for none, or an unknown id).
    pub fn booleans(&self, id: ObjectId) -> &[Boolean] {
        self.object(id).map_or(&[], |o| o.booleans.as_slice())
    }

    /// The objects `cutter` cuts, top to bottom.
    pub fn cut_by(&self, cutter: ObjectId) -> Vec<ObjectId> {
        self.walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| {
                self.booleans(*id)
                    .iter()
                    .any(|b| b.cutters.contains(&cutter))
            })
            .collect()
    }

    /// Every object that cuts another: drawn as outlines and left out of
    /// exports (the shapes they cut carry the result).
    pub fn cutters(&self) -> std::collections::BTreeSet<ObjectId> {
        self.walk()
            .into_iter()
            .flat_map(|(id, _)| self.booleans(id).iter().flat_map(|b| b.cutters.clone()))
            .collect()
    }

    /// Whether `id` cuts any object: it is then drawn as an outline.
    pub fn is_cutter(&self, id: ObjectId) -> bool {
        !self.cut_by(id).is_empty()
    }

    /// The objects whose shapes `id`'s shape is made from: its cutters,
    /// an instance's original, and its modifiers' sources.
    fn shape_sources(&self, id: ObjectId) -> Vec<ObjectId> {
        let Some(object) = self.object(id) else {
            return Vec::new();
        };
        let mut out: Vec<ObjectId> = object
            .booleans
            .iter()
            .flat_map(|b| b.cutters.iter().copied())
            .collect();
        if let ObjectKind::Instance(source) = object.kind {
            out.push(source);
        }
        // Shapes its modifiers read (decision 0142).
        out.extend(object.modifiers.iter().flat_map(|m| m.kind.sources()));
        out
    }

    /// Whether `id`'s shape is made, at any depth, from `other`'s (or is
    /// it).
    pub fn shape_uses(&self, id: ObjectId, other: ObjectId) -> bool {
        let mut seen = Vec::new();
        let mut waiting = vec![id];
        while let Some(at) = waiting.pop() {
            if at == other {
                return true;
            }
            // Bounded: each object is looked at once.
            if seen.contains(&at) {
                continue;
            }
            seen.push(at);
            waiting.extend(self.shape_sources(at));
        }
        false
    }

    /// Every other object `id`'s shape is made from, at any depth: its
    /// cutters, its original, the shapes its modifiers read.
    pub fn shape_made_from(&self, id: ObjectId) -> std::collections::BTreeSet<ObjectId> {
        let mut out = std::collections::BTreeSet::new();
        let mut waiting = vec![id];
        while let Some(at) = waiting.pop() {
            for source in self.shape_sources(at) {
                if source != id && out.insert(source) {
                    waiting.push(source);
                }
            }
        }
        out
    }

    /// Whether `booleans` would make sense on `id`: a shape, not an
    /// instance, its cutters shapes other than itself that don't depend
    /// on it, at most [`MAX_CUTTERS`] of them.
    pub fn check_booleans(&self, id: ObjectId, booleans: &[Boolean]) -> Result<(), BooleanRefusal> {
        self.check_booleans_where(id, booleans, ObjectKind::has_shape)
    }

    /// [`Scene::check_booleans`], with `is_shape` saying which kinds count
    /// as shapes: a project being opened also lets an empty group through,
    /// as the stand-in older parts of the file keep for a curve, and checks
    /// again once every curve is in ([`Scene::check_opened`]).
    pub(crate) fn check_booleans_where(
        &self,
        id: ObjectId,
        booleans: &[Boolean],
        is_shape: impl Fn(&ObjectKind) -> bool,
    ) -> Result<(), BooleanRefusal> {
        if booleans.is_empty() {
            return Ok(());
        }
        let object = self.object(id).ok_or(BooleanRefusal::NotAShape)?;
        match object.kind {
            _ if !is_shape(&object.kind) => return Err(BooleanRefusal::NotAShape),
            ObjectKind::Instance(_) => return Err(BooleanRefusal::Instance),
            _ => {}
        }
        let mut count = 0;
        for boolean in booleans {
            if boolean.cutters.is_empty() {
                return Err(BooleanRefusal::NoCutter);
            }
            for cutter in &boolean.cutters {
                count += 1;
                if *cutter == id {
                    return Err(BooleanRefusal::CutsItself);
                }
                if !self.object(*cutter).is_some_and(|o| is_shape(&o.kind)) {
                    return Err(BooleanRefusal::NotAShape);
                }
                if self.shape_uses(*cutter, id) {
                    return Err(BooleanRefusal::Loop);
                }
            }
        }
        if count > MAX_CUTTERS {
            return Err(BooleanRefusal::TooMany);
        }
        Ok(())
    }

    /// The object's cut shape, in its own space: its final shape
    /// ([`Scene::evaluated`]) with its booleans applied, or why that
    /// couldn't be done. `None` for an object without booleans (an
    /// instance has its original's). Worked out again (here, on this
    /// thread) only when the shapes, places or kinds involved change; the
    /// interface works out heavy ones on another thread instead, with
    /// [`Scene::cut_state`].
    pub fn cut_shape(&self, id: ObjectId) -> Option<Result<Arc<Mesh>, BooleanProblem>> {
        self.cut_shape_from(id, &mut Vec::new())
    }

    /// Whether the object's cut is ready (worked out for its shapes and
    /// places as they are now), or the work still to do. `None` for an
    /// object without booleans.
    pub fn cut_state(&self, id: ObjectId) -> Option<CutState> {
        self.cut_state_from(id, &mut Vec::new())
    }

    /// Keeps a cut worked out elsewhere ([`CutJob::run`]), for
    /// [`Scene::cut_state`] and [`Scene::cut_shape`] to find while its
    /// shapes and places stay as they were.
    pub fn store_cut(&self, done: CutDone) {
        self.cuts
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(done.job.id, done.into_cut());
    }

    /// Why the object's booleans can't be worked out, in plain words,
    /// naming the cutter; `None` when they can (or it has none, or a heavy
    /// cut is still being worked out on another thread).
    pub fn boolean_problem(&self, id: ObjectId) -> Option<String> {
        let name = |id: ObjectId| {
            self.object(id)
                .map_or_else(|| id.to_string(), |o| o.name.clone())
        };
        let result = match self.cut_state(id)? {
            CutState::Ready(result) => result,
            CutState::Needed(job) if job.work() < CUT_IN_BACKGROUND_FROM => self.cut_shape(id)?,
            CutState::Needed(_) => return None,
        };
        match result {
            Ok(_) => None,
            Err(BooleanProblem::Kept(problem)) => Some(capitalised(&problem.to_string())),
            Err(BooleanProblem::Cutter(cutter, problem)) => {
                let cutter = name(cutter);
                Some(match problem {
                    booleans::Problem::CutterNotClosed(_) => trf!(
                        "The cutter {} isn't a closed solid: it has holes in its surface, or \
                         edges shared by more than two polygons",
                        cutter
                    ),
                    booleans::Problem::CutterFlat(_) => {
                        trf!("The cutter {} is squashed flat", cutter)
                    }
                    other => trf!("The cutter {} can't be used: {}", cutter, other),
                })
            }
            Err(BooleanProblem::Loop) => {
                Some(tr("The shapes cut each other in a loop").to_string())
            }
        }
    }

    /// The object's whole shape as other objects see it when it cuts
    /// them: cut by its own booleans (uncut if they fail), with its live
    /// mirror's copies.
    fn cutting_shape(&self, id: ObjectId, visiting: &mut Vec<ObjectId>) -> Option<Arc<Mesh>> {
        let shape = match self.cut_shape_from(id, visiting) {
            Some(Ok(cut)) => cut,
            _ => self.evaluated(id)?.mesh,
        };
        // The kept copy, so an unchanged cutter is the same shape each time
        // and the kept cut knows it at once.
        Some(self.mirrored_shape(id, shape))
    }

    fn cut_shape_from(
        &self,
        id: ObjectId,
        visiting: &mut Vec<ObjectId>,
    ) -> Option<Result<Arc<Mesh>, BooleanProblem>> {
        match self.cut_state_from(id, visiting)? {
            CutState::Ready(result) => Some(result),
            CutState::Needed(job) => {
                let done = job.run();
                let result = done.result();
                self.store_cut(done);
                Some(result)
            }
        }
    }

    fn cut_state_from(&self, id: ObjectId, visiting: &mut Vec<ObjectId>) -> Option<CutState> {
        let object = self.object(id)?;
        if let ObjectKind::Instance(source) = object.kind {
            return self
                .object(source)
                .filter(|o| !matches!(o.kind, ObjectKind::Instance(_)))
                .and_then(|_| self.cut_state_from(source, visiting));
        }
        if object.booleans.is_empty() {
            return None;
        }
        if visiting.contains(&id) {
            return Some(CutState::Ready(Err(BooleanProblem::Loop)));
        }
        let kept = self.evaluated(id)?.mesh;
        visiting.push(id);
        let into = self.shape_matrix(id);
        let back = (into.determinant().abs() >= 1e-12).then(|| into.inverse());
        let names = self.material_list(id);
        let mut cutters = Vec::new();
        let mut owners = Vec::new();
        for boolean in &object.booleans {
            for cutter in &boolean.cutters {
                if visiting.contains(cutter) {
                    visiting.pop();
                    return Some(CutState::Ready(Err(BooleanProblem::Loop)));
                }
                let Some(shape) = self.cutting_shape(*cutter, visiting) else {
                    continue;
                };
                let shape = self.with_materials_of(&names, *cutter, shape);
                let matrix = back.unwrap_or(Mat4::IDENTITY) * self.shape_matrix(*cutter);
                cutters.push((boolean.kind, shape, matrix));
                owners.push(*cutter);
            }
        }
        visiting.pop();
        let seam_angle = match object.hardness {
            mesh::Hardness::ByAngle(angle) => angle,
            mesh::Hardness::Marked => crate::STANDARD_SMOOTHING_ANGLE,
        };
        let job = CutJob {
            id,
            kept,
            cutters,
            owners,
            seam_angle,
        };
        let cache = self
            .cuts
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(
            match cache
                .get(&id)
                .filter(|c| c.made_from(&job.kept, &job.cutters, seam_angle))
            {
                Some(cut) => CutState::Ready(job.problem_of(cut.result.clone())),
                None => CutState::Needed(job),
            },
        )
    }

    /// `shape` (the cutter's) with its material slots renumbered into the
    /// kept object's list `names`: by name, or the first material where
    /// the kept object has no material of that name.
    fn with_materials_of(
        &self,
        names: &[crate::Material],
        cutter: ObjectId,
        shape: Arc<Mesh>,
    ) -> Arc<Mesh> {
        let own = self.material_list(cutter);
        let renumber: Vec<u32> = own
            .iter()
            .map(|m| names.iter().position(|n| n.name == m.name).unwrap_or(0) as u32)
            .collect();
        if renumber.iter().enumerate().all(|(i, n)| i as u32 == *n) {
            return shape;
        }
        let mut changed = (*shape).clone();
        for (old, new) in renumber.iter().enumerate() {
            if old as u32 != *new {
                let faces = mesh::material::faces_with_slot(&shape, old as u32);
                mesh::material::set_material(&mut changed, &faces, *new);
            }
        }
        Arc::new(changed)
    }
}

/// `text` with its first letter a capital.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Document, LiveMirror, PrimitiveKind};

    #[test]
    fn a_mirrored_cutter_is_the_same_shape_each_time() {
        // Regression (P2 of the December 2026 review): its mirrored copy was
        // made again on every look, and compared point by point.
        let mut doc = Document::new();
        for _ in 0..2 {
            doc.execute(Command::Create(ObjectKind::Primitive(
                PrimitiveKind::Cube.standard(),
            )))
            .unwrap();
        }
        let ids: Vec<ObjectId> = doc.scene().walk().iter().map(|w| w.0).collect();
        let (kept, cutter) = (ids[0], ids[1]);
        doc.execute(Command::AddBoolean {
            kept,
            cutters: vec![cutter],
            kind: BooleanKind::Subtract,
        })
        .unwrap();
        doc.execute(Command::SetMirror {
            ids: vec![cutter],
            mirror: Some(LiveMirror {
                axes: [true, false, false],
                centre: glam::Vec3::X * 80.0,
                weld_distance: 0.1,
                on_object: true,
            }),
        })
        .unwrap();
        let shape = |doc: &Document| match doc.scene().cut_state(kept) {
            Some(CutState::Needed(job)) => Arc::clone(&job.cutters[0].1),
            _ => panic!("nothing is worked out yet"),
        };
        let first = shape(&doc);
        assert!(Arc::ptr_eq(&first, &shape(&doc)));
        assert!(Arc::ptr_eq(
            &first,
            &doc.scene().unmodified_shape(cutter).unwrap()
        ));
        // A change to the cutter is another shape.
        doc.execute(Command::SetMirror {
            ids: vec![cutter],
            mirror: None,
        })
        .unwrap();
        assert_ne!(*first, *shape(&doc));
    }
}
