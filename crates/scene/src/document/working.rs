//! Long work on the document, done away from it
//! ([decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)):
//! a copy for it to work on, what it relies on kept from changing
//! meanwhile, and its result landing as one undo step, or in the step
//! that brought it about.
//!
//! What the work reads and changes is **protected** while it runs: a
//! change to it is turned away with the reason, and everything else can
//! change as always. So a result lands on exactly what it was worked out
//! from.

use super::Document;
use crate::command::{self, Command};
use crate::history::{History, HistoryLimit, Step};
use crate::object::ObjectId;
use crate::tree::{Edit, SceneError};
use std::collections::BTreeSet;
use std::sync::Arc;

/// One of the document's undo steps, known again after others were made,
/// undone and redone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StepId(u64);

/// An edit recorded on an object by one of the document's steps.
#[derive(Debug, Clone)]
pub struct Recorded<'a> {
    /// The object.
    pub id: ObjectId,
    /// Which of its edits.
    pub edit: crate::EditId,
    /// What was recorded.
    pub operation: Arc<crate::Operation>,
    /// Whether it was there before, and a setting of it was changed.
    pub again: bool,
    /// What the step is called.
    pub step: &'a str,
    /// The key the step was made with, for steps that go on
    /// ([`Document::execute_merging`]).
    pub key: Option<u64>,
}

/// What must stay as it is while something is worked out from it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Protected {
    /// Objects whose shape, settings and materials must stay (moving,
    /// renaming and hiding them is fine).
    pub shapes: BTreeSet<ObjectId>,
    /// Objects that mustn't move either: a shape is cut by another where
    /// the two stand.
    pub places: BTreeSet<ObjectId>,
    /// Materials whose paint must stay.
    pub paint: BTreeSet<String>,
    /// Why, for the person whose change is turned away: a sentence's
    /// second half, starting with a small letter ("its paint is still…").
    pub why: String,
}

impl Protected {
    /// Whether `edit` changes something protected.
    fn covers(&self, edit: &Edit) -> bool {
        match edit {
            // Seen or named differently, the shape is the same; a new
            // object is nobody's yet.
            Edit::Rename { .. }
            | Edit::SetVisible { .. }
            | Edit::Insert { .. }
            | Edit::SetUnits { .. }
            | Edit::SetKitGrid { .. }
            | Edit::SetExportTarget { .. }
            | Edit::SetTexture { .. }
            | Edit::SetMending { .. }
            | Edit::SetTrim { .. }
            | Edit::SetPalettes { .. }
            | Edit::SetReference { .. }
            | Edit::SetGraph { .. }
            | Edit::SetOwnBox { .. }
            | Edit::SetRecipes { .. }
            | Edit::SetScripts { .. }
            | Edit::SetVersions { .. } => false,
            Edit::SetTextureSet { material, .. } => self.paint.contains(material),
            Edit::SetTransform { id, .. }
            | Edit::SetOffset { id, .. }
            | Edit::Relocate { id, .. } => self.places.contains(id),
            Edit::Remove { id, .. }
            | Edit::SetMirror { id, .. }
            | Edit::SetBooleans { id, .. }
            | Edit::SetModifiers { id, .. }
            | Edit::SetHardness { id, .. }
            | Edit::SetCollision { id, .. }
            | Edit::SetCollisionParts { id, .. }
            | Edit::SetOutline { id, .. }
            | Edit::SetLods { id, .. }
            | Edit::SetMaterials { id, .. }
            | Edit::SetKind { id, .. }
            | Edit::InsertLayer { id, .. }
            | Edit::RemoveLayer { id, .. }
            | Edit::InsertEntry { id, .. }
            | Edit::RemoveEntry { id, .. } => self.shapes.contains(id),
        }
    }
}

/// The object whose edits or kind `edit` changes, if it does that.
fn shape_changed(edit: &Edit) -> Option<ObjectId> {
    match edit {
        Edit::InsertLayer { id, .. }
        | Edit::RemoveLayer { id, .. }
        | Edit::InsertEntry { id, .. }
        | Edit::RemoveEntry { id, .. }
        | Edit::SetKind { id, .. } => Some(*id),
        _ => None,
    }
}

/// What is protected now, each by the number it was given. Not part of
/// what the document is: a copy starts with nothing protected.
#[derive(Debug, Default)]
pub(super) struct Protections {
    list: Vec<(u64, Protected)>,
    given: u64,
}

