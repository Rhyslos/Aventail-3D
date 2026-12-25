//! The drawing cache's part in modifiers (decision 0142): an object's
//! modifiers are worked out for the viewport from its whole shape before
//! them; light ones at once, heavy ones on another thread while the last
//! result (or the shape without them) is shown, as heavy booleans are.
//! The selected objects' modifiers are also worked out for an export
//! when that differs and is light, only so the Attributes panel can say
//! which can't do their work.

use super::DrawingCache;
use mesh::Mesh;
use scene::{ObjectId, Purpose, StackState};
use std::sync::Arc;

impl DrawingCache {
    /// The object's shape after the modifiers the viewport shows, from
    /// `input` (its whole shape before them: edits, booleans, mirror).
    pub(super) fn modified(
        &mut self,
        scene: &scene::Scene,
        id: ObjectId,
        input: Arc<Mesh>,
    ) -> Arc<Mesh> {
        let mesh = match scene.stack_state(id, Purpose::Viewport, Arc::clone(&input)) {
            None => {
                self.last_stack.remove(&id);
                return input;
            }
            Some(StackState::Ready(result)) => result.mesh,
            Some(StackState::Needed(job)) if job.work() < scene::MODIFIERS_IN_BACKGROUND_FROM => {
                let done = job.run();
                let mesh = done.result().mesh;
                scene.store_stack(done);
                mesh
            }
            Some(StackState::Needed(job)) => {
                // One at a time per object: newer work waits until the
                // work under way is in, so a drag doesn't pile it up.
                self.stacking
                    .entry(id)
                    .or_insert_with(|| std::thread::spawn(move || job.run()));
                return self.last_stack.get(&id).cloned().unwrap_or(input);
            }
        };
        self.last_stack.insert(id, Arc::clone(&mesh));
        mesh
    }

    /// Hands every finished piece of modifier work to the scene; whether
    /// any was.
    pub(super) fn collect_stacks(&mut self, scene: &scene::Scene) -> bool {
        let done: Vec<ObjectId> = self
            .stacking
            .iter()
            .filter(|(_, job)| job.is_finished())
            .map(|(id, _)| *id)
            .collect();
        for id in &done {
            if let Some(job) = self.stacking.remove(id)
                && let Ok(result) = job.join()
            {
                scene.store_stack(result);
            }
        }
        !done.is_empty()
    }

    /// Works out, at once, the selected objects' modifiers for an export
    /// where that is light and still to do, so their problems show. Only
    /// light work is ever handed out here (below the background
    /// threshold, as the viewport's own light work), so doing it on this
    /// thread costs no more than the viewport does, and nothing waits on
    /// another thread. A heavy export stack is worked out by an export.
    pub(super) fn find_export_problems(&mut self, document: &scene::Document) {
        let scene = document.scene();
        for id in document.selection() {
            if let Some(job) = scene.export_problems_job(id) {
                scene.store_stack(job.run());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::drawing::{DrawingCache, Hidden};
    use glam::Vec3;
    use scene::{
        ArrayOptions, ArraySettings, Command, Document, LiveBevelOptions, ModifierKind, ObjectKind,
        PrimitiveKind,
    };

    /// A cylinder, three hundred of it in a row and all of them bevelled.
    fn bevelled_row() -> Document {
        let mut doc = Document::new();
        let cylinder = ObjectKind::Primitive(PrimitiveKind::Cylinder.standard());
        doc.execute(Command::Create(cylinder)).unwrap();
        let row = ModifierKind::Array(ArraySettings {
            options: ArrayOptions {
                count: 300,
                offset: Vec3::X * 120.0,
                relative: false,
                ..ArrayOptions::default()
            },
            centre: None,
        });
        let bevel = ModifierKind::LiveBevel(LiveBevelOptions::default());
        for kind in [row, bevel] {
            let ids = doc.selection();
            doc.execute(Command::AddModifier { ids, kind }).unwrap();
        }
        doc
    }

    #[test]
    fn a_stack_that_grows_heavy_is_worked_out_away_from_the_window() {
        // S10: it counted as light, by the one cylinder it starts from, and
        // froze the window on every frame of a drag.
        let doc = bevelled_row();
        let mut cache = DrawingCache::default();
        let polygons = |cache: &mut DrawingCache| {
            let summary = cache.update(&doc, None, &Hidden::default());
            summary.drawing.items[0].drawn.face_count()
        };
        let first = polygons(&mut cache);
        assert!(cache.busy(), "on another thread");
        assert!(first < 100, "the shape without them meanwhile: {first}");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while cache.busy() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
            polygons(&mut cache);
        }
        assert!(polygons(&mut cache) > 300 * 18, "both of them, once done");
    }
}
