//! The parts of the window, in one list, and the ways from one to the next
//! ([decision 0375](../../../../docs/decisions/0375-into-the-interface.md)):
//! `F6` and `Shift + F6` round them, `F10` to the menus, Esc back to the
//! view, `Shift + F10`, and a field by its name from the search.
//!
//! **A part** is said where it is drawn, with [`in_part`] (a panel of the
//! dock with [`super::dock_panel`]); a **view** is what [`super::tell_canvas`]
//! tells of; what floats over a view is one too, called as its
//! [`super::part_at`] says. Nothing else has to be done for a new one.
//!
//! **A view can have the keyboard, and the app's own keys go on working:** it
//! uses none itself. `Tab` is the app's "back" there.
//!
//! **Whose keys count** where a key means two things (`X` cuts a slit, or the
//! UVs apart): those of the panel clicked last, or reached with `F6`
//! ([`keys_go_to`]). It has a thin line round it where that matters.

use super::keeper::usable;
use super::round::Round;
use super::{Keeper, Kind, telling, with};
use crate::panel::Panel;
use egui::accesskit::{NodeId, Role, TreeUpdate};
use egui::{Context, Event, Id, Key, LayerId, Pos2, Rect, Response, Ui};
use std::collections::{HashMap, HashSet};

/// The keys of this module, for the Keys window as well.
pub(crate) const NEXT_PART: Key = Key::F6;
pub(crate) const TO_THE_MENUS: Key = Key::F10;
/// With Shift, what a right click opens. (The toolkit doesn't pass the menu
/// key on, which does the same in other programs.)
pub(crate) const RIGHT_CLICK_KEY: Key = Key::F10;

/// A part of the window. The order here is the order of the round, but for
/// what lies in the dock, which comes as it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    /// The menus and the Keys button.
    Menus,
    /// The open projects' tabs, or the project's name, and the layouts.
    Projects,
    /// The bar about a project's scripts.
    Scripts,
    /// The bar about what must not be missed.
    News,
    /// The tools under the menus.
    Tools,
    /// The bar on the left.
    LeftBar,
    /// A panel of the dock, with its tabs; of one that holds a view, all
    /// that is round that.
    Panel(Panel),
    /// A view: what is drawn in it, by the id of its canvas.
    View(Id),
    /// What floats over a view, or a window one works beside.
    Over(LayerId),
    /// The modifiers palette, beside a view.
    Palette,
    /// The status bar.
    Status,
}

/// A view, as it was drawn.
#[derive(Debug, Clone)]
struct View {
    id: Id,
    layer: LayerId,
    rect: Rect,
    panel: Option<Panel>,
}

/// The parts drawn this frame.
#[derive(Debug, Default)]
pub(super) struct Drawn {
    /// Each with its place and its name, in the order begun.
    parts: Vec<(Part, Rect, String)>,
    /// Which part a control is in.
    of: HashMap<Id, Part>,
    views: Vec<View>,
    /// What floats, by its first name.
    floating: Vec<(LayerId, String)>,
    /// The panel being drawn.
    now: Option<Panel>,
}

impl Drawn {
    /// What `id` is in, if it was said.
    fn part_of(&self, id: Id) -> Option<Part> {
        if self.is_view(id) {
            return Some(Part::View(id));
        }
        self.of.get(&id).copied()
    }

    pub(super) fn is_view(&self, id: Id) -> bool {
        self.views.iter().any(|v| v.id == id)
    }

    /// Whether `id` is a control of `panel` itself.
    pub(super) fn is_in(&self, id: Id, panel: Panel) -> bool {
        self.of.get(&id) == Some(&Part::Panel(panel))
    }

    /// Adds a view called for by its canvas.
    pub(super) fn view(&mut self, canvas: &Response) {
        self.views.push(View {
            id: canvas.id,
            layer: canvas.layer_id,
            rect: canvas.rect,
            panel: self.now,
        });
    }

    pub(super) fn floats(&mut self, layer: LayerId, name: &str) {
        if !self.floating.iter().any(|(l, _)| *l == layer) {
            self.floating.push((layer, name.to_string()));
        }
    }

    /// The panel with a view that `rect`, floating, lies over.
    pub(super) fn view_under(&self, rect: Rect) -> Option<Panel> {
        let under = self.views.iter().find(|v| v.rect.contains(rect.center()));
        under.and_then(|v| v.panel)
    }

    fn panel_at(&self, at: Pos2) -> Option<Panel> {
        self.parts.iter().find_map(|(part, rect, _)| match part {
            Part::Panel(panel) if rect.contains(at) => Some(*panel),
            _ => None,
        })
    }

    fn shows(&self, panel: Panel) -> bool {
        self.rect_of(panel).is_some()
    }

    fn rect_of(&self, panel: Panel) -> Option<Rect> {
        let part = Part::Panel(panel);
        let mut parts = self.parts.iter();
        parts.find(|(p, ..)| *p == part).map(|(_, rect, _)| *rect)
    }

