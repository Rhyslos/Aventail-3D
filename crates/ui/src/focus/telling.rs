//! What screen readers are told beyond a control's own `widget_info`: the
//! parts of the window, lists and where one is in them, what is open, why
//! something is greyed out, what a canvas shows. Never seen, and all in one
//! place ([`super`]; [decision 0369](../../../../docs/decisions/0369-every-control-says-what-it-is.md)).

use super::with;
use egui::accesskit::{Node, Role};
use egui::{Id, Rect, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType};

/// How many were found, for screen readers: told when it changes, and never
/// seen. `key` sets it apart from others in `ui`.
pub(crate) fn tell_count(ui: &Ui, key: &str, text: &str) {
    let at = Rect::from_min_size(ui.cursor().min, Vec2::ZERO);
    let told = ui.interact(at, ui.id().with(("count", key)), Sense::hover());
    told.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    tell_changes(&told);
}

/// Has screen readers told whenever the words of `label` change.
pub(crate) fn tell_changes(label: &Response) {
    label.ctx.accesskit_node_builder(label.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

/// Tells screen readers that `row` is number `at` (from 0) of `count` rows, `lit` if
/// it is what Enter takes. With `field`, the keyboard is in that field: the
/// lit row is told as the one it is on.
pub(crate) fn tell_row(row: &Response, at: usize, count: usize, lit: bool, field: Option<Id>) {
    let ctx = &row.ctx;
    ctx.accesskit_node_builder(row.id, |node| {
        node.set_role(Role::ListBoxOption);
        node.clear_toggled();
        node.set_selected(lit);
        // (Counted from 0: Windows is told one more.)
        node.set_position_in_set(at);
        node.set_size_of_set(count);
    });
    if !lit {
        return;
    }
    let id = row.id.accesskit_id();
    match field {
        Some(field) => {
            ctx.accesskit_node_builder(field, |node| node.set_active_descendant(id));
        }
        None => {
            with(ctx, |k| k.lit = Some(id));
        }
    }
}

/// Draws a control with `add`, whose name are the words of the label `name`
/// beside it: what in it has no name of its own gets that one, for screen
/// readers.
pub(crate) fn named<R>(ui: &mut Ui, name: &Response, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (added, new) = new_in(ui, add);
    for id in new {
        ui.ctx().accesskit_node_builder(id, |node| {
            if node.label().is_none_or(str::is_empty) && node.labelled_by().is_empty() {
                node.clear_label();
                node.set_labelled_by(vec![name.id.accesskit_id()]);
            }
        });
    }
    added
}

/// Draws a control with `add` that is called `name`, where no label stands
/// before it: what in it has no name of its own gets that one.
pub(crate) fn called<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (added, new) = new_in(ui, add);
    for id in new {
        ui.ctx().accesskit_node_builder(id, |node| {
            if node.label().is_none_or(str::is_empty) && node.labelled_by().is_empty() {
                node.set_label(name);
            }
        });
    }
    added
}

/// Draws words that go somewhere with `add` where lines wrap: a link that is
/// broken over two lines is one to a reader, not one and an empty one.
pub(crate) fn unbroken(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let (link, new) = new_in(ui, add);
    let (id, rect) = (link.id, link.rect);
    with(ui.ctx(), |k| k.marks.place(id, rect));
    for id in new.into_iter().filter(|id| *id != link.id) {
        // (One stop, too.)
        with(&link.ctx, |k| k.marks.skip(id));
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(Role::GenericContainer);
        });
    }
    link
}

/// Draws the controls of one of several like things with `add`, which are
/// told apart by `whose` they are: "Rename…: cubes.lsc".
pub(crate) fn told_apart<R>(ui: &mut Ui, whose: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (added, new) = new_in(ui, add);
    for id in new {
        ui.ctx().accesskit_node_builder(id, |node| {
            if let Some(name) = node.label().filter(|n| !n.is_empty()) {
                let name = format!("{name}: {whose}");
                node.set_label(name);
            }
        });
    }
    added
}

