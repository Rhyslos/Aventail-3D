//! Merge down (decision 0358): as it looks, or asked first.

use super::heavy_check::H;
use super::paint_layers_tests::{painting_the_cube, press, set};
use crate::paint_layers::merging::{MERGE_ANYWAY, MERGE_CANCEL, MERGE_TITLE};
use egui_kittest::kittest::Queryable;
use paint::{Blend, Layer, TextureSet};

/// The cube with a wood fill, a shade that multiplies and a red fill, the
/// top one chosen.
pub(super) fn three_layers() -> H {
    let mut harness = painting_the_cube();
    let mut three = TextureSet::new(128).unwrap();
    let mut shade = Layer::fill("Shade", [120, 120, 160, 255]);
    shade.blend = Blend::Multiply;
    three.layers = vec![
        Layer::fill("Wood", [150, 100, 60, 255]),
        shade,
        Layer::fill("Red", [200, 20, 20, 255]),
    ];
    let bench = &mut harness.state_mut().workbench;
    let doc = bench.document_mut();
    let mut texture = doc.scene().texture();
    texture.size = 128;
    doc.execute(scene::Command::SetTexture(texture)).unwrap();
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(three),
    })
    .unwrap();
    bench.paint_layers.choose("Default", vec![2], false);
    harness.run();
    harness
}

fn steps(harness: &H) -> usize {
    harness.state().workbench.document().undo_steps()
}

#[test]
fn a_merge_that_changes_the_look_asks_and_takes_one_step() {
    let mut harness = three_layers();
    let (before, was) = (set(&harness), steps(&harness));
    press(&mut harness, "Merge down");
    assert!(harness.query_by_label(MERGE_TITLE).is_some());
    let told = harness.query_by_label_contains("Multiply");
    assert!(told.is_some(), "it says what it takes on");
    assert_eq!(set(&harness), before, "nothing yet");
    harness.get_by_label(MERGE_CANCEL).click();
    harness.run();
    assert!(harness.query_by_label(MERGE_TITLE).is_none());
    assert_eq!((set(&harness), steps(&harness)), (before.clone(), was));
    // Esc cancels too, and doesn't leave the page.
    press(&mut harness, "Merge down");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(set(&harness), before);
    let mode = harness.state().workbench.mode;
    assert_eq!(mode, crate::palette::Mode::Paint);

    press(&mut harness, "Merge down");
    harness.get_by_label(MERGE_ANYWAY).click();
    harness.run();
    let merged = set(&harness);
    assert_eq!(merged.layers.len(), 2);
    assert_eq!(
        (merged.layers[1].name.as_str(), merged.layers[1].blend),
        ("Shade", Blend::Multiply)
    );
    assert_eq!(steps(&harness), was + 1);
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert_eq!(set(&harness), before);
}

#[test]
fn a_merge_that_keeps_the_look_asks_nothing() {
    let mut harness = three_layers();
    let bench = &mut harness.state_mut().workbench;
    bench.paint_layers.choose("Default", vec![1], false);
    harness.run();
    let look = |set: &TextureSet| paint::composite::flatten(&set.layers, set.size).unwrap();
    let before = look(&set(&harness));
    press(&mut harness, "Merge down");
    assert!(harness.query_by_label(MERGE_TITLE).is_none());
    assert_eq!(set(&harness).layers.len(), 2);
    let (a, b) = (before.pixel(9, 9), look(&set(&harness)).pixel(9, 9));
    assert!((0..4).all(|c| a[c].abs_diff(b[c]) <= 1), "{a:?} {b:?}");
}

/// Another change while it asks: the merge was made from what is no more.
#[test]
fn the_question_goes_when_the_project_changes() {
    let mut harness = three_layers();
    press(&mut harness, "Merge down");
    harness.state_mut().workbench.document_mut().undo().unwrap();
    harness.run();
    assert!(harness.query_by_label(MERGE_TITLE).is_none());
}
