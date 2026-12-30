//! The reference picture beside the painting
//! ([decision 0355](../../../../../docs/decisions/0355-a-reference-picture.md)):
//! brought in, taken away, shown over the view, and colours taken from it.

use super::super::Workbench;
use crate::attributes::PictureFor;
use crate::paint_area::Pane;
use crate::reference_view;
use crate::text::tr;
use crate::viewport::ReferenceAsk;
use egui::Rect;

/// The gap over the view's controls and the tools beside them.
const OVER_THE_TOOLS: f32 = 2.0;

impl Workbench {
    /// Does what the view's Show list asked of the reference picture.
    pub(in crate::workbench) fn carry_out_reference_ask(&mut self) {
        match self.viewport.reference_asked.take() {
            Some(ReferenceAsk::Choose) => self.attributes.ask_for_picture(PictureFor::Reference),
            Some(ReferenceAsk::Remove) => self.set_reference(None),
            None => {}
        }
    }

    /// Gives the project the reference picture `reference`, or none.
    pub(super) fn set_reference(&mut self, reference: Option<paint::Reference>) {
        let brought = reference.as_ref().map(|r| r.name.clone());
        let command = scene::Command::SetReference(reference);
        match self.document.execute(command) {
            Ok(_) => {
                self.viewport.options_mut().reference.hidden = false;
                self.note = Some(match brought {
                    Some(name) => crate::trf!(
                        "{} is in the corner of the view: click on it to take a colour.",
                        name
                    ),
                    None => tr("The reference picture is gone from the project.").to_string(),
                });
            }
            Err(why) => {
                self.note = Some(crate::trf!(
                    "Couldn't change the reference picture: {}.",
                    why
                ));
                self.note_is_a_mistake();
            }
        }
    }

    /// Shows the reference picture over `pane`, the Paint page's view, and
    /// takes the colour clicked on it.
    pub(in crate::workbench) fn show_reference(&mut self, ctx: &egui::Context, pane: &Pane) {
        let Some(reference) = self.document.scene().paint().reference() else {
            reference_view::forget(ctx);
            return;
        };
        // Under the brush bar and over the tools.
        let bar = egui::pos2(pane.rect.left(), pane.bar_top);
        let top = crate::paint_bar::below(ctx, bar, pane.rect.width());
        let controls = self.viewport.paint_controls();
        let bottom = controls.map_or(pane.rect.bottom(), |c| c.top() - OVER_THE_TOOLS);
        let room = Rect::from_x_y_ranges(pane.rect.x_range(), top..=bottom);
        let place = &mut self.viewport.options_mut().reference;
        let pick = self.brushing.pick_now;
        let Some(colour) = reference_view::show(ctx, room, reference, place, pick) else {
            return;
        };
        self.brushing.pick_now = false;
        self.attributes.picking = false;
        let name = reference.name.clone();
        self.take_up_colour(colour, &name);
    }
}
