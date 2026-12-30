//! The Objects panel: the tree of objects in the scene. Click to select
//! (Ctrl adds or removes, Shift selects a run), double-click a name to
//! rename it, click the eye to show or hide, drag rows to nest or reorder,
//! and right-click for the object commands.
//!
//! The panel never changes the scene itself: it hands back
//! [`DocRequest`]s (commands, undo, redo) for the workbench to carry out.
//! Only the selection, which is not an undo step yet, is changed directly.

use crate::commands::CommandId;
use crate::focus::{self, InSight, When, WhyNot};
use crate::icons::{self, Icon};
use crate::text::tr;
use crate::theme::{self, tint};
use egui::{
    Align2, Color32, CursorIcon, FontId, Key, KeyboardShortcut, Modifiers, Rect, Sense, Stroke, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};
use scene::{ApplyParts, Command, Document, ObjectId, ObjectKind, PrimitiveKind};
use std::collections::BTreeSet;

/// The list's name, for screen readers.
pub(crate) const LIST_LABEL: &str = crate::text!("Objects in the scene");

/// Height of one row of the tree, in logical pixels.
pub(crate) const ROW_HEIGHT: f32 = 22.0;
/// How far each level of nesting is indented.
const INDENT: f32 = 14.0;

/// Undo (Ctrl+Z, Cmd+Z on macOS).
pub const UNDO_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
/// Redo (Ctrl+Y).
pub const REDO_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
/// Redo's second shortcut (Ctrl+Shift+Z).
pub const REDO_SHORTCUT_2: KeyboardShortcut = KeyboardShortcut::new(
    Modifiers {
        shift: true,
        ..Modifiers::COMMAND
    },
    Key::Z,
);
/// Delete the selection (Backspace does it too).
pub const DELETE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
/// Deselect everything.
pub const DESELECT_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Escape);
/// Put the selection into a new group.
pub const GROUP_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::G);
/// Take the contents out of the selected groups.
pub const UNGROUP_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::G);
/// Turn the selected shapes into plain meshes (Make editable): Ctrl + E,
/// at the project lead's request, so plain letters stay free for tools.
pub const MAKE_EDITABLE_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND, Key::E);

/// Something the Objects panel (or a menu) asks the workbench to do to
/// the document.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DocRequest {
    /// Carry out a command.
    Run(Command),
    /// Carry out a command, merged into the previous step if that had the
    /// same key (one drag of a value is one undo step).
    RunMerging(Command, u64),
    /// Give the object's material in this slot this name, its paint coming
    /// along (decision 0335).
    RenameMaterial(ObjectId, usize, String),
    /// Take back the last step.
    Undo,
    /// Do the last undone step again.
    Redo,
    /// Select exactly these objects (an undo step, as a click would be).
    Select(Vec<ObjectId>),
}

/// A name being typed in place of an object's name.
#[derive(Debug, Clone, PartialEq)]
struct Renaming {
    id: ObjectId,
    text: String,
    /// The text box still needs to take the keyboard and select its text.
    just_started: bool,
}

/// Where dragged rows would land if let go now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropAt {
    /// Just above this object, beside it.
    Before(ObjectId),
    /// Inside this object, after what is already there.
    Into(ObjectId),
    /// Just below this object, beside it.
    After(ObjectId),
    /// At the bottom of the tree, at the top level.
    End,
}

/// The Objects panel's own state: what is folded away, a name being
/// typed, and rows being dragged.
#[derive(Debug, Clone, Default)]
pub(crate) struct ObjectManager {
    renaming: Option<Renaming>,
    /// Objects whose contents are folded away (everything starts open).
    folded: BTreeSet<ObjectId>,
    /// Where a Shift+click run of selection starts.
    anchor: Option<ObjectId>,
    /// The objects being dragged, if a drag is under way.
    dragging: Option<Vec<ObjectId>>,
    /// The row last clicked: a double-click renames only when both clicks
    /// were on the same row (egui counts any two quick clicks as one, so
    /// two quick Ctrl + clicks on different rows would rename the second
    /// and select it alone).
    last_clicked: Option<ObjectId>,
    /// Shape settings copied with Copy settings (here or in the
    /// Attributes panel), ready to paste.
    pub(crate) clipboard: Option<scene::Primitive>,
    /// The modifier rows under the objects (decision 0168).
    modifier_rows: crate::modifier_list::ModifierRows,
}

