//! A bar in the window itself that the keyboard can go to
//! ([decision 0368](../../../../docs/decisions/0368-nothing-lost.md)).

use super::{Kind, Scope, with};
use egui::{Context, Ui};
use std::collections::HashSet;

/// Says that `ui`, all drawn by now, is a bar in the window itself this
/// frame. `fresh`: it says something new. If that answers a key, and nothing
/// else uses the keyboard, `Tab` goes to its first button from here on, and
/// round in it, until Esc or a click elsewhere. Whether it does.
pub(crate) fn keep_bar(ui: &Ui, fresh: bool) -> bool {
    let (ctx, layer, rect) = (ui.ctx(), ui.layer_id(), ui.min_rect());
    let pass = ctx.cumulative_pass_nr();
    let free = ctx.memory(|m| m.focused()).is_none();
    let kept = with(ctx, |k| {
        let front = fresh && k.by_keys && free;
        let before = k.trail.clone();
        let at = k.scopes.iter().position(|s| s.kind == Kind::Bar);
        let at = at.unwrap_or_else(|| {
            // Under everything that is drawn over the app.
            k.scopes.insert(
                0,
                Scope {
                    layer,
                    kind: Kind::Bar,
                    part: Some(rect),
                    seen: pass,
                    title: None,
                    offered: None,
                    stops: Vec::new(),
                    last: None,
                    front: false,
                    new: false,
                    before,
                    under: HashSet::new(),
                },
            );
            0
        });
        let bar = &mut k.scopes[at];
        (bar.seen, bar.part) = (pass, Some(rect));
        bar.front |= front;
        bar.front
    });
    kept == Some(true)
}

/// Gives the keyboard to the first button of the bar, if there is one
/// ([`keep_bar`]). Whether there was.
pub(crate) fn go_to_bar(ctx: &Context) -> bool {
    let went = with(ctx, |k| {
        let bar = k.scopes.iter_mut().find(|s| s.kind == Kind::Bar)?;
        let first = bar.stops.first()?.id;
        bar.front = true;
        k.next = Some(first);
        k.by_keys = true;
        k.framing = true;
        k.back = None;
        Some(())
    });
    ctx.request_repaint();
    went.flatten().is_some()
}
