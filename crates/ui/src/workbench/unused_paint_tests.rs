//! Paint of deleted objects (decision 0338): it comes back with undo, is
//! left out of the views, and goes from the project only when asked.

use super::brushing_tests::{on_screen, painting, stroke};
use super::tests::State;
use crate::paint_layers::unused_note::{TAKE_OUT, UNUSED};
use egui::{Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use scene::Command;

type H = egui_kittest::Harness<'static, State>;

fn painted(harness: &H) -> Option<paint::Image> {
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default")?;
    set.layers[0].image().cloned()
}

/// The cube painted and then deleted.
fn deleted() -> (H, paint::Image) {
    let mut harness = painting();
    let a = on_screen(&harness, Vec3::new(-20.0, -50.0, 50.0));
    let b = on_screen(&harness, Vec3::new(20.0, -50.0, 60.0));
    stroke(&mut harness, a, b, Modifiers::NONE, PointerButton::Primary);
    let before = painted(&harness).unwrap();
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .unused_paint()
            .is_empty()
    );
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(Command::Delete(vec![cube])).unwrap();
    harness.run();
    (harness, before)
}

#[test]
fn paint_of_a_deleted_object_stays_and_comes_back_with_undo() {
    let (mut harness, before) = deleted();
    // Kept in the project, and said so, but not in the views.
    assert!(painted(&harness) == Some(before.clone()));
    assert!(harness.state().workbench.drawn().1.is_empty());
    let scene = harness.state().workbench.document().scene();
    assert_eq!(scene.unused_paint(), ["Default"]);
    harness.state_mut().workbench.document_mut().undo();
    harness.run();
    assert!(painted(&harness) == Some(before));
    assert_eq!(harness.state().workbench.drawn().1.len(), 1);
}

#[test]
fn unused_paint_goes_only_when_asked_and_undo_brings_it_back() {
    let (mut harness, before) = deleted();
    let heading = |h: &H| h.query_by_label_contains(UNUSED).is_some();
    assert!(heading(&harness));
    harness.get_by_label_contains(UNUSED).scroll_to_me();
    harness.run();
    harness.get_by_label_contains(UNUSED).click();
    harness.run();
    harness.get_by_label(TAKE_OUT).scroll_to_me();
    harness.run();
    harness.get_by_label(TAKE_OUT).click();
    harness.run();
    assert!(painted(&harness).is_none());
    assert!(!heading(&harness));
    let doc = harness.state_mut().workbench.document_mut();
    doc.undo();
    // And then the object, with its paint.
    doc.undo();
    harness.run();
    assert!(painted(&harness) == Some(before));
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .unused_paint()
            .is_empty()
    );
    assert!(!heading(&harness));
}

/// The note doesn't push the layers away: it comes after them.
#[test]
fn the_note_lies_under_the_layers() {
    let (mut harness, _) = deleted();
    let doc = harness.state_mut().workbench.document_mut();
    doc.undo();
    let set = doc.scene().paint().set("Default").unwrap().clone();
    doc.execute(Command::SetTextureSet {
        material: "Old crate".into(),
        set: Some((*set).clone()),
    })
    .unwrap();
    let cube = doc.scene().walk()[0].0;
    doc.set_selection([cube]);
    harness.run();
    let note = harness.get_by_label_contains(UNUSED).rect();
    let layers = harness.get_by_label("+ Paint").rect();
    assert!(note.top() > layers.bottom(), "{note:?} under {layers:?}");
}