/// What `add` draws, and all of it that the keyboard can go to.
pub(super) fn new_in<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> (R, Vec<Id>) {
    let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
    let before = ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).count());
    let added = add(ui);
    let new: Vec<Id> = ctx.viewport(|v| {
        let all = v.this_pass.widgets.get_layer(layer).skip(before);
        all.filter(|w| w.sense.is_focusable())
            .map(|w| w.id)
            .collect()
    });
    (added, new)
}

/// Tells screen readers what `part` is about, after its name.
pub(crate) fn tell_about(part: &Response, about: impl Into<String>) {
    part.ctx
        .accesskit_node_builder(part.id, |node| node.set_description(about.into()));
}

/// Tells screen readers that `ui` holds a list called `name`; the words of
/// `heading`, if one shows. Call it once the rows are drawn.
pub(crate) fn tell_list(ui: &Ui, name: &str, heading: Option<&Response>) {
    tell_whole(ui, Role::ListBox, name);
    if let Some(heading) = heading {
        named_by(ui, heading.id);
    }
}

/// `ui` is called by what `label` says, so its name isn't there twice.
fn named_by(ui: &Ui, label: Id) {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.clear_label();
        node.set_labelled_by(vec![label.accesskit_id()]);
    });
}

/// Tells screen readers that `ui` holds a question called `name`, which has
/// to be answered first. Call it once it is drawn.
pub(crate) fn tell_question(ui: &Ui, name: &str) {
    tell_whole(ui, Role::Dialog, name);
    let layer = ui.layer_id();
    let title = with(ui.ctx(), |k| {
        let scope = k.scopes.iter().find(|s| s.layer == layer);
        scope.and_then(|s| s.title)
    });
    ui.ctx()
        .accesskit_node_builder(ui.unique_id(), |node| node.set_modal());
    if let Some(title) = title.flatten() {
        named_by(ui, title);
    }
}

fn tell_whole(ui: &Ui, role: Role, name: &str) {
    let rect = ui.min_rect();
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(role);
        node.set_label(name);
        node.set_bounds(egui::accesskit::Rect {
            x0: rect.min.x.into(),
            y0: rect.min.y.into(),
            x1: rect.max.x.into(),
            y1: rect.max.y.into(),
        });
    });
}

/// Tells that `ui` holds a few choices side by side, of which one is on. They
/// are called `name`, or, when that is empty, by the words before them on
/// their line. For `Tab` they are one stop, with the arrows between them.
pub(crate) fn choices(ui: &Ui, name: &str) {
    super::together(ui);
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(Role::RadioGroup);
        if !name.is_empty() {
            node.set_label(name);
        }
    });
}

/// Names the part of the window drawn in `ui`: a panel, a bar, a row of
/// tools. A reader says the name on the way in, and can go from part to
/// part. Call it first in it. (The buttons drawn straight into a row of
/// tools are one stop for `Tab`; [`super::one_stop`] is for others.)
pub(crate) fn part(ui: &Ui, role: Role, name: &str) {
    let rect = ui.max_rect().intersect(ui.ctx().content_rect());
    part_at(ui, rect, role, name);
}

/// [`part`] for one that fills only `rect`.
pub(crate) fn part_at(ui: &Ui, rect: Rect, role: Role, name: &str) {
    if matches!(role, Role::Toolbar | Role::RadioGroup | Role::Group) {
        super::together(ui);
    }
    let layer = ui.layer_id();
    if layer != egui::LayerId::background() {
        with(ui.ctx(), |k| k.parts.drawn.floats(layer, name));
    }
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(role);
        node.set_label(name);
        node.set_bounds(egui::accesskit::Rect {
            x0: rect.min.x.into(),
            y0: rect.min.y.into(),
            x1: rect.max.x.into(),
            y1: rect.max.y.into(),
        });
    });
}

/// The name of a button whose words show what is chosen now, `shown`, for
/// `what` it chooses: "Shaded (Shading)". Somebody who speaks to the
/// computer says the words they see.
pub(crate) fn shown_name(shown: &str, what: &str) -> String {
    format!("{shown} ({what})")
}

