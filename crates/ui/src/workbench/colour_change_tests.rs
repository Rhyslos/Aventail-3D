//! Colour change layers (decision 0348): adding one, its settings, one
//! colour into another picked on the model, painting under one, and the
//! same colours in the views, picked and exported.

use super::brushing_tests::on_screen;
use super::layer_dragging_tests::{fill, give};
use super::paint_layers_tests::{paint_front, painting_the_cube, press, set};
use crate::paint_layers::change_rows::{LOOK_LABEL, MIDDLE_LABEL, PICK_LABEL, RUN_LABEL};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use glam::Vec3;
use paint::{Blend, ColourChange, ColourLook, ColourSwap, Layer, TextureSet};

type H = egui_kittest::Harness<'static, super::tests::State>;

const WOOD: [u8; 4] = [150, 88, 46, 255];
const RED: [u8; 4] = [190, 40, 40, 255];

/// Wood under a red layer, the red chosen.
fn sample() -> H {
    let mut harness = painting_the_cube();
    let mut set = TextureSet::new(64).unwrap();
    set.layers = vec![Layer::fill("Wood", WOOD), Layer::fill("Red", RED)];
    set.layers[1].opacity = 0.5;
    give(&mut harness, set);
    harness.get_by_label("Layer Red").click();
    harness.run();
    harness
}

fn with_change(change: ColourChange) -> H {
    let mut harness = sample();
    press(&mut harness, "+ Colour change");
    settle(&mut harness, change);
    harness
}

/// Gives the top layer, a Colour change, these settings.
fn settle(harness: &mut H, change: ColourChange) {
    let mut set = set(harness);
    let top = set.layers.last_mut().unwrap();
    assert!(top.colour_change().is_some());
    top.content = Layer::change("", change).content;
    give(harness, set);
}

fn settings(harness: &H) -> ColourChange {
    let set = set(harness);
    set.layers
        .iter()
        .rev()
        .find_map(|l| l.colour_change().cloned())
        .expect("a Colour change")
}

