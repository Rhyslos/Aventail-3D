//! Keeping the work estimate of an object's modifiers while nothing
//! changes, so asking for it every frame while heavy work is under way on
//! another thread costs nothing.

use super::{Planned, StackCache, Step, last_shape};
use crate::modifier::{ModifierKind, Purpose, SourceShape};
use crate::object::ObjectId;
use mesh::Mesh;
use std::sync::Arc;

/// What a planned modifier's work estimate depends on.
#[derive(Debug, Clone, PartialEq)]
struct WorkKey {
    kind: ModifierKind,
    sources: Vec<SourceShape>,
    pending: Vec<(usize, ObjectId)>,
    hardness: mesh::Hardness,
    pivot: glam::Vec3,
}

/// The work estimate last made for an object's modifiers, kept so asking
/// again every frame while heavy work is under way elsewhere costs
/// nothing ([`StackJob::work`]).
#[derive(Debug, Clone)]
pub(super) struct Estimate {
    /// The shape they start from (not kept alive by this).
    input: std::sync::Weak<Mesh>,
    /// How many modifiers were kept from before.
    done: usize,
    plan: Vec<WorkKey>,
    /// The work of `plan` itself, without its pending sources' (those
    /// keep their own).
    work: usize,
}

impl Planned {
    /// What its estimate depends on, to keep with it ([`Estimate`]).
    fn work_key(&self) -> WorkKey {
        WorkKey {
            kind: self.kind.clone(),
            sources: self.sources.clone(),
            pending: self.pending.iter().map(|p| (p.at, p.job.id)).collect(),
            hardness: self.hardness,
            pivot: self.pivot,
        }
    }
}

/// The work of the modifiers in `plan`, one after another, the first
/// starting from `start`. Each works on what the one before it makes: its
/// work on `start` is multiplied by how much bigger the shape has grown by
/// then. An array of 300 makes the bevel after it 300 times the work.
fn chained_work(plan: &[Planned], start: &Mesh, purpose: Purpose) -> usize {
    let faces = start.face_count().max(1) as f64;
    let mut grown = 1.0f64;
    let mut work = 0.0f64;
    for (place, planned) in plan.iter().enumerate() {
        let (kind, sources) = (&planned.kind, &planned.sources);
        work += kind.work_with(start, purpose, sources) as f64 * grown;
        // What the last one makes, nothing works on.
        if place + 1 < plan.len() {
            let made = kind.polygons_made(start, purpose, sources, false) as f64 / faces;
            // One that would make too much is refused, and passes on what
            // it got.
            if made * grown * faces <= crate::MAX_SHAPE_POLYGONS as f64 {
                grown *= made;
            }
        }
    }
    // (A number too big for a usize becomes the biggest.)
    work as usize
}

impl StackCache {
    /// The work of `plan` on `input` after `done`, kept from the last time
    /// it was asked for when nothing has changed since, else worked out
    /// and kept.
    pub(super) fn plan_work(
        &self,
        key: (ObjectId, Purpose),
        input: &Arc<Mesh>,
        done: &[Step],
        plan: &[Planned],
    ) -> usize {
        let mut estimates = self
            .estimates
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let keys: Vec<WorkKey> = plan.iter().map(Planned::work_key).collect();
        if let Some(kept) = estimates.get(&key)
            && std::ptr::eq(kept.input.as_ptr(), Arc::as_ptr(input))
            && kept.done == done.len()
            && kept.plan == keys
        {
            return kept.work;
        }
        let start = last_shape(input, done);
        let work = chained_work(plan, &start, key.1);
        estimates.insert(
            key,
            Estimate {
                input: Arc::downgrade(input),
                done: done.len(),
                plan: keys,
                work,
            },
        );
        work
    }
}
