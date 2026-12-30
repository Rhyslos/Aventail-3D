//! The bar above the canvas: which of the project's graphs is shown, a
//! new one, renaming and deleting it (decision 0258). Graphs are part of
//! the project, saved with it; each change is an undo step. Inside one of
//! your own boxes (decision 0263) it shows the way back out instead: the
//! graph, then each own box opened, each a button back to it.

use super::MaterialEditor;
use crate::text::tr;
use crate::theme;
use egui::{RichText, Ui};
use matgraph::{GraphEdit, GraphId};
use scene::{Command, Document};

/// The graph list's accessible name.
pub(crate) const GRAPH_LIST_LABEL: &str = crate::text!("Material graph shown");
/// The button that renames the graph.
pub(crate) const RENAME_LABEL: &str = crate::text!("Rename");
/// The list Rename and Delete graph move into when the bar is narrow.
pub(crate) const GRAPH_MORE_LABEL: &str = crate::text!("More for this graph");
/// How much room the bar needs for every button, and for all of them but
/// Rename and Delete graph.
const FULL_BAR: f32 = 1010.0;
const MIDDLE_BAR: f32 = 860.0;
/// The button that deletes the graph.
pub(crate) const DELETE_LABEL: &str = crate::text!("Delete graph");

impl MaterialEditor {
    /// The graphs bar.
    pub(super) fn graphs_bar(
        &mut self,
        ui: &mut Ui,
        document: &mut Document,
        note: &mut Option<String>,
    ) {
        if !self.inside.is_empty() {
            self.way_back(ui, document);
            return;
        }
        let graphs: Vec<(GraphId, String)> = document
            .scene()
            .graphs()
            .iter()
            .map(|(id, g)| (id, g.name().to_string()))
            .collect();
        let room = ui.available_width();
        let narrow = room < FULL_BAR;
        let list_width = if room < MIDDLE_BAR { 130.0 } else { 200.0 };
        let mut rename = false;
        let mut delete = false;
        let shown = self
            .graph
            .and_then(|id| graphs.iter().find(|(g, _)| *g == id))
            .map(|(_, name)| name.clone());
        if let Some((name, first)) = &mut self.renaming_graph {
            let field = ui.add(egui::TextEdit::singleline(name).desired_width(200.0));
            if std::mem::take(first) {
                field.request_focus();
            }
            let (enter, escape) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            let done = ui.button(tr("Done")).clicked();
            if escape {
                self.renaming_graph = None;
            } else if done || enter || field.lost_focus() {
                let name = self
                    .renaming_graph
                    .take()
                    .map(|(n, _)| n)
                    .unwrap_or_default();
                if Some(&name) != shown.as_ref() {
                    let edit = GraphEdit::Rename(name.trim().to_string());
                    let label = edit.describe();
                    if let Err(why) = self.run(document, vec![edit], &label, None, false) {
                        *note = Some(why.reason);
                    }
                }
            }
        } else if let Some(name) = &shown {
            let mut picked = None;
            crate::dialog::drop_down(ui, tr(GRAPH_LIST_LABEL), name, "", list_width, |ui| {
                for (id, name) in &graphs {
                    if crate::dialog::drop_down_entry(ui, Some(*id) == self.graph, name, "")
                        .clicked()
                    {
                        picked = Some(*id);
                        ui.close();
                    }
                }
            })
            .on_hover_text(tr(
                "The material graph shown: every graph in the project is listed",
            ));
            if let Some(id) = picked {
                self.show_graph(Some(id));
            }
            if narrow {
                let more = crate::focus::menu_button(ui, "···", |ui| {
                    ui.set_min_width(crate::dialog::MENU_WIDTH);
                    rename = rename_button(ui);
                    delete = delete_button(ui);
                    if rename || delete {
                        ui.close();
                    }
                });
                more.response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr(GRAPH_MORE_LABEL))
                });
                more.response.on_hover_text(tr(GRAPH_MORE_LABEL));
            } else {
                rename = rename_button(ui);
            }
            if rename {
                self.renaming_graph = Some((name.clone(), true));
            }
        }
        if ui
            .button(tr(super::NEW_GRAPH_LABEL))
            .on_hover_text(tr("Start another material graph in this project"))
            .clicked()
        {
            self.new_graph(document, note);
        }
        if ui
            .button(tr(super::starters::STARTERS_LABEL))
            .on_hover_text(tr(
                "Open a copy of a ready-made graph (bricks, stone, wood…) with notes \
                 explaining each step",
            ))
            .clicked()
        {
            self.starters_open = !self.starters_open;
        }
        if ui
            .button(tr(super::library::LIBRARY_LABEL))
            .on_hover_text(tr(
                "Every graph and own box: this project's, your library's and the starters, \
                 with pictures, tags and search; share them as packs",
            ))
            .clicked()
        {
            self.browser.open = !self.browser.open;
        }
        if let (Some(id), Some(name)) = (self.graph, &shown)
            && (delete || (!narrow && delete_button(ui)))
        {
            match document.execute(Command::SetGraph { id, graph: None }) {
                Ok(()) => {
                    *note = Some(crate::trf!(
                        "Deleted the graph {}. Undo brings it back.",
                        name
                    ));
                    self.show_graph(None);
                }
                Err(why) => *note = Some(why.to_string()),
            }
        }
    }

    /// Said on the canvas's top right while its pictures are made. (On the
    /// bar it lay over the search field and the dice in a narrow window.)
    pub(super) fn working_note(&self, painter: &egui::Painter, rect: egui::Rect) {
        if self.graph.is_some() && self.pictures.waiting() {
            painter.text(
                rect.right_top() + egui::vec2(-10.0, 8.0),
                egui::Align2::RIGHT_TOP,
                tr("Working out the pictures…"),
                egui::FontId::proportional(12.0),
                theme::TEXT_WEAK,
            );
        }
    }
}