/// The colour the views show in the middle of the texture.
fn seen(harness: &H) -> [u8; 3] {
    let drawing = &harness.state().workbench.drawing.summary().drawing;
    let [r, g, b, _] = drawing.textures[0].image.pixel(32, 32);
    [r, g, b]
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

fn grey() -> ColourChange {
    ColourChange {
        saturation: -1.0,
        ..ColourChange::default()
    }
}

/// The slider on the row called `name`.
fn slider(harness: &H, name: &str) -> egui::Rect {
    let row = harness.get_by_label(name).rect();
    harness
        .query_all_by_role(Role::Slider)
        .map(|n| n.rect())
        .find(|r| r.y_range().contains(row.center().y))
        .unwrap_or_else(|| panic!("no slider beside {name}"))
}

fn button(harness: &mut H, at: Pos2, pressed: bool) {
    harness.input_mut().events.push(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

fn click(harness: &mut H, at: Pos2) {
    harness.hover_at(at);
    harness.step();
    button(harness, at, true);
    harness.step();
    button(harness, at, false);
    harness.run();
}

#[test]
fn a_new_one_goes_over_the_chosen_layer_and_changes_nothing_yet() {
    let mut harness = sample();
    let before = seen(&harness);
    press(&mut harness, "+ Colour change");
    let after = set(&harness);
    assert_eq!(after.layers.len(), 3);
    assert_eq!(after.layers[2].name, "Colour change");
    assert_eq!(settings(&harness), ColourChange::default());
    assert_eq!(seen(&harness), before);
    // It is chosen, says what it works on, and that it is as it should be.
    let said = "Changes the colours of every layer under it.";
    assert!(harness.query_by_label(said).is_some());
    let mut clipped = after.clone();
    clipped.layers[2].clipped = true;
    give(&mut harness, clipped);
    let said = "Changes the colours of Red only.";
    assert!(harness.query_by_label(said).is_some());
    let mut lowest = after;
    lowest.layers.rotate_right(1);
    give(&mut harness, lowest);
    press(&mut harness, "Layer Colour change");
    let said = "There is nothing under it to change yet: drag it above the layers it should \
                change.";
    assert!(harness.query_by_label(said).is_some());
    harness.state_mut().workbench.document_mut().undo();
}

/// In a low panel its settings would lie out of sight, under the layer's
/// name, opacity and mask. Choosing it leaves the list where it is.
#[test]
fn its_settings_come_into_sight_when_it_is_added() {
    let mut harness = sample();
    harness.set_size(egui::vec2(1440.0, 900.0));
    harness.run();
    press(&mut harness, "+ Colour change");
    let seen = |h: &H| {
        let paint_tab = h.get_by_label("Paint brush").rect().top();
        let look = h.get_by_label(MIDDLE_LABEL).rect();
        look.bottom() < paint_tab
    };
    assert!(seen(&harness));
    harness.get_by_label("Layer Wood").scroll_to_me();
    harness.run();
    press(&mut harness, "Layer Wood");
    let row = |h: &H| h.get_by_label("Layer Colour change").rect();
    let before = row(&harness);
    press(&mut harness, "Layer Colour change");
    assert_eq!(row(&harness), before);
}

#[test]
fn a_look_sets_the_sliders_and_the_middle_takes_it_back() {
    let mut harness = with_change(ColourChange::default());
    let before = seen(&harness);
    harness.get_by_label(MIDDLE_LABEL).scroll_to_me();
    harness.run();
    let combo = harness
        .query_all_by_role(Role::ComboBox)
        .find(|n| n.accesskit_node().value().as_deref() == Some(LOOK_LABEL))
        .expect("the looks")
        .rect()
        .center();
    click(&mut harness, combo);
    harness.get_by_label("Warmer").click();
    harness.run();
    let warmer = ColourLook::Warmer.on(&ColourChange::default());
    assert_eq!(settings(&harness), warmer);
    let warm = seen(&harness);
    assert!(warm[2] < before[2], "{before:?} became {warm:?}");
    press(&mut harness, MIDDLE_LABEL);
    assert_eq!(settings(&harness), ColourChange::default());
    assert_eq!(seen(&harness), before);
    // One step each.
    for want in [warm, before] {
        harness.state_mut().workbench.document_mut().undo();
        harness.run();
        assert_eq!(seen(&harness), want);
    }
}

#[test]
fn a_sliders_drag_shows_as_it_goes_and_is_one_step() {
    let mut harness = with_change(ColourChange::default());
    harness.get_by_label("Warmth").scroll_to_me();
    harness.run();
    let before = (seen(&harness), set(&harness));
    let bar = slider(&harness, "Warmth");
    let middle = bar.center();
    harness.hover_at(middle);
    harness.step();
    button(&mut harness, middle, true);
    harness.step();
    let mut last = before.0;
    for i in 1..=3 {
        let to = middle + egui::vec2(bar.width() * 0.12 * i as f32, 0.0);
        harness.hover_at(to);
        harness.step();
        harness.step();
        let now = seen(&harness);
        assert!(now[2] < last[2], "warmer still: {last:?} became {now:?}");
        last = now;
    }
    let end = middle + egui::vec2(bar.width() * 0.36, 0.0);
    button(&mut harness, end, false);
    harness.run();
    let is = settings(&harness);
    assert!(is.warmth > 0.3, "{is:?}");
    assert_eq!((is.warmth * 100.0).fract(), 0.0, "whole numbers");
    harness.state_mut().workbench.document_mut().undo();
    harness.run();
    assert_eq!((seen(&harness), set(&harness)), before);
}

#[test]
fn the_eye_shows_before_and_after() {
    let mut harness = with_change(grey());
    let [r, g, b] = seen(&harness);
    assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1);
    press(&mut harness, "Hide Colour change");
    let [r, _, b] = seen(&harness);
    assert!(r > b + 40, "as painted");
}

#[test]
fn a_colour_is_picked_on_the_model_from_under_the_layer_and_becomes_another() {
    // Greyed out, so that the colour seen isn't the one painted.
    let mut harness = with_change(grey());
    let mut opaque = set(&harness);
    opaque.layers[1].opacity = 1.0;
    give(&mut harness, opaque);
    press(&mut harness, PICK_LABEL);
    let waits = "Click a colour on the model…";
    assert!(harness.query_by_label(waits).is_some());
    let brush = harness.state().workbench.attributes.brush.brush.color;
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    click(&mut harness, at);
    harness.run();
    let red = [RED[0], RED[1], RED[2]];
    assert_eq!(
        settings(&harness).swaps,
        [ColourSwap { from: red, to: red }],
        "the paint's own colour"
    );
    let now = harness.state().workbench.attributes.brush.brush.color;
    assert_eq!(now, brush, "the brush keeps its colour");
    // The other colour's picker opened, to choose what it becomes.
    assert!(egui::Popup::is_any_open(&harness.ctx));
    harness.key_press(Key::Escape);
    harness.run();
    let blue = [50, 90, 180];
    let swap = ColourSwap {
        from: red,
        to: blue,
    };
    settle(
        &mut harness,
        ColourChange {
            swaps: vec![swap],
            ..ColourChange::default()
        },
    );
    let is = seen(&harness);
    assert!((0..3).all(|k| is[k].abs_diff(blue[k]) <= 2), "{is:?}");
    // Taken out again with its ×.
    press(&mut harness, "×");
    assert!(settings(&harness).swaps.is_empty());
    assert_eq!(seen(&harness), red);
}

#[test]
fn a_fifth_colour_is_refused_with_the_reason() {
    let swap = ColourSwap {
        from: [1; 3],
        to: [2; 3],
    };
    let mut harness = with_change(ColourChange {
        swaps: vec![swap; 4],
        ..ColourChange::default()
    });
    harness.get_by_label(PICK_LABEL).scroll_to_me();
    harness.run();
    let button = harness.get_by_label(PICK_LABEL);
    assert!(button.accesskit_node().is_disabled());
}

#[test]
fn the_run_of_colours_is_turned_on_and_kept_while_off() {
    let mut harness = with_change(ColourChange::default());
    let before = seen(&harness);
    press(&mut harness, RUN_LABEL);
    let on = settings(&harness);
    assert!(on.run_on);
    assert_ne!(seen(&harness), before);
    press(&mut harness, "Add a colour");
    let more = settings(&harness);
    assert_eq!(more.run.stops().len(), on.run.stops().len() + 1);
    press(&mut harness, RUN_LABEL);
    let off = settings(&harness);
    assert!(!off.run_on && off.run == more.run);
    assert_eq!(seen(&harness), before);
}

#[test]
fn what_is_seen_is_what_p_picks() {
    let mut harness = with_change(ColourLook::Night.on(&ColourChange::default()));
    let at = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
    harness.hover_at(at);
    harness.run();
    harness.key_press(Key::P);
    harness.run();
    let [r, g, b, _] = harness.state().workbench.attributes.brush.brush.color;
    assert_eq!([r, g, b], seen(&harness));
}

#[test]
fn painting_under_one_lays_the_colour_chosen_and_says_so_once() {
    let mut harness = sample();
    let mut layers = set(&harness);
    layers.layers = vec![
        Layer::paint("Strokes", paint::Image::new(layers.size).unwrap()),
        Layer::change("Faded sun", grey()),
    ];
    give(&mut harness, layers);
    harness.get_by_label("Layer Strokes").click();
    harness.run();
    harness.state_mut().workbench.attributes.brush.brush.color = RED;
    paint_front(&mut harness);
    let said = note(&harness);
    assert!(said.contains("Faded sun"), "{said}");
    // The paint is the colour chosen, seen grey.
    let set = set(&harness);
    let image = set.layers[0].image().unwrap();
    let mut laid = 0;
    let size = image.size();
    for (x, y) in (0..size).flat_map(|y| (0..size).map(move |x| (x, y))) {
        let p = image.pixel(x, y);
        if p[3] > 200 {
            assert!((0..3).all(|k| p[k].abs_diff(RED[k]) <= 1), "{p:?}");
            laid += 1;
        }
    }
    assert!(laid > 0);
    let target = &harness.state().workbench.attributes.brush_target;
    let through = target.seen.as_ref().expect("seen otherwise");
    assert_eq!(through.by, ["Faded sun"]);
    assert!(through.colour[0].abs_diff(through.colour[2]) <= 1);
    assert!(harness.query_by_label("Seen through Faded sun").is_some());
    // Not again at the next stroke.
    harness.state_mut().workbench.note = None;
    paint_front(&mut harness);
    assert_eq!(note(&harness), "");
    // Hidden, the colour is seen as it is, and nothing is said.
    harness.get_by_label("Hide Faded sun").click();
    harness.run();
    paint_front(&mut harness);
    assert_eq!(note(&harness), "");
    let target = &harness.state().workbench.attributes.brush_target;
    assert!(target.seen.is_none());
}

#[test]
fn painting_with_one_chosen_goes_on_a_layer_over_it() {
    let mut harness = with_change(grey());
    paint_front(&mut harness);
    let set = set(&harness);
    assert_eq!(set.layers.len(), 4);
    assert!(set.layers[3].image().is_some() && set.layers[2].colour_change().is_some());
}

#[test]
fn shown_alone_it_shows_what_it_changes() {
    let mut harness = with_change(grey());
    let mut over = set(&harness);
    over.layers.push(fill("Over"));
    give(&mut harness, over);
    harness.get_by_label("Hide Colour change").scroll_to_me();
    harness.run();
    harness
        .get_by_label("Hide Colour change")
        .click_modifiers(Modifiers::ALT);
    harness.run();
    let [r, g, b] = seen(&harness);
    assert!(r > 50 && r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1);
}

#[test]
fn merging_it_down_is_greyed_with_the_reason_or_shows_the_same() {
    let mut harness = with_change(ColourLook::Warmer.on(&ColourChange::default()));
    let before = seen(&harness);
    press(&mut harness, crate::paint_layers::more_menu::MORE_LABEL);
    let entry = harness.get_by_label("Merge down");
    assert!(
        entry.accesskit_node().is_disabled(),
        "it changes two layers"
    );
    harness.key_press(Key::Escape);
    harness.run();
    let mut one = set(&harness);
    one.layers[1].opacity = 1.0;
    one.layers[2].clipped = true;
    give(&mut harness, one);
    let clipped = seen(&harness);
    assert_ne!(clipped, before);
    press(&mut harness, "Merge down");
    assert_eq!(set(&harness).layers.len(), 2);
    let after = seen(&harness);
    assert!((0..3).all(|k| after[k].abs_diff(clipped[k]) <= 1));
}

/// Each blend mode is there for it too, and it can be found with Space.
#[test]
fn it_mixes_by_its_blend_mode_and_is_found_by_command_search() {
    let mut harness = with_change(grey());
    let mut set = set(&harness);
    set.layers[2].blend = Blend::Colour;
    give(&mut harness, set);
    let [r, g, b] = seen(&harness);
    assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "grey tints grey");
    let bench = &harness.state().workbench;
    let mut entries = Vec::new();
    bench.paint_entries(&mut entries);
    let found = entries.iter().find(|e| e.name == "Add a colour change");
    assert!(found.is_some_and(|e| e.not_now.is_none()));
}

/// A whole big texture shows small at once, with the same colours as when
/// it is mixed exactly soon after.
#[test]
fn a_big_texture_shows_the_change_at_once() {
    let mut harness = with_change(ColourChange::default());
    let mut big = TextureSet::new(2048).unwrap();
    big.layers = set(&harness).layers;
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    let mut texture = harness.state().workbench.document().scene().texture();
    texture.size = 2048;
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(scene::Command::SetTexture(texture)).unwrap();
    give(&mut harness, big);
    for _ in 0..400 {
        if !harness.state().workbench.drawing.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    let shown = |h: &H| {
        let drawing = &h.state().workbench.drawing.summary().drawing;
        let image = &drawing.textures[0].image;
        (
            image.size(),
            image.pixel(image.size() / 2, image.size() / 2),
        )
    };
    assert_eq!(shown(&harness).0, 2048);
    let mut other = set(&harness);
    other.layers[2].content = Layer::change("", grey()).content;
    let command = scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(other),
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(command).unwrap();
    harness.step();
    harness.step();
    let (_, [r, g, b, _]) = shown(&harness);
    assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "{r} {g} {b}");
}
