//! A decal's settings, under the layer list
//! ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)).

use super::PaintLayersPanel;
use crate::attributes::brush_rows::PLACE_LABEL;
use crate::text::tr;
use egui::Ui;
use paint::Decal;

/// The two ways a decal lies on the model.
pub(crate) const WRAPPED: &str = crate::text!("Wrapped round");
pub(crate) const FLAT: &str = crate::text!("Laid across");

impl PaintLayersPanel {
    /// The button for its handles, and how it lies. Whether that changed.
    pub(super) fn decal_rows(&mut self, ui: &mut Ui, decal: &mut Decal) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            self.handles_button(ui);
            changed = lies_row(ui, decal);
        });
        ui.add_space(4.0);
        changed
    }

    fn handles_button(&mut self, ui: &mut Ui) {
        let mut out = self.decal_box_out;
        let button = ui.toggle_value(&mut out, tr(PLACE_LABEL));
        if button
            .on_hover_text(tr(
                "Show the decal's handles on the model: drag it to slide it over the surface, a \
                 corner to size it, a side to stretch it, the round knob to turn it. Enter or Esc \
                 puts them away",
            ))
            .changed()
        {
            self.decal_box_asked = Some(out);
        }
    }
}

/// How it lies: whether that changed.
fn lies_row(ui: &mut Ui, decal: &mut Decal) -> bool {
    let mut changed = false;
    for (flat, name, hint) in [
        (
            false,
            WRAPPED,
            crate::text!(
                "It bends round edges and curves like a sticker, as far as the surface \
                         goes on without a gap"
            ),
        ),
        (
            true,
            FLAT,
            crate::text!(
                "It lies straight across gaps and separate parts, such as the planks of a \
                         crate, and stops where the surface turns away"
            ),
        ),
    ] {
        let chosen = ui.radio(decal.flat == flat, tr(name));
        if chosen.on_hover_text(tr(hint)).clicked() && decal.flat != flat {
            decal.flat = flat;
            changed = true;
        }
    }
    changed
}
