//! The undo and redo lists, kept within a memory budget rather than a
//! number of steps (DESIGN.md §4.3, decision
//! [0022](../../../docs/decisions/0022-undo-memory-budget.md)): a hundred
//! renames cost next to nothing, while one step holding a large mesh can
//! cost a lot, so counting steps would be either too strict or useless.
//!
//! When the history grows past its budget, the oldest steps are forgotten
//! first. The newest step is always kept, however large, so the last
//! change can always be undone.

use crate::memory;
use crate::object::ObjectId;
use crate::tree::Edit;
use merging::Things;
use mesh::ElementSelection;
use std::collections::VecDeque;

mod merging;

/// How much memory the undo history may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryLimit {
    /// At most this many bytes (roughly; see [`crate::Document::history_memory`]).
    Bytes(usize),
    /// Keep every step, however much memory that takes.
    Unlimited,
}

impl HistoryLimit {
    /// The standard budget: 2 GB, enough for a long session of modelling
    /// on a computer with 8 GB or more.
    pub const STANDARD: Self = Self::Bytes(2 << 30);

    /// Whether `used` bytes are more than this limit allows.
    fn exceeded_by(self, used: usize) -> bool {
        match self {
            Self::Bytes(limit) => used > limit,
            Self::Unlimited => false,
        }
    }
}

impl Default for HistoryLimit {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// A change to one object's selected points, edges and polygons.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SelectionEdit {
    pub(crate) id: ObjectId,
    pub(crate) before: ElementSelection,
    pub(crate) after: ElementSelection,
}

/// A change to which objects are selected.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ObjectsEdit {
    pub(crate) before: Vec<ObjectId>,
    pub(crate) after: Vec<ObjectId>,
}

/// One undoable step: a command's edits, in the order they were applied,
/// or a change to the selection: of elements, or of objects (decision
/// 0029).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Step {
    /// What the step did, for the Edit menu ("Delete 2 objects").
    pub(crate) label: String,
    pub(crate) edits: Vec<Edit>,
    /// Changes to selected elements, applied after `edits`.
    pub(crate) selections: Vec<SelectionEdit>,
    /// A change to which objects are selected.
    pub(crate) objects: Option<ObjectsEdit>,
    /// Steps made one after another with the same key become one step:
    /// a whole drag of a value is one undo, not one per frame.
    pub(crate) merge_key: Option<u64>,
    /// Which step it is, given when it is recorded and kept through undo
    /// and redo.
    pub(crate) number: Number,
}

/// A step's number ([`crate::StepId`]). Not part of what the step is: two
/// histories compare equal whatever their numbers.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Number(pub(crate) u64);

impl PartialEq for Number {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A step with its measured size, so the total can be kept without
/// measuring everything again.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    step: Step,
    /// Each edit's size, so a change folded into one is measured alone.
    edits: Vec<usize>,
    size: usize,
}

impl Kept {
    fn new(step: Step) -> Self {
        let edits: Vec<usize> = step.edits.iter().map(memory::edit).collect();
        let size = memory::step_of(&step, edits.iter().sum());
        Self { step, edits, size }
    }

    /// Adds `edits`, made after the step's, folding each into the step's
    /// last change of the same thing. The size is counted again by
    /// [`Self::count`].
    fn merge(&mut self, edits: Vec<Edit>, things: &mut Merging) {
        things
            .0
            .get_or_insert_with(|| Things::of(&self.step.edits))
            .merge(&mut self.step.edits, &mut self.edits, edits);
    }

    /// Counts the step's size again after a change to it, from the sizes
    /// of its edits.
    fn count(&mut self) {
        self.size = memory::step_of(&self.step, self.edits.iter().sum());
    }

    /// Whether the step moved, set or painted something and ended where it
    /// started: a drag back to its beginning.
    fn ended_where_it_started(&self) -> bool {
        let back = |e: &Edit| {
            matches!(
                e,
                Edit::SetTransform { .. }
                    | Edit::SetOffset { .. }
                    | Edit::SetKind { .. }
                    | Edit::SetTextureSet { .. }
            ) && e.changes_nothing()
        };
        let step = &self.step;
        step.edits.iter().all(back)
            && step.selections.iter().all(|s| s.before == s.after)
            && step.objects.as_ref().is_none_or(|o| o.before == o.after)
    }
}