impl ObjectManager {
    /// Starts typing a new name for `id` (double-click, or Rename).
    pub(crate) fn start_rename(&mut self, doc: &Document, id: ObjectId) {
        if let Some(object) = doc.scene().object(id) {
            self.renaming = Some(Renaming {
                id,
                text: object.name.clone(),
                just_started: true,
            });
        }
    }

    /// Whether a name is being typed.
    pub(crate) fn is_renaming(&self) -> bool {
        self.renaming.is_some()
    }

    /// Opens every object's contents (View → Expand all).
    pub(crate) fn expand_all(&mut self) {
        self.folded.clear();
    }

    /// Folds away every object's contents (View → Collapse all).
    pub(crate) fn collapse_all(&mut self, doc: &Document) {
        let scene = doc.scene();
        self.folded = scene
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| !scene.children(Some(*id)).is_empty() || !scene.modifiers(*id).is_empty())
            .collect();
    }

    /// The rows shown: every object, except those inside a folded one,
    /// with their depth.
    fn rows(&self, doc: &Document) -> Vec<(ObjectId, usize)> {
        let scene = doc.scene();
        let mut rows = Vec::new();
        let mut hidden_below: Option<usize> = None;
        for (id, depth) in scene.walk() {
            match hidden_below {
                Some(level) if depth > level => continue,
                _ => hidden_below = None,
            }
            rows.push((id, depth));
            if self.folded.contains(&id) && !scene.children(Some(id)).is_empty() {
                hidden_below = Some(depth);
            }
        }
        rows
    }

    /// Draws the tree into `ui`, each object's modifiers under it (decision
    /// 0168), and handles clicks, renaming and dragging. `picked` is the
    /// modifier whose settings the Attributes panel shows.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        doc: &mut Document,
        picked: &mut crate::modifier_list::Picked,
        out: &mut Vec<DocRequest>,
    ) {
        let scene = doc.scene();
        self.folded.retain(|id| scene.contains(*id));
        if self
            .renaming
            .as_ref()
            .is_some_and(|r| !scene.contains(r.id))
        {
            self.renaming = None;
        }
        if scene.is_empty() {
            crate::panels::placeholder(
                ui,
                tr("No objects yet"),
                tr(
                    "Create a shape (a cube, sphere and so on) or a group from the Create menu or the shape buttons at the top.",
                ),
            );
            return;
        }
        let rows = self.rows(doc);
        let mut row_rects = Vec::with_capacity(rows.len());
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_in_sight(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                focus::tell_rows(ui, tr(LIST_LABEL), true, true);
                let mut place = focus::Place {
                    at: 0,
                    count: self.count_of_rows(doc, &rows),
                    depth: None,
                };
                for (id, depth) in &rows {
                    place.depth = Some(*depth);
                    let rect = self.row(ui, doc, *id, *depth, place, &rows, picked, out);
                    place.at += 1;
                    row_rects.push((Some(*id), rect));
                    if !self.folded.contains(id) {
                        place.depth = Some(*depth + 1);
                        // Its modifiers, a step in, before what is inside
                        // it: icons where a child's icon would be.
                        let indent = 4.0 + (*depth + 1) as f32 * INDENT + 16.0;
                        let shown = &mut self.modifier_rows;
                        place.at += shown.show(ui, doc, *id, (indent, place), picked, out);
                    }
                }
                // The empty space below the rows: click to select nothing,
                // or drop dragged rows there to move them to the top level.
                let rest = ui.available_size().max(vec2(0.0, ROW_HEIGHT));
                let (below, background) = ui.allocate_exact_size(rest, Sense::click());
                // (Ctrl + D and the Select menu do it for a reader.)
                focus::quiet(&background);
                if background.clicked() {
                    doc.clear_selection();
                    self.anchor = None;
                }
                row_rects.push((None, below));
            });
        self.follow_drag(ui, doc, &row_rects, out);
    }

    /// How many rows there are, the modifiers' among them.
    fn count_of_rows(&self, doc: &Document, rows: &[(ObjectId, usize)]) -> usize {
        let open = rows.iter().filter(|(id, _)| !self.folded.contains(id));
        let modifiers: usize = open.map(|(id, _)| doc.scene().modifiers(*id).len()).sum();
        rows.len() + modifiers
    }

    /// One row: fold arrow, icon, name and eye. Returns where it was drawn.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut Ui,
        doc: &mut Document,
        id: ObjectId,
        depth: usize,
        place: focus::Place,
        rows: &[(ObjectId, usize)],
        picked: &mut crate::modifier_list::Picked,
        out: &mut Vec<DocRequest>,
    ) -> Rect {
        let scene = doc.scene();
        let Some(object) = scene.object(id) else {
            return Rect::NOTHING;
        };
        // Only what the row shows: the object holds its whole edit
        // history, and there is a row for every object, every frame.
        let (name, visible) = (object.name.clone(), object.visible);
        let (icon, icon_tint) = kind_icon(&object.kind);
        let selected = doc.is_selected(id);
        let shown = scene.is_shown(id);
        // Something to fold away: objects inside it, or its modifiers.
        let has_children = !scene.children(Some(id)).is_empty() || !object.modifiers.is_empty();
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), ROW_HEIGHT),
            Sense::click_and_drag(),
        );
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &name)
        });
        focus::tell_entry(&response, place, selected);
        let mut about = crate::attributes::kind_words(&object.kind);
        if !shown {
            about = format!("{about}, {}", tr("hidden"));
        }
        focus::tell_about(&response, about);
        if has_children {
            focus::tell_open(&response, !self.folded.contains(&id));
        }
        // A level made by hand is drawn only while it is edited (decision
        // 0165): its name is quieter meanwhile, and says why.
        let level = scene.level_owner(id);
        let response = match level {
            Some((_, k)) => response.on_hover_text(crate::trf!(
                "The shape of level {} of its object, made by hand. The viewport shows it only \
                 while it is selected (edited), in the object's place; exports write it as that \
                 level.",
                k + 1
            )),
            None => response,
        };
        let name_shown = shown && (level.is_none() || selected);

        let painter = ui.painter_at(rect);
        let accent = theme::accent(ui.ctx()).colors();
        // While one of its modifiers is picked (decision 0168), the object
        // is still selected but the modifier has the full colour: what the
        // Attributes panel shows.
        let modifier_picked =
            crate::modifier_list::picked_place(doc, *picked).is_some_and(|(owner, _)| owner == id);
        if selected && modifier_picked {
            painter.rect_filled(rect, 3.0, accent.fill.gamma_multiply(0.35));
        } else if selected {
            // The same fill as the active mode button: one red everywhere.
            painter.rect_filled(rect, 3.0, accent.fill);
        } else if response.hovered() && self.dragging.is_none() {
            painter.rect_filled(rect, 3.0, theme::HOVER.gamma_multiply(0.6));
        }

        let mut x = rect.left() + 4.0 + depth as f32 * INDENT;
        // Fold arrow, for objects with something inside.
        let arrow = Rect::from_min_size(pos2(x, rect.center().y - 7.0), vec2(14.0, 14.0));
        if has_children {
            let folded = self.folded.contains(&id);
            let toggle = ui.interact(arrow, ui.id().with(("fold", id)), Sense::click());
            let label = if folded { tr("Unfold") } else { tr("Fold") };
            toggle.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, true, crate::trf!("{} {}", label, name))
            });
            focus::tell_open(&toggle, !folded);
            let color = if toggle.hovered() {
                theme::TEXT_STRONG
            } else {
                theme::TEXT_WEAK
            };
            fold_arrow(&painter, arrow, folded, color);
            if toggle.clicked() {
                if folded {
                    self.folded.remove(&id);
                } else {
                    self.folded.insert(id);
                }
            }
        }
        x += 16.0;

        // The kind's icon.
        let icon_rect = Rect::from_min_size(pos2(x, rect.center().y - 7.5), vec2(15.0, 15.0));
        let icon_color = if shown {
            icon_tint
        } else {
            icon_tint.gamma_multiply(0.45)
        };
        icons::paint(&painter, icon_rect, icon, icon_color);
        x += 22.0;

        // The eye, on the right.
        let eye =
            Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(20.0, 18.0));
        let eye_response = ui.interact(eye, ui.id().with(("eye", id)), Sense::click());
        let eye_label = if visible { tr("Hide") } else { tr("Show") };
        eye_response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                true,
                crate::trf!("{} {}", eye_label, name),
            )
        });
        let eye_icon = if visible { Icon::Shown } else { Icon::Hidden };
        let eye_color = match (eye_response.hovered(), visible, shown) {
            (true, _, _) => theme::TEXT_STRONG,
            // On, but a parent is hidden: faint.
            (_, true, false) => theme::TEXT_WEAK.gamma_multiply(0.45),
            (_, true, true) => theme::TEXT_WEAK,
            (_, false, _) => theme::TEXT_WEAK.gamma_multiply(0.75),
        };
        icons::paint(
            &painter,
            Rect::from_center_size(eye.center(), vec2(15.0, 15.0)),
            eye_icon,
            eye_color,
        );
        let tip = if visible && !shown {
            crate::trf!(
                "{} {}\n(It is hidden now because something it is inside is hidden.)",
                eye_label,
                name
            )
        } else {
            crate::trf!("{} {} in the viewport", eye_label, name)
        };
        let eye_clicked = eye_response.on_hover_text(tip).clicked();
        if eye_clicked {
            // The whole selection, if this row is part of it.
            let ids = if selected { doc.selection() } else { vec![id] };
            out.push(DocRequest::Run(Command::SetVisible {
                ids,
                visible: !visible,
            }));
        }

        // The name, or a box to type a new one in.
        let name_rect = Rect::from_min_max(
            pos2(x, rect.top() + 1.0),
            pos2((eye.left() - 6.0).max(x + 20.0), rect.bottom() - 1.0),
        );
        let renaming_here = self.renaming.as_ref().is_some_and(|r| r.id == id);
        if renaming_here {
            self.rename_box(ui, (name_rect, response.id), out);
        } else {
            let color = if selected {
                theme::TEXT_STRONG
            } else if name_shown {
                theme::TEXT
            } else {
                theme::TEXT_WEAK.gamma_multiply(0.7)
            };
            let name_painter = ui.painter_at(name_rect);
            name_painter.text(
                pos2(name_rect.left(), rect.center().y),
                Align2::LEFT_CENTER,
                &name,
                FontId::proportional(13.0),
                color,
            );
        }

        // Clicks on the row itself (the arrow and eye take their own).
        if !renaming_here {
            // A double-click renames: both clicks on this row, with no
            // Ctrl or Shift (two quick Ctrl + clicks add two rows).
            let keys = crate::selecting::click_modifiers(ui.ctx());
            let rename = response.double_clicked()
                && self.last_clicked == Some(id)
                && !keys.command
                && !keys.shift;
            if rename {
                doc.set_selection([id]);
                self.start_rename(doc, id);
                self.last_clicked = None;
            } else if response.clicked() {
                self.click(ui, doc, id, rows);
                self.last_clicked = Some(id);
                // The object's own settings, not a modifier's.
                *picked = None;
            } else if response.secondary_clicked() && !selected {
                doc.set_selection([id]);
                self.anchor = Some(id);
            }
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            // A quick Ctrl + click that moves a few points on the way is a
            // drag to egui: with Ctrl (or Shift) held, the row joins the
            // selection rather than replacing it, as the click would have.
            let keys = crate::selecting::click_modifiers(ui.ctx());
            let ids = if doc.is_selected(id) {
                doc.selection()
            } else if keys.command || keys.shift {
                let mut ids = doc.selection();
                ids.push(id);
                doc.set_selection(ids.iter().copied());
                self.anchor = Some(id);
                ids
            } else {
                doc.set_selection([id]);
                vec![id]
            };
            self.dragging = Some(ids);
        }
        response.context_menu(|ui| {
            crate::dialog::scrolls_when_low(ui, |ui| context_menu(ui, doc, self, out));
        });
        rect
    }

    /// A left click on a row: select it alone, add or remove it (Ctrl), or
    /// select the run from the last clicked row to it (Shift).
    fn click(&mut self, ui: &Ui, doc: &mut Document, id: ObjectId, rows: &[(ObjectId, usize)]) {
        // The keys held for this click, not those held at the end of the
        // frame (Ctrl may be let go in the same frame).
        let modifiers = crate::selecting::click_modifiers(ui.ctx());
        if modifiers.shift
            && let Some(anchor) = self.anchor
        {
            let position = |target| rows.iter().position(|(r, _)| *r == target);
            if let (Some(a), Some(b)) = (position(anchor), position(id)) {
                let (from, to) = (a.min(b), a.max(b));
                let run = rows[from..=to].iter().map(|(r, _)| *r);
                if modifiers.command {
                    let mut ids = doc.selection();
                    ids.extend(run);
                    doc.set_selection(ids);
                } else {
                    doc.set_selection(run);
                }
                return;
            }
        }
        if modifiers.command {
            doc.toggle_selected(id);
        } else {
            doc.set_selection([id]);
        }
        self.anchor = Some(id);
    }

    /// The text box for a new name. Enter (or clicking elsewhere) keeps
    /// the name; Esc goes back to the old one. The keyboard goes to `row`
    /// afterwards.
    fn rename_box(
        &mut self,
        ui: &mut Ui,
        (rect, row): (Rect, egui::Id),
        out: &mut Vec<DocRequest>,
    ) {
        let Some(renaming) = self.renaming.as_mut() else {
            return;
        };
        let box_id = ui.id().with(("rename", renaming.id));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let output = egui::TextEdit::singleline(&mut renaming.text)
            .id(box_id)
            .desired_width(rect.width())
            .margin(vec2(4.0, 1.0))
            .show(&mut child);
        let response = output.response;
        focus::then_to(ui.ctx(), box_id, row);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, tr("New name")));
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            // Esc: keep the old name. (The box gives up the keyboard on
            // Esc, but only reports it a frame later.)
            self.renaming = None;
            ui.memory_mut(|m| m.surrender_focus(box_id));
            return;
        }
        if renaming.just_started {
            renaming.just_started = false;
            response.request_focus();
            let mut state = output.state;
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(renaming.text.chars().count()),
            );
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), box_id);
        } else if response.lost_focus() {
            out.push(DocRequest::Run(Command::Rename {
                id: renaming.id,
                name: renaming.text.clone(),
            }));
            self.renaming = None;
        }
    }

    /// While rows are dragged: shows where they would land, and moves them
    /// there when the mouse button is let go.
    fn follow_drag(
        &mut self,
        ui: &Ui,
        doc: &Document,
        rows: &[(Option<ObjectId>, Rect)],
        out: &mut Vec<DocRequest>,
    ) {
        let Some(dragged) = self.dragging.clone() else {
            return;
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let target = pointer.and_then(|at| drop_target(doc, &dragged, rows, at));
        if let Some((target, rect)) = target {
            let accent = theme::accent(ui.ctx()).colors();
            let painter = ui.painter();
            let stroke = Stroke::new(2.0, accent.light);
            match target {
                DropAt::Before(_) => {
                    painter.hline(rect.x_range(), rect.top(), stroke);
                }
                DropAt::After(_) | DropAt::End => {
                    painter.hline(rect.x_range(), rect.bottom(), stroke);
                }
                DropAt::Into(_) => {
                    painter.rect_stroke(rect.shrink(1.0), 3.0, stroke, egui::StrokeKind::Inside);
                }
            }
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::NoDrop);
        }
        if ui.input(|i| !i.pointer.any_down()) {
            self.dragging = None;
            if let Some((target, _)) = target
                && let Some(command) = move_command(doc, dragged, target)
            {
                if let DropAt::Into(parent) = target {
                    self.folded.remove(&parent);
                }
                out.push(DocRequest::Run(command));
            }
        }
    }
}

