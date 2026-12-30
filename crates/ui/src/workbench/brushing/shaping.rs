//! The Shapes tool ([decision 0350](../../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! a rectangle, an ellipse, a polygon or a lasso is drawn over the model or
//! in the UV Editor, waits there with handles round it, shown as the paint it
//! will be, and is laid with Enter.
//!
//! A shape lies on the flat of the view it was drawn in ([`Board`]), so it
//! can be looked at from another side and still be moved, turned and sized.
//! It paints the object it lies on most, as a stroke would.

use super::board::{Board, Pointed};
use super::trying::{Painting, Trial, Tried};
use super::{BrushSession, Hit, INSIDE_A_PIECE, StrokePlace, Workbench, mirroring};
use crate::attributes::{BrushSettings, PaintOn, PaintTool, ShapeAsk, ShapeKind, ShapeLays};
use crate::drawing::SceneDrawing;
use crate::shape_handles::{Look, Mark, Sketch};
use crate::text::tr;
use crate::uv_editor::brushing::UvPointer;
use crate::viewport::BrushEvent;
use glam::Vec2;
use paint::set::FigureRecord;
use paint::{BrushKind, DepthMap, Figure, FigureKind, FigureOn, Target, View, paint_figure};
use scene::ObjectId;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How near the pointer must be to a handle, in points.
const GRAB: f32 = 9.0;

/// How far the turning handle stands from the box, in points.
const TURN_AWAY: f32 = 26.0;

/// Handles stand at least this far from the middle, in points: a small
/// shape stays free to look at and to take hold of.
const LEAST_BOX: f32 = 16.0;

/// A turn stops at every eighth of the way round when it is this near, in
/// radians.
const STOPS: f32 = 0.035;

/// How far a lasso's line may be simplified, in points.
const LASSO_OFF: f32 = 0.35;

/// How far a round outline may be off, in points.
const FINE: f32 = 0.05;

/// A shape on its flat.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OnBoard {
    pub(super) board: Board,
    pub(super) figure: Figure,
    /// Points of the view per texture width when it was drawn in the UV
    /// Editor, for the outline's brush; 1 in a view.
    zoom: f32,
}

/// A handle of the shape that waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grip {
    /// Its whole inside.
    Move,
    /// A side or a corner of its box: which way out, across and down.
    Size(i8, i8),
    /// The one above it.
    Turn,
    /// The last of the row.
    Row,
}

/// The eight that size it.
const SIZES: [(i8, i8); 8] = [
    (-1, -1),
    (1, -1),
    (1, 1),
    (-1, 1),
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
];

/// What the pointer is doing.
#[derive(Debug, Clone)]
enum Doing {
    /// Dragging a new one from here.
    Drawing { board: Board, from: Vec2, zoom: f32 },
    /// Drawing round one freehand.
    Lasso {
        board: Board,
        line: Vec<Vec2>,
        zoom: f32,
    },
    /// Moving, sizing or turning the one that waits, which was so when it
    /// was taken hold of here.
    Holding { grip: Grip, from: Vec2, was: Figure },
}

/// The shape being drawn, and the one that waits.
#[derive(Debug, Default)]
pub(in crate::workbench) struct Shaping {
    waiting: Option<OnBoard>,
    doing: Option<Doing>,
    /// The corners clicked of a polygon that isn't closed yet, and its
    /// flat.
    corners: Option<(Board, Vec<Vec2>, f32)>,
    /// What the pointer is over.
    lit: Option<Grip>,
    /// Which object and material it lay on last.
    lies_on: Option<(ObjectId, String)>,
    /// Whether its row's end was pulled where it belongs: more copies then
    /// lie closer, rather than go on past it.
    row_set: bool,
    /// The settings it was last shown with: it is laid with them when
    /// another tool is taken up.
    settings: Option<BrushSettings>,
}

impl Shaping {
    /// Whether a shape waits to be laid.
    pub(in crate::workbench) fn waits(&self) -> bool {
        self.waiting.is_some() && !matches!(self.doing, Some(Doing::Drawing { .. }))
    }

    /// Whether there is anything to lay or to drop.
    pub(in crate::workbench) fn under_way(&self) -> bool {
        self.waiting.is_some() || self.corners.is_some() || self.doing.is_some()
    }

    /// The shape that waits, for the tests.
    #[cfg(test)]
    pub(in crate::workbench) fn figure(&self) -> Option<&Figure> {
        self.waiting.as_ref().map(|w| &w.figure)
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A turn of `turn`, or the eighth of the way round it is nearly at.
fn stopped(turn: f32) -> f32 {
    let eighth = std::f32::consts::FRAC_PI_4;
    let near = (turn / eighth).round() * eighth;
    if (turn - near).abs() < STOPS {
        near
    } else {
        turn
    }
}

/// The figure through `corners`, on their own flat.
fn polygon(corners: &[Vec2]) -> Option<Figure> {
    let lo = corners.iter().copied().reduce(Vec2::min)?;
    let hi = corners.iter().copied().reduce(Vec2::max)?;
    let half = (hi - lo) * 0.5;
    if corners.len() < 3 || half.min_element() <= 0.0 || !half.is_finite() {
        return None;
    }
    let centre = (lo + hi) * 0.5;
    let inside = |c: &Vec2| ((*c - centre) / half).clamp(Vec2::NEG_ONE, Vec2::ONE);
    Some(Figure {
        kind: FigureKind::Polygon(Arc::new(corners.iter().map(inside).collect())),
        centre,
        half,
        ..Figure::default()
    })
}

/// `line` with the places left out that lie within `off` of what is left
/// (the way Douglas and Peucker do it).
fn simpler(line: &[Vec2], off: f32) -> Vec<Vec2> {
    let mut keep = vec![false; line.len()];
    let mut parts = vec![(0, line.len().saturating_sub(1))];
    while let Some((a, b)) = parts.pop() {
        if b < keep.len() {
            (keep[a], keep[b]) = (true, true);
        }
        let way = line.get(b).zip(line.get(a)).map(|(b, a)| *b - *a);
        let Some(way) = way else { continue };
        let far = |p: Vec2| {
            let t = (p - line[a]).dot(way) / way.length_squared().max(1e-12);
            p.distance(line[a] + way * t.clamp(0.0, 1.0))
        };
        let most = (a + 1..b)
            .map(|i| (i, far(line[i])))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, d)) = most
            && d > off
        {
            parts.extend([(a, i), (i, b)]);
        }
    }
    let kept = line.iter().zip(keep).filter(|(_, k)| *k);
    kept.map(|(p, _)| *p).collect()
}