/// What the last step changed, kept while more is folded into it. Not
/// part of what the history is: a copy starts without, and it never
/// affects equality.
#[derive(Debug, Default)]
struct Merging(Option<Things>);

impl Clone for Merging {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Merging {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Steps that can be undone, and undone steps that can be redone.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct History {
    /// Oldest first.
    undo: VecDeque<Kept>,
    /// The next step to redo last.
    redo: Vec<Kept>,
    /// The size of every kept step, undo and redo.
    used: usize,
    limit: HistoryLimit,
    /// How many steps have been forgotten to stay within the limit.
    forgotten: usize,
    /// What the last undo step changed; empty once another step is last.
    merging: Merging,
    /// The number of the step recorded last.
    numbered: Number,
}

impl History {
    /// Records a newly made step. Anything that could be redone is
    /// forgotten, as in every editor.
    pub(crate) fn record(&mut self, mut step: Step) {
        for gone in self.redo.drain(..) {
            self.used -= gone.size;
        }
        if let (Some(key), Some(last)) = (step.merge_key, self.undo.back_mut())
            && last.step.merge_key == Some(key)
        {
            last.merge(step.edits, &mut self.merging);
            for change in step.selections {
                merge_selection(&mut last.step.selections, change);
            }
            if let Some(change) = step.objects {
                match &mut last.step.objects {
                    Some(earlier) => earlier.after = change.after,
                    None => last.step.objects = Some(change),
                }
            }
            last.step.label = step.label;
            self.used -= last.size;
            if last.ended_where_it_started() {
                // Dragged back to where it started: nothing to undo.
                self.undo.pop_back();
                self.merging = Merging::default();
            } else {
                last.count();
                self.used += last.size;
            }
        } else {
            self.numbered.0 += 1;
            step.number = self.numbered;
            self.push_undo(step);
        }
        self.trim();
    }

    /// The number of the last step that can be undone.
    pub(crate) fn last_number(&self) -> Option<u64> {
        self.undo.back().map(|k| k.step.number.0)
    }

    /// The number of the last step that can be undone that changed the
    /// scene, not only what is selected.
    pub(crate) fn last_change(&self) -> Option<u64> {
        let changed = |k: &&Kept| !k.step.edits.is_empty();
        self.undo
            .iter()
            .rev()
            .find(changed)
            .map(|k| k.step.number.0)
    }

    /// The steps that can be undone made after step `number`, oldest first:
    /// the last alone when that one isn't among them.
    pub(crate) fn after(&self, number: Option<u64>) -> impl Iterator<Item = &Step> {
        let at = number.and_then(|n| self.undo.iter().rposition(|k| k.step.number.0 == n));
        let from = at.map_or(self.undo.len().saturating_sub(1), |at| at + 1);
        self.undo.iter().skip(from).map(|k| &k.step)
    }

    /// Whether step `number` is among those that can be undone.
    pub(crate) fn has(&self, number: u64) -> bool {
        self.undo.iter().rev().any(|k| k.step.number.0 == number)
    }

    /// Adds `edits` to step `number`, wherever it is among those that can
    /// be undone, as [`Self::add_to_last`] does to the last.
    pub(crate) fn add_to(&mut self, number: u64, edits: Vec<Edit>) {
        if self.last_number() == Some(number) {
            return self.add_to_last(edits);
        }
        let Some(kept) = self
            .undo
            .iter_mut()
            .rev()
            .find(|k| k.step.number.0 == number)
        else {
            return;
        };
        kept.merge(edits, &mut Merging::default());
        self.used -= kept.size;
        kept.count();
        self.used += kept.size;
        self.trim();
    }

    /// The edits of step `number`, if it can be undone.
    pub(crate) fn edits_of(&self, number: u64) -> &[Edit] {
        self.undo
            .iter()
            .rev()
            .find(|k| k.step.number.0 == number)
            .map_or(&[], |k| &k.step.edits)
    }

    /// The edits of the last step that can be undone.
    pub(crate) fn last_edits_made(&self) -> &[Edit] {
        self.undo.back().map_or(&[], |k| &k.step.edits)
    }

    /// The edits of the next step that would be redone.
    pub(crate) fn next_redo_edits(&self) -> &[Edit] {
        self.redo.last().map_or(&[], |k| &k.step.edits)
    }