/// Where rows dragged to `at` would land, with the row it refers to (for
/// drawing), or `None` where they can't go (onto themselves, or into
/// something inside them).
fn drop_target(
    doc: &Document,
    dragged: &[ObjectId],
    rows: &[(Option<ObjectId>, Rect)],
    at: egui::Pos2,
) -> Option<(DropAt, Rect)> {
    let scene = doc.scene();
    let (row, rect) = rows.iter().find(|(_, r)| r.contains(at)).copied()?;
    let Some(id) = row else {
        // The empty space below: the line goes under the last row.
        let last = rows.iter().rev().find(|(r, _)| r.is_some())?;
        return Some((DropAt::End, last.1));
    };
    if dragged.iter().any(|d| scene.is_inside(id, *d)) {
        return None;
    }
    let share = (at.y - rect.top()) / rect.height().max(1.0);
    let target = if share < 0.25 {
        DropAt::Before(id)
    } else if share > 0.75 {
        DropAt::After(id)
    } else {
        DropAt::Into(id)
    };
    Some((target, rect))
}

/// The command that moves `ids` to `target`.
fn move_command(doc: &Document, ids: Vec<ObjectId>, target: DropAt) -> Option<Command> {
    let scene = doc.scene();
    let (parent, index) = match target {
        DropAt::Before(id) => {
            let place = scene.place(id)?;
            (place.parent, place.index)
        }
        DropAt::After(id) => {
            let place = scene.place(id)?;
            (place.parent, place.index + 1)
        }
        DropAt::Into(id) => (Some(id), scene.children(Some(id)).len()),
        DropAt::End => (None, scene.children(None).len()),
    };
    Some(Command::Move { ids, parent, index })
}

