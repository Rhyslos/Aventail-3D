//! How the keyboard is kept ([`super`] says what for): what the plugin does
//! before, at the start and at the end of each frame.

use super::round::{self, Marks, Round, Stop};
use super::tree::{self, Notes};
use super::{Keeper, Kind, PATIENCE, Scope, TRAIL};
use egui::accesskit::{Action, NodeId};
use egui::{
    Context, Event, FullOutput, Id, Key, LayerId, Modifiers, Order, Pos2, Rect, Ui, Vec2,
    ViewportId,
};
use std::collections::{HashMap, HashSet};

impl Scope {
    pub(super) fn has(&self, id: Id) -> bool {
        self.title == Some(id) || self.stops.iter().any(|s| s.id == id)
    }
}

/// Puts the stops in `place`, which stand one after the other, the other way
/// round.
fn turn_round(stops: &mut [Stop], place: Rect) {
    let inside = |s: &Stop| place.expand(1.0).contains(s.rect.center());
    let Some(first) = stops.iter().position(inside) else {
        return;
    };
    let count = stops[first..].iter().take_while(|s| inside(s)).count();
    stops[first..first + count].reverse();
}

/// `Tab` (`1`) or `Shift + Tab` (`-1`), pressed.
fn tab(event: &Event) -> Option<i32> {
    match event {
        Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers,
            ..
        } if !modifiers.any() => Some(1),
        Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers,
            ..
        } if modifiers.shift_only() => Some(-1),
        _ => None,
    }
}

/// Which way an arrow pressed in `events` goes.
fn arrow(events: &[Event]) -> Option<Vec2> {
    events.iter().find_map(|e| match e {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if !modifiers.any() => match key {
            Key::ArrowUp => Some(Vec2::UP),
            Key::ArrowDown => Some(Vec2::DOWN),
            Key::ArrowLeft => Some(Vec2::LEFT),
            Key::ArrowRight => Some(Vec2::RIGHT),
            _ => None,
        },
        _ => None,
    })
}

/// The key that moves inside a set, if `event` is one.
fn inside_key(event: &Event) -> Option<Key> {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if !modifiers.any()
            && (round::towards(*key).is_some() || matches!(key, Key::Home | Key::End)) =>
        {
            Some(*key)
        }
        _ => None,
    }
}

/// Whether `event` writes or takes away text.
fn writes(event: &Event) -> bool {
    match event {
        Event::Text(_) | Event::Paste(_) | Event::Cut | Event::Ime(_) => true,
        Event::Key {
            key, pressed: true, ..
        } => matches!(key, Key::Backspace | Key::Delete),
        _ => false,
    }
}

/// Whether `event` is `key`, pressed alone.
fn alone(event: &Event, key: Key) -> bool {
    matches!(event, Event::Key { key: k, pressed: true, modifiers, .. }
        if *k == key && !modifiers.any())
}

/// Whether `event` is a key that opens something the next keys are meant
/// for: Space the search, B the shape list, E the tool menu.
fn opens(event: &Event) -> bool {
    matches!(event, Event::Key {
        key: Key::Space | crate::shape_picker::SHAPE_LIST_KEY | crate::tool_menu::TOOL_MENU_KEY,
        pressed: true,
        modifiers,
        ..
    } if !modifiers.command && !modifiers.ctrl)
}

/// Takes what is pressed after a key that [`opens`] something out of
/// `events`: it is meant for that. (On a slow frame, and always when a
/// program types for a person, they come together.)
pub(super) fn after_opening(events: &mut Vec<Event>) -> Vec<Event> {
    let Some(at) = events.iter().position(opens) else {
        return Vec::new();
    };
    // What the key itself types belongs to it.
    let own = match events.get(at) {
        Some(Event::Key { key, .. }) => key.symbol_or_name().to_lowercase(),
        _ => String::new(),
    };
    let mut later = Vec::new();
    let mut keys = HashSet::new();
    let mut place = 0;
    let mut own_text = true;
    events.retain(|event| {
        place += 1;
        if place <= at + 1 {
            return true;
        }
        let goes = match event {
            Event::Text(text) if own_text && (text == " " || text.to_lowercase() == own) => {
                own_text = false;
                false
            }
            Event::Key {
                key, pressed: true, ..
            } => {
                own_text = false;
                keys.insert(*key);
                true
            }
            Event::Key { key, .. } => keys.contains(key),
            Event::Text(_) | Event::Ime(_) | Event::Paste(_) => true,
            _ => false,
        };
        if goes {
            later.push(event.clone());
        }
        !goes
    });
    later
}

