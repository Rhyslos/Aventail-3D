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
            crate::focus::menu_button(ui, tr(ADD_MASK_LABEL), |ui| {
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

/// The button that takes a smart mask's touch-ups away.
pub(crate) const CLEAR_TOUCH_LABEL: &str = crate::text!("Clear touch-ups");

/// The row of a smart mask's touch-ups ([decision 0356](../../../../docs/decisions/0356-touching-up-smart-masks.md)):
/// how to paint them, or the button that takes them away. Whether it was
/// clicked.
pub(super) fn touch_row(ui: &mut Ui, mask: &mut paint::Mask) -> bool {
    if mask.smart.is_none() {
        return false;
    }
    ui.label(tr("Touch up"));
    let mut cleared = false;
    if mask.touch.is_some() {
        if ui
            .button(tr(CLEAR_TOUCH_LABEL))
            .on_hover_text(tr(
                "Take away what you painted on the mask, and leave it as it is made from the \
                 settings above",
            ))
            .clicked()
        {
            mask.clear_touch();
            cleared = true;
        }
    } else {
        ui.label(
            egui::RichText::new(tr(
                "Click the mask's picture in the list, then paint: white shows, black hides.",
            ))
            .small()
            .color(crate::theme::TEXT_WEAK),
        );
    }
    ui.end_row();
    cleared
}
