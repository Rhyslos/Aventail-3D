//! Work that goes wrong in a way nobody foresaw, kept from being done
//! again and again.
//!
//! Shapes are worked out when they are needed, and heavy ones away from
//! the interface thread. Work that panicked used to be forgotten, so it
//! was started again on the next frame, and the next, each time writing
//! another emergency copy (the review of December 2026). Now a fault is a
//! result like any other: kept with what it was worked out from, shown
//! where a refusal is, and tried again only once that changes.

use words::tr;

/// Does `work`; if it panics, why it has no result, in plain words
/// starting with a small letter. The panic hook has run by then (the
/// emergency copy is written), so nothing is hidden.
///
/// What `work` reads must be of no use to anybody if it is left half
/// changed: shared shapes and settings, which it can't change, or things
/// of its own.
pub fn caught<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        #[cfg(test)]
        if tests::FAULTY.take() {
            panic!("a fault made for a test");
        }
        work()
    }))
    .map_err(|_| {
        tr(
            "something in the app went wrong working it out. It is tried again when the \
            shape or a setting changes; please report it",
        )
        .to_string()
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::stack_work_tests::{create, state, subdivide};
    use crate::*;
    use std::cell::Cell;

    thread_local! {
        /// Whether the next piece of work caught on this thread panics.
        pub(crate) static FAULTY: Cell<bool> = const { Cell::new(false) };
    }

    #[test]
    fn a_fault_is_a_reason_and_what_works_is_passed_on() {
        assert_eq!(caught(|| 7), Ok(7));
        FAULTY.set(true);
        let why = caught(|| 7).unwrap_err();
        assert!(why.contains("please report it"), "{why}");
        assert_eq!(caught(|| 8), Ok(8), "once");
    }

    #[test]
    fn a_modifier_that_goes_wrong_is_passed_over_and_not_tried_again() {
        let mut doc = Document::new();
        let id = create(&mut doc, PrimitiveKind::Sphere);
        for kind in [subdivide(1), subdivide(1)] {
            let add = Command::AddModifier {
                ids: vec![id],
                kind,
            };
            doc.execute(add).unwrap();
        }
        let polygons = doc.scene().unmodified_shape(id).unwrap().face_count();
        FAULTY.set(true);
        let result = doc.scene().final_result(id, Purpose::Viewport).unwrap();
        // The first went wrong; the second worked on the shape as it was.
        assert_eq!(result.problems.len(), 1);
        assert_eq!(result.problems[0].0, 0);
        assert!(result.mesh.face_count() > polygons * 3);
        // Kept: asking again starts no work, and Attributes says why.
        assert!(matches!(
            state(doc.scene(), id, Purpose::Viewport),
            Some(StackState::Ready(_))
        ));
        assert_eq!(doc.scene().modifier_problems(id).len(), 1);
        // Tried again once a setting changes.
        let mut modifier = doc.scene().modifiers(id)[0].clone();
        modifier.kind = subdivide(2);
        doc.execute(Command::ChangeModifier {
            id,
            index: 0,
            modifier,
        })
        .unwrap();
        assert!(doc.scene().modifier_problems(id).is_empty());
    }

    #[test]
    fn a_cut_levels_and_collision_that_go_wrong_are_kept_as_failed() {
        let mut doc = Document::new();
        let kept = create(&mut doc, PrimitiveKind::Cube);
        let cutter = create(&mut doc, PrimitiveKind::Sphere);
        doc.execute(Command::SetBooleans {
            id: kept,
            booleans: vec![Boolean {
                kind: BooleanKind::Subtract,
                cutters: vec![cutter],
            }],
        })
        .unwrap();
        FAULTY.set(true);
        let cut = doc.scene().cut_shape(kept).unwrap();
        assert!(cut.is_err());
        assert!(matches!(
            doc.scene().cut_state(kept),
            Some(CutState::Ready(Err(_)))
        ));

        let lods = Lods {
            on: true,
            ..Lods::default()
        };
        doc.execute(Command::SetLods {
            ids: vec![cutter],
            lods,
        })
        .unwrap();
        let Some(LodState::Needed(job)) = doc.scene().lod_state(cutter) else {
            panic!("levels to make");
        };
        FAULTY.set(true);
        doc.scene().store_lods(job.run());
        let Some(LodState::Ready(shapes)) = doc.scene().lod_state(cutter) else {
            panic!("not tried again");
        };
        assert!(shapes.levels.is_empty());
        assert!(shapes.problem.as_ref().unwrap().contains("report"));
    }
}
