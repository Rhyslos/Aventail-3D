//! The round `Tab` makes, in the window as in whatever is open over it, and
//! what is one stop of it ([decision
//! 0371](../../../../docs/decisions/0371-the-keyboard-kept.md)).
//!
//! A **set** is several things that belong together: a row of buttons, the
//! tabs of a panel, the cards of a shelf, the rows of a list. `Tab` stops at
//! it once, where the keyboard was in it last; the arrows, `Home` and `End`
//! move inside it. What uses the arrows itself (a number, a slider, a text)
//! stays a stop of its own in a row of buttons; in a list, only that of the
//! row the keyboard is on is one.
//!
//! **One of many** like parts with settings of their own (the levels of
//! detail) is gone through whole; the others are passed by, and up and down
//! go from one to the next on the first thing in each.

use egui::{Id, Key, LayerId, Rect, Vec2, vec2};
use std::collections::{HashMap, HashSet};

/// Somewhere the keyboard can stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stop {
    pub(super) id: Id,
    pub(super) rect: Rect,
    /// Whether it uses the arrows itself.
    pub(super) field: bool,
    pub(super) set: Option<InSet>,
    /// Which of many like parts it is in, if it isn't that part's first.
    pub(super) block: Option<InSet>,
}

/// What a stop is part of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct InSet {
    set: Id,
    /// The row it is in, in a list: its own id, if it is the row itself.
    row: Option<Id>,
}

impl InSet {
    pub(super) fn set(self) -> Id {
        self.set
    }

    pub(super) fn row(self) -> Option<Id> {
        self.row
    }
}

/// A row of a list, as it was drawn.
#[derive(Debug, Clone, Copy)]
struct Row {
    list: Id,
    chosen: bool,
}

/// What the parts of the window said about themselves this frame.
#[derive(Debug, Default)]
pub(super) struct Marks {
    /// What is in a set, and in which.
    sets: HashMap<Id, Id>,
    /// The parts all of whose own things are one: a row of tools, choices.
    /// (The toolkit gives neighbours one id: under it, each one's own.)
    hosts: HashMap<Id, Vec<Id>>,
    rows: HashMap<Id, Row>,
    /// What is in one of many like parts: which list that is, and the first
    /// thing in it.
    blocks: HashMap<Id, (Id, Id)>,
    /// The list begun last in each layer.
    lists: HashMap<LayerId, Id>,
    /// The tabs in front.
    fronts: HashSet<Id>,
    /// The set of the tabs drawn last, and that of each.
    row_of_tabs: Option<(Id, usize)>,
    tabs: HashMap<Id, Id>,
    /// What uses the arrows itself.
    fields: HashSet<Id>,
    /// Where something is that the toolkit draws in pieces (a link over two
    /// lines): all of it, not its first piece.
    places: HashMap<Id, Rect>,
    /// What only the mouse needs.
    skipped: HashSet<Id>,
    /// The views: `Tab` is the app's own key in them, so it passes them by.
    views: HashSet<Id>,
    /// Where the dock is, and what of its own can be used with keys.
    docks: Vec<(LayerId, Rect)>,
    in_dock: HashSet<Id>,
}

impl Marks {
    /// `parts` are one stop, called `set`.
    pub(super) fn one_stop(&mut self, set: Id, parts: Vec<Id>) {
        for part in parts {
            // (The inner one, if one is drawn in another.)
            self.sets.entry(part).or_insert(set);
        }
    }

    /// What is drawn straight into the `Ui` called `host`, its own id `own`,
    /// is one stop.
    pub(super) fn host(&mut self, host: Id, own: Id) {
        let hosts = self.hosts.entry(host).or_default();
        if !hosts.contains(&own) {
            hosts.push(own);
        }
    }

    /// The part that `widget`, at `rect`, is drawn straight into, if all of
    /// that is one stop.
    fn host_of(
        &self,
        all: &egui::WidgetRects,
        widget: &egui::WidgetRect,
        rect: Rect,
    ) -> Option<Id> {
        let hosts = self.hosts.get(&widget.parent_id)?.iter().copied();
        let holds = |own: Id| all.get(own).map(|own| own.rect.expand(1.0));
        let mut hosts = hosts.filter(|own| *own != widget.id);
        hosts.find(|own| holds(*own).is_some_and(|whole| whole.contains(rect.center())))
    }

    pub(super) fn list(&mut self, layer: LayerId, list: Id) {
        self.lists.insert(layer, list);
    }

    pub(super) fn row(&mut self, layer: LayerId, row: Id, chosen: bool) {
        let list = self.lists.get(&layer).copied();
        let list = list.unwrap_or_else(|| layer.id.with("a list"));
        self.rows.insert(row, Row { list, chosen });
    }

