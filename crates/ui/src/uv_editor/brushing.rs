//! The paint brush in the UV Editor ([decision 0180](../../../../docs/decisions/0180-painting-in-the-uv-editor.md)):
//! in Paint mode the editor takes the same brush as the 3D view, with the
//! same controls (a left drag paints, Ctrl + right drag changes the size
//! and hardness, Ctrl + left drag the flow or its angle). Its strokes go to the
//! workbench as places on the texture; the workbench paints them flat.

use super::UvEditor;
use crate::viewport::{BrushCapture, BrushEvent};
use egui::{Pos2, Rect, Response, Ui};
use glam::Vec2;

/// Where the mouse was in the UV Editor, for a brush stroke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct UvPointer {
    /// The place on the texture (0 to 1 across, V up).
    pub(crate) uv: Vec2,
    /// Screen points per texture width, so the brush's size on screen
    /// can be turned into a size on the texture.
    pub(crate) zoom: f32,
}

/// The brush's state in the UV Editor.
#[derive(Debug, Clone, Default)]
pub(super) struct UvBrush {
    /// The brush's radius in points and its hardness, in Paint mode.
    pub(super) shown: Option<(f32, f32)>,
    pub(super) capture: BrushCapture,
    pub(super) events: Vec<BrushEvent<UvPointer>>,
    /// The place on the texture under the mouse, last frame.
    pub(super) hover: Option<Vec2>,
    /// The editor as last drawn, for the brush to be read before it is
    /// drawn again, and whether it was this frame (decision 0337).
    pub(super) body: Option<(egui::Id, Rect)>,
    pub(super) read_early: bool,
    /// The picture strokes go through here, over the texture square
    /// ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)).
    pub(super) stencil: Option<(egui::TextureId, f32)>,
    /// A line or shape that isn't painted yet (decision 0350).
    pub(super) sketch: Option<crate::shape_handles::Sketch>,
}

impl UvEditor {
    /// Shows the paint brush (Paint mode) with `radius` points and
    /// `hardness`, or hides it.
    pub(crate) fn set_paint_brush(&mut self, brush: Option<(f32, f32)>) {
        self.brush.shown = brush;
        if brush.is_none() {
            self.brush.hover = None;
        }
    }

    /// The brush's events since last asked.
    pub(crate) fn take_brush_events(&mut self) -> Vec<BrushEvent<UvPointer>> {
        self.brush.read_early = false;
        self.take_brush_events_so_far()
    }

    /// The brush's events read so far this frame.
    pub(crate) fn take_brush_events_so_far(&mut self) -> Vec<BrushEvent<UvPointer>> {
        std::mem::take(&mut self.brush.events)
    }

    /// Reads the brush in the editor as it was last drawn, before it is
    /// drawn again, so that what it paints shows at once.
    pub(crate) fn read_brush_early(&mut self, ui: &Ui) {
        let Some((id, rect)) = self.brush.body.take() else {
            return;
        };
        if let Some(response) = ui.ctx().read_response(id) {
            self.use_brush(ui, &response, rect);
            self.brush.read_early = true;
        }
    }

    /// The brush's shape, if it isn't round, and how far it is turned
    /// (decision 0349).
    pub(crate) fn set_brush_shape(
        &mut self,
        shape: Option<crate::viewport::BrushShape>,
        angle: f32,
    ) {
        self.brush.capture.set_shape(shape, angle);
    }

    /// How many points a texture width is shown across.
    pub(crate) fn zoom_now(&self) -> f32 {
        self.zoom
    }

    /// Whether a Ctrl + drag is changing the brush.
    pub(crate) fn adjusting_brush(&self) -> bool {
        self.brush.capture.adjusting()
    }

    /// Draws the brush this far from the pointer, in points: smoothing
    /// pulls it along behind.
    pub(crate) fn set_brush_pulled(&mut self, pulled: Vec2) {
        self.brush
            .capture
            .set_pulled(egui::vec2(pulled.x, pulled.y));
    }

    /// The place on the texture under the mouse while painting, if the
    /// mouse is over the editor.
    pub(crate) fn brush_hover(&self) -> Option<UvPointer> {
        self.brush.hover.map(|uv| UvPointer {
            uv,
            zoom: self.zoom,
        })
    }

    /// Whether a Ctrl + drag is about to change the brush or is changing
    /// it (the editor mustn't take it for moving the view).
    pub(super) fn brush_wants(&self, ui: &Ui, response: &Response) -> bool {
        self.brush.shown.is_some()
            && (self.brush.capture.adjusting() || self.brush.capture.wants(ui, response))
    }

    /// Turns the mouse into brush events, in Paint mode.
    pub(super) fn use_brush(&mut self, ui: &Ui, response: &Response, rect: Rect) {
        if self.brush.shown.is_none() {
            self.brush.hover = None;
            return;
        }
        let (centre, zoom) = (self.centre, self.zoom);
        let to_uv = move |at: Pos2| {
            let c = rect.center();
            Vec2::new(
                centre.x + (at.x - c.x) / zoom,
                centre.y - (at.y - c.y) / zoom,
            )
        };
        self.brush.hover = response.hover_pos().map(to_uv);
        self.brush.body = Some((response.id, rect));
        if (self.drag.is_none() || self.brush.capture.adjusting()) && !self.brush.read_early {
            self.brush.capture.capture(
                ui,
                response,
                |at| UvPointer {
                    uv: to_uv(at),
                    zoom,
                },
                &mut self.brush.events,
            );
        }
    }

    /// Lays a picture over the texture square, as strongly as the number
    /// says (0 to 1), or takes it away.
    pub(crate) fn set_stencil(&mut self, stencil: Option<(egui::TextureId, f32)>) {
        self.brush.stencil = stencil;
    }

    /// Draws `sketch` over the texture, or nothing (decision 0350).
    pub(crate) fn set_sketch(&mut self, sketch: Option<crate::shape_handles::Sketch>) {
        self.brush.sketch = sketch;
    }

    /// Whether Ctrl + Shift + press paints a locked line.
    pub(crate) fn set_locked_lines(&mut self, on: bool) {
        self.brush.capture.set_locked_lines(on);
    }

    /// The line or shape drawn over the texture.
    #[cfg(test)]
    pub(crate) fn sketch(&self) -> Option<&crate::shape_handles::Sketch> {
        self.brush.sketch.as_ref()
    }

    /// Draws the brush's circle under the mouse, in Paint mode.
    pub(super) fn paint_brush(&self, ui: &Ui, rect: Rect, response: &Response) {
        if let Some((texture, shown)) = self.brush.stencil {
            let square = [Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)];
            let [from, to] = square.map(|uv| self.to_screen(rect, uv));
            let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            let colour = egui::Color32::WHITE.gamma_multiply(shown.clamp(0.0, 1.0));
            let square = Rect::from_min_max(from, to);
            ui.painter_at(rect).image(texture, square, whole, colour);
        }
        if let Some((radius, hardness)) = self.brush.shown
            && self.drag.is_none()
        {
            self.brush
                .capture
                .paint(ui, rect, response.hover_pos(), radius, hardness);
        }
        if let Some(sketch) = &self.brush.sketch {
            sketch.paint(ui.painter(), rect, |place| match place {
                crate::shape_handles::Shown::Uv(uv) => Some(self.to_screen(rect, uv)),
                _ => None,
            });
        }
    }
}
