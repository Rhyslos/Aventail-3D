//! Painting on the model ([decision 0333](../../../../../docs/decisions/0333-even-strokes.md)):
//! what lies under the brush, or beside it when only its rim touches the
//! shape; the dabs of a stroke, spaced along the surface; their other side
//! when mirroring; and the brush's ring where the paint will land.

use super::super::{Workbench, mirroring};
use super::{BrushSession, Hit, StrokePlace};
use crate::attributes::{BrushSettings, PaintTool};
use crate::background::Task;
use crate::drawing::SceneDrawing;
use crate::viewport::PaintRing;
use glam::{Mat4, Vec2, Vec3};
use paint::{BrushKind, Dab, PaintSurface, Sprout, StrokeCanvas, Target, Turns, View};
use std::sync::Arc;
use std::time::Duration;

impl Workbench {
    /// What the brush reaches at `at` (screen points in a view of `size`
    /// seen by `camera`): the shape under it, or, with its middle off the
    /// shape's edge, the shape its rim still touches, with where the middle
    /// then belongs beside it (decision 0333).
    pub(super) fn reach(
        &mut self,
        drawing: &SceneDrawing,
        camera: &tools::Camera,
        size: Vec2,
        at: Vec2,
    ) -> Option<(Hit, Option<Vec3>)> {
        if let Some(hit) = self.brush_hit(drawing, camera, size, at) {
            return Some((hit, None));
        }
        let settings = self.attributes.brush;
        if settings.tool != PaintTool::Brush
            || settings.paint_on == crate::attributes::PaintOn::VertexColours
            || self.brushing.preparing.busy()
        {
            return None;
        }
        let scale = self.brushing.last_scale.unwrap_or((1.0, None));
        let radius = match self.brushing.last_scale {
            None => settings.brush.radius,
            Some(_) => settings.screen_radius(scale.0, scale.1),
        };
        let mut hits = |spot| self.brush_hit(drawing, camera, size, spot).is_some();
        let edge = paint::trail::nearest_on_screen(at, radius.min(size.length()), &mut hits)?;
        let hit = self.brush_hit(drawing, camera, size, edge)?;
        let normal = facing(&hit.surface.triangles()[hit.triangle], &hit.model);
        let seen = settings.brush.alignment == paint::Alignment::Camera;
        let middle = middle_beside((camera, size), at, (edge, hit.world), normal, seen);
        // Nearer than the brush reaches there.
        let per_point = camera.world_per_pixel(hit.world, size).max(1e-6);
        let there = settings.world_radius(per_point, scale.1);
        (middle.distance(hit.world) < there).then_some((hit, Some(middle)))
    }

    /// The brush's ring on the surface under the mouse, `radius` scene
    /// units across there (decision 0333): where the dab's paint will end,
    /// worked out as the paint is. `None` for a dab that is round on
    /// screen, and for the tools without a size.
    pub(super) fn paint_ring(
        &mut self,
        pointer: &crate::components::ViewPointer,
        hit: &Hit,
        beside: Option<Vec3>,
        (radius, texels): (f32, Option<f32>),
    ) -> Option<PaintRing> {
        let settings = &self.attributes.brush;
        let on_vertices = settings.paint_on == crate::attributes::PaintOn::VertexColours;
        let alignment = settings.brush.alignment;
        if settings.tool != PaintTool::Brush
            || alignment == paint::Alignment::Camera
            || (on_vertices && alignment != paint::Alignment::Wrap)
        {
            return None;
        }
        let slot = hit.surface.triangles()[hit.triangle].slot;
        let picture = self.attributes.tip_picture.clone();
        // How it lies under the mouse: as the mouse goes, or across the
        // view. (Vertex colours take no notice of the brush's form.)
        let mut brush = settings.brush;
        if on_vertices {
            (brush.tip, brush.form) = (paint::Tip::Round, Default::default());
        }
        let way = if brush.is_round() {
            Vec3::ZERO
        } else {
            let normal = facing(&hit.surface.triangles()[hit.triangle], &hit.model);
            let on_screen = self.way_on_screen(&brush);
            across_the_screen(
                (&pointer.camera, pointer.size),
                (pointer.at, on_screen),
                hit.world,
                normal,
            )
        };
        // The texture's size only matters for a dab laid on it.
        let size = self.texture_size().filter(|_| texels.is_some());
        let brush = brush.with_foot(picture.as_deref());
        let of = RingOf {
            surface: Arc::clone(&hit.surface),
            slots: self.slots_of(hit.id, &self.material_at(hit.id, slot)),
            model: hit.model,
            view: view_of(&pointer.camera, pointer.size),
            brush,
            picture: picture.filter(|_| brush.tip == paint::Tip::Picture),
            size: size.unwrap_or(self.document.scene().texture().size as f32) as u32,
            radius,
            way,
            middle: beside.unwrap_or(hit.world),
            at: pointer.at,
            beside: beside.is_some(),
            mirror: self
                .mirroring()
                .then(|| hit.model * settings.mirror_axis.reflection() * hit.model.inverse()),
        };
        if of.surface.triangles().len() < DENSE {
            return of.ring();
        }
        let patience = self.brushing.trial.waits(RING);
        self.brushing.ring.of(of, patience)
    }
}

