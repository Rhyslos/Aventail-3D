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
//! The window itself is one such round too, for a keyboard that is in it
//! ([decision 0371](../../../docs/decisions/0371-the-keyboard-kept.md)):
//! what belongs together is one stop with the arrows inside ([`round`]), and
//! the keyboard is never lost: it stays on a number after Enter, goes to the
//! row whose name was typed ([`then_to`]), or beside a button that is gone.
//!
//! From the view into the window's parts lead `F6` and `F10`, and Esc leads
//! back ([`parts`], [decision
//! 0375](../../../docs/decisions/0375-into-the-interface.md)). With the
//! keyboard on a view, or on a button, the app's own keys go on working
//! ([`typing`]).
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
use round::{Marks, Stop};
use std::collections::{HashMap, HashSet};

mod bar;
mod in_sight;
mod keeper;
mod parts;
mod round;
mod telling;
mod tree;

pub(crate) use bar::{go_to_bar, keep_bar};
pub(crate) use in_sight::{InSight, show_focused};
#[cfg(test)]
use keeper::after_opening;
pub(crate) use parts::{
    Goal, NEXT_PART, Part, RIGHT_CLICK_KEY, RightClickMenu, TO_THE_MENUS, arrived, fields, go_to,
    in_part, keys_go_to, main_panel, missed, mouse_over, nothing_opened, on_a_view, read_fields,
    right_click_in_view, right_clicked, tab_over,
};
#[cfg(test)]
pub(crate) use parts::{part_with, round_of_parts};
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
    /// What the parts of the window said this frame of how they are gone
    /// through.
    marks: Marks,
    /// Where the keyboard can stop in the window itself, in the order drawn.
    stops: Vec<Stop>,
    /// Where it was last in each set.
    last_in: HashMap<Id, Id>,
    /// Fields in which `Tab` writes a tab.
    writes_tabs: HashSet<Id>,
    /// Whether the mouse gave the keyboard its place, from where it went on.
    by_mouse: bool,
    /// The last pass in which `Tab` was pressed with the keyboard nowhere.
    free_tab: Option<u64>,
    /// The last pass in which a screen reader sent the keyboard somewhere.
    sent: Option<u64>,
    /// What the app gave the keyboard while the view had it: a name to type.
    from_view: Option<Id>,
    /// Whether a key led it to its place this frame ([`parts`]).
    led: bool,
    /// The field something was typed in since it got the keyboard.
    written: Option<Id>,
    /// The last pass in which Esc took the keyboard off a control.
    left_by_escape: Option<u64>,
    /// The last pass in which the keyboard was meant to go to the view.
    given_up: Option<u64>,
    /// Who gets the keyboard from a field that is there only for a while.
    heirs: HashMap<Id, Id>,
    /// Where the keyboard was last, and in which set, should that go.
    was_at: Option<(Rect, Option<Id>)>,
    /// What is being scrolled into sight, and until which pass it is tried.
    bringing: Option<(Id, u64)>,
    /// The parts of the window, and the ways between them.
    parts: parts::Parts,
    /// What opens a menu, or a list in one, as drawn this frame.
    menus: HashSet<Id>,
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
/// it only so that a window can be told from the app, and a view uses none
/// itself.
pub(crate) fn in_use(ctx: &Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| {
        let title = |k: &mut Keeper| k.scopes.iter().any(|s| s.title == Some(id));
        with(ctx, |k| !title(k) && !k.is_view(id)).unwrap_or(true)
    })
}

/// Whether the app's own single keys have to wait: a text or a number is
/// being typed, or something open has the keyboard. On a button in the window
/// they go on working, but for those that press it and lead on from it, which
/// [`HeldForButton`] keeps for it.
pub(crate) fn typing(ctx: &Context) -> bool {
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return false;
    };
    in_use(ctx) && !with(ctx, |k| k.is_plain_button(ctx, id)).unwrap_or(false)
}

/// The keys of the button that has the keyboard, held back while the app reads
/// its own: Space presses it, and doesn't open the search.
pub(crate) struct HeldForButton(Vec<Event>);

impl HeldForButton {
    /// Takes them out of the input, if a button in the window has the
    /// keyboard.
    pub(crate) fn hold(ctx: &Context) -> Self {
        if !in_use(ctx) || typing(ctx) {
            return Self(Vec::new());
        }
        let theirs = |e: &Event| {
            use egui::Key;
            matches!(
                e,
                Event::Key {
                    key: Key::Space
                        | Key::Enter
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::Home
                        | Key::End,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command && !modifiers.alt
            )
        };
        Self(ctx.input_mut(|i| {
            let (held, rest) = std::mem::take(&mut i.events).into_iter().partition(theirs);
            i.events = rest;
            held
        }))
    }

    /// Puts them back, for the button. A view that has the keyboard isn't
    /// pressed by what the app had no use for.
    pub(crate) fn give_back(self, ctx: &Context) {
        if !self.0.is_empty() {
            ctx.input_mut(|i| i.events.extend(self.0));
        }
        let open = with(ctx, |k| k.scopes.iter().any(|s| s.kind != Kind::Bar));
        if open == Some(false) && on_a_view(ctx) {
            ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
            });
        }
    }
}

/// Whether Esc took the keyboard off a control in the window this frame: it
/// has done its work, and nothing is deselected or left.
pub(crate) fn left_by_escape(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.left_by_escape == Some(pass)).unwrap_or(false)
}

