//! Decals on the model ([decision 0353](../../../../../docs/decisions/0353-stencils-and-decals.md)):
//! while a decal's layer is chosen its box stands on the model, and drags
//! that begin on it slide the decal over the surface, turn it and size it.
//! A press beside it goes to the brush as ever.
//!
//! While it is dragged only the views show it so ([`paint::decal_image`],
//! worked out on a thread of its own); the project is changed once, as the
//! button is let go.

use super::board::{Board, Pointed};
use super::placing::from_the_middle;
use super::shaping::{Grip, OnBoard};
use super::{BrushKind, Workbench, drawn_mesh, drawn_transform, on_the_model};
use crate::attributes::PaintOn;
use crate::background::Task;
use crate::components::ViewPointer;
use crate::drawing::SceneDrawing;
use crate::settings::pages::painting::DECAL_SIZE;
use crate::shape_handles::Sketch;
use crate::text::tr;
use crate::viewport::BrushEvent;
use glam::{Mat4, Quat, Vec2, Vec3};
use paint::{Content, Decal, Image, Layer, LayerPath, Picture, TextureSet};
use scene::ObjectId;
use std::sync::Arc;
use std::time::Duration;

/// How long a frame waits for a decal's pixels.
const PATIENCE: Duration = Duration::from_millis(12);

/// How long letting go of a decal, or laying one, waits for them: most take
/// less, and are in the project at once. One that takes longer is made beside
/// what goes on, with all that its material makes from the shape.
const SOON: Duration = Duration::from_millis(150);

/// How much of its object a new decal covers, at most (how much of the view is
/// a setting).
const FITS: f32 = 0.6;

/// The chosen decal, and what is known of its box.
#[derive(Debug, Default)]
pub(in crate::workbench) struct Decals {
    /// The layer whose box is out, or was put away.
    layer: Option<(String, LayerPath)>,
    put_away: bool,
    held: Option<Held>,
    /// What the pointer is over.
    lit: Option<Grip>,
    /// Pixels being worked out, and the last there are.
    work: Option<(Decal, Task<Option<Image>>)>,
    made: Option<(Decal, Image)>,
    /// The material's layers with those in them, as the views show them.
    shown: Option<(String, Arc<TextureSet>)>,
}

/// A decal taken hold of.
#[derive(Debug)]
struct Held {
    grip: Grip,
    /// Its box then, and where on it the pointer was.
    was: OnBoard,
    from: Vec2,
    /// How far the pointer was from its middle, in points.
    off: Vec2,
    /// The decal then, and as it is pulled now.
    start: Decal,
    now: Decal,
}

/// The chosen decal on the model as it is now.
struct Boxed {
    decal: Decal,
    shape: OnBoard,
    /// Which way the surface faces in the world, at its middle.
    middle: Vec3,
    normal: Vec3,
}

impl Decals {
    /// Whether a decal is being dragged.
    pub(super) fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// Whether the held decal's pixels as it lies now are still on their
    /// way.
    pub(super) fn busy(&self) -> bool {
        let shows = |now: &Decal| self.made.as_ref().is_some_and(|(of, _)| of == now);
        self.held.as_ref().is_some_and(|h| !shows(&h.now))
    }

    /// Whether the pointer is over its box, or holds it.
    pub(super) fn lit(&self) -> bool {
        self.lit.is_some() || self.holding()
    }

    fn let_go(&mut self) {
        self.held = None;
        self.work = None;
        self.made = None;
        self.shown = None;
    }
}

/// Whether any of `layers`, or one in them, is a decal.
pub(in crate::workbench) fn has_decal(layers: &[Layer]) -> bool {
    let inside = |l: &Layer| l.children().is_some_and(|c| has_decal(c));
    layers.iter().any(|l| l.decal.is_some() || inside(l))
}

/// Which way is right and which down, level, on a surface facing `normal`
/// in the world: a decal turned by nothing lies so. On one that faces up or
/// down, along the world's own axes.
fn level(normal: Vec3) -> (Vec3, Vec3) {
    let across = Vec3::Z.cross(normal);
    let across = match across.length() {
        l if l > 0.05 => across / l,
        _ => (Vec3::X - normal * normal.x).normalize_or(Vec3::X),
    };
    (across, across.cross(normal))
}

