//! Vertex colour painting ([decision 0205](../../../../docs/decisions/0205-vertex-colour-painting.md)):
//! with Attributes → Paint on: Vertex colours, the brush paints the
//! colours of polygon corners near it on the model, and the polygon fill
//! tool fills polygons' corners. A stroke is one recorded edit
//! (`Operation::PaintColours`), recorded at its first dab and replaced as
//! it grows, so the model shows the colours while you paint and the
//! stroke is one undo step.

use super::Workbench;
use super::brushing::view_of;
use crate::attributes::PaintTool;
use crate::drawing::SceneDrawing;
use crate::text::tr;
use glam::{Mat4, Vec2, Vec3};
use paint::BrushKind;
use scene::{Command, FaceId, Mesh, ObjectId, Operation, VertexId};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A vertex colour stroke under way.
#[derive(Debug, Clone)]
pub(super) struct VertexSession {
    id: ObjectId,
    /// The shape as recorded before the stroke (its edits applied).
    mesh: Arc<Mesh>,
    /// Where the object is drawn in the world.
    model: Mat4,
    /// Each corner painted so far, and its colour now.
    painted: BTreeMap<(FaceId, VertexId), [u8; 4]>,
    /// The undo step's merge key.
    key: u64,
    /// Where its edit was recorded (layer, index), once it was.
    recorded: Option<(usize, usize)>,
    /// Whether it has dabs not yet sent to the document.
    dirty: bool,
    /// The last place dabbed, on screen.
    last: Vec2,
    /// How far the stroke has gone along the surface since its last dab
    /// (decision 0333).
    trail: paint::Trail,
    /// The shape as recorded, for finding the corners near a dab along
    /// its surface; made when first needed, or the one drawn when that is
    /// the same shape.
    surface: Option<Arc<paint::PaintSurface>>,
}

impl Workbench {
    /// Starts a vertex colour stroke (or fill) at `at` in a view of
    /// `size` seen by `camera`.
    pub(super) fn begin_vertex_stroke(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) {
        self.brushing.vertex = None;
        let Some(hit) = self.brush_hit(drawing, camera, size, at) else {
            self.note =
                Some(tr("Paint on a shape: press the left button over one, and drag.").to_string());
            return;
        };
        let Some(evaluated) = self.document.scene().evaluated(hit.id) else {
            return;
        };
        let key = self.new_step_key();
        let same = super::brushing::drawn_mesh(drawing, hit.id)
            .is_some_and(|(drawn, _)| Arc::ptr_eq(&drawn, &evaluated.mesh));
        let surface = same.then(|| Arc::clone(&hit.surface));
        self.brushing.vertex = Some(VertexSession {
            surface,
            trail: paint::Trail::default(),
            id: hit.id,
            mesh: evaluated.mesh,
            model: hit.model,
            painted: BTreeMap::new(),
            key,
            recorded: None,
            dirty: false,
            last: at,
        });
        if self.attributes.brush.tool == PaintTool::Fill {
            self.vertex_fill(hit.triangle, &hit.surface, hit.world);
        } else {
            // The stroke's first dab.
            self.vertex_dabs(drawing, camera, size, (at, at));
        }
        self.send_vertex_stroke();
    }

    /// Carries a vertex colour stroke on to `at`, dabbing along the way.
    pub(super) fn continue_vertex_stroke(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) {
        if self.attributes.brush.tool == PaintTool::Fill {
            return;
        }
        let Some(session) = &self.brushing.vertex else {
            return;
        };
        let from = session.last;
        if self.attributes.brush.brush.alignment == paint::Alignment::Camera {
            let id = session.id;
            let step = (self.attributes.brush.brush.radius
                * self.attributes.brush.brush.spacing.max(0.05))
            .max(1.0);
            let distance = from.distance(at);
            let count = ((distance / step).ceil() as usize).clamp(1, 200);
            for i in 1..=count {
                let p = from.lerp(at, i as f32 / count as f32);
                if let Some(hit) = self.brush_hit(drawing, camera, size, p)
                    && hit.id == id
                {
                    self.vertex_dab(camera, size, hit.world);
                }
            }
        } else if from != at {
            self.vertex_dabs(drawing, camera, size, (from, at));
        }
        if let Some(session) = &mut self.brushing.vertex {
            session.last = at;
        }
        self.send_vertex_stroke();
    }

