//! Decals on the model (decision 0353): laid, slid over the surface, sized,
//! turned, undone, painted beside, and made again when the shape changes.

use super::brushing_tests::{on_screen, painting, stroke};
use super::heavy_check::H;
use super::line_tests::note;
use crate::attributes::PictureFor;
use egui::{Key, Modifiers, PointerButton, Pos2};
use glam::{Vec2, Vec3};
use paint::{Decal, Image, TextureSet};
use std::sync::Arc;

fn red() -> fileio::image_file::ReadImage {
    fileio::image_file::ReadImage {
        width: 40,
        height: 20,
        rgba: [220, 20, 20, 255].repeat(40 * 20),
    }
}

/// The painter with a decal just laid on the cube's front.
fn with_a_decal() -> H {
    let mut harness = painting();
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = PictureFor::Decal;
    bench.set_stencil("Crest.png", &red());
    harness.run();
    harness.run();
    harness
}

fn set(harness: &H) -> Arc<TextureSet> {
    let doc = harness.state().workbench.document();
    Arc::clone(doc.scene().paint().set("Default").expect("a set"))
}

fn decal(harness: &H) -> Decal {
    let set = set(harness);
    set.layers[0].decal.clone().expect("a decal")
}

fn pixels(harness: &H) -> Image {
    set(harness).layers[0].image().unwrap().clone()
}

/// How many texels a layer covers.
fn count(image: &Image) -> usize {
    let n = image.size();
    (0..n * n)
        .filter(|i| image.pixel(i % n, i / n)[3] > 127)
        .count()
}

