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

#[test]
fn graphs_and_boxes_of_the_library_come_back_where_they_were() {
    use crate::material::library::Kept;
    let mut harness = harness();
    let w = bench(&mut harness);
    for name in ["Stone", "Wood", "Moss"] {
        let graph = matgraph::Graph::new(name);
        let own = Vec::new();
        let file = fileio::graph_file::GraphFile { graph, own };
        w.material.keep_graph(file).unwrap();
    }
    let names = |w: &Workbench| -> Vec<String> {
        let all = w.material.library_graphs.iter();
        all.map(|g| g.name().to_string()).collect()
    };
    let before = w.graph_library();
    let wood = crate::material::library::ItemId::LibraryGraph("Wood".into());
    let mut document = w.document.clone();
    let mut note = None;
    w.material.remove_item(&mut document, &wood, &mut note);
    assert_eq!(names(w), ["Stone", "Moss"]);
    harness.run();
    harness.get_by_label("Bring back Wood").click();
    harness.run();
    let w = bench(&mut harness);
    assert_eq!(w.graph_library(), before);
    // One kept under its name since isn't replaced without a word.
    w.material.remove_item(&mut document, &wood, &mut note);
    let (at, kept) = w.material.taken_out.take().unwrap();
    let Kept::Graph(graph) = kept.clone() else {
        panic!("a graph")
    };
    w.material.keep_graph(graph.file.clone()).unwrap();
    w.deleted_for_now(TakenOut::Library(at, kept));
    w.bring_back();
    assert!(w.note().unwrap().contains("one of that name again"));
    assert!(w.last_deleted.is_some(), "still held");
    assert_eq!(names(w).len(), 3);
}

#[test]
fn a_box_taken_out_on_the_shelf_comes_back() {
    let own = matgraph::OwnBox {
        id: "own:1".into(),
        name: "Rust".into(),
        about: String::new(),
        picture: None,
        inner: Arc::new(matgraph::Graph::new("Rust")),
        inputs: Vec::new(),
        outputs: Vec::new(),
        sliders: Vec::new(),
        tags: Vec::new(),
    };
    let main = Arc::new(own);
    let file = fileio::own_box_file::BoxFile {
        main: Arc::clone(&main),
        boxes: vec![main],
    };
    let mut harness = harness();
    let w = bench(&mut harness);
    w.material.library = vec![file.clone()];
    assert_eq!(w.material.take_box_out(0), "Rust");
    assert!(w.material.library.is_empty());
    harness.run();
    harness.get_by_label("Bring back Rust").click();
    harness.run();
    assert_eq!(bench(&mut harness).material.library, [file]);
}
