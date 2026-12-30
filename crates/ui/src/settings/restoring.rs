//! Restore standard ([decision 0362](../../../../docs/decisions/0362-settings-faults-first.md)):
//! every setting in the window put back as the app comes, after a
//! question, and brought back again with Undo while the window is open.
//!
//! What the settings are is in [`super::pages`]: one that is described
//! there is restored, so none can be forgotten.

use crate::dialog;
use crate::text::tr;
use crate::theme;
use config::Settings;
use egui::{RichText, Ui};

/// The button's name.
pub(crate) const RESTORE: &str = crate::text!("Restore standard");
/// The button that does it, once asked.
pub(crate) const RESTORE_ALL: &str = crate::text!("Restore all");
/// The way back afterwards.
pub(crate) const UNDO_RESTORE: &str = crate::text!("Undo restore");

/// Where restoring is: in the window's footer, on the left.
#[derive(Debug, Clone, Default)]
pub(crate) enum Restoring {
    /// The button waits.
    #[default]
    No,
    /// The question is asked.
    Asking,
    /// Done: what the settings were, to bring back.
    Done(Settings),
}

/// What was clicked, for the workbench to do.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// Nothing.
    Nothing,
    /// Every setting in the window back to standard.
    Restore,
    /// Every setting in the window as it was in these.
    BringBack(Settings),
}

impl Restoring {
    /// Draws the button, the question or the way back, and returns what is
    /// asked.
    pub(crate) fn show(&mut self, ui: &mut Ui) -> Asked {
        let said = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).color(theme::TEXT_WEAK));
        };
        match self {
            Self::No => {
                if dialog::plain_button(ui, tr(RESTORE))
                    .on_hover_text(tr(
                        "Put every setting in this window back as it was when the app was new. It \
                         asks first. The panel layout, the project's own units and your Custom \
                         look's colours are kept.",
                    ))
                    .clicked()
                {
                    *self = Self::Asking;
                }
            }
            Self::Asking => {
                said(ui, tr("Put every setting back?"));
                let sure = dialog::plain_button(ui, tr(RESTORE_ALL)).on_hover_text(tr(
                    "On every page of this window. Undo restore brings them back while the window \
                     is open.",
                ));
                if sure.clicked() {
                    return Asked::Restore;
                }
                if dialog::plain_button(ui, tr("Cancel")).clicked() {
                    *self = Self::No;
                }
            }
            Self::Done(before) => {
                let back = dialog::plain_button(ui, tr(UNDO_RESTORE)).on_hover_text(tr(
                    "Make every setting what it was before Restore standard, until this window is \
                     closed",
                ));
                if back.clicked() {
                    let before = std::mem::take(before);
                    *self = Self::No;
                    return Asked::BringBack(before);
                }
                said(ui, tr("Every setting is back to standard."));
            }
        }
        Asked::Nothing
    }
}
