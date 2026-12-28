//! The picture over the views ([decision 0353](../../../../../docs/decisions/0353-stencils-and-decals.md)):
//! the projection brush paints its colours, and as a stencil any other
//! brush paints through it. It is moved, turned and sized on the view
//! itself, by the handles a shape has, while **Move, turn, size** is on; the
//! brush then waits.

use super::board::{Board, Pointed};
use super::shaping::{Grip, OnBoard};
use super::{BrushKind, Workbench};
use crate::attributes::brush_rows::{PICTURE_SCALES, ProjectionSettings};
use crate::attributes::{BrushSettings, PaintOn, PaintTool, PictureFor};
use crate::components::ViewPointer;
use crate::shape_handles::Sketch;
use crate::text::tr;
use crate::uv_editor::brushing::UvPointer;
use crate::viewport::BrushEvent;
use glam::Vec2;
use paint::{Figure, Stencil, Through};
use std::sync::Arc;

/// How much of a view a picture just chosen fills at most.
const FILLS: f32 = 0.7;

/// The picture's box while it is out.
#[derive(Debug, Default)]
pub(super) struct Placing {
    /// The handle held, where it was taken hold of, and the box then.
    held: Option<(Grip, Vec2, Figure)>,
    /// What the pointer is over.
    lit: Option<Grip>,
}

/// The settings a box's handles go by: sized about its middle, and evenly
/// if so asked.
pub(super) fn from_the_middle(mut settings: BrushSettings, even: bool) -> BrushSettings {
    settings.shape.from_middle = true;
    settings.shape.even = even;
    settings
}

/// `turn` within half a turn either way.
fn half_turns(turn: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (turn + PI).rem_euclid(TAU) - PI
}

impl Workbench {
    /// Whether the brush in hand paints through the picture.
    fn is_stencil(&self) -> bool {
        let brush = &self.attributes.brush;
        self.attributes.projection.through
            && self.brushing.stencil.is_some()
            && brush.paint_on == PaintOn::Texture
            && matches!(brush.tool, PaintTool::Brush | PaintTool::Shapes)
            && brush.brush.kind != BrushKind::Projection
    }

    /// Whether the picture lies over the views now: painted, or painted
    /// through.
    pub(super) fn picture_shown(&self) -> bool {
        self.attributes.brush.brush.kind == BrushKind::Projection || self.is_stencil()
    }

    /// The picture and where it lies, where it plays a part.
    pub(super) fn picture_used(&self) -> Option<(u64, ProjectionSettings)> {
        let stencil = self.brushing.stencil.as_ref()?;
        (self.picture_shown()).then(|| (stencil.picture().key(), self.attributes.projection))
    }

    /// The picture as it lies over a view of `size`.
    pub(super) fn picture_at(&self, stencil: &Stencil, size: Vec2) -> Arc<Stencil> {
        let settings = self.attributes.projection;
        let mut placed = stencil.clone();
        placed.centre = size * 0.5 + Vec2::from(settings.offset);
        placed.scale = settings.scale.max(0.01);
        placed.turn = settings.turn;
        Arc::new(placed)
    }

    /// What strokes in a view of `size` are painted through.
    pub(super) fn through_stencil(&self, size: Vec2) -> Option<Through> {
        let stencil = self.brushing.stencil.as_ref()?;
        self.is_stencil().then(|| Through {
            stencil: self.picture_at(stencil, size),
            turned_round: self.attributes.projection.turned_round,
        })
    }

    /// Lays the picture just chosen, called `name`, over the views, in their
    /// middle, with its handles out.
    pub(super) fn lay_picture_over(&mut self, name: &str, picture_for: PictureFor) {
        let (width, height) = (self.brushing.stencil.as_ref()).map_or((1, 1), |s| s.size());
        let view = self.viewport.view_size().unwrap_or(Vec2::splat(600.0));
        let fits = view * FILLS / Vec2::new(width as f32, height as f32);
        let projection = &mut self.attributes.projection;
        *projection = ProjectionSettings {
            scale: (fits.min_element().min(1.0)).clamp(PICTURE_SCALES.0, PICTURE_SCALES.1),
            offset: [0.0, 0.0],
            turn: 0.0,
            placing: true,
            through: projection.through || picture_for == PictureFor::Stencil,
            ..*projection
        };
        let brush = &mut self.attributes.brush;
        if picture_for == PictureFor::Stencil {
            if brush.brush.kind == BrushKind::Projection {
                brush.brush.kind = BrushKind::Paint;
            }
            if !matches!(brush.tool, PaintTool::Brush | PaintTool::Shapes) {
                brush.tool = PaintTool::Brush;
            }
            brush.paint_on = PaintOn::Texture;
        } else {
            brush.brush.kind = BrushKind::Projection;
            brush.tool = PaintTool::Brush;
        }
        self.note = Some(crate::trf!(
            "{} is laid over the views: drag it into place, and press Enter to paint.",
            name
        ));
    }

