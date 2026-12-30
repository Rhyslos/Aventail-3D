//! Long work away from the interface thread (decision 0330): what is
//! right while it runs, whatever else the person does. Each piece of work
//! waits at a gate until the test has done that, so nothing depends on
//! how quick the computer is.

use super::paint_layers_tests::painting_the_cube;
use super::tests::{State, harness_for, info};
use super::unwrapping::UvTool;
use super::*;
use crate::objects::DocRequest;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use scene::{Command, ObjectId, Operation, PrimitiveKind, SceneError};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

type H = Harness<'static, State>;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

/// Work started from now on waits at the gate returned until it is opened
/// (set), and the window doesn't wait for it.
pub(super) fn at_the_gate(harness: &mut H) -> Arc<AtomicBool> {
    bench(harness).gate_long_work()
}

/// Draws frames until `done`.
fn until(harness: &mut H, what: &str, done: impl Fn(&Workbench) -> bool) {
    let start = Instant::now();
    while !done(&harness.state().workbench) {
        assert!(start.elapsed().as_secs() < 120, "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
        harness.step();
    }
}

pub(super) fn let_go(harness: &mut H, gate: &AtomicBool) {
    gate.store(true, Relaxed);
    until(harness, "the work is taken in", |w| !w.long_work.busy());
    harness.step();
    harness.step();
}

fn undo(harness: &mut H) {
    bench(harness).carry_out(vec![DocRequest::Undo]);
    harness.step();
    harness.step();
}

fn redo(harness: &mut H) {
    bench(harness).carry_out(vec![DocRequest::Redo]);
    harness.step();
    harness.step();
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

fn edits(harness: &H, id: ObjectId) -> usize {
    let scene = harness.state().workbench.document.scene();
    scene.object(id).unwrap().stack.operation_count()
}

/// A ball, selected, and a cube beside it.
fn ball_and_cube() -> (H, ObjectId, ObjectId) {
    let mut workbench = Workbench::new(info(), None);
    let mut add = |kind: PrimitiveKind| {
        let object = ObjectKind::Primitive(kind.standard());
        workbench.document.execute(Command::Create(object)).unwrap();
        workbench.document.selection()[0]
    };
    let (cube, ball) = (add(PrimitiveKind::Cube), add(PrimitiveKind::Sphere));
    let mut harness = harness_for(workbench);
    harness.run_steps(4);
    (harness, ball, cube)
}

/// The ball being unwrapped, its work waiting at the gate.
fn unwrapping_the_ball() -> (H, ObjectId, ObjectId, Arc<AtomicBool>) {
    let (mut harness, ball, cube) = ball_and_cube();
    let gate = at_the_gate(&mut harness);
    bench(&mut harness).run_uv_tool(UvTool::Unwrap);
    harness.step();
    assert!(harness.state().workbench.long_work.busy_with_a_command());
    assert_eq!(edits(&harness, ball), 0, "not in yet");
    (harness, ball, cube, gate)
}

fn unwrap_all(harness: &H, id: ObjectId) -> Command {
    let mesh = harness.state().workbench.document.scene().evaluated(id);
    Command::Record {
        id,
        operation: Operation::Unwrap {
            faces: mesh.unwrap().mesh.faces().map(|(f, _)| f).collect(),
            options: Default::default(),
            anchors: None,
        },
    }
}

// ------------------------------------------------------- commands ---

#[test]
fn every_uv_command_gives_what_it_gave_on_the_interface_thread() {
    type Run = fn(&mut Workbench);
    let commands: [(&str, Run, Run); 6] = [
        (
            "unwrap",
            |w| w.run_uv_tool(UvTool::Unwrap),
            |w| w.uv_tool_here(UvTool::Unwrap),
        ),
        (
            "relax",
            |w| w.run_uv_tool(UvTool::Relax),
            |w| w.uv_tool_here(UvTool::Relax),
        ),
        ("pack", Workbench::run_pack, Workbench::pack_here),
        (
            "suggest seams",
            Workbench::run_suggest_seams,
            Workbench::suggest_seams_here,
        ),
        (
            "lightmap",
            Workbench::run_make_lightmap,
            Workbench::make_lightmap_here,
        ),
        ("auto-unwrap", Workbench::run_auto_unwrap, |w| {
            w.auto_unwrap_at(None);
        }),
    ];
    // Versions of the unwrap know when they were kept, which may differ.
    let of_it = |w: &Workbench| w.document.scene().clone().with_versions(Vec::new());
    let kept = |w: &Workbench| {
        let versions = w.document.scene().versions().iter();
        versions.map(|v| v.name.clone()).collect::<Vec<_>>()
    };
    for (what, away, here) in commands {
        let (mut harness, ball, cube) = ball_and_cube();
        let select = |w: &mut Workbench| w.document.set_selection([ball, cube]);
        select(bench(&mut harness));
        let before = harness.state().workbench.document.scene().clone();
        let mut same = Workbench::new(info(), None);
        same.document = harness.state().workbench.document.clone();
        same.watch_unwrap();
        here(&mut same);
        same.watch_unwrap();
        let gate = at_the_gate(&mut harness);
        away(bench(&mut harness));
        let_go(&mut harness, &gate);
        let w = &harness.state().workbench;
        assert!(of_it(w) == of_it(&same), "{what}");
        assert_eq!(kept(w), kept(&same), "{what}");
        assert_eq!(w.note, same.note, "{what}");
        assert_eq!(w.auto_report, same.auto_report, "{what}");
        assert_eq!(w.document.undo_label(), same.document.undo_label());
        assert_eq!(w.document.undo_steps(), same.document.undo_steps());
        for id in [ball, cube] {
            let of = |w: &Workbench| w.document.scene().evaluated(id).unwrap().mesh;
            assert!(*of(w) == *of(&same), "{what}: the shape");
        }
        // One undo takes it all back, and redo brings it all again.
        undo(&mut harness);
        let scene = harness.state().workbench.document.scene();
        assert!(*scene == before, "{what} undone");
        redo(&mut harness);
        let w = &harness.state().workbench;
        assert!(of_it(w) == of_it(&same), "{what} redone");
        assert_eq!(kept(w), kept(&same), "{what} redone");
    }
}

#[test]
fn quick_work_is_in_before_the_next_frame() {
    let (mut harness, ball, _) = ball_and_cube();
    bench(&mut harness).run_uv_tool(UvTool::Unwrap);
    assert_eq!(edits(&harness, ball), 1);
    assert!(!harness.state().workbench.long_work.busy());
    assert!(harness.query_by_label("Stop").is_none());
}

#[test]
fn the_status_bar_shows_work_that_takes_a_while_and_stop_ends_it() {
    let (mut harness, ball, _, _gate) = unwrapping_the_ball();
    let before = harness.state().workbench.document.scene().clone();
    let steps = harness.state().workbench.document.undo_steps();
    assert!(harness.query_by_label("Stop").is_none(), "no flicker");
    std::thread::sleep(Duration::from_millis(300));
    harness.step();
    harness.get_by_label("Unwrap…");
    harness.get_by_label("Stop").click();
    harness.step();
    harness.step();
    let w = &harness.state().workbench;
    assert!(!w.long_work.busy() && !w.document.is_protected());
    assert!(*w.document.scene() == before, "as it was");
    assert_eq!(w.document.undo_steps(), steps);
    assert!(
        note(&harness).contains("Stopped Unwrap"),
        "{}",
        note(&harness)
    );
    assert!(harness.query_by_label("Stop").is_none());
    // And it can be done again.
    bench(&mut harness).long_work = Default::default();
    bench(&mut harness).run_uv_tool(UvTool::Unwrap);
    assert_eq!(edits(&harness, ball), 1);
}

#[test]
fn escape_does_what_it_did_and_leaves_the_work_alone() {
    let (mut harness, ball, _, gate) = unwrapping_the_ball();
    harness.key_press(egui::Key::Escape);
    harness.step();
    harness.step();
    let w = &harness.state().workbench;
    assert!(w.document.selection().is_empty(), "it deselects");
    assert!(w.long_work.busy());
    let_go(&mut harness, &gate);
    assert_eq!(edits(&harness, ball), 1);
}

#[test]
fn the_object_worked_on_waits_and_others_go_on() {
    let (mut harness, ball, cube, gate) = unwrapping_the_ball();
    let command = unwrap_all(&harness, ball);
    bench(&mut harness).carry_out(vec![DocRequest::Run(command)]);
    let said = note(&harness);
    assert!(said.contains("Unwrap is still being worked out"), "{said}");
    // Deleting it, too.
    let delete = DocRequest::Run(Command::Delete(vec![ball]));
    bench(&mut harness).carry_out(vec![delete]);
    let said = note(&harness);
    assert!(said.contains("Unwrap is still being worked out"), "{said}");
    assert_eq!(edits(&harness, ball), 0);
    // The cube can be changed, and stays changed when the work lands.
    let command = unwrap_all(&harness, cube);
    bench(&mut harness).document.execute(command).unwrap();
    harness.step();
    let_go(&mut harness, &gate);
    assert_eq!((edits(&harness, ball), edits(&harness, cube)), (1, 1));
    // Each its own step, the work's the newest.
    undo(&mut harness);
    assert_eq!((edits(&harness, ball), edits(&harness, cube)), (0, 1));
    undo(&mut harness);
    assert_eq!((edits(&harness, ball), edits(&harness, cube)), (0, 0));
    redo(&mut harness);
    redo(&mut harness);
    assert_eq!((edits(&harness, ball), edits(&harness, cube)), (1, 1));
}

#[test]
fn undo_takes_the_newest_back_first() {
    let (mut harness, ball, cube, _gate) = unwrapping_the_ball();
    let steps = harness.state().workbench.document.undo_steps();
    // Nothing done since: undo is the end of the work.
    undo(&mut harness);
    let w = &harness.state().workbench;
    assert!(!w.long_work.busy());
    assert_eq!(w.document.undo_steps(), steps, "nothing else undone");
    assert_eq!(note(&harness), "Undone: Unwrap.");
    // Something done since goes first, and then the work.
    let gate = at_the_gate(&mut harness);
    bench(&mut harness).run_uv_tool(UvTool::Unwrap);
    let command = unwrap_all(&harness, cube);
    bench(&mut harness).document.execute(command).unwrap();
    undo(&mut harness);
    assert_eq!(edits(&harness, cube), 0);
    assert!(harness.state().workbench.long_work.busy());
    undo(&mut harness);
    assert!(!harness.state().workbench.long_work.busy());
    let_go(&mut harness, &gate);
    assert_eq!(edits(&harness, ball), 0, "it never lands");
}

#[test]
fn a_second_command_waits_for_the_first() {
    let (mut harness, ball, _, gate) = unwrapping_the_ball();
    bench(&mut harness).run_pack();
    assert!(note(&harness).contains("Unwrap is still being worked out"));
    let_go(&mut harness, &gate);
    assert_eq!(edits(&harness, ball), 1);
}

#[test]
fn a_drag_isnt_cut_in_two_by_work_landing() {
    let (mut harness, ball, cube, gate) = unwrapping_the_ball();
    let pointer = |harness: &mut H, down: bool| {
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(700.0, 500.0),
            button: egui::PointerButton::Middle,
            pressed: down,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    };
    pointer(&mut harness, true);
    let key = 77;
    let grow = |w: &mut Workbench, x: f32| {
        let mut transform = w.document.scene().object(cube).unwrap().transform;
        transform.position.x = x;
        w.document
            .execute_merging(Command::SetTransforms(vec![(cube, transform)]), key)
            .unwrap();
    };
    grow(bench(&mut harness), 1.0);
    gate.store(true, Relaxed);
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(1));
        harness.step();
    }
    assert_eq!(edits(&harness, ball), 0, "not while it is dragged");
    grow(bench(&mut harness), 2.0);
    assert_eq!(
        harness.state().workbench.document.last_merge_key(),
        Some(key)
    );
    pointer(&mut harness, false);
    let_go(&mut harness, &gate);
    assert_eq!(edits(&harness, ball), 1);
}

