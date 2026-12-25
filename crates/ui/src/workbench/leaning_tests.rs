//! Tests for saying so when a group changes the look of a shape taken out
//! of it, put into it, or left in it.

use super::tests::empty;
use crate::objects::DocRequest;
use glam::Vec3;
use scene::{ApplyParts, Command, ObjectId, ObjectKind, PrimitiveKind, Transform};

type H = egui_kittest::Harness<'static, super::tests::State>;

/// A cube turned by `turn` degrees in a group at `at`: the window, the
/// group and the cube.
fn grouped(turn: f32, at: Transform) -> (H, ObjectId, ObjectId) {
    let mut harness = empty();
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let cube = doc.selection()[0];
    let mut turned = doc.scene().object(cube).unwrap().transform;
    turned.rotation = Vec3::new(turn.to_radians(), 0.0, 0.0);
    doc.execute(Command::SetTransforms(vec![(cube, turned)]))
        .unwrap();
    doc.execute(Command::Group(vec![cube])).unwrap();
    let group = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(group, at)]))
        .unwrap();
    harness.run();
    (harness, group, cube)
}

fn stretched() -> Transform {
    Transform {
        position: Vec3::new(30.0, 0.0, 0.0),
        rotation: Vec3::new(0.4, 0.0, 0.0),
        scale: Vec3::new(2.0, 1.0, 1.0),
    }
}

fn run(harness: &mut H, command: Command) -> Option<String> {
    let wb = &mut harness.state_mut().workbench;
    wb.carry_out(vec![DocRequest::Run(command)]);
    wb.note().map(str::to_string)
}

/// The cube's points in the world.
fn points(harness: &H, cube: ObjectId) -> Vec<Vec3> {
    let scene = harness.state().workbench.document().scene();
    let mesh = scene.evaluated(cube).unwrap().mesh;
    let place = scene.shape_matrix(cube);
    mesh.vertices()
        .map(|(_, p)| place.transform_point3(p))
        .collect()
}

fn apart(a: &[Vec3], b: &[Vec3]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max)
}

/// The two ways out of the group.
fn out(group: ObjectId, cube: ObjectId) -> [Command; 2] {
    [
        Command::Ungroup(vec![group]),
        Command::Move {
            ids: vec![cube],
            parent: None,
            index: 0,
        },
    ]
}

fn apply(id: ObjectId, parts: ApplyParts) -> Command {
    Command::ApplyTransforms {
        ids: vec![id],
        parts,
    }
}

#[test]
fn leaving_or_joining_a_group_keeps_the_place_without_a_word() {
    let moved = Transform {
        position: Vec3::new(100.0, 0.0, 0.0),
        rotation: Vec3::new(1.2, 0.0, 0.7),
        scale: Vec3::splat(3.0),
    };
    for (turn, at) in [(30.0, moved), (0.0, stretched()), (90.0, stretched())] {
        for which in 0..2 {
            let (mut harness, group, cube) = grouped(turn, at);
            let was = points(&harness, cube);
            let leave = out(group, cube)[which].clone();
            assert_eq!(run(&mut harness, leave), None);
            assert!(apart(&was, &points(&harness, cube)) < 0.01);
        }
        // And back in.
        let (mut harness, group, cube) = grouped(turn, at);
        let was = points(&harness, cube);
        for parent in [None, Some(group)] {
            let step = Command::Move {
                ids: vec![cube],
                parent,
                index: 0,
            };
            assert_eq!(run(&mut harness, step), None);
            assert!(apart(&was, &points(&harness, cube)) < 0.01);
        }
    }
}

#[test]
fn a_shape_that_leans_is_put_as_near_as_can_be_and_that_is_said() {
    for which in 0..2 {
        let (mut harness, group, cube) = grouped(30.0, stretched());
        let was = points(&harness, cube);
        let leave = out(group, cube)[which].clone();
        let note = run(&mut harness, leave.clone()).expect("a note");
        assert!(note.starts_with("Cube: as near as can be"), "{note}");
        let off = apart(&was, &points(&harness, cube));
        assert!(off > 1.0 && off < 40.0, "{off}");
        // What the note tells to do does keep the look.
        harness.state_mut().workbench.document_mut().undo().unwrap();
        for step in [
            apply(cube, ApplyParts::ROTATION_AND_SCALE),
            apply(group, ApplyParts::ALL),
            leave,
        ] {
            assert_eq!(run(&mut harness, step.clone()), None, "{step:?}");
            assert!(apart(&was, &points(&harness, cube)) < 0.01, "{step:?}");
        }
    }
}

#[test]
fn applying_a_stretched_group_says_when_a_shape_in_it_stops_leaning() {
    let (mut harness, group, _) = grouped(30.0, stretched());
    let note = run(&mut harness, apply(group, ApplyParts::ALL)).expect("a note");
    assert!(note.starts_with("Cube: another shape now"), "{note}");
    // One that doesn't lean is as it was, and nothing is said.
    for turn in [0.0, 90.0] {
        let (mut harness, group, cube) = grouped(turn, stretched());
        let was = points(&harness, cube);
        assert_eq!(run(&mut harness, apply(group, ApplyParts::ALL)), None);
        assert!(apart(&was, &points(&harness, cube)) < 0.01);
    }
}

#[test]
fn a_group_that_changes_nothing_says_nothing() {
    let (mut harness, group, cube) = grouped(30.0, Transform::default());
    assert_eq!(run(&mut harness, Command::Ungroup(vec![group])), None);
    assert_eq!(run(&mut harness, Command::Group(vec![cube])), None);
    assert_eq!(
        run(
            &mut harness,
            Command::Rename {
                id: cube,
                name: "Box".into()
            }
        ),
        None
    );
}
