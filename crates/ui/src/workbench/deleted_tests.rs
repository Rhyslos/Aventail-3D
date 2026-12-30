//! What is deleted from the app rather than from a project can be brought
//! back (F-514): the same thing, in the same place, by a button in the
//! status bar.

use super::super::tests::{State, fresh as harness};
use super::*;
use crate::brush_bar::BrushPreset;
use egui_kittest::kittest::Queryable;

type H = egui_kittest::Harness<'static, State>;

fn brush(name: &str) -> BrushPreset {
    BrushPreset::of(name, &crate::attributes::BrushSettings::default())
}

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

#[test]
fn a_deleted_recipe_comes_back_with_the_button() {
    let mut harness = harness();
    for name in ["Crates", "Barrels", "Rocks"] {
        bench(&mut harness).keep_recipe(super::super::recipes::Kept::App, name);
    }
    let before = bench(&mut harness).saved_recipes.clone();
    bench(&mut harness).delete_recipe(super::super::recipes::Kept::App, "Barrels");
    harness.run();
    assert_eq!(bench(&mut harness).saved_recipes.len(), 2);
    // Other notes come and go; the button stays.
    bench(&mut harness).set_note("Something else.".into());
    harness.run();
    harness.get_by_label("Bring back Barrels").click();
    harness.run();
    assert_eq!(bench(&mut harness).saved_recipes, before);
    assert!(harness.query_by_label("Bring back Barrels").is_none());
}

#[test]
fn a_recipe_of_the_same_name_made_since_is_kept_too() {
    let mut harness = harness();
    let w = bench(&mut harness);
    w.keep_recipe(super::super::recipes::Kept::App, "Crates");
    w.delete_recipe(super::super::recipes::Kept::App, "Crates");
    w.keep_recipe(super::super::recipes::Kept::App, "Crates");
    w.bring_back();
    let names: Vec<&str> = w.saved_recipes.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1]);
}

#[test]
fn a_deleted_brush_comes_back_where_it_was() {
    let mut harness = harness();
    let w = bench(&mut harness);
    w.saved_brushes = ["One", "Two", "Three"].map(brush).to_vec();
    let before = w.saved_brushes.clone();
    w.delete_brush(1);
    assert_eq!(w.saved_brushes.len(), 2);
    assert!(w.note().is_some_and(|n| n.contains("Two")), "it says so");
    w.bring_back();
    assert_eq!(w.saved_brushes, before);
    // Nothing more to bring back, and a place that isn't there is none.
    w.bring_back();
    w.delete_brush(9);
    assert_eq!(w.saved_brushes, before);
    // Only the last one is held.
    w.delete_brush(0);
    w.delete_brush(0);
    w.bring_back();
    assert_eq!(w.saved_brushes, before[1..]);
}

#[test]
fn a_deleted_alpha_comes_back_with_its_file() {
    let folder = std::env::temp_dir().join(format!("deleted-alpha-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut harness = harness();
    let w = bench(&mut harness);
    w.info.alpha_library = Some(folder.clone());
    let alpha = sculpt::Alpha::new(4, 4, (0..16).map(|i| i * 16).collect(), "Moss").unwrap();
    let read = fileio::alphas::packed(&alpha).unwrap();
    let kept = Arc::new(fileio::alphas::keep(&folder, &read).unwrap());
    w.attributes.sculpt.own_alphas = Some(vec![Arc::clone(&kept)]);
    w.attributes.sculpt.alpha = Some(Arc::clone(&kept));
    w.forget_alpha("Moss");
    assert!(!folder.join("Moss.png").exists());
    w.bring_back();
    assert!(folder.join("Moss.png").exists());
    let own = w.attributes.sculpt.own_alphas.clone().unwrap();
    assert_eq!(
        (own.len(), own[0].name(), own[0].key()),
        (1, "Moss", kept.key())
    );
    assert_eq!(
        w.attributes.sculpt.alpha.as_ref().map(|a| a.key()),
        Some(kept.key())
    );
    let _ = std::fs::remove_dir_all(&folder);
}
