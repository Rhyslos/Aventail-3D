//! Bringing what has the keyboard into sight, wherever it scrolls.

use super::with;
use egui::{Rect, Ui, Vec2};

/// How many frames a list may take to bring something into sight.
const SCROLLING: u64 = 60;

/// In a scroll area, at its end: brings what has just got the keyboard into
/// sight, if it is in the area and a key took it there. ([`InSight`] does it
/// for a whole area.)
pub(crate) fn show_focused(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let pass = ctx.cumulative_pass_nr();
    let Some(focused) = ctx.memory(|m| m.focused()) else {
        return;
    };
    if ctx.input(|i| i.smooth_scroll_delta() != Vec2::ZERO || i.pointer.any_down()) {
        // Somebody looks elsewhere.
        with(&ctx, |k| k.bringing = None);
        return;
    }
    let fresh = with(&ctx, |k| {
        let since = match k.moved {
            Some((id, since)) if id == focused => since,
            _ => pass,
        };
        let bringing = k
            .bringing
            .is_some_and(|(id, until)| id == focused && pass <= until);
        k.by_keys && (pass <= since + 2 || bringing && pass <= since + SCROLLING)
    });
    if fresh != Some(true) {
        return;
    }
    let widget = ctx.viewport(|v| v.this_pass.widgets.get(focused).copied());
    if let Some(widget) = widget
        && widget.layer_id == ui.layer_id()
        && ui.min_rect().expand(1.0).contains_rect(widget.rect)
        && !in_sight(ui.clip_rect().expand(0.5), widget.rect)
    {
        ui.scroll_to_rect(widget.rect.expand(6.0), None);
        // (An area in another one is brought into sight once this one is.)
        with(&ctx, |k| k.bringing = Some((focused, pass + 2)));
    }
}

/// Whether `rect` shows in `clip`, or fills it one way.
fn in_sight(clip: Rect, rect: Rect) -> bool {
    let along = |clip: egui::Rangef, r: egui::Rangef| {
        (clip.min <= r.min && r.max <= clip.max) || (r.min <= clip.min && clip.max <= r.max)
    };
    along(clip.x_range(), rect.x_range()) && along(clip.y_range(), rect.y_range())
}

/// A part that scrolls and has what the keyboard goes to in sight. Every one
/// in the app is shown so (a test fails on any other).
pub(crate) trait InSight {
    /// `show`, with what has the keyboard in sight.
    fn show_in_sight<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R>;
}

impl InSight for egui::ScrollArea {
    fn show_in_sight<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::scroll_area::ScrollAreaOutput<R> {
        self.show(ui, |ui| {
            let added = add(ui);
            show_focused(ui);
            added
        })
    }
}
