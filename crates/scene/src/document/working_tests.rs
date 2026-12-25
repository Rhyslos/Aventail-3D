//! Tests for long work on a copy, and what is protected meanwhile.

use super::*;
use crate::{Change, LayerChange, Operation, PrimitiveKind, Refused};
use std::sync::Arc;

fn create(doc: &mut Document, kind: PrimitiveKind) -> ObjectId {
    doc.execute(Command::Create(crate::ObjectKind::Primitive(
        kind.standard(),
    )))
    .unwrap();
    doc.selection()[0]
}

fn all_faces(doc: &Document, id: ObjectId) -> Vec<mesh::FaceId> {
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    mesh.faces().map(|(f, _)| f).collect()
}

fn unwrap(doc: &Document, id: ObjectId) -> Command {
    Command::Record {
        id,
        operation: Operation::Unwrap {
            faces: all_faces(doc, id),
            options: Default::default(),
            anchors: None,
        },
    }
}

fn protected(id: ObjectId) -> Protected {
    Protected {
        shapes: [id].into(),
        why: "it is being unwrapped".into(),
        ..Protected::default()
    }
}

/// Does `work` on a copy, and lands it.
fn landed(doc: &mut Document, work: impl FnOnce(&mut Document)) {
    let mut copy = doc.copy_for_work();
    work(&mut copy);
    assert_eq!(doc.land(copy), Ok(true));
}

#[test]
fn work_on_a_copy_lands_as_one_step_with_its_shapes() {
    let mut doc = Document::new();
    let id = create(&mut doc, PrimitiveKind::Sphere);
    let mut at_once = doc.clone();
    let work = |doc: &mut Document| {
        doc.execute(Command::AddLayer(vec![id])).unwrap();
        doc.execute(Command::ChangeLayer {
            id,
            index: 0,
            change: LayerChange::Rename("Flat".into()),
        })
        .unwrap();
        let command = unwrap(doc, id);
        doc.execute_labelled(command, "Unwrap it", None).unwrap();
    };
    work(&mut at_once);
    let steps = doc.undo_steps();
    let mut shape = None;
    landed(&mut doc, |copy| {
        work(copy);
        shape = copy.scene().evaluated(id).map(|e| e.mesh);
    });
    assert_eq!(doc.undo_steps(), steps + 1);
    assert_eq!(doc.undo_label(), Some("Unwrap it"));
    assert_eq!(doc.scene(), at_once.scene());
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    assert!(Arc::ptr_eq(&mesh, &shape.unwrap()), "not worked out again");
    // One undo takes it all back, and redo brings it all again.
    doc.undo().unwrap();
    assert!(doc.scene().object(id).unwrap().stack.is_empty());
    doc.redo().unwrap();
    assert_eq!(doc.scene(), at_once.scene());
    assert_eq!(*doc.scene().evaluated(id).unwrap().mesh, *mesh);
    // A copy nothing was done to lands nothing.
    let copy = doc.copy_for_work();
    let revision = doc.revision();
    assert_eq!(doc.land(copy), Ok(false));
    assert_eq!(doc.revision(), revision);
}

#[test]
fn what_is_protected_stays_and_the_rest_changes() {
    let mut doc = Document::new();
    let ball = create(&mut doc, PrimitiveKind::Sphere);
    let cube = create(&mut doc, PrimitiveKind::Cube);
    let copy = {
        let mut copy = doc.copy_for_work();
        let command = unwrap(&copy, ball);
        copy.execute(command).unwrap();
        copy
    };
    let number = doc.protect(protected(ball));
    assert!(doc.is_protected());
    let busy = Err(SceneError::Busy("it is being unwrapped".into()));
    let mesh = doc.scene().evaluated(ball).unwrap().mesh;
    let revision = doc.revision();
    let command = unwrap(&doc, ball);
    assert_eq!(doc.execute(command.clone()), busy);
    assert_eq!(doc.execute(Command::Delete(vec![ball])), busy);
    assert_eq!(doc.execute(Command::Delete(vec![cube, ball])), busy);
    assert!(matches!(
        doc.execute_batch([Change::Command(command)], "A script"),
        Err(Refused {
            why: SceneError::Busy(_),
            ..
        })
    ));
    assert_eq!(doc.revision(), revision, "nothing changed");
    let still = doc.scene().evaluated(ball).unwrap().mesh;
    assert!(Arc::ptr_eq(&mesh, &still), "nor is it worked out again");
    // A result can't land on something still protected.
    assert_eq!(doc.clone().land(copy.clone()), Ok(true), "a copy's is free");
    assert_eq!(doc.land(copy.clone()).map(|_| ()), busy);
    // Other objects change, and it can be moved, renamed and hidden.
    let command = unwrap(&doc, cube);
    doc.execute(command).unwrap();
    doc.execute(Command::Rename {
        id: ball,
        name: "Ball".into(),
    })
    .unwrap();
    doc.execute(Command::Delete(vec![cube])).unwrap();
    // Undoing those is fine; the step that made the ball must wait.
    for _ in 0..3 {
        doc.undo().unwrap();
    }
    // Free again: it lands on what else has changed.
    doc.unprotect(number);
    assert!(!doc.is_protected());
    assert_eq!(doc.land(copy), Ok(true));
    assert_eq!(doc.scene().object(ball).unwrap().stack.operation_count(), 1);
    assert!(doc.scene().contains(cube));
}

