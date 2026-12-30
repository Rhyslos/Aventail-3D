//! Tests for the Settings window: opening it, and each setting changing
//! the same value the rest of the window uses.

use super::tests::{State, fresh, main_menu};
use super::*;
use crate::settings::window::tests::{choose, click, everything_back, page};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn open(harness: &mut Harness<'static, State>) {
    // The window's title uses the app's heading font, as in the app.
    crate::theme::apply(&harness.ctx);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(harness.state().workbench.is_settings_open());
}

#[test]
fn ctrl_comma_and_the_edit_menu_open_settings() {
    let mut harness = fresh();
    assert!(!harness.state().workbench.is_settings_open());
    open(&mut harness);
    assert!(
        harness.query_all_by_label("Settings").next().is_some(),
        "the title"
    );
    // Ctrl + , again closes it.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(!harness.state().workbench.is_settings_open());
    main_menu(&harness, "Edit").click();
    harness.run();
    harness.get_by_label_contains("Settings…").click();
    harness.run();
    assert!(harness.state().workbench.is_settings_open());
}

#[test]
fn the_window_has_the_pages_in_their_order() {
    let mut harness = fresh();
    open(&mut harness);
    let mut above = 0.0;
    for name in [
        "General",
        "Interface",
        "Keys",
        "Mouse and pen",
        "Viewport",
        "Colours and sizes",
        "Selecting and snapping",
        "UVs",
        "Painting",
        "Baking and exporting",
        "Scripts",
        "Saving and backups",
        "Speed and memory",
        "This project",
    ] {
        let label = format!("Settings page: {name}");
        let top = harness.get_by_label(&label).rect().min.y;
        assert!(top > above, "{name}");
        above = top;
    }
    // General is shown first, with what people change most at its top.
    assert!(harness.query_by_label("Petrol blue").is_some());
}

#[test]
fn red_is_the_standard_accent_and_settings_change_it() {
    let mut harness = fresh();
    assert_eq!(
        harness.state().workbench.accent(),
        crate::theme::Accent::Red
    );
    open(&mut harness);
    harness.get_by_label("Petrol blue").click();
    harness.run();
    harness.run();
    assert_eq!(
        harness.state().workbench.accent(),
        crate::theme::Accent::PetrolBlue
    );
    assert_eq!(
        crate::theme::accent(&harness.ctx),
        crate::theme::Accent::PetrolBlue
    );
}

#[test]
fn the_accent_is_no_longer_in_the_window_menu() {
    let mut harness = fresh();
    main_menu(&harness, "Window").click();
    harness.run();
    assert!(harness.query_by_label_contains("Accent colour").is_none());
}

#[test]
fn units_change_here_and_beside_the_shape_title_alike() {
    let mut harness = fresh();
    open(&mut harness);
    page(&mut harness, "This project");
    choose(&mut harness, "Units", "Centimetres");
    assert_eq!(harness.state().workbench.units(), crate::Units::Centimetres);
    // The project's units changed, as a step; new projects are unchanged.
    let workbench = &harness.state().workbench;
    assert_eq!(
        workbench.document().undo_label(),
        Some("Change units to centimetres")
    );
    assert_eq!(workbench.new_project_units(), crate::Units::Metres);
}

#[test]
fn units_for_new_projects_are_a_preference_and_undo_brings_the_old_units_back() {
    let mut harness = fresh();
    open(&mut harness);
    choose(&mut harness, "Units of new projects", "Centimetres");
    let workbench = &harness.state().workbench;
    assert_eq!(workbench.new_project_units(), crate::Units::Centimetres);
    assert_eq!(
        workbench.units(),
        crate::Units::Metres,
        "this project's stay"
    );
    page(&mut harness, "This project");
    choose(&mut harness, "Units", "Centimetres");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    harness.run();
    assert_eq!(
        harness.state().workbench.units(),
        crate::Units::Metres,
        "undo isn't undone by the units shown"
    );
}

#[test]
fn navigation_and_grid_settings_change_the_viewport() {
    let mut harness = fresh();
    open(&mut harness);
    page(&mut harness, "Mouse and pen");
    choose(&mut harness, "How you move the view", "Middle orbits");
    click(&mut harness, "More (1)");
    click(&mut harness, "Invert orbit direction");
    page(&mut harness, "Viewport");
    let half = crate::GridDetail::HalfMetre.label();
    choose(&mut harness, "Grid lines", half);
    let options = harness.state().workbench.view_options();
    assert_eq!(options.navigation.scheme, tools::Scheme::MiddleOrbits);
    assert!(options.navigation.invert_orbit);
    assert_eq!(options.grid_detail, crate::GridDetail::HalfMetre);
}

