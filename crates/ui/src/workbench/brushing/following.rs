//! Strokes that follow the hand ([decision 0337](../../../../../docs/decisions/0337-strokes-follow-the-hand.md)):
//! the pen that strokes, the way between the places it told of, the string
//! smoothing pulls the brush by, and laying what a frame brought at once.

use super::on_the_model::{end_of, model_dabs, paint_spots, surface_dabs};
use super::{
    A_WAY, BrushSession, LAYER_GONE, NO_SEAM_UNDER_BRUSH, StrokePlace, Workbench, fill_at,
    flat_dabs, lay_flat, session_label,
};
use crate::PenState;
use crate::attributes::{BrushSettings, PaintTool};
use crate::palette::Mode;
use crate::pen::{SMOOTHING_REACH, Tablet, Way};
use crate::text::tr;
use crate::uv_editor::brushing::UvPointer;
use egui::Ui;
use glam::Vec2;
use paint::BrushKind;

/// How much of how hard a pen was pressed a dab later is left of it, in
/// telling how hard it is pressed on the whole.
const STEADY: f32 = 0.9;

/// How hard a pen is pressed on the whole, that was pressed `was` and is
/// `now`: it lifts as a stroke ends, which says nothing.
pub(in crate::workbench) fn steadied(was: Option<f32>, now: Option<f32>) -> Option<f32> {
    now.map(|p| (was.unwrap_or(p) * STEADY).max(p))
}

/// How far a growing stroke goes before its first dab, as a share of the
/// brush's radius, and in points at least and at most: less is a tap.
const TAP: (f32, f32, f32) = (0.25, 5.0, 12.0);

/// How far a stroke of `brush` goes before it has a way, in points. One that
/// grows waits a little longer: a tap, however shaky the hand, is one leaf,
/// the stroke's last.
pub(in crate::workbench) fn far_enough(brush: &paint::Brush) -> f32 {
    match brush.growing() {
        Some(_) => (brush.radius * TAP.0).clamp(TAP.1, TAP.2),
        None => A_WAY,
    }
}

impl BrushSession {
    /// `settings` as this stroke paints with them: its own colour, grain,
    /// number and form, held where its tip's picture is.
    pub(super) fn own_settings(&self, mut settings: BrushSettings) -> BrushSettings {
        settings.brush.color = self.record.color;
        settings.brush.grain = self.record.grain;
        settings.brush.seed = self.record.seed;
        settings.brush.form = self.record.form;
        settings.brush = (settings.brush).with_foot(self.canvases.colour.tip_picture().as_deref());
        settings
    }

    /// The brush of `settings` doing what this stroke does: a pen's other end
    /// erases.
    pub(super) fn own_brush(&self, settings: &BrushSettings) -> paint::Brush {
        paint::Brush {
            kind: self.kind,
            ..settings.brush
        }
    }

