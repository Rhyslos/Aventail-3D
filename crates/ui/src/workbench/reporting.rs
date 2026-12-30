//! Help → Report a problem… ([decision 0368](../../../../docs/decisions/0368-nothing-lost.md)):
//! eleven of the app's texts say "please report it", and this is where. A
//! window shows what is worth telling (the version, the computer's graphics
//! card, the last messages) in a field one can change, copies it, and opens
//! the page where problems are written down. Nothing is sent by itself.

use super::Workbench;
use crate::text::tr;
use egui::Id;
use std::collections::VecDeque;

/// How many of the status bar's last notes a report lists.
const LAST_NOTES: usize = 12;

/// The entry in the Help menu and the window's name.
pub(crate) const REPORT_ENTRY: &str = crate::text!("Report a problem…");
/// What it does.
pub(crate) const REPORT_HELP: &str = crate::text!(
    "See what is worth telling, copy it, and open the page for it in your web browser. Nothing is sent by itself."
);
/// The window's main button.
pub(crate) const COPY_AND_OPEN: &str = crate::text!("Copy and open the page");
/// The field's name.
pub(crate) const WHAT_IS_TOLD: &str = crate::text!("Your report");

/// The report window, and what it is made from.
#[derive(Debug, Clone, Default)]
pub(super) struct Reporting {
    /// The text in the window, while it is open.
    pub(super) text: Option<String>,
    /// The last notes, the newest last.
    notes: VecDeque<String>,
    /// The graphics card and its driver, as the app found them.
    graphics: String,
}

impl Reporting {
    /// Keeps `note` for a report, if it is another than the last.
    pub(super) fn note(&mut self, note: &str) {
        if self.notes.back().is_some_and(|last| last == note) {
            return;
        }
        self.notes.push_back(note.to_string());
        while self.notes.len() > LAST_NOTES {
            self.notes.pop_front();
        }
    }
}

impl Workbench {
    /// Says which graphics card the app draws with, for reports.
    pub fn set_graphics_card(&mut self, name: String) {
        self.reporting.graphics = name;
    }

    /// Takes over the card's name from another tab.
    pub(super) fn take_graphics_card_from(&mut self, other: &Workbench) {
        self.reporting
            .graphics
            .clone_from(&other.reporting.graphics);
    }

    /// Opens the window with what is known now.
    pub(crate) fn start_report(&mut self) {
        self.reporting.text = Some(self.report_text());
    }

    /// What is worth telling, as it goes into the window.
    fn report_text(&self) -> String {
        let mut lines = vec![
            tr("**What happened**").to_string(),
            String::new(),
            String::new(),
            tr("**What I did before**").to_string(),
            String::new(),
            String::new(),
            tr("**The app**").to_string(),
            crate::trf!("{} {}", self.info.name, self.info.full_version()),
            crate::trf!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        ];
        if !self.reporting.graphics.is_empty() {
            lines.push(crate::trf!("Graphics: {}", self.reporting.graphics));
        }
        let mut said: Vec<String> = self.reporting.notes.iter().cloned().collect();
        said.extend(self.news.all_words());
        if !said.is_empty() {
            lines.push(String::new());
            lines.push(tr("**The last messages**").to_string());
            lines.extend(said.iter().map(|w| format!("- {}", w.replace('\n', " "))));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    /// Draws the window, while open.
    pub(super) fn report_window(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.reporting.text.take() else {
            return;
        };
        let mut answer = None;
        let outcome = crate::dialog::Dialog::new(tr("Report a problem"), 520.0)
            .id("report a problem")
            .show(ctx, |d| {
                d.header(true, |_| {});
                d.body(|ui| {
                    ui.label(tr(
                        "This is what helps to find a fault. Say what happened, and take out what you don't want to tell: the messages can hold names of your files. Everybody can read the page.",
                    ));
                    ui.add_space(6.0);
                    let name = ui.label(tr(WHAT_IS_TOLD));
                    let height = (ui.ctx().content_rect().height() * 0.4).clamp(60.0, 260.0);
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut text)
                                    .id(Id::new("what a report tells"))
                                    .desired_width(f32::INFINITY),
                            )
                            .labelled_by(name.id);
                            crate::focus::show_focused(ui);
                        });
                    crate::dialog::help(
                        ui,
                        tr(
                            "Copy and open the page puts the text on the clipboard and opens the page in your web browser: paste it there with Ctrl + V. You need a GitHub account for it. Nothing is sent before you send it.",
                        ),
                    );
                });
                d.footer(None, |ui| {
                    if crate::dialog::main_button(ui, tr(COPY_AND_OPEN)).clicked() {
                        answer = Some(true);
                    }
                    if crate::dialog::plain_button(ui, tr("Cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        let (enter, escape) = crate::dialog::enter_or_escape(ctx);
        if enter {
            answer = Some(true);
        }
        if escape || outcome.closed {
            answer = Some(false);
        }
        match answer {
            None => self.reporting.text = Some(text),
            Some(false) => {}
            Some(true) => {
                ctx.copy_text(text);
                ctx.open_url(egui::OpenUrl::new_tab(&self.info.report_url));
                self.note = Some(
                    tr("Copied. The page opens in your web browser: paste it there with Ctrl + V.")
                        .to_string(),
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "reporting_tests.rs"]
mod tests;