    /// Dabs from one place on screen to another, spaced along the surface
    /// as painting's are (decision 0333).
    fn vertex_dabs(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        line: (Vec2, Vec2),
    ) {
        let settings = self.attributes.brush;
        let pressure = self.pen().map(|p| p.pressure);
        let Some(session) = &self.brushing.vertex else {
            return;
        };
        let (id, mut trail) = (session.id, session.trail);
        let mut find = |screen: Vec2, along: f32| {
            let hit = self
                .brush_hit(drawing, camera, size, screen)
                .filter(|hit| hit.id == id)?;
            let per_point = camera.world_per_pixel(hit.world, size).max(1e-6);
            let radius =
                settings.world_radius(per_point, None) * settings.size_pressure.share(pressure);
            Some(paint::Spot {
                screen,
                along,
                world: hit.world,
                triangle: hit.triangle,
                gap: (radius * settings.brush.spacing.max(0.05)).max(per_point),
                way: Vec3::ZERO,
            })
        };
        let spots = trail.go(line, &mut find, &paint::trail::in_the_world);
        if let Some(session) = &mut self.brushing.vertex {
            session.trail = trail;
        }
        for spot in spots {
            self.vertex_dab(camera, size, spot.world);
        }
    }

    /// "From the texture" (decision 0205): every corner of the selected
    /// objects takes the colour of its material's painted texture at its
    /// UV (over the material's colour), as one undo step.
    pub(super) fn vertex_colours_from_texture(&mut self) {
        if !std::mem::take(&mut self.attributes.vertex_from_texture) {
            return;
        }
        let key = self.new_step_key();
        let mut done = 0;
        let ids: Vec<ObjectId> = self.document.selection();
        for id in ids {
            let scene = self.document.scene();
            let Some(evaluated) = scene.evaluated(id) else {
                continue;
            };
            let mesh = evaluated.mesh;
            let Some(uvs) = mesh::uvs::Uvs::of(&mesh) else {
                continue;
            };
            let list = scene.material_list(id);
            let (starts, _) = mesh.face_layout();
            let mut mixed: std::collections::HashMap<String, Option<paint::Image>> =
                std::collections::HashMap::new();
            let mut corners = Vec::new();
            for (face, points) in mesh.faces() {
                let slot = mesh::material::slot_of(&mesh, face) as usize;
                let material = list.get(slot).or(list.first());
                let name =
                    material.map_or_else(|| scene::Material::standard().name, |m| m.name.clone());
                let base = material.map_or([0.8; 3], |m| m.color);
                let image = mixed.entry(name.clone()).or_insert_with(|| {
                    let set = scene.paint().set(&name)?;
                    Some(paint::Composite::of(set)?.image().clone())
                });
                let start = starts[face.get() as usize] as usize;
                for (i, point) in points.iter().enumerate() {
                    let uv = uvs.at(start + i);
                    let p = image.as_ref().map_or([0; 4], |img| sample(img, uv));
                    let a = f32::from(p[3]) / 255.0;
                    let mut c = [255u8; 4];
                    for k in 0..3 {
                        let v = base[k] * 255.0 * (1.0 - a) + f32::from(p[k]) * a;
                        c[k] = v.round().clamp(0.0, 255.0) as u8;
                    }
                    corners.push((face, *point, c));
                }
            }
            if corners.is_empty() {
                continue;
            }
            let command = Command::Record {
                id,
                operation: Operation::PaintColours {
                    corners,
                    anchors: None,
                },
            };
            match self.document.execute_labelled(
                command,
                tr("Vertex colours from the texture"),
                Some(key),
            ) {
                Ok(_) => done += 1,
                Err(why) => {
                    self.note = Some(crate::trf!("Couldn't paint the vertex colours: {}.", why));
                }
            }
        }
        if done == 0 && self.note.is_none() {
            self.note = Some(
                tr("Select the painted objects to turn their texture into vertex colours.")
                    .to_string(),
            );
        }
    }

    /// Ends a vertex colour stroke.
    pub(super) fn end_vertex_stroke(&mut self) {
        self.send_vertex_stroke();
        self.brushing.vertex = None;
    }

