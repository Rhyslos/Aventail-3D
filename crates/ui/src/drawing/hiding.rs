//! The drawing cache's part in hidden polygons (decision 0055): each
//! object's shape without them, and with its live mirror's copies, is
//! made once and kept until something it is made from changes. Made again
//! each time, it is a new shape: the picker and the graphics card then
//! take it in whole again whatever moved.

use super::{DrawingCache, Hidden};
use mesh::Mesh;
use scene::ObjectId;
use std::collections::HashMap;
use std::sync::Arc;

/// Every object's shape without its hidden polygons, while it has some
/// and is drawn.
#[derive(Debug, Default)]
pub(super) struct HidingCache(HashMap<ObjectId, WithoutHidden>);

/// One object's shape without its hidden polygons, and what it was made
/// from.
#[derive(Debug)]
struct WithoutHidden {
    /// The whole shape, and the hidden polygons' revision.
    from: (Arc<Mesh>, u64),
    shown: Arc<Mesh>,
    mirrored: Option<Mirrored>,
}

/// `shown` with the object's live mirror's copies, and what else that was
/// made from.
#[derive(Debug)]
struct Mirrored {
    mirror: scene::LiveMirror,
    /// The object's shape matrix and world matrix.
    places: (glam::Mat4, glam::Mat4),
    result: Arc<Mesh>,
}

impl HidingCache {
    /// Object `id`'s `mesh` without its `hidden` polygons: the same shape
    /// as last time while neither has changed, and `mesh` itself with
    /// nothing hidden.
    pub(super) fn shown(&mut self, hidden: &Hidden, id: ObjectId, mesh: &Arc<Mesh>) -> Arc<Mesh> {
        if let Some(kept) = self.0.get(&id)
            && Arc::ptr_eq(&kept.from.0, mesh)
            && kept.from.1 == hidden.revision
        {
            return Arc::clone(&kept.shown);
        }
        let shown = hidden.shown(id, mesh);
        if Arc::ptr_eq(&shown, mesh) {
            self.0.remove(&id);
        } else {
            self.0.insert(
                id,
                WithoutHidden {
                    from: (Arc::clone(mesh), hidden.revision),
                    shown: Arc::clone(&shown),
                    mirrored: None,
                },
            );
        }
        shown
    }

    /// `shape`, drawn for object `id`, with its live mirror's copies:
    /// kept by the scene, or here for a shape without its hidden polygons
    /// (the scene keeps the whole one).
    pub(super) fn mirrored(
        &mut self,
        scene: &scene::Scene,
        id: ObjectId,
        shape: Arc<Mesh>,
    ) -> Arc<Mesh> {
        let Some(mirror) = scene.object(id).and_then(|o| o.mirror) else {
            return shape;
        };
        let Some(kept) = self
            .0
            .get_mut(&id)
            .filter(|k| Arc::ptr_eq(&k.shown, &shape))
        else {
            return scene.mirrored_shape(id, shape);
        };
        let places = (scene.shape_matrix(id), scene.world_matrix(id));
        if let Some(m) = &kept.mirrored
            && m.mirror == mirror
            && m.places == places
        {
            return Arc::clone(&m.result);
        }
        let result = scene.with_mirror(id, &shape).map_or(shape, Arc::new);
        kept.mirrored = Some(Mirrored {
            mirror,
            places,
            result: Arc::clone(&result),
        });
        result
    }

