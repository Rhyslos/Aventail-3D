//! The UV sets an object's modifiers couldn't carry on, for the Attributes
//! panel to name: nothing a shape had goes without a word.

use super::{Run, last_shape};
use crate::modifier::{ModifierKind, Purpose};
use crate::object::ObjectId;
use crate::tree::Scene;
use mesh::uv_sets::other_names;

impl Scene {
    /// The UV sets each of the object's modifiers left behind, by its
    /// place in the list: those its input had besides the one in use and
    /// its result lacks (Remesh makes every polygon anew), or has nothing
    /// in for what it built (Struts keeping the shape's faces). As kept
    /// from the last time the modifiers were worked out: asked every
    /// frame, this works nothing out.
    pub fn lost_uv_sets(&self, id: ObjectId) -> Vec<(usize, Vec<String>)> {
        let owner = self.modifier_owner(id);
        let mut out: Vec<(usize, Vec<String>)> = Vec::new();
        for purpose in [Purpose::Viewport, Purpose::Export] {
            let Some(run) = self.stacks.get(owner, purpose) else {
                continue;
            };
            for (index, names) in lost(&run) {
                if self.modifiers(id).get(index).is_some_and(|m| m.on)
                    && !out.iter().any(|(i, _)| *i == index)
                {
                    out.push((index, names));
                }
            }
        }
        out.sort_by_key(|(index, _)| *index);
        out
    }
}

/// The UV sets each step of `run` left behind.
fn lost(run: &Run) -> Vec<(usize, Vec<String>)> {
    run.steps
        .iter()
        .enumerate()
        .filter_map(|(at, step)| {
            let result = step.result.as_ref().ok()?;
            let had = other_names(&last_shape(&run.input, &run.steps[..at]));
            let has = match step.kind {
                ModifierKind::Struts(_) => Vec::new(),
                _ => other_names(result),
            };
            let gone: Vec<String> = had.into_iter().filter(|n| !has.contains(n)).collect();
            (!gone.is_empty()).then_some((step.index, gone))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// A cube with a second UV set, "Lightmap", and `kinds` on it.
    fn with(kinds: &[ModifierKind]) -> (Document, ObjectId) {
        let mut doc = Document::new();
        doc.execute(Command::Create(ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let id = doc.selection()[0];
        doc.execute(Command::Record {
            id,
            operation: Operation::UvSet {
                change: mesh::uv_sets::SetChange::Add("Lightmap".to_string()),
            },
        })
        .unwrap();
        for kind in kinds {
            doc.execute(Command::AddModifier {
                ids: vec![id],
                kind: kind.clone(),
            })
            .unwrap();
        }
        doc.scene().shown_shape(id);
        (doc, id)
    }

    fn names(list: &[(usize, Vec<String>)]) -> Vec<(usize, &str)> {
        list.iter().map(|(i, n)| (*i, n[0].as_str())).collect()
    }

    #[test]
    fn a_remesh_and_struts_name_the_sets_they_leave_behind() {
        let remesh = ModifierKind::Remesh(Default::default());
        let struts = ModifierKind::Struts(Default::default());
        let kept = ModifierKind::Struts(StrutsOptions {
            keep_faces: true,
            ..Default::default()
        });
        for kind in [remesh.clone(), struts, kept] {
            let (doc, id) = with(std::slice::from_ref(&kind));
            assert_eq!(
                names(&doc.scene().lost_uv_sets(id)),
                [(0, "Lightmap")],
                "{kind:?}"
            );
        }
        // Only the one that lost it says so.
        let subdivide = ModifierKind::Subdivide(Default::default());
        let (doc, id) = with(&[subdivide.clone(), remesh.clone(), remesh]);
        assert_eq!(names(&doc.scene().lost_uv_sets(id)), [(1, "Lightmap")]);
        let (doc, id) = with(&[subdivide]);
        assert!(doc.scene().lost_uv_sets(id).is_empty());
    }

    #[test]
    fn one_switched_off_or_removed_says_nothing() {
        let (mut doc, id) = with(&[ModifierKind::Remesh(Default::default())]);
        doc.undo().unwrap();
        assert!(doc.scene().lost_uv_sets(id).is_empty());
        let (doc, _) = with(&[]);
        let other = ObjectId::from_raw(9999);
        assert!(doc.scene().lost_uv_sets(other).is_empty());
    }
}