impl OnBoard {
    /// A box on `board`: a picture's or a decal's, moved, turned and sized
    /// with the same handles as a shape
    /// ([decision 0353](../../../../../docs/decisions/0353-stencils-and-decals.md)).
    pub(super) fn a_box(board: Board, (centre, half): (Vec2, Vec2), turn: f32) -> Self {
        Self {
            board,
            figure: Figure {
                kind: FigureKind::Rectangle,
                centre,
                half,
                turn,
                ..Figure::default()
            },
            zoom: 1.0,
        }
    }

    /// How many points of `pointed`'s view one of its flat's units is, along
    /// the shape and down it: fewer the way its flat leans from the view.
    fn scales(&self, pointed: &Pointed) -> Vec2 {
        let f = &self.figure;
        let most = self.board.scale(f.centre, pointed);
        let at = |place: Vec2| self.board.on_screen(place, pointed);
        let along = |way: Vec2| {
            // (Three points along: a small step for its size.)
            let step = 3.0 / most;
            let to = f.centre + Vec2::from_angle(f.turn).rotate(way) * step;
            let far = at(f.centre).zip(at(to)).map(|(a, b)| a.distance(b));
            // (Seen almost from its edge, its handles don't run off.)
            far.map_or(most, |far| (far / step).clamp(most * 0.1, most))
        };
        Vec2::new(along(Vec2::X), along(Vec2::Y))
    }

    /// Where a handle is on the shape's flat, as `pointed`'s view shows it.
    fn grip_at(&self, grip: Grip, pointed: &Pointed) -> Vec2 {
        let f = &self.figure;
        let scales = self.scales(pointed);
        let half = f.half.max(LEAST_BOX / scales);
        match grip {
            Grip::Move => f.centre,
            Grip::Size(x, y) => f.place(half * Vec2::new(x.into(), y.into()), 0),
            Grip::Turn => f.place(Vec2::new(0.0, -half.y - TURN_AWAY / scales.y), 0),
            Grip::Row => f.place(Vec2::ZERO, f.copies - 1),
        }
    }

    /// The handles it has, the first one wins where two lie close.
    fn grips(&self) -> Vec<Grip> {
        let row = (self.figure.copies > 1).then_some(Grip::Row);
        row.into_iter()
            .chain([Grip::Turn])
            .chain(SIZES.map(|(x, y)| Grip::Size(x, y)))
            .collect()
    }

    /// What of it is under the pointer.
    pub(super) fn grip_under(&self, pointed: &Pointed) -> Option<Grip> {
        let at = Board::pointer_at(pointed);
        let near = |grip: &Grip| {
            let there = self.board.on_screen(self.grip_at(*grip, pointed), pointed);
            there.map_or(f32::INFINITY, |p| p.distance(at))
        };
        let grips = self.grips();
        let best = (grips.iter()).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        if near(best) <= GRAB {
            return Some(*best);
        }
        // Inside it, or inside the box of a small one.
        let place = self.board.place(pointed)?;
        let scale = self.board.scale(self.figure.centre, pointed);
        let room = Figure {
            kind: FigureKind::Rectangle,
            half: (self.figure.half).max(LEAST_BOX / self.scales(pointed)),
            ..self.figure.clone()
        };
        let tiny = [Vec2::X, Vec2::Y].map(|v| v * 1e-3 / scale);
        (room.ready().cover(place, tiny) > 0.5).then_some(Grip::Move)
    }

    /// The shape as it is with `grip`, taken hold of at `from` when it was
    /// `was`, pulled to `to`.
    pub(super) fn pulled(
        grip: Grip,
        was: &Figure,
        (from, to): (Vec2, Vec2),
        settings: &BrushSettings,
    ) -> Figure {
        let mut now = was.clone();
        let by = to - from;
        match grip {
            Grip::Move => now.centre += by,
            Grip::Row => now.step += by / (was.copies.max(2) - 1) as f32,
            Grip::Turn => {
                let angle = |p: Vec2| (p - was.centre).to_angle();
                let turn = angle(to) - angle(from);
                now.turn = stopped((was.turn + turn).rem_euclid(std::f32::consts::TAU));
                now.step = Vec2::from_angle(now.turn - was.turn).rotate(was.step);
            }
            Grip::Size(x, y) => {
                let out = Vec2::new(x.into(), y.into());
                let inside = Vec2::from_angle(-was.turn).rotate(by) * out;
                let middle = settings.shape.from_middle;
                let share = if middle { 1.0 } else { 0.5 };
                let least = was.half.max_element().max(1e-6) * 1e-3;
                let mut half = (was.half + inside * share).max(Vec2::splat(least));
                if settings.shape.even {
                    // As much bigger both ways as it was pulled.
                    let grows = half / was.half.max(Vec2::splat(least));
                    let by = match (x, y) {
                        (0, _) => grows.y,
                        (_, 0) => grows.x,
                        _ => grows.max_element(),
                    };
                    half = was.half * by;
                }
                now.half = half;
                if !middle {
                    // The other side stays where it is.
                    now.centre += Vec2::from_angle(was.turn).rotate((half - was.half) * out);
                }
            }
        }
        now
    }