impl Keeper {
    /// Which of the things open the keyboard belongs to.
    fn holder(&self, focused: Option<Id>) -> Option<usize> {
        let top = self.scopes.len().checked_sub(1)?;
        if let Some(id) = focused {
            let at = self.scopes.iter().rposition(|s| s.has(id));
            if at.is_some() {
                return at;
            }
            // A list's keys are its own wherever the keyboard is; nothing
            // behind a question can be used.
            let first = matches!(self.scopes[top].kind, Kind::List | Kind::Question);
            return first.then_some(top);
        }
        self.scopes.iter().rposition(|s| s.front)
    }

    /// What was used last, a key or the mouse. `typing`: a text field has
    /// the keyboard.
    fn note_hands(&mut self, events: &[Event], typing: bool) {
        for event in events {
            match event {
                Event::PointerButton { pressed: true, .. } | Event::Touch { .. } => {
                    self.by_mouse = true;
                    self.by_keys = false;
                    self.framing = false;
                }
                Event::Key { pressed: true, .. } | Event::AccessKitActionRequest(_) => {
                    self.by_keys = true;
                    self.framing |= !typing || tab(event).is_some();
                    if let Event::AccessKitActionRequest(asked) = event {
                        self.by_mouse &= asked.action != Action::Focus;
                    }
                }
                _ => {}
            }
        }
    }

    /// The mouse was pressed on `layer`: the keyboard is that window's.
    fn clicked(&mut self, at: Pos2, layer: Option<LayerId>, focused: Option<Id>) {
        if focused.is_none() {
            self.trail.clear();
            self.back = None;
        }
        let on = |s: &Scope| Some(s.layer) == layer && s.part.is_none_or(|part| part.contains(at));
        if self.scopes.iter().any(on) {
            for scope in &mut self.scopes {
                scope.front = on(scope);
            }
            return;
        }
        // A menu opened later than a window is that window's.
        let later = |s: &Scope| layer.is_some_and(|l| !s.under.contains(&l));
        for scope in &mut self.scopes {
            let keeps = scope.kind == Kind::Question || later(scope);
            scope.front &= keeps && scope.kind != Kind::Bar;
        }
    }

    /// Lets go of what has closed, and has the keyboard go back.
    fn close(&mut self, pass: u64, focused: Option<Id>) {
        let (open, closed): (Vec<Scope>, Vec<Scope>) = std::mem::take(&mut self.scopes)
            .into_iter()
            .partition(|s| s.seen == pass);
        self.scopes = open;
        for scope in closed.into_iter().rev() {
            // What lay under it is in front again.
            if let Some(under) = self.scopes.last_mut().filter(|s| s.kind != Kind::Bar) {
                under.front = true;
            }
            let had = focused.map_or(scope.front || scope.last.is_some(), |id| scope.has(id));
            if had && self.by_keys {
                self.back = Some((scope.before, PATIENCE));
            }
        }
    }

    /// While the keyboard goes back: the latest place that is still there.
    /// (Not at once the right one, it may be: a menu's entry goes with its
    /// menu, and the menu's button is next.)
    fn go_back(&mut self, ctx: &Context, focused: &mut Option<Id>) {
        let Some((mut places, left)) = self.back.take() else {
            return;
        };
        let there = |id: Id| {
            let widget = ctx.viewport(|v| v.this_pass.widgets.get(id).copied());
            widget.is_some_and(|w| usable(&w))
        };
        if !focused.is_some_and(there) {
            *focused = None;
            while let Some(id) = places.pop() {
                if there(id) {
                    *focused = Some(id);
                    self.next = Some(id);
                    self.led = true;
                    break;
                }
            }
        }
        self.back = (left > 1).then_some((places, left - 1));
    }

