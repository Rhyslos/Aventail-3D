//! Where the keyboard is ([decision 0367](../../../docs/decisions/0367-windows-by-keys.md)):
//! the one place that lets every window, question, pop-up and searching
//! list be used without a mouse. It stands before everything else that
//! reads keys ([`install`]); what is drawn over the app only says that it is
//! there, each frame, with [`keep`] (or [`WithKeys::show_with_keys`] for a
//! pop-up), and gets the rest:
//!
//! - **The keyboard goes in as it opens:** a question to its safe button, a
//!   pop-up to its first entry, a window to its own title, so that `Enter`
//!   still presses its main button and `Tab` goes to its first field. A part
//!   that is a better place says so with [`offer`].
//! - **`Tab` goes round in it,** and the arrows stay in it: what lies behind
//!   is never reached. In a list ([`Kind::List`]) `Tab` does what Down does,
//!   as the keyboard stays in the field above.
//! - **A frame shows where the keyboard is,** once a key was used, and what
//!   has it is scrolled into sight ([`show_focused`]).
//! - **The keyboard goes back where it was** when the window closes.
//!
//! A bar that is part of the window itself ([`keep_bar`]) is one more such
//! place: `Tab` goes into it when it came as the answer to a key, until Esc.
//!
//! Nothing of it shows, and single keys go on working beside a window, for
//! somebody who uses the mouse.

use egui::accesskit::{NodeId, Role};
use egui::{
    Context, Event, Id, LayerId, Popup, Rect, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType,
};
use std::collections::HashSet;

mod bar;
mod keeper;
mod telling;
mod tree;

pub(crate) use bar::{go_to_bar, keep_bar};
#[cfg(test)]
use keeper::after_opening;
pub(crate) use telling::*;

/// What is drawn over the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A window: the app's own keys wait while it is open.
    Window,
    /// A window one works beside: opened with the mouse, it leaves the
    /// keyboard to the app until it is clicked.
    Beside,
    /// A question: nothing else can be used until it is answered.
    Question,
    /// A pop-up under a button.
    PopUp,
    /// A list one moves through while the keyboard stays where it is.
    List,
    /// A window that gives the keyboard its first place itself, and shows
    /// where it is (Settings).
    Own,
    /// A bar in the window itself, about something that must not be missed.
    Bar,
}

/// How far back it is remembered where the keyboard was.
const TRAIL: usize = 8;
/// How many frames a thing that had the keyboard may take to come back.
const PATIENCE: u8 = 3;

/// Somewhere the keyboard can stop.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stop {
    id: Id,
    rect: Rect,
}

/// One thing drawn over the app.
#[derive(Debug)]
struct Scope {
    layer: LayerId,
    kind: Kind,
    /// Which part of its layer it is, if not all of it (a bar).
    part: Option<Rect>,
    /// The last pass it was drawn in.
    seen: u64,
    /// Its own title, where the keyboard goes first; not in the round.
    title: Option<Id>,
    /// The part that asked for the keyboard, and how much it wants it.
    offered: Option<(Id, bool)>,
    /// Where the keyboard can stop in it, in the order drawn.
    stops: Vec<Stop>,
    /// What had the keyboard last in it.
    last: Option<Id>,
    /// Whether it was the last thing opened or clicked.
    front: bool,
    /// Whether the keyboard hasn't been given its first place yet.
    new: bool,
    /// Where the keyboard was before it opened, the latest last.
    before: Vec<Id>,
    /// What was on screen before it: whatever comes later may have the
    /// keyboard too (a menu inside a menu).
    under: HashSet<LayerId>,
}

/// See the module's own words.
#[derive(Debug, Default)]
struct Keeper {
    scopes: Vec<Scope>,
    /// Whether the last thing used was a key, not the mouse.
    by_keys: bool,
    /// Whether what has the keyboard is framed: a key was used that does
    /// more than type in the field the mouse chose.
    framing: bool,
    /// The last pass that a key or a mouse button was used for.
    used: Option<u64>,
    /// The last pass that Esc was pressed for.
    escaped: Option<u64>,
    /// How many stops `Tab` was pressed for this frame.
    steps: i32,
    /// The pass in which `Tab` moved the keyboard.
    tabbed: Option<u64>,
    /// An arrow pressed last frame, and what had the keyboard then.
    arrow: Option<(Vec2, Id)>,
    /// What had the keyboard at the end of the last frame.
    had: Option<Id>,
    /// What had the keyboard, the latest last.
    trail: Vec<Id>,
    /// For how many frames nothing has had it.
    nowhere: u8,
    /// Where the keyboard goes back to, and how long it is tried.
    back: Option<(Vec<Id>, u8)>,
    /// What gets the keyboard as the next frame begins.
    next: Option<Id>,
    /// What had the keyboard as it was last seen, and when that changed.
    moved: Option<(Id, u64)>,
    /// The pass in which a frame was drawn round what has the keyboard.
    framed: Option<u64>,
    /// Keys pressed after one that opens something, in one frame: they come in the next.
    put_off: Vec<Event>,
    /// The lit row of an open list that has no field of its own.
    lit: Option<NodeId>,
    /// What was noted this frame for the last look at the tree.
    notes: tree::Notes,
    /// Places laid out from the right: `Tab` goes from the left in them.
    backwards: Vec<(LayerId, Rect)>,
}

/// Has `ctx` keep the keyboard as said above. Called each frame, before
/// anything else that takes keys is put in: only the first time does
/// anything.
pub(crate) fn install(ctx: &Context) {
    if ctx.with_plugin(|_: &mut Keeper| ()).is_none() {
        ctx.add_plugin(Keeper::default());
    }
}