/// `across`, on a surface facing `from`, where that faces `to` instead: as
/// far from level as it was, so that what stands upright goes on standing
/// so round a shape; over the top of one, the shortest way there.
fn carried(across: Vec3, from: Vec3, to: Vec3) -> Vec3 {
    if from.z.abs() < 0.9 && to.z.abs() < 0.9 {
        let ((right, down), (there, below)) = (level(from), level(to));
        there * across.dot(right) + below * across.dot(down)
    } else {
        Quat::from_rotation_arc(from, to) * across
    }
}

impl Boxed {
    /// `decal` on a surface facing `normal` at `middle`, in the world.
    fn of(decal: Decal, (middle, normal, across): (Vec3, Vec3, Vec3)) -> Self {
        let (right, down) = level(normal);
        let turn = across.dot(down).atan2(across.dot(right));
        let board = Board::World {
            middle,
            across: right,
            down,
        };
        Self {
            shape: OnBoard::a_box(board, (Vec2::ZERO, decal.half), turn),
            decal,
            middle,
            normal,
        }
    }

    /// Whether `camera` sees the side it lies on.
    fn faces(&self, camera: &tools::Camera, size: Vec2) -> bool {
        let at = camera.project(self.middle, size);
        let way = at.map(|at| camera.ray_through(at, size).direction);
        way.is_some_and(|way| way.dot(self.normal) < -0.08)
    }
}

/// Which way the surface `hit` faces, on the side seen at `at`: a decal lies
/// on that, also where a model's polygons face the wrong way.
fn facing_the_view(
    hit: &super::Hit,
    (camera, size): (&tools::Camera, Vec2),
    at: Vec2,
) -> Option<Vec3> {
    let triangle = &hit.surface.triangles()[hit.triangle];
    let normal = on_the_model::facing(triangle, &hit.model).try_normalize()?;
    let away = camera.ray_through(at, size).direction.dot(normal) > 0.0;
    Some(if away { -normal } else { normal })
}

/// An object's scale, and its turn, as `transform` places it.
fn scale_and_turn(transform: &Mat4) -> (Vec3, Quat) {
    let (scale, turn, _) = transform.to_scale_rotation_translation();
    (scale, turn)
}

impl Workbench {
    /// Whether the chosen decal's box is out.
    pub(super) fn decal_box_out(&self) -> bool {
        let decals = &self.brushing.decals;
        decals.layer.is_some() && !decals.put_away && self.decal_box_may_show()
    }

    /// Puts the decal's box away; a drag under way is dropped.
    pub(super) fn put_decal_box_away(&mut self) {
        let decals = &mut self.brushing.decals;
        if decals.holding() {
            decals.let_go();
        } else {
            decals.put_away = true;
        }
        self.note = None;
    }

    /// Whether a decal's box can show now: not while something else is
    /// under way.
    fn decal_box_may_show(&self) -> bool {
        self.mode == crate::palette::Mode::Paint
            && self.tool == crate::transforming::Tool::Select
            && !self.brushing.selecting
            && !self.attributes.picking
            && !self.brushing.v_held
            && self.attributes.brush.paint_on == PaintOn::Texture
            && self.brushing.session.is_none()
            && !self.brushing.shaping.under_way()
            && !self.paint_layers.editing_mask()
    }

    /// The chosen layer, if it is a decal that is shown.
    fn chosen_decal(&self) -> Option<(String, LayerPath, Decal)> {
        let material = self.paint_layers.material(&self.document)?;
        let set = self.document.scene().paint().set(&material)?;
        let path = self.paint_layers.active(&material, set)?;
        let layer = set.layer(&path).filter(|l| l.visible)?;
        let decal = layer.decal.clone()?;
        Some((material, path, decal))
    }