    /// Lets go of every object `drawn` doesn't name.
    pub(super) fn keep_only(&mut self, drawn: impl Fn(ObjectId) -> bool) {
        self.0.retain(|id, _| drawn(*id));
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// About how many bytes are held.
    pub(super) fn memory_size(&self) -> u64 {
        self.0
            .values()
            .flat_map(|k| [Some(&k.shown), k.mirrored.as_ref().map(|m| &m.result)])
            .flatten()
            .map(|m| m.memory_size() as u64)
            .sum()
    }
}

impl DrawingCache {
    /// How many shapes without hidden polygons are kept (for tests).
    #[cfg(test)]
    pub(crate) fn without_hidden_kept(&self) -> usize {
        self.without_hidden.0.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene::{Command, Document, LiveMirror, ObjectKind, PrimitiveKind, Transform};

    fn cube(doc: &mut Document, x: f32) -> ObjectId {
        doc.execute(Command::Create(ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let id = doc.selection()[0];
        place(doc, id, x);
        id
    }

    fn place(doc: &mut Document, id: ObjectId, x: f32) {
        let transform = Transform {
            position: glam::Vec3::new(x, 0.0, 0.0),
            ..Transform::default()
        };
        doc.execute(Command::SetTransforms(vec![(id, transform)]))
            .unwrap();
    }

    fn mirror(doc: &mut Document, id: ObjectId, centre: f32) {
        doc.execute(Command::SetMirror {
            ids: vec![id],
            mirror: Some(LiveMirror {
                axes: [true, false, false],
                centre: glam::Vec3::new(centre, 0.0, 0.0),
                weld_distance: 0.1,
                on_object: false,
            }),
        })
        .unwrap();
    }

    fn hide(hidden: &mut Hidden, doc: &Document, id: ObjectId, polygons: usize) {
        let mesh = doc.scene().evaluated(id).unwrap().mesh;
        hidden
            .faces
            .insert(id, mesh.faces().take(polygons).map(|(f, _)| f).collect());
        hidden.revision += 1;
    }

    fn drawn(cache: &mut DrawingCache, doc: &Document, hidden: &Hidden, id: ObjectId) -> Arc<Mesh> {
        let drawing = &cache.update(doc, None, hidden).drawing;
        Arc::clone(&drawing.items.iter().find(|i| i.id == id).unwrap().drawn)
    }

    #[test]
    fn a_mirrored_shape_is_made_once_whatever_else_changes() {
        // Regression (P2 of the December 2026 review): moving or selecting
        // one object made every live mirror in the scene again.
        let mut doc = Document::new();
        let (still, moving) = (cube(&mut doc, 200.0), cube(&mut doc, 600.0));
        mirror(&mut doc, still, 0.0);
        let hidden = Hidden::default();
        let mut cache = DrawingCache::default();
        let first = drawn(&mut cache, &doc, &hidden, still);
        assert_eq!(first.face_count(), 12, "the cube and its copy");
        place(&mut doc, moving, 700.0);
        assert!(Arc::ptr_eq(
            &first,
            &drawn(&mut cache, &doc, &hidden, still)
        ));
        doc.set_selection([still]);
        assert!(Arc::ptr_eq(
            &first,
            &drawn(&mut cache, &doc, &hidden, still)
        ));
        assert!(Arc::ptr_eq(
            &first,
            &doc.scene().unmodified_shape(still).unwrap()
        ));
    }

    #[test]
    fn a_mirrored_shape_follows_what_it_is_made_from() {
        let mut doc = Document::new();
        let id = cube(&mut doc, 200.0);
        mirror(&mut doc, id, 0.0);
        let mut hidden = Hidden::default();
        for hide_some in [false, true] {
            if hide_some {
                hide(&mut hidden, &doc, id, 2);
            }
            let mut cache = DrawingCache::default();
            let mut last = drawn(&mut cache, &doc, &hidden, id);
            let mut check = |doc: &Document, what: &str| {
                let now = drawn(&mut cache, doc, &hidden, id);
                let whole = doc.scene().evaluated(id).unwrap().mesh;
                let fresh = doc
                    .scene()
                    .with_mirror(id, &hidden.shown(id, &whole))
                    .unwrap();
                assert_eq!(*now, fresh, "{what}");
                assert_ne!(*now, *last, "{what} changes it");
                last = now;
            };
            // Its place, its mirror's setting, its own shape.
            place(&mut doc, id, 300.0);
            check(&doc, "a move");
            mirror(&mut doc, id, 50.0);
            check(&doc, "the mirror's middle");
            let points = doc.scene().evaluated(id).unwrap().mesh;
            let points = points.vertices().take(4).map(|(v, _)| v).collect();
            doc.execute(Command::Record {
                id,
                operation: scene::Operation::MovePoints {
                    points,
                    offset: glam::Vec3::Z * 7.0,
                    anchors: None,
                    keep_texture: false,
                },
            })
            .unwrap();
            check(&doc, "an edit");
            doc.undo();
            check(&doc, "undoing it");
            // Back to how it began for the round with hidden polygons.
            mirror(&mut doc, id, 0.0);
            place(&mut doc, id, 200.0);
        }
    }

    #[test]
    fn a_shape_with_hidden_polygons_is_cut_down_once() {
        let mut doc = Document::new();
        let (still, moving) = (cube(&mut doc, 200.0), cube(&mut doc, 600.0));
        let mut hidden = Hidden::default();
        hide(&mut hidden, &doc, still, 2);
        for mirrored in [false, true] {
            if mirrored {
                mirror(&mut doc, still, 0.0);
            }
            let mut cache = DrawingCache::default();
            let first = drawn(&mut cache, &doc, &hidden, still);
            assert_eq!(first.face_count(), if mirrored { 8 } else { 4 });
            place(&mut doc, moving, 700.0 + f32::from(u8::from(mirrored)));
            assert!(Arc::ptr_eq(
                &first,
                &drawn(&mut cache, &doc, &hidden, still)
            ));
            // The whole shape, which paint goes by, is kept as well.
            let whole = Arc::clone(cache.whole(still).unwrap());
            doc.set_selection([still]);
            assert!(Arc::ptr_eq(
                &first,
                &drawn(&mut cache, &doc, &hidden, still)
            ));
            assert!(Arc::ptr_eq(&whole, cache.whole(still).unwrap()));
            doc.set_selection([moving]);
        }
    }

    #[test]
    fn hiding_more_showing_again_and_deleting_let_go_of_it() {
        let mut doc = Document::new();
        let id = cube(&mut doc, 200.0);
        let mut hidden = Hidden::default();
        let mut cache = DrawingCache::default();
        hide(&mut hidden, &doc, id, 2);
        assert_eq!(drawn(&mut cache, &doc, &hidden, id).face_count(), 4);
        hide(&mut hidden, &doc, id, 3);
        assert_eq!(drawn(&mut cache, &doc, &hidden, id).face_count(), 3);
        assert_eq!(cache.without_hidden_kept(), 1);
        hidden.faces.clear();
        hidden.revision += 1;
        assert_eq!(drawn(&mut cache, &doc, &hidden, id).face_count(), 6);
        assert_eq!(cache.without_hidden_kept(), 0, "nothing hidden");
        hide(&mut hidden, &doc, id, 2);
        cache.update(&doc, None, &hidden);
        assert_eq!(cache.without_hidden_kept(), 1);
        doc.execute(Command::Delete(vec![id])).unwrap();
        cache.update(&doc, None, &hidden);
        assert_eq!(cache.without_hidden_kept(), 0, "the object is gone");
    }

    #[test]
    fn another_document_never_gets_the_last_ones_shapes() {
        let mut doc = Document::new();
        let id = cube(&mut doc, 200.0);
        let mut hidden = Hidden::default();
        hide(&mut hidden, &doc, id, 2);
        let mut cache = DrawingCache::default();
        cache.update(&doc, None, &hidden);
        cache.forget();
        assert_eq!(cache.without_hidden_kept(), 0);
        cache.update(&doc, None, &hidden);
        assert!(cache.sleep() > 0);
        assert_eq!(cache.without_hidden_kept(), 0);
    }
}
