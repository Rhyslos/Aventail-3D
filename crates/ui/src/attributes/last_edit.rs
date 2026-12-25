//! The last edit made (decision 0120): its settings stay in the panel
//! while it is still the object's top edit, and Change it opens it again
//! once something else is selected.

use super::edits::OpenedEdit;
use super::tool_rows::STRIPS_TAKE_NO_SHAPE;
use super::{AttributesPanel, label_width, section};
use crate::objects::DocRequest;
use crate::text::tr;
use crate::theme;
use crate::transforming::Tool;
use crate::units::Units;
use egui::{RichText, Ui, vec2};
use scene::{Document, ObjectId, Operation, Stack};

impl AttributesPanel {
    /// Keeps track of the last edit and the selection it was made with
    /// (decision 0120). Called by the workbench every frame, before
    /// anything that changes the last edit.
    pub(crate) fn track_last_edit(&mut self, doc: &Document) {
        let selection = doc.selection();
        let [id] = selection.as_slice() else {
            return;
        };
        let Some(next) = doc.scene().object(*id).map(|o| o.stack.next_edit_id()) else {
            return;
        };
        if self
            .last_anchors
            .get(id)
            .is_none_or(|(newest, _)| *newest != next)
        {
            self.last_anchors
                .insert(*id, (next, doc.element_revision()));
        }
    }

    /// Takes the selection as it is now as the one the last edit was made
    /// with: for a tool that moves the selection on after its edit (Extrude
    /// moves it to the new outer edges).
    pub(crate) fn keep_last_edit_live(&mut self, doc: &Document) {
        for id in doc.selection() {
            self.last_anchors.remove(&id);
        }
        self.track_last_edit(doc);
    }

    /// Whether object `id`'s last edit can still be changed from the
    /// panel and with Ctrl + wheel (decision 0120): nothing else has been
    /// selected since it was made.
    pub(crate) fn last_edit_is_live(&self, doc: &Document, id: ObjectId) -> bool {
        let Some(next) = doc.scene().object(id).map(|o| o.stack.next_edit_id()) else {
            return false;
        };
        self.last_anchors
            .get(&id)
            .is_some_and(|(newest, revision)| {
                *newest == next && *revision == doc.element_revision()
            })
    }

    /// The last edit's settings, if it is an extrude, inset, bevel or loop
    /// cut: they
    /// can still be changed, and the shape follows (decisions 0038 and
    /// 0040). Once another edit is made on top, it is fixed. Changes here
    /// also become the tool's settings for the next drag.
    pub(super) fn last_edit_section(
        &mut self,
        ui: &mut Ui,
        id: ObjectId,
        object: &scene::Object,
        units: Units,
        stretch: glam::Vec3,
        out: &mut Vec<DocRequest>,
    ) {
        let stack = &object.stack;
        let Some((layer, index, operation)) = last_edit(stack) else {
            return;
        };
        if operation.settings().is_none() {
            return;
        }
        if let Some(angle) = game_bevel_marks(object, operation) {
            section(ui, &crate::trf!("Last edit: {}", tr(GAME_BEVEL)));
            ui.label(
                RichText::new(game_bevel_text(angle))
                    .small()
                    .color(theme::TEXT_WEAK),
            );
            return;
        }
        section(ui, &crate::trf!("Last edit: {}", operation.describe()));
        self.edit_settings(ui, id, (layer, index), operation, units, stretch, out);
        if matches!(operation.inner(), Operation::ExtrudeEdges { .. }) && self.tool == Tool::Extrude
        {
            self.strip_extrude_rows(ui, units);
        }
    }

    /// Under an extrude of edges (a strip, which has only a Distance and
    /// Keep together), Extrude's shape and bend rows for its next drag, as
    /// the Tool section shows them: without them the rows would vanish
    /// after every strip and come back only with Ctrl + Z.
    fn strip_extrude_rows(&mut self, ui: &mut Ui, units: Units) {
        ui.push_id("next_extrude", |ui| {
            egui::Grid::new("attributes_next_extrude")
                .num_columns(2)
                .min_col_width(label_width(ui))
                .spacing(vec2(12.0, 6.0))
                .show(ui, |ui| self.next_extrude_rows(ui, units));
        });
        let note = if self.extrude_grows_strips {
            tr(STRIPS_TAKE_NO_SHAPE)
        } else {
            tr("A strip grows flat: these rows shape your next extrude of polygons.")
        };
        ui.label(RichText::new(note).small().color(theme::TEXT_WEAK));
    }

