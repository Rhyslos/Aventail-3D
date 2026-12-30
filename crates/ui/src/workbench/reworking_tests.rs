//! Tests for heavy shapes' settings and edits worked out while the window
//! goes on: what a drag shows, and everything else done meanwhile.

use super::reworking::Asked;
use super::tests::{State, fresh};
use super::*;
use crate::objects::DocRequest;
use egui_kittest::Harness;
use scene::{BevelShape, EdgeKey, LayerChange, ObjectId, Operation, PrimitiveKind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

type H = Harness<'static, State>;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn done(harness: &mut H) {
    let start = Instant::now();
    while harness.state().workbench.long_work.busy() {
        assert!(start.elapsed().as_secs() < 120, "never done");
        std::thread::sleep(Duration::from_millis(2));
        harness.step();
    }
    harness.step();
}

/// A sphere with its polygons unwrapped, the only object, selected.
fn unwrapped() -> (H, ObjectId) {
    let mut harness = fresh();
    let id = {
        let w = bench(&mut harness);
        let all = w.document.scene().children(None).to_vec();
        w.document.execute(Command::Delete(all)).unwrap();
        let sphere = ObjectKind::Primitive(PrimitiveKind::Sphere.standard());
        w.document.execute(Command::Create(sphere)).unwrap();
        let id = w.document.selection()[0];
        let mesh = w.document.scene().evaluated(id).unwrap().mesh;
        let unwrap = Command::Record {
            id,
            operation: Operation::Unwrap {
                faces: mesh.faces().map(|(f, _)| f).collect(),
                options: Default::default(),
                anchors: None,
            },
        };
        w.document.execute(unwrap).unwrap();
        id
    };
    harness.step();
    (harness, id)
}

/// A bevel of a few of the sphere's edges, on top.
fn bevelled() -> (H, ObjectId) {
    let (mut harness, id) = unwrapped();
    let edges: Vec<EdgeKey> = {
        let w = bench(&mut harness);
        let mesh = w.document.scene().evaluated(id).unwrap().mesh;
        mesh.topology().edges().step_by(40).take(3).collect()
    };
    let shape = BevelShape {
        width: 0.5,
        ..BevelShape::default()
    };
    let bevel = Command::Record {
        id,
        operation: Operation::BevelEdges {
            edges,
            shape,
            anchors: None,
            stretch: glam::Vec3::ONE,
        },
    };
    bench(&mut harness).document.execute(bevel).unwrap();
    harness.step();
    (harness, id)
}

fn width(harness: &H, id: ObjectId) -> f32 {
    let stack = &harness
        .state()
        .workbench
        .document
        .scene()
        .object(id)
        .unwrap()
        .stack;
    let last = stack.layers().iter().flat_map(|l| &l.entries).next_back();
    last.unwrap().operation.distance().unwrap()
}

/// The bevel's width set to `width`, as a drag of its field asks.
fn drag_to(harness: &mut H, id: ObjectId, width: f32) {
    let w = bench(harness);
    let (layer, index, op) = {
        let stack = &w.document.scene().object(id).unwrap().stack;
        let (layer, index, op) = crate::attributes::last_edit(stack).unwrap();
        (layer, index, op.clone())
    };
    let command = Command::ReplaceOperation {
        id,
        layer,
        index,
        operation: op.with_settings(width, Default::default()),
    };
    w.carry_out(vec![DocRequest::RunMerging(command, 77)]);
}

fn gate(harness: &mut H) -> Arc<AtomicBool> {
    bench(harness).gate_long_work()
}

fn shape(harness: &H, id: ObjectId) -> mesh::Mesh {
    let scene = harness.state().workbench.document.scene();
    (*scene.evaluated(id).unwrap().mesh).clone()
}