#[test]
fn work_that_goes_wrong_changes_nothing_and_says_so() {
    let (mut harness, ball, _) = ball_and_cube();
    let before = harness.state().workbench.document.scene().clone();
    bench(&mut harness).long_work.first.fault = true;
    bench(&mut harness).run_uv_tool(UvTool::Unwrap);
    harness.run_steps(5);
    let w = &harness.state().workbench;
    assert!(!w.long_work.busy() && !w.document.is_protected());
    assert!(*w.document.scene() == before);
    assert!(note(&harness).contains("Couldn't do Unwrap"));
    bench(&mut harness).long_work.first.fault = false;
    bench(&mut harness).run_uv_tool(UvTool::Unwrap);
    assert_eq!(edits(&harness, ball), 1, "it can be tried again");
}

#[test]
fn a_project_is_saved_as_it_is_while_a_command_runs() {
    let (mut harness, ball, _, gate) = unwrapping_the_ball();
    let save = WorkbenchAction::Save {
        path: Some("a.avtl".into()),
    };
    let mut actions = vec![save.clone()];
    bench(&mut harness).hold_for_paint(&mut actions);
    assert_eq!(actions, [save], "nothing of the work is in it yet");
    let revision = harness.state().workbench.document.revision();
    bench(&mut harness).saved_at("a.avtl".into(), revision, None);
    assert!(!harness.state().workbench.has_unsaved_changes());
    let_go(&mut harness, &gate);
    assert_eq!(edits(&harness, ball), 1);
    assert!(harness.state().workbench.has_unsaved_changes());
}

