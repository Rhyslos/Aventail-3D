//! A key that means two things belongs to the part clicked last or reached
//! with `F6`, wherever the mouse rests (decision 0375).

use super::access_tests::with_cube;
use super::tests::State;
use crate::focus;
use crate::palette::Mode;
use crate::panel::Panel;
use egui::{Key, Modifiers, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, State>;

fn middle(harness: &H, called: &str) -> Pos2 {
    let canvas = egui::accesskit::Role::Canvas;
    harness
        .get_by_role_and_label(canvas, called)
        .rect()
        .center()
}

fn click(harness: &mut H, at: Pos2) {
    harness.hover_at(at);
    harness.run_steps(2);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(3);
}

/// Gives the view of `panel` the keys, with `F6`: nothing is selected or let
/// go of on the way, as a click might.
pub(super) fn give_the_keys(harness: &mut H, panel: Panel) {
    for _ in 0..30 {
        if keys(harness) == Some(panel) && focus::on_a_view(&harness.ctx) {
            return;
        }
        harness.key_press(focus::NEXT_PART);
        harness.run_steps(3);
    }
    panic!("F6 never came to {panel:?}");
}

fn keys(harness: &H) -> Option<Panel> {
    focus::keys_go_to(&harness.ctx)
}

fn note(harness: &H) -> String {
    harness.state().workbench.note().unwrap_or("").to_string()
}

/// Polygons mode in the UV Edit layout, the cube's polygons chosen.
fn uv_page() -> H {
    let mut harness = with_cube(Mode::Uv);
    harness.key_press(Key::Num3);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(3);
    harness
}

#[test]
fn a_layout_opens_with_the_keys_in_its_main_part() {
    assert_eq!(keys(&with_cube(Mode::Model)), Some(Panel::Viewport));
    assert_eq!(keys(&with_cube(Mode::Uv)), Some(Panel::UvEditor));
    assert_eq!(keys(&with_cube(Mode::Paint)), Some(Panel::Viewport));
    let graph = super::material_mode_tests::page();
    assert_eq!(keys(&graph), Some(Panel::MaterialGraph));
}

/// Opened from the search, with the keyboard on the view, another layout has
/// it on its own main view.
#[test]
fn the_keyboard_goes_along_to_another_layout() {
    let mut harness = with_cube(Mode::Model);
    give_the_keys(&mut harness, Panel::Viewport);
    harness.key_press(Key::Space);
    harness.run_steps(4);
    harness.event(egui::Event::Text("uv edit layout".into()));
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(12);
    assert_eq!(keys(&harness), Some(Panel::UvEditor));
    assert!(focus::on_a_view(&harness.ctx));
}

/// X with the mouse over the view, the UV Editor clicked last: it cuts the
/// UVs apart all the same (F-901). The other way round it takes the slit.
#[test]
fn x_belongs_to_the_part_clicked_last() {
    let mut harness = uv_page();
    let (view, uvs) = (
        middle(&harness, crate::VIEWPORT_LABEL),
        middle(&harness, crate::uv_editor::UV_EDITOR_LABEL),
    );
    click(&mut harness, uvs);
    assert_eq!(keys(&harness), Some(Panel::UvEditor));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.hover_at(view);
    harness.run_steps(3);
    assert_eq!(
        keys(&harness),
        Some(Panel::UvEditor),
        "the mouse is no click"
    );
    let tool = harness.state().workbench.tool;
    harness.key_press(Key::X);
    harness.run_steps(3);
    assert_eq!(harness.state().workbench.tool, tool, "no slit");
    click(&mut harness, view);
    assert_eq!(keys(&harness), Some(Panel::Viewport));
    harness.hover_at(uvs);
    harness.run_steps(3);
    harness.key_press(Key::X);
    harness.run_steps(3);
    let tool = harness.state().workbench.tool;
    assert_eq!(tool, crate::transforming::Tool::Slit);
}

/// Said once, kindly, and not again; and never to somebody whose mouse rests
/// where the keys go.
#[test]
fn it_is_said_once_that_a_key_went_elsewhere() {
    let mut harness = uv_page();
    let (view, uvs) = (
        middle(&harness, crate::VIEWPORT_LABEL),
        middle(&harness, crate::uv_editor::UV_EDITOR_LABEL),
    );
    click(&mut harness, uvs);
    harness.key_press(Key::H);
    harness.run_steps(3);
    assert!(!note(&harness).contains("clicked last"), "nothing to say");
    harness.hover_at(view);
    harness.run_steps(3);
    harness.key_press(Key::H);
    harness.run_steps(3);
    let said = note(&harness);
    assert!(said.starts_with("H went to UV Editor"), "{said}");
    assert!(said.contains("Viewport"), "{said}");
    harness.state_mut().workbench.set_note("else".into());
    harness.key_press(Key::H);
    harness.run_steps(3);
    assert_eq!(note(&harness), "else", "once is enough");
}

/// A key that means the same everywhere is nothing to talk about, nor is a
/// letter typed in a field.
#[test]
fn nothing_is_said_of_other_keys() {
    let mut harness = uv_page();
    let (view, uvs) = (
        middle(&harness, crate::VIEWPORT_LABEL),
        middle(&harness, crate::uv_editor::UV_EDITOR_LABEL),
    );
    click(&mut harness, uvs);
    harness.hover_at(view);
    harness.run_steps(3);
    for key in [Key::W, Key::Num2, Key::Q] {
        harness.key_press(key);
        harness.run_steps(3);
        assert!(!note(&harness).contains("clicked last"), "{key:?}");
    }
}

/// `F6` gives a part the keys as a click does.
#[test]
fn f6_gives_a_part_the_keys() {
    let mut harness = uv_page();
    let mut seen = Vec::new();
    for _ in 0..16 {
        harness.key_press(focus::NEXT_PART);
        harness.run_steps(3);
        seen.push(keys(&harness).unwrap());
    }
    for panel in [
        Panel::Viewport,
        Panel::UvEditor,
        Panel::Attributes,
        Panel::Objects,
    ] {
        assert!(seen.contains(&panel), "{panel:?} in {seen:?}");
    }
}

/// On the Material page: Space finds boxes while the graph has the keys,
/// commands after a click in Attributes, wherever the mouse is.
#[test]
fn space_on_the_material_page() {
    let mut harness = super::material_mode_tests::page();
    let graph = middle(&harness, crate::material::CANVAS_LABEL);
    let beside = harness.get_by_label("Attributes panel").rect().center();
    click(&mut harness, beside);
    harness.hover_at(graph);
    harness.run_steps(3);
    harness.key_press(Key::Space);
    harness.run_steps(3);
    assert!(harness.state().workbench.is_search_open());
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    // The empty top left corner of the canvas.
    let canvas = egui::accesskit::Role::Canvas;
    let corner = harness
        .get_by_role_and_label(canvas, crate::material::CANVAS_LABEL)
        .rect();
    click(&mut harness, corner.left_top() + egui::vec2(12.0, 12.0));
    harness.hover_at(beside);
    harness.run_steps(3);
    harness.key_press(Key::Space);
    harness.run_steps(3);
    assert!(!harness.state().workbench.is_search_open());
    let canvas = &harness.state_mut().workbench.material().canvas;
    assert!(canvas.search.is_some(), "the boxes' search");
}
