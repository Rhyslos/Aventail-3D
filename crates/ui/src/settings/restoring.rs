//! Putting everything back to standard
//! ([decision 0362](../../../../docs/decisions/0362-settings-faults-first.md)):
//! a question in the Settings window, with what to put back to tick.
//!
//! What the settings are is in [`super::pages`]: one that is described
//! there is put back, so none can be forgotten.

use super::held;
use super::rows::tick;
use super::window::Ask;
use crate::dialog;
use crate::focus::When;
use crate::text::tr;
use config::Settings;
use egui::Ui;

/// The entry that asks the question.
pub(crate) const EVERYTHING_BACK: &str = crate::text!("Everything back to standard…");
/// The button that does it, once asked.
pub(crate) const PUT_BACK: &str = crate::text!("Put them back");

/// What is ticked to go back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ticks {
    settings: bool,
    /// The colours and lights of a look of one's own.
    own_look: bool,
    layouts: bool,
}

impl Default for Ticks {
    fn default() -> Self {
        Self {
            settings: true,
            own_look: false,
            layouts: false,
        }
    }
}

impl Ticks {
    /// Draws the question. `Some(true)` once it is answered with yes,
    /// `Some(false)` with no.
    pub(super) fn show(&mut self, ui: &mut Ui) -> Option<bool> {
        let mut answer = None;
        dialog::heading(ui, tr("Put everything back to standard?"));
        dialog::help(
            ui,
            tr(
                "As it was when the app was new. Undo at the foot of this window brings the \
                 settings back while it is open, and a copy of your settings file is kept in \
                 its folder.",
            ),
        );
        ui.add_space(8.0);
        for (on, name, help) in [
            (
                &mut self.settings,
                tr("Every setting in this window"),
                tr("On all its pages. Not what belongs to this project"),
            ),
            (
                &mut self.own_look,
                tr("The colours and lights of your own look"),
                tr("Settings → Viewport → Look, Custom"),
            ),
            (
                &mut self.layouts,
                tr("Where the panels are"),
                tr("As View → Reset panel layout does. Undo doesn't bring this back"),
            ),
        ] {
            ui.horizontal(|ui| {
                let response = tick(ui, on, name);
                let words = ui
                    .add(egui::Label::new(name).sense(egui::Sense::CLICK))
                    .on_hover_text(help);
                // (The tick has the same words already.)
                crate::focus::quiet(&words);
                if words.clicked() {
                    *on = !*on;
                }
                response.on_hover_text(help);
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let any = self.settings || self.own_look || self.layouts;
            ui.show_when(any, tr("Tick what to put back first"), |ui| {
                if dialog::main_button(ui, tr(PUT_BACK)).clicked() {
                    answer = Some(true);
                }
            });
            if dialog::plain_button(ui, tr("Cancel")).clicked() {
                answer = Some(false);
            }
        });
        answer
    }

    /// Puts back what is ticked. Gives the ids of the settings among it,
    /// and what the app has to do besides.
    pub(super) fn put_back(self, settings: &mut Settings) -> (Vec<&'static str>, Vec<Ask>) {
        let ids: Vec<&'static str> = held::all()
            .filter(|h| (self.settings && h.in_window()) || (self.own_look && h.is_made()))
            .map(held::Held::id)
            .collect();
        for id in &ids {
            settings.put_back(id);
        }
        let mut asks = vec![Ask::KeepCopy];
        if self.layouts {
            asks.push(Ask::ResetLayout);
        }
        (ids, asks)
    }
}
