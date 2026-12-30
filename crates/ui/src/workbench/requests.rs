//! The keys that change the document or the mode (undo, delete, the
//! mode keys, Tab to step back), and carrying out what the keys, menus
//! and panels asked for each frame.

use super::selection::SelectRequest;
use super::{BACK_KEY, MODE_KEYS, Workbench, leaning};
use crate::commands::CommandId;
use crate::components;
use crate::objects::{self, DocRequest};
use crate::palette::Mode;
use crate::panel::Panel;
use crate::text::tr;
use crate::transforming::Tool;
use egui::{Key, Modifiers, Ui};
use scene::{Command, ObjectId};

impl Workbench {
    /// Keys that change the document: undo, redo, delete, deselect, group
    /// and ungroup. Ignored while typing in a text box, which has its own.
    pub(super) fn document_keys(&mut self, ui: &Ui, out: &mut Vec<DocRequest>) {
        // (While a name is typed, Esc means "keep the old name", even on
        // the frame egui has already taken the keyboard away.)
        if crate::focus::in_use(ui.ctx()) || self.objects.is_renaming() {
            return;
        }
        // While the gizmo is dragged, Esc cancels the drag, and nothing
        // else happens.
        if self.uv_editor.dragging_gizmo() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.uv_editor.cancel_gizmo(&mut self.document);
            }
            return;
        }
        // The same for a UV brush stroke (its Esc is the brush's own).
        if self.uv_stroking() {
            return;
        }
        if self.viewport.dragging_gizmo() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.viewport.cancel_gizmo_drag();
            }
            return;
        }
        // The same for a modelling tool's drag.
        if self.viewport.dragging_tool() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.viewport.cancel_tool_drag();
            }
            return;
        }
        // While measuring in the UV Editor, Esc stops (decision 0115).
        if self.uv_editor.measuring()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.uv_editor.set_measuring(false);
            return;
        }
        // While a target click is awaited, Esc cancels it.
        if self.target_pick.is_some()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.cancel_target_pick();
            return;
        }
        // Draw curve (decision 0138): Enter finishes the curve, Esc cancels
        // it, Backspace takes its last point back.
        if self.tool == Tool::DrawCurve {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                self.finish_curve_and_put_away();
                return;
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.cancel_curve();
                return;
            }
            if self.curve_session.is_some()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace))
            {
                self.take_back_curve_point();
                return;
            }
        }
        // While a slit's line is drawn, Enter finishes it and Esc cancels
        // it, taking its cut back, as Esc cancels everywhere (decision
        // 0126). Tab (back to the Model mode) finishes it too.
        if self.slit_session.is_some() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                self.finish_slit();
                return;
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.cancel_slit();
                return;
            }
        }
        // Do it by the tool's numbers, or let go of what they show (decision
        // 0374).
        if self.by_number_keys(ui) {
            return;
        }
        self.delete_on_a_page(ui, out);
        let popup_open = egui::Popup::is_any_open(ui.ctx());
        let anything = !self.document.selection().is_empty();
        let mode = self.mode;
        // A modifier clicked in a list: Delete and Backspace in the Model
        // mode remove it, not its object (decision 0168).
        let picked =
            crate::modifier_list::picked_place(&self.document, self.attributes.picked_modifier)
                .filter(|_| components::kind_for(mode).is_none());
        let mut commands = Vec::new();
        ui.input_mut(|i| {
            // Ctrl+Shift+Z first: Ctrl+Z would match it too.
            if i.consume_shortcut(&objects::REDO_SHORTCUT_2)
                || i.consume_shortcut(&objects::REDO_SHORTCUT)
            {
                out.push(DocRequest::Redo);
            } else if i.consume_shortcut(&objects::UNDO_SHORTCUT) {
                out.push(DocRequest::Undo);
            }
            // The object commands with keys, from the command list. In
            // the Points, Edges and Polygons modes, Delete deletes the
            // selected elements and Backspace dissolves them instead.
            let editing = components::kind_for(mode).is_some();
            let (delete, dissolve) = if editing {
                (CommandId::DeleteElements, CommandId::Dissolve)
            } else {
                (CommandId::Delete, CommandId::Delete)
            };
            for command in [
                CommandId::Ungroup,
                CommandId::MakeEditable,
                CommandId::Group,
            ] {
                let pressed = command
                    .info()
                    .shortcut
                    .is_some_and(|keys| i.consume_shortcut(&keys));
                if pressed && anything {
                    commands.push(command);
                }
            }
            if let Some((id, index)) = picked {
                if i.consume_key(Modifiers::NONE, Key::Delete)
                    | i.consume_key(Modifiers::NONE, Key::Backspace)
                {
                    out.push(DocRequest::Run(Command::RemoveModifier { id, index }));
                }
            } else {
                if i.consume_key(Modifiers::NONE, Key::Delete) && anything {
                    commands.push(delete);
                }
                if i.consume_key(Modifiers::NONE, Key::Backspace) && anything {
                    commands.push(dissolve);
                }
            }
        });
        for command in commands {
            self.run_command(command, ui.ctx(), out);
        }
        // Esc closes an open menu first; otherwise it deselects: the
        // points, edges or polygons in those modes, else the objects.
        // With a window open, Esc closes it instead (decision 0087).
        if !popup_open
            && !self.window_open()
            && ui.input_mut(|i| i.consume_shortcut(&objects::DESELECT_SHORTCUT))
        {
            if components::kind_for(self.mode).is_some() {
                self.select_requests.push(SelectRequest::Clear);
            } else {
                self.document.clear_selection();
            }
        }
    }

    /// On the Material, Paint and Sculpt pages, Delete and Backspace act on
    /// the chosen box or layer wherever the mouse is, and never on the
    /// object, which may not even be in sight there (decision 0332). Edit →
    /// Delete objects still deletes it.
    fn delete_on_a_page(&mut self, ui: &Ui, out: &mut Vec<DocRequest>) {
        if !matches!(self.mode, Mode::Material | Mode::Paint | Mode::Sculpt) {
            return;
        }
        let (delete, dissolve) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Delete),
                i.consume_key(Modifiers::NONE, Key::Backspace),
            )
        });
        if !delete && !dissolve {
            return;
        }
        // A shape that waits, or a corner of one, before a layer.
        if self.mode == Mode::Paint && self.take_back_of_shape() {
            return;
        }
        match self.mode {
            Mode::Material => {
                self.material
                    .delete_chosen(&mut self.document, !delete, &mut self.note);
            }
            Mode::Paint => {
                self.paint_layers
                    .delete_chosen(ui.ctx(), &mut self.document, &mut self.note);
            }
            _ => self
                .layers
                .delete_chosen(&self.document, out, &mut self.note),
        }
    }

    /// Carries out what the menus, keys and panels asked for this frame,
    /// saying in the status bar what happened when it isn't plain to see.
    pub(super) fn carry_out(&mut self, requests: Vec<DocRequest>) {
        for request in requests {
            let mut refused = false;
            self.note = match request {
                DocRequest::Run(command) => {
                    let what = command.describe(self.document.scene());
                    // A modifier added to one shape shows its settings at
                    // once (decision 0168): the one whose id is new.
                    let added_to = match &command {
                        Command::AddModifier { ids, .. } if ids.len() == 1 => Some(ids[0]),
                        _ => None,
                    };
                    let ids_before = |doc: &scene::Document, id| -> Vec<scene::ModifierId> {
                        doc.scene().modifiers(id).iter().map(|m| m.id).collect()
                    };
                    let before = added_to.map(|id| ids_before(&self.document, id));
                    let places = leaning::Places::before(self.document.scene(), &command);
                    let makes_a_shape = matches!(
                        &command,
                        Command::Create(kind) if !matches!(kind, scene::ObjectKind::Group)
                    );
                    match self.run_or_rework(command, None) {
                        Ok(()) => {
                            if let (Some(id), Some(before)) = (added_to, before) {
                                let new = ids_before(&self.document, id)
                                    .into_iter()
                                    .find(|m| !before.contains(m));
                                if let Some(new) = new {
                                    self.attributes.picked_modifier = Some((id, new));
                                }
                            }
                            let new = makes_a_shape.then(|| self.made_note()).flatten();
                            new.or_else(|| places.and_then(|p| p.note(self.document.scene())))
                        }
                        Err(why) => {
                            refused = true;
                            Some(crate::trf!("Couldn't {}: {}.", what.to_lowercase(), why))
                        }
                    }
                }
                DocRequest::RunMerging(command, key) => {
                    let what = command.describe(self.document.scene());
                    match self.run_or_rework(command, Some(key)) {
                        Ok(()) => None,
                        Err(why) => {
                            refused = true;
                            Some(crate::trf!("Couldn't {}: {}.", what.to_lowercase(), why))
                        }
                    }
                }
                DocRequest::RenameMaterial(id, slot, name) => self.rename_material(id, slot, &name),
                // What is only shown isn't a step yet: Undo lets go of it.
                DocRequest::Undo if self.shows_a_result() => {
                    self.let_go_by_number();
                    self.note.take()
                }
                DocRequest::Undo | DocRequest::Redo if self.document.is_held() => Some(
                    crate::trf!("Can't undo or redo now: {}.", scene::SceneError::Held),
                ),
                // What isn't painted yet is the newest there is.
                DocRequest::Undo if self.take_back_of_shape() => continue,
                DocRequest::Undo => Some(match self.undo_newest() {
                    Ok(Some(what)) => crate::trf!("Undone: {}.", what),
                    Ok(None) => tr("Nothing to undo.").into(),
                    Err(why) => crate::trf!("Can't undo now: {}.", why),
                }),
                DocRequest::Redo => Some(match self.document.redo_must_wait() {
                    Some(why) => crate::trf!("Can't redo now: {}.", why),
                    None => match self.redo_with_lattice() {
                        Some(what) => crate::trf!("Redone: {}.", what),
                        None => tr("Nothing to redo.").into(),
                    },
                }),
                DocRequest::Select(ids) => {
                    self.document.set_selection(ids);
                    None
                }
            };
            if refused {
                self.note_is_a_mistake();
            }
        }
        if self.document.forgotten_steps() > 0 && !self.forgotten_told && self.note.is_none() {
            self.forgotten_told = true;
            self.note = Some(crate::trf!(
                "Undo memory is full ({}): the oldest steps are now forgotten as you work. \
                 Settings → Undo sets the limit.",
                self.undo_memory.short()
            ));
        }
    }

    /// What to say about the shape just made: that it was, and where it is
    /// when it can't be seen. New shapes come in the middle of the world, so
    /// a second one is inside the first (F-728).
    fn made_note(&self) -> Option<String> {
        let scene = self.document.scene();
        let new = *self.document.selection().first()?;
        let name = &scene.object(new)?.name;
        let own = scene.bounds_of([new])?;
        // A hair of slack: shapes standing on the same ground.
        let slack = glam::Vec3::splat(1e-3 * own.size().max_element().max(1.0));
        let holds = |id: ObjectId| {
            let other = scene.bounds_of([id])?;
            let inside = (other.min - slack).cmple(own.min).all()
                && (other.max + slack).cmpge(own.max).all();
            inside.then_some(other.size().length_squared())
        };
        let around = scene
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| *id != new && scene.is_shown(*id))
            .filter(|id| scene.object(*id).is_some_and(|o| o.kind.has_shape()))
            .filter_map(|id| Some((holds(id)?, id)))
            // The tightest one.
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .and_then(|(_, id)| Some(scene.object(id)?.name.clone()));
        let key = crate::TOOL_KEYS
            .iter()
            .find(|(_, t)| *t == crate::Tool::Move)?;
        let key = key.0.name();
        Some(match around {
            Some(other) => crate::trf!("{} made, inside {}. {} moves it.", name, other, key),
            None => crate::trf!("{} made. {} moves it.", name, key),
        })
    }

    /// Adds an edit layer to the selected objects that can take one, and
    /// brings the Edit layers panel to the front (decision 0091).
    pub(super) fn add_edit_layer(&mut self, requests: &mut Vec<DocRequest>) {
        let targets = crate::layers::layer_targets(&self.document);
        if targets.is_empty() {
            self.note = Some(
                tr("Select an object with a shape first: groups and instances have no edit layers.")
                    .into(),
            );
            return;
        }
        requests.push(DocRequest::Run(Command::AddLayer(targets)));
        crate::layout::show_tab(&mut self.dock, Panel::EditLayers);
    }

    /// Whether a selected object has a shape to edit (for the Points,
    /// Edges and Polygons modes).
    pub(super) fn editing_anything(&self) -> bool {
        self.document.selection().iter().any(|id| {
            self.document
                .scene()
                .object(*id)
                .is_some_and(|o| o.kind.has_shape())
        })
    }

    /// The mode keys: 1 Points, 2 Edges, 3 Polygons; the same key again
    /// goes back to the Model mode. Tab steps straight back ([`BACK_KEY`]).
    /// Not while typing (there Tab moves to the next field).
    pub(super) fn mode_keys(&mut self, ui: &Ui) {
        if crate::focus::in_use(ui.ctx()) || self.objects.is_renaming() {
            return;
        }
        for (key, mode) in MODE_KEYS {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                self.press_mode_key(mode);
            }
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, BACK_KEY)) {
            // egui would also move the keyboard focus to the next button,
            // which would then take every key: not here.
            ui.ctx()
                .memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            // (The Material editor's canvases have their own words.)
            if self.mode != Mode::Material && self.drag_under_way(ui.ctx()).is_some() {
                self.note = Some(tr("Let go of the drag (or press Esc) first, then Tab.").into());
            } else {
                self.step_back();
            }
        }
    }

    /// 1, 2 or 3. With a modelling tool in use (Extrude, Slit, Weld...),
    /// the key puts it away and selects in that mode, staying in it if
    /// already there ([decision 0060](../../../../docs/decisions/0060-mode-keys-put-tools-away.md)):
    /// pressing the mode key is how the project lead goes back to
    /// selecting. Otherwise the key switches to its mode, or back to the
    /// Model mode when already in it.
    pub(crate) fn press_mode_key(&mut self, mode: Mode) {
        if self.tool.has_settings() {
            let tool = self.tool.name();
            // Finishes a Slit line too, keeping what it cut.
            self.set_tool(Tool::Select);
            self.mode = mode;
            self.note = Some(crate::trf!(
                "{} mode: selecting ({} put away; its key brings it back).",
                mode.name(),
                tool
            ));
            return;
        }
        self.mode = if self.mode == mode { Mode::Model } else { mode };
    }

    /// With **Back to the Model mode when nothing is selected** on (decision
    /// 0175): when the selection becomes empty in the Points, Edges or
    /// Polygons mode, back to the Model mode. Only on the change, so
    /// pressing 1, 2 or 3 with nothing selected still enters the mode, where
    /// a click selects a shape.
    pub(super) fn leave_empty_element_mode(&mut self) {
        let anything = !self.document.selection().is_empty();
        let emptied = self.selected_before && !anything;
        self.selected_before = anything;
        if emptied
            && self.viewport.options().leave_element_modes_when_empty
            && components::kind_for(self.mode).is_some()
        {
            if self.tool.has_settings() {
                self.set_tool(Tool::Select);
            }
            self.mode = Mode::Model;
            self.note = Some(
                tr("Nothing selected: back in the Model mode. Click a shape to select it.").into(),
            );
        }
    }

    /// Tab: finishes whatever is going on and lands in the Model mode with
    /// the Select tool (or the Move, Rotate or Scale tool in use, which
    /// work on objects too), so a click selects objects again. A drag
    /// under way is left alone: let go (or Esc) first. In the texture
    /// painter and the Material editor Tab never leaves the mode: in the
    /// Material editor it backs out of your own box instead.
    pub(crate) fn step_back(&mut self) {
        let dragging = self.gizmo_session.is_some()
            || self.coordinates_session.is_some()
            || self.modelling_session.is_some()
            || self.loop_cut_session.is_some()
            || self.pair_session.is_some()
            || self.uv_editor.dragging_gizmo()
            || self.uv_stroking();
        if dragging {
            self.note = Some(tr("Let go of the drag (or press Esc) first, then Tab.").into());
            return;
        }
        // On the shape canvas, Tab leaves editing points, then the
        // canvas, back to the graph (decision 0273).
        if self.mode == Mode::Material && self.material.shape.is_some() {
            self.tool_menu.close();
            self.material.shape_step_back(&mut self.note);
            return;
        }
        // On the painting view, Tab goes back to the graph (decision
        // 0282), once a stroke is done.
        if self.mode == Mode::Material && self.material.paint.is_some() {
            self.tool_menu.close();
            let stroking = self.brushing.box_stroke.is_some();
            self.material.paint_step_back(stroking, &mut self.note);
            return;
        }
        // A wire or box being dragged on the material canvas: the same.
        if self.mode == Mode::Material && self.material.canvas.drag.is_some() {
            self.note = Some(tr("Let go of the drag (or press Esc) first, then Tab.").into());
            return;
        }
        let menu = self.tool_menu.is_open();
        self.tool_menu.close();
        self.target_pick = None;
        // In the Material editor, Tab never leaves it either (the project
        // lead presses Tab as "back"): inside your own box it backs out
        // one level (decision 0263); at the top it only says so.
        if self.mode == Mode::Material {
            self.material_step_back();
            return;
        }
        // In the texture painter, Tab never leaves it (the project lead
        // presses Tab as "back" and was thrown out of painting): it only
        // closes the tool menu.
        if self.mode == Mode::Paint {
            self.note = Some(
                tr(
                    "Still painting: Tab doesn't leave the texture painter. Choose the Standard \
                     tab or another mode to go back to modelling.",
                )
                .into(),
            );
            return;
        }
        let tool = self.tool.has_settings();
        if tool {
            // Finishes a Slit line too, keeping what it cut.
            self.set_tool(Tool::Select);
        }
        let mode = self.mode != Mode::Model;
        self.mode = Mode::Model;
        self.note = Some(if mode || tool || menu {
            tr("Back in the Model mode: click an object to select it.").into()
        } else {
            tr(
                "Already in the Model mode: Tab steps back here from editing points, edges or \
             polygons, or from a modelling tool.",
            )
            .into()
        });
    }
}