    /// The place on its flat of the box dragged from `from` to `to`.
    fn dragged(from: Vec2, to: Vec2, settings: &BrushSettings) -> (Vec2, Vec2) {
        let mut by = to - from;
        if settings.shape.even {
            let side = by.abs().max_element();
            by = Vec2::new(side.copysign(by.x), side.copysign(by.y));
        }
        if settings.shape.from_middle {
            (from, by.abs())
        } else {
            (from + by * 0.5, by.abs() * 0.5)
        }
    }

    /// Places to ask what lies under it: spread evenly over what it covers.
    fn samples(&self) -> Vec<Vec2> {
        let f = &self.figure;
        let ready = f.ready();
        let tiny = [Vec2::X, Vec2::Y].map(|v| v * (f.half.max_element() * 1e-4).max(1e-9));
        let across = if f.copies > 1 { 3i32 } else { 7 };
        let mut out = Vec::new();
        // (Of a long row, some.)
        let every = f.copies.div_ceil(16).max(1);
        for copy in (0..f.copies).step_by(every as usize) {
            for y in 0..across {
                for x in 0..across {
                    let spot = Vec2::new(x as f32, y as f32) + 0.5;
                    let inside = (spot / across as f32) * 2.0 - 1.0;
                    let at = f.place(inside * f.half, copy);
                    if ready.cover(at, tiny) > 0.0 {
                        out.push(at);
                    }
                }
            }
        }
        out
    }

    /// What is drawn over the view: its edge, its box and its handles.
    pub(super) fn sketch(&self, pointed: &Pointed, lit: Option<Grip>, handles: bool) -> Sketch {
        let f = &self.figure;
        let scale = self.board.scale(f.centre, pointed);
        let mut lines: Vec<(Vec<_>, Look)> = Vec::new();
        for stretch in f.outline(0.5 / scale) {
            let points = stretch.points.iter().map(|p| self.board.shown(*p));
            match lines.last_mut() {
                Some((line, _)) if !stretch.begins => line.extend(points.skip(1)),
                _ => lines.push((points.collect(), Look::Thin)),
            }
        }
        let mut spots = Vec::new();
        if handles {
            let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1), (-1, -1)];
            let round = corners.map(|(x, y)| {
                let at = self.grip_at(Grip::Size(x, y), pointed);
                self.board.shown(at)
            });
            lines.push((round.to_vec(), Look::Box));
            let top = self.grip_at(Grip::Size(0, -1), pointed);
            let turn = self.grip_at(Grip::Turn, pointed);
            let stem = vec![self.board.shown(top), self.board.shown(turn)];
            lines.push((stem, Look::Box));
            for grip in self.grips().into_iter().rev() {
                let mark = match grip {
                    Grip::Turn => Mark::Turn,
                    Grip::Row => Mark::Row,
                    _ => Mark::Size,
                };
                let at = self.board.shown(self.grip_at(grip, pointed));
                spots.push((at, mark, lit == Some(grip)));
            }
        }
        Sketch {
            lines,
            spots,
            said: None,
        }
    }
}

/// Lays `figure` on the session's canvases and keeps it with its record.
fn fill(session: &mut BrushSession, settings: &BrushSettings, figure: &Figure) {
    let brush = paint::Brush {
        kind: session.kind,
        ..settings.brush
    };
    let lay = |session: &mut BrushSession, on: &FigureOn<'_>, figure: &Figure| {
        let ready = (&figure.ready(), figure.bounds());
        paint_figure(&mut session.canvases.colour, on, ready, &brush, brush.color);
        for (_, canvas, value) in &mut session.canvases.channels {
            paint_figure(canvas, on, ready, &brush, *value);
        }
    };
    let mut kept = Vec::new();
    match &session.place {
        StrokePlace::Model {
            slots,
            surface,
            model,
            view,
            depth,
            mirror,
            ..
        } => {
            let (slots, surface) = (slots.clone(), Arc::clone(surface));
            let model = *model;
            let other = mirror.as_ref().map(|m| (m.view, m.depth.clone()));
            let first: (View, Arc<DepthMap>) = (*view, Arc::clone(depth));
            for (view, depth) in std::iter::once(first).chain(other) {
                let target = Target {
                    surface: &surface,
                    slots: &slots,
                    model,
                    view: &view,
                    depth: Some(&*depth),
                };
                lay(session, &FigureOn::Model(target), figure);
                kept.extend(view.in_space_of(&model).map(|view| FigureRecord {
                    figure: figure.clone(),
                    view: Some(view),
                }));
            }
        }
        StrokePlace::Flat {
            targets,
            mirror,
            repeats,
            ..
        } => {
            let targets = if *repeats {
                let around = paint::flat::whole_square(paint::flat::AROUND);
                vec![(Arc::new(around), vec![0])]
            } else {
                targets.clone()
            };
            let other = mirror.then(|| flipped(figure));
            for figure in std::iter::once(figure.clone()).chain(other) {
                for (surface, slots) in &targets {
                    lay(session, &FigureOn::Texture(surface, slots), &figure);
                }
                kept.push(FigureRecord { figure, view: None });
            }
        }
    }
    session.painted |= session.canvases.colour.has_changed()
        || session
            .canvases
            .channels
            .iter()
            .any(|(_, canvas, _)| canvas.has_changed());
    session.record.figures.extend(kept);
}