    /// Dabs from the stroke's last place to `at`, pressed by `pressure`
    /// there by a pen leaning as `tilt` does. On the model they wait to be
    /// laid together ([`Self::lay_waiting`]).
    pub(super) fn go_on(
        &mut self,
        settings: &BrushSettings,
        at: Vec2,
        pressure: Option<f32>,
        tilt: Option<PenState>,
    ) {
        let from = self.last;
        self.ended = false;
        self.gaps = self.gaps.of(&self.own_brush(settings));
        // Laid on the surface or the texture, dabs are spaced along it
        // (decision 0333); seen from the camera, across the screen.
        let on_the_surface = matches!(self.place, StrokePlace::Model { .. })
            && settings.tool == PaintTool::Brush
            && settings.brush.alignment != paint::Alignment::Camera;
        let over = settings.brush.turns_over();
        let (step, radius) = match &self.place {
            // Flat, the brush's size is known up front (texture widths,
            // shown `zoom` points a texture width).
            StrokePlace::Flat {
                zoom, units_per_uv, ..
            } => {
                let size = self.canvases.colour.image().size() as f32;
                let mut brush = settings.brush;
                brush.radius = settings.flat_radius(*zoom, *units_per_uv, Some(size)) * zoom;
                (brush.step(), brush.radius)
            }
            StrokePlace::Model { .. } => (
                self.step.unwrap_or(settings.brush.step()),
                settings.screen_radius(self.scale.0, self.scale.1),
            ),
        };
        let harder = std::mem::take(&mut self.press_harder);
        let before = if harder { pressure } else { self.pressure };
        let spots: Vec<(Vec2, Option<f32>)> = if on_the_surface {
            Vec::new()
        } else if harder {
            vec![(at, pressure)]
        } else {
            paint::stroke::dabs_apart((from, at), step, &mut self.since, &mut self.gaps)
                .into_iter()
                .map(|spot| {
                    // The pressure along the way, between the last and now.
                    let length = (at - from).length();
                    let t = if length > 1e-6 {
                        ((spot - from).length() / length).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let along = super::on_the_model::pressure_along(before, pressure, t);
                    (spot, along)
                })
                .collect()
        };
        self.last = at;
        self.pressure = pressure;
        self.steady = steadied(self.steady, pressure);
        // Which way the stroke goes, for tips that follow it.
        let over = if self.painted { over * radius } else { 0.0 };
        let bend = paint::Bend::new((from, at), self.angle, over);
        self.angle = bend.at(at);
        // How the pen leans, as the stroke goes on screen (up on the
        // texture is up in the UV Editor).
        let on_screen = match self.place {
            // A brush that doesn't turn lies across the view.
            _ if settings.brush.turns() == paint::Turns::Fixed => 0.0,
            StrokePlace::Model { .. } => self.angle,
            StrokePlace::Flat { .. } => -self.angle,
        };
        self.lean = tilt.map_or(Vec2::ZERO, |pen| pen.lean(on_screen));
        let painted = match (&self.place, settings.tool) {
            (_, PaintTool::Fill) => fill_at(self, settings, at),
            // Blend seams and Shapes start none (decisions 0293 and 0350).
            (_, PaintTool::Seams | PaintTool::Shapes) => false,
            (StrokePlace::Model { .. }, PaintTool::Brush) if on_the_surface => {
                let trail = harder.then(|| std::mem::take(&mut self.trail));
                let laid = surface_dabs(self, settings, (from, at), (before, pressure));
                if let Some(trail) = trail {
                    self.trail = trail;
                }
                laid
            }
            (StrokePlace::Model { .. }, PaintTool::Brush) => {
                model_dabs(self, settings, &spots, &bend)
            }
            (StrokePlace::Flat { .. }, PaintTool::Brush) => {
                flat_dabs(self, settings, &spots, &bend)
            }
        };
        self.painted |= painted;
        self.to_give |= painted;
    }

    /// Lays the dabs found on the model that wait.
    pub(super) fn lay_waiting(&mut self, settings: &BrushSettings) {
        let brush = self.own_brush(settings);
        let mut dabs = Vec::new();
        for spot in std::mem::take(&mut self.waiting) {
            self.order.found(&brush, spot, &mut dabs);
        }
        paint_spots(self, settings, &dabs);
    }

    /// The stroke ends here, as far as is known: growing dabs that wait to
    /// lie on top are laid, and, unless it is `closed`, the last one at its
    /// end, pointing the way it went (`heading` on screen for a tap, which
    /// went nowhere).
    pub(super) fn finish(&mut self, settings: &BrushSettings, closed: bool, heading: Vec2) {
        let brush = self.own_brush(settings);
        if brush.growing().is_none() || std::mem::replace(&mut self.ended, true) {
            return;
        }
        self.lay_waiting(settings);
        let any = match &self.place {
            StrokePlace::Model { .. } => {
                let last = end_of(self, settings, heading).filter(|_| !closed);
                let mut dabs = Vec::new();
                self.order.end(last, &mut dabs);
                paint_spots(self, settings, &dabs);
                !dabs.is_empty()
            }
            StrokePlace::Flat { .. } => {
                // (Up on the texture is up on screen.)
                let way = match self.painted {
                    true => self.angle,
                    false => Vec2::new(heading.x, -heading.y).to_angle(),
                };
                let last = (self.last, self.steady, way, Vec2::ZERO);
                let mut dabs = Vec::new();
                self.flat_order.end((!closed).then_some(last), &mut dabs);
                lay_flat(self, settings, &dabs);
                !dabs.is_empty()
            }
        };
        self.painted |= any;
        self.to_give |= any;
    }
}

/// Where a stroke is, and how it got there.
#[derive(Debug, Clone, Copy)]
pub(in crate::workbench) struct Follow {
    /// The way the pointer goes, bent between the places it told of.
    way: Way,
    /// Where the pointer is, and the brush on its string behind it
    /// (decision 0184).
    pub(in crate::workbench) pointer: Vec2,
    pub(in crate::workbench) brush: Vec2,
    /// The pen's pressure at the pointer (none for a mouse).
    pressure: Option<f32>,
}

impl Follow {
    pub(in crate::workbench) fn begin(at: Vec2, pressure: Option<f32>) -> Self {
        Self {
            way: Way::begin(at),
            pointer: at,
            brush: at,
            pressure,
        }
    }