#[test]
fn a_settings_drag_shows_the_newest_and_is_one_step_the_same_as_at_once() {
    let (mut harness, id) = bevelled();
    let mut at_once = harness.state().workbench.document.clone();
    let steps = at_once.undo_steps();
    let before = shape(&harness, id);
    let gate = gate(&mut harness);
    for width in [0.6, 0.7, 0.8] {
        drag_to(&mut harness, id, width);
        harness.step();
        assert_eq!(shape(&harness, id), before, "the last one that is ready");
    }
    // The panel goes on from the value asked for.
    let asked = bench(&mut harness).attributes.asked.clone();
    assert!(
        matches!(asked, Some(Command::ReplaceOperation { operation, .. })
        if operation.distance() == Some(0.8))
    );
    assert!(bench(&mut harness).has_unsaved_changes());
    gate.store(true, Relaxed);
    done(&mut harness);
    assert_eq!(width(&harness, id), 0.8);
    let w = bench(&mut harness);
    assert!(w.attributes.asked.is_none() && !w.document.is_protected());
    assert_eq!(w.document.undo_steps(), steps + 1, "one step");
    // The same as worked out at once.
    let (layer, index, op) = {
        let stack = &at_once.scene().object(id).unwrap().stack;
        let (layer, index, op) = crate::attributes::last_edit(stack).unwrap();
        (layer, index, op.with_settings(0.8, Default::default()))
    };
    at_once
        .execute(Command::ReplaceOperation {
            id,
            layer,
            index,
            operation: op,
        })
        .unwrap();
    assert_eq!(w.document.scene(), at_once.scene());
    assert_eq!(
        shape(&harness, id),
        *at_once.scene().evaluated(id).unwrap().mesh
    );
    bench(&mut harness).carry_out(vec![DocRequest::Undo]);
    assert_eq!(shape(&harness, id), before);
    bench(&mut harness).carry_out(vec![DocRequest::Redo]);
    assert_eq!(width(&harness, id), 0.8);
}

#[test]
fn an_edit_under_an_unwrap_changes_in_the_background_and_can_be_stopped_or_undone() {
    let (mut harness, id) = bevelled();
    let before = harness.state().workbench.document.scene().clone();
    let hide = DocRequest::Run(Command::ChangeLayer {
        id,
        index: 0,
        change: LayerChange::SetEnabled(false),
    });
    for undone in [false, true] {
        let _gate = gate(&mut harness);
        let w = bench(&mut harness);
        w.carry_out(vec![hide.clone()]);
        assert!(w.long_work.busy());
        // Another change to it waits; the same object can be moved.
        w.carry_out(vec![DocRequest::Run(Command::Delete(vec![id]))]);
        assert!(w.note.as_ref().unwrap().contains("still being worked out"));
        assert!(w.document.scene().contains(id));
        w.do_away("Something else", |_| {});
        assert!(w.note.as_ref().unwrap().contains("still being worked out"));
        let steps = w.document.undo_steps();
        if undone {
            w.carry_out(vec![DocRequest::Undo]);
        } else {
            w.stop_long_work();
        }
        harness.step();
        let w = bench(&mut harness);
        assert!(!w.long_work.busy() && !w.document.is_protected());
        assert_eq!(w.document.undo_steps(), steps, "nothing else undone");
        assert_eq!(*w.document.scene(), before);
    }
    // And a fault says so, changing nothing.
    let w = bench(&mut harness);
    w.long_work.first.gate = None;
    w.long_work.first.fault = true;
    w.long_work.patience = Duration::from_secs(60);
    w.carry_out(vec![hide]);
    assert!(w.note.as_ref().unwrap().starts_with("Couldn't"));
    assert_eq!(*w.document.scene(), before);
    assert!(!w.document.is_protected());
}

/// A tool's drag as [`ModellingSession`] asks for it: points moved by
/// `by`, in place of what the drag did before.
fn moved(before: &Arc<Document>, id: ObjectId, by: f32) -> Asked {
    let mesh = before.scene().evaluated(id).unwrap().mesh;
    let points = mesh.vertices().take(4).map(|(v, _)| v).collect();
    let operation = Operation::MovePoints {
        points,
        offset: glam::Vec3::X * by,
        anchors: None,
        keep_texture: false,
    };
    Asked {
        label: "Drag".into(),
        key: Some(91),
        commands: vec![Command::Record { id, operation }],
        ids: [id].into(),
        before: Some(Arc::clone(before)),
    }
}

