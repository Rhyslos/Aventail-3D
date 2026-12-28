//! Asking before a merge that changes what is seen
//! ([decision 0358](../../../../docs/decisions/0358-merging-keeps-the-look.md)):
//! one line on what will look different, Merge anyway or Cancel.

use super::more_menu::LayerOp;
use super::{Change, PaintLayersPanel};
use crate::dialog::{Dialog, help, main_button, plain_button};
use crate::text::tr;
use egui::{Key, Modifiers};
use paint::{LayerPath, MergeChange, TextureSet};
use scene::Document;

/// The question's title and its buttons.
pub(crate) const MERGE_TITLE: &str = crate::text!("Merge down?");
pub(crate) const MERGE_ANYWAY: &str = crate::text!("Merge anyway");
pub(crate) const MERGE_CANCEL: &str = crate::text!("Cancel");

/// A merge waiting for an answer.
#[derive(Debug)]
pub(super) struct MergeQuestion {
    pub(super) material: String,
    /// The painting merged, and where the one layer then is.
    pub(super) set: TextureSet,
    pub(super) path: LayerPath,
    pub(super) changes: MergeChange,
    /// The project it was made from: another change since, and it is asked
    /// no more.
    pub(super) revision: u64,
}

/// What will look different, in one line.
fn words(changes: MergeChange) -> String {
    let blend = |blend| tr(super::blend_name(blend));
    match changes {
        MergeChange::Hidden => {
            tr("The layer under it is hidden, so both will be hidden.").to_string()
        }
        MergeChange::TakesTheBlend(mode) => crate::trf!(
            "This layer will look different: it takes on {}, the blend mode of the layer under \
             it.",
            blend(mode)
        ),
        MergeChange::LosesTheBlend(mode) => crate::trf!(
            "This layer will look different where the one under it is see-through: its blend \
             mode, {}, no longer reaches the layers further down.",
            blend(mode)
        ),
        MergeChange::Clipped => tr(
            "This layer will show in fewer places: the one under it is clipped, and it will be \
             clipped with it.",
        )
        .to_string(),
        MergeChange::ChangesLess => tr(
            "Only the layer under it will keep the changed colours: the layers further down go \
             back to their own.",
        )
        .to_string(),
        MergeChange::ClippedOver => tr(
            "Clipped layers will show in more places, or more strongly, where the paint under \
             them is see-through.",
        )
        .to_string(),
    }
}

impl PaintLayersPanel {
    /// Whether a merge waits for an answer.
    pub(crate) fn asks_to_merge(&self) -> bool {
        self.merge_question.is_some()
    }

    /// Shows the question, and merges when that is the answer: one undo
    /// step.
    pub(crate) fn merge_question_window(
        &mut self,
        ctx: &egui::Context,
        doc: &mut Document,
        note: &mut Option<String>,
    ) {
        let Some(question) = &self.merge_question else {
            return;
        };
        if question.revision != doc.revision() {
            self.merge_question = None;
            return;
        }
        let mut answer = None;
        Dialog::new(tr(MERGE_TITLE), 420.0)
            .id("merge_question")
            .modal()
            .show(ctx, |d| {
                d.header(false, |_| {});
                d.body(|ui| {
                    ui.label(words(question.changes));
                    help(ui, tr("Ctrl + Z takes a merge back. Esc: cancel"));
                });
                d.footer(None, |ui| {
                    if main_button(ui, tr(MERGE_ANYWAY)).clicked() {
                        answer = Some(true);
                    }
                    if plain_button(ui, tr(MERGE_CANCEL)).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            answer = Some(false);
        }
        let Some(answer) = answer else { return };
        let Some(question) = self.merge_question.take() else {
            return;
        };
        if answer {
            let (_, _, label) = LayerOp::MergeDown.info();
            let change = Change::Set {
                set: question.set,
                label,
                key: None,
                choose: Some(question.path),
                remake: false,
            };
            self.apply(ctx, doc, &question.material, vec![change], note);
        }
    }
}