    /// `parts` are one of the many of `list`.
    pub(super) fn one_of_many(&mut self, list: Id, parts: &[Id]) {
        if let Some(head) = parts.first() {
            self.blocks
                .extend(parts.iter().map(|part| (*part, (list, *head))));
        }
    }

    pub(super) fn tab(&mut self, tab: Id, at: usize, front: bool) {
        self.in_dock.insert(tab);
        let set = match self.row_of_tabs {
            Some((set, before)) if at > before => set,
            _ => tab.with("its row"),
        };
        self.row_of_tabs = Some((set, at));
        self.tabs.insert(tab, set);
        if front {
            self.fronts.insert(tab);
        }
    }

    pub(super) fn fields(&mut self, fields: impl IntoIterator<Item = Id>) {
        self.fields.extend(fields);
    }

    pub(super) fn skip(&mut self, part: Id) {
        self.skipped.insert(part);
    }

    pub(super) fn view(&mut self, canvas: Id) {
        self.views.insert(canvas);
    }

    #[cfg(test)]
    pub(super) fn views(&self) -> &HashSet<Id> {
        &self.views
    }

    pub(super) fn is_tab(&self, id: Id) -> bool {
        self.tabs.contains_key(&id)
    }

    pub(super) fn is_front_tab(&self, id: Id) -> bool {
        self.fronts.contains(&id)
    }

    /// How many tabs stand in the row of `tab`.
    pub(super) fn tabs_beside(&self, tab: Id) -> usize {
        let row = self.tabs.get(&tab);
        self.tabs.values().filter(|r| Some(*r) == row).count()
    }

    #[cfg(test)]
    pub(super) fn skipped(&self) -> &HashSet<Id> {
        &self.skipped
    }

    pub(super) fn place(&mut self, part: Id, rect: Rect) {
        self.places.insert(part, rect);
    }

    /// Where `widget` is, as far as it shows.
    pub(super) fn shown(&self, widget: &egui::WidgetRect) -> Rect {
        let place = self.places.get(&widget.id);
        place.copied().unwrap_or(widget.interact_rect)
    }

    /// `opener` is a button, wherever it is.
    pub(super) fn a_button(&mut self, opener: Id) {
        self.in_dock.insert(opener);
    }

    pub(super) fn dock(&mut self, layer: LayerId, rect: Rect) {
        self.docks.push((layer, rect));
    }

    /// `parts` are in one of the dock's panels, not its own.
    pub(super) fn in_panel(&mut self, parts: Vec<Id>) {
        self.in_dock.extend(parts);
    }

    /// Whether `widget` is one of the dock's own lines and handles.
    fn dock_line(&self, widget: &egui::WidgetRect) -> bool {
        let at = widget.rect.center();
        let mut docks = self.docks.iter();
        !self.in_dock.contains(&widget.id)
            && docks.any(|(layer, rect)| *layer == widget.layer_id && rect.contains(at))
    }

    /// Where the keyboard can stop among `widgets`, all of one layer, in the
    /// order drawn. (Texts to type in are told apart by [`tell_texts`].)
    pub(super) fn stops<'w>(
        &self,
        widgets: impl Iterator<Item = &'w egui::WidgetRect>,
        all: &egui::WidgetRects,
    ) -> Vec<Stop> {
        let mut row: Option<(Id, Rect)> = None;
        let mut stops = Vec::new();
        for w in widgets {
            if self.rows.contains_key(&w.id) {
                row = Some((w.id, w.rect));
            }
            let rect = self.places.get(&w.id).copied().unwrap_or(w.rect);
            if !super::keeper::usable(w)
                || !rect.is_positive()
                || self.skipped.contains(&w.id)
                || self.views.contains(&w.id)
                || self.dock_line(w)
            {
                continue;
            }
            let field = self.fields.contains(&w.id);
            let on = row.filter(|(_, rect)| rect.expand(1.0).contains(w.rect.center()));
            let set = match on.and_then(|(id, _)| Some((id, self.rows.get(&id)?))) {
                Some((id, row)) => Some(InSet {
                    set: row.list,
                    row: Some(id),
                }),
                // (A number between buttons is a stop beside them.)
                None if field => None,
                None => {
                    // (Tabs with buttons between them are drawn as one set.)
                    let set = self.sets.get(&w.id).or_else(|| self.tabs.get(&w.id));
                    let set = set.copied().or_else(|| self.host_of(all, w, rect));
                    set.map(|set| InSet { set, row: None })
                }
            };
            let block = self.blocks.get(&w.id).map(|(list, head)| InSet {
                set: *list,
                row: Some(*head),
            });
            let head = block.is_some_and(|b| b.row == Some(w.id));
            stops.push(Stop {
                id: w.id,
                rect,
                field,
                set: if head { block } else { set },
                block: block.filter(|_| !head),
            });
        }
        stops
    }
}

