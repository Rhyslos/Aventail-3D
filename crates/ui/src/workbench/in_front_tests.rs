//! Another object standing in front blocks the brush (decision 0336).

use super::brushing_tests::{on_screen, stroke};
use super::paint_layers_tests::painting_the_cube;
use super::tests::{State, camera};
use super::*;
use egui::{Modifiers, PointerButton};
use glam::Vec3;
use scene::ObjectId;
use std::sync::Arc;

type H = egui_kittest::Harness<'static, State>;

/// The middle of the cube's front, which a small block hides.
const HIDDEN: Vec3 = Vec3::new(0.0, -50.0, 50.0);

/// The cube to paint, and a block of 20 cm a little in front of the middle
/// of its front, seen from the camera; `change` makes the block another
/// thing.
fn behind_a_block(change: impl FnOnce(&mut scene::Object)) -> (H, ObjectId) {
    let mut harness = painting_the_cube();
    let eye = camera(&harness).position;
    let block = mesh::CubeParams {
        size: Vec3::splat(20.0),
        ..Default::default()
    };
    let mut block = scene::Object::new(ObjectKind::Primitive(scene::Primitive::Cube(block)));
    block.name = "Block".into();
    block.transform.position = HIDDEN + (eye - HIDDEN).normalize() * 40.0 - Vec3::Z * 10.0;
    // A material of its own, so that no texture is copied for it.
    block.materials = vec![scene::Material {
        name: "Block".into(),
        ..scene::Material::standard()
    }];
    change(&mut block);
    let doc = harness.state_mut().workbench.document_mut();
    let cube = doc.scene().walk()[0].0;
    doc.execute(Command::InsertMany(vec![block])).unwrap();
    doc.set_selection([cube]);
    let brush = &mut harness.state_mut().workbench.attributes.brush.brush;
    (brush.radius, brush.hardness) = (6.0, 1.0);
    harness.run();
    (harness, cube)
}

/// A stroke across the cube's front, past the block.
fn across(harness: &mut H) {
    let a = on_screen(harness, Vec3::new(-40.0, -50.0, 50.0));
    let b = on_screen(harness, Vec3::new(40.0, -50.0, 50.0));
    stroke(harness, a, b, Modifiers::NONE, PointerButton::Primary);
}

/// How much paint lies on the hidden spot, beside the block and in all,
/// and how many dabs were laid within 8 cm of the hidden spot.
fn paint(harness: &H, cube: ObjectId) -> (u8, u8, usize) {
    let doc = harness.state().workbench.document();
    let surface = paint::PaintSurface::of(&doc.scene().evaluated(cube).unwrap().mesh);
    let Some(set) = doc.scene().paint().set("Default") else {
        return (0, 0, 0);
    };
    let layer = set.layers.last().unwrap();
    let image = layer.image().unwrap();
    let at = |p: Vec3| {
        let (t, w) = surface.closest(p, &[0]).unwrap();
        let uvs = surface.triangles()[t].uvs;
        let uv = uvs[0] * w[0] + uvs[1] * w[1] + uvs[2] * w[2];
        let size = image.size() as f32;
        image.pixel((uv.x * size) as u32, ((1.0 - uv.y) * size) as u32)[3]
    };
    let dabs = layer.strokes.iter().flat_map(|s| &s.dabs);
    let near = dabs.filter(|d| d.at.distance(HIDDEN) < 8.0).count();
    (at(HIDDEN), at(Vec3::new(-32.0, -50.0, 50.0)), near)
}

#[test]
fn a_stroke_goes_behind_what_stands_in_front() {
    // The painter's review (R13): 12 of a stroke's 59 dabs were laid behind
    // the block.
    for alignment in [paint::Alignment::Wrap, paint::Alignment::Camera] {
        let (mut harness, cube) = behind_a_block(|_| {});
        harness
            .state_mut()
            .workbench
            .attributes
            .brush
            .brush
            .alignment = alignment;
        across(&mut harness);
        assert_eq!(paint(&harness, cube), (0, 255, 0), "{alignment:?}");
        // And again from the same place, with what was seen kept.
        across(&mut harness);
        assert_eq!(paint(&harness, cube).0, 0);
    }
}

#[test]
fn a_block_without_uvs_is_in_the_way_too() {
    let (mut harness, cube) = behind_a_block(|block| {
        let ObjectKind::Primitive(shape) = &block.kind else {
            return;
        };
        let mut mesh = shape.mesh();
        mesh.remove_attribute(mesh::attributes::UV);
        block.kind = ObjectKind::Mesh(Arc::new(mesh));
    });
    across(&mut harness);
    assert_eq!(paint(&harness, cube), (0, 255, 0));
    // A press on it says why nothing is painted there.
    let at = on_screen(&harness, HIDDEN);
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert_eq!(paint(&harness, cube).0, 0);
    let note = harness.state().workbench.note.clone().unwrap_or_default();
    assert!(note.starts_with("Block has no UVs yet"), "{note}");
}

#[test]
fn hidden_objects_wires_and_paint_through_let_the_brush_by() {
    let (mut harness, cube) = behind_a_block(|block| block.visible = false);
    across(&mut harness);
    let (hidden, beside, dabs) = paint(&harness, cube);
    assert!(hidden == 255 && beside == 255 && dabs > 0, "a hidden block");
    let (mut harness, cube) = behind_a_block(|_| {});
    harness.state_mut().workbench.viewport.options_mut().shading =
        crate::viewport::Shading::Wireframe;
    harness.run();
    across(&mut harness);
    assert_eq!(paint(&harness, cube).0, 255, "drawn as wires");
    let (mut harness, cube) = behind_a_block(|_| {});
    harness.state_mut().workbench.attributes.brush.brush.through = true;
    across(&mut harness);
    assert_eq!(paint(&harness, cube).0, 255, "Paint through");
}
