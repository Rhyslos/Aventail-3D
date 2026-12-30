//! Interface size: its steps, its keys, the setting itself, and a small
//! window at 200%.

use super::tests::{State, fresh, harness_for, info};
use super::*;
use crate::interface_size::*;
use crate::settings::pages::interface::SIZE;
use crate::settings::{InUse, SETTINGS_TITLE, SettingsWindow, settings_in};
use egui::KeyboardShortcut;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn size(harness: &Harness<'static, State>) -> u32 {
    harness.state().workbench.setting(&SIZE)
}

fn press(harness: &mut Harness<'static, State>, keys: KeyboardShortcut) {
    harness.key_press_modifiers(keys.modifiers, keys.logical_key);
    harness.run();
    harness.run();
}

#[test]
fn steps_go_by_ten_and_stop_at_a_comfortable_size() {
    let walk = |change: Change, mut size: u32| {
        let mut all = vec![size];
        while change.of(size) != size {
            size = change.of(size);
            all.push(size);
        }
        all
    };
    assert_eq!(walk(Change::Larger, 170), [170, 180, 190, 200]);
    assert_eq!(walk(Change::Smaller, 100), [100, 90, 80, 75]);
    assert_eq!(Change::Larger.of(75), 80);
    assert_eq!(Change::Larger.of(95), 100);
    assert_eq!(Change::Smaller.of(105), 100);
    // One typed beyond is stepped back from, and never jumped away from.
    assert_eq!(
        (Change::Larger.of(250), Change::Smaller.of(250)),
        (250, 240)
    );
    assert_eq!((Change::Larger.of(50), Change::Smaller.of(50)), (60, 50));
    for size in [0, 1, 50, 100, 300, 301, u32::MAX] {
        assert_eq!(Change::Back.of(size), STANDARD);
        for change in [Change::Larger, Change::Smaller] {
            assert!(RANGE.contains(&change.of(size)), "{size}");
        }
    }
}

#[test]
fn a_scale_kept_by_an_older_version_is_taken_over() {
    for (scale, size) in [(1.0, 100), (1.1, 110), (0.9, 90), (0.2, 50), (5.0, 300)] {
        assert_eq!(from_scale(scale), size);
    }
    for odd in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(from_scale(odd), STANDARD);
    }
    assert_eq!(from_scale(-3.0), 50);
    // And one from a damaged file is brought within what it can be.
    let view: ViewOptions = ron::from_str("(interface_size:Some(4000000000))").unwrap();
    let read = settings_in(InUse {
        view,
        ..InUse::default()
    });
    assert_eq!(read.get(&SIZE), 300);
}

#[test]
fn the_keys_make_everything_larger_and_smaller_and_go_back() {
    let mut harness = fresh();
    assert_eq!(size(&harness), 100);
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
    press(&mut harness, LARGER);
    press(&mut harness, LARGER_WITHOUT_SHIFT);
    assert_eq!(size(&harness), 120);
    assert_eq!(harness.ctx.zoom_factor(), 1.2);
    assert!(
        harness
            .query_by_label_contains("Interface size: 120%")
            .is_some(),
        "the status bar says so"
    );
    press(&mut harness, SMALLER);
    assert_eq!(size(&harness), 110);
    press(&mut harness, BACK);
    assert_eq!(size(&harness), 100);
    assert_eq!(harness.ctx.zoom_factor(), 1.0);
    // egui's own keys are off, so nothing changes twice.
    assert!(!harness.ctx.options(|o| o.zoom_with_keyboard));
}

