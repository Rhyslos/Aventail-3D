//! The faults mended by the first round of the settings overhaul (decision
//! 0362): Restore standard restores all it says and can be undone, two
//! traps are off at the start, Sculpt draws steadily, the Keys window has
//! the selection keys in use, and four names are clearer.

use super::tests::{State, fresh, harness_for, info};
use super::*;
use crate::selecting::SelectKeys;
use crate::settings::held::tests::all_chosen;
use crate::settings::window::UNDO;
use crate::settings::window::tests::{ask_for_everything, everything_back};
use crate::viewport::{LookChoice, SceneLook, SteadyFrames};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A click on what is called `name`, and a few frames: with the steady
/// frame rate on Always the app never rests.
fn click(harness: &mut Harness<'static, State>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

/// The settings window, open, with every setting changed.
fn all_changed() -> Harness<'static, State> {
    let workbench = Workbench::new(info(), None).with_kept_settings(all_chosen());
    let mut harness = harness_for(workbench);
    crate::theme::apply(&harness.ctx);
    harness.state_mut().workbench.open_settings();
    harness.run_steps(4);
    harness
}

/// All the settings, as the app would save them.
fn saved(harness: &Harness<'static, State>) -> config::Settings {
    harness.state().workbench.kept_settings()
}

#[test]
fn restore_standard_restores_every_setting_there_is() {
    // Nine were left out: the paint tools' place and the display switches.
    let mut harness = all_changed();
    let changed = harness.state().workbench.view_options();
    assert!(changed.paint_tools_left && changed.soft_corners && changed.flat_from_dice);
    everything_back(&mut harness);
    // What isn't in the window stays: one's own look's colours, and what
    // is remembered elsewhere. (The project's units and the panels aren't
    // settings.)
    let now = harness.state().workbench.view_options();
    assert_eq!(now.custom_look, changed.custom_look);
    assert_eq!(now.player, changed.player);
    let left = |held: &&dyn crate::settings::held::Held| {
        held.in_window() && saved(&harness).texts().any(|(id, _)| id == held.id())
    };
    let left: Vec<_> = crate::settings::held::all().filter(left).collect();
    assert!(
        left.is_empty(),
        "{:?}",
        left.iter().map(|h| h.id()).collect::<Vec<_>>()
    );
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
}

#[test]
fn restore_standard_asks_first_and_can_be_undone() {
    let mut harness = all_changed();
    let first = saved(&harness);
    // Cancelled, nothing happens.
    let before = {
        ask_for_everything(&mut harness);
        saved(&harness)
    };
    click(&mut harness, "Cancel");
    assert_eq!(saved(&harness), before);
    // Done, and undone.
    everything_back(&mut harness);
    assert_ne!(saved(&harness), before);
    click(&mut harness, UNDO);
    assert_eq!(saved(&harness), before);
    // Only the window's own page has changed.
    let same = |s: &config::Settings| {
        let kept = s.texts().filter(|(id, _)| !id.starts_with("window."));
        kept.map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(same(&before), same(&first));
    // Closing the window with the question open leaves all as it is.
    ask_for_everything(&mut harness);
    click(&mut harness, "Done");
    assert_eq!(saved(&harness), before);
    harness.state_mut().workbench.open_settings();
    harness.run_steps(4);
    assert!(harness.query_by_label("Cancel").is_none(), "asked afresh");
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