    /// Paints the corners within the brush of `world`: each mixed toward
    /// the brush colour (white for the eraser) by the brush's falloff and
    /// flow, facing the camera unless painting through.
    fn vertex_dab(&mut self, camera: &tools::Camera, size: Vec2, world: Vec3) {
        let settings = self.attributes.brush;
        let pressure = self.pen().map(|p| p.pressure);
        let per_point = camera.world_per_pixel(world, size).max(1e-6);
        // Vertex colours have no texture: measured on the texture, the
        // brush is measured on screen.
        let radius_world =
            settings.world_radius(per_point, None) * settings.size_pressure.share(pressure);
        let flow = settings.brush.flow * settings.flow_pressure.share(pressure);
        let target = match settings.brush.kind {
            BrushKind::Erase => [255; 4],
            _ => settings.brush.color,
        };
        let hardness = settings.brush.hardness.clamp(0.0, 1.0);
        let through = settings.brush.through;
        let along = settings.brush.alignment == paint::Alignment::Wrap && !through;
        let Some(session) = &mut self.brushing.vertex else {
            return;
        };
        if along {
            session.dab_along(
                (world, view_of(camera, size).toward_camera(world)),
                (radius_world.max(1e-4), hardness),
                (target, flow),
                camera.position,
            );
            return;
        }
        let inverse = session.model.inverse();
        let scale = session
            .model
            .to_scale_rotation_translation()
            .0
            .abs()
            .max_element()
            .max(1e-6);
        let centre = inverse.transform_point3(world);
        let radius = (radius_world / scale).max(1e-4);
        let to_camera = inverse.transform_point3(camera.position);
        for (face, list) in session.mesh.faces() {
            let normal = session.mesh.face_normal(face);
            for point in list {
                let Some(p) = session.mesh.position(*point) else {
                    continue;
                };
                let d = p.distance(centre) / radius;
                if d > 1.0 {
                    continue;
                }
                if !through && normal.dot(to_camera - p) <= 0.0 {
                    continue;
                }
                let amount = falloff(d, hardness) * flow;
                if let Some(mixed) = mixed_at(
                    &session.mesh,
                    &session.painted,
                    (face, *point),
                    target,
                    amount,
                ) {
                    session.painted.insert((face, *point), mixed);
                    session.dirty = true;
                }
            }
        }
    }

    /// Fills the corners of the polygons the fill tool reaches from
    /// `triangle` of `drawn`, clicked at `world`, with the brush colour.
    ///
    /// The colours go on the shape as edited, and a modifier such as
    /// Subdivide draws other polygons than it has: there the polygon is
    /// the one lying where the click was.
    fn vertex_fill(&mut self, triangle: usize, drawn: &paint::PaintSurface, world: Vec3) {
        let settings = self.attributes.brush;
        let target = match settings.brush.kind {
            BrushKind::Erase => [255; 4],
            _ => settings.brush.color,
        };
        let Some(session) = &mut self.brushing.vertex else {
            return;
        };
        let edited;
        let (surface, triangle) = if drawn.triangles().iter().all(|t| is_of(&session.mesh, t)) {
            (drawn, triangle)
        } else {
            edited = paint::PaintSurface::of(&session.mesh);
            let place = session.model.inverse().transform_point3(world);
            match triangle_under(&session.mesh, &edited, drawn, triangle, place) {
                Some(under) => (&edited, under),
                None => return,
            }
        };
        let slot = surface.triangles().get(triangle).map_or(0, |t| t.slot);
        let triangles = paint::fill::fill_area(surface, triangle, settings.fill_area(), &[slot]);
        let faces: std::collections::BTreeSet<u32> = triangles
            .iter()
            .filter_map(|t| surface.triangles().get(*t).map(|t| t.face))
            .collect();
        for face in faces {
            let face = FaceId::from_raw(face);
            let Some(list) = session.mesh.face(face) else {
                continue;
            };
            for point in list {
                session.painted.insert((face, *point), target);
            }
        }
        session.dirty = true;
    }

    /// Sends the stroke's colours to the document: recorded at first,
    /// replaced after, as one undo step.
    fn send_vertex_stroke(&mut self) {
        let Some(session) = &mut self.brushing.vertex else {
            return;
        };
        if !session.dirty || session.painted.is_empty() {
            return;
        }
        session.dirty = false;
        let operation = Operation::PaintColours {
            anchors: None,
            corners: session
                .painted
                .iter()
                .map(|((f, v), c)| (*f, *v, *c))
                .collect(),
        };
        let (id, key) = (session.id, session.key);
        let command = match session.recorded {
            Some((layer, index)) => Command::ReplaceOperation {
                id,
                layer,
                index,
                operation,
            },
            None => Command::Record { id, operation },
        };
        if let Err(why) =
            self.document
                .execute_labelled(command, tr("Paint vertex colours"), Some(key))
        {
            self.note = Some(crate::trf!("Couldn't paint the vertex colours: {}.", why));
            self.brushing.vertex = None;
            return;
        }
        // Where it was recorded, to replace it as the stroke grows.
        let place = self.document.scene().object(id).and_then(|o| {
            let layers = o.stack.layers();
            let layer = layers.len().checked_sub(1)?;
            let index = layers[layer].entries.len().checked_sub(1)?;
            Some((layer, index))
        });
        if let Some(session) = &mut self.brushing.vertex
            && session.recorded.is_none()
        {
            session.recorded = place;
        }
    }
}

