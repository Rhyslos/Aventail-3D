//! Undo and redo stay whole whatever made layers' pixels land in between
//! (the December 2026 review): each kind of result worked out after a
//! change (graph fills, Seam blend layers, gradients) with undo, redo and
//! new work before it lands.

use super::paint_graph_tests::{add_graph_fill, moss_on_top, top_fill, wait, with_graph};
use super::paint_layers_tests::set;
use super::seam_blend_tests::{blending_the_cube, click, seams_in_view, top_blend};
use egui::Modifiers;
use matgraph::{BoxId, GraphEdit, GraphId, SettingValue};
use scene::Command;

type H = egui_kittest::Harness<'static, super::tests::State>;

fn document(harness: &mut H) -> &mut scene::Document {
    harness.state_mut().workbench.document_mut()
}

/// Changes the moss's colour in the graph, not waiting for the layer.
fn moss_colour(harness: &mut H, id: GraphId, colour: [f32; 3]) {
    let edit = GraphEdit::SetSetting {
        node: BoxId(4),
        key: "colour".into(),
        value: SettingValue::Colour(colour),
    };
    document(harness)
        .execute(Command::EditGraph { id, edit })
        .unwrap();
}

/// Adds an empty paint layer called `name` on top.
fn add_layer(harness: &mut H, name: &str) {
    let mut layers = set(harness);
    let blank = paint::Image::new(layers.size).unwrap();
    layers.layers.push(paint::Layer::paint(name, blank));
    document(harness)
        .execute(Command::SetTextureSet {
            material: "Default".into(),
            set: Some(layers),
        })
        .unwrap();
}

fn layer_names(harness: &H) -> Vec<String> {
    let set = set(harness);
    set.layers.iter().map(|l| l.name.clone()).collect()
}

/// The pixels of the layer called `name`.
fn pixels(harness: &H, name: &str) -> paint::Image {
    let set = set(harness);
    let layer = set.layers.iter().find(|l| l.name == name).unwrap();
    layer.image().unwrap().clone()
}

#[test]
fn a_graph_fill_made_after_an_undo_leaves_redo_working() {
    let (mut harness, id) = with_graph(moss_on_top());
    add_graph_fill(&mut harness, id);
    wait(&mut harness);
    // Two changes at once, so the layer is made for the second only.
    moss_colour(&mut harness, id, [0.9, 0.1, 0.1]);
    moss_colour(&mut harness, id, [0.1, 0.1, 0.9]);
    wait(&mut harness);
    let second = pixels(&harness, "Moss");
    let steps = document(&mut harness).undo_steps();
    // Back to the first, whose pixels are made now.
    assert!(document(&mut harness).undo().is_some());
    wait(&mut harness);
    let first = pixels(&harness, "Moss");
    assert_ne!(first, second);
    assert_eq!(document(&mut harness).redo_steps(), 1);
    // Redo and undo go to and fro as often as wanted.
    for _ in 0..2 {
        assert!(document(&mut harness).redo().is_some());
        wait(&mut harness);
        assert_eq!(pixels(&harness, "Moss"), second);
        assert_eq!(document(&mut harness).redo_steps(), 0);
        assert_eq!(document(&mut harness).undo_steps(), steps);
        assert!(document(&mut harness).undo().is_some());
        wait(&mut harness);
        assert_eq!(pixels(&harness, "Moss"), first);
    }
}

#[test]
fn a_layer_undone_while_a_graph_fill_is_made_can_be_redone() {
    let (mut harness, id) = with_graph(moss_on_top());
    add_graph_fill(&mut harness, id);
    // More work before the fill is made.
    add_layer(&mut harness, "My painting");
    wait(&mut harness);
    assert!(document(&mut harness).undo().is_some());
    wait(&mut harness);
    assert_eq!(layer_names(&harness), ["Moss"]);
    assert_ne!(top_fill(&harness).made, 0);
    assert!(document(&mut harness).redo().is_some());
    wait(&mut harness);
    assert_eq!(layer_names(&harness), ["Moss", "My painting"]);
    let made = pixels(&harness, "Moss");
    assert!(made.painted_tiles() > 0, "and the fill is made there too");
}

