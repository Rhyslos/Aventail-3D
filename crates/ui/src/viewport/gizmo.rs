//! The move, rotate and scale gizmo in a view: drawing it, lighting the
//! handle under the mouse, and turning a left drag on a handle into
//! [`GizmoEvent`]s for the workbench ([decision 0030](../../../../docs/decisions/0030-transform-gizmos.md)).
//!
//! A press on a handle belongs to the gizmo: it neither selects nor (if
//! the mouse doesn't move) does anything. A press anywhere else selects,
//! as with the Select tool. While dragging, Shift makes the drag ten times
//! finer and a right click cancels it (Esc too, handled by the panel).

use super::View;
use crate::components::ViewPointer;
use crate::marks::{self, Marks};
use crate::theme::tint;
use egui::{Color32, PointerButton, Pos2, Rect, Response, Stroke, Ui, pos2};
use glam::Vec2;
use tools::gizmo::Shape;
use tools::{Change, Drag, Gizmo, Handle};

/// The colour of the handle under the mouse or being dragged.
const HIGHLIGHT: Color32 = Color32::from_rgb(0xff, 0xd8, 0x5a);
/// The colour of handles that belong to no one axis.
const NEUTRAL: Color32 = Color32::from_rgb(0xd8, 0xd8, 0xd8);
/// Line widths, in points.
const WIDTH: f32 = 2.0;
const WIDTH_HIGHLIGHT: f32 = 3.0;
/// The arrowhead's length and half width, in points.
const ARROW_LENGTH: f32 = 12.0;
const ARROW_HALF_WIDTH: f32 = 5.0;

/// Something done with the gizmo in a view, for the workbench.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum GizmoEvent {
    /// A drag of `handle` began; `slide` when Shift and Alt were held
    /// (Shift + Alt + drag on the Move gizmo slides points along their
    /// edges, decisions 0055 and 0133).
    Begin { handle: Handle, slide: bool },
    /// The drag so far, with the mouse at `pointer`.
    Update {
        change: Change,
        handle: Handle,
        pointer: ViewPointer,
    },
    /// The drag ended: keep what it did.
    End,
    /// The drag was cancelled: put everything back.
    Cancel,
}

/// What a view needs to handle the gizmo this frame.
pub(super) struct GizmoInput<'a> {
    pub(super) gizmo: Option<Gizmo>,
    pub(super) locked: [bool; 3],
    pub(super) out: &'a mut Vec<GizmoEvent>,
}

impl View {
    /// Handles the gizmo for this frame's input over the view at `rect`.
    /// Returns whether the gizmo has the left button (so selecting
    /// should leave this input alone).
    pub(super) fn capture_gizmo(
        &mut self,
        ui: &Ui,
        response: &Response,
        rect: Rect,
        input: GizmoInput<'_>,
    ) -> bool {
        let size = Vec2::new(rect.width(), rect.height());
        let local = |p: Pos2| Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        let camera = *self.camera();
        let (shift, primary_down, primary_pressed, secondary_pressed) = ui.input(|i| {
            (
                i.modifiers.shift,
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
            )
        });

        // A drag in progress.
        if let Some(drag) = &mut self.gizmo_drag {
            if secondary_pressed {
                self.gizmo_drag = None;
                self.pressed_handle = None;
                input.out.push(GizmoEvent::Cancel);
                return true;
            }
            if let Some(at) = response.interact_pointer_pos().or(response.hover_pos()) {
                let change = drag.update(local(at), shift, input.locked);
                input.out.push(GizmoEvent::Update {
                    change,
                    handle: drag.handle,
                    pointer: ViewPointer {
                        camera,
                        size,
                        at: local(at),
                    },
                });
            }
            if !primary_down || response.drag_stopped() {
                self.gizmo_drag = None;
                self.pressed_handle = None;
                input.out.push(GizmoEvent::End);
            }
            return true;
        }

        let Some(gizmo) = input.gizmo else {
            self.hovered_handle = None;
            self.pressed_handle = None;
            return false;
        };
        self.hovered_handle = response
            .hover_pos()
            .filter(|_| self.drag.is_none())
            .and_then(|at| gizmo.handle_at(&camera, size, local(at), input.locked));
        if primary_pressed && response.contains_pointer() {
            self.pressed_handle = ui
                .input(|i| i.pointer.press_origin())
                .and_then(|at| gizmo.handle_at(&camera, size, local(at), input.locked));
        }
        let Some(handle) = self.pressed_handle else {
            return false;
        };
        if response.drag_started_by(PointerButton::Primary)
            && self.drag.is_none()
            && let Some(start) = ui.input(|i| i.pointer.press_origin())
        {
            let mut drag = Drag::new(gizmo, handle, &camera, size, local(start));
            let slide = ui.input(|i| i.modifiers.alt && i.modifiers.shift);
            input.out.push(GizmoEvent::Begin { handle, slide });
            if let Some(at) = response.interact_pointer_pos() {
                let change = drag.update(local(at), shift, input.locked);
                input.out.push(GizmoEvent::Update {
                    change,
                    handle,
                    pointer: ViewPointer {
                        camera,
                        size,
                        at: local(at),
                    },
                });
            }
            self.gizmo_drag = Some(drag);
        } else if !primary_down {
            // Pressed on a handle and let go without moving: nothing,
            // unless it was the second click of a double-click. Clicking an
            // edge or point moves the gizmo to it, right under the mouse,
            // so the second click lands on the gizmo; it must still select
            // the loop.
            self.pressed_handle = None;
            let now = ui.input(|i| i.time);
            if response.clicked_by(PointerButton::Primary)
                && let Some(at) = response.interact_pointer_pos()
            {
                if self.click_kind(at, now) != super::select::ClickKind::Single {
                    return false;
                }
                // A click on the gizmo (it sits on the selection) is still
                // the first click of a possible double-click there.
                self.last_click = Some((at, now));
            }
        }
        true
    }