#[test]
fn a_german_plus_with_ctrl_makes_it_larger() {
    let mut harness = fresh();
    harness.event(egui::Event::Key {
        key: Key::Plus,
        physical_key: Some(Key::CloseBracket),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    harness.run();
    assert_eq!(size(&harness), 110);
}

#[test]
fn nothing_jumps_while_the_mouse_drags() {
    let mut harness = fresh();
    let middle = harness.ctx.content_rect().center();
    harness.hover_at(middle);
    harness.drag_at(middle);
    harness.step();
    harness.key_press_modifiers(LARGER.modifiers, LARGER.logical_key);
    harness.step();
    harness.step();
    assert_eq!(size(&harness), 100);
    harness.drop_at(middle);
    harness.run();
    press(&mut harness, LARGER);
    assert_eq!(size(&harness), 110);
}

#[test]
fn it_is_the_first_setting_and_its_buttons_work() {
    let mut harness = fresh();
    crate::theme::apply(&harness.ctx);
    harness.state_mut().workbench.open_settings();
    harness.run();
    let number = |h: &Harness<'static, State>| {
        h.get_all_by_role(Role::SpinButton)
            .find(|n| n.accesskit_node().label().as_deref() == Some(NAME))
            .expect("the size")
            .rect()
    };
    let accent = harness.get_by_label("Accent colour").rect();
    assert!(number(&harness).max.y < accent.min.y, "it comes first");
    harness.get_by_label(LARGER_NAME).click();
    harness.run();
    assert_eq!(size(&harness), 110);
    harness.get_by_label(SMALLER_NAME).click();
    harness.run();
    assert_eq!(size(&harness), 100);
    // Typed, it may be larger than the buttons go.
    let field = number(&harness).center();
    harness.hover_at(field);
    harness.drag_at(field);
    harness.drop_at(field);
    harness.run();
    harness.event(egui::Event::Text("250".into()));
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert_eq!(size(&harness), 250);
    assert_eq!(harness.ctx.zoom_factor(), 2.5);
}

#[test]
fn the_command_search_and_the_keys_window_have_it() {
    let mut harness = fresh();
    for (action, want) in [
        (crate::command_search::MenuAction::LargerInterface, 110),
        (crate::command_search::MenuAction::SmallerInterface, 100),
        (crate::command_search::MenuAction::LargerInterface, 110),
        (crate::command_search::MenuAction::InterfaceBack, 100),
    ] {
        assert!(action.words().contains("zoom") && action.words().contains("text"));
        assert!(action.shortcut().is_some());
        let ctx = harness.ctx.clone();
        harness.state_mut().workbench.run_search(
            crate::command_search::SearchAction::Menu(action),
            &ctx,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert_eq!(size(&harness), want);
    }
}

#[test]
fn every_page_of_settings_can_be_used_at_200_on_a_small_window() {
    let mut workbench = Workbench::new(info(), None);
    workbench.change_setting(&SIZE, 200);
    let mut harness = harness_for(workbench);
    crate::theme::apply(&harness.ctx);
    harness.run();
    harness.run();
    // The smallest window there is, 960 x 600, in points of this size.
    harness.set_size(egui::vec2(480.0, 300.0));
    harness.state_mut().workbench.settings = SettingsWindow {
        open: true,
        ..SettingsWindow::default()
    };
    harness.run();
    harness.run();
    assert_eq!(harness.ctx.zoom_factor(), 2.0);
    for section in crate::settings::Section::ALL {
        harness.state_mut().workbench.settings.section = section;
        harness.run();
        let screen = harness.ctx.content_rect();
        assert_eq!(screen.size(), egui::vec2(480.0, 300.0));
        for name in ["Done", "Close window", "Restore standard"] {
            let rect = harness.get_by_label(name).rect();
            assert!(screen.contains_rect(rect), "{name}: {rect:?} in {screen:?}");
        }
    }
    // Restore standard's question fits beside Done.
    harness.get_by_label("Restore standard").click();
    harness.run();
    let (cancel, done) = (harness.get_by_label("Cancel"), harness.get_by_label("Done"));
    assert!(cancel.rect().max.x < done.rect().min.x);
    assert!(harness.query_all_by_label(SETTINGS_TITLE).next().is_some());
}

#[test]
fn going_back_to_100_puts_the_coordinates_band_back() {
    // From a saved layout, whose panels keep their shares of the window: a
    // slim band grew with the size, and stayed tall when it went back.
    let first = harness_for(Workbench::new(info(), None));
    let saved = first.state().workbench.layout().clone();
    for start in [None, Some(saved)] {
        let mut harness = harness_for(Workbench::new(info(), start));
        harness.set_size(egui::vec2(1366.0, 768.0));
        harness.run();
        let band = |h: &mut Harness<'static, State>| {
            crate::layout::coordinates_height(&mut h.state_mut().workbench.dock).unwrap()
        };
        let before = band(&mut harness);
        for keys in [LARGER; 10].into_iter().chain([BACK]) {
            press(&mut harness, keys);
        }
        assert_eq!(size(&harness), 100);
        harness.run();
        let after = band(&mut harness);
        // (A saved band is a few points off the height that fits.)
        assert!((after - before).abs() < 6.0, "{before}, then {after}");
        // The same through the smallest window there is.
        for keys in [LARGER; 10] {
            press(&mut harness, keys);
        }
        harness.set_size(egui::vec2(480.0, 300.0));
        harness.run();
        press(&mut harness, BACK);
        harness.set_size(egui::vec2(1366.0, 768.0));
        harness.run();
        harness.run();
        let after = band(&mut harness);
        // (A saved band is a few points off the height that fits.)
        assert!((after - before).abs() < 6.0, "{before}, then {after}");
    }
}
