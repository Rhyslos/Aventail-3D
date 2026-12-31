//! Into the interface and back without a mouse (decision 0375): `F6` round
//! the parts of the window in every layout, `F10` and the menus, what a right
//! click opens. Nothing here gives the keyboard to anything but by keys.

use super::super::LayoutChoice;
use super::super::tests::{empty, fresh};
use super::H;
use super::keys::news;
use super::places::with_cube;
use super::tree::{Heard, heard};
use crate::focus::{self, Part};
use crate::palette::Mode;
use crate::panel::Panel;
use egui::accesskit::Role;
use egui::{Event, Id, Key, Modifiers};

pub(super) fn press(harness: &mut H, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        harness.event(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
    harness.run_steps(3);
}

pub(super) fn keys(harness: &mut H, keys: &[Key]) {
    for key in keys {
        press(harness, *key, Modifiers::NONE);
    }
}

fn focused(harness: &H) -> Option<Id> {
    harness.ctx.memory(|m| m.focused())
}

/// What has the keyboard, as a reader is told.
pub(super) fn on(harness: &H) -> Option<Heard> {
    let id = u64::from(focused(harness)?.accesskit_id());
    heard(harness).into_iter().find(|h| h.id == id)
}

fn name(harness: &H) -> String {
    on(harness).map(|h| h.name).unwrap_or_default()
}

/// The part the keyboard is in.
fn part(harness: &H) -> Option<Part> {
    focus::part_with(&harness.ctx, focused(harness)?)
}

/// `F6` to `wanted`.
pub(super) fn to(harness: &mut H, wanted: Part) {
    for _ in 0..30 {
        if part(harness) == Some(wanted) {
            return;
        }
        press(harness, focus::NEXT_PART, Modifiers::NONE);
    }
    panic!("F6 never came to {wanted:?}");
}

/// `F6` until the keyboard is where it was after the first; the parts and
/// what had the keyboard in each.
fn round(harness: &mut H, modifiers: Modifiers) -> Vec<(Part, Id)> {
    let mut out: Vec<(Part, Id)> = Vec::new();
    for _ in 0..40 {
        press(harness, focus::NEXT_PART, modifiers);
        let here = (
            part(harness).expect("in a part of the window"),
            focused(harness).expect("on something"),
        );
        if out.iter().any(|(p, _)| *p == here.0) {
            let all = focus::round_of_parts(&harness.ctx);
            assert_eq!(out[0], here, "another than the first: {out:#?} of {all:#?}");
            return out;
        }
        out.push(here);
    }
    panic!("no end: {out:?}");
}

/// To another layout from a cold start, by keys alone.
fn to_layout(harness: &mut H, wanted: LayoutChoice, called: &str) {
    for _ in 0..20 {
        press(harness, focus::NEXT_PART, Modifiers::NONE);
        if part(harness) == Some(Part::Projects) {
            break;
        }
    }
    assert_eq!(part(harness), Some(Part::Projects));
    let layouts = ["Standard", "Sculpt", "UV", "Paint", "Material"];
    if !layouts.iter().any(|l| name(harness).starts_with(l)) {
        // (The projects' tabs come first, where there are several.)
        keys(harness, &[Key::Tab]);
    }
    keys(harness, &[Key::Home]);
    for _ in 0..5 {
        if name(harness).starts_with(called) {
            break;
        }
        keys(harness, &[Key::ArrowRight]);
    }
    assert!(name(harness).starts_with(called), "{}", name(harness));
    keys(harness, &[Key::Enter]);
    harness.run_steps(6);
    assert_eq!(harness.state().workbench.layout_choice, wanted);
}

/// Each part of the window in each layout: `F6` gets there from a cold start,
/// `Tab` goes on inside, Esc leads back to a view, and the round is the same
/// each time, and the other way.
#[test]
fn every_part_of_every_layout_is_reached_and_left_by_keys() {
    for (layout, called) in [
        (LayoutChoice::Standard, ""),
        (LayoutChoice::UvEdit, "UV"),
        (LayoutChoice::Paint, "Paint"),
        (LayoutChoice::Material, "Material"),
        (LayoutChoice::Sculpt, "Sculpt"),
    ] {
        let mut harness = empty();
        harness.run_steps(3);
        assert_eq!(focused(&harness), None, "a cold start");
        // A cube, made by keys: B opens the list, Enter takes the first.
        keys(&mut harness, &[Key::B, Key::Enter]);
        if layout != LayoutChoice::Standard {
            to_layout(&mut harness, layout, called);
        }
        if layout == LayoutChoice::Material {
            // (The page is empty before the first graph.)
            keys(&mut harness, &[Key::Escape, Key::Space]);
            harness.event(Event::Text("new material graph".into()));
            harness.run_steps(3);
            keys(&mut harness, &[Key::Enter]);
            harness.run_steps(6);
        }
        keys(&mut harness, &[Key::Escape]);
        let first = round(&mut harness, Modifiers::NONE);
        let again = round(&mut harness, Modifiers::NONE);
        let parts = |round: &[(Part, Id)]| round.iter().map(|(p, _)| *p).collect::<Vec<_>>();
        // (Each begins one further on than the one before ended.)
        let mut turned = parts(&first);
        turned.rotate_left(1);
        assert_eq!(turned, parts(&again), "{layout:?}: another round");
        // Everything drawn is in it.
        let all: Vec<Part> = focus::round_of_parts(&harness.ctx)
            .into_iter()
            .map(|(part, ..)| part)
            .collect();
        let mut from_first = parts(&first);
        let start = from_first.iter().position(|p| *p == all[0]).unwrap();
        from_first.rotate_left(start);
        assert_eq!(from_first, all, "{layout:?}");
        assert!(all.contains(&Part::Menus) && all.contains(&Part::Projects));
        let shown: Vec<Panel> = (harness.state().workbench.dock.iter_leaves())
            .filter_map(|(_, leaf)| leaf.tabs().get(leaf.active.0).copied())
            .collect();
        for panel in shown {
            let view = matches!(
                panel,
                Panel::Viewport | Panel::UvEditor | Panel::MaterialGraph
            );
            assert!(
                all.contains(&Part::Panel(panel)) || view,
                "{layout:?}: no way to {panel:?} in {all:?}"
            );
        }
        assert!(all.iter().any(|p| matches!(p, Part::View(_))));
        // The other way.
        let mut back = parts(&round(&mut harness, Modifiers::SHIFT));
        back.reverse();
        let start = back.iter().position(|p| *p == all[0]).unwrap();
        back.rotate_left(start);
        assert_eq!(back, all, "{layout:?}: another way back");
        // Used and left: something has the keyboard, framed; `Tab` goes on
        // from it, and Esc leads to a view.
        for _ in 0..all.len() {
            press(&mut harness, focus::NEXT_PART, Modifiers::NONE);
            let here = part(&harness).expect("a part");
            let told = on(&harness).expect("something that is told");
            assert!(!told.name.is_empty(), "{layout:?}: {here:?}");
            assert_eq!(focus::frames(&harness).len(), 1, "{layout:?}: {told:?}");
            if matches!(here, Part::View(_)) {
                assert_eq!(told.role, Role::Canvas);
                continue;
            }
            let was = focused(&harness);
            press(&mut harness, Key::Tab, Modifiers::NONE);
            assert_ne!(focused(&harness), was, "{layout:?}: Tab stays on {told:?}");
            press(&mut harness, Key::Tab, Modifiers::SHIFT);
            assert_eq!(part(&harness), Some(here), "{layout:?}: Tab back");
            press(&mut harness, Key::Escape, Modifiers::NONE);
            if !matches!(part(&harness), Some(Part::View(_))) {
                // (In a text the first Esc may only end the typing.)
                press(&mut harness, Key::Escape, Modifiers::NONE);
            }
            let there = part(&harness);
            assert!(
                matches!(there, Some(Part::View(_))),
                "{layout:?}: {there:?}"
            );
            to(&mut harness, here);
        }
    }
}

/// Every control of the window belongs to a part, so `F6` leads near it.
#[test]
fn every_stop_is_in_a_part() {
    for mode in [Mode::Model, Mode::Uv, Mode::Paint, Mode::Sculpt] {
        let mut harness = with_cube(mode);
        press(&mut harness, focus::NEXT_PART, Modifiers::NONE);
        for id in focus::reached(&harness.ctx).tour {
            let there = harness.ctx.read_response(id).map(|r| r.rect);
            let part = focus::part_with(&harness.ctx, id);
            assert!(part.is_some(), "{mode:?}: {there:?}");
        }
        for (part, name, _) in focus::round_of_parts(&harness.ctx) {
            let view = matches!(part, Part::View(_));
            assert!(view || !name.is_empty(), "{mode:?}: {part:?} has no name");
        }
    }
}

/// A screen reader is told where `F6` has led, each time.
#[test]
fn the_name_of_the_part_is_told() {
    let mut harness = with_cube(Mode::Model);
    let mut told = Vec::new();
    for _ in 0..12 {
        press(&mut harness, focus::NEXT_PART, Modifiers::NONE);
        // (It is told once a second at most.)
        harness.run_steps(80);
        told.extend(news(&harness));
    }
    for name in ["Menu bar", "Command palette", "Left bar", "Objects panel"] {
        assert!(told.iter().any(|t| t == name), "{name} in {told:?}");
    }
}

/// With the keyboard on the view the app's own keys work, `Tab` is "back",
/// and Esc deselects.
#[test]
fn on_the_view_every_key_is_the_apps() {
    let mut harness = with_cube(Mode::Polygons);
    for _ in 0..20 {
        if matches!(part(&harness), Some(Part::View(_))) {
            break;
        }
        press(&mut harness, focus::NEXT_PART, Modifiers::SHIFT);
    }
    let view = focused(&harness);
    keys(&mut harness, &[Key::W]);
    let tool = harness.state().workbench.tool;
    assert_eq!(tool, crate::transforming::Tool::Move);
    keys(&mut harness, &[Key::ArrowLeft, Key::ArrowDown]);
    assert_eq!(focused(&harness), view, "no arrow leads away");
    keys(&mut harness, &[Key::Tab]);
    assert_eq!(harness.state().workbench.mode, Mode::Model, "back");
    assert_eq!(focused(&harness), view);
    keys(&mut harness, &[Key::Escape]);
    let chosen = harness.state().workbench.document().selection();
    assert!(chosen.is_empty(), "deselected");
    assert_eq!(focused(&harness), view);
    keys(&mut harness, &[Key::Space]);
    assert!(harness.state().workbench.is_search_open());
    keys(&mut harness, &[Key::Escape]);
    assert_eq!(focused(&harness), view, "back from the search");
}

/// With the keyboard on a button its own keys press it, and the app's others
/// go on working (decision 0371 left that open).
#[test]
fn on_a_button_the_apps_keys_go_on_working() {
    let mut harness = with_cube(Mode::Model);
    to(&mut harness, Part::LeftBar);
    keys(&mut harness, &[Key::W]);
    let tool = |harness: &H| harness.state().workbench.tool;
    assert_eq!(tool(&harness), crate::transforming::Tool::Move);
    while name(&harness) != "Polygons mode" {
        let was = name(&harness);
        keys(&mut harness, &[Key::ArrowDown]);
        assert_ne!(name(&harness), was, "no Polygons mode");
    }
    keys(&mut harness, &[Key::Space]);
    let workbench = &harness.state().workbench;
    assert_eq!(workbench.mode, Mode::Polygons, "Space presses it");
    assert!(!workbench.is_search_open());
    assert_eq!(name(&harness), "Polygons mode");
    // In a number a letter is typed, and none is a tool.
    let mut harness = with_cube(Mode::Model);
    to(&mut harness, Part::Panel(Panel::Coordinates));
    for _ in 0..20 {
        if on(&harness).map(|h| h.role) == Some(Role::SpinButton) {
            break;
        }
        keys(&mut harness, &[Key::Tab]);
    }
    let before = tool(&harness);
    keys(&mut harness, &[Key::W]);
    assert_eq!(tool(&harness), before);
}

/// `F10` opens the first menu, the arrows go through it, into its lists and
/// to the next menu, and Esc leads back to where one was.
#[test]
fn the_menus_open_and_are_walked_with_arrows() {
    let mut harness = with_cube(Mode::Model);
    let inside = |harness: &H| on(harness).map(|h| h.inside).unwrap_or_default();
    keys(&mut harness, &[focus::TO_THE_MENUS]);
    harness.run_steps(3);
    assert!(name(&harness).starts_with("New"), "in {}", inside(&harness));
    keys(&mut harness, &[Key::ArrowRight]);
    harness.run_steps(3);
    assert!(name(&harness).starts_with("Undo"), "{}", name(&harness));
    keys(&mut harness, &[Key::ArrowLeft]);
    harness.run_steps(3);
    assert!(name(&harness).starts_with("New"), "{}", name(&harness));
    keys(&mut harness, &[Key::ArrowLeft]);
    harness.run_steps(3);
    // Round to the last one.
    assert_eq!(inside(&harness), "Help menu", "{}", name(&harness));
    keys(&mut harness, &[Key::ArrowRight]);
    harness.run_steps(3);
    assert!(name(&harness).starts_with("New"), "{}", name(&harness));
    // Into a list in a menu, and out of it.
    keys(&mut harness, &[Key::ArrowLeft]);
    harness.run_steps(3);
    for _ in 0..30 {
        if name(&harness).starts_with("Developer") {
            break;
        }
        keys(&mut harness, &[Key::ArrowDown]);
    }
    assert!(name(&harness).starts_with("Developer"));
    keys(&mut harness, &[Key::ArrowRight]);
    harness.run_steps(3);
    assert!(!name(&harness).starts_with("Developer"), "in the list");
    keys(&mut harness, &[Key::ArrowLeft]);
    harness.run_steps(3);
    assert!(name(&harness).starts_with("Developer"), "out of it");
    // F10 again, or Esc, closes it; the next Esc leads to the view.
    keys(&mut harness, &[focus::TO_THE_MENUS]);
    harness.run_steps(3);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    assert_eq!(part(&harness), Some(Part::Menus));
    assert_eq!(name(&harness), "Help");
    keys(&mut harness, &[Key::Escape]);
    let there = part(&harness);
    let what = name(&harness);
    assert!(matches!(there, Some(Part::View(_))), "{there:?} {what}");
    let chosen = harness.state().workbench.document().selection();
    assert_eq!(chosen.len(), 1, "still chosen");
}

/// Shift + F10 opens what a right click opens, on what has the keyboard,
/// and Esc leads back to it (F-020, F-118).
#[test]
fn shift_f10_opens_the_menu_of_a_row() {
    let mut harness = fresh();
    to(&mut harness, Part::Panel(Panel::Objects));
    for _ in 0..8 {
        if on(&harness).map(|h| h.role) == Some(Role::TreeItem) {
            break;
        }
        keys(&mut harness, &[Key::Tab]);
    }
    let row = on(&harness).expect("a row");
    assert_eq!((row.role, row.name.as_str()), (Role::TreeItem, "Cube"));
    // On the row's eye as well.
    for steps in [0, 1] {
        for _ in 0..steps {
            keys(&mut harness, &[Key::ArrowRight]);
        }
        let there = focused(&harness);
        press(&mut harness, focus::RIGHT_CLICK_KEY, Modifiers::SHIFT);
        harness.run_steps(3);
        assert!(egui::Popup::is_any_open(&harness.ctx));
        let entry = on(&harness).expect("an entry");
        assert_ne!(entry.id, row.id);
        let chosen = harness.state().workbench.document().selection();
        assert_eq!(chosen.len(), 1, "as a right click chooses it");
        keys(&mut harness, &[Key::Escape]);
        harness.run_steps(3);
        assert!(!egui::Popup::is_any_open(&harness.ctx));
        assert_eq!(focused(&harness), there);
    }
}

/// Where a right click opens nothing, Shift + F10 says so, and in the view
/// it opens the quad menu when that is on.
#[test]
fn shift_f10_elsewhere() {
    let mut harness = with_cube(Mode::Model);
    to(&mut harness, Part::LeftBar);
    press(&mut harness, focus::RIGHT_CLICK_KEY, Modifiers::SHIFT);
    let note = |harness: &H| harness.state().workbench.note().unwrap_or("").to_string();
    assert!(
        note(&harness).contains("nothing here"),
        "{}",
        note(&harness)
    );
    keys(&mut harness, &[Key::Escape]);
    harness.state_mut().workbench.tool_menu.settings.quad_menu = false;
    press(&mut harness, focus::RIGHT_CLICK_KEY, Modifiers::SHIFT);
    assert!(note(&harness).contains("quad menu"), "{}", note(&harness));
    harness.state_mut().workbench.tool_menu.settings.quad_menu = true;
    press(&mut harness, focus::RIGHT_CLICK_KEY, Modifiers::SHIFT);
    harness.run_steps(3);
    assert!(harness.state().workbench.is_quad_menu_open());
    // All four lists, one after the other.
    let first = name(&harness);
    assert!(!first.is_empty());
    for _ in 0..30 {
        if name(&harness).starts_with("Undo") {
            break;
        }
        keys(&mut harness, &[Key::ArrowDown]);
    }
    assert!(name(&harness).starts_with("Undo"), "{}", name(&harness));
    keys(&mut harness, &[Key::Enter]);
    harness.run_steps(3);
    assert!(!harness.state().workbench.is_quad_menu_open());
}

/// In a window none of these keys works behind it.
#[test]
fn a_window_keeps_the_keys() {
    let mut harness = with_cube(Mode::Model);
    harness.state_mut().workbench.exporting.open = true;
    harness.run_steps(4);
    let was = focused(&harness);
    press(&mut harness, focus::NEXT_PART, Modifiers::NONE);
    press(&mut harness, focus::TO_THE_MENUS, Modifiers::NONE);
    assert_eq!(focused(&harness), was);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
}

/// What is typed right after `F6` or `F10`, in the same frame, is meant for
/// where they lead.
#[test]
fn keys_typed_fast_go_where_f6_leads() {
    let mut harness = with_cube(Mode::Model);
    let down = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for key in [focus::TO_THE_MENUS, Key::ArrowDown, Key::ArrowDown] {
        harness.input_mut().events.push(down(key));
    }
    harness.run_steps(8);
    // New, Open, then Open recent is grey: Save.
    assert!(egui::Popup::is_any_open(&harness.ctx));
    assert_ne!(name(&harness), "");
    let mut harness = with_cube(Mode::Model);
    for _ in 0..3 {
        harness.input_mut().events.push(down(focus::NEXT_PART));
    }
    harness.run_steps(8);
    let quick = part(&harness);
    let mut harness = with_cube(Mode::Model);
    for _ in 0..3 {
        press(&mut harness, focus::NEXT_PART, Modifiers::NONE);
    }
    assert_eq!(quick.is_some(), part(&harness).is_some());
    assert_eq!(
        std::mem::discriminant(&quick.unwrap()),
        std::mem::discriminant(&part(&harness).unwrap())
    );
}

/// With a modelling tool in hand `F6` leads to its amount (decision 0374):
/// typed, `Enter` shows the result and a second `Enter` does it.
#[test]
fn f6_leads_to_a_tools_amount() {
    let mut harness = with_cube(Mode::Polygons);
    press(&mut harness, Key::A, Modifiers::COMMAND);
    harness
        .state_mut()
        .workbench
        .set_tool(crate::transforming::Tool::Extrude);
    harness.run_steps(3);
    to(&mut harness, Part::Panel(Panel::Attributes));
    for _ in 0..12 {
        if on(&harness).map(|h| h.role) == Some(Role::SpinButton) {
            break;
        }
        keys(&mut harness, &[Key::Tab]);
    }
    assert_eq!(on(&harness).map(|h| h.role), Some(Role::SpinButton));
    let steps = |harness: &H| harness.state().workbench.document().undo_steps();
    let before = steps(&harness);
    harness.event(Event::Text("10".into()));
    harness.run_steps(2);
    keys(&mut harness, &[Key::Enter]);
    for _ in 0..200 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(steps(&harness), before, "only shown");
    keys(&mut harness, &[Key::Enter]);
    for _ in 0..200 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(steps(&harness) > before, "done");
}
