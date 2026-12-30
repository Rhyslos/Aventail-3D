//! Straight lines from where the last stroke ended
//! ([decision 0350](../../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! Shift held shows the line to the pointer as it would be painted, and
//! Shift + click paints it; with Ctrl as well it stays level, upright or at
//! 45 degrees on the surface where it begins (in the UV Editor, on the
//! texture).
//!
//! The end is kept as a place on the model, in the object's own space, so a
//! line can go on from it after the view was turned, moved or zoomed, or the
//! object was. It goes over the surface between the two places as seen from
//! here. When it can't be painted, nothing is, and the status bar says why.

use super::board::{Board, Pointed};
use super::following::Follow;
use super::on_the_model::facing;
use super::trying::{Trial, Tried};
use super::{
    A_WAY, BrushSession, Hit, INSIDE_A_PIECE, StrokePlace, Workbench, drawn_mesh, drawn_transform,
};
use crate::PenState;
use crate::attributes::{BrushSettings, PaintOn, PaintTool};
use crate::components::ViewPointer;
use crate::drawing::SceneDrawing;
use crate::shape_handles::{Look, Mark, Sketch};
use crate::text::tr;
use crate::uv_editor::brushing::UvPointer;
use glam::{Mat4, Vec2, Vec3};
use paint::BrushKind;
use scene::ObjectId;
use std::f32::consts::FRAC_PI_4;

/// The most ends kept, for undo to go back through.
const MOST_ENDS: usize = 64;

/// How far apart, in points, the kept end and what is seen there may lie
/// and still be the same place.
const SAME_PLACE: f32 = 4.0;

/// Where a stroke ended, and how hard the pen was pressed there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum LastEnd {
    /// On an object, in its own space.
    Model {
        id: ObjectId,
        at: Vec3,
        pressure: Option<f32>,
    },
    /// In the UV Editor, on the texture.
    Flat { uv: Vec2, pressure: Option<f32> },
}

impl LastEnd {
    fn pressure(&self) -> Option<f32> {
        match self {
            Self::Model { pressure, .. } | Self::Flat { pressure, .. } => *pressure,
        }
    }
}

/// A straight line to paint: from where, to where the pointer is, and
/// whether it is locked to level, upright or 45 degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Straight {
    pub(super) from: LastEnd,
    pub(super) to: Pointed,
    pub(super) locked: bool,
    /// How hard the pen presses at its end.
    pub(super) pressure: Option<f32>,
}

/// A line a stroke is so far, in the stroke's own points.
#[derive(Debug, Clone, Copy)]
pub(super) struct Laid {
    ends: (Vec2, Vec2),
    pressure: (Option<f32>, Option<f32>),
    locked: bool,
}

/// The ways a locked line may go from `at` on the model, as the view sees
/// them, and what each is called: level, upright and at 45 degrees on the
/// surface there, which faces `normal`.
///
/// They go by the object's own axes, the two that lie most along the
/// surface: planks on a door run along it from wherever it is looked at, and
/// however it leans.
fn ways_on(
    (camera, size): (&tools::Camera, Vec2),
    model: &Mat4,
    (at, normal): (Vec3, Vec3),
) -> Vec<(Vec2, &'static str)> {
    let axes = [model.x_axis, model.y_axis, model.z_axis].map(|a| a.truncate().normalize_or_zero());
    let facing = |i: usize| axes[i].dot(normal).abs();
    // What it faces is the one least along it: up is Z, but for a side that
    // faces up or down.
    let (up, names) = if facing(2) > facing(0).max(facing(1)) {
        (axes[1], [tr("Along"), tr("Across")])
    } else {
        (axes[2], [tr("Level"), tr("Upright")])
    };
    let Some(up) = (up - normal * up.dot(normal)).try_normalize() else {
        return Vec::new();
    };
    let level = up.cross(normal);
    let Some(from) = camera.project(at, size) else {
        return Vec::new();
    };
    // A step along it, small beside how far away it is.
    let step = camera.world_per_pixel(at, size).max(1e-6) * 4.0;
    (0..8)
        .filter_map(|k| {
            let (y, x) = (k as f32 * FRAC_PI_4).sin_cos();
            let there = at + (level * x + up * y) * step;
            // (One going straight away from the eye leads nowhere on screen.)
            let way = camera.project(there, size)? - from;
            let name = match k % 4 {
                0 => names[0],
                2 => names[1],
                _ => "45°",
            };
            (way.length() > 0.05).then(|| (way.normalize(), name))
        })
        .collect()
}