/// `figure`, flat on the texture, as mirror painting lays its other side.
fn flipped(figure: &Figure) -> Figure {
    let centre = mirroring::flipped_uv(figure.centre);
    let kind = match &figure.kind {
        FigureKind::Polygon(corners) => {
            let other = corners.iter().map(|c| Vec2::new(-c.x, c.y)).collect();
            FigureKind::Polygon(Arc::new(other))
        }
        kind => kind.clone(),
    };
    Figure {
        kind,
        centre,
        turn: -figure.turn,
        step: Vec2::new(-figure.step.x, figure.step.y),
        ..figure.clone()
    }
}

/// Draws round `figure` with the brush, each stretch between two corners as
/// a line of its own, so that corners stay sharp. `to` gives a place's
/// points in the session's view.
fn draw_round(
    session: &mut BrushSession,
    settings: &BrushSettings,
    (figure, fine): (&Figure, f32),
    to: impl Fn(Vec2) -> Vec2,
) {
    let settings = BrushSettings {
        tool: PaintTool::Brush,
        ..session.own_settings(*settings)
    };
    for stretch in figure.outline(fine) {
        let mut points = stretch.points.iter().map(|p| to(*p));
        let Some(first) = points.next() else {
            continue;
        };
        // (Its way isn't eased round a corner.)
        session.last = first;
        session.trail = paint::Trail::default();
        session.since = None;
        let painted = std::mem::take(&mut session.painted);
        let points: Vec<Vec2> = points.collect();
        session.go_evenly(&settings, &points, None, None);
        session.painted |= painted;
    }
    session.lay_waiting(&settings);
    session.finish(&settings, true, Vec2::X);
}

impl BrushSession {
    /// Goes on with another record on top of what is painted, in `color`.
    fn next_record(&mut self, color: [u8; 4]) {
        self.canvases.colour.go_on_from_here();
        for (_, canvas, _) in &mut self.canvases.channels {
            canvas.go_on_from_here();
        }
        let mut next = self.record.clone();
        next.figures.clear();
        next.color = color;
        next.seed = next.seed.wrapping_add(1);
        self.finished
            .push(std::mem::replace(&mut self.record, next));
        let seed = self.record.seed;
        self.canvases.colour.set_laying(paint::Laying::Fine, seed);
        for (_, canvas, _) in &mut self.canvases.channels {
            canvas.set_laying(paint::Laying::Fine, seed);
        }
    }
}

/// Paints `figure`: filled, drawn round, or both.
fn paint_shape(
    session: &mut BrushSession,
    settings: &BrushSettings,
    (figure, fine): (&Figure, f32),
    second: [u8; 4],
    to: impl Fn(Vec2) -> Vec2,
) {
    let lays = settings.shape.lays;
    if lays.fills() {
        // Of the brush, what is filled keeps only its colour and flow.
        let brush = (
            session.record.tip,
            session.record.form,
            session.record.picture.take(),
            session.record.grain,
        );
        session.record.tip = paint::Tip::Round;
        session.record.form = paint::Form::default();
        session.record.grain = 0.0;
        let own = session.own_settings(*settings);
        fill(session, &own, figure);
        if lays == ShapeLays::Both {
            session.next_record(second);
        }
        (
            session.record.tip,
            session.record.form,
            session.record.picture,
            session.record.grain,
        ) = brush;
        if lays == ShapeLays::Filled {
            session.record.tip = paint::Tip::Round;
            session.record.form = paint::Form::default();
            session.record.picture = None;
            session.record.grain = 0.0;
        }
    }
    if lays.outlines() {
        draw_round(session, settings, (figure, fine), to);
    }
}

impl Workbench {
    /// Whether the Shapes tool is in use.
    pub(in crate::workbench) fn shapes_on(&self) -> bool {
        let brush = &self.attributes.brush;
        self.mode == crate::palette::Mode::Paint
            && brush.tool == PaintTool::Shapes
            && brush.paint_on == PaintOn::Texture
            && !self.brushing.selecting
            && self.tool == crate::transforming::Tool::Select
    }

    /// The Shapes tool's presses, drags and releases in the 3D views and the
    /// UV Editor.
    pub(super) fn carry_out_shapes(
        &mut self,
        drawing: &SceneDrawing,
        views: Vec<BrushEvent>,
        flat: Vec<BrushEvent<UvPointer>>,
    ) {
        let vertices = self.attributes.brush.paint_on == PaintOn::VertexColours;
        let views = views.into_iter().map(|e| e.at(Pointed::View));
        let flat = flat.into_iter().map(|e| e.at(Pointed::Texture));
        for event in views.chain(flat).collect::<Vec<_>>() {
            match event {
                BrushEvent::Pen(pen) => self.brushing.hand = pen,
                BrushEvent::Begin(_) | BrushEvent::Line(_) | BrushEvent::LockedLine(_)
                    if vertices =>
                {
                    self.note = Some(
                        tr(
                            "Shapes are laid on the texture: choose Texture under Paint on, in \
                             the Paint tab.",
                        )
                        .into(),
                    );
                }
                BrushEvent::Begin(p) | BrushEvent::Line(p) | BrushEvent::LockedLine(p) => {
                    self.press_shape(drawing, p);
                }
                BrushEvent::Move(p) => self.drag_shape(&p),
                BrushEvent::End => {
                    self.let_go_of_shape();
                    self.brushing.hand = None;
                }
                BrushEvent::Adjust {
                    size,
                    hardness,
                    flow,
                    turn,
                } => self.adjust_brush((size, hardness, flow, turn)),
            }
        }
    }