#[test]
fn another_project_ends_the_work() {
    let (mut harness, _, _, gate) = unwrapping_the_ball();
    let mut other = Document::new();
    let object = ObjectKind::Primitive(PrimitiveKind::Sphere.standard());
    other.execute(Command::Create(object)).unwrap();
    let id = other.selection()[0];
    bench(&mut harness).replace_document(other);
    assert!(!harness.state().workbench.long_work.busy());
    gate.store(true, Relaxed);
    harness.run_steps(20);
    assert_eq!(edits(&harness, id), 0, "nothing lands on it");
    let command = unwrap_all(&harness, id);
    bench(&mut harness).document.execute(command).unwrap();
}

#[test]
fn a_script_waits_for_the_work() {
    let (mut harness, _, _, gate) = unwrapping_the_ball();
    let file = script::ScriptFile {
        name: "a.lua".into(),
        text: "print('hello')".into(),
    };
    bench(&mut harness).run_script(file);
    assert!(note(&harness).contains("Unwrap is still being worked out"));
    assert!(!harness.state().workbench.document.is_held());
    let_go(&mut harness, &gate);
}

// ---------------------------------------------------------- paint ---

pub(super) fn set(harness: &H) -> Arc<paint::TextureSet> {
    let scene = harness.state().workbench.document.scene();
    Arc::clone(scene.paint().set("Default").unwrap())
}