/// `label` is the heading of what comes under it: `level` 1 for a window's
/// or a panel's own, 2 for a section, 3 inside one.
pub(crate) fn heading(label: &Response, level: usize) {
    label.ctx.accesskit_node_builder(label.id, |node| {
        if let Some(words) = node.value().map(str::to_string) {
            node.clear_value();
            node.set_label(words);
        }
        node.set_role(Role::Heading);
        node.set_level(level);
    });
}

/// Calls `part` by `name` where its own words say nothing alone: "Texture
/// size 1024 × 1024 px". What is seen on it stays in the name. (Its hint and
/// clicks go on as before.)
pub(crate) fn call(part: Response, name: impl Into<String>) -> Response {
    part.ctx
        .accesskit_node_builder(part.id, |node| node.set_label(name.into()));
    part
}

/// `label`, whose words are `words`, goes somewhere when it is clicked.
pub(crate) fn tell_link(label: &Response, words: &str) {
    label.widget_info(|| WidgetInfo::labeled(WidgetType::Link, label.enabled(), words));
    label
        .ctx
        .accesskit_node_builder(label.id, Node::clear_value);
}

/// `part` is only drawn: a line to pull, a ground that takes clicks, the
/// second half of a link. Readers aren't told of it.
pub(crate) fn quiet(part: &Response) {
    super::for_the_mouse(part);
    part.ctx.accesskit_node_builder(part.id, |node| {
        node.set_role(Role::GenericContainer);
        node.clear_label();
    });
}

/// Tells what `part` holds now, with its unit: "2048 × 2048 pixels".
pub(crate) fn tell_value(part: &Response, value: impl Into<String>) {
    part.ctx
        .accesskit_node_builder(part.id, |node| node.set_value(value.into()));
}

/// Tells which of several `part` stands at now, for a button that steps
/// through them: it isn't on or off.
pub(crate) fn tell_which(part: &Response, which: &str) {
    part.ctx.accesskit_node_builder(part.id, |node| {
        node.clear_toggled();
        node.set_value(which);
        node.set_read_only();
    });
}

/// Tells that `part` is a choice of several called `name`, of which `chosen`
/// is the one now: a drop-down, or choices side by side with one stop for
/// the keyboard.
pub(crate) fn tell_choice(part: &Response, enabled: bool, name: &str, chosen: &str) {
    part.widget_info(|| {
        let mut info = WidgetInfo::labeled(WidgetType::ComboBox, enabled, name);
        info.current_text_value = Some(chosen.to_string());
        info
    });
}

/// Tells that `part` folds something away, or opens a list, and whether that
/// is `open` now.
pub(crate) fn tell_open(part: &Response, open: bool) {
    part.ctx.accesskit_node_builder(part.id, |node| {
        node.clear_toggled();
        set_open(node, open);
    });
}

/// A section that folds, as the toolkit makes it, telling whether it is
/// open. Every one in the app is shown so (a test fails on any other).
pub(crate) trait Folds {
    /// `show`, and tells whether it is open.
    fn show_told<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::CollapsingResponse<R>;
}

impl Folds for egui::CollapsingHeader {
    fn show_told<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::CollapsingResponse<R> {
        let shown = self.show(ui, add);
        tell_open(&shown.header_response, shown.body_returned.is_some());
        shown
    }
}

/// Tells that the list `list` is opened by `part`, if it doesn't have the
/// name the toolkit would give it.
pub(crate) fn tell_opener(list: Id, part: &Response) {
    let by = part.id;
    with(&part.ctx, |k| k.notes.openers.push((list, by)));
}

/// Tells that `part` opens a menu. (While it is open, that is told as well:
/// the keeper knows which button opened what.)
pub(crate) fn tell_menu(part: &Response) {
    let id = part.id;
    with(&part.ctx, |k| {
        k.marks.a_button(id);
        k.menus.insert(id);
    });
    part.ctx.accesskit_node_builder(part.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        set_open(node, false);
    });
}