/// The icon for a kind of primitive, as on the command palette.
pub(crate) fn shape_icon(kind: PrimitiveKind) -> Icon {
    match kind {
        PrimitiveKind::Cube => Icon::Cube,
        PrimitiveKind::Plane => Icon::Plane,
        PrimitiveKind::Cylinder => Icon::Cylinder,
        PrimitiveKind::Sphere => Icon::Sphere,
        PrimitiveKind::Disc => Icon::Disc,
        PrimitiveKind::Tube => Icon::Tube,
        PrimitiveKind::Cone => Icon::Cone,
        PrimitiveKind::Icosphere => Icon::Icosphere,
        PrimitiveKind::Torus => Icon::Torus,
        PrimitiveKind::Capsule => Icon::Capsule,
        PrimitiveKind::Dome => Icon::Dome,
        PrimitiveKind::Elbow => Icon::Elbow,
        PrimitiveKind::Sector => Icon::Sector,
        PrimitiveKind::Gear => Icon::Gear,
        PrimitiveKind::HexGrid => Icon::HexGrid,
        PrimitiveKind::HexSphere => Icon::HexSphere,
        PrimitiveKind::Stairs => Icon::Stairs,
        PrimitiveKind::Arch => Icon::Arch,
    }
}

/// A small triangle: pointing right when folded, down when open.
fn fold_arrow(painter: &egui::Painter, rect: Rect, folded: bool, color: Color32) {
    let c = rect.center();
    let points = if folded {
        vec![
            c + vec2(-2.5, -4.0),
            c + vec2(3.0, 0.0),
            c + vec2(-2.5, 4.0),
        ]
    } else {
        vec![
            c + vec2(-4.0, -2.5),
            c + vec2(4.0, -2.5),
            c + vec2(0.0, 3.0),
        ]
    };
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// An entry with its shortcut written beside it; `ready` is why it is greyed
/// out, if it is.
fn entry(
    ui: &mut Ui,
    label: &str,
    shortcut: Option<&KeyboardShortcut>,
    ready: Result<(), &str>,
) -> bool {
    let mut button = egui::Button::new(label);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(shortcut));
    }
    let why = ready.err().unwrap_or_default();
    let clicked = ui.add_when(ready.is_ok(), why, button).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// `why` something can't be done, unless it is `ready`.
