//! What screen readers are told of lists, questions and the names of things:
//! never seen, and all in one place ([`super`]).

use super::with;
use egui::accesskit::Role;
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

/// Tells screen readers that `row` is number `at` of `count` rows, `lit` if
/// it is what Enter takes. With `field`, the keyboard is in that field: the
/// lit row is told as the one it is on.
pub(crate) fn tell_row(row: &Response, at: usize, count: usize, lit: bool, field: Option<Id>) {
    let ctx = &row.ctx;
    ctx.accesskit_node_builder(row.id, |node| {
        node.set_role(Role::ListBoxOption);
        node.clear_toggled();
        node.set_selected(lit);
        node.set_position_in_set(at + 1);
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
    let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
    let before = ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).count());
    let added = add(ui);
    let new: Vec<Id> = ctx.viewport(|v| {
        let all = v.this_pass.widgets.get_layer(layer).skip(before);
        all.filter(|w| w.sense.is_focusable())
            .map(|w| w.id)
            .collect()
    });
    for id in new {
        ctx.accesskit_node_builder(id, |node| {
            if node.label().is_none_or(str::is_empty) {
                node.clear_label();
                node.set_labelled_by(vec![name.id.accesskit_id()]);
            }
        });
    }
    added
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