    /// Whether the gizmo is being dragged in this view.
    pub(super) fn dragging_gizmo(&self) -> bool {
        self.gizmo_drag.is_some()
    }

    /// Draws the gizmo over the view at `rect`: every handle with a dark
    /// rim, and the axes' letters at their ends.
    pub(super) fn paint_gizmo(&self, ui: &Ui, rect: Rect, gizmo: Option<Gizmo>, locked: [bool; 3]) {
        let Some(gizmo) = gizmo else {
            return;
        };
        let size = Vec2::new(rect.width(), rect.height());
        let screen = |p: Vec2| pos2(rect.min.x + p.x, rect.min.y + p.y);
        let active = self
            .gizmo_drag
            .as_ref()
            .map(|d| d.handle)
            .or(self.hovered_handle);
        let mut marks = Marks::new(ui.ctx());
        let colour_of = |handle: Handle| match handle.axis() {
            _ if active == Some(handle) => HIGHLIGHT,
            Some(axis) => tint::AXES[axis % 3],
            None => NEUTRAL,
        };
        for (handle, shape) in gizmo.shapes(self.camera(), size, locked) {
            let lit = active == Some(handle);
            let color = colour_of(handle);
            let stroke = Stroke::new(if lit { WIDTH_HIGHLIGHT } else { WIDTH }, color);
            match shape {
                Shape::Line { a, b, arrow } => {
                    let (a, b) = (screen(a), screen(b));
                    if arrow {
                        let along = (b - a).normalized();
                        let side = egui::vec2(-along.y, along.x);
                        let base = b - along * ARROW_LENGTH;
                        marks.line(vec![a, base], stroke);
                        marks.filled(
                            vec![
                                b,
                                base + side * ARROW_HALF_WIDTH,
                                base - side * ARROW_HALF_WIDTH,
                            ],
                            color,
                            Stroke::new(0.0, color),
                        );
                    } else {
                        marks.line(vec![a, b], stroke);
                    }
                }
                Shape::Ring(points) => {
                    marks.ring(points.into_iter().map(screen).collect(), stroke);
                }
                Shape::Quad(corners) => {
                    let corners: Vec<Pos2> = corners.into_iter().map(screen).collect();
                    let fill = color.gamma_multiply(if lit { 1.0 } else { 0.35 });
                    marks.filled(corners, fill, stroke);
                }
                Shape::Dot { centre, radius } => {
                    let fill = color.gamma_multiply(if lit { 1.0 } else { 0.55 });
                    marks.dot(screen(centre), radius, fill, Stroke::new(1.0, color));
                }
            }
        }
        for (axis, handle, at) in gizmo.letters(self.camera(), size, locked) {
            marks.letter(screen(at), marks::AXES[axis % 3], colour_of(handle));
        }
        marks.paint(&ui.painter_at(rect));
    }
}