    /// The first place for the keyboard in what has just opened.
    fn first_place(&self, scope: &Scope) -> Option<Id> {
        let offered = |rather: bool| {
            scope
                .offered
                .filter(|(_, r)| *r || !rather)
                .map(|(id, _)| id)
        };
        let first = scope.stops.first().map(|s| s.id);
        match scope.kind {
            Kind::Question => offered(false).or(scope.title).or(first),
            Kind::Window | Kind::Beside if self.by_keys => offered(true).or(scope.title).or(first),
            Kind::PopUp if self.by_keys => offered(true).or(first),
            // The mouse needs nothing: the first `Tab` goes to the first stop.
            Kind::Window | Kind::Beside | Kind::PopUp | Kind::List | Kind::Own | Kind::Bar => None,
        }
    }
}

impl egui::Plugin for Keeper {
    fn debug_name(&self) -> &'static str {
        "focus"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        if input.viewport_id != ViewportId::ROOT {
            return;
        }
        if !self.put_off.is_empty() {
            let new = std::mem::replace(&mut input.events, std::mem::take(&mut self.put_off));
            input.events.extend(new);
        }
        self.note_hands(&input.events, ctx.text_edit_focused());
        let uses = |e: &Event| {
            matches!(
                e,
                Event::Key { pressed: true, .. }
                    | Event::PointerButton { .. }
                    | Event::AccessKitActionRequest(_)
            )
        };
        let pass = ctx.cumulative_pass_nr();
        if input.events.iter().any(uses) {
            self.used = Some(pass);
        }
        let sent = |e: &Event| matches!(e, Event::AccessKitActionRequest(asked) if asked.action == Action::Focus);
        if input.events.iter().any(sent) {
            self.sent = Some(pass);
        }
        if input.events.iter().any(|e| alone(e, Key::Escape)) {
            self.escaped = Some(pass);
            for bar in self.scopes.iter_mut().filter(|s| s.kind == Kind::Bar) {
                bar.front = false;
            }
        }
        self.press_what_was_reached(&mut input.events);
        self.begin_reading(ctx);
        let mut focused = self.next.or_else(|| ctx.memory(|m| m.focused()));
        self.view_used(&input.events, focused);
        let dragging = ctx.input(|i| i.pointer.any_down());
        self.take_part_keys(&mut input.events, focused, dragging);
        if ctx.text_edit_focused() && input.events.iter().any(writes) {
            self.written = focused;
        }
        let free = focused.is_none_or(|id| self.is_view(id));
        if free {
            self.put_off.splice(0..0, after_opening(&mut input.events));
        }
        if !self.put_off.is_empty() {
            ctx.request_repaint();
        }
        let holder = self.holder(focused);
        self.keys_in_a_menu(ctx, &mut input.events, holder, focused);
        if holder.is_some_and(|at| self.scopes[at].kind == Kind::List) {
            for event in &mut input.events {
                let Some(way) = tab(event) else { continue };
                if let Event::Key { key, modifiers, .. } = event {
                    *key = if way > 0 {
                        Key::ArrowDown
                    } else {
                        Key::ArrowUp
                    };
                    *modifiers = Modifiers::NONE;
                }
            }
            return;
        }
        if let Some(id) = focused {
            // Inside a set the arrows are its own.
            let stops = holder.map_or(&self.stops, |at| &self.scopes[at].stops);
            let round = Round {
                stops,
                marks: &self.marks,
                used: &self.last_in,
            };
            let mut at = id;
            input.events.retain(|event| {
                let to = inside_key(event).and_then(|key| round.inside(at, key));
                at = to.unwrap_or(at);
                to.is_none()
            });
            if at != id {
                self.next = Some(at);
                focused = Some(at);
            }
        }
        // In the window itself, `Tab` with the keyboard on nothing, or on a
        // view, is the app's own key.
        let own = |id| self.writes_tabs.contains(&id) || self.is_view(id);
        let in_window = focused.is_some_and(|id| !own(id));
        if holder.is_none() && !in_window {
            if focused.is_none() && input.events.iter().any(|e| tab(e).is_some()) {
                self.free_tab = Some(pass);
            }
            return;
        }
        input.events.retain(|event| match tab(event) {
            Some(way) => {
                self.steps += way;
                false
            }
            None => true,
        });
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        // (Not in `input_hook`: a field has to see that it was given the
        // keyboard this frame.)
        let ctx = ui.ctx().clone();
        if ctx.viewport_id() != ViewportId::ROOT {
            return;
        }
        self.one_tree_only(&ctx);
        let focused = self.next.or_else(|| ctx.memory(|m| m.focused()));
        let mut to = self.next.take();
        // A view uses no keys itself: no arrow leads away from it, and Esc is
        // the app's.
        let on_view = self.had.filter(|id| self.is_view(*id));
        if let Some(view) = on_view {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            let clicked = ctx.input(|i| i.pointer.any_pressed());
            if to.is_none() && !clicked && self.escaped == Some(ctx.cumulative_pass_nr()) {
                to = Some(view);
            }
        }
        if let Some((towards, from)) = self.arrow.take() {
            to = to.or_else(|| self.kept_in(&ctx, focused, from, towards));
        }
        let pass = ctx.cumulative_pass_nr();
        let steps = std::mem::take(&mut self.steps);
        if steps != 0 {
            let holder = self.holder(focused);
            let (stops, last) = match holder {
                Some(at) => (&self.scopes[at].stops, self.scopes[at].last),
                None => (&self.stops, None),
            };
            let round = Round {
                stops,
                marks: &self.marks,
                used: &self.last_in,
            };
            to = round.after(focused, last, steps).or(to);
            if let Some(at) = holder {
                self.scopes[at].front = true;
            }
            self.tabbed = Some(pass);
        }
        // Esc took the keyboard off something in the window itself: that is
        // all it does.
        if self.escaped == Some(pass)
            && let Some(had) = self.had
            && on_view.is_none()
            && ctx.memory(|m| m.focused()).is_none()
        {
            let over = self.scopes.iter().rfind(|s| s.has(had));
            if over.is_none_or(|s| s.kind == Kind::Bar) {
                self.left_by_escape = Some(pass);
            }
        }
        self.notes = Notes::default();
        self.marks = Marks::default();
        self.parts.begin();
        self.led = false;
        self.menus.clear();
        self.backwards.clear();
        if let Some(id) = to {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if ctx.viewport_id() != ViewportId::ROOT {
            return;
        }
        let pass = ctx.cumulative_pass_nr();
        let mut focused = ctx.memory(|m| m.focused());
        let (pressed, arrow) = ctx.input(|i| {
            let at = i.pointer.any_pressed().then(|| i.pointer.interact_pos());
            (at.flatten(), arrow(&i.events))
        });
        if let Some(at) = pressed {
            self.clicked(at, ctx.layer_id_at(at), focused);
            // Whoever uses the mouse needs it only in a text: a view that had
            // it and is clicked would keep the app's keys from working.
            let text = |id| egui::TextEdit::load_state(&ctx, id).is_some();
            let open = |id| self.scopes.iter().any(|s| s.has(id));
            if let Some(id) = focused.filter(|id| !text(*id) && !open(*id)) {
                ctx.memory_mut(|m| m.surrender_focus(id));
                focused = None;
            }
            self.part_clicked(at, ctx.layer_id_at(at));
        }
        // `Tab` in the middle of a drag in the view is nobody's: the toolkit
        // gives the keyboard to the first thing there is.
        let dragging = ctx.input(|i| i.pointer.any_down()) && self.free_tab == Some(pass);
        if let Some(id) = focused.filter(|_| dragging && self.had.is_none()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
            focused = None;
        }
        self.close(pass, focused);
        let on_something = focused.or(self.had).filter(|id| !self.is_view(*id));
        self.find_stops(&ctx, on_something.is_some() || self.parts_are_wanted());
        self.note_reader(super::listened_to(&ctx));
        self.go_back(&ctx, &mut focused);
        self.go_in(&mut focused);
        self.keep_it(&ctx, &mut focused, pass);
        self.go_where_asked(&ctx, &mut focused);
        if self.next.is_some() {
            ctx.request_repaint();
        }
        self.remember(focused, pass);
        if let Some(id) = focused.filter(|_| focused != self.had) {
            self.part_focused(&ctx, id);
        }
        self.had = focused;
        self.arrow = arrow.zip(focused);
        self.draw_line(&ctx);
        self.draw_frame(&ctx, focused, pass);
        self.note_what_floats(&ctx);
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        let Some(update) = &mut output.platform_output.accesskit_update else {
            return;
        };
        tree::finish(update, &self.notes);
        if let Some(lit) = self.lit.take() {
            update.focus = lit;
        }
        // What had the keyboard may have closed in this very frame: a reader
        // that is sent to something that isn't there ends the app.
        if !update.nodes.iter().any(|(id, _)| *id == update.focus)
            && let Some(tree) = &update.tree
        {
            update.focus = tree.root;
        }
        self.read_names(&mut output.platform_output.accesskit_update);
    }
}