/// The painted cube, 128 px across, every texel its own colour, and a
/// ball without paint.
pub(super) fn painted_cube() -> (H, ObjectId, ObjectId) {
    let mut harness = painting_the_cube();
    let cube = harness.state().workbench.document.scene().walk()[0].0;
    let doc = &mut bench(&mut harness).document;
    let mut texture = doc.scene().texture();
    texture.size = 128;
    doc.execute(Command::SetTexture(texture)).unwrap();
    let mut image = paint::Image::new(128).unwrap();
    for y in 0..128 {
        for x in 0..128 {
            image.set_pixel(x, y, [x as u8 * 2, y as u8 * 2, 90, 255]);
        }
    }
    let mut painted = paint::TextureSet::new(128).unwrap();
    painted.layers.push(paint::Layer::paint("Paint", image));
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(painted),
    })
    .unwrap();
    let object = ObjectKind::Primitive(PrimitiveKind::Sphere.standard());
    doc.execute(Command::Create(object)).unwrap();
    let ball = doc.selection()[0];
    doc.execute(Command::SetMaterials {
        id: ball,
        materials: vec![scene::Material {
            name: "Other".into(),
            ..scene::Material::standard()
        }],
    })
    .unwrap();
    bench(&mut harness).mode = Mode::Model;
    harness.run_steps(6);
    (harness, cube, ball)
}