    /// The places the brush goes through as the pointer goes on to `to`,
    /// pressed by `pressure` there, on a string `reach` long.
    pub(in crate::workbench) fn on(
        &mut self,
        to: Vec2,
        pressure: Option<f32>,
        reach: f32,
    ) -> Vec<(Vec2, Option<f32>)> {
        let before = std::mem::replace(&mut self.pressure, pressure);
        self.pointer = to;
        let mut out = Vec::new();
        for (at, t) in self.way.on(to) {
            if crate::pen::follow(&mut self.brush, at, reach) {
                out.push((
                    self.brush,
                    super::on_the_model::pressure_along(before, pressure, t),
                ));
            }
        }
        out
    }

    /// The rest of the way to the pointer, if the brush isn't there.
    pub(in crate::workbench) fn catch_up(&mut self) -> Option<(Vec2, Option<f32>)> {
        let behind = self.brush.distance(self.pointer) > 0.01;
        self.brush = self.pointer;
        behind.then_some((self.pointer, self.pressure))
    }
}

impl Workbench {
    /// Gives the workbench the tablet pen's state this frame, from the app
    /// (Wintab, decision 0184): `None` when no pen is near the tablet.
    pub fn set_tablet_pen(&mut self, pen: Option<PenState>) {
        self.set_tablet_readings(Vec::new(), pen);
    }

    /// Gives the workbench all the tablet told of its pen since the last
    /// frame, oldest first, and its state now ([decision 0337](../../../../../docs/decisions/0337-strokes-follow-the-hand.md)).
    pub fn set_tablet_readings(&mut self, readings: Vec<PenState>, now: Option<PenState>) {
        self.brushing.tablet = Tablet { readings, now };
        self.attributes.pen = self.pen_near();
    }

    /// The pen near the tablet, or pressing through the system's touch, to
    /// show; [`Self::pen`] is the one that strokes.
    pub(in crate::workbench) fn pen_near(&self) -> Option<PenState> {
        (self.brushing.tablet.now).or(self.brushing.touch.map(|pressure| PenState {
            pressure,
            tilt: None,
            eraser: false,
        }))
    }

    /// The pen of the stroke under way; `None` for a mouse's, wherever a
    /// pen may lie (decision 0337).
    pub(in crate::workbench) fn pen(&self) -> Option<PenState> {
        self.brushing.hand
    }

    /// Tells the views' brushes of the tablet.
    pub(in crate::workbench) fn tell_of_the_tablet(&mut self, ctx: &egui::Context) {
        // (Each reading once; the state now stays.)
        let now = self.brushing.tablet.now;
        std::mem::replace(
            &mut self.brushing.tablet,
            Tablet {
                readings: Vec::new(),
                now,
            },
        )
        .tell(ctx);
    }

    /// Paints what the pointer did since the last frame before this one's
    /// views are worked out, so it shows at once and not a picture later
    /// (decision 0337). The views are where they were last drawn.
    pub(in crate::workbench) fn paint_before_the_views(&mut self, ui: &Ui) {
        self.tell_of_the_tablet(ui.ctx());
        match self.mode {
            Mode::Paint if !self.seam_tool_on() && !self.brushing.pick_now => {
                self.viewport.read_brush_early(ui);
                self.uv_editor.read_brush_early(ui);
                let views = self.viewport.take_brush_events_so_far();
                let flat = self.uv_editor.take_brush_events_so_far();
                if views.is_empty() && flat.is_empty() {
                    return;
                }
                let drawing = self.drawing.summary().drawing.clone();
                self.carry_out_brush_events(&drawing, views, flat);
            }
            Mode::Material => {
                if let Some(paint) = self.material.paint.as_mut() {
                    paint.read_brush_early(ui);
                    self.carry_out_box_brush();
                }
            }
            _ => {}
        }
    }