#[test]
fn a_tools_last_result_goes_into_its_own_step_after_others_were_made() {
    let (mut harness, id) = unwrapped();
    let w = bench(&mut harness);
    let steps = w.document.undo_steps();
    let start = w.document.scene().clone();
    let before = Arc::new(w.document.copy_for_work());
    w.rework(moved(&before, id, 1.0)).unwrap();
    assert_eq!(w.document.undo_steps(), steps + 1, "quick: done already");
    let mut wanted = (*before).clone();
    for command in moved(&before, id, 3.0).commands {
        wanted.execute(command).unwrap();
    }
    // The next two wait; the person lets go and moves the object.
    let gate = w.gate_long_work();
    w.rework(moved(&before, id, 2.0)).unwrap();
    w.rework(moved(&before, id, 3.0)).unwrap();
    let name = Command::Rename {
        id,
        name: "Ball".into(),
    };
    w.document.execute(name).unwrap();
    gate.store(true, Relaxed);
    done(&mut harness);
    let w = bench(&mut harness);
    assert_eq!(w.document.undo_steps(), steps + 2);
    let mesh = w.document.scene().evaluated(id).unwrap().mesh;
    assert_eq!(*mesh, *wanted.scene().evaluated(id).unwrap().mesh, "once");
    w.document.undo().unwrap();
    assert_eq!(w.document.undo_label(), Some("Drag"));
    w.document.undo().unwrap();
    assert_eq!(*w.document.scene(), start);
    w.document.redo().unwrap();
    let mesh = w.document.scene().evaluated(id).unwrap().mesh;
    assert_eq!(*mesh, *wanted.scene().evaluated(id).unwrap().mesh);
}

#[test]
fn undo_takes_back_the_whole_drag_while_its_last_change_is_worked_out() {
    let (mut harness, id) = unwrapped();
    let w = bench(&mut harness);
    let start = w.document.scene().clone();
    let steps = w.document.undo_steps();
    let before = Arc::new(w.document.copy_for_work());
    w.rework(moved(&before, id, 1.0)).unwrap();
    let _gate = w.gate_long_work();
    w.rework(moved(&before, id, 2.0)).unwrap();
    w.carry_out(vec![DocRequest::Undo]);
    assert!(!w.long_work.busy());
    assert_eq!(w.document.undo_steps(), steps);
    assert_eq!(*w.document.scene(), start);
}

#[test]
fn a_save_and_another_project_while_a_change_is_worked_out() {
    let (mut harness, id) = bevelled();
    let gate = gate(&mut harness);
    drag_to(&mut harness, id, 0.9);
    // (Where to is asked at once; the writing waits.)
    let path = Some(PathBuf::from("a.avtl"));
    let mut save = vec![WorkbenchAction::Save { path }];
    let w = bench(&mut harness);
    w.hold_for_paint(&mut save);
    assert!(save.is_empty(), "it waits");
    assert!(w.note.as_ref().unwrap().contains("still being worked out"));
    gate.store(true, Relaxed);
    done(&mut harness);
    let saves = |a: &WorkbenchAction| matches!(a, WorkbenchAction::Save { .. });
    let state = harness.state();
    let released = &state.workbench.scripts.moments.released;
    assert!(state.actions.iter().chain(released).any(saves), "and goes");
    assert_eq!(width(&harness, id), 0.9);
    // Another project takes its place: nothing lands on it.
    let _gate = bench(&mut harness).gate_long_work();
    drag_to(&mut harness, id, 1.1);
    bench(&mut harness).opened(Document::new(), PathBuf::from("other.avtl"));
    harness.step();
    let w = bench(&mut harness);
    assert!(!w.long_work.busy() && w.attributes.asked.is_none());
    assert!(w.document.scene().children(None).is_empty());
}

