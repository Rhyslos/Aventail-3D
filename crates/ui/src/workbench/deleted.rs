//! "Bring it back" ([decision 0365](../../../../docs/decisions/0365-dangers-first.md)):
//! what is kept in the app rather than in a project (a brush of your own,
//! a recipe for Auto-unwrap, a picture or alpha of your own, a graph or box
//! in your library) isn't in the
//! undo history, so Ctrl + Z can't take its deletion back. The last one
//! deleted is held here, and the status bar has a button that puts it back
//! where it was, until another is deleted or it is back.
//!
//! What can be deleted this way later belongs here too: one kind in
//! [`TakenOut`], and [`Workbench::bring_back`] says how it goes back.

use super::Workbench;
use crate::text::tr;
use std::sync::Arc;

/// Something deleted, with where it was in its list.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TakenOut {
    /// A brush of your own.
    Brush(usize, crate::brush_bar::BrushPreset),
    /// A recipe for Auto-unwrap kept in the app.
    Recipe(usize, super::recipes::AppRecipe),
    /// A picture or alpha of your own, and whether Sculpt had it chosen.
    Alpha(usize, Arc<sculpt::Alpha>, bool),
    /// A graph or box of your library (decision 0368).
    Library(usize, crate::material::library::Kept),
}

impl TakenOut {
    fn name(&self) -> &str {
        match self {
            Self::Brush(_, brush) => &brush.name,
            Self::Recipe(_, recipe) => &recipe.name,
            Self::Alpha(_, alpha, _) => alpha.name(),
            Self::Library(_, kept) => kept.name(),
        }
    }

    /// The words on the button.
    pub(super) fn button(&self) -> String {
        crate::trf!("Bring back {}", self.name())
    }
}

impl Workbench {
    /// `what` was just deleted: the status bar offers it back.
    pub(super) fn deleted_for_now(&mut self, what: TakenOut) {
        self.last_deleted = Some(what);
    }

    /// Puts the last thing deleted back where it was.
    pub(super) fn bring_back(&mut self) {
        let Some(what) = self.last_deleted.take() else {
            return;
        };
        let name = what.name().to_string();
        let done = match what.clone() {
            TakenOut::Brush(at, brush) => {
                let room = self.saved_brushes.len() < crate::brush_bar::MAX_SAVED;
                if room {
                    let at = at.min(self.saved_brushes.len());
                    self.saved_brushes.insert(at, brush);
                }
                room.then_some(()).ok_or_else(|| {
                    tr("there is no room for more brushes. Delete another first").to_string()
                })
            }
            TakenOut::Recipe(at, recipe) => self.put_recipe_back(at, recipe),
            TakenOut::Alpha(at, alpha, chosen) => self.put_alpha_back(at, &alpha, chosen),
            TakenOut::Library(at, kept) => self.material.put_back(at, kept),
        };
        self.note = Some(match done {
            Ok(()) => crate::trf!("{} is back.", name),
            Err(why) => {
                // Still there to try again.
                self.last_deleted = Some(what);
                crate::trf!("Couldn't bring {} back: {}.", name, why)
            }
        });
    }
}

#[cfg(test)]
#[path = "deleted_tests.rs"]
mod tests;
