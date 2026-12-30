//! Where `Tab` stops: how often it is pressed to get through each part, and
//! that all of it is reached (F-108). The walk through every place
//! ([`super::tree::Wrong`]) asks [`faults`] everywhere.

use super::H;
use super::places::{self, Place, with_cube};
use super::tree::{Heard, heard};
use crate::focus;
use crate::palette::Mode;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::NodeT;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

/// The most stops in a bar or a list: a handful. (A form has one for each
/// field.)
const HANDFUL: usize = 8;

fn number(id: egui::Id) -> u64 {
    u64::from(id.accesskit_id())
}

/// What is wrong with the way through what shows now: what it is, and where.
pub(super) fn faults<S>(harness: &egui_kittest::Harness<'_, S>) -> Vec<(String, String)> {
    let reached = focus::reached(&harness.ctx);
    let all = heard(harness);
    let known: HashMap<u64, &Heard> = all.iter().map(|h| (h.id, h)).collect();
    let mut out = Vec::new();
    let place = |h: &Heard| format!("{:.0}, {:.0}", h.rect.min.x, h.rect.min.y);
    for id in &reached.all {
        if known.get(&number(*id)).is_none_or(|h| h.name.is_empty()) {
            let rect = harness.ctx.read_response(*id).map(|r| r.rect);
            out.push((
                "Tab stops at something nobody is told of".to_string(),
                format!("{rect:?}"),
            ));
        }
    }
    // (With something open, what lies behind isn't gone to.)
    if focus::something_is_open(&harness.ctx) {
        return out;
    }
    let there = |id: u64| reached.all.iter().any(|r| number(*r) == id);
    let mouse = |id: u64| reached.for_the_mouse.iter().any(|r| number(*r) == id);
    for h in &all {
        let control = h.is_control() && h.role != Role::Splitter;
        if control && !h.disabled && !there(h.id) && !mouse(h.id) {
            let what = format!(
                "No key gets to {:?} \"{}\" in \"{}\"",
                h.role, h.name, h.inside
            );
            out.push((what, place(h)));
        }
    }
    let level_open = all.iter().any(|h| h.inside == "Levels panel");
    let mut parts: BTreeMap<&str, usize> = BTreeMap::new();
    for id in &reached.tour {
        if let Some(h) = known.get(&number(*id)) {
            *parts.entry(&h.inside).or_default() += 1;
        }
    }
    // Two parts never share a stop. (Of many levels only one is gone through.)
    // (A view is a part of its own, for F6.)
    let stop = |h: &&Heard| there(h.id) && !h.inside.is_empty() && h.role != Role::Canvas;
    for h in all.iter().filter(stop) {
        if !parts.contains_key(h.inside.as_str()) && !level_open {
            out.push((format!("\"{}\" has no stop of its own", h.inside), place(h)));
        }
    }
    for (part, stops) in parts {
        // (A menu's entries are walked with the arrows and `Tab` alike.)
        let form = part.ends_with(" panel") || part.ends_with(" menu") || part.is_empty();
        if stops > HANDFUL && !form {
            out.push((format!("{stops} stops in \"{part}\""), String::new()));
        }
    }
    out
}

/// Counts the stops of each part in each place, before (everything that can
/// have the keyboard) and now, for a table.
#[test]
#[ignore = "writes how many stops each part has, to look at (ACCESS_OUT)"]
fn how_many_stops_each_part_has() {
    let mut table = String::from("place\tpart\tbefore\tnow\n");
    places::each(|Place { name, harness, .. }| {
        let reached = focus::reached(&harness.ctx);
        let all = heard(harness);
        let mut parts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for h in &all {
            let on = |ids: Vec<egui::Id>| ids.into_iter().any(|id| number(id) == h.id);
            let part = parts.entry(&h.inside).or_default();
            let mouse = on(reached.for_the_mouse.iter().copied().collect());
            part.0 +=
                usize::from(on(reached.all.iter().copied().collect()) || (mouse && h.is_control()));
            part.1 += usize::from(on(reached.tour.clone()));
        }
        let whole = parts.values().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let _ = writeln!(table, "{name}\tall\t{}\t{}", whole.0, whole.1);
        for (part, (before, now)) in parts.iter().filter(|(_, n)| n.0 > 0) {
            let _ = writeln!(table, "{name}\t{part}\t{before}\t{now}");
        }
    });
    super::write_out("stops.tsv", &table);
}