    /// Whether the picture's box is out: drags move it, and nothing is
    /// painted.
    pub(super) fn placing_the_picture(&self) -> bool {
        self.attributes.projection.placing
            && self.brushing.stencil.is_some()
            && self.picture_shown()
            && !self.attributes.picking
    }

    /// The picture's box.
    fn picture_box(&self) -> Option<OnBoard> {
        let (width, height) = self.brushing.stencil.as_ref()?.size();
        let at = self.attributes.projection;
        let half = Vec2::new(width as f32, height as f32) * at.scale * 0.5;
        let place = (Vec2::from(at.offset), half);
        Some(OnBoard::a_box(Board::OnView, place, at.turn))
    }

    /// The drags of the views while the picture's box is out.
    pub(super) fn carry_out_placing(
        &mut self,
        views: Vec<BrushEvent>,
        flat: &[BrushEvent<UvPointer>],
    ) {
        for event in views {
            match event {
                BrushEvent::Begin(p) | BrushEvent::Line(p) | BrushEvent::LockedLine(p) => {
                    let pointed = Pointed::View(p);
                    let Some(shape) = self.picture_box() else {
                        return;
                    };
                    let grip = shape.grip_under(&pointed);
                    let from = shape.board.place(&pointed);
                    self.brushing.placing.held =
                        (grip.zip(from)).map(|(grip, from)| (grip, from, shape.figure));
                    if grip.is_none() {
                        self.note = Some(
                            tr(
                                "The picture is being put in place: drag it, or its handles. Enter \
                                 or Move, turn, size when it lies right, to paint again.",
                            )
                            .into(),
                        );
                    }
                }
                BrushEvent::Move(p) => self.pull_picture(&Pointed::View(p)),
                BrushEvent::End => self.brushing.placing.held = None,
                BrushEvent::Adjust {
                    size,
                    hardness,
                    flow,
                    turn,
                } => self.adjust_brush((size, hardness, flow, turn)),
                BrushEvent::Pen(_) => {}
            }
        }
        if flat.iter().any(|e| matches!(e, BrushEvent::Begin(_))) {
            self.note = Some(
                tr(
                    "In the UV Editor the picture covers the whole texture. Move it in a 3D view, \
                     or press Enter to paint.",
                )
                .into(),
            );
        }
    }

    fn pull_picture(&mut self, pointed: &Pointed) {
        let Some((grip, from, was)) = &self.brushing.placing.held else {
            return;
        };
        let Some(to) = Board::OnView.place(pointed) else {
            return;
        };
        let settings = from_the_middle(self.attributes.brush, true);
        let now = OnBoard::pulled(*grip, was, (*from, to), &settings);
        let sizes = matches!(grip, Grip::Size(..));
        let Some((width, _)) = self.brushing.stencil.as_ref().map(|s| s.size()) else {
            return;
        };
        let projection = &mut self.attributes.projection;
        projection.offset = now.centre.to_array();
        projection.turn = half_turns(now.turn);
        if sizes {
            let scale = now.half.x * 2.0 / width as f32;
            projection.scale = scale.clamp(PICTURE_SCALES.0, PICTURE_SCALES.1);
        }
    }

    /// The picture's box to draw over the views, while it is out.
    pub(super) fn show_placing(&mut self, pointed: Option<Pointed>) -> Option<Sketch> {
        let painting = self.mode == crate::palette::Mode::Paint
            && self.tool == crate::transforming::Tool::Select
            && !self.brushing.selecting;
        let shape = (painting && self.placing_the_picture())
            .then(|| self.picture_box())
            .flatten();
        let Some(shape) = shape else {
            self.brushing.placing = Placing::default();
            return None;
        };
        let held = self.brushing.placing.held.as_ref().map(|h| h.0);
        let lit = held.or_else(|| pointed.and_then(|p| shape.grip_under(&p)));
        self.brushing.placing.lit = lit;
        // (Measured from the view's middle, it is the same in all of them.)
        let from = pointed.unwrap_or(Pointed::View(ViewPointer {
            camera: *self.viewport.camera(),
            size: Vec2::ZERO,
            at: Vec2::NEG_INFINITY,
        }));
        Some(shape.sketch(&from, lit, true))
    }

    /// Whether the pointer is over a box, or holds one: the brush's circle
    /// gives way.
    pub(super) fn box_under_the_pointer(&self) -> bool {
        self.placing_the_picture() || self.brushing.decals.lit()
    }

    /// Puts the picture's box and the decal's away: the brush paints again.
    pub(super) fn put_boxes_away(&mut self) {
        if self.placing_the_picture() {
            self.attributes.projection.placing = false;
            self.brushing.placing = Placing::default();
            self.note = None;
        } else {
            self.put_decal_box_away();
        }
    }
}