fn needs(ready: bool, why: &str) -> Result<(), &str> {
    if ready { Ok(()) } else { Err(why) }
}

/// Undo and Redo, naming what they would do.
pub(crate) fn undo_entries(ui: &mut Ui, doc: &Document, out: &mut Vec<DocRequest>) {
    let undo = doc
        .undo_label()
        .map_or(tr("Undo").to_string(), |l| crate::trf!("Undo: {}", l));
    let ready = doc.undo_label().map(|_| ()).ok_or(tr("Nothing to undo"));
    if entry(ui, &undo, Some(&UNDO_SHORTCUT), ready) {
        out.push(DocRequest::Undo);
    }
    let redo = doc
        .redo_label()
        .map_or(tr("Redo").to_string(), |l| crate::trf!("Redo: {}", l));
    let ready = doc.redo_label().map(|_| ()).ok_or(tr("Nothing to redo"));
    if entry(ui, &redo, Some(&REDO_SHORTCUT), ready) {
        out.push(DocRequest::Redo);
    }
}

/// Rename, Delete, Select all and Deselect (the Objects panel's menus).
pub(crate) fn selection_entries(
    ui: &mut Ui,
    doc: &mut Document,
    manager: &mut ObjectManager,
    out: &mut Vec<DocRequest>,
) {
    rename_delete_entries(ui, doc, manager, out);
    let selection = doc.selection();
    ui.separator();
    let ready = needs(!doc.scene().is_empty(), tr("The scene is empty"));
    if entry(ui, tr("Select all"), None, ready) {
        let all: Vec<ObjectId> = doc.scene().walk().into_iter().map(|(id, _)| id).collect();
        doc.set_selection(all);
    }
    if entry(
        ui,
        tr("Deselect"),
        Some(&DESELECT_SHORTCUT),
        needs(!selection.is_empty(), tr("Nothing is selected")),
    ) {
        doc.clear_selection();
    }
}