impl Clone for Protections {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Protections {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Protections {
    /// Why `edits` must wait, if they must.
    fn refusal(&self, edits: &[Edit]) -> Option<SceneError> {
        self.list
            .iter()
            .find(|(_, p)| edits.iter().any(|e| p.covers(e)))
            .map(|(_, p)| SceneError::Busy(p.why.clone()))
    }
}

impl Document {
    /// Keeps `what` from changing until [`Self::unprotect`] is given the
    /// number this returns.
    pub fn protect(&mut self, what: Protected) -> u64 {
        self.protections.given += 1;
        self.protections.list.push((self.protections.given, what));
        self.protections.given
    }

    /// Lets what [`Self::protect`] gave `number` for change again.
    pub fn unprotect(&mut self, number: u64) {
        self.protections.list.retain(|(n, _)| *n != number);
    }

    /// Whether anything is protected.
    pub fn is_protected(&self) -> bool {
        !self.protections.list.is_empty()
    }

    /// Turns `commands` away if one of them changes something protected.
    /// Found out on a copy, since what a command changes is known once it
    /// is done, and undoing it would lose what is worked out for the
    /// objects it touches. (The copy is quick, and only made while
    /// something is protected.)
    pub(super) fn check_not_protected<'a>(
        &self,
        commands: impl IntoIterator<Item = &'a Command>,
    ) -> Result<(), SceneError> {
        if !self.is_protected() {
            return Ok(());
        }
        let mut trial = self.scene.copy_with_results();
        for command in commands {
            // One that fails here fails on the document too, and says why
            // there.
            let Ok(applied) = command::apply(&mut trial, command) else {
                return Ok(());
            };
            if let Some(why) = self.protections.refusal(&applied.edits) {
                return Err(why);
            }
        }
        Ok(())
    }

    /// Whether `commands` could be carried out as far as what is protected
    /// goes; why not, if not.
    pub fn may_change(&self, commands: &[Command]) -> Result<(), SceneError> {
        self.check_not_held()?;
        self.check_not_protected(commands)
    }

    /// The last step that can be undone.
    pub fn last_step(&self) -> Option<StepId> {
        self.history.last_number().map(StepId)
    }

    /// The last step that can be undone that changed the scene, not only
    /// what is selected: the one that what a change brings with it belongs
    /// to.
    pub fn last_change(&self) -> Option<StepId> {
        self.history.last_change().map(StepId)
    }

    /// The edits recorded on objects by the steps made after `step` (the
    /// last step alone when that one is gone), oldest first.
    pub fn recorded_after(&self, step: Option<StepId>) -> impl Iterator<Item = Recorded<'_>> {
        self.history.after(step.map(|s| s.0)).flat_map(|step| {
            step.edits.iter().enumerate().flat_map(move |(at, edit)| {
                let (id, entries) = match edit {
                    Edit::InsertLayer { id, layer, .. } => (*id, layer.entries.as_slice()),
                    Edit::InsertEntry { id, entry, .. } => (*id, std::slice::from_ref(entry)),
                    _ => return Vec::new(),
                };
                // Taken out just before: a setting of it changed.
                let was = at.checked_sub(1).and_then(|before| step.edits.get(before));
                let made = |entry: &crate::stack::Entry| Recorded {
                    id,
                    edit: entry.id,
                    operation: Arc::clone(&entry.operation),
                    again: matches!(was, Some(Edit::RemoveEntry { id: other, entry: old, .. })
                        if *other == id && old.id == entry.id),
                    step: &step.label,
                    key: step.merge_key,
                };
                entries.iter().map(made).collect::<Vec<_>>()
            })
        })
    }

    /// Whether `step` is among those that can be undone.
    pub fn has_step(&self, step: StepId) -> bool {
        self.history.has(step.0)
    }

    /// Why the last step can't be undone now, if something is worked out
    /// from what it changed.
    pub fn undo_must_wait(&self) -> Option<SceneError> {
        self.protections.refusal(self.history.last_edits_made())
    }

    /// Why the last undone step can't be redone now, if something is
    /// worked out from what it changes.
    pub fn redo_must_wait(&self) -> Option<SceneError> {
        self.protections.refusal(self.history.next_redo_edits())
    }

