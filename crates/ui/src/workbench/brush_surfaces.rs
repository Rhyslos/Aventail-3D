//! The shapes as the brush sees them (`paint::PaintSurface`): made when
//! first needed, kept while the shape is drawn as it was, and what is
//! under the mouse in them. A dense shape's takes a second to make and
//! hundreds of megabytes, so none is made for a shape the mouse isn't
//! over, and none is kept once its shape is gone.

use super::Workbench;
use super::brushing::Hit;
use crate::drawing::SceneDrawing;
use glam::{Vec2, Vec3};
use mesh::Mesh;
use paint::PaintSurface;
use scene::ObjectId;
use std::collections::HashMap;
use std::sync::Arc;

/// By object: the shape and smoothing it was made from, and the surface.
pub(super) type Surfaces = HashMap<ObjectId, (Arc<Mesh>, mesh::Hardness, Arc<PaintSurface>)>;

impl Workbench {
    /// Object `id`'s shape as the brush sees it, shaded smooth where
    /// `hardness` (the object's smoothing) says, as the viewport shades it.
    pub(super) fn brush_surface(
        &mut self,
        id: ObjectId,
        (mesh, hardness): &(Arc<Mesh>, mesh::Hardness),
    ) -> Arc<PaintSurface> {
        match self.brushing.surfaces.get(&id) {
            Some((made_from, made_with, surface))
                if Arc::ptr_eq(made_from, mesh) && made_with == hardness =>
            {
                Arc::clone(surface)
            }
            _ => {
                let surface = Arc::new(PaintSurface::shaded(mesh, *hardness));
                self.brushing
                    .surfaces
                    .insert(id, (Arc::clone(mesh), *hardness, Arc::clone(&surface)));
                surface
            }
        }
    }

    /// Object `id`'s real shape as paint lies on it, if it is shown and
    /// has polygons: as [`Self::brush_surface`], but polygons hidden from
    /// view count, and a level of detail previewed doesn't. What is worked
    /// out from a shape and kept in the project goes by this, never by
    /// what happens to be in view.
    pub(super) fn real_surface(
        &mut self,
        drawing: &SceneDrawing,
        id: ObjectId,
    ) -> Option<Arc<PaintSurface>> {
        let item = drawing
            .items
            .iter()
            .find(|i| i.id == id && !i.outline && i.cage.is_none())?;
        let hardness = item.hardness;
        let Some(mesh) = self.drawing.whole(id).cloned() else {
            self.brushing.real_surfaces.remove(&id);
            return (item.drawn.face_count() > 0)
                .then(|| self.brush_surface(id, &(Arc::clone(&item.drawn), hardness)));
        };
        if mesh.face_count() == 0 {
            return None;
        }
        if let Some((from, with, surface)) = self.brushing.real_surfaces.get(&id)
            && Arc::ptr_eq(from, &mesh)
            && *with == hardness
        {
            return Some(Arc::clone(surface));
        }
        let surface = Arc::new(PaintSurface::shaded(&mesh, hardness));
        self.brushing
            .real_surfaces
            .insert(id, (mesh, hardness, Arc::clone(&surface)));
        Some(surface)
    }

    /// The nearest shape under the mouse at `at` (points, in a view of
    /// `size` seen through `camera`), with UVs to paint through.
    pub(super) fn brush_hit(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) -> Option<Hit> {
        let ray = camera.ray_through(at, size);
        // Only a shape the ray may touch, and only until a nearer one is
        // hit: making a heavy shape's surface takes a while and a lot of
        // memory.
        let mut near: Vec<(f32, usize, Vec3, Vec3)> = Vec::new();
        for (n, item) in drawing.items.iter().enumerate() {
            if item.outline || item.cage.is_some() || item.drawn.face_count() == 0 {
                continue;
            }
            // Without UVs there is nothing to paint through.
            let Some(bounds) = item
                .drawn
                .bounds()
                .filter(|_| mesh::uvs::has_uvs(&item.drawn))
            else {
                continue;
            };
            let inverse = item.transform.inverse();
            if !inverse.is_finite() {
                continue;
            }
            let origin = inverse.transform_point3(ray.origin);
            let direction = inverse.transform_vector3(ray.direction);
            let entry = bounds.entry_along(origin, direction);
            near.extend(entry.map(|t| (t, n, origin, direction)));
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The nearest hit; of two just as near, the one drawn first.
        let mut best: Option<(f32, usize, Hit)> = None;
        for (entry, n, origin, direction) in near {
            // The ray's direction has length 1, so this is a distance.
            if best.as_ref().is_some_and(|(d, ..)| entry > d * 1.001) {
                break;
            }
            let item = &drawing.items[n];
            let surface = self.brush_surface(item.id, &(Arc::clone(&item.drawn), item.hardness));
            let Some((t, triangle)) = surface.hit(origin, direction) else {
                continue;
            };
            let world = item.transform.transform_point3(origin + direction * t);
            let distance = world.distance(ray.origin);
            if best
                .as_ref()
                .is_none_or(|(d, first, _)| distance < *d || (distance == *d && n < *first))
            {
                let hit = Hit {
                    id: item.id,
                    world,
                    triangle,
                    surface,
                    model: item.transform,
                };
                best = Some((distance, n, hit));
            }
        }
        best.map(|(.., hit)| hit)
    }

    /// Lets go of the surfaces of shapes no longer drawn so (deleted or
    /// changed since, or out of sight), each frame the drawing changed.
    pub(super) fn let_go_of_surfaces(&mut self, drawing: &SceneDrawing) {
        if self.brushing.surfaces_for == Some(drawing.version) {
            return;
        }
        self.brushing.surfaces_for = Some(drawing.version);
        if self.brushing.surfaces.is_empty() && self.brushing.real_surfaces.is_empty() {
            return;
        }
        let drawn: HashMap<ObjectId, &Arc<Mesh>> =
            drawing.items.iter().map(|i| (i.id, &i.drawn)).collect();
        self.brushing
            .surfaces
            .retain(|id, (mesh, ..)| drawn.get(id).is_some_and(|now| Arc::ptr_eq(mesh, now)));
        let real = &self.drawing;
        self.brushing.real_surfaces.retain(|id, (mesh, ..)| {
            drawn.contains_key(id) && real.whole(*id).is_some_and(|now| Arc::ptr_eq(mesh, now))
        });
    }

    /// Lets go of every surface, as the tab sleeps or another project
    /// takes its place. Returns about how many bytes they held.
    pub(super) fn forget_surfaces(&mut self) -> u64 {
        let held = self
            .brushing
            .surfaces
            .values()
            .chain(self.brushing.real_surfaces.values())
            .map(|(.., surface)| surface.memory_size() as u64)
            .sum();
        self.brushing.surfaces.clear();
        self.brushing.real_surfaces.clear();
        self.brushing.surfaces_for = None;
        held
    }
}
