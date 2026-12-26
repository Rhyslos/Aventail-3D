//! Painting with the brush in Paint mode (decision 0179): strokes on the
//! model, one undo step each, the brush's keys and its Ctrl + drags.

use super::tests::{State, camera, fresh};
use crate::palette::Mode;
use crate::viewport::Surface;
use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;

type H = egui_kittest::Harness<'static, State>;

/// Where `world` shows in the viewport, in window points.
pub(super) fn on_screen(harness: &H, world: Vec3) -> Pos2 {
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let size = glam::Vec2::new(rect.width(), rect.height());
    let at = camera(harness).project(world, size).unwrap();
    rect.min + egui::vec2(at.x, at.y)
}

pub(super) fn painting() -> H {
    let mut harness = fresh();
    harness.state_mut().workbench.mode = Mode::Paint;
    harness.run();
    harness
}

/// Presses the left button at `from`, moves to `to` in steps, lets go.
pub(super) fn stroke(
    harness: &mut H,
    from: Pos2,
    to: Pos2,
    modifiers: Modifiers,
    button: PointerButton,
) {
    harness.event(Event::ModifiersChanged(modifiers));
    harness.event(Event::PointerMoved(from));
    harness.step();
    harness.event(Event::PointerButton {
        pos: from,
        button,
        pressed: true,
        modifiers,
    });
    harness.step();
    for i in 1..=6 {
        harness.event(Event::PointerMoved(from + (to - from) * (i as f32 / 6.0)));
        harness.step();
    }
    harness.event(Event::PointerButton {
        pos: to,
        button,
        pressed: false,
        modifiers,
    });
    harness.step();
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run();
}