    /// The flat to draw on where the pointer is.
    fn board_at(&mut self, drawing: &SceneDrawing, pointed: &Pointed) -> (Board, f32) {
        match pointed {
            Pointed::View(p) => {
                let (camera, size) = (p.camera, p.size);
                let mut deep = None;
                // As deep as the model is there, or near there.
                for ring in 0..5 {
                    let far = ring as f32 * size.min_element() * 0.12;
                    for k in 0..8 {
                        let by = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * far;
                        let hit = self.brush_hit(drawing, &camera, size, p.at + by);
                        deep = deep.or(hit
                            .map(|h| (h.world - camera.position).dot(camera.forward()))
                            .filter(|d| *d > 0.0));
                        if ring == 0 || deep.is_some() {
                            break;
                        }
                    }
                }
                let depth = deep.unwrap_or(500.0);
                let board = Board::View {
                    camera,
                    size,
                    depth,
                };
                (board, 1.0)
            }
            Pointed::Texture(p) => (Board::Texture, p.zoom.max(1e-6)),
        }
    }

    fn press_shape(&mut self, drawing: &SceneDrawing, pointed: Pointed) {
        // A corner of a polygon under way.
        if let Some((board, corners, _)) = &self.brushing.shaping.corners {
            let at = Board::pointer_at(&pointed);
            let near = |c: &Vec2| {
                let there = board.on_screen(*c, &pointed);
                there.is_some_and(|p| p.distance(at) <= GRAB)
            };
            let closes = corners.len() >= 3 && corners.first().is_some_and(near);
            // (The second click of a double click closes it too.)
            let again = corners.last().is_some_and(near);
            if closes || (again && corners.len() >= 3) {
                self.close_polygon();
            } else if !again && let Some(place) = board.place(&pointed) {
                self.add_corner(place);
            }
            return;
        }
        // Taking hold of the one that waits.
        if let Some(waiting) = &self.brushing.shaping.waiting {
            if let Some(grip) = waiting.grip_under(&pointed)
                && let Some(from) = waiting.board.place(&pointed)
            {
                let was = waiting.figure.clone();
                self.brushing.shaping.doing = Some(Doing::Holding { grip, from, was });
                return;
            }
            // Beside it: it is laid, and the next begins.
            self.lay_shape(drawing);
        }
        let (board, zoom) = self.board_at(drawing, &pointed);
        let Some(from) = board.place(&pointed) else {
            return;
        };
        self.brushing.shaping.lies_on = None;
        match self.attributes.brush.shape.kind {
            ShapeKind::Rectangle | ShapeKind::Ellipse => {
                self.brushing.shaping.doing = Some(Doing::Drawing { board, from, zoom });
            }
            ShapeKind::Lasso => {
                let line = vec![from];
                self.brushing.shaping.doing = Some(Doing::Lasso { board, line, zoom });
            }
            ShapeKind::Polygon => {
                self.brushing.shaping.corners = Some((board, Vec::new(), zoom));
                self.add_corner(from);
            }
        }
    }

    fn add_corner(&mut self, place: Vec2) {
        let Some((_, corners, _)) = &mut self.brushing.shaping.corners else {
            return;
        };
        if corners.len() >= 512 {
            self.note = Some(tr("A polygon can have at most 512 corners.").into());
            return;
        }
        corners.push(place);
        self.note = Some(crate::trf!(
            "Polygon: {} {corner|corners}. Click the first again or press Enter to close it; Backspace \
             takes the last back, Esc drops it.",
            corners.len()
        ));
    }

    /// Closes the polygon whose corners are being clicked: it waits then.
    fn close_polygon(&mut self) {
        let Some((board, corners, zoom)) = self.brushing.shaping.corners.take() else {
            return;
        };
        match polygon(&corners) {
            Some(figure) => self.let_wait(OnBoard {
                board,
                figure,
                zoom,
            }),
            None => self.note = Some(tr("A polygon needs three corners at least.").into()),
        }
    }

    /// Lets `shape` wait to be laid, in the row the settings ask for.
    fn let_wait(&mut self, mut shape: OnBoard) {
        shape.figure.copies = self.attributes.brush.shape.copies;
        shape.figure.step = Self::usual_step(&shape.figure);
        self.brushing.shaping.waiting = Some(shape);
        self.brushing.shaping.row_set = false;
        self.note = Some(
            tr(
                "Drag the shape to move it, its handles to size and turn it. Enter lays it, Esc \
                 drops it.",
            )
            .into(),
        );
    }

    /// From one to the next in a new row: beside each other with a gap.
    fn usual_step(figure: &Figure) -> Vec2 {
        Vec2::from_angle(figure.turn).rotate(Vec2::X) * figure.half.x * 2.5
    }