/// Moves the cube's UVs, as a recorded edit.
fn move_uvs(harness: &mut H, cube: ObjectId, by: f32) -> Result<(), SceneError> {
    let mesh = harness.state().workbench.document.scene().evaluated(cube);
    let faces = mesh.unwrap().mesh.faces().map(|(f, _)| f).collect();
    let done = bench(harness).document.execute(Command::Record {
        id: cube,
        operation: Operation::TransformUvs {
            faces,
            points: Vec::new(),
            transform: glam::Affine2::from_translation(glam::Vec2::new(by, 0.0)),
            anchors: None,
        },
    });
    harness.step();
    done
}

/// The painted cube with its UVs just moved, the paint still to follow;
/// what the paint is before and what it is to become.
fn paint_behind() -> (
    H,
    ObjectId,
    ObjectId,
    Arc<AtomicBool>,
    [Arc<paint::TextureSet>; 2],
) {
    let (mut harness, cube, ball) = painted_cube();
    let before = set(&harness);
    move_uvs(&mut harness, cube, 0.1).unwrap();
    harness.run_steps(3);
    let after = set(&harness);
    assert!(before != after, "it followed at once");
    undo(&mut harness);
    assert!(Arc::ptr_eq(&set(&harness), &before));
    let gate = at_the_gate(&mut harness);
    move_uvs(&mut harness, cube, 0.1).unwrap();
    harness.step();
    let w = &harness.state().workbench;
    assert!(w.paint_is_behind());
    assert!(Arc::ptr_eq(&set(&harness), &before), "not moved yet");
    (harness, cube, ball, gate, [before, after])
}

#[test]
fn paint_lands_in_the_step_it_follows_whatever_was_done_since() {
    let (mut harness, cube, ball, gate, [before, after]) = paint_behind();
    let steps = harness.state().workbench.document.undo_steps();
    let command = unwrap_all(&harness, ball);
    bench(&mut harness).document.execute(command).unwrap();
    harness.step();
    let_go(&mut harness, &gate);
    assert!(set(&harness) == after, "texel for texel");
    assert!(note(&harness).contains("The paint moved"));
    let doc = &harness.state().workbench.document;
    assert_eq!(doc.undo_steps(), steps + 1);
    // The ball's step goes first and leaves the paint; the cube's takes
    // the paint with it. Redo brings them back the same way.
    undo(&mut harness);
    assert_eq!(edits(&harness, ball), 0);
    assert!(set(&harness) == after);
    undo(&mut harness);
    assert_eq!(edits(&harness, cube), 0);
    assert!(Arc::ptr_eq(&set(&harness), &before));
    redo(&mut harness);
    assert_eq!(edits(&harness, cube), 1);
    assert!(set(&harness) == after);
    redo(&mut harness);
    assert_eq!(edits(&harness, ball), 1);
    assert!(!harness.state().workbench.long_work.busy());
}

#[test]
fn the_painted_shape_and_its_paint_wait() {
    let (mut harness, cube, _, gate, [before, after]) = paint_behind();
    let refused = move_uvs(&mut harness, cube, 0.1).unwrap_err();
    assert!(refused.to_string().contains("still being worked out"));
    let doc = &mut bench(&mut harness).document;
    assert!(doc.execute(Command::Delete(vec![cube])).is_err());
    let mut painted = (*before).clone();
    painted.layers[0].opacity = 0.5;
    let paint_it = Command::SetTextureSet {
        material: "Default".into(),
        set: Some(painted),
    };
    assert!(doc.execute(paint_it).is_err());
    // It can be moved and renamed.
    let mut transform = doc.scene().object(cube).unwrap().transform;
    transform.position.x = 30.0;
    doc.execute(Command::SetTransforms(vec![(cube, transform)]))
        .unwrap();
    let_go(&mut harness, &gate);
    assert!(set(&harness) == after);
    move_uvs(&mut harness, cube, 0.1).expect("free again");
    until(&mut harness, "that is followed too", |w| {
        !w.paint_is_behind() && w.document.scene().paint().set("Default") != Some(&after)
    });
}