/// Rename and Delete objects (the main Edit menu: selecting is in the
/// Select menu, decision 0126).
pub(crate) fn rename_delete_entries(
    ui: &mut Ui,
    doc: &mut Document,
    manager: &mut ObjectManager,
    out: &mut Vec<DocRequest>,
) {
    let selection = doc.selection();
    let single = (selection.len() == 1).then(|| selection[0]);
    let one = needs(single.is_some(), tr("Select one object first"));
    if entry(ui, tr("Rename"), None, one)
        && let Some(id) = single
    {
        manager.start_rename(doc, id);
    }
    let delete = CommandId::Delete.info();
    if entry(
        ui,
        delete.name,
        delete.shortcut.as_ref(),
        needs(
            !selection.is_empty(),
            tr("Select one or more objects first"),
        ),
    ) {
        out.push(DocRequest::Run(Command::Delete(selection.clone())));
    }
}

/// New group, Group objects, Ungroup, Show and Hide.
pub(crate) fn object_entries(ui: &mut Ui, doc: &Document, out: &mut Vec<DocRequest>) {
    let selection = doc.selection();
    let any = needs(
        !selection.is_empty(),
        tr("Select one or more objects first"),
    );
    let (new_group, group, ungroup) = (
        CommandId::NewGroup.info(),
        CommandId::Group.info(),
        CommandId::Ungroup.info(),
    );
    if entry(ui, new_group.name, new_group.shortcut.as_ref(), Ok(())) {
        out.push(DocRequest::Run(Command::Create(ObjectKind::Group)));
    }
    if entry(ui, group.name, group.shortcut.as_ref(), any) {
        out.push(DocRequest::Run(Command::Group(selection.clone())));
    }
    if entry(
        ui,
        ungroup.name,
        ungroup.shortcut.as_ref(),
        needs(has_group(doc, &selection), tr("Select a group first")),
    ) {
        out.push(DocRequest::Run(Command::Ungroup(selection.clone())));
    }
    make_editable_entry(ui, doc, out);
    apply_entries(ui, doc, out);
    ui.separator();
    for (label, visible) in [(tr("Show"), true), (tr("Hide"), false)] {
        if entry(ui, label, None, any) {
            out.push(DocRequest::Run(Command::SetVisible {
                ids: selection.clone(),
                visible,
            }));
        }
    }
}