    fn drag_shape(&mut self, pointed: &Pointed) {
        let settings = self.attributes.brush;
        let shaping = &mut self.brushing.shaping;
        match &mut shaping.doing {
            Some(Doing::Drawing { board, from, zoom }) => {
                let Some(to) = board.place(pointed) else {
                    return;
                };
                let (board, from, zoom) = (*board, *from, *zoom);
                let (centre, half) = OnBoard::dragged(from, to, &settings);
                let points = (to - from).length() * board.scale(from, pointed);
                if points <= crate::hands::CLICK_SLIP || half.min_element() <= 0.0 {
                    shaping.waiting = None;
                    return;
                }
                let kind = match settings.shape.kind {
                    ShapeKind::Ellipse => FigureKind::Ellipse,
                    _ => FigureKind::Rectangle,
                };
                let mut figure = Figure {
                    kind,
                    centre,
                    half,
                    copies: settings.shape.copies,
                    ..Figure::default()
                };
                figure.step = Self::usual_step(&figure);
                shaping.waiting = Some(OnBoard {
                    board,
                    figure,
                    zoom,
                });
            }
            Some(Doing::Lasso { board, line, .. }) => {
                if let Some(to) = board.place(pointed)
                    && line.last() != Some(&to)
                {
                    line.push(to);
                }
            }
            Some(Doing::Holding { grip, from, was }) => {
                if let Some(waiting) = &mut shaping.waiting
                    && let Some(to) = waiting.board.place(pointed)
                {
                    waiting.figure = OnBoard::pulled(*grip, was, (*from, to), &settings);
                    shaping.row_set |= *grip == Grip::Row;
                }
            }
            None => {}
        }
    }

    fn let_go_of_shape(&mut self) {
        match self.brushing.shaping.doing.take() {
            Some(Doing::Drawing { .. }) => match self.brushing.shaping.waiting.take() {
                Some(shape) => self.let_wait(shape),
                None => {
                    self.note = Some(tr("Drag to draw a shape: press, pull, let go.").into());
                }
            },
            Some(Doing::Lasso { board, line, zoom }) => {
                let off = match board {
                    Board::View { .. } => LASSO_OFF,
                    _ => LASSO_OFF / zoom,
                };
                let figure = polygon(&simpler(&line, off));
                match figure.filter(|f| f.half.min_element() > off * 4.0) {
                    Some(figure) => self.let_wait(OnBoard {
                        board,
                        figure,
                        zoom,
                    }),
                    None => {
                        self.note =
                            Some(tr("Draw round what you want to paint, then let go.").into());
                    }
                }
            }
            _ => {}
        }
    }

    /// Drops what the Shapes tool has under way: nothing is painted. Whether
    /// there was anything.
    pub(in crate::workbench) fn drop_shape(&mut self) -> bool {
        if !self.brushing.shaping.under_way() {
            return false;
        }
        self.brushing.shaping.clear();
        self.brushing.trial.clear();
        self.note = Some(tr("Shape dropped: nothing was painted.").into());
        true
    }

    /// Takes back the last corner of a polygon under way, or drops the shape
    /// that waits. Whether there was either.
    pub(in crate::workbench) fn take_back_of_shape(&mut self) -> bool {
        if let Some((_, corners, _)) = &mut self.brushing.shaping.corners
            && corners.len() > 1
        {
            corners.pop();
            let left = corners.len();
            self.note = Some(crate::trf!("Polygon: {} {corner|corners}.", left));
            return true;
        }
        self.drop_shape()
    }

    /// Enter: closes the polygon under way, or lays the shape that waits.
    pub(in crate::workbench) fn finish_shape(&mut self, drawing: &SceneDrawing) {
        if self.brushing.shaping.corners.is_some() {
            self.close_polygon();
        } else {
            self.lay_shape(drawing);
        }
    }

    /// Changes how many there are in the row, by Ctrl + wheel.
    pub(in crate::workbench) fn shape_wheel(&mut self, steps: i32) -> bool {
        if !self.shapes_on() {
            return false;
        }
        let copies = &mut self.attributes.brush.shape.copies;
        let most = paint::figure::MAX_COPIES;
        *copies = copies.saturating_add_signed(steps).clamp(1, most);
        true
    }

    /// The Paint tab's settings on the shape that waits: its corners, its
    /// edge and its row, which goes on with the same gap until its end was
    /// pulled somewhere, and then keeps its ends.
    fn settle_shape(&mut self) {
        let shape = self.attributes.brush.shape;
        let Shaping {
            waiting, row_set, ..
        } = &mut self.brushing.shaping;
        let Some(waiting) = waiting else {
            return;
        };
        let figure = &mut waiting.figure;
        match (&figure.kind, shape.kind) {
            (FigureKind::Rectangle, ShapeKind::Ellipse) => figure.kind = FigureKind::Ellipse,
            (FigureKind::Ellipse, ShapeKind::Rectangle) => figure.kind = FigureKind::Rectangle,
            _ => {}
        }
        figure.corner = shape.corner;
        figure.soft = shape.soft;
        if figure.copies != shape.copies {
            let row = figure.step * (figure.copies - 1) as f32;
            match (figure.copies, shape.copies) {
                (1, _) | (_, 1) => {
                    figure.step = Self::usual_step(figure);
                    *row_set = false;
                }
                (_, now) if *row_set => figure.step = row / (now - 1) as f32,
                _ => {}
            }
            figure.copies = shape.copies;
        }
    }

    /// What `shape` lies on most: where, and the material there. The object
    /// it lay on before wins a tie.
    fn shape_lies_on(
        &mut self,
        drawing: &SceneDrawing,
        shape: &OnBoard,
        (camera, size): (&tools::Camera, Vec2),
    ) -> Option<(Hit, String)> {
        let mut found: BTreeMap<(ObjectId, String), (usize, Vec<Hit>)> = BTreeMap::new();
        for at in shape.samples() {
            let Some(hit) = self.brush_hit(drawing, camera, size, at) else {
                continue;
            };
            let slot = hit.surface.triangles()[hit.triangle].slot;
            let material = self.material_at(hit.id, slot);
            let here = found.entry((hit.id, material)).or_default();
            here.0 += 1;
            here.1.push(hit);
        }
        let before = self.brushing.shaping.lies_on.clone();
        let (on, (_, mut hits)) = found
            .into_iter()
            .max_by_key(|(on, (count, _))| (*count, before.as_ref() == Some(on)))?;
        self.brushing.shaping.lies_on = Some(on.clone());
        // The middle one of its places.
        let middle = hits.len() / 2;
        Some((hits.swap_remove(middle), on.1))
    }