#[test]
fn undoing_the_change_ends_its_paint_and_redoing_it_starts_it_again() {
    let (mut harness, cube, _, gate, [before, after]) = paint_behind();
    undo(&mut harness);
    let w = &harness.state().workbench;
    assert!(!w.long_work.busy() && !w.document.is_protected());
    assert_eq!(edits(&harness, cube), 0);
    harness.run_steps(5);
    assert!(Arc::ptr_eq(&set(&harness), &before));
    redo(&mut harness);
    assert!(harness.state().workbench.paint_is_behind(), "again");
    let_go(&mut harness, &gate);
    assert!(set(&harness) == after);
    undo(&mut harness);
    assert!(Arc::ptr_eq(&set(&harness), &before));
}

#[test]
fn selecting_something_doesnt_come_between_a_change_and_its_paint() {
    let (mut harness, cube, _, gate, [before, after]) = paint_behind();
    bench(&mut harness).document.clear_selection();
    harness.step();
    undo(&mut harness);
    assert!(harness.state().workbench.paint_is_behind(), "still at it");
    let_go(&mut harness, &gate);
    assert!(set(&harness) == after);
    // Work that starts after a selection belongs to the change too.
    undo(&mut harness);
    assert!(Arc::ptr_eq(&set(&harness), &before));
    let mesh = harness.state().workbench.document.scene().evaluated(cube);
    let faces = mesh.unwrap().mesh.faces().map(|(f, _)| f).collect();
    let doc = &mut bench(&mut harness).document;
    doc.execute(Command::Record {
        id: cube,
        operation: Operation::TransformUvs {
            faces,
            points: Vec::new(),
            transform: glam::Affine2::from_translation(glam::Vec2::new(0.1, 0.0)),
            anchors: None,
        },
    })
    .unwrap();
    doc.clear_selection();
    harness.step();
    let_go(&mut harness, &gate);
    assert!(set(&harness) == after);
    undo(&mut harness);
    assert!(set(&harness) == after, "only the selection is undone");
    undo(&mut harness);
    assert!(Arc::ptr_eq(&set(&harness), &before));
}

#[test]
fn paint_waits_for_a_script_and_then_follows() {
    let (mut harness, cube, _) = painted_cube();
    let before = set(&harness);
    move_uvs(&mut harness, cube, 0.1).unwrap();
    harness.run_steps(3);
    undo(&mut harness);
    let mesh = harness.state().workbench.document.scene().evaluated(cube);
    let faces = mesh.unwrap().mesh.faces().map(|(f, _)| f).collect();
    let doc = &mut bench(&mut harness).document;
    doc.execute(Command::Record {
        id: cube,
        operation: Operation::TransformUvs {
            faces,
            points: Vec::new(),
            transform: glam::Affine2::from_translation(glam::Vec2::new(0.1, 0.0)),
            anchors: None,
        },
    })
    .unwrap();
    doc.hold();
    harness.run_steps(3);
    assert!(Arc::ptr_eq(&set(&harness), &before));
    bench(&mut harness).document.release();
    harness.run_steps(3);
    assert!(set(&harness) != before, "it followed");
}

#[test]
fn stopping_leaves_the_paint_and_the_change() {
    let (mut harness, cube, _, gate, [before, _]) = paint_behind();
    std::thread::sleep(Duration::from_millis(300));
    harness.step();
    harness.get_by_label("Moving the paint with its polygons…");
    harness.get_by_label("Stop").click();
    harness.step();
    assert!(!harness.state().workbench.long_work.busy());
    gate.store(true, Relaxed);
    harness.run_steps(10);
    assert!(Arc::ptr_eq(&set(&harness), &before), "and stays so");
    assert_eq!(edits(&harness, cube), 1);
    assert!(note(&harness).contains("Stopped"));
    // The next change is followed from there.
    move_uvs(&mut harness, cube, 0.1).unwrap();
    until(&mut harness, "the next is followed", |w| {
        !w.paint_is_behind() && w.document.scene().paint().set("Default") != Some(&before)
    });
}

#[test]
fn a_fault_leaves_the_paint_and_isnt_tried_every_frame() {
    let (mut harness, cube, _) = painted_cube();
    let before = set(&harness);
    bench(&mut harness).long_work.first.fault = true;
    move_uvs(&mut harness, cube, 0.1).unwrap();
    harness.step();
    assert!(note(&harness).contains("Couldn't move the paint"));
    bench(&mut harness).note = None;
    harness.run_steps(10);
    assert_eq!(harness.state().workbench.note, None, "not again");
    assert!(Arc::ptr_eq(&set(&harness), &before));
    assert!(!harness.state().workbench.document.is_protected());
}