/// The Apply transforms choices (decision 0089): their names, what they
/// apply and what they do.
pub(crate) const APPLY_CHOICES: [(&str, ApplyParts, &str); 5] = [
    (
        crate::text!("Rotation and scale"),
        ApplyParts::ROTATION_AND_SCALE,
        crate::text!(
            "Turn the objects back to 0° and 100%; they stay where they are and look the same"
        ),
    ),
    (
        crate::text!("Position"),
        ApplyParts {
            position: true,
            rotation: false,
            scale: false,
        },
        crate::text!(
            "Put the objects' pivots at the world centre (their parent's); the shapes stay put"
        ),
    ),
    (
        crate::text!("Rotation"),
        ApplyParts {
            position: false,
            rotation: true,
            scale: false,
        },
        crate::text!("Turn the objects back to 0°; the shapes keep the turn"),
    ),
    (
        crate::text!("Scale"),
        ApplyParts {
            position: false,
            rotation: false,
            scale: true,
        },
        crate::text!("Size the objects back to 100%; the shapes keep the size"),
    ),
    (
        crate::text!("Position, rotation and scale"),
        ApplyParts::ALL,
        crate::text!("All three: the objects' placement back to none, the shapes where they were"),
    ),
];

/// The name of the Apply transforms menu.
pub(crate) const APPLY_MENU: &str = crate::text!("Apply transforms");