    /// `decal` on its object as that is drawn now.
    fn boxed(&mut self, drawing: &SceneDrawing, decal: &Decal) -> Option<Boxed> {
        let id = ObjectId::from_raw(decal.object);
        let mesh = drawn_mesh(drawing, id)?;
        if !self.surface_ready(id, &mesh.0, mesh.1, false) {
            return None;
        }
        let surface = self.brush_surface(id, &mesh);
        let transform = drawn_transform(drawing, id);
        let (scale, turn) = scale_and_turn(&transform);
        let decal = decal.rescaled(scale);
        let standing = decal.standing(&surface)?;
        let middle = turn * standing.centre + transform.w_axis.truncate();
        let on = (middle, turn * standing.normal, turn * standing.across);
        let all_real = on.0.is_finite() && on.1.is_finite() && on.2.is_finite();
        all_real.then(|| Boxed::of(decal, on))
    }

    /// The decal's box to draw over the views, if one is out.
    pub(super) fn show_decal_box(
        &mut self,
        drawing: &SceneDrawing,
        pointed: Option<Pointed>,
    ) -> Option<Sketch> {
        let chosen = self.chosen_decal();
        let at = chosen.as_ref().map(|(m, p, _)| (m.clone(), p.clone()));
        let decals = &mut self.brushing.decals;
        if decals.layer != at {
            decals.let_go();
            (decals.layer, decals.put_away) = (at, false);
        }
        decals.lit = None;
        if let Some(out) = self.paint_layers.decal_box_asked.take() {
            decals.put_away = !out;
        }
        self.paint_layers.decal_box_out = decals.layer.is_some() && !decals.put_away;
        if !self.decal_box_out() {
            self.brushing.decals.let_go();
            return None;
        }
        let (_, _, decal) = chosen?;
        let decal = match &self.brushing.decals.held {
            Some(held) => held.now.clone(),
            None => decal,
        };
        let boxed = self.boxed(drawing, &decal)?;
        let view = match &pointed {
            Some(Pointed::View(p)) => *p,
            _ => ViewPointer {
                camera: *self.viewport.camera(),
                size: self.viewport.view_size().unwrap_or(Vec2::splat(600.0)),
                at: Vec2::NEG_INFINITY,
            },
        };
        let held = self.brushing.decals.held.as_ref().map(|h| h.grip);
        if held.is_none() && !boxed.faces(&view.camera, view.size) {
            return None;
        }
        let there = Pointed::View(view);
        let lit = held.or_else(|| self.decal_grip(drawing, &boxed, &view));
        self.brushing.decals.lit = lit;
        Some(boxed.shape.sketch(&there, lit, true))
    }

    /// What of the decal's box is under the pointer: not its inside where
    /// another object stands in front.
    fn decal_grip(
        &mut self,
        drawing: &SceneDrawing,
        boxed: &Boxed,
        p: &ViewPointer,
    ) -> Option<Grip> {
        if !p.at.is_finite() {
            return None;
        }
        let grip = boxed.shape.grip_under(&Pointed::View(*p))?;
        if grip == Grip::Move
            && let Some(hit) = self.brush_hit(drawing, &p.camera, p.size, p.at)
            && hit.id.get() != boxed.decal.object
        {
            return None;
        }
        Some(grip)
    }

    /// Takes the drags that begin on the chosen decal's box out of `views`,
    /// and returns the others, for the brush.
    pub(super) fn take_decal_drags(
        &mut self,
        drawing: &SceneDrawing,
        views: Vec<BrushEvent>,
    ) -> Vec<BrushEvent> {
        let mut rest = Vec::with_capacity(views.len());
        for event in views {
            match event {
                BrushEvent::Begin(p) if self.hold_decal(drawing, &p) => {}
                BrushEvent::Move(p) if self.brushing.decals.holding() => {
                    self.pull_decal(drawing, &p);
                }
                BrushEvent::End if self.brushing.decals.holding() => self.let_go_of_decal(drawing),
                other => rest.push(other),
            }
        }
        rest
    }

