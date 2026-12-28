//! Textures that tile (decision 0357): a setting of the material; strokes in
//! the UV Editor go on from one side to the other, and the paint stays where
//! it is when UVs move over it.

use super::brushing_tests::{painted_pixels, stroke};
use super::heavy_check::H;
use super::paint_layers_tests::{press, set};
use super::uv_brushing_tests::{on_editor, painting_in_the_editor};
use crate::attributes::{PaintTool, ShapeKind};
use crate::paint_layers::TILING_LABEL;
use egui::{Key, Modifiers, PointerButton};
use glam::Vec2;

/// The UV Editor with the cube's texture made to tile.
fn tiling() -> H {
    let mut harness = painting_in_the_editor();
    let mut set = paint::TextureSet::new(256).unwrap();
    set.repeats = true;
    let doc = harness.state_mut().workbench.document_mut();
    let mut texture = doc.scene().texture();
    texture.size = 256;
    doc.execute(scene::Command::SetTexture(texture)).unwrap();
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    harness.run();
    harness.run();
    harness
}

fn across(harness: &mut H, from: Vec2, to: Vec2) {
    let (from, to) = (on_editor(harness, from), on_editor(harness, to));
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

/// Whether the last layer is painted at `uv`.
fn paint_at(harness: &H, uv: Vec2) -> bool {
    let set = set(harness);
    let image = set.layers.last().unwrap().image().unwrap();
    let n = image.size() as f32;
    let at = |v: f32| ((v * n) as u32).min(image.size() - 1);
    image.pixel(at(uv.x), at(1.0 - uv.y))[3] > 0
}

#[test]
fn a_stroke_over_an_edge_comes_in_on_the_other_side() {
    let mut harness = tiling();
    across(&mut harness, Vec2::new(0.9, 0.3), Vec2::new(1.15, 0.3));
    for (u, there) in [(0.95, true), (0.05, true), (0.1, true), (0.5, false)] {
        assert_eq!(paint_at(&harness, Vec2::new(u, 0.3)), there, "{u}");
    }
    let stroke = &set(&harness).layers[0].strokes[0];
    assert!(stroke.repeats);
    // The rows at the left edge and the right carry on from each other.
    let image = set(&harness).layers[0].image().unwrap().clone();
    let last = image.size() - 1;
    let covered = |x: u32| (0..=last).filter(|y| image.pixel(x, *y)[3] > 0).count();
    assert!(covered(0) > 3 && covered(0).abs_diff(covered(last)) <= 1);
    // One step.
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert!(set(&harness).layers.is_empty());
}

#[test]
fn it_paints_where_no_piece_lies_and_begins_in_a_copy() {
    let mut harness = tiling();
    // Begun in the copy on the left, on the far side of the square.
    across(&mut harness, Vec2::new(-0.3, 0.02), Vec2::new(-0.25, 0.02));
    assert!(paint_at(&harness, Vec2::new(0.7, 0.02)));
    // A texture that doesn't tile takes none of that.
    let mut plain = painting_in_the_editor();
    across(&mut plain, Vec2::new(-0.1, 0.02), Vec2::new(-0.08, 0.02));
    assert_eq!(painted_pixels(&plain), 0);
}

#[test]
fn the_bucket_and_shapes_take_all_of_the_square() {
    let mut harness = tiling();
    harness.key_press(Key::Num8);
    harness.run();
    across(&mut harness, Vec2::splat(0.5), Vec2::splat(0.5));
    assert_eq!(painted_pixels(&harness), 256 * 256);
    harness.state_mut().workbench.document_mut().undo().unwrap();
    // A rectangle over the corner shows at all four.
    let brush = &mut harness.state_mut().workbench.attributes.brush;
    brush.tool = PaintTool::Shapes;
    brush.shape.kind = ShapeKind::Rectangle;
    harness.run();
    across(&mut harness, Vec2::splat(0.9), Vec2::splat(1.1));
    harness.key_press(Key::Enter);
    harness.run();
    for at in [(0.05, 0.05), (0.95, 0.05), (0.05, 0.95), (0.95, 0.95)] {
        assert!(paint_at(&harness, Vec2::from(at)), "{at:?}");
    }
    assert!(!paint_at(&harness, Vec2::splat(0.5)));
}

#[test]
fn a_bigger_texture_paints_it_again_crisp() {
    let mut harness = tiling();
    across(&mut harness, Vec2::new(0.9, 0.3), Vec2::new(1.15, 0.3));
    let before = set(&harness).layers[0].clone();
    let surface = super::uv_brushing_tests::cube_surface(&harness);
    let shape = paint::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let again = paint::resize::repaint(&before.strokes, 256, &shape).unwrap();
    assert_eq!(&again, before.image().unwrap(), "the same at its own size");
    let big = paint::resize::repaint(&before.strokes, 512, &shape).unwrap();
    for u in [10u32, 500] {
        assert!(big.pixel(u, 358)[3] > 0, "{u}");
    }
}

#[test]
fn scaling_uvs_leaves_the_paint_where_it_is() {
    let mut harness = tiling();
    across(&mut harness, Vec2::new(0.9, 0.3), Vec2::new(1.15, 0.3));
    let before = set(&harness).layers[0].image().unwrap().clone();
    let bench = &mut harness.state_mut().workbench;
    let id = bench.document().selection()[0];
    let mesh = bench.document().scene().evaluated(id).unwrap().mesh;
    let operation = scene::Operation::TransformUvs {
        faces: mesh.faces().map(|(f, _)| f).collect(),
        points: Vec::new(),
        transform: glam::Affine2::from_scale(Vec2::splat(4.0)),
        anchors: None,
    };
    let command = scene::Command::Record { id, operation };
    bench.document_mut().execute(command).unwrap();
    harness.run_steps(6);
    assert_eq!(set(&harness).layers[0].image().unwrap(), &before);
}

#[test]
fn the_materials_switch_is_one_step_and_shows_three_by_three() {
    let mut harness = super::paint_layers_tests::painting_the_cube();
    press(&mut harness, TILING_LABEL);
    assert!(set(&harness).repeats);
    let label = harness.state().workbench.document().undo_label();
    assert_eq!(label, Some("Make the texture tile"));
    assert!(harness.state().workbench.uv_editor.shows_copies());
    let editor = &harness.state().workbench.uv_editor;
    let (rect, corner) = (editor.drawn(), editor.screen_of(Vec2::splat(-0.25)));
    assert!(
        rect.unwrap().contains(corner.unwrap()),
        "more than the square shows"
    );
    press(&mut harness, TILING_LABEL);
    assert!(!harness.state().workbench.uv_editor.shows_copies());
    let sets = harness.state().workbench.document().scene().paint();
    assert!(sets.set("Default").is_none(), "nothing left behind");
}
