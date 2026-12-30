//! Saying what the graphics card couldn't show: shapes, outlines and
//! selections bigger than it can hold are drawn simpler or in part (see
//! the `render` crate's `upload`), and the status bar says so once.

use super::Workbench;
use crate::viewport::TooBig;
use scene::ObjectId;

impl Workbench {
    /// Says in the status bar what is newly too big for the graphics card,
    /// as the renderer tells it after a frame.
    pub(super) fn say_what_is_too_big(&mut self, now: TooBig) {
        if now == self.too_big {
            return;
        }
        let fresh = |now: &[ObjectId], before: &[ObjectId]| -> Vec<ObjectId> {
            let new = now.iter().filter(|id| !before.contains(id));
            new.copied().collect()
        };
        let shapes = fresh(&now.shapes, &self.too_big.shapes);
        let outlines = fresh(&now.outlines, &self.too_big.outlines);
        let faulty = fresh(&now.faulty, &self.too_big.faulty);
        let note = if let Some(note) = self.about(&shapes).map(|which| {
            crate::trf!(
                "Too big for the graphics card to draw: {}. Something simpler stands in its \
                 place in the views. The shape itself is whole, and saves and exports as usual.",
                which
            )
        }) {
            Some(note)
        } else if let Some(which) = self.about(&faulty) {
            Some(crate::trf!(
                "Something in the app went wrong making this ready to draw: {}. It is shown as \
                 it was before, or not at all, until it changes. The shape itself is whole. \
                 Please report this.",
                which
            ))
        } else if now.marks && !self.too_big.marks {
            Some(
                crate::text::tr(
                    "There is more selected than the graphics card can show, so part of it isn't \
                     highlighted. All of it is selected.",
                )
                .to_string(),
            )
        } else {
            self.about(&outlines).map(|which| {
                crate::trf!(
                    "The cartoon outline is too big for the graphics card to draw, so it is left \
                     out in the views: {}.",
                    which
                )
            })
        };
        if let Some(note) = note {
            self.set_note(note);
        }
        self.too_big = now;
    }

    /// The names of `ids`, or how many there are when they are many;
    /// `None` for none.
    fn about(&self, ids: &[ObjectId]) -> Option<String> {
        let name = |id: &ObjectId| self.document.scene().object(*id).map(|o| o.name.clone());
        match ids {
            [] => None,
            few if few.len() <= 3 => {
                let names: Vec<String> = few.iter().filter_map(name).collect();
                (!names.is_empty()).then(|| names.join(", "))
            }
            many => Some(crate::trf!("{} {shape|shapes}", many.len())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::tests::empty;

    #[test]
    fn what_the_card_cant_show_is_said_once_and_again_when_it_changes() {
        let mut harness = empty();
        let ids: Vec<ObjectId> = (0..5)
            .map(|_| {
                let document = harness.state_mut().workbench.document_mut();
                let cube = scene::PrimitiveKind::Cube.standard();
                document
                    .execute(scene::Command::Create(scene::ObjectKind::Primitive(cube)))
                    .unwrap();
                document.selection()[0]
            })
            .collect();
        let mut say = |too_big: TooBig| {
            harness.state_mut().workbench.set_note("before".into());
            harness.state_mut().renderer.too_big = too_big;
            harness.run();
            let bench = &harness.state().workbench;
            bench.note().unwrap_or_default().to_string()
        };
        let one = TooBig {
            shapes: vec![ids[0]],
            ..TooBig::default()
        };
        let said = say(one.clone());
        assert!(
            said.starts_with("Too big for the graphics card to draw: Cube."),
            "{said}"
        );
        assert_eq!(say(one.clone()), "before", "said once");
        let many = TooBig {
            shapes: ids.clone(),
            ..TooBig::default()
        };
        let said = say(many);
        assert!(said.contains("4 shapes"), "only the new ones: {said}");
        // Fits again: nothing to say; and later too big again.
        assert_eq!(say(TooBig::default()), "before");
        assert_ne!(say(one), "before");
        let marks = TooBig {
            marks: true,
            ..TooBig::default()
        };
        assert!(say(marks).contains("All of it is selected"));
        let outline = TooBig {
            outlines: vec![ids[1]],
            ..TooBig::default()
        };
        assert!(say(outline).contains("outline is too big"));
        let faulty = TooBig {
            faulty: vec![ids[2]],
            ..TooBig::default()
        };
        assert!(say(faulty).contains("Please report this"));
        // A shape deleted meanwhile has no name to say.
        let gone = TooBig {
            shapes: vec![ObjectId::from_raw(9_999)],
            ..TooBig::default()
        };
        assert_eq!(say(gone), "before");
    }
}
