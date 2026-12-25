//! Typing into the app's number fields (decision 0321): what the December
//! 2026 review tried in the running app (its U3, U4 and U9), and the ways
//! typing ends.

use super::tests::{State, fresh};
use super::*;
use egui::{Event, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use glam::Vec3;
use scene::{ObjectId, Transform};

type H = Harness<'static, State>;

/// A window with a cube of a metre, selected.
fn selected_cube() -> (H, ObjectId) {
    let mut harness = fresh();
    let id = harness.state().workbench.document().scene().children(None)[0];
    harness
        .state_mut()
        .workbench
        .document_mut()
        .set_selection([id]);
    harness.run();
    (harness, id)
}

fn transform(harness: &H, id: ObjectId) -> Transform {
    let scene = harness.state().workbench.document().scene();
    scene.object(id).unwrap().transform
}

fn click_at(harness: &mut H, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

/// Clicks the field named `label` and types `text` key by key.
fn type_over(harness: &mut H, label: &str, text: &str) {
    let at = harness.get_by_label(label).rect().center();
    click_at(harness, at);
    for c in text.chars() {
        harness.event(Event::Text(c.to_string()));
        harness.step();
    }
}

fn enter(harness: &mut H) {
    harness.key_press(Key::Enter);
    harness.run();
}

#[test]
fn a_size_starting_with_nought_is_the_size_typed() {
    let (mut harness, id) = selected_cube();
    let steps = harness.state().workbench.document().undo_steps();
    for (text, metres) in [("0.25", 0.25), ("0,5", 0.5), ("2,5", 2.5)] {
        type_over(&mut harness, "Size X", text);
        enter(&mut harness);
        let scale = transform(&harness, id).scale;
        assert!((scale.x - metres).abs() < 1e-5, "{text}: {scale}");
        assert_eq!((scale.y, scale.z), (1.0, 1.0));
    }
    // One undo step for each number typed.
    let now = harness.state().workbench.document().undo_steps();
    assert_eq!(now, steps + 3);
}

#[test]
fn a_length_can_be_typed_in_any_unit() {
    let (mut harness, id) = selected_cube();
    for (text, cm) in [
        ("50cm", 50.0),
        ("5 mm", 0.5),
        ("1.5 m", 150.0),
        ("-2 ft", -60.96),
        ("10in", 25.4),
    ] {
        type_over(&mut harness, "Position Y", text);
        enter(&mut harness);
        let y = transform(&harness, id).position.y;
        assert!((y - cm).abs() < 1e-3, "{text}: {y}");
    }
}

#[test]
fn what_cant_be_read_leaves_the_number_and_the_status_bar_says_so() {
    let (mut harness, id) = selected_cube();
    let before = transform(&harness, id);
    for (label, text) in [
        ("Size X", "50px"),
        ("Position Z", "ten"),
        ("Rotation Z", "45cm"),
        // Not a number that can be used: a shape squashed flat for good.
        ("Size Y", "0"),
    ] {
        harness.state_mut().workbench.note = None;
        type_over(&mut harness, label, text);
        enter(&mut harness);
        assert_eq!(transform(&harness, id), before, "{label}: {text}");
        let note = harness.state().workbench.note.clone().expect(label);
        assert!(note.contains(text), "{note}");
    }
    // Its own sign is fine.
    type_over(&mut harness, "Rotation Z", "45,5°");
    enter(&mut harness);
    let turn = transform(&harness, id).rotation.x.to_degrees();
    assert!((turn - 45.5).abs() < 1e-3, "{turn}");
}

#[test]
fn a_number_typed_belongs_to_what_was_selected_when_it_was_typed() {
    let (mut harness, first) = selected_cube();
    // A second cube just like it, in sight beside it.
    let document = harness.state_mut().workbench.document_mut();
    document
        .execute(scene::Command::Create(scene::ObjectKind::Primitive(
            scene::PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
    let second = document.selection()[0];
    let mut aside = document.scene().object(second).unwrap().transform;
    aside.position = Vec3::new(160.0, 0.0, 0.0);
    document
        .execute(scene::Command::SetTransforms(vec![(second, aside)]))
        .unwrap();
    document.set_selection([first]);
    harness.run();
    type_over(&mut harness, "Size Z", "0,25");
    // Clicked away in the Objects panel: the second is selected.
    let name = harness
        .state()
        .workbench
        .document()
        .scene()
        .object(second)
        .unwrap()
        .name
        .clone();
    let row = harness.get_all_by_label(&name).next().unwrap().rect();
    click_at(&mut harness, row.center());
    assert_eq!(
        harness.state().workbench.document().selection(),
        [second].as_slice()
    );
    assert!((transform(&harness, first).scale.z - 0.25).abs() < 1e-5);
    assert_eq!(transform(&harness, second).scale, Vec3::ONE);
}

#[test]
fn esc_in_a_field_puts_the_old_number_back_and_does_nothing_else() {
    let (mut harness, id) = selected_cube();
    type_over(&mut harness, "Size X", "3");
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(transform(&harness, id).scale, Vec3::ONE);
    let selected = |harness: &H| harness.state().workbench.document().selection().to_vec();
    assert_eq!(selected(&harness), [id], "still selected");
    // Nothing is said, and nothing is to undo.
    let note = harness.state().workbench.note.clone().unwrap_or_default();
    assert!(!note.contains("isn't"), "{note}");
    // The field shows the old number again, ready for a new one.
    type_over(&mut harness, "Size X", "2");
    enter(&mut harness);
    assert!((transform(&harness, id).scale.x - 2.0).abs() < 1e-5);
    // The next Esc does what Esc does.
    harness.key_press(Key::Escape);
    harness.run();
    assert!(selected(&harness).is_empty());
}

#[test]
fn esc_in_a_brush_bars_field_stays_on_the_page() {
    let mut harness = super::paint_layers_tests::painting_the_cube();
    let before = harness.state().workbench.attributes.brush.brush.radius;
    type_over(&mut harness, "Brush size on screen", "77");
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().workbench.mode, Mode::Paint);
    let now = harness.state().workbench.attributes.brush.brush.radius;
    assert_eq!(now, before);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().workbench.mode, Mode::Model);
}

#[test]
fn esc_in_a_windows_field_leaves_the_window_open() {
    let mut harness = super::tests::fresh();
    harness
        .state_mut()
        .workbench
        .open_menu_list(super::menu_lists::MenuList::PackSettings);
    harness.run();
    let before = harness.state().workbench.uv_settings.padding;
    // The padding is the list's first number.
    let field = harness
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| n.accesskit_node().value().is_some_and(|v| v.contains("px")))
        .expect("Padding")
        .rect()
        .center();
    click_at(&mut harness, field);
    harness.event(egui::Event::Text("31".into()));
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().workbench.menu_list.is_some(), "still open");
    assert_eq!(harness.state().workbench.uv_settings.padding, before);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().workbench.menu_list.is_none());
}

#[test]
fn saving_while_typing_saves_the_number_typed() {
    let (mut harness, id) = selected_cube();
    type_over(&mut harness, "Size X", "3");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::S);
    harness.step();
    assert!((transform(&harness, id).scale.x - 3.0).abs() < 1e-5);
}

#[test]
fn a_number_typed_in_a_brush_bar_takes_the_old_ones_place() {
    let mut harness = super::paint_layers_tests::painting_the_cube();
    type_over(&mut harness, "Brush size on screen", "35");
    enter(&mut harness);
    let size = harness.state().workbench.attributes.brush.brush.radius;
    assert_eq!(size, 35.0);
    // With a comma and its sign, too.
    type_over(&mut harness, "Brush flow", "40,5 %");
    enter(&mut harness);
    let flow = harness.state().workbench.attributes.brush.brush.flow;
    assert!((flow - 0.405).abs() < 1e-5, "{flow}");
}