#[test]
fn the_undo_section_shows_whats_in_use_and_changes_the_limit() {
    let mut harness = fresh();
    open(&mut harness);
    page(&mut harness, "Speed and memory");
    // The fresh window's cube and its unselecting are two steps.
    assert!(
        harness
            .query_by_label_contains("Undo now uses 1 KB of 2 GB (2 steps)")
            .is_some()
    );
    choose(&mut harness, "Undo memory", "512 MB");
    let workbench = &harness.state().workbench;
    assert_eq!(workbench.undo_memory(), crate::UndoMemory::Mb512);
    assert_eq!(
        workbench.document().history_limit(),
        crate::UndoMemory::Mb512.limit()
    );
}

#[test]
fn undo_memory_is_no_longer_in_the_edit_menu() {
    let mut harness = fresh();
    main_menu(&harness, "Edit").click();
    harness.run();
    assert!(harness.query_by_label_contains("Undo memory").is_none());
}

#[test]
fn restore_standard_puts_everything_back() {
    let workbench = Workbench::new(super::tests::info(), None)
        .with_accent(crate::theme::Accent::Olive)
        .with_units(crate::Units::Centimetres)
        .with_undo_memory(crate::UndoMemory::Unlimited);
    let mut harness = super::tests::harness_for(workbench);
    harness.run();
    open(&mut harness);
    everything_back(&mut harness);
    let workbench = &harness.state().workbench;
    assert_eq!(workbench.accent(), crate::theme::Accent::Red);
    // The project's own units are part of the project; new projects go
    // back to metres.
    assert_eq!(workbench.units(), crate::Units::Centimetres);
    assert_eq!(workbench.new_project_units(), crate::Units::Metres);
    assert_eq!(workbench.undo_memory(), crate::UndoMemory::Gb2);
    assert_eq!(
        workbench.document().history_limit(),
        scene::HistoryLimit::STANDARD
    );
    assert_eq!(
        workbench.view_options().navigation,
        tools::NavigationSettings::default()
    );
}

#[test]
fn the_close_button_closes_settings() {
    let mut harness = fresh();
    open(&mut harness);
    harness.get_by_label("Close window").click();
    harness.run();
    assert!(!harness.state().workbench.is_settings_open());
}

#[test]
fn the_dissolve_warning_can_be_switched_back_on() {
    let mut harness = fresh();
    harness
        .state_mut()
        .workbench
        .viewport_mut()
        .options_mut()
        .dissolve_without_warning = true;
    open(&mut harness);
    page(&mut harness, "General");
    click(&mut harness, "Ask before dissolving across a sharp corner");
    assert!(
        !harness
            .state()
            .workbench
            .view_options()
            .dissolve_without_warning
    );
}

#[test]
fn the_viewport_display_switches_have_their_home_in_settings() {
    // Decision 0126: every setting has a home in Settings; the viewport's
    // Display and Options menus link to it.
    let mut harness = fresh();
    crate::theme::apply(&harness.ctx);
    harness.get_by_label("Display").click();
    harness.run();
    harness
        .get_by_label_contains(crate::viewport::chrome::SETTINGS_ENTRY)
        .click();
    harness.run();
    assert!(harness.state().workbench.is_settings_open());
    // On the page about it, not the one it was left on.
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::ComboBox, "Look of the view")
            .is_some()
    );
    assert!(!harness.state().workbench.view_options().show_seams);
    click(&mut harness, crate::viewport::chrome::SEAMS_ENTRY);
    assert!(harness.state().workbench.view_options().show_seams);
    // Cavity and hard edges read the right way round.
    assert!(!harness.state().workbench.view_options().hide_cavity);
    click(&mut harness, crate::viewport::chrome::CAVITY_ENTRY);
    assert!(harness.state().workbench.view_options().hide_cavity);
    // Soft corners beside it (decision 0316).
    assert!(!harness.state().workbench.view_options().soft_corners);
    click(&mut harness, crate::viewport::chrome::SOFT_CORNERS_ENTRY);
    assert!(harness.state().workbench.view_options().soft_corners);
}

#[test]
fn the_options_menu_links_to_settings_too() {
    let mut harness = fresh();
    harness.get_by_label("Options").click();
    harness.run();
    harness
        .get_by_label_contains(crate::viewport::chrome::SETTINGS_ENTRY)
        .click();
    harness.run();
    assert!(harness.state().workbench.is_settings_open());
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::ComboBox, "How you move the view")
            .is_some(),
        "on the page about the mouse"
    );
}

