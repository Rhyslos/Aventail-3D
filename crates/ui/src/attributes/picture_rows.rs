//! The picture over the views in the Paint tab
//! ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)):
//! which one it is and where it lies, for the projection brush and for a
//! stencil alike.

use super::brush_rows::{PICTURE_SCALES, PLACE_LABEL, PictureFor, THROUGH_LABEL};
use super::folds::fold;
use super::{AttributesPanel, label, stepper};
use crate::focus::When;
use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme;
use egui::{RichText, Ui};

impl AttributesPanel {
    /// The Stencil section: whether brushes paint through the picture, which
    /// way round, and the picture itself.
    pub(super) fn stencil_section(&mut self, ui: &mut Ui) {
        let some = self.stencil_name.is_some();
        let on = some && self.projection.through;
        let aside = if on { tr("on") } else { tr("off") };
        let title = crate::text!("Stencil");
        // (Open when it is switched on, wherever that was done, as an open or
        // closed section is remembered.)
        let id = if on { "stencil_on" } else { "stencil" };
        fold(ui, id, title, aside, on, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut now = on;
                let switch = ui.checkbox(&mut now, tr(THROUGH_LABEL)).on_hover_text(tr(
                    "The picture lies over the views like a stencil: whichever brush you \
                         paint with, its light parts let the paint through and its dark parts \
                         stop it",
                ));
                if switch.changed() {
                    // (Without a picture yet, one is chosen first.)
                    if some {
                        self.projection.through = now;
                    } else {
                        self.ask_for_picture(PictureFor::Stencil);
                    }
                }
            });
            if !on {
                return;
            }
            ui.checkbox(&mut self.projection.turned_round, tr("Turned round"))
                .on_hover_text(tr(
                    "The other way round: the dark parts let the paint through, and the light \
                         ones stop it. See-through parts always stop it",
                ));
            self.picture_rows(ui, PictureFor::Stencil);
        });
    }

    /// Has the app ask for a picture file, for `what`.
    pub(crate) fn ask_for_picture(&mut self, what: PictureFor) {
        self.picture_for = what;
        self.choose_stencil = true;
    }

    /// Which picture lies over the views, and where.
    pub(super) fn picture_rows(&mut self, ui: &mut Ui, what: PictureFor) {
        let some = self.stencil_name.is_some();
        ui.horizontal_wrapped(|ui| {
            let hint = match what {
                PictureFor::Projection => {
                    tr("Choose a picture to lay over the views and paint onto the model")
                }
                _ => tr("Choose another picture to paint through"),
            };
            if ui.button(tr("Picture…")).on_hover_text(hint).clicked() {
                self.ask_for_picture(what);
            }
            let name = self
                .stencil_name
                .clone()
                .unwrap_or_else(|| tr("No picture yet").to_string());
            ui.label(RichText::new(name).color(theme::TEXT_WEAK));
        });
        // They place the picture: with none there is nothing to place.
        ui.show_when(some, tr("Choose a picture first"), |ui| {
            let placing = &mut self.projection.placing;
            ui.toggle_value(placing, tr(PLACE_LABEL)).on_hover_text(tr(
                "Take out the picture's handles: drag it to move it, a corner to size it, the \
                 round knob to turn it. Enter or Esc puts them away, to paint",
            ));
            let id = "attributes_projection";
            crate::fitting::settings_grid(ui, id, (egui::vec2(8.0, 6.0), 240.0), |ui| {
                self.place_rows(ui);
            });
        });
    }

    /// Where the picture lies, in numbers.
    fn place_rows(&mut self, ui: &mut Ui) {
        let projection = &mut self.projection;
        label(ui, tr("Scale"), tr("How big the picture is over the views"));
        let scale = &mut projection.scale;
        stepper::percent(ui, scale, PICTURE_SCALES, tr("Picture scale"));
        ui.end_row();
        label(
            ui,
            tr("Move"),
            tr("Where the picture lies: across and down from the view's middle, in points"),
        );
        let named = |response: egui::Response, name: &'static str| {
            response
                .on_hover_text(name)
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, name));
        };
        ui.horizontal_wrapped(|ui| {
            let names = [tr("Picture across"), tr("Picture down")];
            for (offset, name) in projection.offset.iter_mut().zip(names) {
                let field = NumberField::new(offset).range(-5000.0..=5000.0).speed(1.0);
                named(ui.add(field), name);
            }
            if ui.small_button(tr("Centre")).clicked() {
                projection.offset = [0.0, 0.0];
            }
        });
        ui.end_row();
        label(
            ui,
            tr("Turn"),
            tr("How far the picture is turned, clockwise"),
        );
        let mut degrees = projection.turn.to_degrees();
        let field = NumberField::new(&mut degrees)
            .range(-180.0..=180.0)
            .speed(1.0)
            .suffix("°");
        let response = ui.add(field);
        if response.changed() {
            projection.turn = degrees.to_radians();
        }
        named(response, tr("Picture turned"));
        ui.end_row();
        label(
            ui,
            tr("Shown"),
            tr("How strongly the picture shows over the views while you paint"),
        );
        stepper::percent(ui, &mut projection.shown, (0.0, 1.0), tr("Picture shown"));
        ui.end_row();
    }
}
