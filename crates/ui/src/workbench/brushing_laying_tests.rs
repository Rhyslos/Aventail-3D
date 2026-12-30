//! Strokes whose paint takes longer than a frame waits
//! ([decision 0361](../../../../docs/decisions/0361-big-dabs-on-heavy-models.md)):
//! the window goes on meanwhile, and what is painted, undone and kept is the
//! same as if it had been there at once.

use super::brushing_tests::{on_screen, painting};
use super::tests::State;
use crate::brush_bar::built_in;
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use glam::Vec3;
use paint::TextureSet;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

type H = egui_kittest::Harness<'static, State>;

fn mouse(harness: &mut H, at: Pos2, pressed: Option<bool>) {
    harness.event(Event::PointerMoved(at));
    if let Some(pressed) = pressed {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.step();
}

fn set(harness: &H) -> Option<Arc<TextureSet>> {
    let doc = harness.state().workbench.document();
    doc.scene().paint().set("Default").cloned()
}

fn steps(harness: &H) -> usize {
    harness.state().workbench.document().undo_steps()
}

fn is_behind(harness: &H) -> bool {
    harness.state().workbench.laying_paint()
}

fn until_there(harness: &mut H) {
    for _ in 0..2000 {
        if !is_behind(harness) {
            return;
        }
        harness.step();
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the paint never came");
}

/// Painting with the ready brush `name`, 40 points wide.
fn with_brush(name: &str, mirrored: bool) -> H {
    let mut harness = painting();
    let settings = &mut harness.state_mut().workbench.attributes.brush;
    let preset = built_in().into_iter().find(|b| b.name == name);
    preset.expect("a ready brush").apply(settings);
    settings.brush.radius = 40.0;
    settings.mirror_on = mirrored;
    harness.run();
    harness
}

/// The way of a stroke over the cube's front.
fn way(harness: &H) -> Vec<Pos2> {
    (0..=8)
        .map(|i| {
            let x = -35.0 + 7.0 * i as f32;
            on_screen(harness, Vec3::new(x, -50.0, 40.0 + 20.0 * (x * 0.1).sin()))
        })
        .collect()
}

#[test]
fn paint_that_comes_late_is_the_same_paint_in_one_step() {
    for (name, mirrored) in [
        ("Hard round", false),
        ("Hard round", true),
        ("Leaves", false),
        ("Chalk", false),
    ] {
        let mut at_once = with_brush(name, mirrored);
        let places = way(&at_once);
        let mut late = with_brush(name, mirrored);
        let before = steps(&late);
        let gate = late.state_mut().workbench.gate_paint();
        for (i, at) in places.iter().enumerate() {
            let pressed = match i {
                0 => Some(true),
                8 => Some(false),
                _ => None,
            };
            mouse(&mut at_once, *at, pressed);
            // Held up for the first frames, let through for one in the
            // middle, and held up again as the stroke is let go of.
            gate.store(u8::from(i == 4), Relaxed);
            mouse(&mut late, *at, pressed);
            if i == 4 {
                until_there(&mut late);
            }
        }
        at_once.run();
        assert!(is_behind(&late), "{name}: let go of before it is painted");
        late.run_steps(3);
        assert!(is_behind(&late), "{name}: the window goes on meanwhile");
        gate.store(1, Relaxed);
        until_there(&mut late);
        let (a, b) = (set(&at_once).unwrap(), set(&late).unwrap());
        assert!(a.layers[0].strokes == b.layers[0].strokes, "{name}");
        assert!(a == b, "{name}, mirrored: {mirrored}");
        assert_eq!(steps(&late), before + 1, "{name}");
    }
}

#[test]
fn undo_right_after_letting_go_takes_the_whole_stroke_back() {
    let mut harness = with_brush("Hard round", false);
    let (untouched, before) = (set(&harness), steps(&harness));
    let gate = harness.state_mut().workbench.gate_paint();
    let places = way(&harness);
    mouse(&mut harness, places[0], Some(true));
    mouse(&mut harness, places[4], None);
    mouse(&mut harness, places[8], Some(false));
    assert!(is_behind(&harness));
    let opens = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        gate.store(1, Relaxed);
    });
    harness.event(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    harness.step();
    opens.join().unwrap();
    assert!(!is_behind(&harness), "undo waited for it");
    harness.run_steps(5);
    assert_eq!(steps(&harness), before);
    assert!(set(&harness) == untouched, "and nothing comes after");
    // Redone, all of it is back.
    harness.state_mut().workbench.document_mut().redo();
    harness.run();
    let strokes = set(&harness).unwrap().layers[0].strokes.len();
    assert_eq!(strokes, 1);
}

#[test]
fn a_stroke_begun_before_the_last_is_painted_comes_after_it() {
    let mut harness = with_brush("Hard round", false);
    let before = steps(&harness);
    let gate = harness.state_mut().workbench.gate_paint();
    let places = way(&harness);
    mouse(&mut harness, places[0], Some(true));
    mouse(&mut harness, places[2], Some(false));
    assert!(is_behind(&harness));
    let opens = std::thread::spawn({
        let gate = Arc::clone(&gate);
        move || {
            std::thread::sleep(Duration::from_millis(40));
            gate.store(1, Relaxed);
        }
    });
    mouse(&mut harness, places[5], Some(true));
    opens.join().unwrap();
    mouse(&mut harness, places[8], Some(false));
    until_there(&mut harness);
    harness.run();
    assert_eq!(steps(&harness), before + 2);
    assert_eq!(set(&harness).unwrap().layers[0].strokes.len(), 2);
}

#[test]
fn leaving_paint_mode_keeps_what_was_still_coming() {
    let mut harness = with_brush("Hard round", false);
    let gate = harness.state_mut().workbench.gate_paint();
    let places = way(&harness);
    mouse(&mut harness, places[0], Some(true));
    mouse(&mut harness, places[8], None);
    let opens = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        gate.store(1, Relaxed);
    });
    harness.state_mut().workbench.mode = crate::palette::Mode::Model;
    harness.step();
    opens.join().unwrap();
    assert!(!is_behind(&harness));
    assert_eq!(set(&harness).unwrap().layers[0].strokes.len(), 1);
}

#[test]
fn paint_that_goes_wrong_ends_the_stroke_and_says_so() {
    let mut harness = with_brush("Hard round", false);
    let untouched = set(&harness);
    let gate = harness.state_mut().workbench.gate_paint();
    let places = way(&harness);
    mouse(&mut harness, places[0], Some(true));
    gate.store(2, Relaxed);
    until_there(&mut harness);
    let note = harness.state().workbench.note.clone().unwrap_or_default();
    assert!(note.contains("The stroke stopped"), "{note}");
    assert!(set(&harness) == untouched);
    // The next one paints.
    gate.store(1, Relaxed);
    mouse(&mut harness, places[8], Some(false));
    mouse(&mut harness, places[2], Some(true));
    mouse(&mut harness, places[6], Some(false));
    until_there(&mut harness);
    assert_eq!(set(&harness).unwrap().layers[0].strokes.len(), 1);
}
