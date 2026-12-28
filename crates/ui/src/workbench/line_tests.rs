//! Straight lines from the last stroke's end (decision 0350): shown before
//! the click, painted after the view was turned, locked to eight ways, and
//! refused with a word where they can't be painted.

use super::brushing_tests::{on_screen, painting, stroke};
use super::heavy_check::H;
use super::uv_brushing_tests::{cube_surface, on_editor, painting_in_the_editor};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use glam::{Vec2, Vec3};
use paint::StrokeRecord;
use std::sync::Arc;

const SHIFT: Modifiers = Modifiers::SHIFT;
const LOCKED: Modifiers = Modifiers {
    shift: true,
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

pub(super) fn strokes(harness: &H) -> Vec<Arc<StrokeRecord>> {
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default");
    set.map(|s| s.layers[0].strokes.clone()).unwrap_or_default()
}

pub(super) fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

/// A click at `at` with `keys` held.
pub(super) fn click(harness: &mut H, at: Pos2, keys: Modifiers) {
    stroke(harness, at, at, keys, PointerButton::Primary);
}

/// The mouse at `at` with `keys` held and no button.
pub(super) fn hover(harness: &mut H, at: Pos2, keys: Modifiers) {
    harness.event(Event::ModifiersChanged(keys));
    harness.event(Event::PointerMoved(at));
    for _ in 0..4 {
        harness.step();
    }
}

/// A place on the cube's front.
fn front(harness: &H, x: f32, z: f32) -> Pos2 {
    on_screen(harness, Vec3::new(x, -50.0, z))
}

/// Turns the view a little round the cube, and nearer.
fn turn(harness: &mut H) {
    let viewport = &mut harness.state_mut().workbench.viewport;
    let size = Vec2::new(900.0, 600.0);
    let navigator = viewport.navigator_mut();
    navigator.drag(tools::DragKind::Orbit, Vec2::new(70.0, 25.0), size);
    navigator.drag(tools::DragKind::Pan, Vec2::new(-30.0, 20.0), size);
    harness.run();
    harness.run();
}

/// The first and last dab of `stroke`.
fn ends(stroke: &StrokeRecord) -> (Vec3, Vec3) {
    let (first, last) = (stroke.dabs.first().unwrap(), stroke.dabs.last().unwrap());
    (first.at, last.at)
}

#[test]
fn the_line_is_shown_as_paint_before_the_click_and_nothing_is_in_the_project() {
    let mut harness = painting();
    let a = front(&harness, -30.0, 50.0);
    let b = front(&harness, 30.0, 60.0);
    click(&mut harness, a, Modifiers::NONE);
    let steps = harness.state().workbench.document().undo_steps();
    let picture = |h: &H| {
        let drawing = &h.state().workbench.drawing.summary().drawing;
        drawing.textures[0].image.clone()
    };
    let before = picture(&harness);
    hover(&mut harness, b, SHIFT);
    let bench = &harness.state().workbench;
    assert!(bench.brushing.trial.is_shown());
    assert!(bench.viewport.sketch().is_some());
    let shown = picture(&harness);
    assert_ne!(shown, before, "the views show it");
    assert_eq!(bench.document().undo_steps(), steps);
    assert_eq!(strokes(&harness).len(), 1);
    // Shift let go: as it was.
    hover(&mut harness, b, Modifiers::NONE);
    assert_eq!(picture(&harness), before);
    assert!(harness.state().workbench.viewport.sketch().is_none());
    // What is clicked is what was shown, to the pixel.
    hover(&mut harness, b, SHIFT);
    click(&mut harness, b, SHIFT);
    assert_eq!(picture(&harness), shown);
    assert_eq!(harness.state().workbench.document().undo_steps(), steps + 1);
    let (from, to) = ends(&strokes(&harness)[1]);
    assert!(from.distance(Vec3::new(-30.0, -50.0, 50.0)) < 1.5, "{from}");
    assert!(to.distance(Vec3::new(30.0, -50.0, 60.0)) < 2.5, "{to}");
}

#[test]
fn a_line_goes_on_after_the_view_is_turned_and_the_object_moved() {
    let mut harness = painting();
    let a = front(&harness, -30.0, 50.0);
    click(&mut harness, a, Modifiers::NONE);
    turn(&mut harness);
    let b = front(&harness, 30.0, 70.0);
    click(&mut harness, b, SHIFT);
    let (from, to) = ends(&strokes(&harness)[1]);
    assert!(from.distance(Vec3::new(-30.0, -50.0, 50.0)) < 1.5, "{from}");
    assert!(to.distance(Vec3::new(30.0, -50.0, 70.0)) < 2.5, "{to}");
    // Straight as seen, and on the front: on a line between the two.
    for dab in &strokes(&harness)[1].dabs {
        let t = (dab.at.x + 30.0) / 60.0;
        assert!((dab.at.z - 50.0 - 20.0 * t).abs() < 0.5, "{}", dab.at);
    }
    // A chain: on from there.
    let c = front(&harness, 30.0, 20.0);
    click(&mut harness, c, SHIFT);
    let (from, to) = ends(&strokes(&harness)[2]);
    assert!(from.distance(Vec3::new(30.0, -50.0, 70.0)) < 2.5, "{from}");
    assert!(to.distance(Vec3::new(30.0, -50.0, 20.0)) < 2.5, "{to}");
    // The cube moved away: the end went with it.
    let bench = &mut harness.state_mut().workbench;
    let cube = bench.document().scene().walk()[0].0;
    let by = Vec3::new(12.0, 0.0, 5.0);
    let mut transform = bench.document().scene().object(cube).unwrap().transform;
    transform.position += by;
    let command = scene::Command::SetTransforms(vec![(cube, transform)]);
    bench.document_mut().execute(command).unwrap();
    harness.run();
    let d = on_screen(&harness, Vec3::new(-20.0, -50.0, 20.0) + by);
    click(&mut harness, d, SHIFT);
    let (from, _) = ends(&strokes(&harness)[3]);
    assert!(from.distance(Vec3::new(30.0, -50.0, 20.0)) < 2.5, "{from}");
}

#[test]
fn an_undone_line_gives_the_end_before_it_back() {
    let mut harness = painting();
    let [a, b, c] = [(-30.0, 40.0), (0.0, 70.0), (30.0, 40.0)].map(|(x, z)| front(&harness, x, z));
    click(&mut harness, a, Modifiers::NONE);
    click(&mut harness, b, SHIFT);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(strokes(&harness).len(), 1);
    click(&mut harness, c, SHIFT);
    let (from, _) = ends(&strokes(&harness)[1]);
    assert!(from.distance(Vec3::new(-30.0, -50.0, 40.0)) < 1.5, "{from}");
}

/// Seen aslant, a locked line still runs along the cube's front: level,
/// upright or half way between on it, not on the screen.
#[test]
fn a_locked_line_is_level_upright_or_at_45_degrees_on_the_surface() {
    let mut harness = painting();
    turn(&mut harness);
    let a = front(&harness, -10.0, 50.0);
    for ((x, z), way, name) in [
        ((22.0, 53.0), Vec3::X, "Level"),
        ((-13.0, 74.0), Vec3::Z, "Upright"),
        ((9.0, 71.0), Vec3::new(1.0, 0.0, 1.0), "45°"),
    ] {
        click(&mut harness, a, Modifiers::NONE);
        let count = strokes(&harness).len();
        let to = front(&harness, x, z);
        hover(&mut harness, to, LOCKED);
        let sketch = harness.state().workbench.viewport.sketch();
        let said = sketch.unwrap().said.clone();
        assert_eq!(said.unwrap().1, name);
        let flow = harness.state().workbench.attributes.brush.brush.flow;
        // Dragged on after the press: it still ends where it was locked.
        let on = to + egui::vec2(0.0, 25.0);
        stroke(&mut harness, to, on, LOCKED, PointerButton::Primary);
        let all = strokes(&harness);
        assert_eq!(all.len(), count + 1);
        let (from, to) = ends(all.last().unwrap());
        let went = (to - from).normalize();
        assert!(went.distance(way.normalize()) < 0.02, "{went} for {name}");
        let brush = harness.state().workbench.attributes.brush.brush;
        assert_eq!(brush.flow, flow, "the flow stays");
    }
}

/// Clicks that can't paint a line say why, and leave no dot.
#[test]
fn a_line_that_cannot_be_painted_says_why_and_leaves_nothing() {
    let mut harness = painting();
    let a = front(&harness, -30.0, 50.0);
    click(&mut harness, a, Modifiers::NONE);
    // Off the model.
    let rect = {
        use egui_kittest::kittest::Queryable;
        harness.get_by_label(crate::VIEWPORT_LABEL).rect()
    };
    let beside = rect.right_center() - egui::vec2(12.0, 0.0);
    hover(&mut harness, beside, SHIFT);
    assert!(
        note(&harness).contains("Point at the model"),
        "{}",
        note(&harness)
    );
    click(&mut harness, beside, SHIFT);
    assert_eq!(strokes(&harness).len(), 1);
    assert!(note(&harness).contains("Point at the model"));
    // Round the back, the end is out of sight.
    let navigator = harness.state_mut().workbench.viewport.navigator_mut();
    let turned = Vec2::new(-1400.0, 0.0);
    navigator.drag(tools::DragKind::Orbit, turned, Vec2::new(900.0, 600.0));
    harness.run();
    harness.run();
    let middle = on_screen(&harness, Vec3::new(0.0, 0.0, 50.0));
    click(&mut harness, middle, SHIFT);
    assert_eq!(strokes(&harness).len(), 1, "{}", note(&harness));
    assert!(
        note(&harness).contains("can't be seen from here"),
        "{}",
        note(&harness)
    );
    // Without Shift, a stroke begins there.
    click(&mut harness, middle, Modifiers::NONE);
    assert_eq!(strokes(&harness).len(), 2);
}

#[test]
fn a_line_does_not_go_on_to_another_object() {
    let mut harness = painting();
    let a = front(&harness, -30.0, 50.0);
    click(&mut harness, a, Modifiers::NONE);
    let bench = &mut harness.state_mut().workbench;
    let doc = bench.document_mut();
    let command = scene::Command::Create(scene::ObjectKind::Primitive(
        mesh::PrimitiveKind::Sphere.standard(),
    ));
    doc.execute(command).unwrap();
    let ball = doc.selection()[0];
    let mut transform = doc.scene().object(ball).unwrap().transform;
    transform.position = Vec3::new(20.0, -90.0, 50.0);
    transform.scale = Vec3::splat(0.3);
    let command = scene::Command::SetTransforms(vec![(ball, transform)]);
    doc.execute(command).unwrap();
    harness.run();
    let count = harness.state().workbench.document().undo_steps();
    let on_it = on_screen(&harness, Vec3::new(20.0, -100.0, 60.0));
    click(&mut harness, on_it, SHIFT);
    let said = note(&harness);
    assert!(said.contains("Sphere") && said.contains("Cube"), "{said}");
    assert_eq!(harness.state().workbench.document().undo_steps(), count);
}

#[test]
fn lines_in_the_uv_editor_lock_to_the_texture_s_own_ways() {
    let mut harness = painting_in_the_editor();
    let t = cube_surface(&harness).triangles()[0];
    let middle = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
    let a = on_editor(&harness, middle);
    click(&mut harness, a, Modifiers::NONE);
    let to = a + egui::vec2(34.0, 5.0);
    hover(&mut harness, to, LOCKED);
    assert!(harness.state().workbench.uv_editor.sketch().is_some());
    click(&mut harness, to, LOCKED);
    let line = strokes(&harness)[1].clone();
    assert!(line.dabs.len() > 3);
    let vs: Vec<f32> = line.dabs.iter().map(|d| d.at.y).collect();
    assert!(vs.iter().all(|v| (v - vs[0]).abs() < 1e-5), "level: {vs:?}");
    // The 3D view isn't where it can go on.
    let on_model = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    click(&mut harness, on_model, SHIFT);
    assert_eq!(strokes(&harness).len(), 2);
    assert!(note(&harness).contains("UV Editor"), "{}", note(&harness));
}

/// A pen's line is as wide as its stroke was, and grows as the pen presses
/// harder; a pen lifting doesn't make it begin as a hair.
#[test]
fn a_pen_line_is_even_and_grows_with_the_press() {
    use crate::PenState;
    let pen = |pressure: f32| {
        Some(PenState {
            pressure,
            tilt: None,
            eraser: false,
        })
    };
    let mut harness = painting();
    let a = front(&harness, -30.0, 50.0);
    let b = front(&harness, 30.0, 50.0);
    let press = |h: &mut H, at: Pos2, down: bool, keys: Modifiers| {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: keys,
        });
    };
    let to = |h: &mut H, p: f32| {
        h.state_mut()
            .workbench
            .set_tablet_readings(vec![pen(p).unwrap()], pen(p));
    };
    harness.event(Event::PointerMoved(a));
    harness.step();
    to(&mut harness, 0.8);
    press(&mut harness, a, true, Modifiers::NONE);
    harness.step();
    for i in 1..8 {
        to(&mut harness, 0.8);
        harness.event(Event::PointerMoved(a + egui::vec2(i as f32, 0.0)));
        harness.step();
    }
    // Lifted: weaker and weaker.
    to(&mut harness, 0.1);
    harness.event(Event::PointerMoved(a + egui::vec2(9.0, 0.0)));
    harness.step();
    press(
        &mut harness,
        a + egui::vec2(9.0, 0.0),
        false,
        Modifiers::NONE,
    );
    harness.state_mut().workbench.set_tablet_pen(pen(0.0));
    harness.step();
    harness.event(Event::ModifiersChanged(SHIFT));
    harness.event(Event::PointerMoved(b));
    harness.step();
    // Pressed softly, then harder.
    to(&mut harness, 0.2);
    press(&mut harness, b, true, SHIFT);
    harness.step();
    to(&mut harness, 0.7);
    harness.step();
    press(&mut harness, b, false, SHIFT);
    harness.step();
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run();
    let all = strokes(&harness);
    assert_eq!(all.len(), 2, "one line, laid anew");
    let widths: Vec<f32> = all[1].dabs.iter().map(|d| d.radius).collect();
    let stroke = all[0].dabs.iter().map(|d| d.radius).fold(0.0, f32::max);
    assert!(
        (widths[0] / stroke - 1.0).abs() < 0.25,
        "{} {stroke}",
        widths[0]
    );
    let last = widths[widths.len() - 1];
    assert!((last / stroke - 0.7 / 0.8).abs() < 0.12, "{last} {stroke}");
}

