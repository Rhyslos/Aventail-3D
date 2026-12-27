//! The mask among the chosen layer's settings ([decision 0344](../../../../docs/decisions/0344-hidden-things-in-the-painter.md)):
//! giving it one, or inverting and removing the one it has.

use super::Change;
use super::more_menu::LayerOp;
use crate::text::tr;
use egui::Ui;
use paint::{Layer, TextureSet};

/// The button that gives the chosen layer a mask.
pub(crate) const ADD_MASK_LABEL: &str = crate::text!("Add mask");

/// The mask's row. `changed` is the layer as its settings leave it; the
/// result says whether Invert was clicked.
pub(super) fn show(
    ui: &mut Ui,
    set: &TextureSet,
    path: &[usize],
    changed: &mut Layer,
    out: &mut Vec<Change>,
) -> bool {
    let mut inverted = false;
    ui.label(tr("Mask"));
    ui.horizontal_wrapped(|ui| match &mut changed.mask {
        None => {
            ui.menu_button(tr(ADD_MASK_LABEL), |ui| {
                for op in LayerOp::MASKS {
                    let (text, hint, _) = op.info();
                    if ui.button(tr(text)).on_hover_text(tr(hint)).clicked() {
                        out.extend(op.change(set, path, false));
                    }
                }
            })
            .response
            .on_hover_text(tr(
                "Choose where the layer shows: a mask painted by hand, white shows and black \
                 hides, or one made from the shape's edges, creases or height",
            ));
        }
        Some(mask) => {
            inverted = ui
                .checkbox(&mut mask.inverted, tr("Invert mask"))
                .on_hover_text(tr(
                    "Swap what the mask shows and hides: white hides, black shows",
                ))
                .changed();
            let (_, hint, _) = LayerOp::RemoveMask.info();
            if ui.button(tr("Remove")).on_hover_text(tr(hint)).clicked() {
                out.extend(LayerOp::RemoveMask.change(set, path, false));
            }
        }
    });
    ui.end_row();
    inverted
}