/// [`tell_open`] for a tree that is being gone over. (AccessKit knows open
/// and closed, but doesn't hand it on to Windows yet, so it is told as what
/// the control holds as well.)
pub(super) fn set_open(node: &mut Node, open: bool) {
    node.set_expanded(open);
    if node.role() != Role::ComboBox {
        node.set_value(super::tree::open_word(open));
        node.set_read_only();
    }
}

/// Tells that `tab` is number `at` (from 0) of `count` tabs, `front` if its
/// page is the one shown.
pub(crate) fn tell_tab(tab: &Response, at: usize, count: usize, front: bool) {
    let id = tab.id;
    with(&tab.ctx, |k| k.marks.tab(id, at, front));
    tab.ctx.accesskit_node_builder(tab.id, |node| {
        node.set_role(Role::Tab);
        node.clear_toggled();
        node.set_selected(front);
        node.set_position_in_set(at);
        node.set_size_of_set(count);
    });
}

/// Where a row stands in its list.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    /// Its number, from 0.
    pub(crate) at: usize,
    /// How many rows there are.
    pub(crate) count: usize,
    /// How deep it is in a tree, from 0; `None` in a plain list.
    pub(crate) depth: Option<usize>,
}

/// Tells that `row` of a list or a tree is at `place`, and whether it is
/// `chosen`. The list itself is told with [`tell_rows`].
pub(crate) fn tell_entry(row: &Response, place: Place, chosen: bool) {
    let (id, layer) = (row.id, row.layer_id);
    with(&row.ctx, |k| k.marks.row(layer, id, chosen));
    row.ctx.accesskit_node_builder(row.id, |node| {
        match place.depth {
            Some(depth) => {
                node.set_role(Role::TreeItem);
                node.set_level(depth + 1);
            }
            None => node.set_role(Role::ListBoxOption),
        }
        node.clear_toggled();
        node.set_selected(chosen);
        node.set_position_in_set(place.at);
        node.set_size_of_set(place.count);
    });
}

/// Tells that `row` is one of a plain list, and whether it is `chosen`:
/// where it stands is counted by itself ([`tell_rows`] tells the list).
pub(crate) fn tell_option(row: &Response, chosen: bool) {
    let (id, layer) = (row.id, row.layer_id);
    with(&row.ctx, |k| k.marks.row(layer, id, chosen));
    row.ctx.accesskit_node_builder(row.id, |node| {
        node.set_role(Role::ListBoxOption);
        node.clear_toggled();
        node.set_selected(chosen);
    });
}

/// The edges by which the panel `panel` can be made larger with the mouse:
/// they say nothing.
pub(crate) fn quiet_edge(ctx: &egui::Context, panel: Id) {
    with(ctx, |k| k.marks.skip(panel.with("__resize")));
    ctx.accesskit_node_builder(panel.with("__resize"), |node| {
        node.set_role(Role::GenericContainer);
    });
}

/// Tells that `ui` holds the rows of a list called `name` (a tree, if rows
/// can be inside others), of which several can be chosen at once if `many`.
pub(crate) fn tell_rows(ui: &Ui, name: &str, tree: bool, many: bool) {
    let role = if tree { Role::Tree } else { Role::ListBox };
    part(ui, role, name);
    let (layer, list) = (ui.layer_id(), ui.unique_id());
    with(ui.ctx(), |k| k.marks.list(layer, list));
    if many {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_multiselectable();
        });
    }
}

/// Tells why `part`, or all that is greyed out in it, can't be used now.
pub(crate) fn tell_why(ctx: &egui::Context, part: Id, why: &str) {
    if !listened_to(ctx) {
        return;
    }
    let part = part.accesskit_id();
    with(ctx, |k| k.notes.reasons.insert(part, why.to_string()));
}

/// Says why something is greyed out: in its hint, and to screen readers.
pub(crate) trait WhyNot {
    /// Says `why` this is greyed out, while it is.
    fn greyed_because(self, why: impl Into<String>) -> Response;
}