    /// Every edit of every step that can be undone, in the order they were
    /// made, and the last step's label.
    pub(crate) fn into_edits(self) -> (Vec<Edit>, Option<String>) {
        let label = self.undo.back().map(|k| k.step.label.clone());
        let edits = self.undo.into_iter().flat_map(|k| k.step.edits).collect();
        (edits, label)
    }

    /// Takes the last step to undo it. The step before it is closed: a
    /// later change never merges into a step that undo has gone back to.
    pub(crate) fn take_undo(&mut self) -> Option<Step> {
        let kept = self.undo.pop_back()?;
        self.merging = Merging::default();
        self.used -= kept.size;
        if let Some(previous) = self.undo.back_mut() {
            previous.step.merge_key = None;
        }
        let mut step = kept.step;
        step.merge_key = None;
        Some(step)
    }

    pub(crate) fn take_redo(&mut self) -> Option<Step> {
        let kept = self.redo.pop()?;
        self.used -= kept.size;
        Some(kept.step)
    }

    /// Puts an undone step on the redo list.
    pub(crate) fn push_redo(&mut self, step: Step) {
        let kept = Kept::new(step);
        self.used += kept.size;
        self.redo.push(kept);
    }

    /// Adds `edits` to the last step that can be undone, as part of it
    /// (decision 0189), measured again. With none they aren't kept.
    pub(crate) fn add_to_last(&mut self, edits: Vec<Edit>) {
        let Some(last) = self.undo.back_mut() else {
            return;
        };
        last.merge(edits, &mut self.merging);
        self.used -= last.size;
        last.count();
        self.used += last.size;
        self.trim();
    }

    /// Puts a step on the undo list, keeping the redo list: a new one, or
    /// one redone.
    pub(crate) fn push_undo(&mut self, step: Step) {
        let kept = Kept::new(step);
        self.merging = Merging::default();
        self.used += kept.size;
        self.undo.push_back(kept);
    }

    /// The merge key of the last step that can be undone, if it has one.
    pub(crate) fn last_merge_key(&self) -> Option<u64> {
        self.undo.back().and_then(|k| k.step.merge_key)
    }

    pub(crate) fn undo_label(&self) -> Option<&str> {
        self.undo.back().map(|k| k.step.label.as_str())
    }

    pub(crate) fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|k| k.step.label.as_str())
    }

    /// How many steps can be undone.
    pub(crate) fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// How many steps can be redone.
    pub(crate) fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Roughly how many bytes the kept steps take up.
    pub(crate) fn used(&self) -> usize {
        self.used
    }

    pub(crate) fn limit(&self) -> HistoryLimit {
        self.limit
    }

    /// Changes the budget, forgetting old steps at once if they no longer
    /// fit.
    pub(crate) fn set_limit(&mut self, limit: HistoryLimit) {
        self.limit = limit;
        self.trim();
    }

    /// How many steps have been forgotten to stay within the budget.
    pub(crate) fn forgotten(&self) -> usize {
        self.forgotten
    }

    /// How many edits the last step that can be undone holds.
    #[cfg(test)]
    pub(crate) fn last_edits(&self) -> usize {
        self.undo.back().map_or(0, |k| k.step.edits.len())
    }

    /// The size of every kept step, measured again from scratch (to check
    /// the running total).
    #[cfg(test)]
    pub(crate) fn measured(&self) -> usize {
        self.undo
            .iter()
            .chain(&self.redo)
            .map(|k| memory::step(&k.step))
            .sum()
    }

    /// Forgets steps until the history fits its budget: the oldest undo
    /// steps first, then the redo steps furthest away. The newest undo
    /// step is always kept.
    fn trim(&mut self) {
        while self.limit.exceeded_by(self.used) && self.undo.len() > 1 {
            if let Some(gone) = self.undo.pop_front() {
                self.used -= gone.size;
                self.forgotten += 1;
            }
        }
        while self.limit.exceeded_by(self.used) && !self.redo.is_empty() {
            let gone = self.redo.remove(0);
            self.used -= gone.size;
            self.forgotten += 1;
        }
    }
}

/// Adds a selection change to a step's, folding it into an earlier one for
/// the same object (keeping where it started and where it ended), so a
/// whole brush stroke is one small step.
fn merge_selection(changes: &mut Vec<SelectionEdit>, change: SelectionEdit) {
    if let Some(earlier) = changes.iter_mut().find(|c| c.id == change.id) {
        earlier.after = change.after;
    } else {
        changes.push(change);
    }
}