    /// Takes hold of the decal's box at `p`, if it is there.
    fn hold_decal(&mut self, drawing: &SceneDrawing, p: &ViewPointer) -> bool {
        if !self.decal_box_out() {
            return false;
        }
        let Some((_, _, decal)) = self.chosen_decal() else {
            return false;
        };
        let Some(boxed) = self.boxed(drawing, &decal) else {
            return false;
        };
        if !boxed.faces(&p.camera, p.size) {
            return false;
        }
        let there = Pointed::View(*p);
        let Some(grip) = self.decal_grip(drawing, &boxed, p) else {
            return false;
        };
        let Some(from) = boxed.shape.board.place(&there) else {
            return false;
        };
        let middle = boxed.shape.board.on_screen(Vec2::ZERO, &there);
        self.brushing.decals.held = Some(Held {
            grip,
            from,
            off: p.at - middle.unwrap_or(p.at),
            was: boxed.shape,
            start: boxed.decal.clone(),
            now: boxed.decal,
        });
        true
    }

    fn pull_decal(&mut self, drawing: &SceneDrawing, p: &ViewPointer) {
        let settings = self.attributes.brush;
        let Some(held) = &self.brushing.decals.held else {
            return;
        };
        let (grip, off) = (held.grip, held.off);
        if grip == Grip::Move {
            let Some(moved) = self.slid_to(drawing, p, off) else {
                return;
            };
            if let Some(held) = &mut self.brushing.decals.held {
                held.now = moved;
            }
            return;
        }
        let Some(to) = held.was.board.place(&Pointed::View(*p)) else {
            return;
        };
        // A corner keeps its proportions, a side stretches it.
        let corner = matches!(grip, Grip::Size(x, y) if x != 0 && y != 0);
        let settings = from_the_middle(settings, corner);
        let figure = OnBoard::pulled(grip, &held.was.figure, (held.from, to), &settings);
        let Board::World { across, down, .. } = held.was.board else {
            return;
        };
        let (_, turn) = scale_and_turn(&drawn_transform(
            drawing,
            ObjectId::from_raw(held.start.object),
        ));
        let Some(held) = &mut self.brushing.decals.held else {
            return;
        };
        match grip {
            Grip::Turn => {
                let way = across * figure.turn.cos() + down * figure.turn.sin();
                held.now.across = (turn.inverse() * way).normalize_or(held.now.across);
            }
            _ => held.now.half = Decal::usable_half(figure.half),
        }
    }

    /// The held decal with its middle at `p`, `off` points from the
    /// pointer; `None` off the model, or on another material.
    fn slid_to(&mut self, drawing: &SceneDrawing, p: &ViewPointer, off: Vec2) -> Option<Decal> {
        let hit = self.brush_hit(drawing, &p.camera, p.size, p.at - off)?;
        let triangle = hit.surface.triangles()[hit.triangle];
        let (material, _) = self.brushing.decals.layer.as_ref()?;
        if self.material_at(hit.id, triangle.slot) != *material {
            return None;
        }
        let was = &self.brushing.decals.held.as_ref()?.now;
        let from = ObjectId::from_raw(was.object);
        let (_, before) = scale_and_turn(&drawn_transform(drawing, from));
        let (scale, turn) = scale_and_turn(&hit.model);
        let normal = facing_the_view(&hit, (&p.camera, p.size), p.at - off)?;
        let across = carried(before * was.across, before * was.normal, normal);
        let back = turn.inverse();
        let moved = Decal {
            object: hit.id.get(),
            at: hit.model.inverse().transform_point3(hit.world),
            normal: (back * normal).try_normalize()?,
            across: (back * across).try_normalize()?,
            scale,
            ..was.clone()
        };
        moved.is_valid().then_some(moved)
    }