    /// Once something else is selected after an edit with settings, a
    /// line instead of its settings (decision 0120): changing them now
    /// would change that edit, not the next one. A button opens it, to
    /// change it on purpose.
    pub(super) fn left_edit_line(
        &mut self,
        ui: &mut Ui,
        doc: &Document,
        id: ObjectId,
        object: &scene::Object,
    ) {
        let stack = &object.stack;
        let Some((layer, index, operation)) = last_edit(stack) else {
            return;
        };
        if operation.settings().is_none() {
            return;
        }
        if let Some(angle) = game_bevel_marks(object, operation) {
            // Its marks are part of the game bevel: nothing to open.
            ui.add_space(6.0);
            ui.label(
                RichText::new(crate::trf!("Last edit: {}", tr(GAME_BEVEL)))
                    .small()
                    .color(theme::TEXT_WEAK),
            )
            .on_hover_text(game_bevel_text(angle));
            return;
        }
        let edit = stack.layers()[layer].entries[index].id;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::trf!("Last edit: {}", operation.describe()))
                    .small()
                    .color(theme::TEXT_WEAK),
            );
            if ui
                .small_button(tr(CHANGE_LAST_EDIT_LABEL))
                .on_hover_text(tr(
                    "You've selected something else since, so the settings above are for your \
                     next use of the tool. Open this edit to change it.",
                ))
                .clicked()
            {
                self.opened = Some(OpenedEdit::new(doc, id, edit));
            }
        });
    }
}

/// The game bevel's name in the Last edit line (decision 0156).
const GAME_BEVEL: &str = crate::text!("Game bevel");

/// The angle of the hard edges the game bevel marked, if `operation` (the
/// object's top edit) is those marks: hard edges by angle, on an object
/// now shaded by its marked edges whose modifiers end with a soft Live
/// bevel and Weighted normals, as Game bevel leaves it. Shown as the game
/// bevel rather than as "Hard edges by angle", which the person never
/// chose.
pub(crate) fn game_bevel_marks(object: &scene::Object, operation: &Operation) -> Option<f32> {
    let Operation::HardEdgesByAngle { angle } = operation.inner() else {
        return None;
    };
    let kinds: Vec<&scene::ModifierKind> = object
        .modifiers
        .iter()
        .map(|m| &m.kind)
        .filter(|k| !k.keeps_shading())
        .collect();
    let ends_as_game_bevel = matches!(
        kinds.as_slice(),
        [.., scene::ModifierKind::LiveBevel(bevel), scene::ModifierKind::WeightedNormals(_)]
            if bevel.soften
    );
    (ends_as_game_bevel && object.hardness == mesh::Hardness::Marked).then_some(*angle)
}

/// What the game bevel did to the shading, for its Last edit line.
fn game_bevel_text(angle: f32) -> String {
    crate::trf!(
        "Smoothing switched from By angle to the marked edges, with every edge sharper than \
         {}° marked hard, so the shape looks the same. The bevel and its normals are the Live \
         bevel and Weighted normals in Modifiers below; Ctrl + Z takes it all back.",
        crate::units::degrees_text(f64::from(angle))
    )
}

/// The button that opens the last edit once something else is selected
/// (decision 0120).
pub(crate) const CHANGE_LAST_EDIT_LABEL: &str = crate::text!("Change it");

/// The top edit of `stack` (where it is, and what), if any.
pub(crate) fn last_edit(stack: &Stack) -> Option<(usize, usize, &Operation)> {
    let (layer, top) = stack
        .layers()
        .iter()
        .enumerate()
        .rev()
        .find(|(_, l)| !l.entries.is_empty())?;
    let index = top.entries.len() - 1;
    Some((layer, index, &top.entries[index].operation))
}

/// Whether `operation` is the kind of edit `tool` makes.
pub(crate) fn made_by(operation: &Operation, tool: Tool) -> bool {
    matches!(
        (operation.inner(), tool),
        (
            Operation::ExtrudePolygons { .. }
                | Operation::ExtrudeBent { .. }
                | Operation::ExtrudeEdges { .. },
            Tool::Extrude
        ) | (Operation::InsetPolygons { .. }, Tool::Inset)
            | (
                Operation::BevelEdges { .. } | Operation::BevelPoints { .. },
                Tool::Bevel
            )
            | (Operation::Groove { .. }, Tool::Groove)
            | (Operation::LoopCut { .. }, Tool::LoopCut)
            | (Operation::Slit { .. }, Tool::Slit)
            | (Operation::Bridge { .. }, Tool::Bridge)
            | (Operation::Weld { .. }, Tool::Weld)
    )
}