fn press(harness: &mut H, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        harness.event(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
    harness.run_steps(2);
}

fn on(harness: &H) -> Option<Heard> {
    let id = harness.ctx.memory(|m| m.focused()).map(number)?;
    heard(harness).into_iter().find(|h| h.id == id)
}

/// Gives the keyboard to the first thing in `harness`'s window called `name`.
pub(super) fn go(harness: &mut H, name: &str) {
    let root = harness.root();
    let node = root
        .children_recursive()
        .find(|n| n.accesskit_node().label().as_deref() == Some(name));
    node.unwrap_or_else(|| panic!("no {name}")).focus();
    harness.run_steps(2);
}

/// Whether `rect`'s middle is hidden by something that lies over the layer
/// `id` is in.
fn covered(harness: &H, id: egui::Id, rect: egui::Rect) -> bool {
    let layer = harness.ctx.read_response(id).map(|r| r.layer_id);
    let there = harness.ctx.layer_id_at(rect.center());
    there != layer && there.is_some_and(|l| l.order < egui::Order::Tooltip)
}

/// `Tab` through the whole window: a few dozen stops, each framed, in sight
/// and with nothing over it, round to the first, and the same way back
/// (F-104, F-105, F-108).
#[test]
fn tab_goes_round_the_window_and_every_stop_is_seen() {
    let mut wrong = Vec::new();
    for (mode, most) in [
        (Mode::Model, 45),
        (Mode::Uv, 45),
        (Mode::Paint, 45),
        (Mode::Sculpt, 45),
    ] {
        let mut harness = with_cube(mode);
        go(&mut harness, "File");
        let first = on(&harness).expect("File").id;
        let mut there = vec![first];
        loop {
            let Some(h) = on(&harness) else {
                wrong.push(format!("{mode:?}: lost after {} stops", there.len()));
                break;
            };
            let id = harness.ctx.memory(|m| m.focused()).unwrap();
            let mut widget = harness.ctx.read_response(id).unwrap();
            if !widget.interact_rect.contains_rect(widget.rect) {
                // A list takes a moment to scroll.
                harness.run_steps(30);
                widget = harness.ctx.read_response(id).unwrap();
            }
            let mut fault = |what: &str| {
                wrong.push(format!(
                    "{mode:?}: {what}: {:?} {} in {}",
                    h.role, h.name, h.inside
                ));
            };
            if focus::frames(&harness).len() != 1 {
                fault("not framed once");
            }
            if !widget.interact_rect.expand(1.0).contains_rect(widget.rect)
                && widget.rect.area() < 20_000.0
            {
                fault("not wholly in sight");
            }
            if covered(&harness, id, widget.interact_rect) {
                fault("under something");
            }
            press(&mut harness, Key::Tab, Modifiers::NONE);
            match on(&harness).map(|h| h.id) {
                Some(id) if id == first => break,
                Some(id) if there.contains(&id) => {
                    fault("round to another than the first, after");
                    break;
                }
                Some(id) => there.push(id),
                None => {}
            }
        }
        if there.len() > most {
            let all = heard(&harness);
            let names = there
                .iter()
                .filter_map(|id| all.iter().find(|h| h.id == *id));
            let names: Vec<String> = names
                .map(|h| format!("{} in {}", h.name, h.inside))
                .collect();
            wrong.push(format!("{mode:?}: {} stops: {names:#?}", there.len()));
        }
        for id in there.iter().rev() {
            press(&mut harness, Key::Tab, Modifiers::SHIFT);
            let back = on(&harness);
            if back.as_ref().map(|h| h.id) != Some(*id) {
                let all = heard(&harness);
                let name = |id: u64| all.iter().find(|h| h.id == id).map(|h| h.name.clone());
                wrong.push(format!(
                    "{mode:?}: another way back: {:?}, not {:?}",
                    back.map(|h| h.name),
                    name(*id)
                ));
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Nothing made, and nothing chosen: what is there at the start.
#[test]
fn there_are_few_stops_at_the_start() {
    let mut harness = super::super::tests::empty();
    harness.run_steps(3);
    let stops = focus::reached(&harness.ctx).tour.len();
    assert!(stops <= 20, "{stops} stops");
}

/// A name typed in the list of objects by keys alone: the keyboard is on the
/// object again, and it stays chosen (F-106).
#[test]
fn renaming_an_object_leaves_the_keyboard_on_it() {
    for end in [Key::Enter, Key::Escape] {
        let mut harness = with_cube(Mode::Model);
        go(&mut harness, "Cube");
        let workbench = &mut harness.state_mut().workbench;
        let cube = workbench.document().selection()[0];
        let document = workbench.document().clone();
        workbench.objects.start_rename(&document, cube);
        harness.run_steps(3);
        assert_eq!(on(&harness).map(|h| h.name).as_deref(), Some("New name"));
        harness.event(Event::Text("Box".into()));
        harness.run_steps(2);
        press(&mut harness, end, Modifiers::NONE);
        harness.run_steps(3);
        let name = if end == Key::Enter { "Box" } else { "Cube" };
        let there = on(&harness).expect("somewhere");
        assert_eq!((there.role, there.name.as_str()), (Role::TreeItem, name));
        assert_eq!(harness.state().workbench.document().selection(), [cube]);
    }
}

/// Undo, pressed on its button until there is nothing left to undo, doesn't
/// lose the keyboard, and a command run from a menu gives it back.
#[test]
fn a_command_leaves_the_keyboard_where_it_was_run() {
    let mut harness = with_cube(Mode::Model);
    go(&mut harness, "Create cube");
    press(&mut harness, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&harness).map(|h| h.name).as_deref(), Some("Create cube"));
    go(&mut harness, "Undo");
    for _ in 0..20 {
        if harness.state().workbench.document().undo_label().is_none() {
            break;
        }
        press(&mut harness, Key::Enter, Modifiers::NONE);
    }
    harness.run_steps(4);
    let there = on(&harness).expect("not lost");
    assert_eq!(there.inside, "Command palette", "{there:?}");
    // From a menu.
    let mut harness = with_cube(Mode::Model);
    go(&mut harness, "Create");
    press(&mut harness, Key::Enter, Modifiers::NONE);
    harness.run_steps(3);
    press(&mut harness, Key::Enter, Modifiers::NONE);
    harness.run_steps(5);
    assert_eq!(on(&harness).map(|h| h.name).as_deref(), Some("Create"));
}

/// The dice, pressed with a key or by a screen reader, lists its sides and
/// looks from the one chosen (F-917). With the mouse it is as it was.
#[test]
fn the_view_dice_lists_its_sides_for_keys() {
    let mut harness = with_cube(Mode::Model);
    let before = *harness.state().workbench.viewport.camera();
    go(&mut harness, crate::viewport::DICE_LABEL);
    press(&mut harness, Key::Enter, Modifiers::NONE);
    harness.run_steps(4);
    let first = on(&harness).expect("the list has the keyboard").name;
    assert!(first.starts_with("From the "), "{first}");
    let sides = heard(&harness).into_iter();
    let sides = sides.filter(|h| h.name.starts_with("From the ")).count();
    assert_eq!(sides, 26);
    press(&mut harness, Key::Enter, Modifiers::NONE);
    harness.run_steps(60);
    assert_ne!(*harness.state().workbench.viewport.camera(), before);
    let there = on(&harness).map(|h| h.name);
    assert_eq!(there.as_deref(), Some(crate::viewport::DICE_LABEL));
}

/// With the mouse nothing of it shows, and the app's keys work after a
/// number was typed.
#[test]
fn a_number_typed_with_the_mouse_leaves_the_apps_keys_working() {
    let mut harness = with_cube(Mode::Model);
    let all = heard(&harness).into_iter();
    let mut number = all
        .filter(|h| h.name == "Position X")
        .map(|h| h.rect.center());
    let at = number.next_back().expect("the number");
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(3);
    assert!(focus::frames(&harness).is_empty());
    harness.event(Event::Text("2".into()));
    press(&mut harness, Key::Enter, Modifiers::NONE);
    press(&mut harness, Key::W, Modifiers::NONE);
    let tool = harness.state().workbench.tool;
    assert_eq!(tool, crate::transforming::Tool::Move);
}

/// A view that has the keyboard and is clicked gives the app's keys back.
#[test]
fn a_click_in_the_view_gives_the_apps_keys_back() {
    let mut harness = with_cube(Mode::Model);
    go(&mut harness, crate::viewport::VIEWPORT_LABEL);
    let view = on(&harness).expect("the view").rect;
    let at = view.left_top() + egui::vec2(200.0, 200.0);
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(3);
    assert!(on(&harness).is_none());
    press(&mut harness, Key::W, Modifiers::NONE);
    let tool = harness.state().workbench.tool;
    assert_eq!(tool, crate::transforming::Tool::Move);
}
