//! The keyboard in things drawn over the app, each rule by itself. Every
//! window and question of the app is walked in `workbench::access_tests`.

use super::*;
use crate::dialog::{self, Dialog};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

/// What is open, and what was done.
#[derive(Default)]
struct App {
    window: bool,
    beside: bool,
    question: bool,
    pop_up: bool,
    text: String,
    done: Vec<&'static str>,
}

type H = Harness<'static, App>;

/// An app with buttons on each side of where its windows open.
fn app() -> H {
    let mut harness = Harness::builder().with_size([800.0, 600.0]).build_ui_state(
        |ui, app: &mut App| {
            install(ui.ctx());
            let ctx = ui.ctx().clone();
            // As the workbench does before it looks at keys.
            dialog::HeldForWindow::hold(&ctx, app.window).give_back(&ctx);
            ui.horizontal(|ui| {
                if ui.button("Open").clicked() {
                    app.window = true;
                }
                if ui.button("Ask").clicked() {
                    app.question = true;
                }
                let button = ui.button("Colours");
                let shown = Popup::from_toggle_button_response(&button).show_with_keys(|ui| {
                    for name in ["Red", "Green", "Blue"] {
                        if ui.button(name).clicked() {
                            app.done.push("colour");
                        }
                    }
                });
                app.pop_up = shown.is_some();
            });
            ui.add_space(500.0);
            let _ = ui.button("Behind, below");
            let outcome = app.window.then(|| {
                let window = Dialog::new("Export", 300.0);
                let window = if app.beside { window.beside() } else { window };
                window.show(&ctx, |d| {
                    d.header(true, |_| {});
                    d.body(|ui| {
                        let _ = ui.button("Format");
                        ui.add(egui::TextEdit::singleline(&mut app.text));
                        let _ = ui.add_enabled(false, egui::Button::new("Greyed out"));
                        for i in 0..40 {
                            let _ = ui.button(format!("Row {i}"));
                        }
                    });
                    d.footer(None, |ui| {
                        if dialog::main_button(ui, "Go").clicked() {
                            app.done.push("go");
                        }
                        if dialog::plain_button(ui, "Cancel").clicked() {
                            app.window = false;
                        }
                    });
                })
            });
            if let Some(outcome) = outcome {
                let (enter, escape) = dialog::enter_or_escape(&ctx);
                if enter {
                    app.done.push("go");
                }
                app.window &= !(outcome.closed || escape);
            }
            if app.question {
                Dialog::new("Merge?", 300.0).modal().show(&ctx, |d| {
                    d.header(false, |_| {});
                    d.body(|ui| ui.label("It will look different."));
                    d.footer(None, |ui| {
                        if dialog::main_button(ui, "Merge anyway").clicked() {
                            app.done.push("merged");
                            app.question = false;
                        }
                        if dialog::safe_button(ui, "Leave it").clicked() {
                            app.question = false;
                        }
                    });
                });
            }
        },
        App::default(),
    );
    crate::theme::apply(&harness.ctx);
    harness.run_steps(3);
    harness
}

/// The name of what has the keyboard, or "nothing".
fn on<S>(harness: &Harness<'static, S>) -> String {
    let Some(focused) = harness.ctx.memory(|m| m.focused()) else {
        return "nothing".into();
    };
    let id = u64::from(focused.accesskit_id());
    harness
        .root()
        .children_recursive()
        .find(|n| u64::from(n.accesskit_node().locate().0) == id)
        .and_then(|n| n.accesskit_node().label())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "a field".into())
}

fn key(harness: &mut H, key: Key) {
    harness.key_press(key);
    harness.run_steps(3);
}

fn back(harness: &mut H) {
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run_steps(3);
}

/// Goes to the app's button called `name`, as a screen reader does, and
/// presses it.
fn press(harness: &mut H, name: &str) {
    harness.get_by_label(name).focus();
    harness.run_steps(2);
    key(harness, Key::Enter);
}