    /// Carries out `command` as part of step `step`, made earlier, as
    /// [`Self::execute_with_last`] does with the last: for what a change
    /// brings with it that took long to work out, so other steps may have
    /// been made since. What it changes must be as that step left it
    /// (protected meanwhile, [`Self::protect`]; take that back first).
    /// `None`, or a step that is gone, records nothing to undo.
    pub fn execute_in_step(
        &mut self,
        step: Option<StepId>,
        command: Command,
    ) -> Result<(), SceneError> {
        self.check_not_held()?;
        self.check_not_protected([&command])?;
        let applied = command::apply(&mut self.scene, &command)?;
        self.drop_missing_from_selection();
        if applied.edits.is_empty() {
            return Ok(());
        }
        self.revision += 1;
        if let Some(step) = step {
            self.history.add_to(step.0, applied.edits);
        }
        Ok(())
    }

    /// A copy of the document to do long work on, away from the interface
    /// thread: the scene with everything worked out so far, and the
    /// selection. What is done to it is its own until [`Self::land`]
    /// brings it here.
    pub fn copy_for_work(&self) -> Document {
        let mut history = History::default();
        history.set_limit(HistoryLimit::Unlimited);
        Document {
            scene: self.scene.copy_with_results(),
            history,
            selection: self.selection.clone(),
            order: self.order.clone(),
            elements: self.elements.clone(),
            revision: self.revision,
            element_revision: self.element_revision,
            changes_made: self.changes_made,
            held: false,
            protections: Protections::default(),
        }
    }

    /// Does what was done to `work`, a copy made with
    /// [`Self::copy_for_work`], here too: every change it made, as one undo
    /// step called as its last one was, and the shapes worked out there
    /// taken over, so nothing is worked out twice. What it changed must be
    /// as it was when the copy was made (protected meanwhile,
    /// [`Self::protect`]; take that back first). On failure nothing
    /// changes. Whether there was anything to do.
    pub fn land(&mut self, work: Document) -> Result<bool, SceneError> {
        self.land_as(work, None)
    }

    /// [`Self::land`], merged into the last step when that was made with
    /// `key` too, as [`Self::execute_merging`] does.
    pub fn land_merging(&mut self, work: Document, key: u64) -> Result<bool, SceneError> {
        self.land_as(work, Some(key))
    }

    /// [`Self::land`] in place of what step `step` did, which other steps
    /// may have been made after: a drag's last result, which came in once
    /// the person had gone on. What the step changed must be as it left it.
    pub fn land_in_place_of(&mut self, work: Document, step: StepId) -> Result<(), SceneError> {
        self.check_not_held()?;
        let Document { scene, history, .. } = work;
        let made = self.history.edits_of(step.0).iter().rev();
        let mut edits: Vec<Edit> = made.map(Edit::inverse).collect();
        edits.extend(history.into_edits().0);
        self.apply_landing(&edits, &scene)?;
        self.revision += 1;
        self.history.add_to(step.0, edits);
        Ok(())
    }

    /// Applies `edits` with the shapes `scene` has worked out for them, or
    /// changes nothing.
    fn apply_landing(&mut self, edits: &[Edit], scene: &crate::Scene) -> Result<(), SceneError> {
        if let Some(why) = self.protections.refusal(edits) {
            return Err(why);
        }
        for (done, edit) in edits.iter().enumerate() {
            if let Err(why) = self.scene.apply(edit) {
                for edit in edits[..done].iter().rev() {
                    // Each was just applied, so its opposite applies.
                    let _ = self.scene.apply(&edit.inverse());
                }
                return Err(why);
            }
        }
        let shaped = edits.iter().filter_map(shape_changed).collect();
        self.scene.take_shapes_from(scene, &shaped);
        self.drop_missing_from_selection();
        Ok(())
    }

    fn land_as(&mut self, work: Document, merge_key: Option<u64>) -> Result<bool, SceneError> {
        self.check_not_held()?;
        let Document { scene, history, .. } = work;
        let (edits, label) = history.into_edits();
        if edits.is_empty() {
            return Ok(false);
        }
        self.apply_landing(&edits, &scene)?;
        self.revision += 1;
        self.changes_made += 1;
        self.history.record(Step {
            label: label.unwrap_or_default(),
            edits,
            selections: Vec::new(),
            objects: None,
            merge_key,
            number: Default::default(),
        });
        Ok(true)
    }
}

#[cfg(test)]
#[path = "working_tests.rs"]
mod tests;
