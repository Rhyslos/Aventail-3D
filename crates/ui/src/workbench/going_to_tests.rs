//! To a panel or a field by its name, from the search (decision 0375).

use super::access_tests::with_cube;
use super::tests::State;
use crate::focus;
use crate::layout;
use crate::palette::Mode;
use crate::panel::Panel;
use egui::accesskit::Role;
use egui::{Event, Key};
use egui_kittest::Harness;

type H = Harness<'static, State>;

/// Space, `words`, Enter; what has the keyboard then: its kind and name.
fn search_for(harness: &mut H, words: &str) -> (Role, String) {
    // (To the view first: in a number Space is a space, on a button it
    // presses that.)
    if focus::in_use(&harness.ctx) {
        harness.key_press(Key::Escape);
        harness.run_steps(3);
    }
    harness.key_press(Key::Space);
    harness.run_steps(4);
    harness.event(Event::Text(words.into()));
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(12);
    assert!(!harness.state().workbench.is_search_open());
    here(harness)
}

fn here(harness: &H) -> (Role, String) {
    let id = harness.ctx.memory(|m| m.focused());
    let id = id.map(|id| u64::from(id.accesskit_id()));
    let all = super::access_tests::heard(harness);
    let on = all.into_iter().find(|h| Some(h.id) == id);
    on.map_or((Role::Unknown, String::new()), |h| (h.role, h.name))
}

#[test]
fn a_field_is_found_by_its_name_and_takes_a_number() {
    let mut harness = with_cube(Mode::Model);
    let there = search_for(&mut harness, "go to position x");
    assert_eq!(there, (Role::SpinButton, "Position X".into()));
    harness.event(Event::Text("3".into()));
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    let workbench = &harness.state().workbench;
    let cube = workbench.document().selection()[0];
    let scene = workbench.document().scene();
    // (The scene counts in centimetres.)
    let x = scene.object(cube).unwrap().transform.position.x;
    assert!((x - 300.0).abs() < 1e-2, "{x}");
}

#[test]
fn the_brushs_size_is_found_on_the_paint_page() {
    let mut harness = with_cube(Mode::Paint);
    let (role, name) = search_for(&mut harness, "brush size");
    assert!(
        matches!(role, Role::SpinButton | Role::Slider),
        "{role:?} {name}"
    );
    assert!(name.contains("ize"), "{name}");
}

#[test]
fn a_panel_is_gone_to_from_behind_another() {
    let mut harness = with_cube(Mode::Model);
    let dock = &mut harness.state_mut().workbench.dock;
    layout::show_beside_coordinates(dock, Panel::Scripts);
    layout::show_tab(dock, Panel::Scripts);
    harness.run_steps(3);
    // A field in the panel that is hidden now.
    let there = search_for(&mut harness, "go to rotation z");
    assert_eq!(there, (Role::SpinButton, "Rotation Z".into()));
    for (words, panel) in [
        ("go to objects", Panel::Objects),
        ("go to attributes", Panel::Attributes),
        ("go to scripts", Panel::Scripts),
        ("go to uv editor", Panel::UvEditor),
        ("go to viewport", Panel::Viewport),
    ] {
        search_for(&mut harness, words);
        assert_eq!(focus::keys_go_to(&harness.ctx), Some(panel), "{words}");
    }
}

/// With nothing selected there is no position: the panel is gone to, and it
/// is said.
#[test]
fn a_field_that_cant_be_used_leads_to_its_panel() {
    let mut harness = with_cube(Mode::Model);
    harness
        .state_mut()
        .workbench
        .document_mut()
        .clear_selection();
    harness.run_steps(3);
    search_for(&mut harness, "go to position x");
    harness.run_steps(12);
    let panel = focus::keys_go_to(&harness.ctx);
    assert_eq!(panel, Some(Panel::Coordinates));
    let note = harness.state().workbench.note().unwrap_or("");
    assert!(
        note.starts_with("Position X can't be changed now"),
        "{note}"
    );
}