    /// Opens a stroke to paint `shape` with, and the work of it.
    fn open_shape(
        &mut self,
        drawing: &SceneDrawing,
        shape: &OnBoard,
    ) -> Result<(Trial, Painting), String> {
        let settings = self.attributes.brush;
        // Erased or on a mask, the outline is what the brush's is.
        let second = match settings.brush.kind {
            BrushKind::Paint => settings.second_color,
            _ => settings.brush.color,
        };
        let figure = shape.figure.clone();
        match shape.board {
            Board::View { camera, size, .. } => {
                let on = self.shape_lies_on(drawing, shape, (&camera, size));
                let Some((hit, material)) = on else {
                    return Err(if self.brushing.preparing.busy() {
                        tr(super::GETTING_READY).into()
                    } else {
                        tr("The shape lies beside the model: move it onto it.").into()
                    });
                };
                let start = camera.project(hit.world, size).unwrap_or(figure.centre);
                let rim = match settings.shape.lays.outlines() {
                    true => settings.brush.radius.min(size.max_element()),
                    false => 1.0,
                };
                let (lo, hi) = figure.bounds();
                let reach = Some((lo - rim, hi + rim));
                let (place, begins) =
                    self.place_on(drawing, hit, material.clone(), (&camera, size), reach);
                let (session, set) = self.open_session(material, place, start, begins)?;
                let work = move |session: &mut BrushSession| {
                    paint_shape(session, &settings, (&figure, FINE), second, |p| p);
                };
                Ok((Trial { session, set }, Box::new(work)))
            }
            Board::Texture => {
                let places = shape.samples().into_iter();
                let uv = |p: Vec2| Vec2::new(p.x, 1.0 - p.y);
                let found = places
                    .map(uv)
                    .find_map(|at| self.flat_ground(drawing, at).map(|hit| (at, hit)));
                let Some((at, (id, triangle, units, away))) = found else {
                    return Err(if self.brushing.preparing.busy() {
                        tr(super::GETTING_READY).into()
                    } else {
                        tr(INSIDE_A_PIECE).into()
                    });
                };
                let material = self.material_at(id, triangle.slot);
                let zoom = shape.zoom;
                let pointer = UvPointer { uv: at, zoom };
                let (place, begins) =
                    self.place_flat(drawing, (id, triangle), &material, (units, away), pointer);
                let (session, set) = self.open_session(material, place, at * zoom, begins)?;
                // Where its piece lies, past the square or on it.
                let shifted = Figure {
                    centre: figure.centre + Vec2::new(away.x, -away.y),
                    ..figure
                };
                let work = move |session: &mut BrushSession| {
                    // A stroke's own points there: the texture times the
                    // zoom, without the squares it is away.
                    let to = |p: Vec2| (Vec2::new(p.x, 1.0 - p.y) - away) * zoom;
                    paint_shape(session, &settings, (&shifted, FINE / zoom), second, to);
                };
                Ok((Trial { session, set }, Box::new(work)))
            }
            // (No shape is drawn on these.)
            Board::OnView | Board::World { .. } => Err(String::new()),
        }
    }

    /// Lays the shape that waits, as it is shown.
    pub(in crate::workbench) fn lay_shape(&mut self, drawing: &SceneDrawing) {
        self.settle_shape();
        let Some(shape) = self.brushing.shaping.waiting.clone() else {
            return;
        };
        // Its own texture first, if the object shares the standard material
        // (decision 0232).
        if let Board::View { camera, size, .. } = shape.board
            && let Some((hit, material)) = self.shape_lies_on(drawing, &shape, (&camera, size))
        {
            self.own_for(hit.id, &material);
        }
        let of = self.tried_of(drawing, Tried::Shape(shape.clone()));
        let trial = match self.take_trial(&of) {
            Some(trial) => Ok(trial),
            None => self.open_shape(drawing, &shape).map(|(mut trial, work)| {
                work(&mut trial.session);
                trial
            }),
        };
        match trial {
            Ok(trial) if trial.session.painted => {
                self.brushing.shaping.clear();
                self.note = None;
                self.lay_trial(trial);
                self.end_stroke();
            }
            Ok(_) => self.note = Some(super::shown::nothing_painted_there().to_string()),
            Err(why) => {
                self.note = Some(why);
                self.note_is_a_mistake();
            }
        }
    }

    /// Lays the shape that waits because another tool was taken up, or the
    /// page left: as it was shown.
    fn lay_shape_left(&mut self, drawing: &SceneDrawing) {
        let then = self.brushing.shaping.settings;
        if self.brushing.shaping.waits()
            && let Some(then) = then
        {
            let now = std::mem::replace(&mut self.attributes.brush, then);
            self.lay_shape(drawing);
            self.attributes.brush = now;
        }
        self.brushing.shaping.clear();
        self.brushing.trial.clear();
    }