#[test]
fn the_viewport_look_is_default_as_standard_and_settings_change_it() {
    // Decision 0230.
    let mut harness = fresh();
    let options = |h: &Harness<'static, State>| h.state().workbench.viewport.options();
    assert_eq!(
        options(&harness).look,
        crate::viewport::LookChoice::Standard
    );
    open(&mut harness);
    page(&mut harness, "Viewport");
    for (name, want) in [
        ("Studio", crate::viewport::LookChoice::Studio),
        ("Classic", crate::viewport::LookChoice::Classic),
        ("Dusk", crate::viewport::LookChoice::Dusk),
        ("Standard", crate::viewport::LookChoice::Standard),
    ] {
        choose(&mut harness, "Look of the view", name);
        assert_eq!(options(&harness).look, want);
    }
    // Custom shows its colours and lights, and starts from a look.
    let backdrop = "Backdrop at the top";
    assert!(harness.query_by_label(backdrop).is_none());
    choose(&mut harness, "Look of the view", "Custom");
    assert!(harness.query_by_label(backdrop).is_some());
    assert!(harness.query_by_label("Soft shadows").is_some());
    click(&mut harness, "Start from Studio");
    assert_eq!(
        options(&harness).custom_look,
        crate::viewport::SceneLook::STUDIO
    );
    // One step, taken back whole.
    click(&mut harness, crate::settings::window::UNDO);
    assert_eq!(
        options(&harness).custom_look,
        crate::viewport::SceneLook::STANDARD
    );
    click(&mut harness, "Start from Studio");
    // Restore standard goes back to Standard and keeps the custom colours.
    everything_back(&mut harness);
    assert_eq!(
        options(&harness).look,
        crate::viewport::LookChoice::Standard
    );
    assert_eq!(
        options(&harness).custom_look,
        crate::viewport::SceneLook::STUDIO
    );
}

#[test]
fn the_view_is_drawn_with_the_chosen_look() {
    let mut harness = fresh();
    harness.state_mut().workbench.viewport.options_mut().look = crate::viewport::LookChoice::Studio;
    harness.run();
    let view = harness
        .state()
        .renderer
        .drawn
        .last()
        .cloned()
        .expect("a view drawn");
    assert_eq!(view.look, crate::viewport::SceneLook::STUDIO);
    assert_eq!(
        view.sky_top,
        crate::viewport::SceneLook::STUDIO.backdrop()[0]
    );
}

#[test]
fn smoothing_is_automatic_as_standard_and_settings_change_it() {
    // Decision 0316: Settings → Viewport → Smoothing.
    use crate::viewport::Smoothing;
    let mut harness = fresh();
    let chosen = |h: &Harness<'static, State>| {
        let drawn = h.state().renderer.drawn.last().expect("a view drawn");
        let option = h.state().workbench.viewport.options().smoothing;
        assert_eq!(drawn.smoothing, option, "the view is drawn with it");
        option
    };
    assert_eq!(chosen(&harness), Smoothing::Automatic);
    open(&mut harness);
    page(&mut harness, "Speed and memory");
    for (name, want) in [
        ("4×", Smoothing::Four),
        ("Off", Smoothing::Off),
        ("Automatic", Smoothing::Automatic),
        ("4×", Smoothing::Four),
    ] {
        choose(&mut harness, "Smooth outlines", name);
        assert_eq!(chosen(&harness), want);
    }
    everything_back(&mut harness);
    assert_eq!(chosen(&harness), Smoothing::Automatic);
}

#[test]
fn each_smoothing_draws_its_samples_and_automatic_minds_the_graphics_card() {
    use crate::viewport::Smoothing;
    for (choice, with_a_card, without) in [
        (Smoothing::Automatic, 4, 1),
        (Smoothing::Four, 4, 4),
        (Smoothing::Off, 1, 1),
    ] {
        assert_eq!(choice.samples(false), with_a_card, "{choice:?}");
        assert_eq!(choice.samples(true), without, "{choice:?}");
        assert!(!choice.label().is_empty() && !choice.explanation().is_empty());
    }
}

#[test]
fn smoothing_is_remembered_and_an_unknown_value_reads_as_automatic() {
    use crate::viewport::{Smoothing, ViewOptions};
    for smoothing in Smoothing::ALL {
        let options = ViewOptions {
            smoothing,
            four_views: true,
            ..ViewOptions::default()
        };
        let text = ron::to_string(&options).unwrap();
        assert_eq!(ron::from_str::<ViewOptions>(&text).unwrap(), options);
        assert_eq!(
            ron::from_str::<Smoothing>(&ron::to_string(&smoothing).unwrap()).unwrap(),
            smoothing
        );
    }
    // Options saved before it: Automatic.
    let old: ViewOptions = ron::from_str("(four_views: true)").unwrap();
    assert_eq!(old.smoothing, Smoothing::Automatic);
    // A value this version doesn't know: Automatic, and the settings
    // beside it are kept.
    for unknown in ["Eight", "Temporal", "automatic", "Auto", "off"] {
        let kept: config::Settings = [
            ("speed.smooth_outlines", unknown),
            ("view.four_views", "true"),
        ]
        .into_iter()
        .collect();
        let read = crate::InUse::of(&kept).view;
        assert_eq!(read.smoothing, Smoothing::Automatic, "{unknown}");
        assert!(read.four_views, "{unknown}");
    }
}