/// How large something is, in square points, that others lie over: a view.
const VIEW: f32 = 40_000.0;

/// Whether the keyboard can stop at `widget`.
pub(super) fn usable(widget: &egui::WidgetRect) -> bool {
    widget.enabled && widget.sense.is_focusable()
}

impl Keeper {
    /// Where an arrow should have gone that took the keyboard `from` something
    /// open on to what lies behind it.
    fn kept_in(&self, ctx: &Context, focused: Option<Id>, from: Id, towards: Vec2) -> Option<Id> {
        let focused = focused.filter(|id| *id != from)?;
        let scope = self.scopes.iter().rfind(|s| s.has(from))?;
        let on = ctx.read_response(focused)?.layer_id;
        let behind = scope.under.contains(&on) || scope.part.is_some();
        if scope.has(focused) || !behind {
            return None;
        }
        let from_rect = ctx.read_response(from)?.rect;
        round::nearest(scope.stops.iter(), from, from_rect, towards).or(Some(from))
    }

    /// Notes where the keyboard can stop: in all that is open, and in the
    /// window itself, if the keyboard is `in_use` (the window can hold
    /// thousands of rows).
    pub(super) fn find_stops(&mut self, ctx: &Context, in_use: bool) {
        let layers = ctx.memory(|m| m.areas().visible_layer_ids());
        let layers: Vec<LayerId> = layers.into_iter().collect();
        ctx.viewport(|v| {
            let widgets = &v.this_pass.widgets;
            for scope in &mut self.scopes {
                let title = scope.title;
                // (A pop-up takes clicks between its entries, too, and the
                // toolkit's own title bar.)
                let id = scope.layer.id;
                let whole = [id.with("move"), id.with("__title_click")];
                let part = scope.part;
                let own = widgets
                    .get_layer(scope.layer)
                    .filter(|w| part.is_none_or(|part| part.contains_rect(w.rect)))
                    .filter(|w| Some(w.id) != title && !whole.contains(&w.id));
                scope.stops = self.marks.stops(own, widgets);
                for (_, place) in self.backwards.iter().filter(|(l, _)| *l == scope.layer) {
                    turn_round(&mut scope.stops, *place);
                }
            }
            if in_use {
                self.stops = self.window_stops(widgets, &layers);
            }
        });
        // (Not in there: it asks the toolkit again.)
        for scope in &mut self.scopes {
            round::tell_texts(ctx, &mut scope.stops);
        }
        round::tell_texts(ctx, &mut self.stops);
    }