#[test]
fn a_window_takes_the_keyboard_keeps_it_and_gives_it_back() {
    let mut harness = app();
    press(&mut harness, "Open");
    assert!(harness.state().window);
    assert_eq!(on(&harness), "Export");
    key(&mut harness, Key::Tab);
    assert_eq!(on(&harness), "Close window");
    key(&mut harness, Key::Tab);
    assert_eq!(on(&harness), "Format");
    // Round it, both ways, never behind it.
    let mut seen = vec![on(&harness)];
    for _ in 0..45 {
        key(&mut harness, Key::Tab);
        seen.push(on(&harness));
    }
    assert_eq!(seen[1], "a field");
    assert_eq!(seen[2], "Row 0", "what is greyed out is passed over");
    assert_eq!(seen[42..46], ["Cancel", "Go", "Close window", "Format"]);
    back(&mut harness);
    back(&mut harness);
    assert_eq!(on(&harness), "Go");
    key(&mut harness, Key::Escape);
    assert!(!harness.state().window);
    assert_eq!(on(&harness), "Open");
}

#[test]
fn enter_is_the_main_button_but_on_another_it_is_that_ones() {
    let mut harness = app();
    press(&mut harness, "Open");
    key(&mut harness, Key::Enter);
    assert_eq!(harness.state().done, ["go"]);
    // (The buttons at the foot are gone through as they are read.)
    back(&mut harness);
    back(&mut harness);
    assert_eq!(on(&harness), "Cancel");
    key(&mut harness, Key::Enter);
    assert_eq!(harness.state().done, ["go"], "only Cancel");
    assert!(!harness.state().window);
}

#[test]
fn what_gets_the_keyboard_is_framed_and_scrolled_to() {
    let mut harness = app();
    press(&mut harness, "Open");
    assert_eq!(frames(&harness).len(), 1, "round the title");
    for _ in 0..24 {
        key(&mut harness, Key::Tab);
        harness.run_steps(20);
        assert_eq!(frames(&harness).len(), 1, "{}", on(&harness));
    }
    assert_eq!(on(&harness), "Row 20");
    let row = harness.get_by_label("Row 20").rect();
    let foot = harness.get_by_label("Go").rect();
    let head = harness.get_by_label("Close window").rect();
    assert!(
        row.max.y <= foot.min.y && row.min.y >= head.max.y,
        "{row:?}"
    );
}

#[test]
fn arrows_stay_in_the_window() {
    let mut harness = app();
    press(&mut harness, "Open");
    back(&mut harness);
    assert_eq!(on(&harness), "Go");
    for way in [
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowDown,
        Key::ArrowUp,
    ] {
        key(&mut harness, way);
        let at = on(&harness);
        let behind = ["Open", "Ask", "Colours", "Behind, below", "nothing"];
        assert!(!behind.contains(&at.as_str()), "{way:?}: {at}");
    }
}

#[test]
fn with_the_mouse_nothing_is_framed_and_enter_still_presses_the_main_button() {
    let mut harness = app();
    harness.get_by_label("Open").click();
    harness.run_steps(4);
    assert!(harness.state().window);
    assert_eq!(frames(&harness).len(), 0);
    // Typing in a field chosen with the mouse frames nothing either.
    let field = harness
        .get_all_by_role(Role::TextInput)
        .next()
        .expect("the field")
        .rect();
    harness.hover_at(field.center());
    harness.drag_at(field.center());
    harness.drop_at(field.center());
    harness.run_steps(2);
    harness.event(Event::Text("a".into()));
    harness.key_press(Key::A);
    harness.run_steps(2);
    assert_eq!(harness.state().text, "a");
    assert_eq!(frames(&harness).len(), 0);
    key(&mut harness, Key::Enter);
    assert!(harness.state().done.is_empty(), "only the typing ended");
    key(&mut harness, Key::Enter);
    assert_eq!(harness.state().done, ["go"]);
}

#[test]
fn a_window_beside_the_work_leaves_the_keyboard_to_the_mouse() {
    let mut harness = app();
    harness.state_mut().beside = true;
    harness.get_by_label("Open").click();
    harness.run_steps(4);
    assert_eq!(on(&harness), "nothing");
    // Opened with a key it takes it like any other.
    let mut harness = app();
    harness.state_mut().beside = true;
    press(&mut harness, "Open");
    assert_eq!(on(&harness), "Export");
}

#[test]
fn a_question_has_the_keyboard_on_its_safe_button_and_says_what_it_is() {
    let mut harness = app();
    press(&mut harness, "Ask");
    assert_eq!(on(&harness), "Leave it");
    let question = harness.get_by_role_and_label(Role::Dialog, "Merge?");
    assert!(question.accesskit_node().is_modal());
    key(&mut harness, Key::Enter);
    assert!(!harness.state().question);
    assert!(harness.state().done.is_empty());
    assert_eq!(on(&harness), "Ask");
    // Space, and Tab to the other.
    press(&mut harness, "Ask");
    key(&mut harness, Key::Tab);
    assert_eq!(on(&harness), "Merge anyway");
    key(&mut harness, Key::Space);
    assert_eq!(harness.state().done, ["merged"]);
}