    /// A view of `panel`.
    fn view_in(&self, panel: Panel) -> Option<Id> {
        let mut views = self.views.iter();
        views.find(|v| v.panel == Some(panel)).map(|v| v.id)
    }

    fn panel_of(&self, part: Part) -> Option<Panel> {
        match part {
            Part::Panel(panel) => Some(panel),
            Part::View(id) => self.views.iter().find(|v| v.id == id)?.panel,
            _ => None,
        }
    }
}

/// What was asked for with a key, carried out as the frame ends: only then
/// is it known where everything is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Asked {
    /// The next part, or the one before (`-1`).
    Part(i32),
    /// The menus.
    Menus,
    /// What a right click opens, on what had the keyboard then.
    RightClick(Option<Id>),
}

/// Somewhere the search can go to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Goal {
    /// A control that is in sight.
    Control(Id),
    /// The control of this name in a panel that is being shown.
    Named(Panel, String),
    /// A panel.
    Panel(Panel),
}

/// A field in sight, for the search.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field {
    pub(crate) id: Id,
    pub(crate) name: String,
    /// What it is in, as a reader is told.
    pub(crate) place: String,
}

/// Whether the names of what is in sight are being read. Only a reader's
/// tree has them: without one it is made for a single frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Reading {
    #[default]
    No,
    /// From the next frame's tree.
    Asked,
    /// The tree is made for this alone.
    Once,
    /// Somebody reads the tree anyway.
    Along,
}

/// What is kept of the parts from frame to frame.
#[derive(Debug, Default)]
pub(super) struct Parts {
    /// Those of this frame, and of the one before.
    pub(super) drawn: Drawn,
    shown: Drawn,
    /// Where the keyboard was last in each.
    last: HashMap<Part, Id>,
    /// The panel clicked last, or reached with a key.
    chosen: Option<Panel>,
    /// The view that was used last.
    view: Option<Id>,
    /// The panel the layout is made for.
    main: Option<Panel>,
    pub(super) asked: Option<Asked>,
    /// The answer to a right click asked for by a key was given.
    answered: bool,
    /// The right-click menu a key opened, and where: not at the mouse.
    menu_at: Option<(Id, Pos2)>,
    /// Nothing opens there.
    nothing: bool,
    /// The menu to open with the next frame's first event.
    press: bool,
    /// The part a key has just brought the keyboard to.
    arrived: Option<String>,
    goal: Option<(Goal, u8)>,
    /// The goal that couldn't be reached.
    missed: Option<String>,
    reading: Reading,
    /// Whether the last frame made a tree for a reader.
    read: bool,
    fields: Vec<Field>,
}

/// How many frames a panel may take to show what is looked for.
const TRIES: u8 = 8;

/// Draws with `add` the part `part` of the window, called `name`.
pub(crate) fn in_part<R>(ui: &mut Ui, part: Part, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = ui.max_rect().intersect(ui.clip_rect());
    let before = with(ui.ctx(), |k| {
        let drawn = &mut k.parts.drawn;
        if !drawn.parts.iter().any(|(p, ..)| *p == part) {
            drawn.parts.push((part, rect, name.to_string()));
        }
        let before = drawn.now;
        if let Part::Panel(panel) = part {
            drawn.now = Some(panel);
        }
        before
    });
    let (added, new) = telling::new_in(ui, add);
    with(ui.ctx(), |k| {
        let drawn = &mut k.parts.drawn;
        for id in new {
            // (The inner one, if one is drawn in another.)
            drawn.of.entry(id).or_insert(part);
        }
        drawn.now = before.flatten();
    });
    added
}

/// `tab` is in the row of tabs over `panel`, the one in front.
pub(crate) fn tab_over(tab: &Response, panel: Panel) {
    let id = tab.id;
    with(&tab.ctx, |k| {
        k.parts.drawn.of.insert(id, Part::Panel(panel));
    });
}

/// `panel` is what the layout in use is made for: as another layout opens,
/// the keys are its, and the keyboard goes along if it was on a view. (On the
/// layout's own button it stays.)
pub(crate) fn main_panel(ctx: &Context, panel: Panel) {
    let focused = ctx.memory(|m| m.focused());
    with(ctx, |k| {
        if k.parts.main != Some(panel) {
            let button = focused.is_some_and(|id| k.is_plain_button(ctx, id));
            if k.parts.main.is_some() && k.by_keys && !k.by_mouse && !button && focused.is_some() {
                k.parts.goal = Some((Goal::Panel(panel), TRIES));
            }
            k.parts.main = Some(panel);
            k.parts.chosen = Some(panel);
        }
    });
}

/// The panel whose keys count, where a key means two things: the one clicked
/// last or reached with a key, if it is in sight.
pub(crate) fn keys_go_to(ctx: &Context) -> Option<Panel> {
    with(ctx, |k| k.parts.keys_go_to(&k.parts.shown)).flatten()
}