impl WhyNot for Response {
    fn greyed_because(self, why: impl Into<String>) -> Response {
        let why = why.into();
        // (A group of controls takes no clicks itself: what in it is greyed
        // out has this reason, whoever greyed it.)
        if !self.enabled() {
            tell_why(&self.ctx, self.id, &why);
        }
        self.on_disabled_hover_text(why)
    }
}

/// Drawing something only while it can be used, and saying why when it can't:
/// for whoever has it read out, and as its hint. A test fails on any other
/// way to grey something out that gives no reason.
pub(crate) trait When {
    /// `add_enabled`, with `why` it is greyed out while it isn't `ready`.
    fn add_when(&mut self, ready: bool, why: &str, widget: impl egui::Widget) -> Response;
    /// `add_enabled_ui`, with `why` all in it is greyed out while it isn't
    /// `ready`.
    fn show_when<R>(
        &mut self,
        ready: bool,
        why: &str,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R>;
}

impl When for Ui {
    fn add_when(&mut self, ready: bool, why: &str, widget: impl egui::Widget) -> Response {
        let shown = self.add_enabled(ready, widget);
        if ready {
            shown
        } else {
            shown.greyed_because(why)
        }
    }

    fn show_when<R>(
        &mut self,
        ready: bool,
        why: &str,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        let mut shown = self.add_enabled_ui(ready, add);
        if !ready {
            shown.response = shown.response.greyed_because(why);
        }
        shown
    }
}

/// What `ui` holds is read after everything beside it, wherever it was drawn
/// first: the status bar.
pub(crate) fn read_last(ui: &Ui) {
    let id = ui.unique_id().accesskit_id();
    with(ui.ctx(), |k| k.notes.last.push(id));
}

/// What `ui` holds was laid out from the right: it is read from the left,
/// and `Tab` goes that way too.
pub(crate) fn read_backwards(ui: &Ui) {
    let (id, layer) = (ui.unique_id().accesskit_id(), ui.layer_id());
    let rect = ui.min_rect();
    with(ui.ctx(), |k| {
        k.notes.backwards.push(id);
        k.backwards.push((layer, rect));
    });
}

/// `ui` holds the dock: its lines and handles are only drawn.
pub(crate) fn dock(ui: &Ui) {
    let id = ui.unique_id().accesskit_id();
    let (layer, rect) = (ui.layer_id(), ui.max_rect());
    with(ui.ctx(), |k| {
        k.notes.docks.push(id);
        k.marks.dock(layer, rect);
    });
}

/// Whether anybody is given the tree: a screen reader, a speech program, or
/// a test. What takes work to put into words is done only then.
pub(crate) fn listened_to(ctx: &egui::Context) -> bool {
    ctx.viewport(|v| v.this_pass.accesskit_state.is_some())
}

/// A canvas called `name`, drawn by the app itself: `about` says what it
/// shows and what is chosen in it, in a sentence. It is told when the
/// keyboard or the reader comes to it, not read out as it changes; while a
/// button is held it stays as it was.
pub(crate) fn tell_canvas(canvas: &Response, name: &str, about: impl FnOnce() -> String) {
    canvas.widget_info(|| WidgetInfo::labeled(WidgetType::Image, canvas.enabled(), name));
    let ctx = &canvas.ctx;
    with(ctx, |k| {
        k.marks.view(canvas.id);
        k.parts.drawn.view(canvas);
    });
    if !listened_to(ctx) {
        return;
    }
    let kept = canvas.id.with("told_about");
    let held = ctx.input(|i| i.pointer.any_down());
    let before = ctx.data(|d| d.get_temp::<String>(kept));
    let about = match before {
        Some(before) if held => before,
        _ => {
            let new = about();
            ctx.data_mut(|d| d.insert_temp(kept, new.clone()));
            new
        }
    };
    ctx.accesskit_node_builder(canvas.id, |node| {
        node.set_role(Role::Canvas);
        node.set_description(about);
    });
}