    /// Where the keyboard can stop in the window itself, with `layers` over
    /// it.
    fn window_stops(&self, widgets: &egui::WidgetRects, layers: &[LayerId]) -> Vec<Stop> {
        let on = |layer: LayerId| {
            let whole = layer.id.with("move");
            let own = widgets.get_layer(layer).filter(|w| w.id != whole);
            let mut stops = self.marks.stops(own, widgets);
            for (_, place) in self.backwards.iter().filter(|(l, _)| *l == layer) {
                turn_round(&mut stops, *place);
            }
            stops
        };
        let window = LayerId::background();
        let mut all = on(window);
        // What lies over a view (the bars of tools) comes right after it.
        let mut over: Vec<(Rect, Vec<Stop>)> = layers
            .iter()
            .filter(|l| **l != window && l.order < Order::Tooltip)
            .filter(|l| !self.scopes.iter().any(|s| s.layer == **l))
            .filter_map(|layer| {
                let stops = on(*layer);
                let whole = stops.iter().map(|s| s.rect).reduce(Rect::union)?;
                Some((whole, stops))
            })
            .collect();
        over.sort_by(|(a, _), (b, _)| {
            (a.min.y.total_cmp(&b.min.y)).then(a.min.x.total_cmp(&b.min.x))
        });
        for (whole, stops) in over.into_iter().rev() {
            let view = |s: &Stop| s.rect.area() > VIEW && s.rect.contains(whole.center());
            let panel = self.parts.drawn.view_under(whole);
            let beside = |s: &Stop| panel.is_some_and(|p| self.parts.drawn.is_in(s.id, p));
            let at = all.iter().rposition(|s| view(s) || beside(s));
            let at = at.map_or(all.len(), |at| at + 1);
            all.splice(at..at, stops);
        }
        all
    }