/// Ctrl + Shift + click does nothing else on the Paint page, in any of the
/// navigation schemes: the view, the selection and the brush stay.
#[test]
fn the_locked_click_clashes_with_nothing() {
    for scheme in tools::Scheme::ALL {
        let mut harness = painting();
        harness
            .state_mut()
            .workbench
            .viewport
            .options_mut()
            .navigation
            .scheme = scheme;
        let a = front(&harness, -30.0, 50.0);
        click(&mut harness, a, Modifiers::NONE);
        let bench = &harness.state().workbench;
        let before = (*bench.viewport.camera(), bench.attributes.brush);
        let selected = bench.document().selection();
        let from = front(&harness, 10.0, 70.0);
        let to = front(&harness, 30.0, 30.0);
        stroke(&mut harness, from, to, LOCKED, PointerButton::Primary);
        let bench = &harness.state().workbench;
        assert_eq!((*bench.viewport.camera(), bench.attributes.brush), before);
        assert_eq!(bench.document().selection(), selected);
        assert_eq!(strokes(&harness).len(), 2, "{scheme:?}");
    }
}

/// A line that takes long to paint has fewer dabs while the pointer moves;
/// once it stands still, and when it is clicked, it is the line that is laid.
#[test]
fn a_line_shown_in_a_hurry_is_painted_whole_before_it_is_laid() {
    let run = |as_the_app_does: bool| {
        let mut harness = painting();
        harness.state_mut().workbench.brushing.trial.as_the_app_does = as_the_app_does;
        harness.state_mut().workbench.attributes.brush.brush.radius = 30.0;
        let (a, b) = (front(&harness, -30.0, 50.0), front(&harness, 30.0, 60.0));
        click(&mut harness, a, Modifiers::NONE);
        harness.event(Event::ModifiersChanged(SHIFT));
        let mut rough = false;
        for i in 0..40 {
            harness.event(Event::PointerMoved(b - egui::vec2(40.0 - i as f32, 0.0)));
            harness.step();
            rough |= harness.state().workbench.brushing.trial.is_rough();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for _ in 0..400 {
            harness.event(Event::PointerMoved(b));
            harness.step();
            if !harness.state().workbench.brushing.trial.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let trial = &harness.state().workbench.brushing.trial;
        assert!(trial.is_shown() && !trial.is_rough());
        click(&mut harness, b, SHIFT);
        (strokes(&harness)[1].dabs.clone(), rough)
    };
    let (waited, never) = run(false);
    let (hurried, _) = run(true);
    assert!(!never);
    assert_eq!(hurried, waited);
}
