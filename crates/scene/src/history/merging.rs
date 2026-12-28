//! Folding a later change of the same thing into an earlier one, so a
//! long drag stays one small step: only where it started and where it
//! ended.
//!
//! Every edit says what it changes from and to, so two edits of one thing
//! are one edit from the first's start to the second's end, as long as
//! nothing between them needed the thing as it was in between: the whole
//! object put in or taken out, or for a recorded edit, a change to the
//! list it sits in. Those between only ever change other things, so the
//! step undoes and redoes to exactly the same scene.

use crate::memory;
use crate::object::ObjectId;
use crate::stack::EditId;
use crate::tree::Edit;
use std::collections::HashMap;
use std::mem::Discriminant;

/// What an edit changes, for as long as a later change of the same can be
/// folded into it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Thing {
    /// One of an object's own settings (which one: the kind of edit), and
    /// how many times the object was put in or taken out before it.
    Setting(Discriminant<Edit>, ObjectId, usize),
    /// One of the project's settings.
    Project(Discriminant<Edit>),
    TextureSet(String),
    Graph(matgraph::GraphId),
    OwnBox(String),
    /// A recorded edit by its place (layer and index) in an object's
    /// list, and how many times that list was changed before it.
    Recorded(ObjectId, usize, usize, usize),
}

/// Where in a step each thing was last changed, kept while changes are
/// folded into the step.
#[derive(Debug, Clone, Default)]
pub(super) struct Things {
    last: HashMap<Thing, usize>,
    /// How many times each object was put in or taken out.
    objects: HashMap<ObjectId, usize>,
    /// How many times each object's list of recorded edits was changed
    /// (other than one put in the place of its earlier self).
    lists: HashMap<ObjectId, usize>,
}

/// The place and id of the edit put in or taken out, if `edit` does that.
fn recorded(edit: &Edit) -> Option<(ObjectId, usize, usize, EditId)> {
    match edit {
        Edit::InsertEntry {
            id,
            layer,
            index,
            entry,
        }
        | Edit::RemoveEntry {
            id,
            layer,
            index,
            entry,
        } => Some((*id, *layer, *index, entry.id)),
        _ => None,
    }
}

/// Whether `a` then `b` put a recorded edit in the place of its earlier
/// self (a setting of it changed).
fn is_swap(a: &Edit, b: Option<&Edit>) -> bool {
    matches!(
        (a, b),
        (Edit::RemoveEntry { .. }, Some(Edit::InsertEntry { .. }))
    ) && b.is_some_and(|b| recorded(a) == recorded(b))
}

impl Things {
    /// Those of a step that already has `edits`.
    pub(super) fn of(edits: &[Edit]) -> Self {
        let mut things = Self::default();
        let mut swapped = false;
        for (at, edit) in edits.iter().enumerate() {
            swapped = things.note(edit, at, swapped, edits.get(at + 1));
        }
        things
    }

    /// Takes in `edit`, at place `at` of the step. `swapped`: it puts a
    /// recorded edit back that the one before took out; whether the `next`
    /// does so is returned.
    fn note(&mut self, edit: &Edit, at: usize, swapped: bool, next: Option<&Edit>) -> bool {
        let swaps = is_swap(edit, next);
        match edit {
            Edit::Insert { id, .. } | Edit::Remove { id, .. } => {
                *self.objects.entry(*id).or_default() += 1;
                *self.lists.entry(*id).or_default() += 1;
            }
            Edit::InsertLayer { id, .. } | Edit::RemoveLayer { id, .. } => {
                *self.lists.entry(*id).or_default() += 1;
            }
            Edit::InsertEntry { id, .. } | Edit::RemoveEntry { id, .. } => {
                if !swaps && !swapped {
                    *self.lists.entry(*id).or_default() += 1;
                }
                if matches!(edit, Edit::InsertEntry { .. })
                    && let Some(thing) = self.recorded(edit)
                {
                    self.last.insert(thing, at);
                }
            }
            _ => {
                if let Some(thing) = self.thing(edit) {
                    self.last.insert(thing, at);
                }
            }
        }
        swaps
    }

    /// The recorded edit `edit` puts in or takes out, as it is known now.
    fn recorded(&self, edit: &Edit) -> Option<Thing> {
        let (id, layer, index, _) = recorded(edit)?;
        let list = self.lists.get(&id).copied().unwrap_or(0);
        Some(Thing::Recorded(id, layer, index, list))
    }