    /// Where `Tab` stops now, and all that it and the arrows reach; what only
    /// the mouse needs.
    #[cfg(test)]
    pub(super) fn reached(&self, ctx: &Context) -> super::Reached {
        let layers = ctx.memory(|m| m.areas().visible_layer_ids());
        let layers: Vec<LayerId> = layers.into_iter().collect();
        let mut window = ctx.viewport(|v| self.window_stops(&v.prev_pass.widgets, &layers));
        round::tell_texts(ctx, &mut window);
        let over = self.scopes.iter().rfind(|s| s.kind != Kind::Bar);
        let round = Round {
            stops: over.map_or(&window, |s| &s.stops),
            marks: &self.marks,
            used: &self.last_in,
        };
        let tour = round.tour(None);
        let mut all: HashSet<Id> = tour.iter().copied().collect();
        // (F6 goes to a view.)
        all.extend(self.marks.views());
        let mut next = tour.clone();
        let keys = [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Home,
            Key::End,
        ];
        while let Some(at) = next.pop() {
            let inside = keys.iter().filter_map(|key| round.inside(at, *key));
            // (A list's fields are stops while the keyboard is in their row.)
            let list = round
                .stops
                .iter()
                .any(|s| s.block.is_some() || s.field && s.set.is_some());
            let beside = if list {
                round.tour(Some(at))
            } else {
                Vec::new()
            };
            for to in inside.chain(beside) {
                if all.insert(to) {
                    next.push(to);
                }
            }
        }
        super::Reached {
            tour,
            all,
            for_the_mouse: self.marks.skipped().clone(),
        }
    }

