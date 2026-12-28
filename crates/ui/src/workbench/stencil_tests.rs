//! The picture over the views (decision 0353): moved, turned and sized by
//! its handles, and painted through as a stencil.

use super::brushing_tests::{on_screen, painting, stroke};
use super::heavy_check::H;
use super::line_tests::note;
use super::uv_brushing_tests::painting_in_the_editor;
use crate::attributes::{PictureFor, ShapeKind};
use crate::shape_handles::Shown;
use egui::{Key, Modifiers, PointerButton, Pos2};
use glam::Vec3;
use paint::{BrushKind, Image};

/// White on the left, black on the right.
fn half_white() -> fileio::image_file::ReadImage {
    let row: Vec<u8> = (0..64)
        .flat_map(|x| if x < 32 { [255; 4] } else { [0, 0, 0, 255] })
        .collect();
    fileio::image_file::ReadImage {
        width: 64,
        height: 64,
        rgba: row.repeat(64),
    }
}

/// The painter with that picture chosen, for `what`.
fn with(mut harness: H, what: PictureFor) -> H {
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = what;
    bench.set_stencil("half.png", &half_white());
    harness.run();
    harness
}

fn drag(harness: &mut H, from: Pos2, to: Pos2) {
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

fn press(harness: &mut H, key: Key) {
    harness.key_press(key);
    harness.run();
}

fn front(harness: &H, x: f32, z: f32) -> Pos2 {
    on_screen(harness, Vec3::new(x, -50.0, z))
}

fn picture(harness: &H) -> crate::attributes::brush_rows::ProjectionSettings {
    harness.state().workbench.attributes.projection
}

fn painted(harness: &H) -> Option<Image> {
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default")?;
    set.layers[0].image().cloned()
}

/// How strongly the cube's front is painted at `x` and `z`.
fn paint_at(harness: &H, x: f32, z: f32) -> u8 {
    let image = painted(harness).expect("painted");
    let surface = super::uv_brushing_tests::cube_surface(harness);
    let at = Vec3::new(x, -50.0, z);
    let (i, w) = surface.closest(at, &[0]).unwrap();
    let uvs = surface.triangles()[i].uvs;
    let uv = uvs[0] * w[0] + uvs[1] * w[1] + uvs[2] * w[2];
    let n = image.size() as f32;
    image.pixel((uv.x * n) as u32, ((1.0 - uv.y) * n) as u32)[3]
}

/// Where the picture's middle is on screen.
fn middle(harness: &H) -> Pos2 {
    let sketch = harness.state().workbench.viewport.sketch().unwrap();
    let spots: Vec<_> = (sketch.spots.iter())
        .filter_map(|(at, mark, _)| match (at, mark) {
            (Shown::OnView(at), crate::shape_handles::Mark::Size) => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(spots.len(), 8);
    let sum = spots.iter().copied().sum::<glam::Vec2>() / 8.0;
    view_middle(harness) + egui::vec2(sum.x, sum.y)
}

/// The middle of the 3D view.
fn view_middle(harness: &H) -> Pos2 {
    let bench = &harness.state().workbench;
    let camera = *bench.viewport.camera();
    let ahead = camera.position + camera.forward() * 100.0;
    on_screen(harness, ahead)
}

#[test]
fn a_picture_chosen_waits_with_its_handles_and_paints_nothing() {
    let mut harness = with(painting(), PictureFor::Projection);
    assert!(picture(&harness).placing);
    let was = picture(&harness);
    // Its inside moves it.
    let at = middle(&harness);
    drag(&mut harness, at, at + egui::vec2(40.0, -25.0));
    let now = picture(&harness);
    assert!((now.offset[0] - was.offset[0] - 40.0).abs() < 0.5);
    assert!((now.offset[1] - was.offset[1] + 25.0).abs() < 0.5);
    assert_eq!((now.scale, now.turn), (was.scale, was.turn));
    assert!(painted(&harness).is_none(), "nothing is painted meanwhile");
    // Beside it: nothing happens, and why is said.
    let far = middle(&harness) + egui::vec2(32.0 * now.scale + 40.0, 0.0);
    drag(&mut harness, far, far + egui::vec2(20.0, 0.0));
    assert_eq!(picture(&harness), now);
    assert!(note(&harness).contains("Enter"));
    // Enter, and the brush paints; the picture stays where it lies.
    press(&mut harness, Key::Enter);
    assert!(!picture(&harness).placing);
    assert!(harness.state().workbench.viewport.sketch().is_none());
    let at = front(&harness, 0.0, 50.0);
    drag(&mut harness, at, at + egui::vec2(10.0, 0.0));
    assert!(painted(&harness).is_some());
    assert_eq!(picture(&harness).offset, now.offset);
}

#[test]
fn a_corner_sizes_the_picture_about_its_middle_and_the_knob_turns_it() {
    let mut harness = with(painting(), PictureFor::Stencil);
    let was = picture(&harness);
    let half = 32.0 * was.scale;
    let corner = middle(&harness) + egui::vec2(half, half);
    drag(&mut harness, corner, corner + egui::vec2(half, half) * 0.5);
    let now = picture(&harness);
    assert!((now.scale / was.scale - 1.5).abs() < 0.05, "{now:?}");
    assert_eq!(now.offset, was.offset);
    // The knob a quarter round: it stops at the quarter.
    let up = 32.0 * now.scale + 26.0;
    let knob = middle(&harness) + egui::vec2(0.0, -up);
    let to = middle(&harness) + egui::vec2(up, 1.0);
    drag(&mut harness, knob, to);
    let turned = picture(&harness);
    assert!((turned.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    assert_eq!((turned.scale, turned.offset), (now.scale, now.offset));
    // Esc puts the handles away as Enter does, and doesn't leave the page.
    press(&mut harness, Key::Escape);
    assert!(!picture(&harness).placing);
    let mode = harness.state().workbench.mode;
    assert_eq!(mode, crate::palette::Mode::Paint);
}

#[test]
fn any_brush_paints_through_the_light_half() {
    let mut harness = with(painting(), PictureFor::Stencil);
    let brush = &harness.state().workbench.attributes.brush;
    assert_eq!(brush.brush.kind, BrushKind::Paint, "still painting");
    // The picture's middle over the front's middle.
    let (at, there) = (middle(&harness), front(&harness, 0.0, 50.0));
    drag(&mut harness, at, there);
    press(&mut harness, Key::Enter);
    let row = |h: &H, z: f32| [-15.0, 15.0].map(|x| front(h, x, z));
    let [a, b] = row(&harness, 65.0);
    drag(&mut harness, a, b);
    assert!(paint_at(&harness, -12.0, 65.0) > 150);
    assert_eq!(paint_at(&harness, 12.0, 65.0), 0);
    // Turned round: the dark half.
    let projection = &mut harness.state_mut().workbench.attributes.projection;
    projection.turned_round = true;
    let [a, b] = row(&harness, 35.0);
    drag(&mut harness, a, b);
    assert_eq!(paint_at(&harness, -12.0, 35.0), 0);
    assert!(paint_at(&harness, 12.0, 35.0) > 150);
    // The eraser goes through it too.
    harness
        .state_mut()
        .workbench
        .attributes
        .projection
        .turned_round = false;
    press(&mut harness, Key::Num2);
    let [a, b] = row(&harness, 35.0);
    drag(&mut harness, a, b);
    assert!(
        paint_at(&harness, 12.0, 35.0) > 150,
        "the dark half stops it"
    );
    // Off, and everything is painted.
    harness.state_mut().workbench.attributes.projection.through = false;
    press(&mut harness, Key::Num1);
    let [a, b] = row(&harness, 50.0);
    drag(&mut harness, a, b);
    assert!(paint_at(&harness, 12.0, 50.0) > 150);
}

#[test]
fn a_shape_is_laid_through_it_and_shown_so_first() {
    let mut harness = with(painting(), PictureFor::Stencil);
    let (at, there) = (middle(&harness), front(&harness, 0.0, 50.0));
    drag(&mut harness, at, there);
    press(&mut harness, Key::Enter);
    let brush = &mut harness.state_mut().workbench.attributes.brush;
    brush.choose_shapes(Some(ShapeKind::Rectangle));
    harness.run();
    let (a, b) = (front(&harness, -20.0, 60.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    let shown = |h: &H| {
        let drawing = &h.state().workbench.drawing.summary().drawing;
        drawing.textures.first().map(|t| t.image.clone())
    };
    let before = shown(&harness).expect("shown");
    press(&mut harness, Key::Enter);
    assert_eq!(shown(&harness), Some(before), "what was shown is laid");
    assert!(paint_at(&harness, -10.0, 50.0) > 200);
    assert_eq!(paint_at(&harness, 10.0, 50.0), 0);
}

#[test]
fn in_the_uv_editor_it_covers_the_texture_and_isnt_moved() {
    let mut harness = with(painting_in_the_editor(), PictureFor::Stencil);
    let was = picture(&harness);
    let at = super::uv_brushing_tests::on_editor(&harness, glam::Vec2::new(0.3, 0.6));
    drag(&mut harness, at, at + egui::vec2(10.0, 0.0));
    assert_eq!(picture(&harness), was);
    assert!(painted(&harness).is_none());
    assert!(note(&harness).contains("UV Editor"));
}

#[test]
fn a_new_picture_fits_the_view_and_keeps_what_it_was_for() {
    let mut harness = with(painting(), PictureFor::Stencil);
    let huge = fileio::image_file::ReadImage {
        width: 4000,
        height: 100,
        rgba: vec![255; 4000 * 100 * 4],
    };
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.projection.turn = 1.0;
    bench.set_stencil("huge.png", &huge);
    harness.run();
    let now = picture(&harness);
    let size = harness.state().workbench.viewport.view_size().unwrap();
    assert!(4000.0 * now.scale < size.x && now.scale > 0.01, "{now:?}");
    assert_eq!((now.turn, now.offset), (0.0, [0.0, 0.0]));
    assert!(now.through && now.placing);
}

/// The strokes know nothing of the stencil they went through: painted again
/// for a bigger texture, they mustn't fill in what it stopped.
#[test]
fn a_new_texture_size_keeps_what_the_stencil_stopped_bare() {
    let mut harness = with(painting(), PictureFor::Stencil);
    let (at, there) = (middle(&harness), front(&harness, 0.0, 50.0));
    drag(&mut harness, at, there);
    press(&mut harness, Key::Enter);
    let [a, b] = [-15.0, 15.0].map(|x| front(&harness, x, 50.0));
    drag(&mut harness, a, b);
    let doc = harness.state_mut().workbench.document_mut();
    let was = doc.scene().texture();
    let size = was.size * 2;
    let bigger = scene::TextureSettings { size, ..was };
    doc.execute(scene::Command::SetTexture(bigger)).unwrap();
    harness.run_steps(6);
    assert_eq!(painted(&harness).unwrap().size(), size);
    assert!(paint_at(&harness, -12.0, 50.0) > 150);
    for x in [6.0, 9.0, 12.0] {
        assert_eq!(paint_at(&harness, x, 50.0), 0, "{x}");
    }
}
