//! The live engine preview (decision 0212): with the game project
//! folder's live switch on, a change to the painting goes out once it
//! has rested, not mid-stroke and not again while unchanged.

use super::WorkbenchAction;
use super::paint_layers_tests::{painting_the_cube, press};
use std::time::Duration;

type H = egui_kittest::Harness<'static, super::tests::State>;

fn live_exports(harness: &H) -> usize {
    harness
        .state()
        .actions
        .iter()
        .filter(|a| matches!(a, WorkbenchAction::ExportToTarget(_)))
        .count()
}

fn set_target(harness: &mut H, live: bool) {
    harness
        .state_mut()
        .workbench
        .document_mut()
        .execute(scene::Command::SetExportTarget(Some(scene::ExportTarget {
            folder: std::env::temp_dir().display().to_string(),
            on_save: false,
            live,
        })))
        .unwrap();
}

#[test]
fn painting_goes_out_once_it_rests_and_only_when_it_changed() {
    let mut harness = painting_the_cube();
    harness.state_mut().workbench.live.delay = Some(Duration::ZERO);
    set_target(&mut harness, false);
    press(&mut harness, "+ Fill");
    harness.state_mut().actions.clear();
    harness.run();
    assert_eq!(live_exports(&harness), 0, "off: nothing goes out");
    // On: the painting goes out.
    set_target(&mut harness, true);
    harness.run();
    harness.run();
    assert_eq!(live_exports(&harness), 1);
    // Unchanged: not again.
    harness.run();
    harness.run();
    assert_eq!(live_exports(&harness), 1);
    // A change goes out again.
    press(&mut harness, "+ Fill");
    harness.run();
    assert_eq!(live_exports(&harness), 2);
}

#[test]
fn a_change_waits_for_the_painting_to_rest() {
    let mut harness = painting_the_cube();
    harness.state_mut().workbench.live.delay = Some(Duration::from_secs(3600));
    set_target(&mut harness, true);
    press(&mut harness, "+ Fill");
    harness.run();
    assert_eq!(live_exports(&harness), 0, "not before it rests");
}

#[test]
fn the_export_window_has_the_live_switch() {
    let mut harness = painting_the_cube();
    set_target(&mut harness, false);
    harness.state_mut().workbench.exporting.open = true;
    harness.state_mut().workbench.exporting.section = super::exporting::ExportSection::GameProject;
    harness.run();
    press(&mut harness, super::exporting::LIVE_LABEL);
    let target = harness
        .state()
        .workbench
        .document()
        .scene()
        .export_target()
        .unwrap()
        .clone();
    assert!(target.live);
}

/// Opening a project whose switch is on used to export it at once, over
/// what was in the game folder (the December 2026 review's S17).
#[test]
fn opening_a_project_sends_nothing_until_something_changes() {
    let mut harness = painting_the_cube();
    harness.state_mut().workbench.live.delay = Some(Duration::ZERO);
    press(&mut harness, "+ Fill");
    set_target(&mut harness, true);
    let file = fileio::project::to_bytes(harness.state().workbench.document()).unwrap();
    let document = fileio::project::from_bytes(&file).unwrap();
    let path = std::path::PathBuf::from("/work/crate.avtl");
    harness.state_mut().workbench.opened(document, path);
    harness.state_mut().actions.clear();
    for _ in 0..4 {
        harness.run();
    }
    assert_eq!(live_exports(&harness), 0, "only opened");
    // Painting goes out as ever.
    let workbench = &mut harness.state_mut().workbench;
    let mut set = (**workbench
        .document()
        .scene()
        .paint()
        .sets()
        .next()
        .unwrap()
        .1)
        .clone();
    set.layers.push(paint::Layer::fill("More", [1, 2, 3, 255]));
    let material = workbench
        .document()
        .scene()
        .paint()
        .sets()
        .next()
        .unwrap()
        .0
        .to_string();
    let set = Some(set);
    workbench
        .document_mut()
        .execute(scene::Command::SetTextureSet { material, set })
        .unwrap();
    harness.run();
    harness.run();
    assert_eq!(live_exports(&harness), 1);
    // Switched off and on again: that asks for it.
    set_target(&mut harness, false);
    harness.run();
    set_target(&mut harness, true);
    harness.run();
    harness.run();
    assert_eq!(live_exports(&harness), 2);
}