/// From how many triangles on a shape the brush's ring is worked out on a
/// thread of its own: a big brush reaches so many of them that it would
/// hold every frame up.
const DENSE: usize = 20_000;

/// How long a frame waits for the ring.
const RING: Duration = Duration::from_millis(4);

/// What the brush's ring is worked out from.
#[derive(Debug, Clone)]
struct RingOf {
    surface: Arc<PaintSurface>,
    slots: Vec<u32>,
    model: Mat4,
    view: View,
    brush: paint::Brush,
    picture: Option<Arc<paint::TipPicture>>,
    /// The texture's.
    size: u32,
    radius: f32,
    way: Vec3,
    middle: Vec3,
    at: Vec2,
    beside: bool,
    /// To the other side in the world, when mirroring.
    mirror: Option<Mat4>,
}

impl RingOf {
    fn ring(&self) -> Option<PaintRing> {
        let one = |(world, way): (Vec3, Vec3), view: &View, mirrored: bool, sprout: Sprout| {
            let job = paint::DabJob {
                target: Target {
                    surface: &self.surface,
                    slots: &self.slots,
                    model: self.model,
                    view,
                    depth: None,
                },
                brush: self.brush,
                dab: Dab {
                    screen: self.at,
                    world,
                    radius: self.brush.radius,
                    world_radius: self.radius,
                    strength: 1.0,
                    angle: 0.0,
                    way,
                    seed: 0,
                    lean: Vec2::ZERO,
                    mirrored,
                    gone: 0.0,
                    sprout,
                },
                laying: paint::Laying::Fine,
            };
            // (The other side may be out of sight.)
            paint::Outline::of(&job, self.size, mirrored, self.picture.as_deref())
        };
        // One that grows shows a dab on each side it uses: how far out they
        // lean, how long they are and which way they go, from the pointer.
        let sprouts = (self.brush.growing()).map_or(&[Sprout::None][..], |grow| grow.sides());
        let outline = |place: (Vec3, Vec3), view: &View, mirrored: bool| {
            let mut all = paint::Outline::default();
            for sprout in sprouts {
                let ring = one(place, view, mirrored, *sprout);
                all.edge.extend(ring.edge);
                all.core.extend(ring.core);
            }
            all
        };
        let ring = outline((self.middle, self.way), &self.view, false);
        if ring.edge.is_empty() {
            // Too small to show on the shape.
            return None;
        }
        // The other side's, which may be out of sight (decision 0187).
        let mirrored = self.mirror.map(|world| {
            let view = mirroring::reflected_view(&self.view, world);
            let there = (
                world.transform_point3(self.middle),
                world.transform_vector3(self.way),
            );
            outline(there, &view, true).edge
        });
        Some(PaintRing {
            edge: ring.edge,
            core: ring.core,
            mirrored: mirrored.unwrap_or_default(),
            middle: self.middle,
            at: self.at,
            beside: self.beside,
        })
    }