    /// How long the string is that smoothing pulls the brush by, in
    /// points.
    pub(in crate::workbench) fn string(&self) -> f32 {
        let settings = &self.attributes.brush;
        if settings.smoothing_on {
            settings.smoothing.clamp(0.0, 1.0) * SMOOTHING_REACH
        } else {
            0.0
        }
    }

    /// Carries the stroke on toward `at`: the brush follows the bent way
    /// there, on its string when smoothing is on.
    pub(super) fn continue_stroke(&mut self, at: Vec2) {
        let (reach, pressure) = (self.string(), self.pen().map(|p| p.pressure));
        let fills = self.attributes.brush.tool == PaintTool::Fill;
        if fills {
            return self.stroke_to(at);
        }
        if self.holds_the_line(at, pressure) {
            return;
        }
        let Some(session) = self.brushing.session.as_mut() else {
            return;
        };
        // Standing still and pressed harder: once more there.
        if session.follow.pointer == at {
            let brush = session.follow.brush;
            if pressure > session.pressure {
                // (Growing dabs come one after another along the stroke:
                // another there would be one too many.)
                let grows = session.record.brush().growing().is_some();
                session.press_harder = session.painted && !grows;
                if grows || self.first_dab_waits(brush) {
                    self.press_first_dab(pressure);
                } else {
                    self.stroke_on(brush, pressure);
                }
            }
            return;
        }
        for (at, pressure) in session.follow.on(at, pressure, reach) {
            if !self.first_dab_waits(at) {
                self.stroke_on(at, pressure);
            }
        }
    }

    /// Carries the stroke on to the pointer when it ends: smoothing's
    /// string left it short of where the hand let go (the painter's review,
    /// B10).
    pub(super) fn catch_up(&mut self) {
        let brushes = self.attributes.brush.tool == PaintTool::Brush;
        if let Some(session) = self.brushing.session.as_mut()
            && brushes
            && let Some((at, pressure)) = session.follow.catch_up()
            && !(self.grows() && self.first_dab_waits(at))
        {
            self.stroke_on(at, pressure);
        }
        self.lay_waiting_dab();
    }

    /// Carries a UV Editor stroke on to `pointer`.
    pub(super) fn continue_flat_stroke(&mut self, pointer: UvPointer) {
        if let Some(session) = &self.brushing.session
            && let StrokePlace::Flat { zoom, .. } = session.place
        {
            self.continue_stroke(pointer.uv * zoom);
        }
    }

    /// How far the brush is from the pointer, on its string, in screen
    /// points.
    pub(super) fn pulled(&self) -> Vec2 {
        let Some(session) = self.brushing.session.as_ref() else {
            return Vec2::ZERO;
        };
        let by = session.follow.brush - session.follow.pointer;
        match session.place {
            StrokePlace::Model { .. } => by,
            // Up in the UV Editor is up on the texture.
            StrokePlace::Flat { .. } => Vec2::new(by.x, -by.y),
        }
    }

    /// Whether the stroke's first dab waits: its tip follows the stroke,
    /// which hasn't gone far enough to say which way that is (a review
    /// found every bristle stroke starting sideways).
    fn first_dab_waits(&self, at: Vec2) -> bool {
        self.brushing.session.as_ref().is_some_and(|s| {
            let brush = paint::Brush {
                radius: self.attributes.brush.brush.radius,
                ..s.record.brush()
            };
            self.attributes.brush.tool == PaintTool::Brush
                && !s.painted
                && brush.waits_for_a_way()
                && s.last.distance(at) < far_enough(&brush)
        })
    }

    /// Whether the dabs of the stroke under way grow from it.
    fn grows(&self) -> bool {
        let session = self.brushing.session.as_ref();
        session.is_some_and(|s| s.record.brush().growing().is_some())
    }

    /// Lays what is still to come of a growing stroke that ends.
    pub(super) fn finish_growing(&mut self) {
        let settings = self.attributes.brush;
        let heading = self.way_on_screen(&settings.brush);
        if let Some(session) = self.brushing.session.as_mut() {
            let heading = session.laying.let_go.unwrap_or(heading);
            session.finish(&session.own_settings(settings), false, heading);
        }
    }