    /// The button is let go: the project gets the decal as it lies now.
    fn let_go_of_decal(&mut self, drawing: &SceneDrawing) {
        let Some(held) = self.brushing.decals.held.take() else {
            return;
        };
        let made = self.brushing.decals.made.take();
        let layer = self.brushing.decals.layer.clone();
        self.brushing.decals.let_go();
        if held.now == held.start {
            return;
        }
        let Some((material, path)) = layer else {
            return;
        };
        let Some(set) = self.document.scene().paint().set(&material) else {
            return;
        };
        let mut set = (**set).clone();
        let Some(layer) = set.layer_mut(&path) else {
            return;
        };
        let label = match held.grip {
            Grip::Move | Grip::Row => crate::text!("Move a decal"),
            Grip::Size(..) => crate::text!("Size a decal"),
            Grip::Turn => crate::text!("Turn a decal"),
        };
        layer.decal = Some(held.now.clone());
        let ready = made.filter(|(of, _)| *of == held.now).map(|(_, i)| i);
        let size = set.size;
        let ready = ready.or_else(|| self.pixels_soon(drawing, &held.now, (&material, size)));
        let to_make = ready.is_none();
        if let Some(image) = ready
            && let Some(layer) = set.layer_mut(&path)
        {
            layer.content = Content::Paint(image);
        }
        self.put_decal((&material, set), label, to_make);
    }

    /// The pixels of `decal` on `material`, `size` across, if they are there
    /// [`SOON`].
    fn pixels_soon(
        &mut self,
        drawing: &SceneDrawing,
        decal: &Decal,
        (material, size): (&str, u32),
    ) -> Option<Image> {
        let task = self.work_out(drawing, decal, (material, size))?;
        task.finished(self.brushing.trial.waits(SOON))?.ok()?
    }

    /// Starts working out the pixels of `decal`, on a thread of its own.
    fn work_out(
        &mut self,
        drawing: &SceneDrawing,
        decal: &Decal,
        (material, size): (&str, u32),
    ) -> Option<Task<Option<Image>>> {
        let id = ObjectId::from_raw(decal.object);
        let mesh = drawn_mesh(drawing, id)?;
        // (The real shape, whatever of it is shown: what goes in the project
        // never goes by what is in view.)
        let surface = match self.drawing.whole(id).is_some() {
            true => self.real_surface(drawing, id)?,
            false => self.brush_surface(id, &mesh),
        };
        let slots = self.slots_of(id, material);
        let of = decal.clone();
        Some(Task::start(move || {
            paint::decal_image(&of, &surface, &slots, size)
        }))
    }

    /// Gives the project `set` as the step `label`, its decals `to_make`
    /// again or as they are.
    fn put_decal(
        &mut self,
        (material, set): (&str, TextureSet),
        label: &'static str,
        to_make: bool,
    ) {
        let command = scene::Command::SetTextureSet {
            material: material.to_string(),
            set: Some(set),
        };
        if let Err(why) = self.document.execute_labelled(command, tr(label), None) {
            self.note = Some(crate::trf!("Couldn't change the decal: {}.", why));
            self.note_is_a_mistake();
        } else if to_make {
            let asked = &mut self.paint_layers.gradients_to_make;
            asked.push(material.to_string());
        }
    }

    /// Each frame of a drag: shows the views the decal as it is pulled, or
    /// as it was a moment ago until that is worked out.
    pub(super) fn show_held_decal(&mut self, drawing: &SceneDrawing) {
        let now = self.brushing.decals.held.as_ref().map(|h| h.now.clone());
        let layer = self.brushing.decals.layer.clone();
        let (Some(now), Some((material, path))) = (now, layer) else {
            return;
        };
        let Some(set) = self.document.scene().paint().set(&material).cloned() else {
            return;
        };
        self.take_decal_pixels(Duration::ZERO);
        let there = (self.brushing.decals.made.as_ref()).is_some_and(|(of, _)| *of == now);
        if !there
            && self.brushing.decals.work.is_none()
            && let Some(task) = self.work_out(drawing, &now, (&material, set.size))
        {
            self.brushing.decals.work = Some((now, task));
            self.take_decal_pixels(self.brushing.trial.waits(PATIENCE));
        }
        let decals = &mut self.brushing.decals;
        if decals.shown.is_none()
            && let Some((_, image)) = &decals.made
        {
            let mut set = (*set).clone();
            if let Some(layer) = set.layer_mut(&path) {
                layer.content = Content::Paint(image.clone());
            }
            decals.shown = Some((material, Arc::new(set)));
        }
        self.bakes.guides.try_out(decals.shown.as_ref(), None);
    }