    /// Whether `other` is the same brush on the same shape: its ring, moved
    /// to where the mouse is, will do until this one is there.
    fn is_like(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.surface, &other.surface)
            && self.model == other.model
            && self.slots == other.slots
            && self.brush == other.brush
            && self.size == other.size
            && self.mirror == other.mirror
            && self.beside == other.beside
            && self.picture.as_ref().map(Arc::as_ptr) == other.picture.as_ref().map(Arc::as_ptr)
    }

    fn is(&self, other: &Self) -> bool {
        self.is_like(other)
            && self.view == other.view
            && (self.radius, self.at) == (other.radius, other.at)
            && (self.way, self.middle) == (other.way, other.middle)
    }
}

/// The brush's ring on a dense shape, worked out away from the interface.
#[derive(Debug, Default)]
pub(super) struct Rings {
    done: Option<(RingOf, Option<PaintRing>)>,
    under_way: Option<(RingOf, Task<Option<PaintRing>>)>,
    /// Whether one was asked for this frame.
    asked: bool,
}

impl Rings {
    /// Whether one is on its way; asked once a frame. When none was wanted
    /// since, what is kept is let go of.
    pub(super) fn busy(&mut self) -> bool {
        if !std::mem::take(&mut self.asked) {
            *self = Self::default();
        }
        self.under_way.is_some()
    }

    fn collect(&mut self, patience: Duration) {
        let Some((_, task)) = &self.under_way else {
            return;
        };
        if let Some(done) = task.finished(patience) {
            let of = self.under_way.take().map(|(of, _)| of);
            // (Gone wrong: the plain circle.)
            self.done = of.map(|of| (of, done.unwrap_or_default()));
        }
    }

    /// The ring of `of`, waited for `patience` at most; the last one of the
    /// same brush there until it is done.
    fn of(&mut self, of: RingOf, patience: Duration) -> Option<PaintRing> {
        self.asked = true;
        self.collect(Duration::ZERO);
        let there = self.done.as_ref().is_some_and(|(d, _)| d.is(&of));
        if !there && self.under_way.is_none() {
            let work = of.clone();
            self.under_way = Some((of.clone(), Task::start(move || work.ring())));
            self.collect(patience);
        }
        let (_, ring) = self.done.as_ref().filter(|(d, _)| d.is_like(&of))?;
        ring.clone()
    }
}