#[test]
fn random_saved_smoothings_never_panic() {
    // A fuzz test: whatever word the settings file holds there, the view
    // options are read, and any other text gives options or an error.
    use crate::viewport::{Smoothing, ViewOptions};
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..2000 {
        let length = 1 + next() % 12;
        let word: String = (0..length)
            .map(|_| char::from(b'A' + (next() % 26) as u8))
            .collect();
        let kept: config::Settings = [("speed.smooth_outlines", &word)].into_iter().collect();
        let read = crate::InUse::of(&kept).view.smoothing;
        assert_eq!(read, Smoothing::Automatic, "{word}");
    }
    let pieces = [
        "smoothing",
        ":",
        "(",
        ")",
        ",",
        "Four",
        "Off",
        "Automatic",
        "4",
        "\"",
        "Some(",
        "[",
        "]",
        "-1",
        "1e99",
        " ",
        "×",
        "true",
    ];
    for _ in 0..3000 {
        let mut text = String::new();
        for _ in 0..(next() % 12) {
            text.push_str(pieces[(next() % pieces.len() as u64) as usize]);
        }
        if let Ok(options) = ron::from_str::<ViewOptions>(&text) {
            assert!(Smoothing::ALL.contains(&options.smoothing), "{text}");
        }
        let _ = ron::from_str::<Smoothing>(&text);
    }
}

#[test]
fn the_paint_page_keeps_drawing_steadily_and_settings_change_when() {
    // Decision 0231: some variable-refresh screens flicker when the app
    // draws only as the mouse moves.
    use crate::viewport::SteadyFrames;
    assert_eq!(
        Workbench::new(super::tests::info(), None)
            .viewport
            .options()
            .steady_frames,
        SteadyFrames::WhilePainting,
        "the standard"
    );
    let steady = |h: &mut Harness<'static, State>| {
        h.step();
        h.ctx.has_requested_repaint()
    };
    let mut harness = fresh();
    harness
        .state_mut()
        .workbench
        .viewport
        .options_mut()
        .steady_frames = SteadyFrames::WhilePainting;
    harness.run();
    assert!(!steady(&mut harness), "the Standard page rests");
    let mut painting = super::paint_layers_tests::painting_the_cube();
    painting
        .state_mut()
        .workbench
        .viewport
        .options_mut()
        .steady_frames = SteadyFrames::WhilePainting;
    painting.run_steps(3);
    assert!(steady(&mut painting), "the Paint page keeps drawing");
    painting
        .state_mut()
        .workbench
        .viewport
        .options_mut()
        .steady_frames = SteadyFrames::Off;
    painting.run_steps(3);
    assert!(!steady(&mut painting), "off: it rests while painting too");
    harness
        .state_mut()
        .workbench
        .viewport
        .options_mut()
        .steady_frames = SteadyFrames::Always;
    assert!(steady(&mut harness), "always: every page");
    harness
        .state_mut()
        .workbench
        .viewport
        .options_mut()
        .steady_frames = SteadyFrames::Off;
    // Settings choose it.
    open(&mut harness);
    page(&mut harness, "Speed and memory");
    harness.get_by_label("Always").click();
    harness.step();
    assert_eq!(
        harness.state().workbench.viewport.options().steady_frames,
        SteadyFrames::Always
    );
}

#[test]
fn a_window_in_the_background_never_keeps_drawing() {
    use crate::viewport::SteadyFrames;
    for choice in SteadyFrames::ALL {
        assert!(!choice.keeps_drawing(true, false));
        assert!(!choice.label().is_empty() && !choice.explanation().is_empty());
    }
    assert!(SteadyFrames::WhilePainting.keeps_drawing(true, true));
    assert!(!SteadyFrames::WhilePainting.keeps_drawing(false, true));
    assert!(SteadyFrames::Always.keeps_drawing(false, true));
    assert!(!SteadyFrames::Off.keeps_drawing(true, true));
    let kept = ron::to_string(&SteadyFrames::Always).unwrap();
    assert_eq!(
        ron::from_str::<SteadyFrames>(&kept).unwrap(),
        SteadyFrames::Always
    );
    assert!(ron::from_str::<SteadyFrames>("Sometimes").is_err());
}
