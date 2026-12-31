//! The parts of a window and the ways between them, in a small window of its
//! own. Every layout of the app is gone through in
//! `workbench::access_tests::into`.

use super::super::{self as focus, InSight};
use super::*;
use egui::{Modifiers, WidgetInfo, WidgetType, vec2};
use egui_kittest::Harness;

/// What was done, and what shows.
#[derive(Default)]
struct App {
    pressed: Vec<&'static str>,
    /// How often the app's own Tab, W and Esc were heard.
    tabs: usize,
    tools: usize,
    left: usize,
    text: String,
    /// The second panel isn't there.
    alone: bool,
    /// The first button of the tools is gone.
    gone: bool,
}

type H = Harness<'static, App>;

fn button(ui: &mut Ui, app: &mut App, name: &'static str) -> Response {
    let button = ui.button(name);
    if button.clicked() {
        app.pressed.push(name);
    }
    button
}

fn window(ui: &mut Ui, app: &mut App) {
    focus::install(ui.ctx());
    let held = focus::HeldForButton::hold(ui.ctx());
    if !focus::typing(ui.ctx()) {
        let heard = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        app.tabs += usize::from(heard(Key::Tab));
        app.tools += usize::from(heard(Key::W));
        app.pressed.extend(heard(Key::Space).then_some("search"));
        if !focus::left_by_escape(ui.ctx()) && !egui::Popup::is_any_open(ui.ctx()) {
            app.left += usize::from(heard(Key::Escape));
        }
    }
    held.give_back(ui.ctx());
    in_part(ui, Part::Menus, "Menus", |ui| {
        ui.horizontal(|ui| {
            focus::one_stop(ui, "menus", |ui| {
                for (menu, entry) in [("File", "New"), ("Edit", "Undo")] {
                    focus::menu_button(ui, menu, |ui| {
                        button(ui, app, entry);
                        focus::menu_button(ui, "More", |ui| button(ui, app, "Inner"));
                        button(ui, app, "Last");
                    });
                }
            });
        });
    });
    in_part(ui, Part::Tools, "Tools", |ui| {
        focus::one_stop(ui, "tools", |ui| {
            if app.gone {
                ui.skip_ahead_auto_ids(1);
            } else {
                button(ui, app, "Cut");
            }
            button(ui, app, "Paste").right_click_menu(|ui| button(ui, app, "Paste as"));
        });
    });
    let panel = |ui: &mut Ui, tall: f32, panel, add: &mut dyn FnMut(&mut Ui)| {
        ui.allocate_ui(vec2(380.0, tall), |ui| focus::dock_panel(ui, panel, add));
    };
    panel(ui, 290.0, Panel::Viewport, &mut |ui| {
        button(ui, app, "Shading");
        for name in ["Left view", "Right view"] {
            let size = vec2(260.0, 120.0);
            let canvas = ui.allocate_response(size, egui::Sense::click_and_drag());
            focus::tell_canvas(&canvas, name, || "a cube".into());
            if right_click_in_view(&canvas) {
                app.pressed.push(name);
            }
        }
    });
    if !app.alone {
        panel(ui, 70.0, Panel::UvEditor, &mut |ui| {
            let canvas = ui.allocate_response(vec2(260.0, 60.0), egui::Sense::click());
            focus::tell_canvas(&canvas, "UVs", || "flat".into());
        });
    }
    panel(ui, 70.0, Panel::Attributes, &mut |ui| {
        egui::ScrollArea::vertical()
            .max_height(60.0)
            .show_in_sight(ui, |ui| {
                let field = ui.text_edit_singleline(&mut app.text);
                field.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Words"));
                button(ui, app, "Apply");
            });
    });
}

fn app(app: App) -> H {
    let mut harness = Harness::builder()
        .with_size(vec2(420.0, 640.0))
        .build_ui_state(window, app);
    harness.run_steps(2);
    harness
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
    harness.run_steps(3);
}

fn keys(harness: &mut H, all: &[Key]) {
    for key in all {
        press(harness, *key, Modifiers::NONE);
    }
}

fn on(harness: &H) -> String {
    use egui_kittest::kittest::NodeT;
    let id = harness
        .ctx
        .memory(|m| m.focused())
        .map(|id| id.accesskit_id());
    let root = harness.root();
    let mut all = root.children_recursive();
    let node = all.find(|n| Some(n.accesskit_node().locate().0) == id);
    let name = node.and_then(|n| n.accesskit_node().label());
    name.unwrap_or_default()
}