    /// Takes in pixels that are worked out, waiting `patience` for them.
    fn take_decal_pixels(&mut self, patience: Duration) {
        let decals = &mut self.brushing.decals;
        let Some((_, task)) = &decals.work else {
            return;
        };
        let Some(done) = task.finished(patience) else {
            return;
        };
        if let (Some((of, _)), Ok(Some(image))) = (decals.work.take(), done) {
            decals.made = Some((of, image));
            decals.shown = None;
        }
    }

    /// Lays `picture`, read from the file `name`, on the model in the
    /// middle of the view, as a new decal.
    pub(super) fn lay_new_decal(&mut self, name: &str, picture: &Picture) {
        let view = self.viewport.view_size().unwrap_or(Vec2::splat(600.0));
        let (width, height) = picture.size();
        let fits = view.min_element() * self.setting(&DECAL_SIZE) / width.max(height) as f32;
        self.lay_decal(name, picture, (Vec2::ZERO, fits, 0.0), true);
    }

    /// Lays the picture over the views on the model where it lies, as a
    /// decal; the picture over the views is put away.
    pub(in crate::workbench) fn lay_picture_as_decal(&mut self) {
        let Some(stencil) = self.brushing.stencil.clone() else {
            return;
        };
        let at = self.attributes.projection;
        let name = self.attributes.stencil_name.clone().unwrap_or_default();
        let lies = (Vec2::from(at.offset), at.scale, at.turn);
        if self.lay_decal(&name, stencil.picture(), lies, false) {
            let projection = &mut self.attributes.projection;
            (projection.through, projection.placing) = (false, false);
            let brush = &mut self.attributes.brush.brush;
            if brush.kind == BrushKind::Projection {
                brush.kind = BrushKind::Paint;
            }
        }
    }

