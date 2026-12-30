//! What is told of the canvases, the numbers that are dragged and the
//! colours, and that it changes with what is done.

use super::super::paint_layers_tests::{painting_the_cube, press};
use super::super::tests::fresh;
use super::H;
use crate::attributes::colour_picker::{TAKE_COLOUR_OUT, USE_COLOUR};
use crate::palette::Mode;
use egui::accesskit::{Action, ActionData, ActionRequest, Role, TreeId};
use egui_kittest::kittest::{NodeT, Queryable};

/// What the canvas called `name` says it shows.
fn about(harness: &H, name: &str) -> String {
    let canvas = harness.get_by_role_and_label(Role::Canvas, name);
    let canvas = canvas.accesskit_node();
    canvas.data().description().unwrap_or_default().to_string()
}

#[test]
fn the_3d_view_says_what_is_chosen_in_it() {
    let mut harness = fresh();
    let view = crate::VIEWPORT_LABEL;
    let said = about(&harness, view);
    assert!(said.contains("Model mode"), "{said}");
    assert!(
        said.contains("Nothing is chosen; the scene has 1 object."),
        "{said}"
    );
    let doc = harness.state_mut().workbench.document_mut();
    let cube = doc.scene().walk()[0].0;
    doc.set_selection([cube]);
    harness.run();
    let said = about(&harness, view);
    assert!(said.contains("Chosen: Cube (cube)."), "{said}");
    assert!(said.contains("1 m wide, 1 m deep, 1 m high"), "{said}");
    harness.state_mut().workbench.mode = Mode::Polygons;
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    let said = about(&harness, view);
    assert!(said.contains("6 polygons"), "{said}");
    // It is there to be asked for, and never breaks in.
    let canvas = harness.get_by_role_and_label(Role::Canvas, view);
    assert_eq!(canvas.accesskit_node().live(), egui::accesskit::Live::Off);
}

/// Asks the number called `name` for `action`, as a screen reader's or a
/// speech program's own command does.
fn ask(harness: &mut H, name: &str, action: Action, data: Option<ActionData>) {
    let id = harness.get_by_label(name).accesskit_node().locate().0;
    harness.event(egui::Event::AccessKitActionRequest(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: id,
        data,
    }));
    harness.run();
}

#[test]
fn a_number_that_is_dragged_can_be_set_by_a_helper() {
    let mut harness = painting_the_cube();
    let flow = |h: &H| h.state().workbench.attributes.brush.brush.flow;
    let told = |h: &H| {
        let node = h.get_by_label("Brush flow");
        let node = node.accesskit_node();
        (node.value(), node.numeric_value())
    };
    ask(
        &mut harness,
        "Brush flow",
        Action::SetValue,
        Some(ActionData::NumericValue(40.0)),
    );
    assert!((flow(&harness) - 0.4).abs() < 1e-3, "{}", flow(&harness));
    assert_eq!(told(&harness).0.as_deref(), Some("40%"));
    ask(&mut harness, "Brush flow", Action::Increment, None);
    assert!(flow(&harness) > 0.4);
    ask(&mut harness, "Brush flow", Action::Decrement, None);
    ask(&mut harness, "Brush flow", Action::Decrement, None);
    assert!(flow(&harness) < 0.4);
    // Past its end it stays at its end.
    ask(
        &mut harness,
        "Brush flow",
        Action::SetValue,
        Some(ActionData::NumericValue(900.0)),
    );
    assert_eq!(flow(&harness), 1.0);
    assert_eq!(told(&harness).1, Some(100.0));
}

#[test]
fn a_right_click_on_a_palettes_colour_asks_what_to_do() {
    let mut harness = painting_the_cube();
    let set = |h: &mut H, c: [u8; 4]| {
        h.state_mut().workbench.attributes.brush.brush.color = c;
        h.run();
    };
    let kept = |h: &H| {
        let paint = h.state().workbench.document().scene().paint();
        paint
            .palettes()
            .iter()
            .map(|p| p.colours.len())
            .sum::<usize>()
    };
    set(&mut harness, [200, 10, 10, 255]);
    press(&mut harness, crate::colour_shelf::COLOURS_TAB);
    press(&mut harness, crate::colour_shelf::ADD_LABEL);
    assert_eq!(kept(&harness), 1);
    set(&mut harness, [0, 0, 0, 255]);
    let red = crate::colour_words::named([200, 10, 10]);
    assert_eq!(red, "red, #C80A0A");
    // A right click, or a finger held on it a little too long, takes
    // nothing away by itself.
    harness.get_by_label(&red).click_secondary();
    harness.run();
    assert_eq!(kept(&harness), 1);
    press(&mut harness, USE_COLOUR);
    let now = harness.state().workbench.attributes.brush.brush.color;
    assert_eq!(now[..3], [200, 10, 10]);
    harness.get_by_label(&red).click_secondary();
    harness.run();
    press(&mut harness, TAKE_COLOUR_OUT);
    assert_eq!(kept(&harness), 0);
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert_eq!(kept(&harness), 1, "one step takes it back");
}

#[test]
fn modes_and_layouts_say_which_one_is_on() {
    let mut harness = fresh();
    let on = |h: &H, name: &str| {
        let node = h.get_by_role_and_label(Role::Button, name);
        node.accesskit_node().toggled()
    };
    use egui::accesskit::Toggled;
    assert_eq!(on(&harness, "Model mode"), Some(Toggled::True));
    assert_eq!(on(&harness, "Points mode"), Some(Toggled::False));
    harness.state_mut().workbench.mode = Mode::Points;
    harness.run();
    assert_eq!(on(&harness, "Model mode"), Some(Toggled::False));
    assert_eq!(on(&harness, "Points mode"), Some(Toggled::True));
    assert_eq!(on(&harness, "Standard"), Some(Toggled::True));
    assert_eq!(on(&harness, "Paint"), Some(Toggled::False));
}
