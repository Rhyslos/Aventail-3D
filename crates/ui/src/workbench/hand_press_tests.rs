//! Slow, shaking and stiff hands in the whole app (decision 0365): a press
//! held three seconds counts everywhere (F-501), a held command runs once
//! (F-504), a small slip on a brush's number still opens typing (F-506),
//! and Esc in the middle of dragging a number, a slider or the colour
//! wheel puts back what was there (F-511).

use super::modelling_tests::{cube, empty_spot, on_screen};
use super::paint_layers_tests::painting_the_cube;
use super::tests::{State, fresh, main_menu, quick_harness};
use super::*;
use egui::{Event, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, State>;

fn button(harness: &mut H, at: Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

/// Presses at `at`, holds it for three seconds without moving and lets go.
fn slow_press(harness: &mut H, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.step();
    button(harness, at, true);
    let start = harness.ctx.input(|i| i.time);
    while harness.ctx.input(|i| i.time) < start + 3.0 {
        harness.step();
    }
    button(harness, at, false);
    harness.run_steps(3);
}

fn w(harness: &H) -> &Workbench {
    &harness.state().workbench
}

#[test]
fn a_press_of_three_seconds_presses_buttons_menus_and_the_model() {
    let mut harness = fresh();
    let at = harness.get_by_label("Points mode").rect().center();
    slow_press(&mut harness, at);
    assert_eq!(w(&harness).mode, Mode::Points);
    let at = harness.get_by_label("Model mode").rect().center();
    slow_press(&mut harness, at);
    assert_eq!(w(&harness).mode, Mode::Model);
    // A menu, and an entry in it.
    let at = main_menu(&harness, "Edit").rect().center();
    slow_press(&mut harness, at);
    let at = harness.get_by_label_contains("Settings…").rect().center();
    slow_press(&mut harness, at);
    assert!(w(&harness).settings.open);
    harness.state_mut().workbench.settings.open = false;
    harness.run_steps(3);
    // The cube in the view, and the empty space beside it.
    let id = cube(&harness);
    harness.state_mut().workbench.document.clear_selection();
    harness.run_steps(2);
    let at = on_screen(&harness, glam::Vec3::new(0.0, -50.0, 50.0));
    slow_press(&mut harness, at);
    assert_eq!(w(&harness).document.selection(), [id]);
    let at = empty_spot(&harness);
    slow_press(&mut harness, at);
    assert_eq!(w(&harness).document.selection(), []);
}

#[test]
fn a_slow_dab_paints() {
    let mut harness = painting_the_cube();
    let strokes = |h: &H| -> usize {
        let paint = w(h).document.scene().paint();
        let set = paint.set("Default");
        set.map_or(0, |s| s.layers.iter().map(|l| l.strokes.len()).sum())
    };
    let before = strokes(&harness);
    let at = on_screen(&harness, glam::Vec3::new(0.0, -50.0, 50.0));
    slow_press(&mut harness, at);
    assert_eq!(strokes(&harness), before + 1);
}

/// Holds `event` down for a second and a half, 30 repeats a second.
fn hold(harness: &mut H, event: &Event) {
    for _ in 0..45 {
        harness.event(event.clone());
        harness.step();
    }
}

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

#[test]
fn a_held_command_runs_once() {
    let mut harness = quick_harness();
    let id = cube(&harness);
    harness.state_mut().workbench.document.set_selection([id]);
    harness.run_steps(2);
    let objects = |h: &H| w(h).document.scene().walk().len();
    let (before, now) = (objects(&harness), Modifiers::COMMAND);
    harness.event(Event::Copy);
    harness.step();
    harness.event(key(Key::C, false, now));
    hold(&mut harness, &Event::Paste(copying::CLIPBOARD_NOTE.into()));
    harness.event(key(Key::V, false, now));
    harness.step();
    assert_eq!(objects(&harness), before + 1, "nine copies on one spot");
    // The view doesn't flip to and fro.
    let flat = |h: &H| w(h).viewport().camera().ortho_height.is_some();
    let before = flat(&harness);
    harness.event(Event::PointerMoved(empty_spot(&harness)));
    hold(&mut harness, &key(Key::P, true, Modifiers::NONE));
    harness.event(key(Key::P, false, Modifiers::NONE));
    harness.step();
    assert_ne!(flat(&harness), before);
    // In and out of the Points mode: in.
    hold(&mut harness, &key(Key::Num1, true, Modifiers::NONE));
    assert_eq!(w(&harness).mode, Mode::Points);
}

#[test]
fn a_slip_on_a_brushs_number_opens_typing_and_changes_nothing() {
    let mut harness = painting_the_cube();
    for (label, slip) in [("Brush flow", 5.0), ("Brush hardness", -4.0)] {
        let before = w(&harness).attributes.brush;
        let at = harness.get_by_label(label).rect().center();
        harness.event(Event::PointerMoved(at));
        harness.step();
        button(&mut harness, at, true);
        // There and back and there again: 3 times the way.
        for share in [0.5, 1.0, 0.0, 1.0] {
            harness.event(Event::PointerMoved(at + vec2(slip * share, 0.0)));
            harness.step();
        }
        button(&mut harness, at + vec2(slip, 0.0), false);
        harness.run_steps(3);
        assert_eq!(w(&harness).attributes.brush, before, "{label}");
        assert!(harness.ctx.text_edit_focused(), "{label}: typing");
        harness.key_press(Key::Escape);
        harness.run_steps(3);
    }
    // A real drag still changes it.
    drag_until(&mut harness, "Brush flow", vec2(-40.0, 0.0));
    let at = harness.get_by_label("Brush flow").rect().center();
    button(&mut harness, at, false);
    assert!(w(&harness).attributes.brush.brush.flow < 0.95);
}

/// Takes hold of the control named `label` and drags it by `by`, without
/// letting go. Where the mouse is.
fn drag_until(harness: &mut H, label: &str, by: egui::Vec2) -> Pos2 {
    // The field, not the words beside it.
    let from = harness
        .query_all_by_label(label)
        .find(|n| n.accesskit_node().role() != egui::accesskit::Role::Label)
        .expect("the control")
        .rect()
        .center();
    harness.event(Event::PointerMoved(from));
    harness.step();
    button(harness, from, true);
    for i in 1..=8 {
        harness.event(Event::PointerMoved(from + by * (i as f32 / 8.0)));
        harness.step();
    }
    from + by
}

fn esc_then_let_go(harness: &mut H, at: Pos2) {
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    // Moving on does nothing more.
    harness.event(Event::PointerMoved(at + vec2(20.0, 0.0)));
    harness.step();
    button(harness, at + vec2(20.0, 0.0), false);
    harness.run_steps(3);
}

#[test]
fn esc_while_a_number_is_dragged_puts_it_back_and_nothing_else() {
    let mut harness = fresh();
    let id = cube(&harness);
    harness.state_mut().workbench.document.set_selection([id]);
    harness.run_steps(3);
    for label in ["Width", "Position X", "Rotation Z", "Size Y"] {
        let document = |h: &H| {
            let object = w(h).document.scene().object(id).unwrap();
            (object.kind.clone(), object.transform)
        };
        let before = document(&harness);
        let steps = w(&harness).document.undo_steps();
        let at = drag_until(&mut harness, label, vec2(60.0, 0.0));
        assert_ne!(document(&harness), before, "{label}: it was dragged");
        esc_then_let_go(&mut harness, at);
        assert_eq!(document(&harness), before, "{label}");
        assert_eq!(w(&harness).document.undo_steps(), steps, "{label}: no step");
        assert_eq!(w(&harness).document.selection(), [id], "{label}: selected");
        // And the next Esc is what Esc always was: it deselects.
    }
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert_eq!(w(&harness).document.selection(), []);
}

#[test]
fn esc_leaves_the_steps_before_the_drag_alone() {
    let mut harness = fresh();
    let id = cube(&harness);
    harness.state_mut().workbench.document.set_selection([id]);
    harness.run_steps(3);
    // One drag kept, the next called off.
    let at = drag_until(&mut harness, "Position X", vec2(60.0, 0.0));
    button(&mut harness, at, false);
    harness.run_steps(3);
    let steps = w(&harness).document.undo_steps();
    let kept = w(&harness).document.scene().object(id).unwrap().transform;
    assert_ne!(kept.position.x, 0.0);
    let at = drag_until(&mut harness, "Position X", vec2(60.0, 0.0));
    esc_then_let_go(&mut harness, at);
    assert_eq!(w(&harness).document.undo_steps(), steps);
    let now = w(&harness).document.scene().object(id).unwrap().transform;
    assert_eq!(now, kept);
}

#[test]
fn esc_puts_a_brushs_number_and_the_colour_back() {
    let mut harness = painting_the_cube();
    let before = w(&harness).attributes.brush;
    let at = drag_until(&mut harness, "Brush flow", vec2(-60.0, 0.0));
    assert_ne!(w(&harness).attributes.brush, before);
    esc_then_let_go(&mut harness, at);
    assert_eq!(w(&harness).attributes.brush, before);
    assert_eq!(w(&harness).mode, Mode::Paint, "still painting");
    // The colour wheel: a press jumps to the mouse, so Esc matters more.
    harness.get_by_label(crate::paint_bar::COLOUR_LABEL).click();
    harness.run_steps(4);
    let wheel = crate::attributes::colour_picker::WHEEL_LABEL;
    let colour = w(&harness).attributes.brush.brush.color;
    let at = drag_until(&mut harness, wheel, vec2(25.0, 25.0));
    assert_ne!(w(&harness).attributes.brush.brush.color, colour);
    esc_then_let_go(&mut harness, at);
    assert_eq!(w(&harness).attributes.brush.brush.color, colour);
    assert!(harness.query_by_label(wheel).is_some(), "the picker stays");
}