    /// Lays a decal of `picture` where the view shows the model at `offset`
    /// from its middle, `scale` points a pixel and turned by `turn`, on a
    /// layer of its own; a `new` one no bigger than fits its object. Whether
    /// it could be.
    fn lay_decal(
        &mut self,
        name: &str,
        picture: &Picture,
        (offset, scale, turn): (Vec2, f32, f32),
        new: bool,
    ) -> bool {
        let drawing = self.drawing.summary().drawing.clone();
        let camera = *self.viewport.camera();
        let size = self.viewport.view_size().unwrap_or(Vec2::splat(600.0));
        let spot = size * 0.5 + offset;
        // There, or as near as the model is.
        let rings = (0..6).flat_map(|ring| {
            let far = ring as f32 * size.min_element() * 0.07;
            let count = if ring == 0 { 1 } else { 12 };
            (0..count).map(move |k| {
                let way = std::f32::consts::TAU * k as f32 / count as f32;
                Vec2::from_angle(way) * far
            })
        });
        let hit = rings
            .map(|by| spot + by)
            .find_map(|at| Some((at, self.brush_hit(&drawing, &camera, size, at)?)));
        let Some((at, hit)) = hit else {
            self.note = Some(if self.brushing.preparing.busy() {
                tr(super::GETTING_READY).into()
            } else {
                tr(
                    "Nothing to lay the decal on there: turn the view so that an object with UVs \
                     is in the middle, and try again.",
                )
                .into()
            });
            return false;
        };
        let triangle = hit.surface.triangles()[hit.triangle];
        let normal = facing_the_view(&hit, (&camera, size), at).unwrap_or(-camera.forward());
        // As it lies on the screen, along the surface.
        let to = Vec2::from_angle(turn) * 8.0;
        let ray = camera.ray_through(at + to, size);
        let facing = ray.direction.dot(normal);
        let across = if facing.abs() > 0.05 {
            let far = (hit.world - ray.origin).dot(normal) / facing;
            ray.origin + ray.direction * far - hit.world
        } else {
            level(normal).0
        };
        let (own, turned) = scale_and_turn(&hit.model);
        let back = turned.inverse();
        let Some(standing) = paint::decal::Standing::at(hit.world, back * normal, back * across)
        else {
            return false;
        };
        let (width, height) = picture.size();
        let per_point = camera.world_per_pixel(hit.world, size).max(1e-6);
        let mut half = Vec2::new(width as f32, height as f32) * scale * per_point * 0.5;
        // Seen from afar, a new one still fits its object.
        if new && let Some(bounds) = drawn_mesh(&drawing, hit.id).and_then(|m| m.0.bounds()) {
            let across = ((bounds.max - bounds.min) * own).abs().max_element();
            half *= (across * FITS * 0.5 / half.max_element().max(1e-6)).min(1.0);
        }
        let decal = Decal {
            picture: picture.fitted(paint::picture::MOST_ACROSS),
            object: hit.id.get(),
            at: hit.model.inverse().transform_point3(hit.world),
            normal: standing.normal,
            across: standing.across,
            half: Decal::usable_half(half),
            scale: own,
            flat: false,
        };
        if !decal.is_valid() {
            self.note = Some(tr("The decal can't lie there.").into());
            return false;
        }
        let material = self.material_at(hit.id, triangle.slot);
        let material = self.own_for(hit.id, &material);
        let there = self.document.scene().paint().set(&material);
        let size = self.document.scene().texture().size;
        let set = there
            .map(|s| (**s).clone())
            .or_else(|| TextureSet::new(size));
        let Some(mut set) = set else {
            return false;
        };
        let above = self.paint_layers.active(&material, &set);
        let stem = std::path::Path::new(name).file_stem();
        let called = stem.map(|s| s.to_string_lossy().into_owned());
        let called = called.filter(|c| !c.trim().is_empty());
        let called: String = called
            .unwrap_or_else(|| tr("Decal").to_string())
            .chars()
            .take(paint::set::MAX_NAME)
            .collect();
        let Some(image) = Image::new(set.size) else {
            return false;
        };
        let ready = self.pixels_soon(&drawing, &decal, (&material, set.size));
        let to_make = ready.is_none();
        let mut layer = Layer::paint(called, ready.unwrap_or(image));
        layer.decal = Some(decal);
        let Some(path) = set.insert_layer(layer, above.as_deref()) else {
            self.note = Some(tr("The material has as many layers as it can hold").into());
            return false;
        };
        self.paint_layers.show_material(&material);
        self.paint_layers.choose(&material, path, false);
        self.attributes.brush.paint_on = PaintOn::Texture;
        self.put_decal((&material, set), crate::text!("Add a decal"), to_make);
        self.note = Some(
            tr(
                "Drag the decal over the model, its handles to size and turn it. Enter puts them \
                 away; choosing its layer brings them back.",
            )
            .into(),
        );
        true
    }

    /// The decal dragged, for the tests.
    #[cfg(test)]
    pub(in crate::workbench) fn held_decal(&self) -> Option<&Decal> {
        self.brushing.decals.held.as_ref().map(|h| &h.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_upright_stays_so_round_a_shape_and_nothing_jumps_over_the_top() {
        // From the front round to the right side.
        let across = carried(Vec3::X, Vec3::NEG_Y, Vec3::X);
        assert!(across.distance(Vec3::Y) < 1e-5, "{across}");
        // Turned by a little, as much there.
        let (right, down) = level(Vec3::NEG_Y);
        let turned = right * 0.8 + down * 0.6;
        let there = carried(turned, Vec3::NEG_Y, Vec3::X);
        let (right, down) = level(Vec3::X);
        assert!(there.distance(right * 0.8 + down * 0.6) < 1e-5);
        // Up onto the top: the shortest way.
        let up = carried(Vec3::X, Vec3::NEG_Y, Vec3::Z);
        assert!(up.distance(Vec3::X) < 1e-5, "{up}");
        for normal in [Vec3::Z, Vec3::NEG_Z, Vec3::new(0.6, 0.0, 0.8)] {
            let (right, down) = level(normal);
            assert!(right.is_normalized() && down.is_normalized());
            assert!(right.dot(normal).abs() < 1e-5 && right.dot(down).abs() < 1e-5);
            // Seen from outside, down is down.
            assert!(right.cross(down).dot(normal) < 0.0);
        }
    }
}