#[test]
fn saves_wait_until_the_paint_belongs_to_its_shape() {
    let (mut harness, _, _, gate, [_, after]) = paint_behind();
    let save = WorkbenchAction::Save {
        path: Some("a.avtl".into()),
    };
    bench(&mut harness).queued.push(save.clone());
    harness.step();
    harness.step();
    assert!(!harness.state().actions.contains(&save), "it waits");
    assert!(note(&harness).contains("starts by itself"));
    // A backup copy due now isn't made either.
    bench(&mut harness).autosaver.settings.minutes = 1;
    let start = harness.ctx.input(|i| i.time);
    while harness.ctx.input(|i| i.time) < start + 70.0 {
        harness.step();
    }
    let copies = |harness: &H| {
        let is = |a: &&WorkbenchAction| matches!(a, WorkbenchAction::Autosave { .. });
        harness.state().actions.iter().filter(is).count()
    };
    assert_eq!(copies(&harness), 0);
    let_go(&mut harness, &gate);
    assert!(set(&harness) == after);
    let saves = harness.state().actions.iter().filter(|a| **a == save);
    assert_eq!(saves.count(), 1, "once, by itself");
    harness.run_steps(3);
    assert_eq!(copies(&harness), 1, "and the backup copy");
}

#[test]
fn a_second_texture_size_waits_for_the_first() {
    let (mut harness, _, _) = painted_cube();
    let start = set(&harness);
    let size = |harness: &mut H, size: u32| {
        let doc = &mut bench(harness).document;
        let mut texture = doc.scene().texture();
        texture.size = size;
        doc.execute(Command::SetTexture(texture)).unwrap();
        harness.step();
        harness.step();
    };
    let gate = at_the_gate(&mut harness);
    size(&mut harness, 256);
    assert!(harness.state().workbench.paint_is_behind());
    size(&mut harness, 64);
    gate.store(true, Relaxed);
    until(&mut harness, "both are done", |w| {
        !w.paint_is_behind()
            && w.document
                .scene()
                .paint()
                .set("Default")
                .is_some_and(|s| s.size == 64)
    });
    harness.run_steps(3);
    // Each in its own step.
    undo(&mut harness);
    assert_eq!(set(&harness).size, 256);
    undo(&mut harness);
    assert!(Arc::ptr_eq(&set(&harness), &start));
}

#[test]
fn another_project_ends_the_paints_work() {
    let (mut harness, _, _, gate, _) = paint_behind();
    bench(&mut harness).replace_document(Document::new());
    gate.store(true, Relaxed);
    harness.run_steps(20);
    let w = &harness.state().workbench;
    assert!(!w.long_work.busy() && !w.document.is_protected());
    assert_eq!(w.document.scene().paint().sets().count(), 0);
}

#[test]
fn a_tab_with_work_under_way_doesnt_sleep() {
    let (mut harness, _, _, gate) = unwrapping_the_ball();
    let awake = |harness: &H| harness.state().workbench.stays_awake();
    assert_eq!(awake(&harness), Some(super::sleeping::StaysAwake::LongWork));
    let_go(&mut harness, &gate);
    assert_eq!(awake(&harness), None);
}

#[test]
fn where_a_file_goes_is_asked_at_once_and_only_the_writing_waits() {
    let (mut harness, _, _, gate, _) = paint_behind();
    let ask = WorkbenchAction::Save { path: None };
    let write = WorkbenchAction::Save {
        path: Some("a.avtl".into()),
    };
    bench(&mut harness).queued.push(ask.clone());
    harness.step();
    assert!(
        harness.state().actions.contains(&ask),
        "asked now, not later"
    );
    // The name chosen, the app hands it back, and it waits its turn.
    bench(&mut harness).go_on_with(write.clone());
    harness.step();
    harness.step();
    assert!(!harness.state().actions.contains(&write));
    let_go(&mut harness, &gate);
    harness.run_steps(3);
    assert!(harness.state().actions.contains(&write));
}