    /// Notes what floats over the window, and what opened each list, for the
    /// last look at the tree a screen reader gets.
    fn note_what_floats(&mut self, ctx: &Context) {
        if !super::listened_to(ctx) {
            return;
        }
        let layers = ctx.memory(|m| m.areas().visible_layer_ids());
        let whole = |layer: &LayerId| layer.id.with("move").accesskit_id();
        // (And the name of a window with the toolkit's own title bar.)
        let title = |layer: &LayerId| layer.id.with("__title_click").accesskit_id();
        self.notes.floating = layers.iter().map(whole).collect();
        self.notes.floating.extend(layers.iter().map(title));
        let lists: HashMap<Id, NodeId> = layers.iter().map(|l| (l.id, whole(l))).collect();
        self.notes.opened = ctx.viewport(|v| {
            let all = v.this_pass.widgets.layers();
            all.flat_map(|(_, widgets)| widgets.iter())
                .flat_map(|w| {
                    // (The names the toolkit gives a button's list, and a
                    // menu entry's.)
                    ["popup", "submenu"].map(|kind| (w.id.with(kind), w.id))
                })
                .chain(self.notes.openers.iter().copied())
                .filter_map(|(list, by)| Some((*lists.get(&list)?, by.accesskit_id())))
                .collect()
        });
    }

    /// Gives what has just opened the keyboard, and gives it to the title of
    /// a window whose part let go of it (Esc, or Enter in a number): `Tab`
    /// goes on from that part.
    fn go_in(&mut self, focused: &mut Option<Id>) {
        for at in 0..self.scopes.len() {
            // (In its first frame a window only finds its size: nothing in
            // it can be used yet.)
            if !self.scopes[at].new || self.scopes[at].stops.is_empty() {
                continue;
            }
            self.scopes[at].new = false;
            let has = focused.is_some_and(|id| self.scopes[at].has(id));
            if !has && let Some(id) = self.first_place(&self.scopes[at]) {
                self.next = Some(id);
                *focused = Some(id);
                self.back = None;
            }
        }
        if focused.is_none()
            && self.by_keys
            && let Some(had) = self.had
            && let Some(scope) = self.scopes.iter().rfind(|s| s.front)
            && scope.has(had)
            && matches!(scope.kind, Kind::Window | Kind::Beside | Kind::Question)
        {
            self.next = scope.title;
            *focused = scope.title;
        }
    }

