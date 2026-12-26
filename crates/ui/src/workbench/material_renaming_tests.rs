//! Renaming a painted material in Attributes keeps its paint on the model
//! (decision 0335).

use super::brushing_tests::{on_screen, stroke};
use super::material_renaming::{KEEP_OWN, SHARE, TAKEN_TITLE};
use super::paint_layers_tests::painting_the_cube;
use super::tests::State;
use super::*;
use crate::objects::DocRequest;
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use glam::Vec3;

type H = egui_kittest::Harness<'static, State>;

/// The cube with a stroke on its front.
fn painted_cube() -> H {
    let mut harness = painting_the_cube();
    let a = on_screen(&harness, Vec3::new(-20.0, -50.0, 50.0));
    let b = on_screen(&harness, Vec3::new(20.0, -50.0, 60.0));
    stroke(&mut harness, a, b, Modifiers::NONE, PointerButton::Primary);
    // Attributes in front of the Paint tab beside it.
    let dock = &mut harness.state_mut().workbench.dock;
    let tab = dock.find_tab(&crate::panel::Panel::Attributes).unwrap();
    dock.set_active_tab(tab).unwrap();
    harness.run();
    harness
}

/// Types `name` as the shown shape's material `was`.
fn type_name(harness: &mut H, was: &str, name: &str) {
    let field = format!("Material 1 name ({was})");
    harness.get_by_label(&field).focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    harness.get_by_label(&field).type_text(name);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// Whether the first shape drawn shows paint.
fn shows_paint(harness: &H) -> bool {
    let scene = &harness.state().renderer.drawn.last().unwrap().scene;
    let key = scene.items[0].textures[0];
    key != 0 && scene.textures.iter().any(|t| t.key == key)
}

fn names(harness: &H) -> Vec<String> {
    let paint = harness.state().workbench.document().scene().paint();
    paint.sets().map(|(name, _)| name.to_string()).collect()
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

#[test]
fn a_renamed_material_still_shows_its_paint() {
    let mut harness = painted_cube();
    assert!(shows_paint(&harness));
    let steps = harness.state().workbench.document().undo_steps();
    type_name(&mut harness, "Default", "Wood");
    assert!(shows_paint(&harness));
    assert_eq!(names(&harness), ["Wood"]);
    assert!(note(&harness).contains("came along to Wood"));
    let doc = harness.state().workbench.document();
    assert_eq!(doc.undo_steps(), steps + 1);
    // The next stroke goes on the same layer.
    let a = on_screen(&harness, Vec3::new(-20.0, -50.0, 30.0));
    let b = on_screen(&harness, Vec3::new(20.0, -50.0, 30.0));
    stroke(&mut harness, a, b, Modifiers::NONE, PointerButton::Primary);
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Wood").unwrap();
    assert_eq!((set.layers.len(), set.layers[0].strokes.len()), (1, 2));
    for _ in 0..2 {
        harness
            .state_mut()
            .workbench
            .carry_out(vec![DocRequest::Undo]);
    }
    harness.run();
    assert_eq!(names(&harness), ["Default"]);
    assert!(shows_paint(&harness));
}

/// Gives the project a painted material called Steel, on no shape shown.
fn steel(harness: &mut H) {
    let mut set = paint::TextureSet::new(256).unwrap();
    set.layers
        .push(paint::Layer::fill("Base", [90, 90, 99, 255]));
    let command = Command::SetTextureSet {
        material: "Steel".into(),
        set: Some(set),
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(command).unwrap();
    harness.run();
}

#[test]
fn a_name_painted_already_is_asked_about() {
    let mut harness = painted_cube();
    steel(&mut harness);
    let steps = harness.state().workbench.document().undo_steps();
    // Cancelled: as it was.
    type_name(&mut harness, "Default", "Steel");
    harness.get_by_label(TAKEN_TITLE);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label(TAKEN_TITLE).is_none());
    let doc = harness.state().workbench.document();
    assert_eq!(doc.undo_steps(), steps, "{:?}", doc.undo_label());
    harness.get_by_label("Material 1 name (Default)");
    // Its own paint kept, under a name of its own.
    type_name(&mut harness, "Default", "Steel");
    harness.get_by_label(KEEP_OWN).click();
    harness.run();
    assert_eq!(names(&harness), ["Steel", "Steel 2"]);
    assert!(shows_paint(&harness));
    // Sharing the other's: its own stays in the project.
    type_name(&mut harness, "Steel 2", "Steel");
    harness.get_by_label(SHARE).click();
    harness.run();
    assert_eq!(names(&harness), ["Steel", "Steel 2"]);
    assert!(note(&harness).contains("Its own is kept under Steel 2"));
    harness.get_by_label("Material 1 name (Steel)");
}
