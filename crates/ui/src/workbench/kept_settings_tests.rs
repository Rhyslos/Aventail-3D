//! What is changed anywhere in the workbench is in the settings, and what
//! is changed in the settings is everywhere.

use super::super::tests::{fresh, info};
use super::*;
use crate::settings::held::tests::{all_changed, all_chosen};
use crate::settings::pages::{colours, general, interface, viewport};
use crate::theme::Accent;

fn started_with(settings: Settings) -> Workbench {
    Workbench::new(info(), None).with_kept_settings(settings)
}

#[test]
fn an_app_started_with_settings_has_them_all_and_changes_none() {
    let bench = started_with(all_chosen());
    assert_eq!(bench.settings_in_use(), all_changed());
    assert_eq!(bench.setting(&interface::SIZE), 110);
    assert_eq!(bench.kept_settings(), all_chosen());
    // A new app keeps nothing.
    assert_eq!(
        Workbench::new(info(), None).kept_settings(),
        Settings::default()
    );
}

#[test]
fn a_setting_changed_by_its_description_is_changed_where_it_is_read() {
    let mut bench = started_with(Settings::default());
    bench.change_setting(&colours::ACCENT, Accent::Plum);
    bench.change_setting(&viewport::CAVITY, false);
    bench.change_setting(&interface::SIZE, 120);
    assert_eq!(bench.accent(), Accent::Plum);
    assert!(bench.view_options().hide_cavity);
    assert_eq!(bench.setting(&interface::SIZE), 120);
    assert_eq!(bench.kept_settings().texts().count(), 3);
    bench.change_setting(&viewport::CAVITY, true);
    assert!(!bench.view_options().hide_cavity);
    assert_eq!(bench.kept_settings().texts().count(), 2);
}

#[test]
fn what_a_menu_changes_is_in_the_settings_by_the_next_frame() {
    let mut harness = fresh();
    let bench = &mut harness.state_mut().workbench;
    bench.viewport.options_mut().high_contrast = true;
    bench.uv_settings.padding = 21;
    // Kept between frames too, when the app asks for all of it.
    let kept = bench.kept_settings();
    assert!(kept.get(&colours::HIGH_CONTRAST));
    harness.run();
    let bench = &harness.state().workbench;
    assert!(bench.setting(&colours::HIGH_CONTRAST));
    assert_eq!(bench.kept_settings(), kept);
}

#[test]
fn the_edges_a_mode_ticks_for_itself_are_not_a_choice() {
    let mut harness = fresh();
    let before = harness.state().workbench.kept_settings();
    harness.state_mut().workbench.mode = crate::palette::Mode::Points;
    harness.run();
    harness.run();
    let bench = &mut harness.state_mut().workbench;
    assert!(bench.viewport.options().show_edges, "ticked by the mode");
    assert_eq!(bench.kept_settings(), before);
    // Changing something else leaves them ticked.
    bench.change_setting(&general::OPEN_IN_NEW_TAB, false);
    assert!(bench.viewport.options().show_edges);
    bench.change_setting(&general::OPEN_IN_NEW_TAB, true);
    assert_eq!(bench.kept_settings(), before);
}

#[test]
fn a_new_tab_and_the_tab_switched_to_have_every_setting() {
    let mut first = started_with(all_chosen());
    first.viewport.options_mut().locked = [true, false, false];
    let mut second = first.new_tab_like();
    let edges = |mut all: InUse| {
        // Each tab's own.
        all.view.show_edges = false;
        all
    };
    assert_eq!(
        edges(second.settings_in_use()),
        edges(first.settings_in_use()),
        "what isn't kept between sessions too"
    );
    second.change_setting(&interface::SIZE, 90);
    second.change_setting(&colours::ACCENT, Accent::Red);
    first.take_shared_from(&second);
    assert_eq!(first.setting(&interface::SIZE), 90);
    assert_eq!(first.accent(), Accent::Red);
}

#[test]
fn a_value_that_cannot_be_read_waits_for_a_version_that_can() {
    let odd: Settings = [
        ("colours.accent", "Ultraviolet"),
        ("general.not_made_yet", "(1,2)"),
        ("saving.backup_minutes", "9000"),
    ]
    .into_iter()
    .collect();
    let mut bench = started_with(odd.clone());
    assert_eq!(bench.accent(), Accent::Red);
    assert_eq!(bench.autosave_settings().minutes, 30, "the most there is");
    assert_eq!(bench.kept_settings(), odd, "nothing is thrown away");
    // Choosing another puts that one right, and only that one.
    bench.set_accent(Accent::Blue);
    let kept = bench.kept_settings();
    assert_eq!(kept.get(&colours::ACCENT), Accent::Blue);
    assert_eq!(kept.texts().count(), 3);
}

#[test]
fn undo_restore_brings_back_the_settings_and_nothing_else() {
    let mut harness = super::super::tests::harness_for(started_with(all_chosen()));
    let ask = |harness: &mut egui_kittest::Harness<'static, _>, asked| {
        let state: &mut super::super::tests::State = harness.state_mut();
        state.workbench.restore_settings(asked);
        harness.run_steps(3);
    };
    ask(&mut harness, Asked::Restore);
    let bench = &mut harness.state_mut().workbench;
    let Restoring::Done(before) = bench.settings.restoring.clone() else {
        panic!("no way back");
    };
    assert!(bench.view_options().four_views, "not a setting there");
    // Changed since, elsewhere than in the window.
    bench.viewport.options_mut().four_views = false;
    ask(&mut harness, Asked::BringBack(before));
    let bench = &harness.state().workbench;
    assert!(!bench.view_options().four_views);
    assert_eq!(bench.accent(), Accent::Olive);
    assert_eq!(bench.setting(&interface::SIZE), 110);
}