    /// What `edit` changes, for the edits that change from one value to
    /// another.
    fn thing(&self, edit: &Edit) -> Option<Thing> {
        let kind = std::mem::discriminant(edit);
        let setting = |id: &ObjectId| {
            let times = self.objects.get(id).copied().unwrap_or(0);
            Some(Thing::Setting(kind, *id, times))
        };
        match edit {
            Edit::Rename { id, .. }
            | Edit::SetVisible { id, .. }
            | Edit::SetTransform { id, .. }
            | Edit::SetOffset { id, .. }
            | Edit::SetMirror { id, .. }
            | Edit::SetBooleans { id, .. }
            | Edit::SetModifiers { id, .. }
            | Edit::SetHardness { id, .. }
            | Edit::SetCollision { id, .. }
            | Edit::SetCollisionParts { id, .. }
            | Edit::SetOutline { id, .. }
            | Edit::SetLods { id, .. }
            | Edit::SetMaterials { id, .. }
            | Edit::SetKind { id, .. } => setting(id),
            Edit::SetUnits { .. }
            | Edit::SetKitGrid { .. }
            | Edit::SetExportTarget { .. }
            | Edit::SetTexture { .. }
            | Edit::SetMending { .. }
            | Edit::SetTrim { .. }
            | Edit::SetPalettes { .. }
            | Edit::SetReference { .. }
            | Edit::SetRecipes { .. }
            | Edit::SetScripts { .. }
            | Edit::SetVersions { .. } => Some(Thing::Project(kind)),
            Edit::SetTextureSet { material, .. } => Some(Thing::TextureSet(material.clone())),
            Edit::SetGraph { id, .. } => Some(Thing::Graph(*id)),
            Edit::SetOwnBox { id, .. } => Some(Thing::OwnBox(id.clone())),
            Edit::Insert { .. }
            | Edit::Remove { .. }
            | Edit::Relocate { .. }
            | Edit::InsertLayer { .. }
            | Edit::RemoveLayer { .. }
            | Edit::InsertEntry { .. }
            | Edit::RemoveEntry { .. } => None,
        }
    }

    /// Adds `new` (edits made after `edits`) to the step: each folded into
    /// the last change of the same thing where it can be, else at the end.
    /// `sizes` has each edit's size; only those that change are measured.
    pub(super) fn merge(
        &mut self,
        edits: &mut Vec<Edit>,
        sizes: &mut Vec<usize>,
        new: impl IntoIterator<Item = Edit>,
    ) {
        let mut new = new.into_iter().peekable();
        let mut swapped = false;
        while let Some(edit) = new.next() {
            if is_swap(&edit, new.peek()) {
                let earlier = self.recorded(&edit).and_then(|t| self.last.get(&t));
                if let Some(at) = earlier.copied()
                    && takes_out_what_was_put_in(&edits[at], &edit)
                    && let Some(put_in) = new.next()
                {
                    edits[at] = put_in;
                    sizes[at] = memory::edit(&edits[at]);
                    continue;
                }
            } else if !swapped
                && let Some(at) = self.thing(&edit).and_then(|t| self.last.get(&t)).copied()
                && ends_as(&mut edits[at], &edit)
            {
                sizes[at] = memory::edit(&edits[at]);
                continue;
            }
            swapped = self.note(&edit, edits.len(), swapped, new.peek());
            sizes.push(memory::edit(&edit));
            edits.push(edit);
        }
    }
}

/// Whether `later` takes out exactly the recorded edit `earlier` put in.
fn takes_out_what_was_put_in(earlier: &Edit, later: &Edit) -> bool {
    matches!(
        (earlier, later),
        (Edit::InsertEntry { entry: a, .. }, Edit::RemoveEntry { entry: b, .. }) if a == b
    )
}

/// Makes `earlier` end where `later`, a change of the same thing, does.
/// Whether it could.
fn ends_as(earlier: &mut Edit, later: &Edit) -> bool {
    /// One arm for each kind of edit that has where it started and ended.
    macro_rules! ends {
        ($($kind:ident),+ $(,)?) => {
            match (earlier, later) {
                // Recorded edits need a shape: a change between a kind with
                // one and a kind without isn't moved past them.
                (Edit::SetKind { after: a, .. }, Edit::SetKind { after: b, .. }) => {
                    let same = a.has_shape() == b.has_shape();
                    if same {
                        a.clone_from(b);
                    }
                    same
                }
                $((Edit::$kind { after: a, .. }, Edit::$kind { after: b, .. }) => {
                    a.clone_from(b);
                    true
                })+
                _ => false,
            }
        };
    }
    ends!(
        Rename,
        SetVisible,
        SetTransform,
        SetOffset,
        SetMirror,
        SetBooleans,
        SetModifiers,
        SetHardness,
        SetCollision,
        SetCollisionParts,
        SetOutline,
        SetLods,
        SetMaterials,
        SetUnits,
        SetKitGrid,
        SetExportTarget,
        SetTexture,
        SetMending,
        SetTrim,
        SetPalettes,
        SetReference,
        SetRecipes,
        SetScripts,
        SetVersions,
        SetTextureSet,
        SetGraph,
        SetOwnBox,
    )
}