/// `to`, moved onto whichever of `ways` from `from` leads there best, as far
/// along it as the pointer is, and what that one is called.
fn onto_a_way(from: Vec2, to: Vec2, ways: &[(Vec2, &'static str)]) -> (Vec2, &'static str) {
    let by = to - from;
    let best = (ways.iter()).max_by(|a, b| a.0.dot(by).total_cmp(&b.0.dot(by)));
    match best {
        Some((way, name)) if by.length() > 1e-6 => (from + *way * by.dot(*way), name),
        _ => (to, ""),
    }
}

/// `to` on the texture, moved so that the way there from `from` is level,
/// upright or at 45 degrees on it, whichever is nearest: as far along it as
/// the pointer is.
pub(super) fn locked(from: Vec2, to: Vec2) -> Vec2 {
    let by = to - from;
    if by.length() < 1e-6 {
        return to;
    }
    let turn = (by.to_angle() / FRAC_PI_4).round() * FRAC_PI_4;
    let mut way = Vec2::from_angle(turn);
    // (Level is exactly level.)
    for v in [&mut way.x, &mut way.y] {
        if v.abs() < 1e-3 {
            *v = 0.0;
        }
    }
    from + way * by.dot(way)
}

/// What a locked line's way on the texture is called.
fn way_name(by: Vec2) -> &'static str {
    match by.to_array() {
        [_, y] if y.abs() < 1e-3 => tr("Level"),
        [x, _] if x.abs() < 1e-3 => tr("Upright"),
        _ => "45°",
    }
}

impl BrushSession {
    /// Paints the line `laid`, as all there is of this stroke.
    fn lay_line(&mut self, settings: &BrushSettings, laid: Laid, tilt: Option<PenState>) {
        let ((from, to), (before, now)) = (laid.ends, laid.pressure);
        self.last = from;
        self.pressure = before;
        self.steady = before;
        let settings = self.own_settings(*settings);
        self.go_evenly(&settings, &[to], now, tilt);
        self.lay_waiting(&settings);
        self.finish(&settings, false, to - from);
        self.follow = Follow::begin(to, now);
        self.line = Some(laid);
    }

    /// Goes on through `points`, its dabs spaced so that one lies at each
    /// end: as far apart as the brush has them, give or take what makes a
    /// whole number of gaps. (Seen from the camera, dabs keep their gap.)
    pub(super) fn go_evenly(
        &mut self,
        settings: &BrushSettings,
        points: &[Vec2],
        pressure: Option<f32>,
        tilt: Option<PenState>,
    ) {
        let grows = self.own_brush(settings).growing().is_some();
        let gaps = match &self.place {
            // (Growing dabs keep their gaps: another one ends the line.)
            _ if grows => 0.0,
            StrokePlace::Flat {
                zoom, units_per_uv, ..
            } => {
                let size = self.canvases.colour.image().size() as f32;
                let mut brush = settings.brush;
                brush.radius = settings.flat_radius(*zoom, *units_per_uv, Some(size)) * zoom;
                let mut at = self.last;
                let far = points
                    .iter()
                    .map(|p| at.distance(std::mem::replace(&mut at, *p)));
                far.sum::<f32>() / brush.step()
            }
            StrokePlace::Model { .. } if settings.brush.alignment == paint::Alignment::Camera => {
                0.0
            }
            // Along the surface: gone over once to see.
            StrokePlace::Model { .. } => {
                let (last, before, steady) = (self.last, self.pressure, self.steady);
                let (scale, angle, painted) = (self.scale, self.angle, self.painted);
                let (waiting, to_give) = (self.waiting.len(), self.to_give);
                for at in points {
                    self.go_on(settings, *at, pressure, tilt);
                }
                let gaps = (self.waiting.len() - waiting) as f32 - 1.0 + self.trail.since();
                self.waiting.truncate(waiting);
                self.trail = paint::Trail::default();
                (self.last, self.pressure, self.steady) = (last, before, steady);
                (self.scale, self.angle, self.painted) = (scale, angle, painted);
                self.to_give = to_give;
                gaps
            }
        };
        let mut even = *settings;
        // (A hair less, so that the last isn't missed by a rounding.)
        if gaps.is_finite() && gaps.round() >= 1.0 {
            even.brush.spacing *= gaps / gaps.round() * 0.9999;
        }
        for at in points {
            self.go_on(&even, *at, pressure, tilt);
        }
    }

    /// The same with nothing painted yet.
    fn begin_again(&mut self) {
        self.drop_what_is_coming();
        self.canvases.colour.begin_again();
        for (_, canvas, _) in &mut self.canvases.channels {
            canvas.begin_again();
        }
        self.record.dabs.clear();
        self.waiting.clear();
        self.trail = paint::Trail::default();
        (self.order, self.flat_order) = Default::default();
        (self.gaps, self.ended) = Default::default();
        (self.since, self.step) = (None, None);
        (self.seed, self.gone, self.angle) = (0, 0.0, 0.0);
        self.painted = false;
    }
}

/// How hard a pen presses along a line: from as hard as it was at the start,
/// to as hard as it is now.
fn pressures(line: &Straight) -> (Option<f32>, Option<f32>) {
    match (line.from.pressure(), line.pressure) {
        // A mouse's line is full wide, whatever drew the stroke before it.
        (_, None) => (None, None),
        (from, now) => (from.or(now), now),
    }
}

/// Where a line from `start`, seen at `from`, ends when it is locked, and
/// what its way is called.
fn locked_on(start: &Hit, p: &ViewPointer, from: Vec2) -> (Vec2, &'static str) {
    let normal = facing(&start.surface.triangles()[start.triangle], &start.model);
    let ways = ways_on((&p.camera, p.size), &start.model, (start.world, normal));
    onto_a_way(from, p.at, &ways)
}

impl Workbench {
    /// How many steps the project has had that can be undone, whether they
    /// were forgotten since or not.
    fn steps_so_far(&self) -> usize {
        self.document.undo_steps() + self.document.forgotten_steps()
    }

    /// Where the last stroke that wasn't undone ended.
    pub(super) fn last_end(&self) -> Option<LastEnd> {
        let steps = self.steps_so_far();
        let ends = &self.brushing.last_ends;
        ends.iter().rfind(|(n, _)| *n <= steps).map(|(_, end)| *end)
    }

    /// Keeps where `session`, which just ended, did, for a line on from
    /// there.
    pub(super) fn note_end(&mut self, session: &BrushSession) {
        if !session.painted || !session.record.figures.is_empty() {
            return;
        }
        let pressure = session.steady;
        let end = match &session.place {
            StrokePlace::Model {
                id,
                slots,
                surface,
                model,
                camera,
                size,
                ..
            } => {
                let inverse = model.inverse();
                let ray = camera.ray_through(session.last, *size);
                let origin = inverse.transform_point3(ray.origin);
                let direction = inverse.transform_vector3(ray.direction);
                // Past the shape's edge: where its last dab lies on it.
                let at = match surface.hit(origin, direction) {
                    Some((far, _)) => origin + direction * far,
                    None => {
                        let last = session.record.dabs.iter().rev().find(|d| !d.mirrored);
                        let Some(last) = last else { return };
                        surface.closest(last.at, slots).map_or(last.at, |(t, w)| {
                            let [a, b, c] = surface.triangles()[t].points;
                            a * w[0] + b * w[1] + c * w[2]
                        })
                    }
                };
                LastEnd::Model {
                    id: *id,
                    at,
                    pressure,
                }
            }
            StrokePlace::Flat { zoom, .. } => LastEnd::Flat {
                uv: session.last / *zoom,
                pressure,
            },
        };
        let steps = self.steps_so_far();
        let ends = &mut self.brushing.last_ends;
        ends.retain(|(n, _)| *n < steps);
        if ends.len() >= MOST_ENDS {
            ends.remove(0);
        }
        ends.push((steps, end));
    }

    /// Opens a stroke to paint `line` with, and the line in its points; or
    /// why it can't be painted.
    fn open_line(
        &mut self,
        drawing: &SceneDrawing,
        line: &Straight,
    ) -> Result<(Trial, Laid), String> {
        match (line.from, line.to) {
            (LastEnd::Model { id, at, .. }, Pointed::View(p)) => {
                self.open_line_on(drawing, line, (id, at), p)
            }
            (LastEnd::Flat { uv, .. }, Pointed::Texture(p)) => {
                self.open_flat_line(drawing, line, uv, p)
            }
            (LastEnd::Model { .. }, _) => Err(tr(
                "The last stroke ended on the model: go on from it in the 3D view, or click \
                 without Shift to begin here.",
            )
            .into()),
            (LastEnd::Flat { .. }, _) => Err(tr(
                "The last stroke ended in the UV Editor: go on from it there, or click without \
                 Shift to begin here.",
            )
            .into()),
        }
    }

    fn open_line_on(
        &mut self,
        drawing: &SceneDrawing,
        line: &Straight,
        (id, at): (ObjectId, Vec3),
        p: ViewPointer,
    ) -> Result<(Trial, Laid), String> {
        let hidden = || {
            tr(
                "The last stroke's end can't be seen from here. Turn the view until it shows, or \
                 click without Shift to begin a new line.",
            )
            .to_string()
        };
        if drawn_mesh(drawing, id).is_none() {
            return Err(tr(
                "The last stroke's object isn't shown any more. Click without Shift to begin a \
                 new line.",
            )
            .into());
        }
        let world = drawn_transform(drawing, id).transform_point3(at);
        let from = p.camera.project(world, p.size).ok_or_else(hidden)?;
        let start = self
            .brush_hit(drawing, &p.camera, p.size, from)
            .filter(|hit| hit.id == id)
            .ok_or_else(hidden)?;
        let per_point = p.camera.world_per_pixel(world, p.size).max(1e-6);
        if start.world.distance(world) > per_point * SAME_PLACE {
            return Err(hidden());
        }
        let to = if line.locked {
            locked_on(&start, &p, from).0
        } else {
            p.at
        };
        let Some((end, _)) = self.reach(drawing, &p.camera, p.size, to) else {
            return Err(if self.brushing.preparing.busy() {
                tr(super::GETTING_READY).into()
            } else if line.locked {
                tr("The line would end off the model there.").into()
            } else {
                tr("Point at the model where the line should end.").into()
            });
        };
        let name = |id| {
            let object = self.document.scene().object(id);
            object.map(|o| o.name.clone()).unwrap_or_default()
        };
        if end.id != id {
            return Err(crate::trf!(
                "The last stroke ended on {}: a line can't go on to {}. Click without Shift to \
                 begin one there.",
                name(id),
                name(end.id)
            ));
        }
        let slot = start.surface.triangles()[start.triangle].slot;
        let material = self.material_at(id, slot);
        let rim = Vec2::splat(self.attributes.brush.brush.radius.min(p.size.max_element()));
        let reach = (from.min(to) - rim, from.max(to) + rim);
        let view = (&p.camera, p.size);
        let (place, begins) = self.place_on(drawing, start, material.clone(), view, Some(reach));
        let (session, set) = self.open_session(material, place, from, begins)?;
        let laid = Laid {
            ends: (from, to),
            pressure: pressures(line),
            locked: line.locked,
        };
        Ok((Trial { session, set }, laid))
    }

    fn open_flat_line(
        &mut self,
        drawing: &SceneDrawing,
        line: &Straight,
        from: Vec2,
        p: UvPointer,
    ) -> Result<(Trial, Laid), String> {
        let Some((id, triangle, units, away)) = self.flat_ground(drawing, from) else {
            return Err(tr(INSIDE_A_PIECE).into());
        };
        // Up is up on the screen, and down on the texture's numbers.
        let to = if line.locked {
            locked(from, p.uv)
        } else {
            p.uv
        };
        let material = self.material_at(id, triangle.slot);
        let start = UvPointer { uv: from, ..p };
        let (place, begins) =
            self.place_flat(drawing, (id, triangle), &material, (units, away), start);
        let zoom = p.zoom.max(1e-6);
        let (session, set) = self.open_session(material, place, from * zoom, begins)?;
        let laid = Laid {
            ends: (from * zoom, to * zoom),
            pressure: pressures(line),
            locked: line.locked,
        };
        Ok((Trial { session, set }, laid))
    }

    /// Paints the line from the last stroke's end to where the pointer
    /// presses, which a drag then goes on from. Without an end to go on
    /// from, a stroke begins there.
    pub(super) fn begin_line(&mut self, drawing: &SceneDrawing, to: Pointed, locked: bool) {
        self.end_stroke();
        let Some(from) = self.last_end() else {
            match to {
                Pointed::View(p) => self.begin_stroke(drawing, &p.camera, p.size, p.at),
                Pointed::Texture(p) => self.begin_flat_stroke(drawing, p),
            }
            return;
        };
        let line = Straight {
            from,
            to,
            locked,
            pressure: self.pen().map(|p| p.pressure),
        };
        let of = self.tried_of(drawing, Tried::Line(line, false));
        // What was shown, or, pressed by a pen (whose pressure nobody knew),
        // the line afresh.
        let trial = match self.take_trial(&of) {
            Some(trial) => Ok(trial),
            None => self.open_line(drawing, &line).map(|(mut trial, laid)| {
                let settings = self.attributes.brush;
                trial.session.lay_line(&settings, laid, self.pen());
                trial
            }),
        };
        match trial {
            Ok(trial) => {
                self.forget_where_to_paint();
                self.brushing.line_note = None;
                self.lay_trial(trial);
            }
            Err(why) => {
                self.brushing.trial.clear();
                self.brushing.line_refused = Some(why.clone());
                self.note = Some(why);
            }
        }
        // (Nothing painted: nor does the drag that follows.)
        self.brushing.picked_press = self.brushing.session.is_none();
    }

    /// A line under way, and the pointer still where it ended, or gone from
    /// there when it is locked: nothing more is drawn. Pressed harder there,
    /// it is laid anew as wide. Whether that was all.
    pub(super) fn holds_the_line(&mut self, at: Vec2, pressure: Option<f32>) -> bool {
        let settings = self.attributes.brush;
        let pen = self.pen();
        let Some(session) = self.brushing.session.as_mut() else {
            return false;
        };
        let Some(laid) = session.line else {
            return false;
        };
        let still = session.follow.pointer.distance(at) < A_WAY;
        if !laid.locked && !still {
            session.line = None;
            return false;
        }
        if still && pressure > laid.pressure.1 {
            let harder = Laid {
                pressure: (laid.pressure.0, pressure),
                ..laid
            };
            session.begin_again();
            session.lay_line(&settings, harder, pen);
            session.to_give = session.painted;
        }
        true
    }

    /// Shows the line a click would paint while Shift is held, and what is
    /// drawn over the view for it. Nothing when none would be.
    pub(super) fn try_line(
        &mut self,
        drawing: &SceneDrawing,
        to: Pointed,
        locked: bool,
    ) -> Option<Sketch> {
        let brush = &self.attributes.brush;
        if brush.tool != PaintTool::Brush || brush.paint_on == PaintOn::VertexColours {
            return None;
        }
        let from = self.last_end()?;
        // (A pen that isn't pressed yet: as hard as it was.)
        let pressure = match self.pen_near() {
            Some(_) => from.pressure(),
            None => None,
        };
        let line = Straight {
            from,
            to,
            locked,
            pressure,
        };
        // Clone and the seam brush can't be tried out: they settle where
        // they copy from as they begin.
        let shows = !matches!(brush.brush.kind, BrushKind::Clone | BrushKind::SeamBlend);
        let tilt = self.pen_near();
        let why = if shows {
            let settings = self.attributes.brush;
            let (what, settings) = self.brushing.trial.line(line, settings);
            let of = self.tried_of(drawing, what);
            self.try_out(of, |w| {
                let (trial, laid) = w.open_line(drawing, &line)?;
                let paint = move |session: &mut BrushSession| {
                    session.lay_line(&settings, laid, tilt);
                };
                Ok((trial, Box::new(paint)))
            })
        } else {
            self.open_line(drawing, &line).err()
        };
        let fails = why.is_some();
        self.say_of_the_line(why);
        (!fails).then(|| self.sketch_line(drawing, &line)).flatten()
    }

    /// Says why the line can't be painted, or stops saying it.
    pub(super) fn say_of_the_line(&mut self, why: Option<String>) {
        let said = std::mem::replace(&mut self.brushing.line_note, why.clone());
        if why.is_some() {
            self.note = why;
        } else if said.is_some() && self.note == said && self.brushing.line_refused != said {
            // (What a click was answered with stays.)
            self.note = None;
        }
    }

    /// What is drawn over the view for `line`: a dot where it begins, a
    /// thin line, and its way when it is locked.
    fn sketch_line(&mut self, drawing: &SceneDrawing, line: &Straight) -> Option<Sketch> {
        let mut way = "";
        let (board, from, to) = match (line.from, line.to) {
            (LastEnd::Model { id, at, .. }, Pointed::View(p)) => {
                let world = drawn_transform(drawing, id).transform_point3(at);
                let from = p.camera.project(world, p.size)?;
                let board = Board::View {
                    camera: p.camera,
                    size: p.size,
                    depth: (world - p.camera.position).dot(p.camera.forward()),
                };
                let start = line
                    .locked
                    .then(|| self.brush_hit(drawing, &p.camera, p.size, from));
                let to = match start.flatten() {
                    Some(start) => {
                        let (to, name) = locked_on(&start, &p, from);
                        way = name;
                        to
                    }
                    None => p.at,
                };
                (board, from, to)
            }
            (LastEnd::Flat { uv, .. }, Pointed::Texture(p)) => {
                let place = |uv: Vec2| Vec2::new(uv.x, 1.0 - uv.y);
                let (from, mut to) = (place(uv), place(p.uv));
                if line.locked {
                    to = locked(from, to);
                    way = way_name(to - from);
                }
                (Board::Texture, from, to)
            }
            _ => return None,
        };
        let ends = [from, to].map(|p| board.shown(p));
        Some(Sketch {
            lines: vec![(ends.to_vec(), Look::Thin)],
            spots: vec![(ends[0], Mark::Dot, false)],
            said: (!way.is_empty() && from.distance(to) > 1e-6).then(|| (ends[1], way.to_string())),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ways on a side of an object facing `normal` (in its own space),
    /// placed by `model`, and the names of the first and third.
    fn on_a_side(model: Mat4, normal: Vec3) -> (Vec<Vec2>, [&'static str; 2], ViewPointer) {
        let camera = tools::Camera::looking_at(Vec3::new(230.0, -330.0, 260.0), Vec3::ZERO);
        let size = Vec2::new(640.0, 480.0);
        let faces = model.transform_vector3(normal).normalize();
        let ways = ways_on((&camera, size), &model, (Vec3::ZERO, faces));
        let names = [ways[0].1, ways[2].1];
        let p = ViewPointer {
            camera,
            size,
            at: Vec2::ZERO,
        };
        (ways.into_iter().map(|w| w.0).collect(), names, p)
    }

    #[test]
    fn the_ways_go_by_the_object_s_axes_along_the_surface() {
        // Standing, and leaning and turned.
        let leaning = Mat4::from_rotation_z(0.5) * Mat4::from_rotation_y(0.3);
        for model in [Mat4::IDENTITY, leaning] {
            for (normal, along, names) in [
                (Vec3::NEG_Y, [Vec3::X, Vec3::Z], ["Level", "Upright"]),
                (Vec3::X, [Vec3::Y, Vec3::Z], ["Level", "Upright"]),
                (Vec3::Z, [Vec3::X, Vec3::Y], ["Along", "Across"]),
                // The top of a lid, bent a little to either side.
                (
                    Vec3::new(0.0, 0.3, 1.0),
                    [Vec3::X, Vec3::Y],
                    ["Along", "Across"],
                ),
            ] {
                let (ways, called, p) = on_a_side(model, normal);
                assert_eq!((ways.len(), called), (8, names));
                let seen = |axis: Vec3| {
                    let flat = axis - normal.normalize() * axis.dot(normal.normalize());
                    let there = model.transform_vector3(flat).normalize();
                    let at = |w: Vec3| p.camera.project(w, p.size).unwrap();
                    (at(there * 0.01) - at(Vec3::ZERO)).normalize()
                };
                for (way, axis) in [ways[0], ways[2]].into_iter().zip(along) {
                    let off = way.perp_dot(seen(axis)).abs();
                    assert!(off < 0.02, "{normal} {axis}: {off}");
                }
            }
        }
    }

    #[test]
    fn the_nearest_way_is_taken_as_far_along_as_the_pointer() {
        let ways = [(Vec2::X, "a"), (Vec2::Y, "b"), (Vec2::NEG_X, "c")];
        let from = Vec2::splat(10.0);
        let (to, name) = onto_a_way(from, from + Vec2::new(30.0, 8.0), &ways);
        assert_eq!((to, name), (Vec2::new(40.0, 10.0), "a"));
        let (to, name) = onto_a_way(from, from + Vec2::new(-5.0, 1.0), &ways);
        assert_eq!((to, name), (Vec2::new(5.0, 10.0), "c"));
        assert_eq!(onto_a_way(from, from, &ways), (from, ""));
        assert_eq!(onto_a_way(from, Vec2::ZERO, &[]), (Vec2::ZERO, ""));
    }

    #[test]
    fn a_locked_line_on_the_texture_takes_the_nearest_of_eight_ways() {
        let from = Vec2::new(100.0, 100.0);
        let to = |x: f32, y: f32| locked(from, from + Vec2::new(x, y)) - from;
        assert_eq!(to(80.0, 9.0), Vec2::new(80.0, 0.0));
        assert_eq!(to(-80.0, -30.0), Vec2::new(-80.0, 0.0));
        assert_eq!(to(-5.0, 60.0), Vec2::new(0.0, 60.0));
        let slant = to(50.0, -40.0);
        assert!((slant.x + slant.y).abs() < 1e-4 && (slant.x - 45.0).abs() < 1e-3);
        assert_eq!(to(0.0, 0.0), Vec2::ZERO);
        assert_eq!(way_name(to(80.0, 9.0)), "Level");
        assert_eq!(way_name(to(3.0, 70.0)), "Upright");
        assert_eq!(way_name(slant), "45°");
    }
}