/// Paints `jobs` on a stroke's canvas and on its realism channels'
/// canvases, each of those with its own value in place of the colour.
/// Where the dabs land is worked out once for all of them.
fn paint_all(
    canvas: &mut StrokeCanvas,
    channels: &mut [(paint::Channel, StrokeCanvas, [u8; 4])],
    jobs: &[paint::DabJob<'_>],
) {
    let size = canvas.image().size();
    let ready = paint::ReadyDabs::new(jobs, size);
    ready.paint(canvas, None);
    for (_, canvas, value) in channels.iter_mut() {
        if canvas.image().size() == size {
            ready.paint(canvas, Some(*value));
        } else {
            paint::ReadyDabs::new(jobs, canvas.image().size()).paint(canvas, Some(*value));
        }
    }
}

/// The camera as a stroke is painted through it.
pub(in crate::workbench) fn view_of(camera: &tools::Camera, size: Vec2) -> View {
    View {
        view_projection: camera.view_projection(size),
        size,
        eye: camera.position,
        forward: camera.forward(),
        flat: camera.is_flat(),
    }
}

/// The pen's pressure `t` of the way between two readings (none for a
/// mouse).
pub(super) fn pressure_along(before: Option<f32>, now: Option<f32>, t: f32) -> Option<f32> {
    match (before, now) {
        (Some(a), Some(b)) => Some(a + (b - a) * t),
        (_, b) => b,
    }
}

/// What a stroke on the model would paint under a spot of the screen.
#[derive(Debug, Clone, Copy)]
struct Under {
    /// The ray through the spot, in the shape's own space.
    origin: Vec3,
    direction: Vec3,
    /// The place it meets the shape, in its own space, and the triangle.
    local: Vec3,
    triangle: usize,
    /// The same place in the world.
    world: Vec3,
    /// How many world units a screen point spans there, and texels a
    /// world unit.
    per_point: f32,
    texels: Option<f32>,
    /// Its spot on screen, and whether it lies beside the shape there.
    spot: Vec2,
    beside: bool,
}

/// Whether nothing stands in front of what lies under the brush's middle
/// (its rim is told apart texel by texel).
fn in_sight(found: Under, depth: &paint::DepthMap, view: &View, settings: &BrushSettings) -> bool {
    settings.brush.through || found.beside || depth.visible(found.spot, view.distance(found.world))
}

/// What lies under `spot` (screen points in the stroke's view), or, off
/// the shape but within `rim` points of it, where the brush's middle
/// belongs beside it (decision 0333).
fn under(
    (surface, model, inverse): (&PaintSurface, &Mat4, &Mat4),
    (camera, size): (&tools::Camera, Vec2),
    texture: f32,
    (spot, rim): (Vec2, f32),
    seen: bool,
) -> Option<Under> {
    let cast = |spot: Vec2| {
        let ray = camera.ray_through(spot, size);
        let origin = inverse.transform_point3(ray.origin);
        let direction = inverse.transform_vector3(ray.direction);
        let (t, triangle) = surface.hit(origin, direction)?;
        Some((model.transform_point3(origin + direction * t), triangle))
    };
    let on_it = cast(spot);
    let (world, triangle) = match on_it {
        Some(found) => found,
        None => {
            let edge = paint::trail::nearest_on_screen(spot, rim, &mut |s| cast(s).is_some())?;
            let (place, triangle) = cast(edge)?;
            let facing = facing(&surface.triangles()[triangle], model);
            let line = (edge, place);
            (
                middle_beside((camera, size), spot, line, facing, seen),
                triangle,
            )
        }
    };
    Some(Under {
        beside: on_it.is_none(),
        ..at_place(
            (surface, model, inverse),
            (camera, size),
            texture,
            spot,
            world,
            triangle,
        )
    })
}

/// Which way the screen's `way` (unit length) lies on the surface at
/// `place`, seen at `spot`, facing `normal`.
fn across_the_screen(
    (camera, size): (&tools::Camera, Vec2),
    (spot, way): (Vec2, Vec2),
    place: Vec3,
    normal: Vec3,
) -> Vec3 {
    let by = facing_the_camera((camera, size), (spot, way), place);
    (by - normal * by.dot(normal)).normalize_or_zero()
}

/// Where the screen's `way` leads from `place`, seen at `spot`, staying as
/// deep as it is.
fn facing_the_camera(
    (camera, size): (&tools::Camera, Vec2),
    (spot, way): (Vec2, Vec2),
    place: Vec3,
) -> Vec3 {
    let ray = camera.ray_through(spot + way, size);
    let forward = camera.forward();
    let deep = ray.direction.dot(forward).max(1e-6);
    let beside = ray.origin + ray.direction * ((place - ray.origin).dot(forward) / deep);
    beside - place
}

/// Which way `triangle` faces in the world, placed by `model`.
pub(super) fn facing(triangle: &paint::surface::PaintTriangle, model: &Mat4) -> Vec3 {
    let turned = glam::Mat3::from_mat4(*model).inverse().transpose();
    (turned * triangle.normal).normalize_or_zero()
}

/// Where the middle of a dab with the pointer at `spot`, beside the shape,
/// belongs: `edge` and `place` are the shape's nearest spot on screen and
/// the place there, facing `normal`. As deep as that place for a dab seen
/// from the camera (`seen`), on its flat carried on for the others.
fn middle_beside(
    (camera, size): (&tools::Camera, Vec2),
    spot: Vec2,
    (edge, place): (Vec2, Vec3),
    normal: Vec3,
    seen: bool,
) -> Vec3 {
    let ray = camera.ray_through(spot, size);
    if seen {
        let forward = camera.forward();
        let deep = ray.direction.dot(forward).max(1e-6);
        return ray.origin + ray.direction * ((place - ray.origin).dot(forward) / deep);
    }
    let per_point = camera.world_per_pixel(place, size).max(1e-6);
    paint::wrap::beside(
        (ray.origin, ray.direction),
        (place, normal),
        edge.distance(spot),
        per_point,
    )
}

/// What the stroke would paint at `world`, seen at `spot`, on (or beside)
/// `triangle`.
fn at_place(
    (surface, model, inverse): (&PaintSurface, &Mat4, &Mat4),
    (camera, size): (&tools::Camera, Vec2),
    texture: f32,
    spot: Vec2,
    world: Vec3,
    triangle: usize,
) -> Under {
    let ray = camera.ray_through(spot, size);
    let of = &surface.triangles()[triangle];
    Under {
        origin: inverse.transform_point3(ray.origin),
        direction: inverse.transform_vector3(ray.direction),
        local: inverse.transform_point3(world),
        triangle,
        world,
        per_point: camera.world_per_pixel(world, size).max(1e-6),
        texels: paint::surface::texels_per_unit(of, *model, texture),
        spot,
        beside: false,
    }
}

/// Paints the stroke on the model from one place on screen to another,
/// its dabs spaced along the surface (or the texture, for dabs laid on
/// that; decision 0333), the pen's pressure going from one reading to the
/// other. Whether any dab landed.
pub(super) fn surface_dabs(
    session: &mut BrushSession,
    settings: &BrushSettings,
    line: (Vec2, Vec2),
    pressure: (Option<f32>, Option<f32>),
) -> bool {
    let StrokePlace::Model {
        surface,
        model,
        camera,
        size,
        view,
        depth,
        ..
    } = &session.place
    else {
        return false;
    };
    let inverse = model.inverse();
    let texture = session.canvas.image().size() as f32;
    let on_texture = settings.brush.alignment == paint::Alignment::Uv;
    let shape = (&**surface, model, &inverse);
    // How far the brush's rim reaches on screen, as at the last place.
    let mut last = session.scale;
    let mut find = |screen: Vec2, along: f32| {
        let pressure = pressure_along(pressure.0, pressure.1, along);
        let share = settings.size_pressure.share(pressure);
        let rim = settings.screen_radius(last.0, last.1) * share;
        let found = under(shape, (camera, *size), texture, (screen, rim), false)?;
        // Another object stands in front there (decision 0336).
        if !in_sight(found, depth, view, settings) {
            return None;
        }
        last = (found.per_point, found.texels);
        let mut brush = settings.brush;
        brush.radius = settings.screen_radius(found.per_point, found.texels) * share;
        let units = if on_texture {
            found.texels.unwrap_or(1.0)
        } else {
            1.0
        };
        Some(paint::Spot {
            screen,
            along,
            world: found.world,
            triangle: found.triangle,
            gap: brush.step() * found.per_point * units,
            way: Vec3::ZERO,
        })
    };
    // How far the brush reaches in the world, as at the stroke's last place
    // (before it has one, there is no way to turn from).
    let reach = settings.screen_radius(session.scale.0, session.scale.1) * session.scale.0;
    let over = settings.brush.turns_over() * if session.painted { reach } else { 0.0 };
    let brush = session.own_brush(settings);
    let mut trail = session.trail.steadied(over).spaced(&brush);
    let spots = if on_texture {
        let apart = paint::trail::on_the_texture(surface, *model, texture);
        trail.go(line, &mut find, &apart)
    } else {
        trail.go(line, &mut find, &paint::trail::in_the_world)
    };
    session.trail = trail;
    session.scale = last;
    let (angle, lean) = (session.angle, session.lean);
    let spots: Vec<Laid> = spots
        .into_iter()
        .map(|s| {
            let pressure = pressure_along(pressure.0, pressure.1, s.along);
            let view = (camera, *size);
            let found = at_place(shape, view, texture, s.screen, s.world, s.triangle);
            // Before it has gone anywhere, and for a brush that doesn't turn
            // with its stroke, a tip that has a way lies across the screen;
            // kept, so it is painted again the same.
            let still = settings.brush.turns() == Turns::Fixed;
            let way = if (still || s.way == Vec3::ZERO) && settings.brush.needs_a_way() {
                let normal = facing(&surface.triangles()[s.triangle], model);
                across_the_screen(view, (s.screen, Vec2::X), s.world, normal)
            } else {
                s.way
            };
            Laid {
                spot: s.screen,
                found,
                pressure,
                way,
                angle,
                lean,
            }
        })
        .collect();
    let any = !spots.is_empty();
    session.waiting.extend(spots);
    any
}

/// Finds the dabs at `spots` (screen points in the stroke's view) on the
/// model, as seen from the camera, to lay with the frame's others. Whether
/// there are any.
pub(super) fn model_dabs(
    session: &mut BrushSession,
    settings: &BrushSettings,
    spots: &[(Vec2, Option<f32>)],
    bend: &paint::Bend,
) -> bool {
    let StrokePlace::Model {
        surface,
        model,
        camera,
        size,
        view,
        depth,
        ..
    } = &session.place
    else {
        return false;
    };
    let inverse = model.inverse();
    let texture = session.canvas.image().size() as f32;
    let shape = (&**surface, model, &inverse);
    let mut last = session.scale;
    let still = settings.brush.turns() == Turns::Fixed;
    let lean = session.lean;
    // How it lies is kept, for the brushes that vary or aren't round.
    let kept = settings.brush.has_form() && settings.brush.needs_a_way();
    let mut step = session.step;
    let spots: Vec<_> = spots
        .iter()
        .filter_map(|(spot, pressure)| {
            let rim =
                settings.screen_radius(last.0, last.1) * settings.size_pressure.share(*pressure);
            let found = under(shape, (camera, *size), texture, (*spot, rim), true)
                .filter(|found| in_sight(*found, depth, view, settings))?;
            last = (found.per_point, found.texels);
            let mut brush = settings.brush;
            brush.kind = session.kind;
            brush.radius = settings.screen_radius(found.per_point, found.texels)
                * settings.size_pressure.share(*pressure);
            step = Some(brush.step());
            let angle = if still { 0.0 } else { bend.at(*spot) };
            let way = if kept {
                let along = Vec2::from_angle(angle);
                facing_the_camera((camera, *size), (*spot, along), found.world)
            } else {
                Vec3::ZERO
            };
            Some(Laid {
                spot: *spot,
                found,
                pressure: *pressure,
                way: way.normalize_or_zero(),
                angle,
                lean,
            })
        })
        .collect();
    session.scale = last;
    session.step = step;
    let any = !spots.is_empty();
    session.waiting.extend(spots);
    any
}

/// The place where the stroke of `session` ends, and the way it went there:
/// `heading` on screen for one that went nowhere. `None` where nothing is to
/// paint on.
pub(super) fn end_of(
    session: &BrushSession,
    settings: &BrushSettings,
    heading: Vec2,
) -> Option<Laid> {
    let StrokePlace::Model {
        surface,
        model,
        camera,
        size,
        view,
        depth,
        ..
    } = &session.place
    else {
        return None;
    };
    // (A pen lifts as a stroke ends: as wide as it was.)
    let pressure = session.steady;
    let spot = session.last;
    let view_at = (camera, *size);
    let seen = settings.brush.alignment == paint::Alignment::Camera;
    let rim = settings.screen_radius(session.scale.0, session.scale.1)
        * settings.size_pressure.share(pressure);
    let texture = session.canvas.image().size() as f32;
    let shape = (&**surface, model, &model.inverse());
    let found = under(shape, view_at, texture, (spot, rim), seen)
        .filter(|found| in_sight(*found, depth, view, settings))?;
    let angle = match session.painted {
        true => session.angle,
        false => heading.to_angle(),
    };
    let went = session.trail.way();
    let way = if went != Vec3::ZERO && !seen {
        went
    } else {
        let normal = facing(&surface.triangles()[found.triangle], model);
        across_the_screen(
            view_at,
            (spot, Vec2::from_angle(angle)),
            found.world,
            normal,
        )
    };
    Some(Laid {
        spot,
        found,
        pressure,
        way,
        angle,
        lean: Vec2::ZERO,
    })
}

/// A dab found on the model, to lay with the others of its frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Laid {
    /// Its place on screen, and what lies there.
    spot: Vec2,
    found: Under,
    /// The pen's pressure.
    pressure: Option<f32>,
    /// Which way the stroke goes there, along the surface and on screen.
    way: Vec3,
    angle: f32,
    /// How the pen leans, along that way and across it.
    lean: Vec2,
}