/// Marks the texts to type in among `stops`, wherever they are drawn: they
/// use the arrows themselves.
pub(super) fn tell_texts(ctx: &egui::Context, stops: &mut [Stop]) {
    let is_text = |id| egui::TextEdit::load_state(ctx, id).is_some();
    for stop in stops.iter_mut().filter(|s| !s.field && s.set.is_some()) {
        if is_text(stop.id) {
            stop.field = true;
            // (Between buttons it is a stop beside them.)
            stop.set = stop.set.filter(|i| i.row.is_some());
        }
    }
}

/// Every place the keyboard can stop in one part of the app, and what is
/// known of the sets in it.
pub(super) struct Round<'r> {
    pub(super) stops: &'r [Stop],
    pub(super) marks: &'r Marks,
    /// Where the keyboard was last in each set.
    pub(super) used: &'r HashMap<Id, Id>,
}

impl Round<'_> {
    fn stop(&self, id: Id) -> Option<&Stop> {
        self.stops.iter().find(|s| s.id == id)
    }

    /// Where `Tab` stops in `set`, with the keyboard on `focused`.
    fn resting(&self, set: Id, focused: Option<&Stop>) -> Option<Id> {
        let here = focused.and_then(|s| Some((s, s.set.filter(|i| i.set == set)?)));
        if let Some((stop, inside)) = here {
            return match inside.row {
                Some(row) if stop.field => Some(row),
                _ => Some(stop.id),
            };
        }
        // (In one of many: that one's first.)
        let block = focused.and_then(|s| s.block).filter(|b| b.set == set);
        if let Some(block) = block {
            return block.row;
        }
        let inside = |s: &&Stop| !s.field && s.set.is_some_and(|i| i.set == set);
        let there = |id: Id| self.stop(id).filter(inside).map(|s| s.id);
        let all = || self.stops.iter().filter(inside);
        let front = || all().find(|s| self.marks.fronts.contains(&s.id));
        let chosen = || all().find(|s| self.marks.rows.get(&s.id).is_some_and(|r| r.chosen));
        front()
            .map(|s| s.id)
            .or_else(|| self.used.get(&set).copied().and_then(there))
            .or_else(|| chosen().or_else(|| all().next()).map(|s| s.id))
    }

    /// Where `Tab` stops, one after the other, with the keyboard on
    /// `focused`.
    pub(super) fn tour(&self, focused: Option<Id>) -> Vec<Id> {
        let focused = focused.and_then(|id| self.stop(id));
        let mut resting: HashMap<Id, Option<Id>> = HashMap::new();
        let mut tour = Vec::new();
        let row = |id: Id| self.stop(id).and_then(|s| s.set).and_then(|i| i.row);
        for stop in self.stops {
            let mut resting = |set: Id| {
                let at = resting.entry(set);
                *at.or_insert_with(|| self.resting(set, focused))
            };
            // Of many like parts, only the one the keyboard is in.
            if let Some(block) = stop.block
                && resting(block.set).and_then(row) != block.row
            {
                continue;
            }
            let Some(inside) = stop.set else {
                tour.push(stop.id);
                continue;
            };
            let at = resting(inside.set);
            let beside = stop.field && inside.row.is_some() && at.and_then(row) == inside.row;
            if at == Some(stop.id) || beside {
                tour.push(stop.id);
            }
        }
        tour
    }

    /// The stop `steps` further than `focused` (or than what had the
    /// keyboard `last`), round and round.
    pub(super) fn after(&self, focused: Option<Id>, last: Option<Id>, steps: i32) -> Option<Id> {
        let tour = self.tour(focused.or(last));
        let count = i32::try_from(tour.len()).ok().filter(|n| *n > 0)?;
        let on = |id: Option<Id>| tour.iter().position(|s| Some(*s) == id);
        let at = on(focused).or_else(|| on(last));
        let to = match at {
            Some(at) => i32::try_from(at).ok()? + steps,
            None if steps > 0 => steps - 1,
            None => steps,
        };
        let to = usize::try_from(to.rem_euclid(count)).ok()?;
        tour.get(to).copied()
    }

    /// Where `key` takes the keyboard from `focused` inside its set; to
    /// `focused` itself at the set's end. `None` when the key isn't the
    /// set's.
    pub(super) fn inside(&self, focused: Id, key: Key) -> Option<Id> {
        let from = self.stop(focused).filter(|s| !s.field)?;
        let set = from.set?;
        let all = self.stops.iter().filter(|s| !s.field);
        let all: Vec<&Stop> = all
            .filter(|s| s.set.is_some_and(|i| i.set == set.set))
            .collect();
        let to = match set.row {
            Some(row) => in_list(&all, from, row, key),
            None => in_row(&all, from, key),
        };
        let keys = matches!(key, Key::Home | Key::End) || towards(key).is_some();
        keys.then(|| to.unwrap_or(focused))
    }
}

