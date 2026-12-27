//! Showing only one layer (decision 0341), and no painting on a layer that
//! isn't seen.

use super::layer_dragging_tests::{fill, give};
use super::paint_layers_tests::{names, paint_front, painting_the_cube, press, set};
use crate::paint_layers::alone::{SHOW_ALL_LABEL, SHOW_ONLY_LABEL};
use crate::palette::Mode;
use crate::panel::Panel;
use egui::Modifiers;
use egui_kittest::kittest::Queryable;
use paint::{Image, Layer, TextureSet};

type H = egui_kittest::Harness<'static, super::tests::State>;

const RED: [u8; 4] = [200, 30, 30, 255];
const BLUE: [u8; 4] = [30, 30, 200, 255];

/// Red under blue, blue on top.
fn sample() -> H {
    let mut harness = painting_the_cube();
    let mut set = TextureSet::new(64).unwrap();
    set.layers = vec![Layer::fill("Red", RED), Layer::fill("Blue", BLUE)];
    give(&mut harness, set);
    harness
}

fn alt_click(harness: &mut H, label: &str) {
    harness.get_by_label(label).click_modifiers(Modifiers::ALT);
    harness.run();
}

/// The colour the views show in the middle of the texture.
fn seen(harness: &H) -> [u8; 4] {
    let drawing = &harness.state().workbench.drawing.summary().drawing;
    drawing.textures[0].image.pixel(32, 32)
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

#[test]
fn alt_click_on_an_eye_shows_only_that_layer_and_again_all() {
    let mut harness = sample();
    let before = set(&harness);
    let revision = harness.state().workbench.document().revision();
    assert_eq!(seen(&harness)[..3], BLUE[..3]);
    alt_click(&mut harness, "Hide Red");
    assert_eq!(seen(&harness)[..3], RED[..3]);
    assert!(harness.query_by_label("Only Red is shown").is_some());
    assert!(note(&harness).contains("exports still have them"));
    // The project isn't touched: nothing to undo, save or export.
    assert_eq!(set(&harness), before);
    assert_eq!(harness.state().workbench.document().revision(), revision);
    alt_click(&mut harness, "Hide Red");
    assert_eq!(seen(&harness)[..3], BLUE[..3]);
    assert!(harness.query_by_label(SHOW_ALL_LABEL).is_none());
    // A plain click on any eye, or the button, ends it too, and hides
    // nothing.
    for end in ["Hide Blue", SHOW_ALL_LABEL] {
        alt_click(&mut harness, "Hide Red");
        harness.get_by_label(end).click();
        harness.run();
        assert_eq!(seen(&harness)[..3], BLUE[..3], "{end}");
        assert_eq!(set(&harness), before);
    }
}

#[test]
fn a_hidden_layer_shown_alone_is_hidden_again_after() {
    let mut harness = sample();
    press(&mut harness, "Hide Blue");
    alt_click(&mut harness, "Show Blue");
    assert_eq!(seen(&harness)[..3], BLUE[..3]);
    alt_click(&mut harness, "Show Blue");
    assert_eq!(seen(&harness)[..3], RED[..3]);
    assert!(!set(&harness).layers[1].visible);
}

#[test]
fn the_menu_does_it_and_undoes_it() {
    let mut harness = sample();
    harness.get_by_label("Layer Red").click();
    harness.run();
    press(&mut harness, SHOW_ONLY_LABEL);
    assert_eq!(seen(&harness)[..3], RED[..3]);
    press(&mut harness, "Show all layers");
    assert_eq!(seen(&harness)[..3], BLUE[..3]);
}

#[test]
fn colours_are_picked_from_what_is_shown() {
    let mut harness = sample();
    alt_click(&mut harness, "Hide Red");
    let at = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
    harness.hover_at(at);
    harness.run();
    harness.key_press(egui::Key::P);
    harness.run();
    let brush = harness.state().workbench.attributes.brush.brush;
    assert_eq!(brush.color[..3], RED[..3]);
}

#[test]
fn it_follows_its_layer_and_ends_with_it() {
    let mut harness = sample();
    alt_click(&mut harness, "Hide Red");
    let alone = |h: &H| {
        h.state()
            .workbench
            .paint_layers
            .alone()
            .map(|a| a.name.clone())
    };
    // Moved, renamed, other layers added: still that one.
    press(&mut harness, "Up");
    assert_eq!(names(&harness), ["Red", "Blue"]);
    assert_eq!(seen(&harness)[..3], RED[..3]);
    let mut renamed = set(&harness);
    renamed.layers[1].name = "Rust".into();
    give(&mut harness, renamed);
    assert_eq!(alone(&harness).as_deref(), Some("Rust"));
    let mut more = set(&harness);
    more.layers.insert(0, fill("New"));
    give(&mut harness, more);
    assert_eq!(seen(&harness)[..3], RED[..3]);
    // Deleted: all show.
    let mut gone = set(&harness);
    gone.layers.pop();
    give(&mut harness, gone);
    assert_eq!(alone(&harness), None);
    assert_eq!(seen(&harness)[..3], BLUE[..3]);
    // Undone: there again, among all the others.
    harness.state_mut().workbench.document_mut().undo().unwrap();
    harness.run();
    assert_eq!(alone(&harness), None);
}

#[test]
fn it_lasts_while_the_panel_says_so_and_not_past_the_project() {
    let mut harness = sample();
    alt_click(&mut harness, "Hide Red");
    // On a page without the panel, all layers show.
    harness.state_mut().workbench.mode = Mode::Model;
    harness.run();
    let bench = &harness.state().workbench;
    assert!(bench.dock.find_tab(&Panel::PaintLayers).is_none());
    assert!(bench.bakes.guides.only.is_none());
    harness.state_mut().workbench.mode = Mode::Paint;
    harness.run();
    harness.run();
    assert_eq!(seen(&harness)[..3], RED[..3]);
    // Another project: over.
    let document = scene::Document::new();
    harness.state_mut().workbench.replace_document(document);
    harness.run();
    assert!(harness.state().workbench.paint_layers.alone().is_none());
}

#[test]
fn nothing_is_painted_where_it_would_not_be_seen() {
    let mut harness = painting_the_cube();
    let mut start = TextureSet::new(64).unwrap();
    let paint = |name: &str| Layer::paint(name, Image::new(64).unwrap());
    start.layers = vec![
        paint("Low"),
        Layer::group("G", vec![paint("In")]),
        paint("High"),
    ];
    give(&mut harness, start.clone());
    let choose = |h: &mut H, name: &str| {
        h.get_by_label(&format!("Layer {name}")).click();
        h.run();
    };
    alt_click(&mut harness, "Hide Low");
    // The one shown takes paint.
    paint_front(&mut harness);
    assert!(!set(&harness).layers[0].image().unwrap().is_empty());
    let painted = set(&harness);
    // Another one doesn't, and says why.
    choose(&mut harness, "High");
    paint_front(&mut harness);
    assert_eq!(set(&harness), painted);
    assert!(
        note(&harness).starts_with("Nothing painted: High is hidden while only Low is shown"),
        "{}",
        note(&harness)
    );
    // In a group shown alone, its layers do.
    press(&mut harness, SHOW_ALL_LABEL);
    alt_click(&mut harness, "Hide G");
    choose(&mut harness, "In");
    paint_front(&mut harness);
    assert_ne!(set(&harness), painted);
    press(&mut harness, SHOW_ALL_LABEL);
    // Hidden by its eye, or its group's: the same rule.
    let painted = set(&harness);
    for (hide, why) in [
        ("In", "Nothing painted: In is hidden. Click its eye"),
        ("G", "Nothing painted: the group G is hidden. Click its eye"),
    ] {
        press(&mut harness, &format!("Hide {hide}"));
        choose(&mut harness, "In");
        let before = set(&harness);
        paint_front(&mut harness);
        assert_eq!(set(&harness), before);
        assert!(note(&harness).starts_with(why), "{}", note(&harness));
        press(&mut harness, &format!("Show {hide}"));
    }
    assert_eq!(set(&harness), painted);
    choose(&mut harness, "In");
    paint_front(&mut harness);
    assert_ne!(set(&harness), painted, "shown again, it takes paint");
}

#[test]
fn a_new_layer_isnt_made_out_of_sight() {
    let mut harness = sample();
    // On a fill, a stroke makes a layer over it: hidden while only the
    // fill is shown.
    alt_click(&mut harness, "Hide Red");
    paint_front(&mut harness);
    assert_eq!(names(&harness), ["Blue", "Red"]);
    assert!(
        note(&harness).contains("it would need a new layer"),
        "{}",
        note(&harness)
    );
    press(&mut harness, SHOW_ALL_LABEL);
    paint_front(&mut harness);
    assert_eq!(names(&harness), ["Blue", "Paint", "Red"]);
}
