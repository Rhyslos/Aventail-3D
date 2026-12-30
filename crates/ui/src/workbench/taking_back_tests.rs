//! Esc in a tool on a painted shape (F-703): the paint that follows the
//! shape keeps it as it is while it is worked out, and what the tool had
//! done stayed, though it said it was gone. The paint stops first now.

use super::long_work_tests::{at_the_gate, let_go, painted_cube, set};
use super::modelling_tests::{H, on_screen, press};
use super::*;
use crate::components::ViewPointer;
use crate::viewport::GizmoEvent;
use egui::{Event, PointerButton, Pos2};
use scene::{Command, Element, ElementSelection, ObjectId, Operation, Projection};
use std::sync::Arc;
use tools::{Change, Handle};

fn w(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn edits(harness: &H, id: ObjectId) -> usize {
    let scene = harness.state().workbench.document.scene();
    scene.object(id).unwrap().stack.operation_count()
}

fn points(harness: &H, id: ObjectId) -> usize {
    let scene = harness.state().workbench.document.scene();
    scene.evaluated(id).unwrap().mesh.vertices().count()
}

fn click(harness: &mut H, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.run_steps(2);
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run_steps(2);
    }
}

/// The painted cube with Slit in use, an edge of it selected.
fn slitting() -> (H, ObjectId) {
    let (mut harness, cube, _) = painted_cube();
    w(&mut harness).document.set_selection([cube]);
    harness.run_steps(3);
    press(&mut harness, Modifiers::NONE, Key::Num2);
    let mesh = harness.state().workbench.document.scene().evaluated(cube);
    let edge = mesh.unwrap().mesh.edges()[0];
    let chosen = [(cube, ElementSelection::of([Element::Edge(edge)]))];
    w(&mut harness)
        .document
        .select_elements(chosen, "Select", None);
    harness.run_steps(3);
    press(&mut harness, Modifiers::NONE, Key::X);
    (harness, cube)
}

fn at(harness: &H, x: f32, z: f32) -> Pos2 {
    on_screen(harness, glam::Vec3::new(x, -50.0, z))
}

#[test]
fn esc_takes_a_slit_back_on_a_painted_shape() {
    let (mut harness, cube) = slitting();
    let (paint, before) = (set(&harness), points(&harness, cube));
    let gate = at_the_gate(&mut harness);
    let (a, b) = (at(&harness, -75.0, 50.0), at(&harness, 40.0, 50.0));
    click(&mut harness, a);
    click(&mut harness, b);
    assert!(points(&harness, cube) > before, "it is cut");
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert_eq!(points(&harness, cube), before);
    assert_eq!(edits(&harness, cube), 0);
    let note = harness.state().workbench.note.clone();
    assert_eq!(note.as_deref(), Some("Slit cancelled: nothing was cut."));
    let_go(&mut harness, &gate);
    assert!(Arc::ptr_eq(&set(&harness), &paint), "the paint as it was");
    assert_eq!(points(&harness, cube), before);
}

#[test]
fn a_slit_goes_on_while_the_paint_is_worked_out() {
    let (mut harness, cube) = slitting();
    let before = points(&harness, cube);
    let gate = at_the_gate(&mut harness);
    for (x, z) in [(-75.0, 50.0), (0.0, 50.0), (40.0, 20.0)] {
        let place = at(&harness, x, z);
        click(&mut harness, place);
    }
    assert_eq!(edits(&harness, cube), 1, "one cut, along the whole line");
    let cut = points(&harness, cube);
    assert!(cut > before);
    harness.key_press(Key::Enter);
    let_go(&mut harness, &gate);
    assert_eq!((edits(&harness, cube), points(&harness, cube)), (1, cut));
    w(&mut harness).document.undo();
    harness.run_steps(3);
    assert_eq!(points(&harness, cube), before, "one undo step");
}

fn drag(harness: &mut H, change: Change) {
    let handle = Handle::Centre;
    let pointer = ViewPointer {
        camera: tools::Camera::default(),
        size: glam::Vec2::new(400.0, 300.0),
        at: glam::Vec2::ZERO,
    };
    let events = [
        GizmoEvent::Begin {
            handle,
            slide: false,
        },
        GizmoEvent::Update {
            change,
            handle,
            pointer,
        },
        GizmoEvent::End,
    ];
    assert!(w(harness).projection_gizmo_events(&events));
    harness.run_steps(3);
}

/// The painted cube with a projection placed on it and moved twice.
fn projected(held: bool) -> (H, ObjectId, Option<Arc<std::sync::atomic::AtomicBool>>) {
    let (mut harness, cube, _) = painted_cube();
    w(&mut harness).document.set_selection([cube]);
    harness.run_steps(3);
    let gate = held.then(|| at_the_gate(&mut harness));
    w(&mut harness).start_projection(Projection::Box, false);
    harness.run_steps(3);
    drag(
        &mut harness,
        Change::Translate(glam::Vec3::new(10.0, 0.0, 0.0)),
    );
    drag(&mut harness, Change::Scale(glam::Vec3::splat(1.5)));
    (harness, cube, gate)
}

#[test]
fn a_projection_is_called_off_on_a_painted_shape() {
    for held in [true, false] {
        let (mut harness, cube, gate) = projected(held);
        assert_eq!(edits(&harness, cube), 1, "moved, not laid twice");
        harness.key_press(Key::Escape);
        harness.run_steps(3);
        assert!(!harness.state().workbench.projecting());
        assert_eq!(edits(&harness, cube), 0, "held: {held}");
        if let Some(gate) = gate {
            let_go(&mut harness, &gate);
        }
        assert_eq!(edits(&harness, cube), 0);
    }
}

#[test]
fn paint_follows_a_projection_moved_after_it_had_followed_once() {
    // Each move takes the last back, its paint with it, and lays the UVs
    // anew in the same frame: the paint goes from where it was at first.
    let (mut harness, cube, _) = projected(false);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    let scene = harness.state().workbench.document.scene();
    let stack = &scene.object(cube).unwrap().stack;
    let last: Vec<Operation> = stack
        .layers()
        .iter()
        .flat_map(|l| l.entries.iter().map(|e| (*e.operation).clone()))
        .collect();
    let (mut straight, cube, _) = painted_cube();
    for operation in last {
        let command = Command::Record {
            id: cube,
            operation,
        };
        w(&mut straight).document.execute(command).unwrap();
        straight.run_steps(3);
    }
    let pixels = |h: &H| set(h).layers[0].image().cloned();
    assert!(pixels(&harness) == pixels(&straight), "the same paint");
}