#[test]
fn a_pop_up_opened_with_a_key_is_walked_and_left_with_keys() {
    let mut harness = app();
    press(&mut harness, "Colours");
    assert!(harness.state().pop_up);
    assert_eq!(on(&harness), "Red");
    key(&mut harness, Key::ArrowDown);
    assert_eq!(on(&harness), "Green");
    key(&mut harness, Key::Tab);
    assert_eq!(on(&harness), "Blue");
    key(&mut harness, Key::ArrowDown);
    assert_eq!(on(&harness), "Blue", "nothing lower in it");
    key(&mut harness, Key::Tab);
    assert_eq!(on(&harness), "Red");
    key(&mut harness, Key::Escape);
    assert!(!harness.state().pop_up);
    assert_eq!(on(&harness), "Colours");
}

#[test]
fn a_pop_up_opened_with_the_mouse_leaves_the_keyboard_alone() {
    let mut harness = app();
    harness.get_by_label("Colours").click();
    harness.run_steps(4);
    assert!(harness.state().pop_up);
    assert_eq!(
        (on(&harness).as_str(), frames(&harness).len()),
        ("nothing", 0)
    );
}

fn event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn what_follows_a_key_that_opens_something_waits_a_frame() {
    let mut events = vec![
        event(Key::A, false),
        event(Key::Space, true),
        Event::Text(" ".into()),
        event(Key::Space, false),
        event(Key::B, true),
        Event::Text("b".into()),
        Event::PointerGone,
        event(Key::B, false),
        Event::Text("ox cut".into()),
    ];
    let later = after_opening(&mut events);
    assert_eq!(
        events,
        [
            event(Key::A, false),
            event(Key::Space, true),
            Event::Text(" ".into()),
            event(Key::Space, false),
            Event::PointerGone,
        ]
    );
    assert_eq!(
        later,
        [
            event(Key::B, true),
            Event::Text("b".into()),
            event(Key::B, false),
            Event::Text("ox cut".into()),
        ]
    );
    // B and E open lists; with Ctrl they are commands.
    for key in [Key::B, Key::E] {
        let own = Event::Text(key.name().to_lowercase());
        let mut events = vec![event(key, true), own, event(Key::Enter, true)];
        assert_eq!(after_opening(&mut events), [event(Key::Enter, true)]);
        assert_eq!(events.len(), 2);
    }
    // Without such a key, or with nothing after it, nothing waits.
    for mut events in [
        vec![],
        vec![event(Key::W, true), Event::Text("w".into())],
        vec![event(Key::B, true), Event::Text("b".into())],
        vec![event(Key::Space, true), Event::Text(" ".into())],
    ] {
        let before = events.clone();
        assert!(after_opening(&mut events).is_empty());
        assert_eq!(events, before);
    }
}

/// Calls `look` with the name and the text of every file of this crate that
/// isn't a test.
pub(super) fn each_source(mut look: impl FnMut(&str, &str)) {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut folders = vec![folder];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.display().to_string();
            if name.ends_with(".rs") && !name.contains("tests") {
                look(&name, &std::fs::read_to_string(&path).unwrap());
            }
        }
    }
}

#[test]
fn every_pop_up_of_the_app_is_one_for_keys() {
    let mut left = Vec::new();
    each_source(|name, text| {
        for start in [
            "Popup::menu(",
            "Popup::from_toggle",
            "Popup::from_response(",
        ] {
            for (at, _) in text.match_indices(start) {
                let rest = &text[at..];
                let plain = rest.find(".show(").unwrap_or(usize::MAX);
                let ours = rest.find(".show_with_keys(").unwrap_or(usize::MAX);
                if ours >= plain {
                    left.push(name.to_string());
                }
            }
        }
    });
    each_source(|name, text| {
        // (`focus::menu_button` is what makes them.)
        if text.contains("ui.menu_button(") && !name.ends_with("focus.rs") {
            left.push(name.to_string());
        }
        // (`focus::RightClickMenu` is, for a right click's: Shift + F10
        // opens it too.)
        if text.contains(".context_menu(") {
            left.push(name.to_string());
        }
    });
    assert!(left.is_empty(), "shown without its keys: {left:?}");
}
