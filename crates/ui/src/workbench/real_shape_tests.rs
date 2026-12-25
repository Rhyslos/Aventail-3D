//! What belongs to a shape goes by the real shape, not by what is drawn
//! (the December 2026 review): hiding painted polygons, previewing a
//! level of detail or a heavy modifier still being worked out never
//! touches the paint, and graph fills have no holes where polygons are
//! hidden.

use super::brushing_tests::stroke;
use super::modelling_tests::{cube, on_screen, shape};
use super::paint_graph_tests::{add_graph_fill, moss_on_top, top_fill, wait, with_graph};
use super::paint_layers_tests::{painting_the_cube, set};
use super::showing::Hiding;
use crate::palette::Mode;
use egui::{Modifiers, PointerButton};
use glam::Vec3;
use scene::{Command, Element, ElementSelection, Operation};

type H = egui_kittest::Harness<'static, super::tests::State>;

const FRONT: Vec3 = Vec3::new(1.0, -50.0, 51.0);
const RED: [u8; 4] = [255, 0, 0, 255];

fn execute(harness: &mut H, command: Command) {
    harness
        .state_mut()
        .workbench
        .document_mut()
        .execute(command)
        .unwrap();
    settle(harness);
}

/// Runs frames until nothing is worked out in the background.
fn settle(harness: &mut H) {
    let start = std::time::Instant::now();
    loop {
        harness.step();
        harness.step();
        if !harness.state().workbench.drawing.busy() {
            break;
        }
        assert!(start.elapsed().as_secs() < 60, "never settled");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // (Not `run`: a layer still being made keeps asking for frames.)
    for _ in 0..4 {
        harness.step();
    }
}

/// A change that leaves the shape alone: the cube a hair higher.
fn nudge(harness: &mut H) {
    let id = cube(harness);
    let doc = harness.state().workbench.document();
    let mut transform = doc.scene().object(id).unwrap().transform;
    transform.position.z += 0.001;
    execute(harness, Command::SetTransforms(vec![(id, transform)]));
}

/// A red dab on the cube's front.
fn paint_the_front(harness: &mut H) {
    let brush = &mut harness.state_mut().workbench.attributes.brush.brush;
    brush.radius = 15.0;
    brush.color = RED;
    let at = on_screen(harness, FRONT);
    stroke(harness, at, at, Modifiers::NONE, PointerButton::Primary);
    settle(harness);
}

/// The paint where the cube's own surface nearest `at` lies.
fn colour_at(harness: &H, at: Vec3) -> [u8; 4] {
    let mesh = shape(harness);
    let surface = paint::PaintSurface::of(&mesh);
    let (i, w) = surface.closest(at, &[0]).unwrap();
    let uvs = surface.triangles()[i].uvs;
    let uv = uvs[0] * w[0] + uvs[1] * w[1] + uvs[2] * w[2];
    let set = set(harness);
    let size = set.size as f32;
    paint::composite::pixel_at(&set, (uv.x * size) as u32, ((1.0 - uv.y) * size) as u32)
}

/// Hides the cube's front, as Shift + H does in the Polygons mode.
fn hide_the_front(harness: &mut H) {
    let id = cube(harness);
    let mesh = shape(harness);
    let front = mesh
        .faces()
        .map(|(f, _)| f)
        .find(|f| mesh.face_normal(*f).y < -0.9)
        .unwrap();
    let workbench = &mut harness.state_mut().workbench;
    workbench.document_mut().select_elements(
        [(id, ElementSelection::of([Element::Polygon(front)]))],
        "Select",
        None,
    );
    workbench.mode = Mode::Polygons;
    harness.step();
    harness.state_mut().workbench.hide(Hiding::Selection);
    harness.step();
    assert!(!harness.state().workbench.hidden.faces.is_empty());
}

#[test]
fn hiding_painted_polygons_and_showing_them_again_keeps_their_paint() {
    let mut harness = painting_the_cube();
    paint_the_front(&mut harness);
    let painted = set(&harness);
    assert_eq!(colour_at(&harness, FRONT), RED);
    hide_the_front(&mut harness);
    nudge(&mut harness);
    assert!(painted == set(&harness), "hidden");
    harness.state_mut().workbench.show_everything();
    harness.run();
    nudge(&mut harness);
    assert!(painted == set(&harness), "shown again");
    assert_eq!(colour_at(&harness, FRONT), RED);
}

#[test]
fn hidden_polygons_paint_follows_their_uvs_all_the_same() {
    let mut harness = painting_the_cube();
    paint_the_front(&mut harness);
    hide_the_front(&mut harness);
    let id = cube(&harness);
    let faces = shape(&harness).faces().map(|(f, _)| f).collect();
    let transform = glam::Affine2::from_scale(glam::Vec2::splat(0.5));
    execute(
        &mut harness,
        Command::Record {
            id,
            operation: Operation::TransformUvs {
                faces,
                points: Vec::new(),
                transform,
                anchors: None,
            },
        },
    );
    harness.state_mut().workbench.show_everything();
    harness.run();
    nudge(&mut harness);
    assert_eq!(colour_at(&harness, FRONT), RED);
}

#[test]
fn previewing_a_level_of_detail_leaves_the_paint_alone() {
    let mut harness = painting_the_cube();
    let id = cube(&harness);
    let mut primitive = scene::PrimitiveKind::Cube.standard();
    if let scene::Primitive::Cube(c) = &mut primitive {
        c.segments = [6; 3];
    }
    execute(
        &mut harness,
        Command::SetPrimitive {
            ids: vec![id],
            primitive,
        },
    );
    paint_the_front(&mut harness);
    let painted = set(&harness);
    for preview in [2, 0] {
        let lods = scene::Lods {
            on: true,
            preview,
            ..Default::default()
        };
        execute(
            &mut harness,
            Command::SetLods {
                ids: vec![id],
                lods,
            },
        );
        nudge(&mut harness);
        assert!(painted == set(&harness), "preview {preview}");
    }
}

#[test]
fn paint_waits_for_a_heavy_modifier_and_then_follows() {
    let mut harness = painting_the_cube();
    let id = cube(&harness);
    let mut primitive = scene::PrimitiveKind::Cube.standard();
    if let scene::Primitive::Cube(c) = &mut primitive {
        c.segments = [70; 3];
    }
    execute(
        &mut harness,
        Command::SetPrimitive {
            ids: vec![id],
            primitive,
        },
    );
    execute(
        &mut harness,
        Command::AddModifier {
            ids: vec![id],
            kind: scene::ModifierKind::Triangulate(Default::default()),
        },
    );
    paint_the_front(&mut harness);
    assert_eq!(colour_at(&harness, FRONT), RED);
    let steps = harness.state().workbench.document().undo_steps();
    let faces = shape(&harness).faces().map(|(f, _)| f).collect();
    let halved = Operation::TransformUvs {
        faces,
        points: Vec::new(),
        transform: glam::Affine2::from_scale(glam::Vec2::splat(0.5)),
        anchors: None,
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(Command::Record {
        id,
        operation: halved,
    })
    .unwrap();
    harness.step();
    assert!(
        harness.state().workbench.drawing.busy(),
        "worked out in the background, or this tests nothing"
    );
    settle(&mut harness);
    assert_eq!(colour_at(&harness, FRONT), RED);
    let doc = harness.state_mut().workbench.document_mut();
    assert_eq!(doc.undo_steps(), steps + 1, "in the change's own step");
    doc.undo().unwrap();
    settle(&mut harness);
    assert_eq!(colour_at(&harness, FRONT), RED);
    harness.state_mut().workbench.document_mut().redo().unwrap();
    settle(&mut harness);
    assert_eq!(colour_at(&harness, FRONT), RED);
}

#[test]
fn a_graph_fill_has_no_hole_where_polygons_are_hidden() {
    let (mut harness, id) = with_graph(moss_on_top());
    add_graph_fill(&mut harness, id);
    wait(&mut harness);
    let whole = set(&harness);
    assert_ne!(top_fill(&harness).made, 0);
    hide_the_front(&mut harness);
    wait(&mut harness);
    assert!(whole == set(&harness), "nothing is made again");
    // Made again for a reason of its own, it is whole too.
    let mut lower = whole.clone();
    let fill = lower.layers.last_mut().unwrap().graph.as_mut().unwrap();
    fill.made = 0;
    execute(
        &mut harness,
        Command::SetTextureSet {
            material: "Default".into(),
            set: Some(lower),
        },
    );
    wait(&mut harness);
    assert_eq!(
        set(&harness).layers.last().unwrap().image(),
        whole.layers.last().unwrap().image()
    );
}
