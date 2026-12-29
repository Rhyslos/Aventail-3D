//! The faults mended by the first round of the settings overhaul (decision
//! 0362): Restore standard restores all it says and can be undone, two
//! traps are off at the start, Sculpt draws steadily, the Keys window has
//! the selection keys in use, and four names are clearer.

use super::tests::{State, fresh, info};
use super::*;
use crate::selecting::SelectKeys;
use crate::settings::restoring::{Kept, RESTORE, RESTORE_ALL, Restoring, UNDO_RESTORE};
use crate::viewport::{LookChoice, SceneLook, SteadyFrames};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A click on what is called `name`, and a few frames: with the steady
/// frame rate on Always the app never rests.
fn click(harness: &mut Harness<'static, State>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

/// The settings window, open, with every setting changed (as if `Kept` had
/// been restored from).
fn all_changed() -> Harness<'static, State> {
    let mut harness = fresh();
    crate::theme::apply(&harness.ctx);
    let settings = &mut harness.state_mut().workbench.settings;
    settings.open = true;
    settings.restoring = Restoring::Done(Box::new(Kept::all_changed()));
    harness.run();
    click(&mut harness, UNDO_RESTORE);
    harness
}

/// All the window's settings, as the app would save them.
fn saved(harness: &Harness<'static, State>) -> String {
    let bench = &harness.state().workbench;
    let scripts = bench.script_settings();
    format!(
        "{:?}",
        (
            bench.view_options(),
            bench.accent(),
            bench.new_project_units(),
            bench.undo_memory(),
            bench.autosave_settings(),
            bench.tool_menu_settings(),
            (scripts.time_seconds, scripts.memory_mb),
        )
    )
}

fn restore(harness: &mut Harness<'static, State>) {
    click(harness, RESTORE);
    click(harness, RESTORE_ALL);
}

#[test]
fn restore_standard_restores_every_setting_there_is() {
    // Nine were left out: the paint tools' place and the display switches.
    let mut harness = all_changed();
    let changed = harness.state().workbench.view_options();
    assert!(changed.paint_tools_left && changed.soft_corners && changed.flat_from_dice);
    restore(&mut harness);
    let mut standard = fresh();
    // Two things aren't put back, as its tip says: one's own look's
    // colours. (The project's units and the panels aren't settings.)
    let options = standard.state_mut().workbench.viewport.options_mut();
    options.custom_look = changed.custom_look;
    options.interface_size = Some(100);
    options.steady_frames = SteadyFrames::default();
    assert_eq!(saved(&harness), saved(&standard));
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
}

#[test]
fn restore_standard_asks_first_and_can_be_undone() {
    let mut harness = all_changed();
    let before = saved(&harness);
    // Cancelled, nothing happens.
    click(&mut harness, RESTORE);
    assert_eq!(saved(&harness), before, "it only asks");
    click(&mut harness, "Cancel");
    assert_eq!(saved(&harness), before);
    // Done, and undone.
    restore(&mut harness);
    assert_ne!(saved(&harness), before);
    click(&mut harness, UNDO_RESTORE);
    assert_eq!(saved(&harness), before);
    // Closing the window with the question open leaves all as it is.
    click(&mut harness, RESTORE);
    click(&mut harness, "Done");
    assert_eq!(saved(&harness), before);
    harness.state_mut().workbench.open_settings();
    harness.run_steps(4);
    assert!(harness.query_by_label(RESTORE).is_some(), "asked afresh");
}

#[test]
fn locked_axes_and_the_player_view_are_off_at_the_start() {
    let left = ViewOptions {
        locked: [true, false, true],
        player_view: true,
        high_contrast: true,
        ..ViewOptions::default()
    };
    let bench = Workbench::new(info(), None).with_view_options(left);
    let now = bench.view_options();
    assert_eq!(now.locked, [false; 3]);
    assert!(!now.player_view);
    assert!(now.high_contrast, "the rest is as it was left");
}

#[test]
fn the_sculpt_page_draws_steadily_as_the_paint_page_does() {
    let mut harness = fresh();
    let steady = |h: &mut Harness<'static, State>, choice| {
        h.state_mut().workbench.viewport.options_mut().steady_frames = choice;
        h.run_steps(3);
        h.ctx.has_requested_repaint()
    };
    assert!(!steady(&mut harness, SteadyFrames::WhilePainting));
    harness.state_mut().workbench.mode = crate::palette::Mode::Sculpt;
    assert!(steady(&mut harness, SteadyFrames::WhilePainting));
    assert!(!steady(&mut harness, SteadyFrames::Off));
}

#[test]
fn the_keys_window_shows_the_selection_keys_in_use() {
    use crate::keyboard::KeyId;
    let job = |keys, id, word: &str| {
        super::shortcuts::bindings(keys)
            .iter()
            .any(|b| b.key == id && b.action.contains(word) && b.action.contains("click or drag"))
    };
    for (keys, adds, takes) in [
        (SelectKeys::CtrlAddsShiftRemoves, KeyId::Ctrl, KeyId::Shift),
        (SelectKeys::ShiftAddsCtrlRemoves, KeyId::Shift, KeyId::Ctrl),
        (SelectKeys::CtrlAddsAltRemoves, KeyId::Ctrl, KeyId::Alt),
    ] {
        for id in [KeyId::Ctrl, KeyId::Shift, KeyId::Alt] {
            assert_eq!(job(keys, id, "Add to"), id == adds, "{keys:?} {id:?}");
            assert_eq!(job(keys, id, "Take out"), id == takes, "{keys:?} {id:?}");
        }
    }
    assert!(job(SelectKeys::CtrlFlips, KeyId::Ctrl, "Flip"));
    assert!(!job(SelectKeys::CtrlFlips, KeyId::Shift, "Take out"));
    // And in the window itself, under Mouse.
    let mut harness = fresh();
    harness
        .state_mut()
        .workbench
        .viewport
        .options_mut()
        .select_keys = SelectKeys::ShiftAddsCtrlRemoves;
    harness.state_mut().workbench.shortcuts.open = true;
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Shift + click / Ctrl + click")
            .is_some()
    );
}

#[test]
fn the_look_called_default_before_is_standard() {
    assert_eq!(LookChoice::Standard.label(), "Standard");
    for old in ["(look:Default)", "(look:Standard)", "()"] {
        let read: ViewOptions = ron::from_str(old).unwrap();
        assert_eq!(read.look, LookChoice::Standard, "{old}");
        assert_eq!(read.custom_look, SceneLook::default());
    }
}