    /// Each frame, before the views are worked out: shows the line or shape
    /// that isn't painted yet.
    pub(in crate::workbench) fn try_paint_out(&mut self, ui: &egui::Ui) {
        let drawing = self.drawing.summary().drawing.clone();
        let painting = self.mode == crate::palette::Mode::Paint
            && self.tool == crate::transforming::Tool::Select
            && !self.brushing.selecting
            && self.attributes.brush.paint_on == PaintOn::Texture;
        let lines = painting && self.attributes.brush.tool == PaintTool::Brush;
        self.viewport.set_locked_lines(lines);
        self.uv_editor.set_locked_lines(lines);
        let pointed = (self.viewport.pointer_now(ui).map(Pointed::View))
            .or_else(|| self.uv_editor.brush_hover().map(Pointed::Texture));
        // The box of the picture over the views, or of a decal, comes first.
        if let Some(sketch) = self.show_placing(pointed) {
            self.brushing.trial.clear();
            self.show_trial();
            self.viewport.set_sketch(Some(sketch));
            self.uv_editor.set_sketch(None);
            return;
        }
        let decal = self.show_decal_box(&drawing, pointed);
        if self.brushing.decals.holding() {
            self.brushing.trial.clear();
            self.show_held_decal(&drawing);
            self.viewport.set_sketch(decal);
            self.uv_editor.set_sketch(None);
            if self.brushing.decals.busy() {
                ui.ctx().request_repaint();
            }
            return;
        }
        let sketch;
        if self.shapes_on() {
            // (Over the UV Editor too, where Ctrl + wheel does nothing else.)
            if self.uv_editor.brush_hover().is_some() {
                self.viewport.ctrl_wheel(ui);
            }
            sketch = self.try_shape(&drawing, pointed);
        } else {
            if self.brushing.shaping.under_way() {
                self.lay_shape_left(&drawing);
            }
            let (down, keys) = ui.input(|i| (i.pointer.any_down(), i.modifiers));
            let ready = lines
                && !down
                && self.brushing.session.is_none()
                && !self.attributes.picking
                && !self.brushing.v_held;
            let shown = pointed.filter(|_| ready && keys.shift && !keys.alt);
            sketch = shown.and_then(|to| self.try_line(&drawing, to, keys.command));
            if sketch.is_none() {
                self.brushing.trial.clear();
            }
            if shown.is_none() {
                self.say_of_the_line(None);
            }
        }
        self.show_trial();
        self.attributes.shape_waits = self.brushing.shaping.waits();
        self.viewport.set_sketch(match (decal, sketch.clone()) {
            (Some(decal), Some(sketch)) => Some(decal.with(sketch)),
            (decal, sketch) => decal.or(sketch),
        });
        self.uv_editor.set_sketch(sketch);
        if self.brushing.ring.busy() | self.brushing.trial.busy() | self.laying_paint() {
            ui.ctx().request_repaint();
        }
    }

    /// Each frame, before the views are worked out: the Shapes tool's
    /// buttons, the shape that waits shown as the paint it will be, and what
    /// is drawn over the views for it.
    pub(super) fn try_shape(
        &mut self,
        drawing: &SceneDrawing,
        pointed: Option<Pointed>,
    ) -> Option<Sketch> {
        match self.attributes.shape_asked.take() {
            Some(ShapeAsk::Lay) => self.finish_shape(drawing),
            Some(ShapeAsk::Drop) => {
                self.drop_shape();
            }
            None => {}
        }
        self.settle_shape();
        self.brushing.shaping.settings = Some(self.attributes.brush);
        let shaping = &self.brushing.shaping;
        if let Some(shape) = shaping.waiting.clone() {
            let holding = match &shaping.doing {
                Some(Doing::Holding { grip, .. }) => Some(*grip),
                _ => None,
            };
            let drawn = matches!(shaping.doing, Some(Doing::Drawing { .. }));
            // (Seen from its own view when the pointer is elsewhere.)
            let from = pointed.unwrap_or(match shape.board {
                Board::View { size, .. } => Pointed::View(crate::components::ViewPointer {
                    camera: *self.viewport.camera(),
                    size,
                    at: Vec2::NEG_INFINITY,
                }),
                _ => Pointed::Texture(UvPointer {
                    uv: Vec2::NEG_INFINITY,
                    zoom: self.uv_editor.zoom_now(),
                }),
            });
            let lit = holding.or_else(|| pointed.and_then(|p| shape.grip_under(&p)));
            self.brushing.shaping.lit = lit;
            let of = self.tried_of(drawing, Tried::Shape(shape.clone()));
            let why = self.try_out(of, |w| w.open_shape(drawing, &shape));
            self.say_of_the_line(why);
            return Some(shape.sketch(&from, lit, !drawn));
        }
        self.brushing.shaping.lit = None;
        self.brushing.trial.clear();
        let shaping = &self.brushing.shaping;
        if let Some(Doing::Lasso { board, line, .. }) = &shaping.doing {
            let mut round: Vec<_> = line.iter().map(|p| board.shown(*p)).collect();
            round.extend(line.first().map(|p| board.shown(*p)));
            return Some(Sketch {
                lines: vec![(round, Look::Thin)],
                ..Sketch::default()
            });
        }
        let (board, corners, _) = shaping.corners.as_ref()?;
        let mut line: Vec<Vec2> = corners.clone();
        line.extend(pointed.and_then(|p| board.place(&p)));
        let shown = |p: &Vec2| board.shown(*p);
        let over_first = pointed.is_some_and(|p| {
            let there = corners.first().and_then(|c| board.on_screen(*c, &p));
            corners.len() >= 3 && there.is_some_and(|at| at.distance(Board::pointer_at(&p)) <= GRAB)
        });
        Some(Sketch {
            lines: vec![(line.iter().map(shown).collect(), Look::Thin)],
            spots: (corners.iter().enumerate())
                .map(|(i, c)| (shown(c), Mark::Dot, i == 0 && over_first))
                .collect(),
            said: None,
        })
    }
}