/// Paints a dab at each of `spots`, doing what is said with it.
pub(super) fn paint_spots(
    session: &mut BrushSession,
    settings: &BrushSettings,
    spots: &[(Laid, Sprout)],
) {
    let StrokePlace::Model {
        slots,
        surface,
        model,
        view,
        depth,
        mirror,
        ..
    } = &session.place
    else {
        return;
    };
    let inverse = model.inverse();
    let scale = model
        .to_scale_rotation_translation()
        .0
        .abs()
        .max_element()
        .max(1e-6);
    let mut brush = settings.brush;
    brush.kind = session.kind;
    // The frame's dabs, painted together after (decision 0188).
    let mut jobs = Vec::new();
    session.seam_under = false;
    for (laid, sprout) in spots {
        let Laid {
            spot,
            found,
            pressure,
            ..
        } = *laid;
        // What a smudge carries keeps its way up, whichever way it goes
        // (its tip's own way is told apart from that where it is laid).
        let way = match session.kind {
            BrushKind::Smudge if settings.brush.is_round() => Vec3::ZERO,
            _ => laid.way,
        };
        let per_point = found.per_point;
        let radius = settings.screen_radius(per_point, found.texels)
            * settings.size_pressure.share(pressure);
        let strength = settings.flow_pressure.share(pressure);
        brush.radius = radius;
        // The dab, then its reflection on the other side (decision 0187):
        // the reflected ray, seen by the reflected view on the same spot.
        let mut sides = vec![(found.local, view, &**depth, way, false)];
        if let Some(mirror) = mirror {
            let (o, d) = (
                mirror.reflect.transform_point3(found.origin),
                mirror.reflect.transform_vector3(found.direction),
            );
            // The brush's middle beside the shape: beside it there too.
            let across = match surface.hit(o, d) {
                Some((t, _)) => Some(o + d * t),
                None => surface
                    .hit(found.origin, found.direction)
                    .is_none()
                    .then(|| mirror.reflect.transform_point3(found.local)),
            };
            if let Some(across) = across {
                let way = model.transform_vector3(
                    (mirror.reflect).transform_vector3(inverse.transform_vector3(way)),
                );
                sides.push((across, &mirror.view, &*mirror.depth, way, true));
            }
        }
        // Both sides have one number, so tips that scatter match.
        let seed = session.seed;
        session.seed += 1;
        session.gone =
            (session.record).gone_on(session.gone, found.local, radius * per_point / scale);
        for (local, view, depth, way, mirrored) in sides {
            let world = model.transform_point3(local);
            // The seams near the dab readied first (decision 0294).
            if session.kind == BrushKind::SeamBlend {
                session.seam_under |= session
                    .canvas
                    .reach_seams(local, radius * per_point / scale);
            }
            let target = Target {
                surface,
                slots,
                model: *model,
                view,
                depth: Some(depth),
            };
            let job = paint::DabJob {
                target,
                brush,
                dab: Dab {
                    screen: spot,
                    world,
                    radius,
                    world_radius: radius * per_point,
                    strength,
                    angle: laid.angle,
                    way,
                    seed,
                    lean: laid.lean,
                    mirrored,
                    gone: session.gone,
                    sprout: *sprout,
                },
                laying: paint::Laying::Fine,
            };
            jobs.push(job);
            session.record.dabs.push(paint::DabRecord {
                at: local,
                toward: inverse
                    .transform_vector3(view.toward_camera(world))
                    .normalize_or_zero(),
                radius: radius * per_point / scale,
                strength,
                way: inverse.transform_vector3(way).normalize_or_zero(),
                mirrored,
                lean: laid.lean,
                sprout: *sprout,
            });
        }
    }
    paint_all(&mut session.canvas, &mut session.channels, &jobs);
}