fn drag(harness: &mut H, from: Pos2, to: Pos2) {
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

fn press(harness: &mut H, key: Key) {
    harness.key_press(key);
    harness.run();
}

/// Where the decal's middle is on screen.
fn middle(harness: &H) -> Pos2 {
    on_screen(harness, decal(harness).at)
}

fn steps(harness: &H) -> usize {
    harness.state().workbench.document().undo_steps()
}

/// Its pixels are those its settings make.
fn is_made(harness: &H) {
    let surface = super::uv_brushing_tests::cube_surface(harness);
    let set = set(harness);
    let made = paint::decal_image(&decal(harness), &surface, &[0], set.size);
    assert_eq!(set.layers[0].image(), made.as_ref());
}

#[test]
fn a_decal_is_a_layer_laid_in_the_middle_of_the_view() {
    let mut harness = painting();
    let before = steps(&harness);
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = PictureFor::Decal;
    bench.set_stencil("Crest.png", &red());
    harness.run();
    harness.run();
    assert_eq!(steps(&harness), before + 1, "one step");
    let set = set(&harness);
    assert_eq!((set.layers.len(), &*set.layers[0].name), (1, "Crest"));
    let laid = decal(&harness);
    // As wide as it is high twice over, and upright.
    assert!((laid.half.x / laid.half.y - 2.0).abs() < 1e-3);
    // As it lies on the screen: its right is the view's.
    let right = on_screen(&harness, laid.at + laid.across) - middle(&harness);
    assert!(right.x > 0.0 && right.angle().abs() < 0.02, "{right:?}");
    is_made(&harness);
    assert!(count(&pixels(&harness)) > 50);
    // Its box is out, and nothing lies over the views.
    let bench = &harness.state().workbench;
    assert!(bench.viewport.sketch().is_some());
    assert!(bench.attributes.stencil_name.is_none());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    let doc = harness.state().workbench.document();
    assert!(doc.scene().paint().set("Default").is_none());
}

#[test]
fn it_slides_over_the_surface_in_one_step_and_shows_so_meanwhile() {
    let mut harness = with_a_decal();
    let (was, before) = (decal(&harness), steps(&harness));
    let old = pixels(&harness);
    let from = middle(&harness);
    let to = from + egui::vec2(30.0, 18.0);
    // Held half way: the views show it there, the project doesn't have it.
    harness.event(egui::Event::PointerMoved(from));
    harness.run();
    let button = |pressed, pos| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.event(button(true, from));
    harness.run();
    for part in [0.5, 1.0] {
        harness.event(egui::Event::PointerMoved(from + (to - from) * part));
        harness.run_steps(2);
    }
    let bench = &harness.state().workbench;
    let held = bench.held_decal().map(|d| d.at);
    assert!(held.is_some_and(|at| at != was.at), "{held:?} {was:?}");
    let shown = bench.drawing.summary().drawing.textures[0].image.clone();
    assert_ne!(shown, old);
    assert_eq!((pixels(&harness), steps(&harness)), (old, before));
    harness.event(button(false, to));
    harness.run();
    assert_eq!(steps(&harness), before + 1);
    let now = decal(&harness);
    let moved = on_screen(&harness, now.at) - from;
    assert!((moved - egui::vec2(30.0, 18.0)).length() < 1.0, "{moved:?}");
    assert_eq!((now.half, now.object), (was.half, was.object));
    is_made(&harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(decal(&harness), was);
    is_made(&harness);
}

#[test]
fn it_goes_round_the_edge_onto_the_side() {
    let mut harness = with_a_decal();
    let from = middle(&harness);
    // Which other side the view sees: the right or the left.
    let camera = *harness.state().workbench.viewport.camera();
    let side = if camera.position.x > 0.0 { 50.0 } else { -50.0 };
    let to = on_screen(&harness, Vec3::new(side, 0.0, 50.0));
    drag(&mut harness, from, to);
    let now = decal(&harness);
    let there = now.at.distance(Vec3::new(side, 0.0, 50.0));
    assert!(there < 1.0, "{now:?}");
    assert!(now.normal.distance(Vec3::X * side.signum()) < 1e-4);
    // And on to the front: upright as it was there.
    let on_the_side = now.across.cross(now.normal).z;
    let from = middle(&harness);
    let to = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    drag(&mut harness, from, to);
    let now = decal(&harness);
    assert!(now.normal.distance(Vec3::NEG_Y) < 1e-4, "{now:?}");
    assert!((now.across.cross(now.normal).z - on_the_side).abs() < 1e-3);
    is_made(&harness);
}

/// The handles of its box, in the world: those that size it, and the knob.
fn handles(harness: &H) -> (Vec<Vec3>, Vec3) {
    use crate::shape_handles::{Mark, Shown};
    let bench = &harness.state().workbench;
    let sketch = bench.viewport.sketch().expect("its box");
    let of = |what: Mark| {
        (sketch.spots.iter()).filter_map(move |(at, mark, _)| match at {
            Shown::World(at) if *mark == what => Some(*at),
            _ => None,
        })
    };
    (of(Mark::Size).collect(), of(Mark::Turn).next().unwrap())
}

#[test]
fn a_corner_keeps_its_proportions_a_side_stretches_and_the_knob_turns_it() {
    let mut harness = with_a_decal();
    let was = decal(&harness);
    let (sizes, _) = handles(&harness);
    assert_eq!(sizes.len(), 8);
    // From where a handle is to that many times as far from the middle.
    let pull = |harness: &mut H, handle: Vec3, times: f32| {
        let at = decal(harness).at;
        let from = on_screen(harness, handle);
        let to = on_screen(harness, at + (handle - at) * times);
        drag(harness, from, to);
    };
    let far = |at: &Vec3| at.distance(was.at);
    let corner = (sizes.iter().copied())
        .max_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap();
    pull(&mut harness, corner, 0.9);
    let now = decal(&harness);
    assert!((now.half.x / was.half.x - 0.9).abs() < 0.02, "{now:?}");
    assert!((now.half.x / now.half.y - 2.0).abs() < 1e-2);
    assert_eq!(now.at, was.at);
    is_made(&harness);
    // Its right side: wider, as high.
    let (sizes, _) = handles(&harness);
    let right = now.at + now.across * now.half.x;
    let near = |at: &Vec3| at.distance(right);
    let side = (sizes.iter().copied())
        .min_by(|a, b| near(a).total_cmp(&near(b)))
        .unwrap();
    pull(&mut harness, side, 1.3);
    let wide = decal(&harness);
    assert!((wide.half.x / now.half.x - 1.3).abs() < 0.03, "{wide:?}");
    assert_eq!(wide.half.y, now.half.y);
    is_made(&harness);
    // The knob, a quarter round: to where its right is.
    let (_, knob) = handles(&harness);
    let far = knob.distance(wide.at);
    let from = on_screen(&harness, knob);
    let to = on_screen(&harness, wide.at + wide.across * far);
    drag(&mut harness, from, to);
    let turned = decal(&harness);
    let down = wide.across.cross(wide.normal);
    assert!(turned.across.distance(down) < 0.02, "{turned:?}");
    assert_eq!((turned.half, turned.at), (wide.half, wide.at));
    is_made(&harness);
}

#[test]
fn beside_it_the_brush_paints_on_a_layer_above() {
    let mut harness = with_a_decal();
    let was = decal(&harness);
    let at = on_screen(&harness, Vec3::new(-42.0, -50.0, 90.0));
    drag(&mut harness, at, at + egui::vec2(6.0, 0.0));
    let after = set(&harness);
    assert_eq!(after.layers.len(), 2);
    assert_eq!(after.layers[0].decal.as_ref(), Some(&was));
    assert!(after.layers[1].decal.is_none());
    assert_eq!(after.layers[1].strokes.len(), 1);
}

#[test]
fn enter_puts_its_box_away_and_the_button_brings_it_back() {
    let mut harness = with_a_decal();
    let was = decal(&harness);
    press(&mut harness, Key::Enter);
    let bench = &harness.state().workbench;
    assert!(bench.viewport.sketch().is_none());
    assert!(!bench.paint_layers.decal_box_out);
    harness.state_mut().workbench.paint_layers.decal_box_asked = Some(true);
    harness.run();
    assert!(harness.state().workbench.viewport.sketch().is_some());
    // Away again, a press on it paints over it.
    press(&mut harness, Key::Escape);
    let mode = harness.state().workbench.mode;
    assert_eq!(mode, crate::palette::Mode::Paint);
    let at = middle(&harness);
    drag(&mut harness, at, at + egui::vec2(6.0, 0.0));
    let after = set(&harness);
    assert_eq!(after.layers[0].decal.as_ref(), Some(&was));
    assert_eq!(after.layers.len(), 2);
}

#[test]
fn the_picture_over_the_view_becomes_a_decal_where_it_lies() {
    let mut harness = painting();
    let bench = &mut harness.state_mut().workbench;
    bench.set_stencil("Crest.png", &red());
    let projection = &mut bench.attributes.projection;
    (projection.scale, projection.offset, projection.turn) = (1.5, [12.0, 45.0], 0.3);
    bench.attributes.decal_asked = true;
    harness.run();
    harness.run();
    let laid = decal(&harness);
    let bench = &harness.state().workbench;
    let camera = *bench.viewport.camera();
    let size = bench.viewport.view_size().unwrap();
    let at = camera.project(laid.at, size).unwrap() - size * 0.5;
    assert!(at.distance(Vec2::new(12.0, 45.0)) < 0.5, "{at}");
    let right = laid.at + laid.across;
    let by = camera.project(right, size).unwrap() - size * 0.5 - at;
    assert!((by.to_angle() - 0.3).abs() < 0.05, "{by}");
    // No longer over the views.
    let attributes = &bench.attributes;
    assert_eq!(attributes.brush.brush.kind, paint::BrushKind::Paint);
    assert!(!attributes.projection.placing && !attributes.projection.through);
}

#[test]
fn with_nothing_in_the_view_it_says_why() {
    let mut harness = painting();
    let bench = &mut harness.state_mut().workbench;
    let navigator = bench.viewport.navigator_mut();
    navigator.pan(Vec2::new(20_000.0, 0.0), 400.0);
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = PictureFor::Decal;
    bench.set_stencil("Crest.png", &red());
    harness.run();
    assert!(note(&harness).contains("Nothing to lay the decal on"));
    let doc = harness.state().workbench.document();
    assert!(doc.scene().paint().set("Default").is_none());
}

/// The shape changed, the texture's size, the unwrap: the decal is made
/// again from its picture each time.
#[test]
fn it_is_made_again_when_the_shape_or_the_texture_changes() {
    let mut harness = with_a_decal();
    let was = decal(&harness);
    let bench = &mut harness.state_mut().workbench;
    let texture = bench.document().scene().texture();
    let bigger = scene::Command::SetTexture(scene::TextureSettings {
        size: texture.size / 2,
        ..texture
    });
    bench.document_mut().execute(bigger).unwrap();
    harness.run_steps(6);
    assert_eq!(set(&harness).size, texture.size / 2);
    assert_eq!(decal(&harness), was);
    is_made(&harness);
}

/// The top raised, its UVs as they were: the decal comes up with it and
/// keeps its size, and undo has both back.
#[test]
fn it_lies_on_the_shape_as_that_is_changed() {
    let mut harness = with_a_decal();
    let (was, before) = (decal(&harness), pixels(&harness));
    assert_eq!(was.normal, Vec3::Z, "on the cube's top");
    let doc = harness.state().workbench.document();
    let id = doc.scene().walk()[0].0;
    let mesh = Arc::clone(&doc.scene().evaluated(id).unwrap().mesh);
    // The top's left half pulled out: the top is wider one way.
    let points = (mesh.vertices())
        .filter(|(_, p)| p.z > 50.0 && p.x < 0.0)
        .map(|(id, _)| id);
    let widen = scene::Operation::MovePoints {
        points: points.collect(),
        offset: Vec3::new(-60.0, 0.0, 0.0),
        anchors: None,
        keep_texture: false,
    };
    let command = scene::Command::Record {
        id,
        operation: widen,
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(command).unwrap();
    harness.run_steps(6);
    assert_eq!(decal(&harness), was);
    let now = pixels(&harness);
    assert_ne!(now, before, "as wide in centimetres on a wider top");
    is_made(&harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run_steps(6);
    assert_eq!(pixels(&harness), before);
}

/// Laying or moving a decal makes that decal alone, not the material's
/// other layers again.
#[test]
fn only_the_decal_is_worked_out() {
    let mut harness = with_a_decal();
    let made = |h: &H| h.state().workbench.making.made;
    assert_eq!(made(&harness), 0);
    let from = middle(&harness);
    drag(&mut harness, from, from + egui::vec2(12.0, 6.0));
    assert_eq!(made(&harness), 0);
    is_made(&harness);
}
