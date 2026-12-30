//! How the keyboard is kept ([`super`] says what for): what the plugin does
//! before, at the start and at the end of each frame.

use super::tree::{self, Notes};
use super::{Keeper, Kind, PATIENCE, Scope, Stop, TRAIL};
use egui::accesskit::NodeId;
use egui::{
    Context, Event, FullOutput, Id, Key, LayerId, Modifiers, Pos2, Rect, Ui, Vec2, ViewportId, vec2,
};
use std::collections::{HashMap, HashSet};

impl Scope {
    fn has(&self, id: Id) -> bool {
        self.title == Some(id) || self.stops.iter().any(|s| s.id == id)
    }

    /// The stop `steps` further than what has the keyboard (or had it last),
    /// round and round.
    fn stop_after(&self, focused: Option<Id>, steps: i32) -> Option<Id> {
        let count = i32::try_from(self.stops.len()).ok().filter(|n| *n > 0)?;
        let on = |id: Option<Id>| self.stops.iter().position(|s| Some(s.id) == id);
        let at = on(focused).or_else(|| on(self.last));
        let to = match at {
            Some(at) => i32::try_from(at).ok()? + steps,
            None if steps > 0 => steps - 1,
            None => steps,
        };
        let to = usize::try_from(to.rem_euclid(count)).ok()?;
        self.stops.get(to).map(|s| s.id)
    }

    /// The nearest stop from `from` in direction `towards`, if there is one.
    fn stop_towards(&self, from: Rect, towards: Vec2) -> Option<Id> {
        let apart = |a: egui::Rangef, b: egui::Rangef| {
            let over = a.intersection(b).span();
            if over >= 0.5 * a.span().min(b.span()) {
                0.0
            } else {
                a.center() - b.center()
            }
        };
        let mut best: Option<(f32, Id)> = None;
        for stop in &self.stops {
            let way = vec2(
                apart(stop.rect.x_range(), from.x_range()),
                apart(stop.rect.y_range(), from.y_range()),
            );
            let along = way.normalized().dot(towards);
            if along < 0.5_f32.sqrt() {
                continue;
            }
            let score = way.length() / (along * along);
            if best.is_none_or(|(least, _)| score < least) {
                best = Some((score, stop.id));
            }
        }
        best.map(|(_, id)| id)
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
                    self.by_keys = false;
                    self.framing = false;
                }
                Event::Key { pressed: true, .. } | Event::AccessKitActionRequest(_) => {
                    self.by_keys = true;
                    self.framing |= !typing || tab(event).is_some();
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
        let esc = |e: &Event| matches!(e, Event::Key { key: Key::Escape, pressed: true, modifiers, .. } if !modifiers.any());
        if input.events.iter().any(esc) {
            self.escaped = Some(pass);
            for bar in self.scopes.iter_mut().filter(|s| s.kind == Kind::Bar) {
                bar.front = false;
            }
        }
        let focused = self.next.or_else(|| ctx.memory(|m| m.focused()));
        if focused.is_none() {
            self.put_off = after_opening(&mut input.events);
            if !self.put_off.is_empty() {
                ctx.request_repaint();
            }
        }
        let Some(holder) = self.holder(focused) else {
            return;
        };
        if self.scopes[holder].kind == Kind::List {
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
        let focused = self.next.or_else(|| ctx.memory(|m| m.focused()));
        let mut to = self.next.take();
        if let Some((towards, from)) = self.arrow.take() {
            to = to.or_else(|| self.kept_in(&ctx, focused, from, towards));
        }
        self.notes = Notes::default();
        self.backwards.clear();
        let steps = std::mem::take(&mut self.steps);
        if steps != 0
            && let Some(at) = self.holder(focused)
        {
            to = self.scopes[at].stop_after(focused, steps).or(to);
            self.scopes[at].front = true;
            self.tabbed = Some(ctx.cumulative_pass_nr());
        }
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
        }
        self.close(pass, focused);
        self.find_stops(&ctx);
        self.go_back(&ctx, &mut focused);
        self.go_in(&mut focused);
        if self.next.is_some() {
            ctx.request_repaint();
        }
        self.remember(focused, pass);
        self.had = focused;
        self.arrow = arrow.zip(focused);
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
    }
}

/// Whether the keyboard can stop at `widget`.
fn usable(widget: &egui::WidgetRect) -> bool {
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
        scope.stop_towards(from_rect, towards).or(Some(from))
    }

    /// Notes where the keyboard can stop in all that is open.
    fn find_stops(&mut self, ctx: &Context) {
        if self.scopes.is_empty() {
            return;
        }
        ctx.viewport(|v| {
            for scope in &mut self.scopes {
                let title = scope.title;
                // (A pop-up takes clicks between its entries, too.)
                let whole = scope.layer.id.with("move");
                let stops = v.this_pass.widgets.get_layer(scope.layer);
                let part = scope.part;
                let stops = stops
                    .filter(|w| part.is_none_or(|part| part.contains_rect(w.rect)))
                    .filter(|w| usable(w) && w.rect.is_positive())
                    .filter(|w| Some(w.id) != title && w.id != whole)
                    .map(|w| Stop {
                        id: w.id,
                        rect: w.rect,
                    });
                scope.stops = stops.collect();
                for (layer, place) in &self.backwards {
                    if *layer == scope.layer {
                        turn_round(&mut scope.stops, *place);
                    }
                }
            }
        });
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

    /// Keeps what has the keyboard now for later.
    fn remember(&mut self, focused: Option<Id>, pass: u64) {
        if let Some(id) = focused
            && self.moved.is_none_or(|(was, _)| was != id)
        {
            self.moved = Some((id, pass));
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

    /// Draws the frame round what has the keyboard in something open, if a
    /// key was used and nothing drew one.
    fn draw_frame(&self, ctx: &Context, focused: Option<Id>, pass: u64) {
        let Some(id) = focused.filter(|_| self.framing && self.framed != Some(pass)) else {
            return;
        };
        let Some(scope) = self.scopes.iter().rfind(|s| s.has(id)) else {
            return;
        };
        if matches!(scope.kind, Kind::Own | Kind::List) {
            return;
        }
        let widget = ctx.viewport(|v| v.this_pass.widgets.get(id).copied());
        let Some(widget) = widget.filter(|w| w.interact_rect.is_positive()) else {
            return;
        };
        let painter = ctx.layer_painter(scope.layer);
        crate::dialog::draw_keyboard_frame(&painter, widget.interact_rect.expand(2.0));
    }
}