/// Rename, on the bar or in its ··· list. Whether it was clicked.
fn rename_button(ui: &mut Ui) -> bool {
    ui.button(tr(RENAME_LABEL))
        .on_hover_text(tr("Give the graph another name"))
        .clicked()
}

/// Delete graph, on the bar or in its ··· list. Whether it was clicked.
fn delete_button(ui: &mut Ui) -> bool {
    ui.button(tr(DELETE_LABEL))
        .on_hover_text(tr(
            "Take the graph out of the project (undo brings it back)",
        ))
        .clicked()
}

impl MaterialEditor {
    /// Inside your own box: Back out, and the way down from the graph,
    /// each step a button back to it.
    fn way_back(&mut self, ui: &mut Ui, document: &Document) {
        if ui
            .button(format!("‹ {}", tr(super::own_boxes::BACK_OUT)))
            .on_hover_text(tr("Back to the graph outside (Tab)"))
            .clicked()
        {
            self.leave_inside(1);
            return;
        }
        let store = document.scene().graphs();
        let top = match self.inside.first().and_then(|i| i.through) {
            Some(_) => self
                .graph
                .and_then(|id| store.get(id))
                .map(|g| g.name().to_string()),
            None => Some(tr("Shelf").to_string()),
        };
        let depth = self.inside.len();
        let mut back = None;
        if let Some(top) = top
            && ui.link(top).clicked()
        {
            back = Some(depth);
        }
        for (i, inside) in self.inside.iter().enumerate() {
            ui.label(RichText::new("›").color(theme::TEXT_WEAK));
            let name = store
                .own(&inside.own)
                .map_or_else(String::new, |o| o.name.clone());
            if i + 1 == depth {
                ui.label(RichText::new(name).color(theme::TEXT_STRONG));
            } else if ui.link(name).clicked() {
                back = Some(depth - i - 1);
            }
        }
        ui.label(
            RichText::new(tr(
                "Inside your own box: changes here change every box of it.",
            ))
            .color(theme::TEXT_WEAK)
            .small(),
        );
        if let Some(levels) = back {
            self.leave_inside(levels);
        }
    }
}