/// `F6` to what is called `name`.
fn to(harness: &mut H, name: &str) {
    for _ in 0..20 {
        if on(harness) == name {
            return;
        }
        keys(harness, &[Key::F6]);
    }
    panic!("F6 never came to {name}");
}

#[test]
fn f6_goes_round_all_parts_and_back() {
    let mut harness = app(App::default());
    // From the view in use, on to what comes after it.
    let mut there = Vec::new();
    for _ in 0..8 {
        keys(&mut harness, &[Key::F6]);
        there.push(on(&harness));
    }
    let round = [
        "Right view",
        "UVs",
        "Words",
        "File",
        "Cut",
        "Shading",
        "Left view",
    ];
    assert_eq!(there[..7], round);
    assert_eq!(there[7], round[0]);
    for name in round.iter().rev() {
        press(&mut harness, Key::F6, Modifiers::SHIFT);
        assert_eq!(on(&harness), *name);
    }
}

#[test]
fn a_part_remembers_where_one_was() {
    let mut harness = app(App::default());
    to(&mut harness, "Cut");
    keys(&mut harness, &[Key::ArrowDown]);
    assert_eq!(on(&harness), "Paste");
    keys(&mut harness, &[Key::Escape]);
    assert!(on(&harness).contains("view"), "{}", on(&harness));
    for _ in 0..7 {
        keys(&mut harness, &[Key::F6]);
        assert_ne!(on(&harness), "Cut");
    }
    // What isn't there any more is no place to go back to.
    to(&mut harness, "Paste");
    keys(&mut harness, &[Key::ArrowUp, Key::Escape]);
    harness.state_mut().gone = true;
    harness.run_steps(2);
    for _ in 0..7 {
        keys(&mut harness, &[Key::F6]);
        assert_ne!(on(&harness), "", "nowhere");
    }
}

#[test]
fn on_a_view_tab_and_esc_are_the_apps() {
    let mut harness = app(App::default());
    keys(&mut harness, &[Key::F6]);
    assert_eq!(on(&harness), "Right view");
    keys(&mut harness, &[Key::Tab, Key::W, Key::ArrowUp, Key::Escape]);
    assert_eq!(on(&harness), "Right view");
    let app = harness.state();
    assert_eq!((app.tabs, app.tools, app.left), (1, 1, 1));
    // Neither Space nor Enter presses it.
    keys(&mut harness, &[Key::Enter, Key::Space]);
    assert_eq!(harness.state().pressed, ["search"]);
}

#[test]
fn on_a_button_only_its_own_keys_are_not_the_apps() {
    let mut harness = app(App::default());
    to(&mut harness, "Cut");
    keys(&mut harness, &[Key::W, Key::Space, Key::Enter]);
    assert_eq!(harness.state().pressed, ["Cut", "Cut"]);
    assert_eq!(harness.state().tools, 1);
    // In a text a letter is a letter.
    to(&mut harness, "Words");
    keys(&mut harness, &[Key::W]);
    assert_eq!(harness.state().tools, 1);
    // Esc leads out, and is no more than that.
    keys(&mut harness, &[Key::Escape]);
    assert!(on(&harness).contains("view") || on(&harness) == "UVs");
    assert_eq!(harness.state().left, 0);
}

#[test]
fn menus_by_arrows() {
    let mut harness = app(App::default());
    keys(&mut harness, &[Key::F10]);
    harness.run_steps(2);
    assert_eq!(on(&harness), "New");
    keys(&mut harness, &[Key::ArrowRight]);
    harness.run_steps(2);
    assert_eq!(on(&harness), "Undo");
    // Round to the first.
    keys(&mut harness, &[Key::ArrowRight]);
    harness.run_steps(2);
    assert_eq!(on(&harness), "New");
    keys(&mut harness, &[Key::ArrowDown, Key::ArrowRight]);
    harness.run_steps(2);
    assert_eq!(on(&harness), "Inner");
    keys(&mut harness, &[Key::ArrowLeft]);
    harness.run_steps(2);
    assert!(on(&harness).starts_with("More"), "{}", on(&harness));
    keys(&mut harness, &[Key::ArrowDown, Key::Enter]);
    assert_eq!(harness.state().pressed, ["Last"]);
    keys(&mut harness, &[Key::Escape]);
    harness.run_steps(2);
    assert_eq!(on(&harness), "File");
}

