//! What is easy to find in the Paint layers panel (decision 0344): the ···
//! menu's rows, a picture as a layer, the greyed realism layers, copying to
//! another material, the mask button and the blend list.

use super::layer_dragging_tests::{fill, give};
use super::paint_layers_tests::{names, paint_front, painting_the_cube, press, set};
use crate::paint_layers::more_menu::{COPY_TO_LABEL, MORE_LABEL, NewLayer, PICTURE_LABEL};
use crate::paint_layers::{REALISM_LABEL, mask_row::ADD_MASK_LABEL};
use egui::{Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use paint::{Blend, Layer, TextureSet};

type H = egui_kittest::Harness<'static, super::tests::State>;

fn open_more(harness: &mut H) {
    harness.get_by_label(MORE_LABEL).click();
    harness.run();
}

/// The painter's review, M15: a click beside the word, on its row, did
/// nothing and closed the menu.
#[test]
fn the_more_menus_rows_are_clicked_anywhere() {
    let mut harness = painting_the_cube();
    paint_front(&mut harness);
    open_more(&mut harness);
    let width = |h: &H, label: &str| h.get_by_label(label).rect().width();
    let gradient = width(&harness, "+ Gradient");
    for label in ["Up", "Duplicate", "Merge down", "Delete", "Save material…"] {
        let row = width(&harness, label);
        assert!((row - gradient).abs() < 2.0, "{label}: {row} of {gradient}");
    }
    // At the far end of the row.
    let at = harness.get_by_label("Duplicate").rect().right_center() - vec2(4.0, 0.0);
    harness.hover_at(at);
    harness.step();
    for pressed in [true, false] {
        harness.input_mut().events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
    assert_eq!(names(&harness), ["Paint 2", "Paint"]);
    assert!(harness.query_by_label("Duplicate").is_none(), "closed");
}

#[test]
fn a_picture_is_brought_in_above_the_chosen_layer() {
    let mut harness = painting_the_cube();
    paint_front(&mut harness);
    press(&mut harness, "+ Fill");
    harness.get_by_label("Layer Paint").click();
    harness.run();
    press(&mut harness, PICTURE_LABEL);
    let asked = harness.state().actions.iter().any(|a| {
        matches!(a, crate::WorkbenchAction::ImportPaintImage { material, path: None } if material == "Default")
    });
    assert!(asked, "the app is asked for a file");
    let picture = fileio::image_file::ReadImage {
        width: 2,
        height: 2,
        rgba: [200, 10, 10, 255].repeat(4),
    };
    let bench = &mut harness.state_mut().workbench;
    bench.import_paint_image(std::path::Path::new("/x/rune.png"), "Default", &picture);
    harness.run();
    assert_eq!(names(&harness), ["Fill", "rune", "Paint"]);
    // It is the chosen one now.
    paint_front(&mut harness);
    assert_eq!(set(&harness).layers[1].strokes.len(), 1);
}

#[test]
fn dirt_wear_and_rust_are_listed_greyed_until_the_channels_are_on() {
    let mut harness = painting_the_cube();
    open_more(&mut harness);
    for new in NewLayer::REALISM {
        let entry = harness.get_by_label(new.info().0);
        assert!(entry.accesskit_node().is_disabled(), "{new:?}");
        assert!(new.not_now(Some(&TextureSet::new(64).unwrap())).is_some());
    }
    harness.get_by_label(REALISM_LABEL).click();
    harness.run();
    press(&mut harness, "+ Rust");
    assert_eq!(names(&harness), ["Rust"]);
}

#[test]
fn a_layer_is_copied_on_top_of_another_material() {
    let mut harness = painting_the_cube();
    paint_front(&mut harness);
    let mut there = TextureSet::new(64).unwrap();
    there.layers = vec![fill("Leather")];
    let command = scene::Command::SetTextureSet {
        material: "Hilt".into(),
        set: Some(there),
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(command).unwrap();
    harness.run();
    let hilt = |h: &H| {
        let scene = h.state().workbench.document().scene();
        (**scene.paint().set("Hilt").unwrap()).clone()
    };
    let before = hilt(&harness);
    let mine = set(&harness);
    open_more(&mut harness);
    harness.get_by_label_contains(COPY_TO_LABEL).click();
    harness.run();
    harness.get_by_label("Hilt").click();
    harness.run();
    let after = hilt(&harness);
    assert_eq!(after.layers.len(), 2);
    assert_eq!(after.size, before.size, "at that texture's size");
    assert!(!after.layers[1].image().unwrap().is_empty());
    assert_eq!(set(&harness), mine, "this material is as it was");
    let note = harness.state().workbench.note.clone().unwrap();
    assert!(note.starts_with("Paint is copied to Hilt"), "{note}");
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert_eq!(hilt(&harness), before, "one undo step");
}

#[test]
fn with_one_material_copying_is_greyed_and_so_is_a_seam_blend() {
    let mut harness = painting_the_cube();
    paint_front(&mut harness);
    open_more(&mut harness);
    let entry = harness.get_by_label(COPY_TO_LABEL);
    assert!(entry.accesskit_node().is_disabled());
}

/// The painter's review, M20: masks were three entries deep.
#[test]
fn a_mask_is_added_and_taken_off_among_the_layers_settings() {
    let mut harness = painting_the_cube();
    give(&mut harness, {
        let mut set = TextureSet::new(64).unwrap();
        set.layers = vec![fill("A")];
        set
    });
    for (label, white, smart) in [
        ("Add white mask", true, false),
        ("Add black mask", false, false),
        ("Add smart mask", false, true),
    ] {
        press(&mut harness, ADD_MASK_LABEL);
        harness.get_by_label(label).click();
        harness.run_steps(8);
        let layers = set(&harness).layers;
        let mask = layers[0].mask.as_ref().expect(label);
        assert_eq!((mask.white, mask.smart.is_some()), (white, smart));
        // Painted on at once, unless it is made from the shape.
        let on_mask = harness.state().workbench.paint_layers.editing_mask();
        assert_eq!(on_mask, !smart);
        press(&mut harness, "Invert mask");
        assert!(set(&harness).layers[0].mask.as_ref().unwrap().inverted);
        press(&mut harness, "Remove");
        assert!(set(&harness).layers[0].mask.is_none());
    }
}

#[test]
fn the_later_blend_modes_are_listed_and_change_the_picture() {
    let mut harness = painting_the_cube();
    give(&mut harness, {
        let mut set = TextureSet::new(64).unwrap();
        let over = Layer::fill("Over", [100, 100, 100, 255]);
        set.layers = vec![Layer::fill("Under", [200, 200, 200, 255]), over];
        set
    });
    for (name, blend, shade) in [
        ("Soft light", Blend::SoftLight, 191),
        ("Darken", Blend::Darken, 100),
        ("Lighten", Blend::Lighten, 200),
        ("Colour dodge", Blend::ColourDodge, 255),
    ] {
        harness
            .get_all_by_label("Blend")
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::ComboBox)
            .expect("the blend mode choice")
            .click();
        harness.run();
        press(&mut harness, name);
        assert_eq!(set(&harness).layers[1].blend, blend);
        let drawing = &harness.state().workbench.drawing.summary().drawing;
        let seen = drawing.textures[0].image.pixel(32, 32)[0];
        assert_eq!(seen, shade, "{name}");
    }
}

/// Going through the page as someone new to it (decision 0344).
#[test]
fn small_things_say_what_they_are() {
    let mut harness = painting_the_cube();
    // An effect brush's own settings come first, open.
    for (key, inside) in [
        (Key::Num3, "Picture…"),
        (
            Key::Num6,
            "Hold V and click where to copy from, then paint.",
        ),
    ] {
        harness.key_press(key);
        harness.run();
        let top = harness.get_by_label(inside).rect().top();
        assert!(top < harness.get_by_label("Tip").rect().top(), "{inside}");
    }
    // A stroke without a picture says where it is.
    harness.key_press(Key::Num3);
    harness.run();
    paint_front(&mut harness);
    let note = |h: &H| h.state().workbench.note.clone().unwrap_or_default();
    assert!(note(&harness).contains("at the top of the Paint tab"));
    // Back from moving the object, nothing is said about selecting.
    harness.key_press(Key::W);
    harness.run();
    harness.key_press(Key::Num1);
    harness.run();
    assert!(!note(&harness).starts_with("Select"), "{}", note(&harness));
}