    /// The dab that waits is pressed by `pressure`.
    fn press_first_dab(&mut self, pressure: Option<f32>) {
        if let Some(session) = self.brushing.session.as_mut() {
            session.pressure = pressure;
        }
    }

    /// Lays the first dab if it still waits when the stroke ends: a tap,
    /// as hard as it was pressed at most.
    fn lay_waiting_dab(&mut self) {
        let session = self.brushing.session.as_ref();
        let Some((at, pressure)) = session.map(|s| (s.last, s.pressure)) else {
            return;
        };
        // (A growing stroke's last dab is the only one of a tap.)
        if !self.grows() && self.first_dab_waits(at) {
            self.stroke_on(at, pressure);
        }
    }

    /// Carries the stroke straight on to `at`.
    pub(super) fn stroke_to(&mut self, at: Vec2) {
        let pressure = self.pen().map(|p| p.pressure);
        if let Some(session) = self.brushing.session.as_mut() {
            session.follow = Follow::begin(at, pressure);
        }
        if !self.first_dab_waits(at) {
            self.stroke_on(at, pressure);
        }
    }

    /// Dabs from the stroke's last place to `at`, the pen pressed by
    /// `pressure` there. On the model they are laid together when the
    /// frame's events are through ([`Self::give_stroke`]).
    fn stroke_on(&mut self, at: Vec2, pressure: Option<f32>) {
        let settings = self.attributes.brush;
        let pen = self.pen();
        if let Some(session) = self.brushing.session.as_mut() {
            session.go_on(&session.own_settings(settings), at, pressure, pen);
        }
    }

    /// Lays the dabs that wait and gives the layer to the document, once
    /// for all a frame brought, as far as they are there in time
    /// ([`super::laying`]).
    pub(super) fn give_stroke(&mut self) {
        self.give(false);
    }

    /// The same, waiting for all of it.
    pub(super) fn give_all(&mut self) {
        self.give(true);
    }

    fn give(&mut self, all: bool) {
        // What was away shows first, and what was found meanwhile is laid on
        // that.
        if self
            .brushing
            .session
            .as_ref()
            .is_some_and(BrushSession::is_away)
        {
            if !self.canvases_are_there(all) {
                return;
            }
            self.give_what_is_painted();
        }
        let settings = self.attributes.brush;
        let Some(session) = self.brushing.session.as_mut() else {
            return;
        };
        if !std::mem::take(&mut session.to_give) {
            return;
        }
        session.lay_waiting(&session.own_settings(settings));
        session.send_off();
        if self.canvases_are_there(all) {
            self.give_what_is_painted();
        }
    }

    /// Gives the layer as it is painted to the document.
    fn give_what_is_painted(&mut self) {
        let Some(session) = self.brushing.session.as_mut() else {
            return;
        };
        if session.kind == BrushKind::SeamBlend {
            let away = tr(NO_SEAM_UNDER_BRUSH);
            if !session.seam_under {
                self.note = Some(away.to_string());
            } else if self.note.as_deref() == Some(away) {
                self.note = None;
            }
        }
        // (A smudge that hasn't gone anywhere hasn't changed anything, nor
        // has a stroke past the paint of a layer whose see-through part is
        // locked.)
        let unchanged = !session.canvases.colour.has_changed()
            && session
                .canvases
                .channels
                .iter()
                .all(|(_, c, _)| !c.has_changed());
        if unchanged && (session.kind == BrushKind::Smudge || session.record.locked) {
            session.painted = false;
            if session.record.locked {
                self.note = Some(super::shown::nothing_painted_there().to_string());
            }
            return;
        }
        if self.note.as_deref() == Some(super::shown::nothing_painted_there()) {
            self.note = None;
        }
        let label = session_label(session);
        let now = self.document.scene().paint().set(&session.material);
        let Some(set) = session.painted_into(now, false) else {
            self.note = Some(tr(LAYER_GONE).to_string());
            self.brushing.session = None;
            return;
        };
        let command = scene::Command::SetTextureSet {
            material: session.material.clone(),
            set: Some(set),
        };
        let key = session.key;
        if let Err(why) = self.document.execute_labelled(command, label, Some(key)) {
            self.note = Some(crate::trf!("Couldn't paint: {}.", why));
            self.note_is_a_mistake();
            self.brushing.session = None;
        }
    }
}