impl Workbench {
    /// Tab in the Material editor: out of your own box one level when
    /// inside one, otherwise stays and says how to leave.
    fn material_step_back(&mut self) {
        if self.material.inside.is_empty() {
            self.note = Some(
                tr(
                    "Still in the Material editor: Tab doesn't leave it. Choose the Standard tab \
                     or another mode to go back to modelling.",
                )
                .into(),
            );
            return;
        }
        self.material.leave_inside(1);
        self.note = Some(if self.material.inside.is_empty() {
            tr("Back out of the box: this is the graph itself.").into()
        } else {
            tr("Back out one box: Tab again goes out another.").into()
        });
    }
}

impl Workbench {
    /// Edit pivot on or off (decision 0126): the Object mode is the Model
    /// mode with Edit pivot on. From an element mode, it goes to the Model
    /// mode with Edit pivot on.
    pub(crate) fn toggle_edit_pivot(&mut self) {
        if self.mode == Mode::Object {
            self.mode = Mode::Model;
            self.note = Some(tr("Edit pivot off: the gizmo moves the objects again.").into());
        } else {
            self.mode = Mode::Object;
            self.note = Some(
                tr(
                    "Edit pivot on: the gizmo moves and turns the pivots, not the shapes. \
                 Click Edit pivot again (or press Tab) to stop.",
                )
                .into(),
            );
        }
    }
}
