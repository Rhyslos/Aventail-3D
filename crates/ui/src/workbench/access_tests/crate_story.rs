//! The review's story (`second-look.md`), by keys alone from a cold start: a
//! crate is made, gets its size, is unwrapped, painted with a fill layer and
//! exported. Each step is what somebody without a mouse would press; nothing
//! is given the keyboard any other way.

use super::H;
use super::into::{keys, on, press, to};
use crate::focus::{self, Part};
use crate::panel::Panel;
use crate::workbench::WorkbenchAction;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};

fn write(harness: &mut H, words: &str) {
    harness.event(Event::Text(words.into()));
    harness.run_steps(3);
}

/// Esc until the view has the keys: once more, and it would deselect.
fn to_the_view(harness: &mut H) {
    for _ in 0..4 {
        if focus::in_use(&harness.ctx) {
            keys(harness, &[Key::Escape]);
            harness.run_steps(2);
        }
    }
}

/// Space in the view, words, Enter.
fn search(harness: &mut H, words: &str) {
    to_the_view(harness);
    keys(harness, &[Key::Space]);
    harness.run_steps(3);
    assert!(harness.state().workbench.is_search_open(), "for {words}");
    write(harness, words);
    keys(harness, &[Key::Enter]);
    harness.run_steps(12);
}

fn name(harness: &H) -> String {
    on(harness).map(|h| h.name).unwrap_or_default()
}

/// `Tab` until what has the keyboard is called `wanted`.
fn tab_to(harness: &mut H, wanted: &str) {
    let mut met = Vec::new();
    for _ in 0..40 {
        if name(harness) == wanted {
            return;
        }
        met.push(name(harness));
        press(harness, Key::Tab, Modifiers::NONE);
    }
    panic!("Tab never came to {wanted}: {met:?}");
}

#[test]
fn a_crate_from_nothing_to_its_export_by_keys_alone() {
    let mut harness = super::super::tests::empty();
    harness.run_steps(3);

    // A cube: B opens the shapes, Enter takes the first.
    keys(&mut harness, &[Key::B, Key::Enter]);
    let objects = harness.state().workbench.document().scene().walk();
    assert_eq!(objects.len(), 1, "a crate");
    let id = objects[0].0;

    // Its size: straight to the field, a number, and the next with Tab.
    search(&mut harness, "go to size x");
    assert_eq!(on(&harness).map(|h| h.role), Some(Role::SpinButton));
    assert_eq!(name(&harness), "Size X");
    write(&mut harness, "0.8");
    keys(&mut harness, &[Key::Enter]);
    harness.run_steps(3);
    let scene = harness.state().workbench.document().scene();
    let size = scene.bounds_of([id]).unwrap().size();
    assert!((size.x - 80.0).abs() < 1e-2, "{size:?}");

    // Unwrapped. (Esc leaves the field first: in it, Space is a space.)
    let before = harness.state().workbench.document().undo_steps();
    search(&mut harness, "auto-unwrap");
    for _ in 0..200 {
        if harness.state().workbench.document().undo_steps() > before {
            break;
        }
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let after = harness.state().workbench.document().undo_steps();
    assert!(after > before, "unwrapped");
    // (Its list of steps may stand beside the view.)
    for _ in 0..4 {
        if harness.state().workbench.window_takes_esc(&harness.ctx) {
            keys(&mut harness, &[Key::Escape]);
        }
    }

    // The Paint page, and a fill layer from the Paint layers panel.
    search(&mut harness, "paint layout");
    harness.run_steps(6);
    to(&mut harness, Part::Panel(Panel::PaintLayers));
    tab_to(&mut harness, "+ Paint");
    keys(&mut harness, &[Key::ArrowRight]);
    assert_eq!(name(&harness), "+ Fill");
    let before = harness.state().workbench.document().undo_steps();
    keys(&mut harness, &[Key::Enter]);
    harness.run_steps(6);
    let after = harness.state().workbench.document().undo_steps();
    assert!(after > before, "a fill layer");

    // Exported: the search opens the window, Enter presses its main button.
    search(&mut harness, "export…");
    assert!(harness.state().workbench.exporting.open);
    keys(&mut harness, &[Key::Enter]);
    harness.run_steps(4);
    let asked = harness.state().actions.iter().any(|a| {
        matches!(
            a,
            WorkbenchAction::Export(_)
                | WorkbenchAction::ExportToTarget(_)
                | WorkbenchAction::ExportKit(_)
        )
    });
    assert!(asked, "the app is asked to export");
}
