//! The shapes as the brush sees them (`paint::PaintSurface`): made when
//! first needed, kept while the shape is drawn as it was, and what is
//! under the mouse in them. A dense shape's takes a second to make and
//! hundreds of megabytes, so none is made for a shape the mouse isn't
//! over, and none is kept once its shape is gone. A heavy one is made away
//! from the interface thread ([`Preparing`],
//! [decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)):
//! until it is ready there is nothing under the mouse, and what is worked
//! out from it waits.

use super::Workbench;
use super::brushing::{Hit, is_solid};
use crate::background::Task;
use crate::drawing::SceneDrawing;
use glam::{Vec2, Vec3};
use mesh::Mesh;
use paint::PaintSurface;
use scene::ObjectId;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// By object: the shape and smoothing it was made from, and the surface.
pub(super) type Surfaces = HashMap<ObjectId, (Arc<Mesh>, mesh::Hardness, Arc<PaintSurface>)>;

/// From this many polygons a surface is made on another thread: fewer take
/// some tens of milliseconds at most.
const HEAVY_FROM: usize = 40_000;

/// Heavy surfaces being made, one at a time for each object.
#[derive(Debug)]
pub(super) struct Preparing {
    under_way: HashMap<ObjectId, (Arc<Mesh>, mesh::Hardness, Task<PaintSurface>)>,
    /// How many polygons are heavy ([`HEAVY_FROM`]). Tests of everything
    /// else have every surface made at once.
    pub(super) heavy_from: usize,
    /// The drawing and revision every surface wanted was last ready for.
    ready_for: Option<(u64, u64)>,
}

impl Default for Preparing {
    fn default() -> Self {
        Self {
            under_way: HashMap::new(),
            heavy_from: if cfg!(test) { usize::MAX } else { HEAVY_FROM },
            ready_for: None,
        }
    }
}

impl Preparing {
    /// Whether any surface is being made.
    pub(super) fn busy(&self) -> bool {
        !self.under_way.is_empty()
    }

    /// How far along the longest-running is known to be: how long ago it
    /// was started.
    pub(super) fn age(&self) -> Option<Duration> {
        self.under_way.values().map(|(.., task)| task.age()).max()
    }
}

/// A shape using a material, for working paint out on it away from the
/// interface thread: its surface is made there if it isn't known yet.
#[derive(Debug, Clone)]
pub(super) struct PaintedShape {
    pub(super) id: ObjectId,
    pub(super) mesh: Arc<Mesh>,
    pub(super) hardness: mesh::Hardness,
    /// Its slots with that material.
    pub(super) slots: Vec<u32>,
    pub(super) surface: Option<Arc<PaintSurface>>,
}

impl PaintedShape {
    /// Whether `other` is the same shape with the same slots (whatever its
    /// smoothing, which moves no paint).
    pub(super) fn lies_as(&self, other: &Self) -> bool {
        self.id == other.id && Arc::ptr_eq(&self.mesh, &other.mesh) && self.slots == other.slots
    }

    /// Its surface, made now if need be.
    pub(super) fn surface(&mut self) -> Arc<PaintSurface> {
        let made = || Arc::new(PaintSurface::shaded(&self.mesh, self.hardness));
        Arc::clone(self.surface.get_or_insert_with(made))
    }
}