/// The cube with its top selected and Extrude in use, on an unwrap (which
/// counts as slow).
fn ready_to_extrude() -> H {
    use super::modelling_tests::{cube, ready};
    let mut harness = ready(egui::Key::D);
    let id = cube(&harness);
    let w = bench(&mut harness);
    let mesh = w.document.scene().evaluated(id).unwrap().mesh;
    let unwrap = Command::Record {
        id,
        operation: Operation::Unwrap {
            faces: mesh.faces().map(|(f, _)| f).collect(),
            options: Default::default(),
            anchors: None,
        },
    };
    w.document.execute(unwrap).unwrap();
    assert!(w.document.scene().may_take_long(id));
    harness.run();
    harness
}

/// Presses the mouse at `at`, or lets go of it there.
fn press(harness: &mut H, at: egui::Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
}

/// The modelling tests' drag, a frame at a time:
/// a window with work under way never comes to rest.
fn pull(harness: &mut H, from: egui::Pos2, by: f32) -> egui::Pos2 {
    harness.event(egui::Event::PointerMoved(from));
    harness.step();
    press(harness, from, true);
    let mut at = from;
    for _ in 0..5 {
        at += egui::vec2(by / 5.0, -by / 5.0);
        harness.event(egui::Event::PointerMoved(at));
        harness.step();
    }
    at
}

#[test]
fn a_tools_drag_goes_on_while_its_shape_is_worked_out() {
    use super::modelling_tests::{cube, drag, empty_spot};
    let mut at_once = ready_to_extrude();
    drag(&mut at_once, 120.0);
    let id = cube(&at_once);
    let wanted = shape(&at_once, id);
    let steps = bench(&mut at_once).document.undo_steps();
    // Let go of before anything is ready: it lands afterwards, the same.
    let mut harness = ready_to_extrude();
    let gate = gate(&mut harness);
    let from = empty_spot(&harness);
    let at = pull(&mut harness, from, 120.0);
    press(&mut harness, at, false);
    assert_eq!(shape(&harness, id).face_count(), 6, "not in yet");
    gate.store(true, Relaxed);
    done(&mut harness);
    assert_eq!(shape(&harness, id), wanted);
    let w = bench(&mut harness);
    assert_eq!(w.document.undo_steps(), steps);
    assert_eq!(w.document.undo_label(), Some("Extrude 1 polygon"));
    assert_eq!(w.document.scene(), bench(&mut at_once).document.scene());
    // Esc in the middle of one leaves the last drag's shape.
    let _gate = bench(&mut harness).gate_long_work();
    let from = empty_spot(&harness);
    let at = pull(&mut harness, from, 60.0);
    assert!(bench(&mut harness).long_work.busy());
    harness.key_press(egui::Key::Escape);
    harness.step();
    assert!(!bench(&mut harness).long_work.busy());
    press(&mut harness, at, false);
    assert_eq!(shape(&harness, id), wanted);
    let w = bench(&mut harness);
    assert_eq!(w.document.undo_steps(), steps);
    assert!(!w.document.is_protected());
}

#[test]
fn a_weld_on_a_slow_shape_is_one_step_the_same_as_at_once() {
    let (mut harness, id) = unwrapped();
    let w = bench(&mut harness);
    let mesh = w.document.scene().evaluated(id).unwrap().mesh;
    let faces = mesh.faces().map(|(f, _)| scene::Element::Polygon(f));
    let some = scene::ElementSelection::of(faces.step_by(37));
    w.document.select_elements([(id, some)], "Select", None);
    w.mode = Mode::Polygons;
    let mut at_once = w.desk();
    at_once.run_weld();
    let steps = w.document.undo_steps();
    let gate = w.gate_long_work();
    w.run_weld();
    assert_eq!(w.document.undo_steps(), steps, "not in yet");
    gate.store(true, Relaxed);
    done(&mut harness);
    let w = bench(&mut harness);
    assert_eq!(w.document.undo_steps(), steps + 1);
    assert_eq!(w.document.scene(), at_once.document.scene());
    assert!(w.note.as_ref().unwrap().starts_with("Weld"));
}
