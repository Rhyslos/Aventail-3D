//! What the editor drew last time, kept to draw again as it is: a shape's
//! lines and the tint of its warnings, which on a dense shape are most of
//! a frame's work. A stroke changes the painting, not the UVs, so in Paint
//! mode they rarely change.

use super::shape::UvShape;
use egui::{Mesh, Pos2, Rect, pos2};
use glam::Vec2;
use scene::ObjectId;
use std::collections::HashMap;
use std::sync::Arc;

/// The view the editor's drawing depends on: where the panel is, and
/// which part of the texture it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct View {
    pub(super) rect: Rect,
    pub(super) centre: Vec2,
    pub(super) zoom: f32,
    /// Whether it is drawn for painting (its seams are calm grey).
    pub(super) painting: bool,
    /// Whether a painted texture lies behind it, of any colour: its lines
    /// get a dark rim, so they show on light paint too.
    pub(super) on_paint: bool,
}

impl View {
    /// Where `uv` is on screen.
    pub(super) fn to_screen(self, uv: Vec2) -> Pos2 {
        let c = self.rect.center();
        pos2(
            c.x + (uv.x - self.centre.x) * self.zoom,
            c.y - (uv.y - self.centre.y) * self.zoom,
        )
    }
}

/// Each shown object's drawing, for the shape and view it was made for.
/// What else it was made from is `F` (its warnings, for their tint).
#[derive(Debug, Clone)]
pub(super) struct Kept<F>(HashMap<ObjectId, KeptDrawing<F>>);

impl<F> Default for Kept<F> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

#[derive(Debug, Clone)]
struct KeptDrawing<F> {
    shape: Arc<UvShape>,
    view: View,
    from: F,
    meshes: Vec<Arc<Mesh>>,
}

impl<F: PartialEq> Kept<F> {
    /// Object `id`'s drawing, made with `make` unless the last one was of
    /// the same shape in the same view and from the same.
    pub(super) fn get(
        &mut self,
        id: ObjectId,
        shape: &Arc<UvShape>,
        view: View,
        from: F,
        make: impl FnOnce() -> Vec<Mesh>,
    ) -> &[Arc<Mesh>] {
        if self
            .0
            .get(&id)
            .is_some_and(|k| !Arc::ptr_eq(&k.shape, shape) || k.view != view || k.from != from)
        {
            self.0.remove(&id);
        }
        &self
            .0
            .entry(id)
            .or_insert_with(|| KeptDrawing {
                shape: Arc::clone(shape),
                view,
                from,
                meshes: make().into_iter().map(Arc::new).collect(),
            })
            .meshes
    }

    /// Lets go of every object `shown` doesn't name.
    pub(super) fn keep_only(&mut self, shown: impl Fn(ObjectId) -> bool) {
        self.0.retain(|id, _| shown(*id));
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Object `id`'s drawing as last made (for tests).
    #[cfg(test)]
    pub(super) fn last(&self, id: ObjectId) -> Option<&[Arc<Mesh>]> {
        self.0.get(&id).map(|k| k.meshes.as_slice())
    }
}
