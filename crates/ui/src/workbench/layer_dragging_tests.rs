//! Layers dragged in the Paint layers list (decision 0340), and Up and Down
//! stepping into groups and out of them.

use super::paint_layers_tests::{names, painting_the_cube, press, set};
use crate::paint_layers::LAYER_LIST_LABEL;
use crate::palette::Mode;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use paint::{Layer, TextureSet};

type H = egui_kittest::Harness<'static, super::tests::State>;

/// The cube's material with `layers`, bottom first.
fn with(layers: Vec<Layer>) -> H {
    let mut harness = painting_the_cube();
    let mut set = TextureSet::new(64).unwrap();
    set.layers = layers;
    give(&mut harness, set);
    harness
}

pub(super) fn give(harness: &mut H, set: TextureSet) {
    let command = scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(command).unwrap();
    harness.run();
}

pub(super) fn fill(name: &str) -> Layer {
    Layer::fill(name, [90, 120, 150, 255])
}

/// Top first: D, the open group G holding C and B, A.
fn sample() -> H {
    with(vec![
        fill("A"),
        Layer::group("G", vec![fill("B"), fill("C")]),
        fill("D"),
    ])
}

/// The names as listed, a layer's groups as `>`.
fn shown(harness: &H) -> String {
    let set = set(harness);
    let one = |(path, depth): (paint::LayerPath, usize)| {
        format!("{}{}", ">".repeat(depth), set.layer(&path).unwrap().name)
    };
    let all: Vec<String> = set.listed(true).into_iter().map(one).collect();
    all.join(" ")
}

/// A place on the row of `layer`: `share` of the way down it.
fn on(harness: &H, layer: &str, share: f32) -> Pos2 {
    let rect = harness.get_by_label(&format!("Layer {layer}")).rect();
    rect.min + vec2(130.0, rect.height() * share)
}

