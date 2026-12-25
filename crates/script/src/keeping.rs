//! How much of the app's memory a run takes outside the script itself:
//! what it changes, kept until the run ends to land on the project, and
//! the shapes it makes grow in its copy of the scene. The script's own
//! memory is limited by the sandbox ([`crate::sandbox`]), which can't see
//! any of this, so it is counted here against the same limit (the review
//! of December 2026: a name of a megabyte, set five thousand times, ran
//! the computer out of memory and ended the app).
//!
//! What was in the project before the run costs nothing, however big, and
//! may be deleted or made editable freely: only what the run adds counts.

use mesh::Mesh;
use scene::{Change, Command, Document, ObjectId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// What one run keeps, against the most it may.
#[derive(Debug)]
pub(crate) struct Keeping {
    most: usize,
    /// What its changes hold, in bytes.
    changes: Cell<usize>,
    /// How many undo steps the changes counted so far made.
    steps: Cell<usize>,
    /// Each shape's size when last looked at, and what of it was there
    /// before the run.
    shapes: RefCell<HashMap<ObjectId, Size>>,
    /// The objects there before the run.
    old: std::collections::HashSet<ObjectId>,
}

/// A shape's size, in bytes.
#[derive(Debug, Clone, Copy, Default)]
struct Size {
    now: usize,
    before: usize,
}

impl Size {
    fn added(self) -> usize {
        self.now.saturating_sub(self.before)
    }
}

impl Keeping {
    /// Nothing kept yet, for a run on `document` that may use `most`
    /// bytes.
    pub(crate) fn new(document: &Document, most: usize) -> Self {
        Self {
            most,
            changes: Cell::new(0),
            steps: Cell::new(document.forgotten_steps() + document.undo_steps()),
            shapes: RefCell::default(),
            old: document.scene().walk().iter().map(|(id, _)| *id).collect(),
        }
    }

    /// How many bytes the run keeps now.
    pub(crate) fn used(&self) -> usize {
        let shapes = self.shapes.borrow();
        let grown: usize = shapes.values().map(|size| size.added()).sum();
        self.changes.get().saturating_add(grown)
    }

    /// Counts `change`, just carried out on `document`, by the undo step
    /// it made, which is about as big. Stops the script when that is more
    /// than it may use.
    pub(crate) fn count(&self, change: &Change, document: &Document) -> mlua::Result<()> {
        // These only let go of shapes, or keep one that was there.
        let free = matches!(
            change,
            Change::Command(Command::Delete(_) | Command::MakeEditable(_))
        );
        // The document keeps only its newest step, so another has been
        // forgotten for every one made since the first.
        let made = document.forgotten_steps() + document.undo_steps();
        let none_made = self.steps.replace(made) == made;
        let step = if free || none_made {
            0
        } else {
            document.history_memory()
        };
        let size = step.saturating_add(std::mem::size_of::<Change>());
        self.changes.set(self.changes.get().saturating_add(size));
        self.check()
    }

    /// The final shape of `id`, counting how much bigger it has grown.
    pub(crate) fn shape(
        &self,
        document: &Document,
        id: ObjectId,
    ) -> mlua::Result<Option<Arc<Mesh>>> {
        let Some(shape) = document.scene().evaluated(id).map(|e| e.mesh) else {
            return Ok(None);
        };
        let now = shape.memory_size();
        let before = if self.old.contains(&id) { now } else { 0 };
        self.shapes
            .borrow_mut()
            .entry(id)
            .or_insert(Size { now, before })
            .now = now;
        self.check()?;
        Ok(Some(shape))
    }

    /// Stops the script when it keeps more than it may, as the sandbox
    /// does when the script itself uses more.
    fn check(&self) -> mlua::Result<()> {
        if self.used() > self.most {
            return Err(mlua::Error::MemoryError(r"not enough memory".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene::{HistoryLimit, ObjectKind};

    /// A cube there before the run, and the document it is in, keeping
    /// only its newest step, as a run's copy does.
    fn with_a_cube() -> (Document, ObjectId) {
        let mut document = Document::new();
        document.set_history_limit(HistoryLimit::Bytes(0));
        let cube = ObjectKind::Primitive(mesh::PrimitiveKind::Cube.standard());
        document.execute(Command::Create(cube)).unwrap();
        let id = document.selection()[0];
        (document, id)
    }

    fn rename(id: ObjectId, name: &str) -> Change {
        Change::Command(Command::Rename {
            id,
            name: name.into(),
        })
    }

    /// Carries out and counts `change`.
    fn make(document: &mut Document, keeping: &Keeping, change: Change) -> usize {
        let before = keeping.used();
        document.execute_batch([change.clone()], "").unwrap();
        keeping.count(&change, document).unwrap();
        keeping.used() - before
    }

    #[test]
    fn each_change_counts_as_much_as_it_keeps() {
        let (mut document, id) = with_a_cube();
        let keeping = Keeping::new(&document, usize::MAX);
        assert_eq!(keeping.used(), 0);
        let short = make(&mut document, &keeping, rename(id, "Box"));
        let long = make(&mut document, &keeping, rename(id, &"n".repeat(200)));
        assert!(long >= short + 190, "{short}, {long}");
        // One that changes nothing isn't charged the last one's size.
        let same = make(&mut document, &keeping, rename(id, &"n".repeat(200)));
        assert!(same < short, "{same}, {short}");
    }

    #[test]
    fn a_shape_there_before_counts_only_what_it_grows_by() {
        let (mut document, id) = with_a_cube();
        let keeping = Keeping::new(&document, usize::MAX);
        keeping.shape(&document, id).unwrap();
        assert_eq!(keeping.used(), 0);
        let mesh = document.scene().evaluated(id).unwrap().mesh;
        let edges: Vec<mesh::EdgeKey> = mesh.edges().to_vec();
        let bevel = Change::Command(Command::Record {
            id,
            operation: scene::Operation::BevelEdges {
                edges,
                shape: scene::BevelShape {
                    width: 5.0,
                    segments: 8,
                    ..scene::BevelShape::default()
                },
                stretch: glam::Vec3::ONE,
                anchors: None,
            },
        });
        make(&mut document, &keeping, bevel);
        let changes = keeping.used();
        keeping.shape(&document, id).unwrap();
        let grown = keeping.used() - changes;
        assert!(grown > 20_000, "{grown}");
        // Looking again counts nothing twice.
        keeping.shape(&document, id).unwrap();
        assert_eq!(keeping.used(), changes + grown);
        // Over the most it may use, the next look stops the script.
        let tight = Keeping::new(&Document::new(), grown / 2);
        assert!(tight.shape(&document, id).is_err());
    }
}