#[test]
fn shift_f10_is_a_right_click() {
    let mut harness = app(App::default());
    to(&mut harness, "Cut");
    press(&mut harness, Key::F10, Modifiers::SHIFT);
    assert!(nothing_opened(&harness.ctx), "a button without a menu");
    assert!(!nothing_opened(&harness.ctx), "told once");
    keys(&mut harness, &[Key::ArrowDown]);
    press(&mut harness, Key::F10, Modifiers::SHIFT);
    harness.run_steps(2);
    assert_eq!(on(&harness), "Paste as");
    assert!(!nothing_opened(&harness.ctx));
    keys(&mut harness, &[Key::Escape]);
    harness.run_steps(2);
    assert_eq!(on(&harness), "Paste");
    // In a view it is the view's.
    keys(&mut harness, &[Key::Escape]);
    let view = on(&harness);
    press(&mut harness, Key::F10, Modifiers::SHIFT);
    let pressed = &harness.state().pressed;
    assert_eq!(pressed.last().copied(), Some(view.as_str()));
}

/// Clicking a panel gives it the keys; a bar, or the mouse merely resting
/// somewhere, doesn't.
#[test]
fn whose_keys_they_are() {
    let mut harness = app(App::default());
    let middle = |harness: &H, name: &str| {
        use egui_kittest::kittest::Queryable;
        harness.get_by_label(name).rect().center()
    };
    let click = |harness: &mut H, name: &str| {
        let at = middle(harness, name);
        harness.hover_at(at);
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run_steps(2);
    };
    main_panel(&harness.ctx, Panel::Viewport);
    assert_eq!(keys_go_to(&harness.ctx), Some(Panel::Viewport));
    let uvs = middle(&harness, "UVs");
    harness.hover_at(uvs);
    harness.run_steps(2);
    assert_eq!(keys_go_to(&harness.ctx), Some(Panel::Viewport));
    assert_eq!(mouse_over(&harness.ctx), Some(Panel::UvEditor));
    click(&mut harness, "UVs");
    assert_eq!(keys_go_to(&harness.ctx), Some(Panel::UvEditor));
    click(&mut harness, "Cut");
    assert_eq!(keys_go_to(&harness.ctx), Some(Panel::UvEditor), "a tool");
    // The panel goes: the layout's own has the keys.
    harness.state_mut().alone = true;
    harness.run_steps(2);
    assert_eq!(keys_go_to(&harness.ctx), Some(Panel::Viewport));
    // Another layout.
    harness.state_mut().alone = false;
    harness.run_steps(2);
    click(&mut harness, "Left view");
    main_panel(&harness.ctx, Panel::UvEditor);
    assert_eq!(keys_go_to(&harness.ctx), Some(Panel::UvEditor));
}

/// Nobody reads the tree: it is made for one frame alone, for the names, and
/// handed on to nobody.
#[test]
fn the_names_are_there_without_a_screen_reader() {
    let ctx = Context::default();
    let mut app = App::default();
    let mut frame = || {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420.0, 640.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| window(ui, &mut app));
        output.textures_delta.clear();
        assert!(output.platform_output.accesskit_update.is_none());
    };
    frame();
    read_fields(&ctx);
    frame();
    let found = fields(&ctx);
    let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Words"]);
    assert_eq!(found[0].place, "Attributes panel");
    frame();
    assert!(!focus::listened_to(&ctx), "for one frame alone");
}

/// Any keys in any order: the keyboard is never lost for good, and nothing
/// panics.
#[test]
fn any_keys_in_any_order() {
    let all = [
        Key::F6,
        Key::F10,
        Key::Tab,
        Key::Escape,
        Key::Enter,
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::Space,
        Key::W,
    ];
    let mut seed = 0x2f6e_2b1d_u32;
    let mut harness = app(App::default());
    for step in 0..600 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let key = all[(seed >> 16) as usize % all.len()];
        let shift = seed >> 8 & 7 == 0;
        let modifiers = if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        harness.event(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        // (Often several in one frame.)
        if seed >> 12 & 3 != 0 {
            harness.step();
        }
        if step % 97 == 0 {
            harness.state_mut().gone = seed >> 5 & 1 == 0;
            harness.state_mut().alone = seed >> 6 & 1 == 0;
        }
    }
    harness.run_steps(4);
    keys(
        &mut harness,
        &[Key::Escape, Key::Escape, Key::Escape, Key::F6],
    );
    assert_ne!(on(&harness), "", "F6 always leads somewhere");
}