impl VertexSession {
    /// A dab at `at` (in the world, `toward` the way to the camera) of
    /// `radius` and `hardness`, its distances measured along the surface
    /// (decision 0333), mixing toward `target` by `flow`: corners facing
    /// `eye` only.
    fn dab_along(
        &mut self,
        (at, toward): (Vec3, Vec3),
        (radius, hardness): (f32, f32),
        (target, flow): ([u8; 4], f32),
        eye: Vec3,
    ) {
        let surface = self
            .surface
            .get_or_insert_with(|| Arc::new(paint::PaintSurface::of(&self.mesh)));
        let eye = self.model.inverse().transform_point3(eye);
        // Each corner once, at its shortest way.
        let mut corners: BTreeMap<(FaceId, VertexId), f32> = BTreeMap::new();
        for (triangle, distances) in
            paint::wrap::corners_within(surface, self.model, (at, toward), radius)
        {
            let t = &surface.triangles()[triangle];
            let face = FaceId::from_raw(t.face);
            for (k, distance) in distances.into_iter().enumerate() {
                if distance <= radius && t.normal.dot(eye - t.points[k]) > 0.0 {
                    let corner = (face, VertexId::from_raw(t.corners[k]));
                    let least = corners.entry(corner).or_insert(f32::INFINITY);
                    *least = least.min(distance);
                }
            }
        }
        for (corner, distance) in corners {
            let amount = falloff(distance / radius, hardness) * flow;
            if let Some(mixed) = mixed_at(&self.mesh, &self.painted, corner, target, amount) {
                self.painted.insert(corner, mixed);
                self.dirty = true;
            }
        }
    }
}

/// How strong a brush of `hardness` is at `d` of its radius: full inside
/// its hard core, fading to the rim.
fn falloff(d: f32, hardness: f32) -> f32 {
    if d <= hardness {
        1.0
    } else {
        1.0 - (d - hardness) / (1.0 - hardness).max(1e-6)
    }
}

/// The colour `corner` of `mesh` takes, painted so far as `painted` says,
/// mixed `amount` of the way to `target`; `None` if it stays as it is.
fn mixed_at(
    mesh: &Mesh,
    painted: &BTreeMap<(FaceId, VertexId), [u8; 4]>,
    corner: (FaceId, VertexId),
    target: [u8; 4],
    amount: f32,
) -> Option<[u8; 4]> {
    if amount.is_nan() || amount <= 0.0 {
        return None;
    }
    let current = painted
        .get(&corner)
        .copied()
        .unwrap_or_else(|| mesh::colours::colour_at(mesh, corner.0, corner.1).unwrap_or([255; 4]));
    let mixed = mix(current, target, amount.min(1.0));
    (mixed != current).then_some(mixed)
}

/// Whether `triangle` is a piece of the polygon of `mesh` it names: its
/// corners are that polygon's, where that polygon has them.
fn is_of(mesh: &Mesh, triangle: &paint::surface::PaintTriangle) -> bool {
    let Some(list) = mesh.face(FaceId::from_raw(triangle.face)) else {
        return false;
    };
    triangle
        .corners
        .iter()
        .zip(triangle.points)
        .all(|(corner, at)| {
            let point = VertexId::from_raw(*corner);
            list.contains(&point) && mesh.position(point) == Some(at)
        })
}

/// The triangle of `edited` (the surface of `mesh`) that `triangle` of
/// `drawn`, clicked at `place` in the shape's own space, shows: its own
/// polygon where the modifiers kept it, or else the nearest facing the
/// same way, or else the nearest.
fn triangle_under(
    mesh: &Mesh,
    edited: &paint::PaintSurface,
    drawn: &paint::PaintSurface,
    triangle: usize,
    place: Vec3,
) -> Option<usize> {
    let clicked = drawn.triangles().get(triangle)?;
    if is_of(mesh, clicked) {
        return edited
            .triangles()
            .iter()
            .position(|t| t.face == clicked.face);
    }
    let away = |t: &paint::surface::PaintTriangle| {
        paint::surface::closest_on_triangle(place, &t.points)
            .0
            .distance_squared(place)
    };
    let nearest = |facing: bool| {
        edited
            .triangles()
            .iter()
            .enumerate()
            .filter(|(_, t)| !facing || t.normal.dot(clicked.normal) > 0.5)
            .map(|(i, t)| (i, away(t)))
            .filter(|(_, d)| d.is_finite())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };
    nearest(true).or_else(|| nearest(false))
}

/// The texel of `image` at `uv` (where the texture repeats).
fn sample(image: &paint::Image, uv: Vec2) -> [u8; 4] {
    let size = image.size();
    let s = size as f32;
    let x = (uv.x.rem_euclid(1.0) * s).floor().clamp(0.0, s - 1.0) as u32;
    let y = ((1.0 - uv.y.rem_euclid(1.0)) * s)
        .floor()
        .clamp(0.0, s - 1.0) as u32;
    image.pixel(x, y)
}

/// `a` moved toward `b` by `t` (0 to 1), channel by channel.
fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let mut out = [0u8; 4];
    for c in 0..4 {
        let v = f32::from(a[c]) + (f32::from(b[c]) - f32::from(a[c])) * t;
        out[c] = v.round().clamp(0.0, 255.0) as u8;
    }
    out
}