#[test]
fn new_work_after_an_undo_and_a_result_undoes_exactly() {
    let (mut harness, id) = with_graph(moss_on_top());
    add_graph_fill(&mut harness, id);
    moss_colour(&mut harness, id, [0.9, 0.1, 0.1]);
    moss_colour(&mut harness, id, [0.1, 0.1, 0.9]);
    wait(&mut harness);
    document(&mut harness).undo().unwrap();
    wait(&mut harness);
    let red = pixels(&harness, "Moss");
    // New work: what could be redone is forgotten, as ever.
    add_layer(&mut harness, "New");
    assert_eq!(document(&mut harness).redo_steps(), 0);
    moss_colour(&mut harness, id, [0.9, 0.9, 0.1]);
    wait(&mut harness);
    // All the way back and all the way forward, results landing at each
    // step.
    document(&mut harness).undo().unwrap();
    wait(&mut harness);
    assert_eq!(pixels(&harness, "Moss"), red);
    document(&mut harness).undo().unwrap();
    wait(&mut harness);
    assert_eq!(layer_names(&harness), ["Moss"]);
    while document(&mut harness).undo().is_some() {
        wait_if_painted(&mut harness);
    }
    assert_eq!(document(&mut harness).undo_steps(), 0);
    while document(&mut harness).redo_steps() > 0 {
        assert!(document(&mut harness).redo().is_some());
        wait_if_painted(&mut harness);
    }
    assert_eq!(layer_names(&harness), ["Moss", "New"]);
}

/// Waits for results (or only a frame, with nothing painted).
fn wait_if_painted(harness: &mut H) {
    let painted = !document(harness).scene().paint().is_empty();
    if painted {
        wait(harness);
    } else {
        harness.step();
    }
}

#[test]
fn a_seam_blend_made_after_an_undo_leaves_redo_working() {
    let mut harness = blending_the_cube();
    let seams = seams_in_view(&harness);
    let on = |harness: &H, seam: &paint::seams::Seam| {
        super::modelling_tests::on_screen(harness, (seam.ends[0] + seam.ends[1]) / 2.0)
    };
    let first = on(&harness, &seams[0]);
    click(&mut harness, first, Modifiers::NONE);
    let marked = top_blend(&harness).unwrap().seams;
    // Another line and a layer, whether or not the first is made yet.
    let other = seams
        .iter()
        .find(|s| !marked.iter().any(|f| f.points == s.points))
        .unwrap();
    let second = on(&harness, other);
    click(&mut harness, second, Modifiers::SHIFT);
    let both = top_blend(&harness).unwrap().seams;
    assert!(both.len() > marked.len());
    // The undo lands before the blend of both is made; then the blend of
    // the first is made.
    document(&mut harness).undo().unwrap();
    wait(&mut harness);
    let one = top_blend(&harness).unwrap();
    assert_eq!(one.seams, marked);
    assert_ne!(one.made, 0);
    assert!(document(&mut harness).redo().is_some());
    wait(&mut harness);
    let blend = top_blend(&harness).unwrap();
    assert_eq!(blend.seams, both);
    assert_ne!(blend.made, 0);
    assert_ne!(blend.made, one.made, "made for both lines");
    document(&mut harness).undo().unwrap();
    wait(&mut harness);
    assert_eq!(top_blend(&harness).unwrap(), one);
}

#[test]
fn a_gradient_made_after_an_undo_leaves_redo_working() {
    let (mut harness, _) = with_graph(moss_on_top());
    let mut layers = paint::TextureSet::new(64).unwrap();
    let mut layer = paint::Layer::paint("Gradient", paint::Image::new(64).unwrap());
    layer.gradient = Some(paint::Gradient::default());
    layers.layers.push(layer);
    document(&mut harness)
        .execute(Command::SetTextureSet {
            material: "Default".into(),
            set: Some(layers),
        })
        .unwrap();
    // Undone before the gradient is made; it is made then.
    add_layer(&mut harness, "Above");
    document(&mut harness).undo().unwrap();
    let panel = &mut harness.state_mut().workbench.paint_layers;
    panel.gradients_to_make.push("Default".into());
    harness.run();
    let made = pixels(&harness, "Gradient");
    assert!(made.painted_tiles() > 0);
    assert_eq!(document(&mut harness).redo_steps(), 1);
    assert!(document(&mut harness).redo().is_some());
    assert_eq!(layer_names(&harness), ["Gradient", "Above"]);
    document(&mut harness).undo().unwrap();
    assert_eq!(pixels(&harness, "Gradient"), made);
}