fn button(harness: &mut H, at: Pos2, pressed: bool) {
    harness.input_mut().events.push(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

/// Presses on `layer`'s row and drags it to `to`, still held.
fn hold(harness: &mut H, layer: &str, to: Pos2) {
    let from = on(harness, layer, 0.5);
    harness.hover_at(from);
    harness.step();
    button(harness, from, true);
    harness.step();
    for i in 1..=4 {
        harness.hover_at(from + (to - from) * (i as f32 / 4.0));
        harness.step();
    }
}

fn drag(harness: &mut H, layer: &str, to: Pos2) {
    hold(harness, layer, to);
    button(harness, to, false);
    harness.step();
    harness.run();
}

fn undo(harness: &mut H) {
    harness.state_mut().workbench.document_mut().undo().unwrap();
    harness.run();
}

#[test]
fn layers_are_dragged_between_others_and_in_and_out_of_a_group() {
    for (layer, on_row, share, order) in [
        // Between two others, and to both ends.
        ("A", "D", 0.1, "A D G >C >B"),
        ("D", "A", 0.9, "G >C >B A D"),
        // Onto the group, and between its layers.
        ("A", "G", 0.5, "D G >A >C >B"),
        ("D", "C", 0.9, "G >C >D >B A"),
        // Under its last, still in it.
        ("D", "B", 0.9, "G >C >B >D A"),
        // Out of it.
        ("C", "D", 0.2, "C D G >B A"),
        ("B", "A", 0.2, "D G >C B A"),
    ] {
        let mut harness = sample();
        let before = set(&harness);
        let to = on(&harness, on_row, share);
        drag(&mut harness, layer, to);
        assert_eq!(shown(&harness), order);
        // It is the chosen one, wherever it went.
        let bench = &harness.state().workbench;
        let path = bench
            .paint_layers
            .active("Default", &set(&harness))
            .unwrap();
        assert_eq!(set(&harness).layer(&path).unwrap().name, layer);
        // One undo step.
        undo(&mut harness);
        assert_eq!(set(&harness), before);
    }
}

#[test]
fn a_layer_dropped_on_a_closed_group_opens_it() {
    let mut closed = Layer::group("G", vec![fill("B")]);
    closed.expanded = false;
    let mut harness = with(vec![fill("A"), closed]);
    let to = on(&harness, "G", 0.5);
    drag(&mut harness, "A", to);
    assert_eq!(shown(&harness), "G >A >B");
    assert!(harness.query_by_label("Layer A").is_some(), "seen");
}

#[test]
fn a_group_is_dragged_whole_and_never_into_itself() {
    let mut harness = sample();
    let to = on(&harness, "A", 0.9);
    drag(&mut harness, "G", to);
    assert_eq!(shown(&harness), "D A G >C >B");
    let before = set(&harness);
    let inside = on(&harness, "B", 0.9);
    drag(&mut harness, "G", inside);
    assert_eq!(set(&harness), before);
}

#[test]
fn esc_and_letting_go_elsewhere_change_nothing() {
    let mut harness = sample();
    let before = set(&harness);
    let steps = harness.state().workbench.document().revision();
    // Esc, the button still held; then it is let go over a place.
    let to = on(&harness, "D", 0.1);
    hold(&mut harness, "A", to);
    assert!(harness.state().workbench.paint_layers.dragging_a_layer());
    harness.key_press(Key::Escape);
    harness.step();
    let bench = &harness.state().workbench;
    assert!(!bench.paint_layers.dragging_a_layer());
    assert_eq!(bench.mode, Mode::Paint, "Esc didn't leave the page");
    assert!(
        !bench.document().selection().is_empty(),
        "nor the selection"
    );
    button(&mut harness, to, false);
    harness.run();
    assert_eq!(set(&harness), before);
    // Over the model.
    let away = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
    drag(&mut harness, "A", away);
    assert_eq!(set(&harness), before);
    // And where it was: no step to undo.
    let same = on(&harness, "A", 0.7);
    drag(&mut harness, "A", same);
    assert_eq!(set(&harness), before);
    assert_eq!(harness.state().workbench.document().revision(), steps);
}

#[test]
fn no_key_tangles_with_a_layer_being_dragged() {
    let mut harness = sample();
    let before = set(&harness);
    let to = on(&harness, "D", 0.1);
    hold(&mut harness, "A", to);
    for key in [Key::Delete, Key::Num2, Key::Q] {
        harness.key_press(key);
        harness.step();
    }
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.step();
    assert!(harness.state().workbench.paint_layers.dragging_a_layer());
    assert_eq!(set(&harness), before);
    button(&mut harness, to, false);
    harness.run();
    assert_eq!(shown(&harness), "A D G >C >B");
}

#[test]
fn the_list_scrolls_near_its_ends_while_dragging() {
    let mut harness = with((0..40).map(|i| fill(&format!("L{i}"))).collect());
    let list = |h: &H| h.get_by_label(LAYER_LIST_LABEL).rect();
    let top = list(&harness).top();
    // The bottom of what is seen of the list: over the tabs under it.
    let bottom = harness.get_by_label("Show in the views").rect().top() - 66.0;
    let to = egui::pos2(list(&harness).left() + 130.0, bottom);
    hold(&mut harness, "L39", to);
    harness.run_steps(200);
    assert!(list(&harness).top() < top - 500.0, "scrolled down");
    // Up again, at the top.
    let to = egui::pos2(to.x, top + 4.0);
    harness.hover_at(to);
    harness.run_steps(200);
    assert!((list(&harness).top() - top).abs() < 1.0, "scrolled back up");
    // To the last place of all.
    let to = egui::pos2(to.x, bottom);
    harness.hover_at(to);
    harness.run_steps(200);
    button(&mut harness, to, false);
    harness.run();
    let names = names(&harness);
    assert_ne!(names[0], "L39");
    let at = names.iter().position(|n| n == "L39").unwrap();
    assert!(at >= 38, "{at}");
}

#[test]
fn up_and_down_go_into_an_open_group_and_out_and_keep_the_menu_open() {
    let mut harness = sample();
    harness.get_by_label("Layer A").click();
    harness.run();
    press(&mut harness, "Up");
    assert_eq!(shown(&harness), "D G >C >B >A");
    // The menu is still there: no need to open it for each.
    for order in ["D G >C >A >B", "D G >A >C >B", "D A G >C >B", "A D G >C >B"] {
        harness.get_by_label("Up").click();
        harness.run();
        assert_eq!(shown(&harness), order);
    }
    let up = harness.get_by_label("Up");
    assert!(up.accesskit_node().is_disabled(), "at the top");
    harness.get_by_label("Down").click();
    harness.run();
    assert_eq!(shown(&harness), "D A G >C >B");
}

#[test]
fn a_layer_whose_mask_is_painted_keeps_it_chosen_when_moved() {
    let mut masked = fill("A");
    masked.mask = paint::Mask::new(64, true);
    let mut harness = with(vec![masked, fill("B")]);
    let mask_chosen = |h: &H| h.state().workbench.paint_layers.editing_mask();
    // The layer chosen: its mask isn't taken up by moving it past one
    // without.
    harness.get_by_label("Layer A").click();
    harness.run();
    let to = on(&harness, "B", 0.1);
    drag(&mut harness, "A", to);
    assert!(!mask_chosen(&harness));
    harness.get_by_label("Mask of A").click();
    harness.run();
    let to = on(&harness, "B", 0.9);
    drag(&mut harness, "A", to);
    assert_eq!(shown(&harness), "B A");
    assert!(mask_chosen(&harness));
}

/// Any run of drops, wherever they land, keeps every layer and a sound set,
/// and undoes one by one.
#[test]
fn random_drags_lose_nothing() {
    let mut harness = sample();
    let mut state = 5u32;
    let mut next = move |n: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) % n
    };
    let start = set(&harness);
    let mut all = names(&harness);
    all.sort();
    let mut moved = 0;
    for _ in 0..60 {
        let listed = names(&harness);
        let layer = listed[next(listed.len() as u32) as usize].clone();
        let onto = listed[next(listed.len() as u32) as usize].clone();
        let mut to = on(&harness, &onto, next(130) as f32 / 100.0 - 0.15);
        to.x -= next(130) as f32;
        let before = harness.state().workbench.document().revision();
        drag(&mut harness, &layer, to);
        moved += u32::from(harness.state().workbench.document().revision() != before);
        assert!(set(&harness).is_valid());
        let mut now = names(&harness);
        now.sort();
        assert_eq!(now, all);
    }
    assert!(moved > 15, "{moved}");
    for _ in 0..moved {
        undo(&mut harness);
    }
    assert_eq!(set(&harness), start);
}
