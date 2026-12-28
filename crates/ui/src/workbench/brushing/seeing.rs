//! What a stroke's camera sees ([decision 0336](../../../../../docs/decisions/0336-what-stands-in-front-blocks-the-brush.md)):
//! the shape painted, and the other objects shown, which hide what lies
//! behind them.

use super::super::Workbench;
use super::Hit;
use crate::drawing::{DrawItem, SceneDrawing};
use glam::{Mat4, Vec2};
use mesh::Mesh;
use paint::{DepthMap, View};
use scene::ObjectId;
use std::sync::Arc;

/// Whether `item` is something the brush can't reach through: drawn with
/// its surface, not only as lines (a cutter, a cage, a curve).
pub(in crate::workbench) fn is_solid(item: &DrawItem) -> bool {
    !item.outline && item.cage.is_none() && item.drawn.face_count() > 0
}

/// A shape as it stood: which, and where.
type Stood = (ObjectId, Arc<Mesh>, Mat4);

/// What a camera saw, kept for the next stroke from the same place.
#[derive(Debug)]
pub(super) struct Seen {
    view: View,
    /// How far past the view's edges it was looked at.
    room: Vec2,
    /// The shape painted, then what stands round it.
    shapes: Vec<Stood>,
    depth: Arc<DepthMap>,
}

impl Seen {
    fn is(&self, (view, room): (&View, Vec2), shapes: &[Stood]) -> bool {
        let same = |(a, b): (&Stood, &Stood)| a.0 == b.0 && Arc::ptr_eq(&a.1, &b.1) && a.2 == b.2;
        self.view == *view
            && self.room == room
            && self.shapes.len() == shapes.len()
            && self.shapes.iter().zip(shapes).all(same)
    }
}

impl Workbench {
    /// How deep the shape at `hit` is, seen through `view`, with the other
    /// objects shown round it. Those don't count with Paint through ticked,
    /// which is there to reach what is hidden, nor while the views show
    /// shapes as wires, which hide nothing.
    pub(super) fn depth_seen(
        &mut self,
        drawing: &SceneDrawing,
        hit: &Hit,
        view: &View,
        reach: (Vec2, Vec2),
    ) -> Arc<DepthMap> {
        let room = DepthMap::room_for(view, reach);
        let stood = |item: &DrawItem| (item.id, Arc::clone(&item.drawn), item.transform);
        let blocked =
            !self.attributes.brush.brush.through && self.viewport.options().shading.shows_faces();
        let own = drawing.items.iter().filter(|i| i.id == hit.id);
        let others = drawing
            .items
            .iter()
            .filter(|i| blocked && i.id != hit.id && is_solid(i));
        let shapes: Vec<Stood> = own.chain(others).map(stood).collect();
        if let Some(seen) = &self.brushing.seen
            && seen.is((view, room), &shapes)
        {
            return Arc::clone(&seen.depth);
        }
        let others: Vec<(&Mesh, Mat4)> = shapes
            .iter()
            .filter(|(id, ..)| *id != hit.id)
            .map(|(_, mesh, model)| (&**mesh, *model))
            .collect();
        let depth = Arc::new(DepthMap::reaching(
            &hit.surface,
            hit.model,
            view,
            &others,
            reach,
        ));
        self.brushing.seen = Some(Seen {
            view: *view,
            room,
            shapes,
            depth: Arc::clone(&depth),
        });
        depth
    }
}
