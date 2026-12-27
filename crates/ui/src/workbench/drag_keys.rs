//! What the keys do while something is dragged or a brush strokes: only
//! what belongs to the drag. Everything else pressed meanwhile is passed
//! over, so no shortcut can take the tool, the mode, the selection or the
//! document from under it (the review of December 2026 found an extrude
//! left stuck by F, a move made twice by Ctrl + A, and strokes tangled in
//! the undo history by Ctrl + Z).
//!
//! The one check is here ([`Workbench::drag_under_way`]), made once a
//! frame before anything reads a key: a new tool or shortcut needs
//! nothing of its own. A new kind of drag has to be named there.

use super::Workbench;
use crate::palette::Mode;
use egui::{Context, Event, Key, Modifiers};

/// What is being dragged, for which keys stay its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dragging {
    /// The gizmo in a view: Shift + X, Y and Z lock its axes.
    Gizmo,
    /// A brush of any kind: [ and ] change its size.
    Brush,
    /// Anything else: a modelling tool, a selection, a wire, a slider.
    Other,
}

impl Dragging {
    /// Whether `key` with `modifiers` held is the drag's own. Esc cancels
    /// it, and Tab says to let go of it first. Modifiers are read as they
    /// are held and are never passed over, nor is the wheel.
    pub(super) fn keeps(self, key: Key, modifiers: Modifiers) -> bool {
        match key {
            Key::Escape | Key::Tab => true,
            Key::X | Key::Y | Key::Z => self == Self::Gizmo && modifiers == Modifiers::SHIFT,
            Key::OpenBracket | Key::CloseBracket => self == Self::Brush,
            _ => false,
        }
    }
}

impl Workbench {
    /// What is being dragged or stroked, as of the last frame, if
    /// anything is. Turning and moving a view doesn't count: it changes
    /// nothing a key could spoil.
    pub(super) fn drag_under_way(&self, ctx: &Context) -> Option<Dragging> {
        // Every drag needs a button held (or let go of this very frame):
        // a drag that lost its end can't keep the keys from working.
        if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            return None;
        }
        if self.viewport.dragging_gizmo() {
            return Some(Dragging::Gizmo);
        }
        let material = self.mode == Mode::Material;
        let stroke = self.viewport.stroking()
            || self.uv_editor.stroking()
            || self.brushing.stroking()
            || self.brushing.box_stroke.is_some()
            || self.sculpting.busy_with_a_stroke()
            || self.uv_stroking();
        if stroke {
            return Some(Dragging::Brush);
        }
        if self.viewport.selecting_with_a_brush() {
            return Some(Dragging::Brush);
        }
        let drag = self.viewport.dragging_tool()
            || self.viewport.selecting()
            || self.uv_editor.dragging()
            || (material && self.material.dragging())
            || self.paint_layers.dragging_a_layer();
        if drag {
            return Some(Dragging::Other);
        }
        // A number, a slider, a divider or a row dragged in a panel: the
        // left button holds something, and it isn't a view being turned.
        // (Nor text being marked in a field, which goes on taking keys.)
        let held = ctx.input(|i| i.pointer.primary_down())
            && ctx.dragged_id().is_some()
            && ctx.memory(|m| m.focused().is_none());
        let turning = self.viewport.navigating() || self.uv_editor.navigating();
        (held && !turning).then_some(Dragging::Other)
    }

    /// Passes over the keys pressed this frame that aren't the drag's
    /// own, while one is under way.
    pub(super) fn keys_for_the_drag(&mut self, ctx: &Context) {
        let Some(dragging) = self.drag_under_way(ctx) else {
            return;
        };
        // Esc lets go of a layer dragged in its list, before anything else
        // takes it: on the Paint page it would leave the page.
        if self.paint_layers.dragging_a_layer()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.paint_layers.cancel_layer_drag();
        }
        ctx.input_mut(|i| {
            i.events.retain(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => dragging.keeps(*key, *modifiers),
                Event::Text(_) | Event::Ime(_) | Event::Copy | Event::Cut | Event::Paste(_) => {
                    false
                }
                _ => true,
            });
        });
    }

    /// Ends whatever is dragged in the views where it is, keeping what it
    /// did: another tool or mode is taking over, or the window is gone.
    pub(super) fn end_drags(&mut self) {
        self.viewport.let_go();
        self.gizmo_session = None;
        self.modelling_session = None;
    }
}