/// The panel the mouse rests over.
pub(crate) fn mouse_over(ctx: &Context) -> Option<Panel> {
    let at = ctx.pointer_hover_pos()?;
    let layer = ctx.layer_id_at(at)?;
    with(ctx, |k| {
        let shown = &k.parts.shown;
        let on_window = layer == LayerId::background();
        on_window.then(|| shown.panel_at(at)).flatten()
    })
    .flatten()
}

/// Whether what has the keyboard is a view: the app's own keys work.
pub(crate) fn on_a_view(ctx: &Context) -> bool {
    let focused = ctx.memory(|m| m.focused());
    focused.is_some_and(|id| with(ctx, |k| k.is_view(id)) == Some(true))
}

/// The part of the window a key has just brought the keyboard to, once: a
/// reader is told its name.
pub(crate) fn arrived(ctx: &Context) -> Option<String> {
    with(ctx, |k| k.parts.arrived.take()).flatten()
}

/// Whether a right click was asked for with a key where nothing opens, once.
pub(crate) fn nothing_opened(ctx: &Context) -> bool {
    with(ctx, |k| std::mem::take(&mut k.parts.nothing)) == Some(true)
}

/// Whether `part` was clicked with the right button, or had the keyboard (it,
/// or something in its row) as `Shift + F10` was pressed.
pub(crate) fn right_clicked(part: &Response) -> bool {
    part.secondary_clicked() || asked_on(part, Id::NULL)
}

fn asked_on(part: &Response, other: Id) -> bool {
    let id = part.id;
    let asked = with(&part.ctx, |k| match k.parts.asked {
        Some(Asked::RightClick(Some(on))) => on == id || on == other || k.row_of(on) == Some(id),
        _ => false,
    });
    asked == Some(true)
}

/// Whether `Shift + F10` was pressed for the view `canvas`: it has the
/// keyboard, or nothing has it and the view was used last. It is then taken
/// as answered.
pub(crate) fn right_click_in_view(canvas: &Response) -> bool {
    let id = canvas.id;
    let mine = with(&canvas.ctx, |k| {
        let mine = match k.parts.asked {
            Some(Asked::RightClick(Some(on))) => on == id,
            Some(Asked::RightClick(None)) => k.view_to_go_to(&k.parts.shown, false) == Some(id),
            _ => false,
        };
        k.parts.answered |= mine;
        mine
    });
    mine == Some(true)
}