pub(super) fn painted_pixels(harness: &H) -> usize {
    let doc = harness.state().workbench.document();
    let Some(set) = doc.scene().paint().set("Default") else {
        return 0;
    };
    let image = set.layers.last().and_then(|l| l.image()).unwrap();
    let mut count = 0;
    for y in 0..image.size() {
        for x in 0..image.size() {
            if image.pixel(x, y)[3] > 0 {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn paint_mode_shows_the_painted_surface_and_the_brush() {
    let mut harness = painting();
    assert_eq!(
        harness.state().workbench.viewport.options().surface,
        Surface::Painted
    );
    assert!(harness.query_by_label("Brush flow").is_some());
    // Back to the Model mode: the surface it had.
    harness.state_mut().workbench.mode = Mode::Model;
    harness.run();
    assert_eq!(
        harness.state().workbench.viewport.options().surface,
        Surface::Plain
    );
    assert!(harness.query_by_label("Brush flow").is_none());
}

#[test]
fn a_stroke_on_the_cube_paints_its_texture_in_one_undo_step() {
    let mut harness = painting();
    let front = on_screen(&harness, Vec3::new(-20.0, -50.0, 50.0));
    let across = on_screen(&harness, Vec3::new(20.0, -50.0, 60.0));
    stroke(
        &mut harness,
        front,
        across,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let doc = harness.state().workbench.document();
    let set = doc
        .scene()
        .paint()
        .set("Default")
        .expect("a texture set made");
    assert_eq!(set.layers.len(), 1);
    assert_eq!(set.layers[0].name, "Paint");
    let painted = painted_pixels(&harness);
    assert!(painted > 50, "{painted}");
    // The stroke is kept with the layer, its dabs on the cube's front.
    let strokes = &set.layers[0].strokes;
    assert_eq!(strokes.len(), 1);
    assert!(strokes[0].dabs.len() >= 2);
    assert!(strokes[0].dabs.iter().all(|d| (d.at.y + 50.0).abs() < 0.5));
    // One stroke, one step.
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .paint()
            .is_empty()
    );
}

#[test]
fn the_eraser_takes_the_paint_away() {
    let mut harness = painting();
    let front = on_screen(&harness, Vec3::new(-20.0, -50.0, 50.0));
    let across = on_screen(&harness, Vec3::new(20.0, -50.0, 50.0));
    stroke(
        &mut harness,
        front,
        across,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let before = painted_pixels(&harness);
    harness.key_press(egui::Key::Num2);
    harness.run();
    assert_eq!(
        harness.state().workbench.attributes.brush.brush.kind,
        paint::BrushKind::Erase
    );
    stroke(
        &mut harness,
        front,
        across,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert!(painted_pixels(&harness) < before / 2);
    // 1 paints again; the mode keys don't switch modes in Paint mode.
    harness.key_press(egui::Key::Num1);
    harness.run();
    assert_eq!(harness.state().workbench.mode, Mode::Paint);
}

#[test]
fn clicking_beside_the_shapes_paints_nothing() {
    let mut harness = painting();
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let corner = rect.min + egui::vec2(20.0, 40.0);
    stroke(
        &mut harness,
        corner,
        corner + egui::vec2(10.0, 0.0),
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .paint()
            .is_empty()
    );
}

#[test]
fn brackets_and_ctrl_drags_change_the_brush() {
    let mut harness = painting();
    let radius = |h: &H| h.state().workbench.attributes.brush.brush.radius;
    let before = radius(&harness);
    harness.key_press(egui::Key::CloseBracket);
    harness.run();
    assert!(radius(&harness) > before);
    harness.key_press(egui::Key::OpenBracket);
    harness.key_press(egui::Key::OpenBracket);
    harness.run();
    assert!(radius(&harness) < before);
    // Ctrl + right drag to the right: bigger, and nothing painted or
    // orbited.
    let camera_before = camera(&harness);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    let small = radius(&harness);
    stroke(
        &mut harness,
        at,
        at + egui::vec2(80.0, 0.0),
        Modifiers::COMMAND,
        PointerButton::Secondary,
    );
    assert!(radius(&harness) > small);
    assert_eq!(camera(&harness), camera_before, "no orbit");
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .paint()
            .is_empty()
    );
    // Ctrl + left drag to the left: less flow.
    let flow = harness.state().workbench.attributes.brush.brush.flow;
    stroke(
        &mut harness,
        at,
        at - egui::vec2(60.0, 0.0),
        Modifiers::COMMAND,
        PointerButton::Primary,
    );
    assert!(harness.state().workbench.attributes.brush.brush.flow < flow);
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .paint()
            .is_empty()
    );
    // Esc leaves Paint mode.
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().workbench.mode, Mode::Model);
}

#[test]
fn a_brush_measured_on_the_surface_paints_its_size_in_centimetres() {
    let mut harness = painting();
    harness.state_mut().workbench.attributes.brush.size_space =
        crate::attributes::SizeSpace::Object;
    harness
        .state_mut()
        .workbench
        .attributes
        .brush
        .surface_radius = 10.0;
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let painted = painted_pixels(&harness) as f32;
    // A disc 10 cm across in radius on a 100 cm side of a 2048 texture
    // laid out in thirds: a circle of about 68 pixels' radius.
    let size = harness.state().workbench.document().scene().texture().size as f32;
    let side = size / 3.0;
    let expected = std::f32::consts::PI * (side * 10.0 / 100.0).powi(2);
    assert!(
        painted > expected * 0.6 && painted < expected * 1.6,
        "{painted} against {expected}"
    );
}

#[test]
fn a_brush_measured_on_the_texture_paints_its_size_in_texels() {
    // Decision 0217: 40 texels of radius is about 5,000 texels painted,
    // however the camera is.
    let mut harness = painting();
    {
        let brush = &mut harness.state_mut().workbench.attributes.brush;
        brush.size_space = crate::attributes::SizeSpace::Texture;
        brush.texture_radius = 40.0;
        brush.brush.hardness = 1.0;
    }
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let painted = painted_pixels(&harness) as f32;
    let expected = std::f32::consts::PI * 40.0 * 40.0;
    assert!(
        painted > expected * 0.8 && painted < expected * 1.25,
        "{painted} against {expected}"
    );
}

#[test]
fn a_stroke_keeps_how_its_dabs_were_laid() {
    let mut harness = painting();
    harness
        .state_mut()
        .workbench
        .attributes
        .brush
        .brush
        .alignment = paint::Alignment::Planar;
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let doc = harness.state().workbench.document();
    let strokes: Vec<_> = doc
        .scene()
        .paint()
        .sets()
        .flat_map(|(_, set)| set.layers.iter().flat_map(|l| l.strokes.clone()))
        .collect();
    assert_eq!(strokes.len(), 1);
    assert_eq!(strokes[0].alignment, paint::Alignment::Planar);
}

#[test]
fn size_space_and_alignment_are_chosen_in_the_paint_tab() {
    use egui_kittest::kittest::Queryable;
    let mut harness = painting();
    assert!(harness.query_by_label("Size space").is_some());
    assert!(harness.query_by_label("Alignment").is_some());
    assert!(harness.query_by_label("Brush size on screen").is_some());
    harness.state_mut().workbench.attributes.brush.size_space =
        crate::attributes::SizeSpace::Texture;
    harness.run();
    harness.run();
    // The bar's size field follows: texels now.
    assert!(
        harness
            .query_by_label("Brush size on the texture")
            .is_some()
    );
    harness.state_mut().workbench.attributes.brush.size_space =
        crate::attributes::SizeSpace::Object;
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_label("Brush size on the surface")
            .is_some()
    );
    // [ and ] change the size in its own space.
    let before = harness.state().workbench.attributes.brush.surface_radius;
    harness
        .state_mut()
        .workbench
        .attributes
        .brush
        .scale_size(2.0);
    assert_eq!(
        harness.state().workbench.attributes.brush.surface_radius,
        before * 2.0
    );
}

#[test]
fn a_strokes_record_joins_the_layer_when_it_ends_in_the_same_undo_step() {
    // A review found every move copied the whole stroke so far: the record
    // is now kept with the layer once, when the stroke ends.
    let mut harness = painting();
    let from = on_screen(&harness, Vec3::new(-20.0, -50.0, 50.0));
    let to = on_screen(&harness, Vec3::new(20.0, -50.0, 60.0));
    harness.event(Event::PointerMoved(from));
    harness.step();
    harness.event(Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    for i in 1..=6 {
        harness.event(Event::PointerMoved(from + (to - from) * (i as f32 / 6.0)));
        harness.step();
    }
    let strokes = |h: &H| {
        h.state()
            .workbench
            .document()
            .scene()
            .paint()
            .set("Default")
            .map_or(0, |s| s.layers.first().map_or(0, |l| l.strokes.len()))
    };
    assert_eq!(strokes(&harness), 0, "mid-stroke: pixels only");
    assert!(painted_pixels(&harness) > 0);
    harness.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(strokes(&harness), 1, "kept once it ends");
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert_eq!(
        painted_pixels(&harness),
        0,
        "one undo takes the whole stroke"
    );
}

#[test]
fn a_stroke_begun_beside_the_model_starts_where_it_enters() {
    // A review found a drag that started off the model painted nothing.
    let mut harness = painting();
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let outside = egui::pos2(
        rect.left() + 20.0,
        on_screen(&harness, Vec3::new(0.0, -50.0, 50.0)).y,
    );
    let middle = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    stroke(
        &mut harness,
        outside,
        middle,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert!(
        painted_pixels(&harness) > 0,
        "painted once it reached the cube"
    );
    let doc = harness.state().workbench.document();
    assert_eq!(
        doc.undo_label(),
        Some("Paint stroke"),
        "one stroke, one step"
    );
    assert_eq!(
        harness.state().workbench.note,
        None,
        "the miss note is gone"
    );
}

#[test]
fn a_stroke_leaves_the_uv_editors_drawing_as_it_is() {
    // Regression (P6 of the December 2026 review): every frame of a stroke
    // checked the whole layout for overlaps and drew every line afresh.
    let mut harness = painting();
    let id = harness.state().workbench.document().scene().walk()[0].0;
    let doc = harness.state_mut().workbench.document_mut();
    doc.set_selection([id]);
    harness.run();
    let lines = |harness: &H| {
        let editor = &harness.state().workbench.uv_editor;
        editor.lines_drawn(id).expect("the UV Editor is shown")
    };
    // The first paint of all puts a picture behind the lines, which then
    // get a dark rim: drawn afresh that once.
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 80.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let before = lines(&harness);
    let revision = harness.state().workbench.document().revision();
    let (from, to) = (
        on_screen(&harness, Vec3::new(-20.0, -50.0, 40.0)),
        on_screen(&harness, Vec3::new(20.0, -50.0, 60.0)),
    );
    stroke(
        &mut harness,
        from,
        to,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert!(painted_pixels(&harness) > 0);
    assert!(harness.state().workbench.document().revision() > revision);
    let after = lines(&harness);
    assert!(
        before
            .iter()
            .zip(&after)
            .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
    );
}