/// The Apply transforms menu (decision 0089): the objects' placement
/// goes back to none while they look the same, so edits measure as they
/// look.
pub(crate) fn apply_entries(ui: &mut Ui, doc: &Document, out: &mut Vec<DocRequest>) {
    let any = !doc.selection().is_empty();
    ui.add_enabled_ui(any, |ui| {
        crate::dialog::menu(ui, tr(APPLY_MENU), |ui| apply_choices(ui, doc, out));
    })
    .response
    .greyed_because(tr("Select the objects to apply first"));
}

/// Apply transforms' choices: which parts of the placement.
pub(crate) fn apply_choices(ui: &mut Ui, doc: &Document, out: &mut Vec<DocRequest>) {
    for (name, parts, help) in APPLY_CHOICES {
        if ui.button(tr(name)).on_hover_text(tr(help)).clicked() {
            out.push(DocRequest::Run(Command::ApplyTransforms {
                ids: doc.selection(),
                parts,
            }));
            ui.close();
        }
    }
}

/// An object kind's icon and its colour, for the Objects panel and the
/// Attributes panel's heading.
pub(crate) fn kind_icon(kind: &ObjectKind) -> (Icon, egui::Color32) {
    match kind {
        ObjectKind::Primitive(p) => (shape_icon(p.kind()), tint::SHAPE),
        ObjectKind::Mesh(_) => (Icon::Polygons, tint::SHAPE),
        // White, not blue: its shape is another object's.
        ObjectKind::Instance(_) => (Icon::Instance, tint::ICON),
        // A curve (decision 0138): its ready-made kind's, or the pen's.
        ObjectKind::Curve(c) => (
            match &c.shape {
                scene::CurveShape::Ready(r) => crate::shape_picker::curve_icon(r.kind()),
                scene::CurveShape::Points(_) => Icon::DrawCurve,
            },
            tint::SHAPE,
        ),
        // A cage (decision 0144): white, as it has no shape of its own.
        ObjectKind::Lattice(_) => (Icon::Lattice, tint::ICON),
        _ => (Icon::Null, tint::ICON),
    }
}

/// Make editable: turns the selected shapes into plain meshes.
pub(crate) fn make_editable_entry(ui: &mut Ui, doc: &Document, out: &mut Vec<DocRequest>) {
    let selection = doc.selection();
    let can = can_make_editable(doc, &selection);
    let info = CommandId::MakeEditable.info();
    let mut button = egui::Button::new(info.name);
    if let Some(keys) = info.shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(&keys));
    }
    let response = ui
        .add_enabled(can, button)
        .on_hover_text(info.help)
        .greyed_because(tr(
            "Select a shape (a group or a mesh has no settings to bake)",
        ));
    if response.clicked() {
        out.push(DocRequest::Run(Command::MakeEditable(selection)));
        ui.close();
    }
}

/// Whether Make editable would change anything among `ids`.
pub(crate) fn can_make_editable(doc: &Document, ids: &[ObjectId]) -> bool {
    ids.iter().any(|id| doc.scene().can_make_editable(*id))
}

/// Whether any of `ids` is a group (the only kind Ungroup works on).
pub(crate) fn has_group(doc: &Document, ids: &[ObjectId]) -> bool {
    ids.iter().any(|id| {
        doc.scene()
            .object(*id)
            .is_some_and(|o| o.kind == ObjectKind::Group)
    })
}

/// The right-click menu on a row.
fn context_menu(
    ui: &mut Ui,
    doc: &mut Document,
    manager: &mut ObjectManager,
    out: &mut Vec<DocRequest>,
) {
    selection_entries(ui, doc, manager, out);
    ui.separator();
    object_entries(ui, doc, out);
    ui.separator();
    crate::attributes::settings_entries(ui, doc, &mut manager.clipboard, out);
}

/// The Objects panel's menu line: Edit, View and Object.
pub(crate) fn menus(
    ui: &mut Ui,
    doc: &mut Document,
    manager: &mut ObjectManager,
    out: &mut Vec<DocRequest>,
) {
    crate::dialog::menu(ui, tr("Edit"), |ui| {
        undo_entries(ui, doc, out);
        ui.separator();
        selection_entries(ui, doc, manager, out);
    });
    crate::dialog::menu(ui, tr("View"), |ui| {
        if entry(ui, tr("Expand all"), None, Ok(())) {
            manager.expand_all();
        }
        if entry(ui, tr("Collapse all"), None, Ok(())) {
            manager.collapse_all(doc);
        }
    });
    crate::dialog::menu(ui, tr("Object"), |ui| object_entries(ui, doc, out));
}