/// The keeper, put in if it isn't yet.
fn with<R>(ctx: &Context, f: impl FnOnce(&mut Keeper) -> R) -> Option<R> {
    install(ctx);
    ctx.with_plugin(f)
}

/// Says that what is drawn in `ui` is open over the app this frame. Call it
/// first in it, or [`title`] and [`offer`] have nothing to add to.
pub(crate) fn keep(ui: &Ui, kind: Kind) {
    let (ctx, layer) = (ui.ctx(), ui.layer_id());
    let pass = ctx.cumulative_pass_nr();
    let known = with(ctx, |k| {
        let mut scopes = k.scopes.iter_mut().filter(|s| s.part.is_none());
        let scope = scopes.find(|s| s.layer == layer);
        scope.map(|s| (s.seen, s.kind) = (pass, kind)).is_some()
    });
    if known == Some(true) {
        return;
    }
    let under = ctx.memory(|m| m.areas().visible_layer_ids());
    let under = under.into_iter().filter(|l| *l != layer).collect();
    with(ctx, |k| {
        k.scopes.push(Scope {
            layer,
            kind,
            part: None,
            seen: pass,
            title: None,
            offered: None,
            stops: Vec::new(),
            last: None,
            front: kind != Kind::Beside || k.by_keys,
            new: true,
            before: k.trail.clone(),
            under,
        });
    });
}

/// Makes `label`, a window's name `words` drawn in `ui`, the place where the
/// keyboard goes as the window opens.
pub(crate) fn title(ui: &Ui, label: &Response, words: &str) {
    let sense = if ui.is_enabled() {
        Sense::focusable_noninteractive()
    } else {
        Sense::hover()
    };
    let title = ui.interact(label.rect, label.id.with("title"), sense);
    title.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words));
    // One name for a screen reader: this one, a heading.
    ui.ctx().accesskit_node_builder(title.id, |node| {
        node.set_role(Role::Heading);
        node.clear_value();
        node.set_label(words);
    });
    ui.ctx().accesskit_node_builder(label.id, |node| {
        node.set_role(Role::GenericContainer);
        node.clear_value();
    });
    let layer = ui.layer_id();
    with(ui.ctx(), |k| {
        if let Some(scope) = k.scopes.iter_mut().find(|s| s.layer == layer) {
            scope.title = Some(title.id);
        }
    });
}

/// Offers `part` of what is drawn in `ui` as the first place for the
/// keyboard. With `rather`, it is a better one than the usual: the field one
/// types in, the button of a question that changes nothing.
pub(crate) fn offer(ui: &Ui, part: &Response, rather: bool) {
    if !part.enabled() {
        return;
    }
    let layer = ui.layer_id();
    with(ui.ctx(), |k| {
        if let Some(scope) = k.scopes.iter_mut().find(|s| s.layer == layer)
            && (rather || scope.offered.is_none())
        {
            scope.offered = Some((part.id, rather));
        }
    });
}

/// Whether the last thing a person used was a key, not the mouse.
pub(crate) fn by_keys(ctx: &Context) -> bool {
    with(ctx, |k| k.by_keys).unwrap_or(false)
}

/// Whether a key or a mouse button was used this frame, whoever took it.
pub(crate) fn used(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.used == Some(pass)).unwrap_or(false)
}

/// Whether Esc was pressed this frame, whoever took it.
pub(crate) fn escaped(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.escaped == Some(pass)).unwrap_or(false)
}

/// Whether `Tab` moved the keyboard this frame.
pub(crate) fn tabbed(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.tabbed == Some(pass)).unwrap_or(false)
}

/// Whether something that uses keys has the keyboard. A window's title has
/// it only so that a window can be told from the app.
pub(crate) fn in_use(ctx: &Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| {
        with(ctx, |k| !k.scopes.iter().any(|s| s.title == Some(id))).unwrap_or(true)
    })
}

/// Notes that what has the keyboard has had its frame drawn.
pub(crate) fn framed(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.framed = Some(pass));
}

/// In a scroll area, at its end: brings what has just got the keyboard into
/// sight, if it is in the area and a key took it there.
pub(crate) fn show_focused(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let pass = ctx.cumulative_pass_nr();
    let Some(focused) = ctx.memory(|m| m.focused()) else {
        return;
    };
    let fresh = with(&ctx, |k| {
        let since = match k.moved {
            Some((id, since)) if id == focused => since,
            _ => pass,
        };
        k.by_keys && pass <= since + 2
    });
    if fresh != Some(true) {
        return;
    }
    let widget = ctx.viewport(|v| v.this_pass.widgets.get(focused).copied());
    if let Some(widget) = widget
        && widget.layer_id == ui.layer_id()
        && ui.min_rect().expand(1.0).contains_rect(widget.rect)
        && !ui.clip_rect().contains_rect(widget.rect.expand(2.0))
    {
        ui.scroll_to_rect(widget.rect.expand(6.0), None);
    }
}

/// A pop-up that can be used with the keyboard. Every pop-up the app makes
/// itself is shown so (a test fails on any other).
pub(crate) trait WithKeys {
    /// `show`, with the keyboard kept in it, and scrolling in a low window.
    fn show_with_keys<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>>;
}

impl WithKeys for Popup<'_> {
    fn show_with_keys<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>> {
        self.show(|ui| {
            keep(ui, Kind::PopUp);
            crate::dialog::scrolls_when_low(ui, add)
        })
    }
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod tests;
