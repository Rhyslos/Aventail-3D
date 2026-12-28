//! A colour from anywhere on any screen (decision 0359): an eyedropper held,
//! dragged and let go. The app's reading is stood in for.

use super::heavy_check::H;
use super::line_tests::note;
use super::paint_layers_tests::painting_the_cube;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::kittest::Queryable;

const RED: [u8; 3] = [200, 10, 20];

fn able() -> H {
    let mut harness = painting_the_cube();
    harness.state_mut().workbench.set_reads_screens(true);
    harness.run();
    harness
}

fn eyedropper(harness: &H) -> Pos2 {
    harness.get_by_label("Pick a colour (P)").rect().center()
}

fn press(harness: &mut H, at: Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

/// Goes to `at`, a colour being read there as the app would.
fn go(harness: &mut H, at: Pos2, colour: Option<[u8; 3]>) {
    harness.event(Event::PointerMoved(at));
    harness.step();
    let bench = &mut harness.state_mut().workbench;
    if bench.wants_screen_colour() {
        bench.set_screen_colour(colour);
    }
    harness.step();
}

fn colour(harness: &H) -> [u8; 4] {
    harness.state().workbench.attributes.brush.brush.color
}

fn wants(harness: &H) -> bool {
    harness.state().workbench.wants_screen_colour()
}

#[test]
fn letting_go_outside_the_window_takes_the_colour_there() {
    let mut harness = able();
    let from = eyedropper(&harness);
    harness.event(Event::PointerMoved(from));
    press(&mut harness, from, true);
    assert!(!wants(&harness), "a press alone reads nothing");
    // Out of the window, onto a screen to the left of it.
    harness.event(Event::PointerGone);
    harness.step();
    let there = pos2(-900.0, 200.0);
    go(&mut harness, there, Some(RED));
    assert!(wants(&harness));
    assert_ne!(colour(&harness)[..3], RED, "not before it is let go");
    press(&mut harness, there, false);
    assert_eq!(colour(&harness), [200, 10, 20, 255]);
    assert!(!wants(&harness), "and nothing is read after");
    assert!(note(&harness).contains("the screen"));
    let attributes = &harness.state().workbench.attributes;
    assert!(!attributes.picking, "no click is waited for");
    let doc = harness.state().workbench.document();
    assert!(doc.scene().paint().is_empty(), "nothing was painted");
}

#[test]
fn escape_leaves_the_colour_and_the_mode() {
    let mut harness = able();
    let before = colour(&harness);
    let from = eyedropper(&harness);
    harness.event(Event::PointerMoved(from));
    press(&mut harness, from, true);
    let there = from + egui::vec2(60.0, -200.0);
    go(&mut harness, there, Some(RED));
    harness.key_press(Key::Escape);
    harness.step();
    assert!(!wants(&harness));
    go(&mut harness, there + egui::vec2(9.0, 9.0), Some(RED));
    assert!(!wants(&harness), "it doesn't begin again");
    press(&mut harness, there, false);
    harness.run();
    assert_eq!(colour(&harness), before);
    let mode = harness.state().workbench.mode;
    assert_eq!(mode, crate::palette::Mode::Paint, "Esc went no further");
}

#[test]
fn a_click_works_as_it_did() {
    let mut harness = able();
    let from = eyedropper(&harness);
    harness.event(Event::PointerMoved(from));
    press(&mut harness, from, true);
    // (A hand is never quite still.)
    go(&mut harness, from + egui::vec2(2.0, 1.0), Some(RED));
    assert!(!wants(&harness));
    press(&mut harness, from, false);
    harness.run();
    assert!(harness.state().workbench.attributes.picking);
}

#[test]
fn a_drag_from_elsewhere_or_where_screens_cant_be_read_does_nothing() {
    let mut harness = able();
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
    harness.event(Event::PointerMoved(view));
    press(&mut harness, view, true);
    go(&mut harness, view + egui::vec2(50.0, 0.0), Some(RED));
    assert!(!wants(&harness));
    press(&mut harness, view, false);
    // A screen that can't be read says so.
    let from = eyedropper(&harness);
    harness.event(Event::PointerMoved(from));
    press(&mut harness, from, true);
    let there = pos2(3000.0, 10.0);
    go(&mut harness, there, None);
    press(&mut harness, there, false);
    assert!(note(&harness).contains("couldn't be read"));

    let mut unable = painting_the_cube();
    let from = eyedropper(&unable);
    unable.event(Event::PointerMoved(from));
    press(&mut unable, from, true);
    go(&mut unable, there, Some(RED));
    assert!(!wants(&unable));
}