#[test]
fn undoing_what_is_protected_waits() {
    let mut doc = Document::new();
    let id = create(&mut doc, PrimitiveKind::Sphere);
    let command = unwrap(&doc, id);
    doc.execute(command).unwrap();
    let number = doc.protect(protected(id));
    assert!(doc.undo_must_wait().is_some());
    assert_eq!(doc.undo(), None);
    doc.unprotect(number);
    assert!(doc.undo().is_some());
    let number = doc.protect(protected(id));
    assert!(doc.redo_must_wait().is_some());
    assert_eq!(doc.redo(), None);
    doc.unprotect(number);
    assert!(doc.redo().is_some());
}

fn painted(doc: &Document, colour: u8) -> paint::TextureSet {
    let mut set = doc
        .scene()
        .paint()
        .set("Wood")
        .map_or_else(|| paint::TextureSet::new(64).unwrap(), |s| (**s).clone());
    set.layers
        .push(paint::Layer::fill("Fill", [colour, 0, 0, 255]));
    set
}

fn paint_it(doc: &Document, colour: u8) -> Command {
    Command::SetTextureSet {
        material: "Wood".into(),
        set: Some(painted(doc, colour)),
    }
}

#[test]
fn a_result_joins_the_step_that_brought_it_about() {
    let mut doc = Document::new();
    let id = create(&mut doc, PrimitiveKind::Cube);
    let as_at_start = |doc: &Document| {
        let scene = doc.scene();
        scene.paint().set("Wood").is_none() && scene.object(id).unwrap().name == "Cube"
    };
    doc.execute(Command::Rename {
        id,
        name: "Box".into(),
    })
    .unwrap();
    let step = doc.last_step().unwrap();
    assert_eq!(doc.last_change(), Some(step));
    doc.clear_selection();
    assert_ne!(doc.last_step(), Some(step), "a step of its own");
    assert_eq!(doc.last_change(), Some(step), "that changed nothing");
    doc.undo().unwrap();
    let other = create(&mut doc, PrimitiveKind::Sphere);
    assert_ne!(doc.last_step(), Some(step));
    let memory = doc.history_memory();
    let command = paint_it(&doc, 9);
    doc.execute_in_step(Some(step), command).unwrap();
    assert!(doc.history_memory() > memory, "measured again");
    assert_eq!(doc.history_memory(), doc.history().measured());
    // The later step goes first and leaves the paint; the earlier takes
    // both of its changes.
    doc.undo().unwrap();
    assert!(!doc.scene().contains(other));
    assert!(doc.scene().paint().set("Wood").is_some());
    assert!(doc.has_step(step));
    doc.undo().unwrap();
    assert!(!doc.has_step(step));
    assert!(as_at_start(&doc));
    doc.redo().unwrap();
    assert!(doc.has_step(step), "the same step again");
    assert!(doc.scene().paint().set("Wood").is_some());
    // The last step too, and one that is gone.
    let command = paint_it(&doc, 8);
    doc.execute_in_step(doc.last_step(), command).unwrap();
    doc.undo().unwrap();
    assert!(as_at_start(&doc));
    let (steps, command) = (doc.undo_steps(), paint_it(&doc, 7));
    doc.execute_in_step(Some(step), command).unwrap();
    assert_eq!(doc.undo_steps(), steps);
    assert_eq!(doc.redo_steps(), 2, "what can be redone stays");
}

#[test]
fn paint_can_be_protected_by_material_and_places_on_their_own() {
    let mut doc = Document::new();
    let id = create(&mut doc, PrimitiveKind::Cube);
    let command = paint_it(&doc, 1);
    doc.execute(command).unwrap();
    let turn = |doc: &mut Document, x: f32| {
        let mut transform = doc.scene().object(id).unwrap().transform;
        transform.position.x = x;
        doc.execute(Command::SetTransforms(vec![(id, transform)]))
    };
    let number = doc.protect(Protected {
        paint: ["Wood".to_string()].into(),
        why: "wait".into(),
        ..Protected::default()
    });
    let command = paint_it(&doc, 2);
    assert_eq!(doc.execute(command), Err(SceneError::Busy("wait".into())));
    turn(&mut doc, 5.0).unwrap();
    doc.unprotect(number);
    let number = doc.protect(Protected {
        places: [id].into(),
        why: "wait".into(),
        ..Protected::default()
    });
    assert_eq!(turn(&mut doc, 6.0), Err(SceneError::Busy("wait".into())));
    let command = paint_it(&doc, 2);
    doc.execute(command).unwrap();
    doc.unprotect(number);
    turn(&mut doc, 6.0).unwrap();
}

#[test]
fn a_slow_edit_undone_and_redone_is_not_worked_out_again() {
    let mut doc = Document::new();
    let params = mesh::primitives::SphereParams {
        radius: 50.0,
        sides: 96,
        rings: 48,
    };
    doc.execute(Command::Create(crate::ObjectKind::Primitive(
        crate::Primitive::Sphere(params),
    )))
    .unwrap();
    let id = doc.selection()[0];
    let before = doc.scene().evaluated(id).unwrap().mesh;
    let command = unwrap(&doc, id);
    doc.execute(command).unwrap();
    let started = std::time::Instant::now();
    let unwrapped = doc.scene().evaluated(id).unwrap().mesh;
    let slow = started.elapsed() > std::time::Duration::from_millis(60);
    doc.undo().unwrap();
    assert_eq!(*doc.scene().evaluated(id).unwrap().mesh, *before);
    doc.redo().unwrap();
    let again = doc.scene().evaluated(id).unwrap().mesh;
    assert_eq!(*again, *unwrapped);
    if slow {
        assert!(Arc::ptr_eq(&again, &unwrapped), "kept from before");
    }
}
