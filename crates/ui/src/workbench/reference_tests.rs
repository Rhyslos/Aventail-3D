//! The reference picture on the Paint page (decision 0355): brought in, in a
//! corner of the view, moved, sized, put away, and colours taken from it.

use super::brushing_tests::{painted_pixels, stroke};
use super::heavy_check::H;
use super::line_tests::note;
use super::paint_layers_tests::painting_the_cube;
use crate::attributes::PictureFor;
use crate::reference_view::{AWAY_LABEL, REFERENCE_LABEL, SIZE_LABEL};
use crate::viewport::paint_row::{REFERENCE_CHOOSE, REFERENCE_OTHER, REFERENCE_REMOVE, SHOW_LABEL};
use egui::{Key, Modifiers, PointerButton, Rect};
use egui_kittest::kittest::Queryable;

/// Green on the left, blue on the right.
fn halves() -> fileio::image_file::ReadImage {
    let row: Vec<u8> = (0..80)
        .flat_map(|x| {
            if x < 40 {
                [20, 200, 40, 255]
            } else {
                [20, 40, 200, 255]
            }
        })
        .collect();
    fileio::image_file::ReadImage {
        width: 80,
        height: 60,
        rgba: row.repeat(60),
    }
}

pub(super) fn with_reference() -> H {
    let mut harness = painting_the_cube();
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = PictureFor::Reference;
    bench.set_stencil("concept.png", &halves());
    harness.run();
    harness.run();
    harness
}

fn rect(harness: &H) -> Rect {
    // (Below the Show list's entry of the same name, if that is open.)
    harness.get_by_label(REFERENCE_LABEL).rect()
}

fn drag(harness: &mut H, from: egui::Pos2, by: egui::Vec2) {
    stroke(
        harness,
        from,
        from + by,
        Modifiers::NONE,
        PointerButton::Primary,
    );
}

fn colour(harness: &H) -> [u8; 4] {
    harness.state().workbench.attributes.brush.brush.color
}

#[test]
fn a_click_on_it_takes_the_colour_and_paints_nothing() {
    let mut harness = with_reference();
    let doc = harness.state().workbench.document();
    assert_eq!(doc.scene().paint().reference().unwrap().name, "concept.png");
    assert_eq!(doc.undo_label(), Some("Bring in a reference picture"));
    let at = rect(&harness);
    drag(
        &mut harness,
        at.left_center() + egui::vec2(20.0, 0.0),
        egui::Vec2::ZERO,
    );
    assert_eq!(colour(&harness), [20, 200, 40, 255]);
    assert!(note(&harness).contains("concept.png"));
    // P over it takes the colour there too.
    let there = at.right_center() - egui::vec2(20.0, 0.0);
    harness.event(egui::Event::PointerMoved(there));
    harness.step();
    harness.key_press(Key::P);
    harness.run();
    assert_eq!(colour(&harness), [20, 40, 200, 255]);
    assert_eq!(painted_pixels(&harness), 0);
}

#[test]
fn a_drag_takes_it_to_another_corner_and_its_inner_corner_sizes_it() {
    let mut harness = with_reference();
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let first = rect(&harness);
    assert!(first.center().x > view.center().x && first.center().y < view.center().y);
    let before = colour(&harness);
    let by = egui::vec2(-view.width() * 0.6, view.height() * 0.5);
    drag(&mut harness, first.center(), by);
    let second = rect(&harness);
    assert!(second.center().x < view.center().x && second.center().y > view.center().y);
    assert_eq!(second.size(), first.size());
    assert_eq!(colour(&harness), before, "a drag takes no colour");
    // Its inner corner is the upper right one there.
    let grip = harness.get_by_label(SIZE_LABEL).rect().center();
    assert!(grip.x > second.center().x && grip.y < second.center().y);
    drag(&mut harness, grip, egui::vec2(-40.0, 30.0));
    let third = rect(&harness);
    assert!(
        (second.width() - third.width() - 40.0).abs() < 2.0,
        "{third:?}"
    );
    assert!((third.left_bottom() - second.left_bottom()).length() < 0.5);
    let steps = harness.state().workbench.document().undo_label();
    assert_eq!(
        steps,
        Some("Bring in a reference picture"),
        "no steps to undo"
    );
    assert_eq!(painted_pixels(&harness), 0);
}

#[test]
fn it_is_put_away_brought_back_and_removed() {
    let mut harness = painting_the_cube();
    harness.get_by_label(SHOW_LABEL).click();
    harness.run();
    harness.get_by_label(REFERENCE_CHOOSE).click();
    harness.run();
    let attributes = &harness.state().workbench.attributes;
    assert_eq!(attributes.picture_for, PictureFor::Reference);

    let mut harness = with_reference();
    harness.get_by_label(AWAY_LABEL).click();
    harness.run();
    assert!(harness.query_by_label(REFERENCE_LABEL).is_none());
    harness.get_by_label(SHOW_LABEL).click();
    harness.run();
    assert!(harness.query_by_label(REFERENCE_OTHER).is_some());
    // (Its tick in the list.)
    harness.get_by_label(REFERENCE_LABEL).click();
    harness.run();
    harness.get_by_label(REFERENCE_REMOVE).click();
    harness.run();
    let reference = |h: &H| {
        let doc = h.state().workbench.document();
        doc.scene().paint().reference().is_some()
    };
    assert!(!reference(&harness));
    harness.state_mut().workbench.document_mut().undo().unwrap();
    harness.run();
    assert!(reference(&harness));
}
