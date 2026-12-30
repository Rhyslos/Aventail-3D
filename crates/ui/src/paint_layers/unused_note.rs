//! The note about paint nothing uses ([decision 0338](../../../../docs/decisions/0338-quick-strokes-big-paintings.md)):
//! deleting an object leaves its painting in the project, for undo to
//! bring back. The Paint layers panel says so when there is some, and
//! offers to take it out: never by itself, and `Ctrl + Z` brings it back.

use crate::focus::Folds;
use crate::text::tr;
use crate::theme;
use egui::{RichText, Ui};
use scene::Document;

/// The note's heading, before how many there are and their size.
pub(crate) const UNUSED: &str = crate::text!("Paint nothing uses");
/// The button's text.
pub(crate) const TAKE_OUT: &str = crate::text!("Take it out");

/// Paint nothing uses, as the panel last found it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Unused {
    /// The document's revision it was looked for at.
    at: Option<u64>,
    /// The materials' names, and how many bytes each one's paint takes.
    found: Vec<(String, usize)>,
}

/// A size as a person reads it.
fn megabytes(bytes: usize) -> String {
    let megabytes = bytes as f64 / 1e6;
    if megabytes < 0.1 {
        tr("under 0.1 MB").to_string()
    } else {
        crate::trf!("{} MB", format!("{megabytes:.1}"))
    }
}

impl Unused {
    /// Looks again when the document has changed.
    fn look(&mut self, doc: &Document) {
        if self.at == Some(doc.revision()) {
            return;
        }
        self.at = Some(doc.revision());
        let paint = doc.scene().paint();
        self.found = (doc.scene().unused_paint().into_iter())
            .filter_map(|name| {
                let size = paint.set(&name)?.memory_size();
                Some((name, size))
            })
            .collect();
    }

    /// Draws the note if there is any; the material whose paint is to go
    /// is returned.
    pub(super) fn show(&mut self, ui: &mut Ui, doc: &Document) -> Option<String> {
        self.look(doc);
        if self.found.is_empty() {
            return None;
        }
        ui.add_space(8.0);
        let mut gone = None;
        let all: usize = self.found.iter().map(|(_, size)| size).sum();
        let heading = format!("{}: {}, {}", tr(UNUSED), self.found.len(), megabytes(all));
        egui::CollapsingHeader::new(RichText::new(heading).color(theme::TEXT_WEAK))
            .id_salt("unused_paint")
            .show_told(ui, |ui| {
                ui.label(
                    RichText::new(tr(
                        "Painted for objects you have deleted, or for a material no object has \
                         any more. It stays in the project so that undoing brings it back, and \
                         giving an object a material of that name shows it again.",
                    ))
                    .color(theme::TEXT_WEAK),
                );
                for (name, size) in &self.found {
                    ui.horizontal(|ui| {
                        let button = ui.button(tr(TAKE_OUT)).on_hover_text(tr(
                            "Take this paint out of the project, to make its file smaller. \
                             Ctrl + Z brings it back",
                        ));
                        if button.clicked() {
                            gone = Some(name.clone());
                        }
                        ui.label(format!("{name} ({})", megabytes(*size)));
                    });
                }
            });
        gone
    }
}