/// How far along a ray (in the shape's own space) `mesh` is first met, by
/// looking at every polygon: for a shape there is no other reason to make a
/// [`PaintSurface`] of.
fn struck(mesh: &Mesh, origin: Vec3, direction: Vec3) -> Option<f32> {
    let mut nearest: Option<f32> = None;
    for (_, list) in mesh.faces() {
        mesh::face_triangles(mesh, list, |t| {
            let corners = t.map(|i| mesh.position(list[i]).unwrap_or(Vec3::NAN));
            if let Some(t) = paint::surface::ray_triangle(origin, direction, &corners)
                && nearest.is_none_or(|n| t < n)
            {
                nearest = Some(t);
            }
        });
    }
    nearest
}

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
                let surface = self.make_surface(id, mesh, *hardness);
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
        let surface = self.make_surface(id, &mesh, hardness);
        self.brushing
            .real_surfaces
            .insert(id, (mesh, hardness, Arc::clone(&surface)));
        Some(surface)
    }

    /// The surface of `mesh`: the one being made for it, waited for, or a
    /// new one.
    fn make_surface(
        &mut self,
        id: ObjectId,
        mesh: &Arc<Mesh>,
        hardness: mesh::Hardness,
    ) -> Arc<PaintSurface> {
        let same = |(m, h, _): &(Arc<Mesh>, mesh::Hardness, Task<PaintSurface>)| {
            Arc::ptr_eq(m, mesh) && *h == hardness
        };
        if self.brushing.preparing.under_way.get(&id).is_some_and(same)
            && let Some((.., task)) = self.brushing.preparing.under_way.remove(&id)
            && let Some(Ok(surface)) = task.finished(Duration::from_secs(600))
        {
            return Arc::new(surface);
        }
        Arc::new(PaintSurface::shaded(mesh, hardness))
    }

    /// Whether the surface of `mesh` can be had without holding the window
    /// up; if not, it is being made from now on.
    pub(super) fn surface_ready(
        &mut self,
        id: ObjectId,
        mesh: &Arc<Mesh>,
        hardness: mesh::Hardness,
        real: bool,
    ) -> bool {
        let brushing = &mut self.brushing;
        let kept = if real {
            &mut brushing.real_surfaces
        } else {
            &mut brushing.surfaces
        };
        let has = |m: &Arc<Mesh>, h: &mesh::Hardness| Arc::ptr_eq(m, mesh) && *h == hardness;
        if mesh.face_count() < brushing.preparing.heavy_from
            || kept.get(&id).is_some_and(|(m, h, _)| has(m, h))
        {
            return true;
        }
        if let Some((m, h, task)) = brushing.preparing.under_way.get(&id) {
            let right = has(m, h);
            let Some(done) = task.finished(Duration::ZERO) else {
                // One made for an earlier shape ends first, so a shape that
                // keeps changing doesn't pile them up.
                return false;
            };
            brushing.preparing.under_way.remove(&id);
            if right {
                // One that went wrong is no surface at all: nothing to
                // paint on, and not tried again until the shape changes.
                let surface = Arc::new(done.unwrap_or_default());
                kept.insert(id, (Arc::clone(mesh), hardness, surface));
                return true;
            }
        }
        let from = Arc::clone(mesh);
        let task = Task::start(move || PaintSurface::shaded(&from, hardness).made_ready());
        brushing
            .preparing
            .under_way
            .insert(id, (Arc::clone(mesh), hardness, task));
        false
    }

    /// Object `id`'s real shape as paint lies on it ([`Self::real_surface`])
    /// and whether it is another than the one drawn.
    fn real_shape(
        &self,
        drawing: &SceneDrawing,
        id: ObjectId,
    ) -> Option<(Arc<Mesh>, mesh::Hardness, bool)> {
        let item = drawing
            .items
            .iter()
            .find(|i| i.id == id && !i.outline && i.cage.is_none())?;
        let whole = self.drawing.whole(id);
        let mesh = whole.unwrap_or(&item.drawn);
        (mesh.face_count() > 0).then(|| (Arc::clone(mesh), item.hardness, whole.is_some()))
    }

    /// The shown shapes using `material`, their surfaces as far as they are
    /// known: for work away from the interface thread.
    pub(super) fn painted_shapes(
        &self,
        material: &str,
        drawing: &SceneDrawing,
    ) -> Vec<PaintedShape> {
        let ids = self.document.scene().walk().into_iter().map(|(id, _)| id);
        ids.filter_map(|id| {
            let slots = self.slots_of(id, material);
            if slots.is_empty() {
                return None;
            }
            let (mesh, hardness, real) = self.real_shape(drawing, id)?;
            let kept = if real {
                &self.brushing.real_surfaces
            } else {
                &self.brushing.surfaces
            };
            let surface = kept
                .get(&id)
                .filter(|(m, h, _)| Arc::ptr_eq(m, &mesh) && *h == hardness)
                .map(|(.., surface)| Arc::clone(surface));
            Some(PaintedShape {
                id,
                mesh,
                hardness,
                slots,
                surface,
            })
        })
        .collect()
    }

    /// Keeps the surfaces of `shapes` made meanwhile, as long as the shapes
    /// are drawn so.
    pub(super) fn keep_surfaces(&mut self, shapes: &[PaintedShape]) {
        for shape in shapes {
            let Some(surface) = &shape.surface else {
                continue;
            };
            let real = self
                .drawing
                .whole(shape.id)
                .is_some_and(|m| Arc::ptr_eq(m, &shape.mesh));
            let kept = if real {
                &mut self.brushing.real_surfaces
            } else {
                &mut self.brushing.surfaces
            };
            let as_it_is = (Arc::clone(&shape.mesh), shape.hardness, Arc::clone(surface));
            kept.insert(shape.id, as_it_is);
        }
        // What isn't drawn goes again on the next frame.
        self.brushing.surfaces_for = None;
    }

    /// Whether the surfaces of every shape that something is worked out
    /// from now (baked maps' and graph fills' looks at the shape, seams,
    /// "Why does this look wrong?") are ready; those that aren't are being
    /// made from now on. Not while a button is held: a shape being dragged
    /// is another every frame.
    pub(super) fn surfaces_ready(&mut self, drawing: &SceneDrawing, button_down: bool) -> bool {
        let now = (drawing.version, self.document.revision());
        if self.brushing.preparing.ready_for == Some(now) {
            return true;
        }
        let materials = self.materials_looked_at();
        if materials.is_empty() {
            return true;
        }
        let ids: Vec<ObjectId> = drawing.items.iter().map(|i| i.id).collect();
        let mut ready = true;
        for id in ids {
            let Some((mesh, hardness, real)) = self.real_shape(drawing, id) else {
                continue;
            };
            if mesh.face_count() < self.brushing.preparing.heavy_from
                || !materials.iter().any(|m| !self.slots_of(id, m).is_empty())
            {
                continue;
            }
            if button_down {
                return false;
            }
            ready &= self.surface_ready(id, &mesh, hardness, real);
        }
        if ready {
            self.brushing.preparing.ready_for = Some(now);
        }
        ready
    }

    /// The materials whose shapes something is worked out from now.
    fn materials_looked_at(&self) -> BTreeSet<String> {
        fn made_from_the_shape(layers: &[paint::Layer]) -> bool {
            layers.iter().any(|l| {
                l.graph.is_some()
                    || l.seam_blend.is_some()
                    || l.children().is_some_and(|c| made_from_the_shape(c))
            })
        }
        let mut out: BTreeSet<String> = self
            .document
            .scene()
            .paint()
            .sets()
            .filter(|(_, set)| self.look_wrong.open || made_from_the_shape(&set.layers))
            .map(|(material, _)| material.to_string())
            .collect();
        out.extend(self.bakes.baked.keys().cloned());
        if self.paint_layers.bakes.asked || self.seam_tool_on() || self.seam_blend_brush_on() {
            out.extend(self.paint_layers.material(&self.document));
        }
        out
    }

    /// The nearest shape under the mouse at `at` (points, in a view of
    /// `size` seen through `camera`), if it has UVs to paint through: one
    /// without them is in the way of what is behind it all the same
    /// (decision 0336).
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
        let with_uvs = |n: usize| mesh::uvs::has_uvs(&drawing.items[n].drawn);
        for (n, item) in drawing.items.iter().enumerate() {
            let Some(bounds) = item.drawn.bounds().filter(|_| is_solid(item)) else {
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
        // One without UVs matters only in front of one with them.
        if !near.iter().any(|(_, n, ..)| with_uvs(*n)) {
            return None;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The nearest hit; of two just as near, the one drawn first.
        let mut best: Option<(f32, usize, Option<Hit>)> = None;
        for (entry, n, origin, direction) in near {
            // The ray's direction has length 1, so this is a distance.
            if best.as_ref().is_some_and(|(d, ..)| entry > d * 1.001) {
                break;
            }
            let item = &drawing.items[n];
            if !with_uvs(n) {
                if let Some(t) = struck(&item.drawn, origin, direction) {
                    let world = item.transform.transform_point3(origin + direction * t);
                    let distance = world.distance(ray.origin);
                    if best.as_ref().is_none_or(|(d, ..)| distance < *d) {
                        best = Some((distance, n, None));
                    }
                }
                continue;
            }
            // A heavy one not ready yet: nothing can be painted until it is
            // (a shape behind it isn't what the mouse is over).
            if !self.surface_ready(item.id, &item.drawn, item.hardness, false) {
                return None;
            }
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
                best = Some((distance, n, Some(hit)));
            }
        }
        best.and_then(|(.., hit)| hit)
    }

    /// The name of the nearest shape without UVs at the screen point `at`
    /// (one just remeshed, say), to say why nothing is painted there. Looked
    /// for only when a press found nothing to paint; of a heavy shape only
    /// the box round it is looked at.
    pub(super) fn without_uvs_at(
        &self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) -> Option<String> {
        const LOOKED_AT_UP_TO: usize = 200_000;
        let ray = camera.ray_through(at, size);
        let mut nearest: Option<(f32, ObjectId)> = None;
        for item in &drawing.items {
            if item.outline || item.cage.is_some() || mesh::uvs::has_uvs(&item.drawn) {
                continue;
            }
            let inverse = item.transform.inverse();
            let Some(bounds) = item.drawn.bounds().filter(|_| inverse.is_finite()) else {
                continue;
            };
            let origin = inverse.transform_point3(ray.origin);
            let direction = inverse.transform_vector3(ray.direction);
            let Some(mut distance) = bounds.entry_along(origin, direction) else {
                continue;
            };
            if item.drawn.face_count() <= LOOKED_AT_UP_TO {
                match PaintSurface::of(&item.drawn).hit(origin, direction) {
                    Some((t, _)) => distance = t,
                    None => continue,
                }
            }
            if nearest.is_none_or(|(d, _)| distance < d) {
                nearest = Some((distance, item.id));
            }
        }
        let (_, id) = nearest?;
        Some(self.document.scene().object(id)?.name.clone())
    }

    /// Lets go of the surfaces of shapes no longer drawn so (deleted or
    /// changed since, or out of sight), each frame the drawing changed.
    pub(super) fn let_go_of_surfaces(&mut self, drawing: &SceneDrawing) {
        if self.brushing.surfaces_for == Some(drawing.version) {
            return;
        }
        self.brushing.surfaces_for = Some(drawing.version);
        let shown: BTreeSet<ObjectId> = drawing.items.iter().map(|i| i.id).collect();
        self.brushing
            .preparing
            .under_way
            .retain(|id, _| shown.contains(id));
        if self.brushing.surfaces.is_empty() && self.brushing.real_surfaces.is_empty() {
            return;
        }
        let drawn: HashMap<ObjectId, &Arc<Mesh>> =
            drawing.items.iter().map(|i| (i.id, &i.drawn)).collect();
        self.brushing
            .surfaces
            .retain(|id, (mesh, ..)| drawn.get(id).is_some_and(|now| Arc::ptr_eq(mesh, now)));
        // The UV pieces last blurred or smudged go with their shape.
        let kept = &self.brushing.surfaces;
        let is_kept =
            |shape: &Arc<PaintSurface>| kept.values().any(|(.., s)| Arc::ptr_eq(s, shape));
        if let Some((of, _)) = &self.brushing.pieces
            && !of.iter().all(|(shape, _)| is_kept(shape))
        {
            self.brushing.pieces = None;
        }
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
        self.brushing.pieces = None;
        self.brushing.surfaces_for = None;
        self.brushing.preparing.under_way.clear();
        self.brushing.preparing.ready_for = None;
        held
    }
}