    /// Has the keyboard stay when what it was on lets go of it, or goes away:
    /// it stays on a field after Enter, goes to what a field stood for (the
    /// row whose name was typed), or to what is next to a button that is
    /// gone. Esc lets go of a control, and ends typing in a field; whoever
    /// took up the field with the mouse has the app's own keys back.
    fn keep_it(&mut self, ctx: &Context, focused: &mut Option<Id>, pass: u64) {
        let Some(had) = self.had else { return };
        let there = |id: Id| {
            let widget = ctx.viewport(|v| v.this_pass.widgets.get(id).copied());
            widget.is_some_and(|w| usable(&w))
        };
        if focused.is_some() || !self.by_keys || self.by_mouse || self.back.is_some() {
            return;
        }
        // (The mouse let go of it: a button released somewhere else.)
        if ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_released()) {
            return;
        }
        if self.given_up == Some(pass) || self.next.is_some() {
            return;
        }
        // (A name typed over the view: the view has the keys again.)
        if self.from_view == Some(had) {
            let before = self.trail.iter().rev().find(|id| **id != had).copied();
            if let Some(view) = before.filter(|id| self.is_view(*id)) {
                self.next = Some(view);
                *focused = Some(view);
            }
            return;
        }
        let over = self.scopes.iter().rfind(|s| s.has(had)).map(|s| s.kind);
        if over.is_some_and(|kind| !matches!(kind, Kind::PopUp | Kind::Bar)) {
            return;
        }
        let heir = self.heirs.get(&had).copied().filter(|id| there(*id));
        // (In a pop-up the next Esc closes it, so it isn't kept there.)
        let typed = self.written == Some(had) && over != Some(Kind::PopUp);
        let ended = self.escaped == Some(pass) && !typed;
        let to = match heir {
            Some(heir) => Some(heir),
            // Off a control in the window, Esc leads back to the view.
            None if ended && over != Some(Kind::PopUp) => {
                self.view_to_go_to(&self.parts.drawn, false)
            }
            None if ended => None,
            None if there(had) => Some(had),
            None => self.beside(over),
        };
        if to.is_some() {
            self.next = to;
            *focused = to;
        }
        self.written = None;
    }

    /// What is nearest to where the keyboard was, now that nothing is there:
    /// in the same row or list, if that is still there. `over`: it was in
    /// something open.
    fn beside(&self, over: Option<Kind>) -> Option<Id> {
        let (rect, set) = self.was_at?;
        let scope = self.scopes.iter().rfind(|s| Some(s.kind) == over);
        let stops = scope.map_or(&self.stops, |s| &s.stops);
        let of = |s: &&Stop| s.set.map(|i| i.set());
        let own = |s: &&Stop| set.is_some() && of(s) == set;
        let far = |s: &&Stop| s.rect.center().distance_sq(rect.center());
        let nearest = |all: &mut dyn Iterator<Item = &Stop>| {
            all.map(|s| (far(&s), s.id))
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        nearest(&mut stops.iter().filter(own))
            .or_else(|| nearest(&mut stops.iter()))
            .map(|(_, id)| id)
    }

    /// Keeps what has the keyboard now for later.
    fn remember(&mut self, focused: Option<Id>, pass: u64) {
        if let Some(id) = focused
            && self.moved.is_none_or(|(was, _)| was != id)
        {
            self.moved = Some((id, pass));
        }
        if focused.is_some() && self.had.is_none() && self.by_keys {
            self.by_mouse = false;
        }
        if focused.is_none() {
            self.from_view = None;
        } else if self
            .had
            .is_none_or(|had| Some(had) != focused && self.is_view(had))
            && self.sent != Some(pass)
            && !self.led
        {
            let open = |id| self.scopes.iter().any(|s| s.has(id));
            self.from_view = focused.filter(|id| !open(*id) && !self.is_view(*id));
        }
        if self.written.is_some() && self.written != focused {
            self.written = None;
        }
        if let Some(id) = focused {
            let all = self.scopes.iter().flat_map(|s| &s.stops).chain(&self.stops);
            if let Some(stop) = all.into_iter().find(|s| s.id == id) {
                let set = stop.set.map(|i| i.set());
                self.was_at = Some((stop.rect, set));
                if let Some(set) = set.filter(|_| self.by_keys && !stop.field) {
                    self.last_in.insert(set, id);
                }
            }
        }
        match focused {
            Some(id) => {
                self.nowhere = 0;
                if self.trail.last() != Some(&id) {
                    self.trail.push(id);
                    let over = self.trail.len().saturating_sub(TRAIL);
                    self.trail.drain(..over);
                }
                for scope in &mut self.scopes {
                    if scope.stops.iter().any(|s| s.id == id) {
                        scope.last = Some(id);
                    }
                }
            }
            None => {
                self.nowhere = self.nowhere.saturating_add(1);
                if self.nowhere > PATIENCE {
                    self.trail.clear();
                }
            }
        }
    }

    /// Draws the frame round what has the keyboard, if a key was used and
    /// nothing drew one.
    fn draw_frame(&self, ctx: &Context, focused: Option<Id>, pass: u64) {
        let Some(id) = focused.filter(|_| self.framing && self.framed != Some(pass)) else {
            return;
        };
        let over = self.scopes.iter().rfind(|s| s.has(id));
        if over.is_some_and(|s| matches!(s.kind, Kind::Own | Kind::List)) {
            return;
        }
        let view = self.frame_of_view(id);
        let widget = ctx.viewport(|v| v.this_pass.widgets.get(id).copied());
        let widget = view.or(widget.map(|w| (w.layer_id, self.marks.shown(&w))));
        let Some((layer, shown)) = widget.filter(|(_, shown)| shown.is_positive()) else {
            return;
        };
        // (At the window's edge it stays in the window.)
        let around = if view.is_some() {
            shown
        } else {
            shown.expand(2.0)
        };
        let around = around.intersect(ctx.content_rect());
        let painter = ctx.layer_painter(layer);
        crate::dialog::draw_keyboard_frame(&painter, around);
    }
}