/// Which way an arrow goes.
pub(super) fn towards(key: Key) -> Option<Vec2> {
    match key {
        Key::ArrowUp => Some(Vec2::UP),
        Key::ArrowDown => Some(Vec2::DOWN),
        Key::ArrowLeft => Some(Vec2::LEFT),
        Key::ArrowRight => Some(Vec2::RIGHT),
        _ => None,
    }
}

/// `key` in a list or a tree: up and down from row to row, right into the
/// buttons of the row and left back.
fn in_list(all: &[&Stop], from: &Stop, row: Id, key: Key) -> Option<Id> {
    let rows: Vec<&&Stop> = all
        .iter()
        .filter(|s| s.set.is_some_and(|i| i.row == Some(s.id)))
        .collect();
    let at = rows.iter().position(|s| s.id == row)?;
    let along = |row: Id| {
        let mut parts: Vec<&&Stop> = all
            .iter()
            .filter(|s| s.set.is_some_and(|i| i.row == Some(row)) && s.id != row)
            .collect();
        parts.sort_by(|a, b| a.rect.min.x.total_cmp(&b.rect.min.x));
        parts
    };
    let to = match key {
        Key::Home => rows.first()?,
        Key::End => rows.last()?,
        Key::ArrowUp => rows.get(at.checked_sub(1)?)?,
        Key::ArrowDown => rows.get(at + 1)?,
        Key::ArrowLeft | Key::ArrowRight => {
            let parts = along(row);
            let part = parts.iter().position(|s| s.id == from.id);
            return match (key, part) {
                (Key::ArrowRight, None) => parts.first().map(|s| s.id),
                (Key::ArrowRight, Some(part)) => parts.get(part + 1).map(|s| s.id),
                (_, Some(part)) => {
                    let before = part.checked_sub(1).and_then(|p| parts.get(p));
                    Some(before.map_or(row, |s| s.id))
                }
                (_, None) => None,
            };
        }
        _ => return None,
    };
    if from.id == row || matches!(key, Key::Home | Key::End) {
        return Some(to.id);
    }
    // From the eye of one row to the eye of the next.
    let x = from.rect.center().x;
    let same = along(to.id)
        .into_iter()
        .find(|s| s.rect.x_range().contains(x));
    Some(same.map_or(to.id, |s| s.id))
}

/// `key` in a row of buttons, on one line or several.
fn in_row(all: &[&Stop], from: &Stop, key: Key) -> Option<Id> {
    let line = |s: &&&Stop| (s.rect.center().y, s.rect.min.x);
    let first = |a: &&&Stop, b: &&&Stop| {
        let ((ay, ax), (by, bx)) = (line(a), line(b));
        // (On one line, though one is a little taller.)
        let same = (ay - by).abs() < 0.5 * a.rect.height().min(b.rect.height());
        if same {
            ax.total_cmp(&bx)
        } else {
            ay.total_cmp(&by)
        }
    };
    match key {
        Key::Home => return all.iter().min_by(first).map(|s| s.id),
        Key::End => return all.iter().max_by(first).map(|s| s.id),
        _ => {}
    }
    let way = towards(key)?;
    let there = nearest(all.iter().copied(), from.id, from.rect, way);
    if there.is_some() || way.x == 0.0 {
        return there;
    }
    // From the end of a line to the start of the next, and back.
    let next = all.iter().filter(|s| {
        let apart = s.rect.center().y - from.rect.center().y;
        apart * way.x > 0.5 * s.rect.height().min(from.rect.height())
    });
    if way.x > 0.0 {
        next.min_by(first).map(|s| s.id)
    } else {
        next.max_by(first).map(|s| s.id)
    }
}

/// The nearest of `stops` from `from` in direction `towards`, if there is
/// one.
pub(super) fn nearest<'s>(
    stops: impl Iterator<Item = &'s Stop>,
    but: Id,
    from: Rect,
    towards: Vec2,
) -> Option<Id> {
    let apart = |a: egui::Rangef, b: egui::Rangef| {
        let over = a.intersection(b).span();
        if over >= 0.5 * a.span().min(b.span()) {
            0.0
        } else {
            a.center() - b.center()
        }
    };
    let mut best: Option<(f32, Id)> = None;
    for stop in stops.filter(|s| s.id != but) {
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

#[cfg(test)]
#[path = "round_tests.rs"]
mod tests;