/// What a right click opens on something. Every such menu of the app is made
/// so (a test fails on any other).
pub(crate) trait RightClickMenu {
    /// `context_menu`, opened by `Shift + F10` too, and used with keys.
    fn right_click_menu<R>(
        &self,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<egui::InnerResponse<R>> {
        self.right_click_menu_too(Id::NULL, add)
    }

    /// The same, asked for on the control `other` as well.
    fn right_click_menu_too<R>(
        &self,
        other: Id,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<egui::InnerResponse<R>>;
}

impl RightClickMenu for Response {
    fn right_click_menu_too<R>(
        &self,
        other: Id,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<egui::InnerResponse<R>> {
        let popup = egui::Popup::default_response_id(self);
        if asked_on(self, other) {
            egui::Popup::open_id(&self.ctx, popup);
            // Under the start of the row, as a menu of its own.
            let at = self.interact_rect.left_bottom() + egui::vec2(12.0, -4.0);
            with(&self.ctx, |k| {
                k.parts.answered = true;
                k.parts.menu_at = Some((popup, at));
            });
        }
        let menu = egui::Popup::context_menu(self);
        let at = with(&self.ctx, |k| {
            // (The mouse opens it at the mouse.)
            k.parts.menu_at = k
                .parts
                .menu_at
                .filter(|(id, _)| *id != popup || !self.secondary_clicked());
            k.parts.menu_at
        });
        let menu = match at.flatten().filter(|(id, _)| *id == popup) {
            Some((_, at)) => menu.at_position(at),
            None => menu,
        };
        menu.show(|ui| {
            super::keep(ui, Kind::PopUp);
            crate::dialog::scrolls_when_low(ui, add)
        })
    }
}

/// Reads the names of all fields in sight, for the search: they are there in
/// the frame after ([`fields`]).
pub(crate) fn read_fields(ctx: &Context) {
    with(ctx, |k| {
        k.parts.fields.clear();
        k.parts.reading = Reading::Asked;
    });
    ctx.request_repaint();
}

/// The fields that were in sight as [`read_fields`] was called.
pub(crate) fn fields(ctx: &Context) -> Vec<Field> {
    with(ctx, |k| k.parts.fields.clone()).unwrap_or_default()
}

/// Has the keyboard go to `goal`, whatever closes meanwhile.
pub(crate) fn go_to(ctx: &Context, goal: Goal) {
    with(ctx, |k| {
        k.parts.goal = Some((goal, TRIES));
        k.by_keys = true;
        k.framing = true;
        k.by_mouse = false;
    });
    ctx.request_repaint();
}

/// What [`go_to`] couldn't reach, once.
pub(crate) fn missed(ctx: &Context) -> Option<String> {
    with(ctx, |k| k.parts.missed.take()).flatten()
}

/// The parts `F6` goes round, in its order, each with where it would go.
#[cfg(test)]
pub(crate) fn round_of_parts(ctx: &Context) -> Vec<(Part, String, Id)> {
    let round = with(ctx, |k| {
        k.find_stops(ctx, true);
        let places = k.places(ctx);
        places.into_iter().map(|p| (p.part, p.name, p.to)).collect()
    });
    round.unwrap_or_default()
}

/// Which part of the window `id` is in.
#[cfg(test)]
pub(crate) fn part_with(ctx: &Context, id: Id) -> Option<Part> {
    with(ctx, |k| k.part_of(ctx, id)).flatten()
}

impl Parts {
    /// The panel whose keys count, of those in `drawn`.
    fn keys_go_to(&self, drawn: &Drawn) -> Option<Panel> {
        let there = |panel: &Panel| drawn.shows(*panel);
        let used = self.view.and_then(|id| drawn.panel_of(Part::View(id)));
        let first = || drawn.views.iter().find_map(|v| v.panel);
        self.chosen
            .filter(there)
            .or(used)
            .or_else(|| self.main.filter(there))
            .or_else(first)
    }

    /// As a frame begins.
    pub(super) fn begin(&mut self) {
        self.shown = std::mem::take(&mut self.drawn);
        self.answered = false;
    }
}

/// One place in the round of the parts.
struct Place {
    part: Part,
    name: String,
    to: Id,
}

/// Whether `event` is `key` as it goes down, with Shift or alone.
fn pressed(event: &Event, key: Key) -> Option<bool> {
    match event {
        Event::Key {
            key: k,
            pressed: true,
            modifiers,
            ..
        } if *k == key && (!modifiers.any() || modifiers.shift_only()) => Some(modifiers.shift),
        _ => None,
    }
}

impl Keeper {
    /// Whether `id` is a view.
    pub(super) fn is_view(&self, id: Id) -> bool {
        self.parts.drawn.is_view(id) || self.parts.shown.is_view(id)
    }

    /// Whether `id` is a button, a row, a tick of the window itself: nothing is
    /// typed in it.
    pub(super) fn is_plain_button(&self, ctx: &Context, id: Id) -> bool {
        let open = self.scopes.iter().any(|s| s.kind != Kind::Bar && s.has(id));
        let known = self.stops.iter().find(|s| s.id == id);
        !open && known.is_some_and(|s| !s.field) && !ctx.text_edit_focused()
    }

    /// The row of a list that `id` stands in.
    fn row_of(&self, id: Id) -> Option<Id> {
        let stop = self.stops.iter().find(|s| s.id == id)?;
        stop.set.and_then(super::round::InSet::row)
    }

    /// Takes this module's keys out of `events`, with what comes after them:
    /// that is meant for where they lead, and comes a frame later.
    /// While something is dragged none of them does anything.
    pub(super) fn take_part_keys(
        &mut self,
        events: &mut Vec<Event>,
        focused: Option<Id>,
        dragging: bool,
    ) {
        if dragging {
            events.retain(|e| {
                let part = pressed(e, NEXT_PART).or(pressed(e, TO_THE_MENUS));
                part.is_none()
            });
            return;
        }
        let over = self.scopes.iter().rfind(|s| {
            let has = focused.is_some_and(|id| s.has(id));
            has || matches!(
                s.kind,
                Kind::Window | Kind::Question | Kind::Own | Kind::List
            )
        });
        let kind = over.map(|s| s.kind);
        let free = matches!(kind, None | Some(Kind::Bar | Kind::Beside));
        let mut asked = None;
        let mut at = None;
        let mut close = None;
        for (place, event) in events.iter().enumerate() {
            let part = pressed(event, NEXT_PART).map(|back| Asked::Part(if back { -1 } else { 1 }));
            let menus = match pressed(event, TO_THE_MENUS) {
                Some(true) => Some(Asked::RightClick(focused)),
                Some(false) => Some(Asked::Menus),
                None => None,
            };
            let Some(what) = part.or(menus) else { continue };
            // (In something open none of them leads anywhere; F10 closes the
            // menu it opened.)
            if kind == Some(Kind::PopUp) && what == Asked::Menus {
                close = Some(place);
                break;
            }
            at = Some(place);
            // (What a right click opens is there in a window, too.)
            let window = matches!(kind, Some(Kind::Window | Kind::Own));
            let right = matches!(what, Asked::RightClick(_)) && window;
            asked = (free || right).then_some(what);
            break;
        }
        if let Some(place) = close {
            events[place] = tap(Key::Escape, true);
            events.insert(place + 1, tap(Key::Escape, false));
            return;
        }
        let Some(at) = at else { return };
        let later = events.split_off(at);
        let mut later = later.into_iter();
        let _ = later.next();
        let keys = |e: &Event| matches!(e, Event::Key { .. } | Event::Text(_) | Event::Paste(_));
        let (put_off, now): (Vec<Event>, Vec<Event>) = later.partition(keys);
        events.extend(now);
        self.put_off.extend(put_off);
        if asked.is_some() {
            self.parts.asked = asked;
        }
    }

    /// In a menu: Left and Right go into a list and out of it, and from one
    /// menu of the menu bar to the next.
    pub(super) fn keys_in_a_menu(
        &mut self,
        ctx: &Context,
        events: &mut Vec<Event>,
        holder: Option<usize>,
        focused: Option<Id>,
    ) {
        let Some(id) = focused else { return };
        let scope = holder.map(|at| &self.scopes[at]);
        // (Just opened, a menu gets the keyboard a frame or two later.)
        let list = |id: Id| egui::Popup::is_id_open(ctx, id.with("popup"));
        if !scope.map_or(list(id), |s| s.kind == Kind::PopUp) {
            return;
        }
        let way = |e: &Event| match e {
            Event::Key {
                key: key @ (Key::ArrowLeft | Key::ArrowRight),
                pressed: true,
                modifiers,
                ..
            } if !modifiers.any() => Some(*key),
            _ => None,
        };
        let Some((at, key)) = (events.iter().enumerate()).find_map(|(i, e)| Some((i, way(e)?)))
        else {
            return;
        };
        // (A number or a text in the menu has the arrows for itself.)
        if scope.is_some_and(|s| s.stops.iter().any(|s| s.id == id && s.field)) {
            return;
        }
        let open = scope.map(|s| s.layer.id);
        if key == Key::ArrowRight && scope.is_some() && self.menus.contains(&id) {
            press(events, at);
            return;
        }
        // A list in a menu closes as its own entry is pressed again.
        let opener = |id: &Id| Some(id.with("submenu")) == open;
        if key == Key::ArrowLeft
            && let Some(by) = self.menus.iter().copied().find(opener)
        {
            press(events, at);
            self.next = Some(by);
            return;
        }
        // The menus of the bar, one after the other.
        let bar: Vec<Id> = (self.stops.iter())
            .filter(|s| self.parts.drawn.part_of(s.id) == Some(Part::Menus))
            .map(|s| s.id)
            .filter(|id| self.menus.contains(id))
            .collect();
        let Some(now) = bar.iter().position(|id| list(*id)) else {
            return;
        };
        let to = match key {
            Key::ArrowRight => (now + 1) % bar.len(),
            _ => (now + bar.len() - 1) % bar.len(),
        };
        if to == now {
            return;
        }
        press(events, at);
        egui::Popup::close_all(ctx);
        self.next = Some(bar[to]);
        // (Closing the new one leads back to its own name.)
        self.trail.push(bar[to]);
    }

    /// Puts in the press that opens the menu the keyboard was sent to.
    pub(super) fn press_what_was_reached(&mut self, events: &mut Vec<Event>) {
        if std::mem::take(&mut self.parts.press) {
            events.insert(0, tap(Key::Enter, false));
            events.insert(0, tap(Key::Enter, true));
        }
    }

    /// Notes which panel is in use, from a press of the mouse at `at`.
    pub(super) fn part_clicked(&mut self, at: Pos2, layer: Option<LayerId>) {
        if layer != Some(LayerId::background()) {
            return;
        }
        let drawn = &self.parts.drawn;
        if let Some(panel) = drawn.panel_at(at) {
            self.parts.chosen = Some(panel);
        }
        if let Some(view) = drawn.views.iter().find(|v| v.rect.contains(at)) {
            self.parts.view = Some(view.id);
        }
    }

    /// Notes which panel is in use, from what has just got the keyboard.
    pub(super) fn part_focused(&mut self, ctx: &Context, id: Id) {
        let Some(part) = self.part_of(ctx, id) else {
            return;
        };
        self.parts.last.insert(part, id);
        if let Some(panel) = self.parts.drawn.panel_of(part) {
            self.parts.chosen = Some(panel);
        }
    }

    /// Notes the view that `events` are used in: Esc leads back to it, and not
    /// to one that `F6` only passed.
    pub(super) fn view_used(&mut self, events: &[Event], focused: Option<Id>) {
        let passing = |key: &Key| matches!(*key, NEXT_PART | TO_THE_MENUS | Key::Escape);
        let used = |e: &Event| matches!(e, Event::Key { key, pressed: true, .. } if !passing(key));
        if let Some(view) = focused.filter(|id| self.is_view(*id))
            && events.iter().any(used)
        {
            self.parts.view = Some(view);
        }
    }

    /// Which part of the window `id` is in: as it was said, or what floats.
    fn part_of(&self, ctx: &Context, id: Id) -> Option<Part> {
        self.parts.drawn.part_of(id).or_else(|| {
            let widget = ctx.viewport(|v| v.this_pass.widgets.get(id).copied());
            let widget = widget.or_else(|| ctx.viewport(|v| v.prev_pass.widgets.get(id).copied()));
            let layer = widget?.layer_id;
            (layer != LayerId::background()).then_some(Part::Over(layer))
        })
    }

    /// The view Esc goes back to: the one used last, or that of the panel in
    /// use, or of the layout. With `chosen`, the panel in use comes first.
    pub(super) fn view_to_go_to(&self, drawn: &Drawn, chosen: bool) -> Option<Id> {
        let used = self.parts.view.filter(|id| drawn.is_view(*id));
        let of = |panel: Option<Panel>| panel.and_then(|p| drawn.view_in(p));
        let own = of(self.parts.chosen).filter(|own| {
            // (Of four views, the one used.)
            let panel = |id: Id| drawn.panel_of(Part::View(id));
            used.is_none_or(|used| panel(used) != panel(*own))
        });
        own.filter(|_| chosen)
            .or(used)
            .or(own)
            .or_else(|| of(self.parts.main))
            .or_else(|| drawn.views.first().map(|v| v.id))
    }

    /// Where the keyboard goes in `part`, whose stops `tour` are: where it was
    /// last, or its first one. In a row of several tabs that is the one in
    /// front, which says what this is and what else there is.
    fn place(&self, ctx: &Context, part: Part, tour: &[Id]) -> Option<Place> {
        let usual = self.parts.last.get(&part).copied();
        // (Another layout may have given its place to another part.)
        let usual = usual.filter(|id| {
            let there = self.stops.iter().any(|s| s.id == *id);
            there && self.part_of(ctx, *id) == Some(part)
        });
        let tab = || {
            let mut tabs = tour.iter().filter(|id| self.marks.is_front_tab(**id));
            tabs.find(|id| self.marks.tabs_beside(**id) > 1).copied()
        };
        let own = || tour.iter().find(|id| !self.marks.is_tab(**id)).copied();
        let to = usual.or_else(tab).or_else(own);
        let to = to.or_else(|| tour.first().copied())?;
        let mut named = self.parts.drawn.parts.iter();
        let name = match part {
            Part::Over(layer) => {
                let mut floating = self.parts.drawn.floating.iter();
                floating.find(|(l, _)| *l == layer).map(|(_, n)| n)
            }
            _ => named.find(|(p, ..)| *p == part).map(|(.., n)| n),
        };
        Some(Place {
            part,
            name: name.cloned().unwrap_or_default(),
            to,
        })
    }

    /// All parts with something for the keyboard, in the order of the round.
    fn places(&self, ctx: &Context) -> Vec<Place> {
        let round = Round {
            stops: &self.stops,
            marks: &self.marks,
            used: &self.last_in,
        };
        let drawn = &self.parts.drawn;
        let mut tours: Vec<(Part, Vec<Id>)> = Vec::new();
        for id in round.tour(None) {
            let Some(part) = self.part_of(ctx, id) else {
                continue;
            };
            match tours.iter_mut().find(|(p, _)| *p == part) {
                Some((_, ids)) => ids.push(id),
                None => tours.push((part, vec![id])),
            }
        }
        // What floats over which panel's view, from the top down.
        let rect = |id: &Id| ctx.read_response(*id).map(|r| r.rect);
        let mut floating: Vec<(Rect, Part)> = (tours.iter())
            .filter(|(part, _)| matches!(part, Part::Over(_)))
            .filter_map(|(part, ids)| {
                Some((ids.iter().filter_map(rect).reduce(Rect::union)?, *part))
            })
            .collect();
        floating.sort_by(|(a, _), (b, _)| a.min.y.total_cmp(&b.min.y));

        let mut order = vec![
            Part::Menus,
            Part::Projects,
            Part::Scripts,
            Part::News,
            Part::Tools,
            Part::LeftBar,
        ];
        // The views and what is round them, then the panels about them.
        let mut panels = Vec::new();
        for (part, ..) in &drawn.parts {
            let Part::Panel(panel) = part else { continue };
            if drawn.view_in(*panel).is_none() {
                panels.push(*part);
                continue;
            }
            order.push(*part);
            let views = drawn.views.iter().filter(|v| v.panel == Some(*panel));
            order.extend(views.map(|v| Part::View(v.id)));
            let over = |(rect, _): &&(Rect, Part)| drawn.view_under(*rect) == Some(*panel);
            order.extend(floating.iter().filter(over).map(|(_, part)| *part));
        }
        order.push(Part::Palette);
        order.extend(panels);
        // (Anything that lies over no view.)
        let rest = tours.iter().map(|(part, _)| *part);
        let rest = rest.filter(|p| *p != Part::Status && !order.contains(p));
        let rest: Vec<Part> = rest.collect();
        order.extend(rest);

        let mut places: Vec<Place> = (order.into_iter())
            .filter_map(|part| match part {
                Part::View(id) => {
                    // (It says its own name.)
                    let name = String::new();
                    Some(Place { part, name, to: id })
                }
                _ => {
                    let tour = tours.iter().find(|(p, _)| *p == part)?;
                    self.place(ctx, part, &tour.1)
                }
            })
            .collect();
        for scope in self.scopes.iter().filter(|s| s.kind == Kind::Beside) {
            let first = scope.stops.first().map(|s| s.id);
            if let Some(to) = scope.last.or(scope.title).or(first) {
                let (part, name) = (Part::Over(scope.layer), String::new());
                places.push(Place { part, name, to });
            }
        }
        let status = tours.iter().find(|(p, _)| *p == Part::Status);
        places.extend(status.and_then(|(part, tour)| self.place(ctx, *part, tour)));
        places
    }

    /// As a frame ends: carries out what a key asked for, or the search. The
    /// keyboard gets there as the next frame begins.
    pub(super) fn go_where_asked(&mut self, ctx: &Context, focused: &mut Option<Id>) {
        let to = match self.parts.asked.take() {
            Some(Asked::RightClick(_)) => {
                self.parts.nothing = !self.parts.answered;
                ctx.request_repaint();
                None
            }
            Some(Asked::Part(steps)) => self.other_part(ctx, *focused, steps),
            Some(Asked::Menus) => {
                let places = self.places(ctx);
                let menus = places.into_iter().find(|p| p.part == Part::Menus);
                menus.map(|mut menus| {
                    // (Always the first: somebody learns the way once.)
                    let mut stops = self.stops.iter().map(|s| s.id);
                    let first = |id: &Id| self.parts.drawn.part_of(*id) == Some(Part::Menus);
                    menus.to = stops.find(first).unwrap_or(menus.to);
                    self.parts.press = true;
                    menus
                })
            }
            None => self.goal_reached(ctx),
        };
        let Some(place) = to else { return };
        for bar in self.scopes.iter_mut().filter(|s| s.kind == Kind::Bar) {
            bar.front = place.part == Part::News;
        }
        self.parts.arrived = Some(place.name).filter(|name| !name.is_empty());
        self.next = Some(place.to);
        *focused = Some(place.to);
        self.led = true;
        self.back = None;
        self.by_mouse = false;
        ctx.request_repaint();
    }

    /// The place `steps` parts on from where the keyboard is, or, when that is
    /// nowhere, from the panel in use.
    fn other_part(&self, ctx: &Context, focused: Option<Id>, steps: i32) -> Option<Place> {
        let mut places = self.places(ctx);
        let count = i32::try_from(places.len()).ok().filter(|n| *n > 0)?;
        let at = |part: Part| places.iter().position(|p| p.part == part);
        let here = focused.and_then(|id| at(self.part_of(ctx, id)?));
        // (A window one works beside is no part of the window.)
        let beside = || {
            let scope = self
                .scopes
                .iter()
                .rfind(|s| focused.is_some_and(|id| s.has(id)));
            at(Part::Over(scope?.layer))
        };
        let in_use = || {
            let chosen = self.parts.keys_go_to(&self.parts.drawn);
            let panel = chosen.map(Part::Panel).filter(|_| {
                let held = |panel| self.parts.drawn.view_in(panel).is_some();
                !chosen.is_some_and(held)
            });
            let view = || self.view_to_go_to(&self.parts.drawn, true).map(Part::View);
            at(panel.or_else(view)?)
        };
        let to = match here.or_else(beside).or_else(in_use) {
            Some(at) => i32::try_from(at).ok()? + steps,
            None if steps > 0 => 0,
            None => -1,
        };
        let to = usize::try_from(to.rem_euclid(count)).ok()?;
        Some(places.swap_remove(to))
    }

    /// The place the search asked for, once it is there.
    fn goal_reached(&mut self, ctx: &Context) -> Option<Place> {
        let (goal, tries) = self.parts.goal.take()?;
        let there = |id: Id| {
            let widget = ctx.viewport(|v| v.this_pass.widgets.get(id).copied());
            widget.is_some_and(|w| usable(&w))
        };
        let place = |to: Id| {
            let (part, name) = (Part::View(to), String::new());
            Some(Place { part, name, to })
        };
        let found = match &goal {
            Goal::Control(id) => place(*id).filter(|p| there(p.to)),
            Goal::Named(panel, name) => {
                let inside = Part::Panel(*panel);
                let mut fields = self.parts.fields.iter();
                let found = fields
                    .find(|f| f.name == *name && self.parts.drawn.part_of(f.id) == Some(inside));
                let found = found.map(|f| f.id).filter(|id| there(*id));
                if found.is_none() && self.parts.reading == Reading::No {
                    self.parts.reading = Reading::Asked;
                }
                found.and_then(place)
            }
            Goal::Panel(panel) => {
                let view = self.parts.drawn.view_in(*panel).map(Part::View);
                let part = view.unwrap_or(Part::Panel(*panel));
                self.places(ctx).into_iter().find(|p| p.part == part)
            }
        };
        if found.is_some() {
            return found;
        }
        ctx.request_repaint();
        if tries > 0 {
            self.parts.goal = Some((goal, tries - 1));
            return None;
        }
        // The panel at least, and a word about it.
        let Goal::Named(panel, name) = goal else {
            return None;
        };
        self.parts.missed = Some(name);
        let part = Part::Panel(panel);
        self.places(ctx).into_iter().find(|p| p.part == part)
    }

    /// Whether the stops of the window have to be known as this frame ends.
    pub(super) fn parts_are_wanted(&self) -> bool {
        self.parts.asked.is_some() || self.parts.goal.is_some() || self.parts.reading != Reading::No
    }

    /// Before a frame: has the toolkit make a reader's tree for this one
    /// frame, if the names in sight are asked for and nobody reads it.
    pub(super) fn begin_reading(&mut self, ctx: &Context) {
        if self.parts.reading == Reading::Asked {
            self.parts.reading = match self.parts.read {
                true => Reading::Along,
                false => {
                    ctx.enable_accesskit();
                    Reading::Once
                }
            };
        }
    }

    /// As the frame has begun, the tree is being made: no more after it.
    pub(super) fn one_tree_only(&self, ctx: &Context) {
        if self.parts.reading == Reading::Once {
            ctx.disable_accesskit();
        }
    }

    pub(super) fn note_reader(&mut self, listened_to: bool) {
        self.parts.read = listened_to && self.parts.reading != Reading::Once;
    }

    /// Takes the names of the fields in sight out of the tree `update`, which
    /// goes no further if it was made for that.
    pub(super) fn read_names(&mut self, update: &mut Option<TreeUpdate>) {
        if !matches!(self.parts.reading, Reading::Once | Reading::Along) {
            return;
        }
        if let Some(update) = update {
            let nodes: HashMap<NodeId, &egui::accesskit::Node> =
                update.nodes.iter().map(|(id, n)| (*id, n)).collect();
            let words = |id: &NodeId| {
                let node = nodes.get(id)?;
                let words = node.label().or(node.value());
                words.map(|w| w.trim().trim_end_matches(':').to_string())
            };
            let mut seen = HashSet::new();
            let fields = self.stops.iter().filter_map(|stop| {
                let id = stop.id.accesskit_id();
                let node = nodes.get(&id).filter(|n| is_field(n.role()))?;
                let name = match node.labelled_by() {
                    [] => words(&id).filter(|_| node.label().is_some()),
                    by => by.iter().find_map(words),
                };
                let name = name.filter(|n| !n.is_empty())?;
                let place = self.parts.drawn.part_of(stop.id);
                let place = match place {
                    Some(place) => self.name_of(place),
                    None => String::new(),
                };
                // (Of many alike, the first.)
                seen.insert((name.clone(), place.clone())).then_some(Field {
                    id: stop.id,
                    name,
                    place,
                })
            });
            self.parts.fields = fields.collect();
        }
        if self.parts.reading == Reading::Once {
            *update = None;
        }
        self.parts.reading = Reading::No;
    }

    fn name_of(&self, part: Part) -> String {
        let mut named = self.parts.drawn.parts.iter();
        let named = named.find(|(p, ..)| *p == part);
        named.map(|(.., name)| name.clone()).unwrap_or_default()
    }

    /// Draws the thin line round the panel whose keys count, where that
    /// matters: a panel with keys of its own is in sight, beside others.
    pub(super) fn draw_line(&self, ctx: &Context) {
        let drawn = &self.parts.drawn;
        let own = [Panel::UvEditor, Panel::MaterialGraph];
        if !own.iter().any(|panel| drawn.shows(*panel)) {
            return;
        }
        let chosen = self.parts.keys_go_to(drawn);
        let Some(rect) = chosen.and_then(|panel| drawn.rect_of(panel)) else {
            return;
        };
        let accent = crate::theme::accent(ctx).colors();
        ctx.layer_painter(LayerId::background()).rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, accent.light),
            egui::StrokeKind::Inside,
        );
    }

    /// Where the frame goes round a view: inside it, as it has no room
    /// outside.
    pub(super) fn frame_of_view(&self, id: Id) -> Option<(LayerId, Rect)> {
        let view = self.parts.drawn.views.iter().find(|v| v.id == id)?;
        Some((view.layer, view.rect.shrink(1.0)))
    }
}

/// What holds something one changes.
fn is_field(role: Role) -> bool {
    matches!(
        role,
        Role::SpinButton
            | Role::Slider
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::ComboBox
            | Role::CheckBox
            | Role::Switch
            | Role::ColorWell
    )
}

/// `key` going down, or up again.
fn tap(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Makes the event at `at` a press of what has the keyboard. (Down and up: a
/// key that never comes up counts as held, and is heard once.)
fn press(events: &mut Vec<Event>, at: usize) {
    events[at] = tap(Key::Enter, true);
    events.insert(at + 1, tap(Key::Enter, false));
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