/// Gives the keyboard to the app's own keys, as the panel it is in goes.
pub(crate) fn let_go(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.given_up = Some(pass));
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
}

/// `field` is there only while something is typed in it: the keyboard goes
/// to `heir` afterwards, the row or the button it stands for.
pub(crate) fn then_to(ctx: &Context, field: Id, heir: Id) {
    with(ctx, |k| k.heirs.insert(field, heir));
}

/// Draws with `add` things that belong together: a row of buttons, the cards
/// of a shelf. They are one stop for `Tab`, and the arrows, `Home` and `End`
/// move inside. A number or a text between them stays a stop of its own.
/// `name` sets them apart from others in `ui`. (The rows of a list and the
/// tabs of a panel are so by themselves: [`tell_rows`], [`tell_tab`].)
pub(crate) fn one_stop<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let set = ui.id().with(("one stop", name));
    let (added, new) = telling::new_in(ui, add);
    with(ui.ctx(), |k| k.marks.one_stop(set, new));
    added
}

/// Draws with `add` what the dock's panel `panel` shows, a part of the window
/// ([`Part`]), scrolled to what has the keyboard: what else the dock draws
/// (its lines and handles) is nowhere to stop.
pub(crate) fn dock_panel(ui: &mut Ui, panel: crate::panel::Panel, add: impl FnOnce(&mut Ui)) {
    let name = crate::trf!("{} panel", panel.title());
    let ((), new) = telling::new_in(ui, |ui| in_part(ui, Part::Panel(panel), &name, add));
    with(ui.ctx(), |k| k.marks.in_panel(new));
    show_focused(ui);
}

/// What is drawn straight into `ui` belongs together, as in [`one_stop`].
pub(crate) fn together(ui: &Ui) {
    let (host, own) = (ui.id(), ui.unique_id());
    with(ui.ctx(), |k| k.marks.host(host, own));
}

/// Draws with `add` one of the many like parts of the list `name`, each with
/// settings of its own: a level of detail. `Tab` goes through the one the
/// keyboard is in and passes the others by; up and down go from one to the
/// next, on the first thing in each.
pub(crate) fn one_of_many<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let list = ui.id().with(("one of many", name));
    let (added, new) = telling::new_in(ui, add);
    with(ui.ctx(), |k| k.marks.one_of_many(list, &new));
    added
}

/// Draws with `add` a control that uses the arrows itself.
pub(crate) fn with_arrows<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (added, new) = telling::new_in(ui, add);
    with(ui.ctx(), |k| k.marks.fields(new));
    added
}

/// `part` does with the mouse what the control beside it does with keys (the
/// small arrows of a number): `Tab` passes it by.
pub(crate) fn for_the_mouse(part: &Response) {
    let id = part.id;
    with(&part.ctx, |k| k.marks.skip(id));
}

/// `Tab` writes a tab in `field`; Esc is the way out of it.
pub(crate) fn writes_tabs(ctx: &Context, field: Id) {
    with(ctx, |k| k.writes_tabs.insert(field));
}

/// Where the keyboard can go in what is open now, or in the window.
#[cfg(test)]
pub(crate) struct Reached {
    /// Where `Tab` stops, in its order.
    pub(crate) tour: Vec<Id>,
    /// All that it and the arrows reach.
    pub(crate) all: HashSet<Id>,
    /// What does with the mouse what something else does with keys.
    pub(crate) for_the_mouse: HashSet<Id>,
}

/// See [`Reached`].
#[cfg(test)]
pub(crate) fn reached(ctx: &Context) -> Reached {
    let reached = with(ctx, |k| k.reached(ctx));
    reached.expect("the keeper is there")
}

/// Whether something is open over the app that has the keyboard's round.
#[cfg(test)]
pub(crate) fn something_is_open(ctx: &Context) -> bool {
    with(ctx, |k| k.scopes.iter().any(|s| s.kind != Kind::Bar)).unwrap_or(false)
}

/// The frames that show where the keyboard is, now on screen.
#[cfg(test)]
pub(crate) fn frames<S>(harness: &egui_kittest::Harness<'_, S>) -> Vec<Rect> {
    // (The dark line is theirs alone; the light one is just outside it.)
    let dark = crate::theme::KEYBOARD_DARK;
    let framed = |shape: &egui::Shape| match shape {
        egui::Shape::Rect(r) if r.stroke.color == dark && r.stroke.width == 1.0 => {
            Some(r.rect.expand(2.0))
        }
        _ => None,
    };
    let shapes = harness.output().shapes.iter();
    shapes.filter_map(|s| framed(&s.shape)).collect()
}

/// Notes that what has the keyboard has had its frame drawn.
pub(crate) fn framed(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |k| k.framed = Some(pass));
}

/// A pop-up that can be used with the keyboard. Every pop-up the app makes
/// itself is shown so (a test fails on any other).
pub(crate) trait WithKeys {
    /// `show`, with the keyboard kept in it, and scrolling in a low window.
    fn show_with_keys<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<R>>;
}

/// A menu, or a list in one, that takes the keyboard as it opens by a key.
/// Every one of the app is made so (a test fails on any other).
pub(crate) fn menu_button<R>(
    ui: &mut Ui,
    title: impl Into<egui::WidgetText>,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let menu = ui.menu_button(title.into(), |ui| {
        keep(ui, Kind::PopUp);
        add(ui)
    });
    tell_menu(&menu.response);
    menu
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
