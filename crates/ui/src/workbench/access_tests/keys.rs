//! Where the keyboard can go: Tab through every place, what is never
//! reached, whether it can be seen, and where it is after a window closes.

use super::H;
use super::places::{self, Place, WINDOWS, with_cube};
use super::tree::{Heard, heard};
use crate::palette::Mode;
use crate::transforming::Tool;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::NodeT;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// What has the keyboard now, if anything.
fn focused(harness: &H) -> Option<u64> {
    harness
        .ctx
        .memory(|m| m.focused())
        .map(|id| u64::from(id.accesskit_id()))
}

/// Gives the keyboard to `id`, as a screen reader does.
fn give(harness: &mut H, id: u64) {
    let node = harness
        .root()
        .children_recursive()
        .find(|n| u64::from(n.accesskit_node().locate().0) == id)
        .map(|n| n.focus());
    assert!(node.is_some(), "{id} is gone");
    harness.run_steps(2);
}

fn tab(harness: &mut H, back: bool) {
    let modifiers = if back {
        Modifiers::SHIFT
    } else {
        Modifiers::NONE
    };
    for pressed in [true, false] {
        harness.event(Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
    harness.run_steps(2);
}

/// One walk with Tab.
struct Walk {
    /// What was reached, in order, and whether it can be seen to have the
    /// keyboard.
    order: Vec<(Heard, bool)>,
    /// What Tab never reached.
    missed: Vec<Heard>,
    /// How it ended: round to the start, stuck, or nothing left focused.
    end: &'static str,
}

/// The shapes drawn near `rect`, as text, to compare two frames.
fn drawn_near(harness: &H, rect: egui::Rect) -> Vec<String> {
    let near = rect.expand(4.0);
    harness
        .output()
        .shapes
        .iter()
        .filter(|s| {
            let bounds = s.shape.visual_bounding_rect();
            // (Only what is about as small as the control: a panel's
            // background holds every control.)
            bounds.intersects(near)
                && bounds.width() < near.width() * 2.0 + 40.0
                && bounds.height() < near.height() * 2.0 + 20.0
        })
        .map(|s| format!("{:?}", s.shape))
        .collect()
}

fn walk(harness: &mut H, only: Option<&BTreeSet<u64>>) -> Walk {
    let mine = |h: &Heard| only.is_none_or(|before| !before.contains(&h.id));
    let controls: Vec<Heard> = heard(harness)
        .into_iter()
        .filter(|h| h.is_control() && !h.disabled && mine(h))
        .collect();
    let mut out = Walk {
        order: Vec::new(),
        missed: Vec::new(),
        end: "nothing to go to",
    };
    // Something has to have the keyboard first (F-001: Tab alone doesn't
    // begin in the main window).
    let Some(first) = controls.iter().find(|h| {
        give(harness, h.id);
        focused(harness) == Some(h.id)
    }) else {
        out.missed = controls;
        return out;
    };
    let mut seen = BTreeSet::new();
    let mut last = first.id;
    out.end = "too long";
    for _ in 0..1500 {
        let now = focused(harness);
        let Some(id) = now else {
            out.end = "the keyboard is nowhere";
            break;
        };
        if !seen.insert(id) {
            out.end = if id == first.id {
                "round to the start"
            } else if id == last {
                "stuck"
            } else {
                "round to another"
            };
            break;
        }
        last = id;
        if let Some(h) = heard(harness).into_iter().find(|h| h.id == id) {
            let with = drawn_near(harness, h.rect);
            tab(harness, false);
            let without = drawn_near(harness, h.rect);
            out.order.push((h, with != without));
        } else {
            tab(harness, false);
        }
    }
    out.missed = controls
        .into_iter()
        .filter(|h| !seen.contains(&h.id))
        .collect();
    out
}

fn line(h: &Heard) -> String {
    format!(
        "{:?} \"{}\" in \"{}\" @{:.0},{:.0} {:.0}x{:.0}",
        h.role,
        h.name.replace('\n', " / "),
        h.inside,
        h.rect.min.x,
        h.rect.min.y,
        h.rect.width(),
        h.rect.height()
    )
}

#[test]
#[ignore = "writes the way Tab goes through every place, to look at (ACCESS_OUT)"]
fn tab_through_every_place() {
    let mut table =
        String::from("place\treached\tnot seen\tnever reached\tback up\tchanged\tend\n");
    places::each(
        |Place {
             name,
             harness,
             new_only,
         }| {
            let look = |harness: &H| {
                let bench = &harness.state().workbench;
                (bench.document().revision(), bench.mode, bench.tool)
            };
            let was = look(harness);
            let walk = walk(harness, new_only.as_ref());
            // Going past things with Tab must change nothing (S-043).
            let changed = look(harness) != was;
            let unseen = walk.order.iter().filter(|(_, seen)| !seen).count();
            // How often the way goes up the window by more than a row: a sign
            // of an order that doesn't follow reading.
            let up = walk
                .order
                .windows(2)
                .filter(|w| w[1].0.rect.min.y < w[0].0.rect.min.y - 60.0)
                .count();
            let _ = writeln!(
                table,
                "{name}\t{}\t{unseen}\t{}\t{up}\t{changed}\t{}",
                walk.order.len(),
                walk.missed.len(),
                walk.end
            );
            let mut text = String::new();
            for (h, seen) in &walk.order {
                let _ = writeln!(
                    text,
                    "{} {}",
                    if *seen { "seen  " } else { "UNSEEN" },
                    line(h)
                );
            }
            text.push_str("\nNever reached:\n");
            for h in &walk.missed {
                let _ = writeln!(text, "{}", line(h));
            }
            super::write_out(&format!("tab/{name}.txt"), &text);
            harness.ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            harness.run_steps(2);
        },
    );
    super::write_out("tab.tsv", &table);
}

/// `Tab` in the view is the app's "back"; `F6` leads into the interface, and
/// there `Tab` goes from button to button (F-001, F-101, F-002).
#[test]
fn tab_gets_into_the_interface() {
    for mode in [Mode::Model, Mode::Polygons, Mode::Paint, Mode::Sculpt] {
        for back in [false, true] {
            let mut harness = with_cube(mode);
            assert_eq!(focused(&harness), None);
            tab(&mut harness, back);
            assert_eq!(focused(&harness), None, "{mode:?}: Tab is back");
            harness.key_press(crate::focus::NEXT_PART);
            harness.run_steps(3);
            let first = focused(&harness).expect("F6 leads somewhere");
            tab(&mut harness, back);
            let next = focused(&harness).expect("Tab goes on");
            assert_ne!(next, first, "{mode:?}, back: {back}");
        }
    }
}

/// With the keyboard on a button, the single keys go on working (or not),
/// Space presses it, and nothing else happens.
#[test]
#[ignore = "writes which keys still work with the keyboard on a button (ACCESS_OUT)"]
fn keys_with_the_keyboard_on_a_button() {
    let mut text = String::new();
    let mut harness = with_cube(Mode::Model);
    let button = heard(&harness)
        .into_iter()
        .find(|h| h.name == "Polygons mode")
        .unwrap();
    give(&mut harness, button.id);
    let _ = writeln!(text, "focus on: {:?}", focused(&harness) == Some(button.id));
    harness.key_press(Key::W);
    harness.run_steps(2);
    let bench = &harness.state().workbench;
    let _ = writeln!(text, "W takes the Move tool: {}", bench.tool == Tool::Move);
    harness.key_press(Key::Num1);
    harness.run_steps(2);
    let bench = &harness.state().workbench;
    let _ = writeln!(text, "1 goes to Points: {}", bench.mode == Mode::Points);
    give(&mut harness, button.id);
    harness.key_press(Key::Space);
    harness.run_steps(3);
    let bench = &harness.state().workbench;
    let _ = writeln!(
        text,
        "Space presses the button: {}; opens the search: {}",
        bench.mode == Mode::Polygons,
        bench.is_search_open()
    );
    let mut harness = with_cube(Mode::Model);
    give(&mut harness, button.id);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    let bench = &harness.state().workbench;
    let _ = writeln!(text, "Enter presses it: {}", bench.mode == Mode::Polygons);
    let mut harness = with_cube(Mode::Model);
    give(&mut harness, button.id);
    let steps = harness.state().workbench.document().undo_steps();
    harness.key_press(Key::Delete);
    harness.run_steps(3);
    let _ = writeln!(
        text,
        "Delete deletes the object behind: {}",
        harness.state().workbench.document().undo_steps() != steps
    );
    give(&mut harness, button.id);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    let bench = &harness.state().workbench;
    let _ = writeln!(
        text,
        "Esc: focus {:?}, still chosen {}",
        focused(&harness).is_some(),
        !bench.document().selection().is_empty()
    );
    super::write_out("on-a-button.txt", &text);
}

/// A menu, a drop-down, a number and a list row, used with keys alone once
/// the keyboard is on them.
#[test]
#[ignore = "writes how menus, drop-downs, numbers and rows take keys (ACCESS_OUT)"]
fn controls_with_keys_alone() {
    let mut text = String::new();
    let say = |harness: &H| {
        focused(harness).map_or_else(
            || "nowhere".to_string(),
            |id| {
                let all = heard(harness);
                let what = all.iter().find(|h| h.id == id);
                what.map_or_else(|| "not in the tree".into(), line)
            },
        )
    };
    let on = |harness: &mut H, name: &str, role: Role| {
        let found = heard(harness)
            .into_iter()
            .find(|h| h.name == name && h.role == role)
            .map(|h| h.id);
        if let Some(id) = found {
            give(harness, id);
        }
        found.is_some()
    };
    for (name, role) in [
        ("File", Role::Button),
        ("Collision", Role::ComboBox),
        ("Shading", Role::Button),
        ("Position X", Role::SpinButton),
        ("Width", Role::SpinButton),
        ("Cube", Role::Button),
    ] {
        let mut harness = with_cube(Mode::Model);
        let found = on(&mut harness, name, role);
        let _ = writeln!(text, "{name} ({role:?}) found {found}");
        for key in [
            Key::Space,
            Key::ArrowDown,
            Key::ArrowDown,
            Key::Tab,
            Key::Enter,
            Key::Escape,
            Key::Tab,
        ] {
            harness.key_press(key);
            harness.run_steps(4);
            let bench = &harness.state().workbench;
            let _ = writeln!(
                text,
                "  {key:?}: on {}; pop-up {}; steps {}; chosen {}; note {:?}",
                say(&harness),
                egui::Popup::is_any_open(&harness.ctx),
                bench.document().undo_steps(),
                bench.document().selection().len(),
                bench.note()
            );
        }
    }
    // Typing a place.
    let mut harness = with_cube(Mode::Model);
    let numbers: Vec<Heard> = heard(&harness)
        .into_iter()
        .filter(|h| h.role == Role::SpinButton && h.rect.min.y > 800.0)
        .collect();
    for h in &numbers {
        let _ = writeln!(text, "low number: {}", line(h));
    }
    if let Some(first) = numbers.first() {
        give(&mut harness, first.id);
        harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
        harness.event(Event::Text("2.5".into()));
        harness.run_steps(2);
        harness.key_press(Key::Enter);
        harness.run_steps(4);
        let bench = &harness.state().workbench;
        let cube = bench.document().selection()[0];
        let _ = writeln!(
            text,
            "typed 2.5: at {:?}, focus {}",
            bench
                .document()
                .scene()
                .object(cube)
                .map(|o| o.transform.position),
            say(&harness)
        );
    }
    super::write_out("with-keys.txt", &text);
}

/// Lets the app know that keys are used, not the mouse: a window opened
/// so takes the keyboard.
pub(super) fn use_keys(harness: &mut H) {
    harness.key_press(Key::F20);
    harness.run_steps(2);
}

/// The lit row of an open list, as a reader is told it: what the keyboard is
/// on, or on by way of the field it is in.
fn lit(harness: &H) -> Option<Heard> {
    let root = harness.root();
    let on = root
        .children_recursive()
        .find(|n| n.accesskit_node().is_focused())?;
    let id = u64::from(on.accesskit_node().locate().0);
    heard(harness).into_iter().find(|h| h.id == id)
}

/// What is told as it changes, now.
pub(super) fn news(harness: &H) -> Vec<String> {
    let all = heard(harness).into_iter();
    all.filter(|h| h.live).map(|h| h.name).collect()
}

/// Tab goes down the rows of the search, and Enter runs the lit one and
/// nothing else.
#[test]
fn enter_in_the_search_runs_one_thing() {
    let mut harness = with_cube(Mode::Model);
    let steps = harness.state().workbench.document().undo_steps();
    harness.key_press(Key::Space);
    harness.run_steps(3);
    let first = lit(&harness).expect("a lit row").name;
    // On to the second row, "Rotate", and past it and back.
    tab(&mut harness, false);
    tab(&mut harness, false);
    tab(&mut harness, true);
    let row = lit(&harness).expect("a lit row").name;
    assert!(row.starts_with("Rotate") && row != first, "{row}");
    // Far on: never to something behind.
    for _ in 0..30 {
        tab(&mut harness, false);
        let on = lit(&harness).expect("a lit row");
        assert_eq!(on.role, Role::ListBoxOption, "{on:?}");
    }
    for _ in 0..30 {
        tab(&mut harness, true);
    }
    tab(&mut harness, false);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    let workbench = &harness.state().workbench;
    assert_eq!(workbench.tool, Tool::Rotate);
    assert!(!workbench.is_search_open());
    assert_eq!(workbench.document().undo_steps(), steps, "nothing else");
}

/// Letters typed straight after Space belong to the search.
#[test]
fn typing_on_after_space_goes_into_the_search() {
    let mut harness = with_cube(Mode::Model);
    // All in one frame, as when the app is slow, or something types for a
    // person. (T, I and U are keys of their own.)
    let press = |harness: &mut H, key| {
        for pressed in [true, false] {
            harness.input_mut().events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
    };
    press(&mut harness, Key::Space);
    harness.input_mut().events.push(Event::Text(" ".into()));
    for (key, text) in [(Key::T, "t"), (Key::I, "i"), (Key::U, "u")] {
        press(&mut harness, key);
        harness.input_mut().events.push(Event::Text(text.into()));
    }
    harness.run_steps(4);
    let workbench = &harness.state().workbench;
    assert_eq!(workbench.search.query, "tiu");
    assert_eq!(workbench.tool, Tool::Select);
}

/// A list opened, used, and the search after it, all in one slow frame: a
/// cube is made and the search has the word. (Found by trying the app.)
#[test]
fn keys_after_one_that_opens_a_list_belong_to_the_list() {
    let mut harness = with_cube(Mode::Model);
    let objects = |h: &H| h.state().workbench.document().scene().walk().len();
    let before = objects(&harness);
    let keys = [Key::B, Key::Enter, Key::Space, Key::E, Key::R];
    for (key, text) in keys.into_iter().zip(["b", "", " ", "e", "r"]) {
        for pressed in [true, false] {
            harness.input_mut().events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            if pressed && !text.is_empty() {
                harness.input_mut().events.push(Event::Text(text.into()));
            }
        }
    }
    harness.run_steps(6);
    let workbench = &harness.state().workbench;
    assert_eq!(objects(&harness), before + 1);
    assert_eq!(workbench.search.query, "er");
    assert_eq!(workbench.tool, Tool::Select);
}

/// The four lists one moves through tell how many there are and which is
/// lit; with nothing to type in, the keyboard is told to be on that row.
#[test]
fn the_lists_tell_how_many_and_which_is_lit() {
    // The search.
    let mut harness = with_cube(Mode::Model);
    harness.key_press(Key::Space);
    harness.run_steps(3);
    harness.event(Event::Text("extru".into()));
    harness.run_steps(3);
    let row = lit(&harness).expect("a lit row");
    assert!(row.name.starts_with("Extrude"), "{row:?}");
    assert!(row.description.is_some_and(|d| d.len() > 10));
    let told = news(&harness);
    assert!(told.iter().any(|n| n.ends_with(" found")), "{told:?}");
    harness.event(Event::Text("zzz".into()));
    harness.run_steps(3);
    assert!(news(&harness).contains(&"0 found".to_string()));
    // The shape list and the tool menu, each with another key.
    for (mode, key, count, start) in [
        (Mode::Model, Key::B, " shapes", "Shape list: "),
        (Mode::Polygons, Key::E, " tools", "Tool menu: "),
    ] {
        let mut harness = with_cube(mode);
        harness.key_press(key);
        harness.run_steps(3);
        let first = lit(&harness).expect("a lit row");
        assert!(first.name.starts_with(start), "{first:?}");
        assert!(first.description.is_some());
        let told = news(&harness);
        assert!(told.iter().any(|n| n.ends_with(count)), "{told:?}");
        tab(&mut harness, false);
        let second = lit(&harness).expect("a lit row");
        assert_ne!(first.name, second.name);
        harness.key_press(Key::ArrowUp);
        harness.run_steps(2);
        assert_eq!(lit(&harness).map(|h| h.name), Some(first.name));
        harness.key_press(Key::Escape);
        harness.run_steps(3);
        assert_eq!(lit(&harness).map(|h| h.role), None, "closed");
    }
    // The boxes of the material graph.
    let mut harness = super::super::material_mode_tests::page();
    let document = harness.state().workbench.document().clone();
    harness
        .state_mut()
        .workbench
        .material()
        .open_search(glam::Vec2::ZERO, None, &document);
    harness.run_steps(4);
    let first = lit(&harness).expect("a lit row");
    tab(&mut harness, false);
    let second = lit(&harness).expect("a lit row");
    assert_ne!(first.name, second.name);
    assert!(news(&harness).iter().any(|n| n.ends_with(" found")));
}

/// In a window as small as it goes, the search keeps the lit row and its
/// line of keys in sight.
#[test]
fn the_search_keeps_the_lit_row_in_a_small_window() {
    for size in [[480.0, 300.0], [683.0, 384.0], [1440.0, 900.0]] {
        let mut harness = with_cube(Mode::Model);
        harness.set_size(size.into());
        harness.run_steps(3);
        harness.key_press(Key::Space);
        harness.run_steps(3);
        harness.event(Event::Text("exp".into()));
        harness.run_steps(3);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        if size[1] > 800.0 {
            // Where there is room, all that was found shows at once.
            let rows = heard(&harness).into_iter();
            let mut rows = rows.filter(|h| h.role == Role::ListBoxOption);
            let foot = |h: &Heard| h.rect.max.y;
            let keys = heard(&harness)
                .into_iter()
                .find(|h| h.name.starts_with('↑'))
                .map(|h| h.rect.min.y);
            assert!(rows.all(|h| Some(foot(&h)) < keys));
        }
        for step in 0..12 {
            let keys = heard(&harness)
                .into_iter()
                .find(|h| h.name.starts_with('↑'))
                .expect("the line of keys")
                .rect;
            assert!(window.contains_rect(keys), "{size:?}: {keys:?}");
            let row = lit(&harness).expect("a lit row").rect;
            assert!(
                row.min.y >= 0.0 && row.max.y <= keys.min.y,
                "{size:?}, {step} down: {row:?}, {keys:?}"
            );
            harness.key_press(Key::ArrowDown);
            harness.run_steps(30);
        }
    }
}

/// Everything that opens over the app: `places` and `second`'s lists.
fn over_the_app() -> Vec<(&'static str, H)> {
    let mut out: Vec<(&'static str, H)> = Vec::new();
    for (name, open) in WINDOWS {
        if name == "Command search" {
            continue;
        }
        let mut harness = with_cube(Mode::Model);
        use_keys(&mut harness);
        open(&mut harness.state_mut().workbench);
        out.push((name, harness));
    }
    type Open = fn(&mut H);
    let material: [(&'static str, Open); 3] = [
        ("Library", |h| {
            h.state_mut().workbench.material().browser.open = true;
        }),
        ("Starter graphs", |h| {
            h.state_mut().workbench.material().starters_open = true;
        }),
        ("Make your own box", |h| {
            let boxes = [matgraph::BoxId(1), matgraph::BoxId(2)];
            let workbench = &mut h.state_mut().workbench;
            workbench.material().canvas.selected = boxes.into();
            let document = workbench.document.clone();
            workbench.material().start_making(&document, &mut None);
        }),
    ];
    for (name, open) in material {
        let mut harness = super::super::material_mode_tests::page();
        use_keys(&mut harness);
        open(&mut harness);
        out.push((name, harness));
    }
    let mut harness = with_cube(Mode::Model);
    use_keys(&mut harness);
    let list = super::super::menu_lists::MenuList::ALL[0];
    harness.state_mut().workbench.open_menu_list(list);
    out.push(("A menu's list", harness));
    out
}

/// Every window and question has the keyboard as it opens, tells its name and
/// kind, is walked round and never left with Tab, shows where the keyboard
/// is, and closes with Esc (F-102, F-135).
#[test]
fn every_window_can_be_used_with_keys() {
    let mut wrong = Vec::new();
    for (name, mut harness) in over_the_app() {
        harness.run_steps(5);
        let mut fault = |what: String| wrong.push(format!("{name}: {what}"));
        let kinds = [Role::Dialog, Role::Window];
        let named = |h: &&Heard| kinds.contains(&h.role) && !h.name.is_empty();
        if !heard(&harness).iter().any(|h| named(&h)) {
            fault("doesn't say what it is".into());
        }
        let layer = |harness: &H| {
            let on = harness.ctx.memory(|m| m.focused())?;
            harness.ctx.read_response(on).map(|r| r.layer_id)
        };
        let Some(window) = layer(&harness) else {
            fault("the keyboard is nowhere".into());
            continue;
        };
        if window.order == egui::Order::Background {
            fault("the keyboard is behind it".into());
        }
        let mut order = Vec::new();
        for back in [false, true] {
            for _ in 0..12 {
                tab(&mut harness, back);
                if layer(&harness) != Some(window) {
                    fault(format!("Tab leaves it, back: {back}"));
                    break;
                }
                order.push(focused(&harness));
            }
        }
        // (Backwards the same way.)
        if order[..11] != order[12..23].iter().rev().copied().collect::<Vec<_>>()[..] {
            fault("Shift + Tab goes another way".into());
        }
        let all = heard(&harness);
        for id in order.iter().flatten() {
            let what = all.iter().find(|h| h.id == *id);
            if what.is_none_or(|h| h.name.is_empty()) {
                fault(format!("stops at something without a name: {what:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Esc closes a window and the keyboard is where it was.
#[test]
fn the_keyboard_goes_back_where_it_was() {
    for (name, open) in WINDOWS {
        // (Settings and the search are opened by a key of their own; these
        // questions have no Esc.)
        if ["Recover unsaved work", "Sculpt under modifiers"].contains(&name) {
            continue;
        }
        let mut harness = with_cube(Mode::Model);
        let button = heard(&harness)
            .into_iter()
            .find(|h| h.name == "Polygons mode")
            .unwrap();
        give(&mut harness, button.id);
        use_keys(&mut harness);
        open(&mut harness.state_mut().workbench);
        harness.run_steps(5);
        tab(&mut harness, false);
        assert_ne!(focused(&harness), Some(button.id), "{name}");
        harness.key_press(Key::Escape);
        harness.run_steps(5);
        assert_eq!(focused(&harness), Some(button.id), "{name}");
    }
}

/// Enter on a button of "Save changes?" is that button's, not Save's.
#[test]
fn enter_answers_a_question_as_the_button_it_is_on() {
    let mut harness = with_cube(Mode::Model);
    use_keys(&mut harness);
    harness.state_mut().workbench.file.asking = Some(crate::project::Pending::New);
    harness.run_steps(5);
    let on = |harness: &H| {
        let id = focused(harness);
        let all = heard(harness).into_iter();
        all.filter(|h| Some(h.id) == id).map(|h| h.name).next()
    };
    assert_eq!(on(&harness).as_deref(), Some("Save"));
    // Round to the first, then on from left to right.
    tab(&mut harness, false);
    assert_eq!(on(&harness).as_deref(), Some("Don't save"));
    tab(&mut harness, false);
    assert_eq!(on(&harness).as_deref(), Some("Cancel"));
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    let state = harness.state();
    assert!(!state.workbench.is_asking_to_save());
    assert!(
        state.actions.is_empty(),
        "nothing saved: {:?}",
        state.actions
    );
    assert!(!state.workbench.document().scene().walk().is_empty());
}

/// A list the app opens itself, by keys: the keyboard is on its first entry,
/// and the arrows walk it (F-116).
#[test]
fn a_pop_up_of_the_app_is_walked_with_keys() {
    for (mode, button) in [
        (Mode::Model, "Shading"),
        (Mode::Model, "Navigation controls"),
        (Mode::Paint, "Brush colour"),
    ] {
        let mut harness = with_cube(mode);
        let button = heard(&harness)
            .into_iter()
            .find(|h| h.name.contains(button) && h.is_control())
            .unwrap_or_else(|| panic!("no {button}"));
        let before = places::ids(&harness);
        give(&mut harness, button.id);
        harness.key_press(Key::Space);
        harness.run_steps(4);
        for key in [
            None,
            Some(Key::ArrowDown),
            Some(Key::ArrowDown),
            Some(Key::Tab),
        ] {
            if let Some(key) = key {
                harness.key_press(key);
                harness.run_steps(3);
            }
            let on = focused(&harness).expect("somewhere");
            assert!(
                !before.contains(&on),
                "{}: {key:?} goes behind",
                button.name
            );
            let all = heard(&harness);
            let named = all.iter().any(|h| h.id == on && !h.name.is_empty());
            assert!(named, "{}: {key:?} goes to nothing", button.name);
        }
        // (The first Esc may only leave a number in it.)
        for _ in 0..2 {
            if egui::Popup::is_any_open(&harness.ctx) {
                harness.key_press(Key::Escape);
                harness.run_steps(4);
            }
        }
        assert_eq!(focused(&harness), Some(button.id), "{}", button.name);
    }
}

/// F11 puts the keyboard in the console: a cube is made by typing, what it
/// says is told, and Tab leaves (F-113).
#[test]
fn the_console_is_used_with_keys_alone() {
    let mut harness = with_cube(Mode::Model);
    harness.key_press(Key::F11);
    harness.run_steps(4);
    let on = |harness: &H| {
        let id = focused(harness);
        heard(harness).into_iter().find(|h| Some(h.id) == id)
    };
    let line = on(&harness).expect("the keyboard is somewhere");
    assert_eq!(line.name, "Console line");
    harness.event(Event::Text("print(\"forty-two\");".into()));
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    let told = |harness: &H| news(harness).iter().any(|n| n.trim_end() == "forty-two");
    for _ in 0..500 {
        harness.step();
        if told(&harness) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(told(&harness), "{:?}", news(&harness));
    assert_eq!(on(&harness).map(|h| h.id), Some(line.id), "to type on");
    tab(&mut harness, false);
    let next = on(&harness).expect("the keyboard is somewhere");
    assert_ne!(next.id, line.id, "Tab leaves");
    tab(&mut harness, true);
    assert_eq!(on(&harness).map(|h| h.id), Some(line.id), "and comes back");
    // F11 again puts the panel away.
    harness.key_press(Key::F11);
    harness.run_steps(4);
    assert_ne!(focused(&harness), Some(line.id));
}

/// What Tab goes to is brought into sight.
#[test]
fn what_has_the_keyboard_is_in_sight() {
    let mut harness = with_cube(Mode::Paint);
    let last = heard(&harness)
        .into_iter()
        .rfind(|h| h.name.starts_with("Brush ") && h.inside == "Brush cards")
        .unwrap();
    give(&mut harness, last.id);
    harness.run_steps(30);
    let now = heard(&harness)
        .into_iter()
        .find(|h| h.id == last.id)
        .unwrap();
    assert!(now.rect.max.x <= 1440.0, "{now:?}");
}

/// Enter in a number keeps the keyboard there, and Esc on a control lets
/// go of nothing but the control.
#[test]
fn enter_and_esc_leave_the_keyboard_and_the_selection() {
    let mut harness = with_cube(Mode::Model);
    let number = heard(&harness)
        .into_iter()
        .find(|h| h.name == "Position X")
        .unwrap();
    give(&mut harness, number.id);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    let kept = focused(&harness) == Some(number.id);
    let button = heard(&harness)
        .into_iter()
        .find(|h| h.name == "Polygons mode")
        .unwrap();
    give(&mut harness, button.id);
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    let chosen = harness.state().workbench.document().selection().len();
    assert!(kept && chosen == 1, "kept {kept}, chosen {chosen}");
}
