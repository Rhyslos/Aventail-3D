//! What is one stop for `Tab`, the arrows inside it, and that the keyboard
//! is never lost (F-105 to F-108). Every place of the app is gone through in
//! `workbench::access_tests::stops`.

use super::super::{self as focus, InSight, WithKeys};
use egui::{Id, Key, Modifiers, Sense, Ui, WidgetInfo, WidgetType, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

/// What was done, and what shows.
#[derive(Default)]
struct App {
    number: f32,
    name: String,
    renaming: Option<String>,
    over: Option<String>,
    gone: Vec<&'static str>,
    pressed: Vec<String>,
    chosen: usize,
    /// How often the app's own Esc was heard.
    left: usize,
}

type H = Harness<'static, App>;

fn button(ui: &mut Ui, app: &mut App, name: &'static str) {
    if app.gone.contains(&name) {
        // (Or the next one would have its id.)
        ui.skip_ahead_auto_ids(1);
        return;
    }
    let ready = !app.gone.contains(&"every button") || name != "Three";
    if ui.add_enabled(ready, egui::Button::new(name)).clicked() {
        app.pressed.push(name.into());
    }
}

fn row(ui: &mut Ui, app: &mut App, at: usize) {
    let name = format!("Row {at}");
    let (rect, _) = ui.allocate_exact_size(vec2(300.0, 24.0), Sense::hover());
    let row = ui.interact(rect, Id::new(("row", at)), Sense::click());
    row.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
    let place = focus::Place {
        at,
        count: 12,
        depth: None,
    };
    focus::tell_entry(&row, place, app.chosen == at);
    if row.clicked() {
        app.pressed.push(name);
    }
    let part = |x: f32| egui::Rect::from_min_size(rect.min + vec2(x, 2.0), vec2(20.0, 20.0));
    let eye = ui.interact(part(200.0), row.id.with("eye"), Sense::click());
    eye.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Eye {at}")));
    let tick = ui.interact(part(240.0), row.id.with("tick"), Sense::click());
    tick.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Tick {at}")));
    if at == 1 {
        if let Some(text) = &mut app.renaming {
            let id = Id::new("rename");
            let field = egui::TextEdit::singleline(text).id(id).desired_width(80.0);
            let field = ui.put(part(100.0).with_max_x(rect.min.x + 190.0), field);
            field.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "New name"));
            focus::then_to(ui.ctx(), id, row.id);
            if field.lost_focus() {
                app.renaming = None;
            }
        }
        if tick.clicked() {
            app.renaming = Some("Cube".into());
            ui.memory_mut(|m| m.request_focus(Id::new("rename")));
        }
    }
}

fn window(ui: &mut Ui, app: &mut App) {
    focus::install(ui.ctx());
    if ui.input(|i| i.key_pressed(Key::Escape))
        && !focus::in_use(ui.ctx())
        && !egui::Popup::is_any_open(ui.ctx())
        && !focus::left_by_escape(ui.ctx())
    {
        app.left += 1;
    }
    // A key of the app's own that has a name typed over the view.
    let over = Id::new("over the view");
    if !focus::in_use(ui.ctx()) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::C)) {
        app.over = Some(String::new());
        ui.memory_mut(|m| m.request_focus(over));
    }
    if let Some(text) = &mut app.over {
        let field = ui.add(egui::TextEdit::singleline(text).id(over));
        field.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Over the view"));
        if field.lost_focus() {
            app.over = None;
        }
    }
    let first = ui.button("First");
    egui::Popup::menu(&first).show_with_keys(|ui| ui.button("Only entry"));
    ui.horizontal(|ui| {
        focus::one_stop(ui, "tools", |ui| {
            button(ui, app, "One");
            button(ui, app, "Two");
            let number = crate::number_field::NumberField::new(&mut app.number);
            let number = ui.add(number);
            number.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, "Number"));
            button(ui, app, "Three");
        });
    });
    ui.set_max_width(320.0);
    ui.horizontal(|ui| {
        for (at, name) in ["Left", "Middle", "Right"].into_iter().enumerate() {
            let tab = ui.button(name);
            focus::tell_tab(&tab, at, 3, at == 1);
        }
    });
    // Two rows side by side (the toolkit gives both one id).
    for row in [["Red", "Blue"], ["Small", "Large"]] {
        ui.horizontal(|ui| {
            focus::together(ui);
            for name in row {
                let _ = ui.button(name);
            }
        });
    }
    let field = egui::TextEdit::singleline(&mut app.name);
    let field = ui.add(field);
    field.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Name"));
    let outer = egui::ScrollArea::vertical()
        .id_salt("outer")
        .max_height(200.0);
    outer.show_in_sight(ui, |ui| {
        ui.add_space(150.0);
        let inner = egui::ScrollArea::vertical()
            .id_salt("inner")
            .max_height(100.0);
        inner.show_in_sight(ui, |ui| {
            focus::tell_rows(ui, "Rows", false, false);
            for at in 0..12 {
                row(ui, app, at);
            }
        });
        ui.add_space(100.0);
        let _ = ui.button("Last");
    });
}

fn app() -> H {
    let mut harness = Harness::builder()
        .with_size([400.0, 500.0])
        .build_ui_state(window, App::default());
    crate::theme::apply(&harness.ctx);
    harness.run_steps(3);
    harness
}

/// The name of what has the keyboard.
fn on(harness: &H) -> String {
    let Some(focused) = harness.ctx.memory(|m| m.focused()) else {
        return "nothing".into();
    };
    let id = u64::from(focused.accesskit_id());
    let all = harness.root();
    let mut all = all.children_recursive();
    all.find(|n| u64::from(n.accesskit_node().locate().0) == id)
        .and_then(|n| n.accesskit_node().label())
        .unwrap_or_else(|| "something gone".into())
}

fn key(harness: &mut H, key: Key) -> String {
    harness.key_press(key);
    harness.run_steps(4);
    on(harness)
}

fn back(harness: &mut H) -> String {
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run_steps(4);
    on(harness)
}

fn go(harness: &mut H, name: &str) {
    harness.get_by_label(name).focus();
    harness.run_steps(3);
    assert_eq!(on(harness), name);
}

fn click(harness: &mut H, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

#[test]
fn a_row_of_buttons_a_list_and_tabs_are_one_stop_each() {
    let mut harness = app();
    go(&mut harness, "First");
    let round = [
        "One", "Number", "Middle", "Red", "Small", "Name", "Row 0", "Last", "First",
    ];
    for name in round {
        assert_eq!(key(&mut harness, Key::Tab), name);
    }
    for name in round[..8].iter().rev() {
        assert_eq!(back(&mut harness), *name);
    }
    // The chosen row, until the keyboard was on another.
    harness.state_mut().chosen = 4;
    harness.run_steps(2);
    go(&mut harness, "Name");
    assert_eq!(key(&mut harness, Key::Tab), "Row 0", "it was there");
}

#[test]
fn arrows_home_and_end_move_inside_a_row_and_never_leave_it() {
    let mut harness = app();
    go(&mut harness, "One");
    assert_eq!(key(&mut harness, Key::ArrowLeft), "One");
    assert_eq!(key(&mut harness, Key::ArrowDown), "One");
    assert_eq!(key(&mut harness, Key::ArrowRight), "Two");
    // Past the number, which uses the arrows itself.
    assert_eq!(key(&mut harness, Key::ArrowRight), "Three");
    assert_eq!(key(&mut harness, Key::ArrowRight), "Three");
    assert_eq!(key(&mut harness, Key::Home), "One");
    assert_eq!(key(&mut harness, Key::End), "Three");
    // `Tab` comes back to where it was.
    assert_eq!(key(&mut harness, Key::Tab), "Middle");
    assert_eq!(back(&mut harness), "Three");
    assert_eq!(key(&mut harness, Key::Enter), "Three");
    assert_eq!(harness.state().pressed, ["Three"]);
}

#[test]
fn a_list_is_walked_by_rows_and_into_a_row() {
    let mut harness = app();
    go(&mut harness, "Row 0");
    assert_eq!(key(&mut harness, Key::ArrowUp), "Row 0");
    assert_eq!(key(&mut harness, Key::ArrowDown), "Row 1");
    assert_eq!(key(&mut harness, Key::ArrowRight), "Eye 1");
    assert_eq!(key(&mut harness, Key::ArrowDown), "Eye 2");
    assert_eq!(key(&mut harness, Key::ArrowRight), "Tick 2");
    assert_eq!(key(&mut harness, Key::ArrowRight), "Tick 2");
    assert_eq!(key(&mut harness, Key::ArrowLeft), "Eye 2");
    assert_eq!(key(&mut harness, Key::ArrowLeft), "Row 2");
    assert_eq!(key(&mut harness, Key::ArrowLeft), "Row 2");
    assert_eq!(key(&mut harness, Key::End), "Row 11");
    assert_eq!(key(&mut harness, Key::ArrowDown), "Row 11");
    assert_eq!(key(&mut harness, Key::Home), "Row 0");
}

#[test]
fn a_field_in_a_list_is_a_stop_only_in_the_row_in_use() {
    let mut harness = app();
    harness.state_mut().renaming = Some("Cube".into());
    harness.run_steps(2);
    go(&mut harness, "Row 1");
    assert_eq!(key(&mut harness, Key::Tab), "New name");
    // On to another row: the name typed is done with there.
    go(&mut harness, "Row 2");
    harness.state_mut().renaming = Some("Cube".into());
    harness.run_steps(2);
    assert_eq!(key(&mut harness, Key::Tab), "Last");
}

#[test]
fn enter_keeps_the_keyboard_on_a_field_and_esc_lets_go() {
    let mut harness = app();
    for name in ["Number", "Name"] {
        go(&mut harness, name);
        harness.event(egui::Event::Text("7".into()));
        harness.run_steps(2);
        assert_eq!(key(&mut harness, Key::Enter), name);
    }
    assert_eq!(harness.state().number, 7.0);
    assert_eq!(harness.state().name, "7");
    // Esc puts back what is being typed and stays; with nothing typed it
    // lets go, and does nothing else; the next is the app's.
    go(&mut harness, "Number");
    harness.event(egui::Event::Text("9".into()));
    harness.run_steps(2);
    assert_eq!(key(&mut harness, Key::Escape), "Number");
    assert_eq!(harness.state().number, 7.0);
    assert_eq!(key(&mut harness, Key::Escape), "nothing");
    go(&mut harness, "Two");
    assert_eq!(key(&mut harness, Key::Escape), "nothing");
    assert_eq!(harness.state().left, 0);
    key(&mut harness, Key::Escape);
    assert_eq!(harness.state().left, 1);
}

#[test]
fn whoever_uses_the_mouse_has_the_apps_keys_back_after_enter() {
    let mut harness = app();
    click(&mut harness, "Number");
    assert_eq!(on(&harness), "Number");
    harness.event(egui::Event::Text("5".into()));
    harness.run_steps(2);
    assert_eq!(key(&mut harness, Key::Enter), "nothing");
    assert_eq!(harness.state().number, 5.0);
    // Going on with `Tab` from there too.
    click(&mut harness, "Name");
    harness.event(egui::Event::Text("5".into()));
    harness.run_steps(2);
    for name in ["Small", "Red", "Middle", "Number"] {
        assert_eq!(back(&mut harness), name);
    }
    assert_eq!(key(&mut harness, Key::Enter), "nothing");
}

#[test]
fn a_button_that_goes_leaves_the_keyboard_beside_it() {
    let mut harness = app();
    go(&mut harness, "Two");
    harness.state_mut().gone.push("Two");
    harness.run_steps(5);
    assert_eq!(on(&harness), "One", "the nearest in its row");
    // Greyed out is as good as gone; the number beside it isn't of the row.
    go(&mut harness, "Three");
    harness.state_mut().gone.push("every button");
    harness.run_steps(5);
    assert_eq!(on(&harness), "One");
}

#[test]
fn a_name_typed_in_a_row_leaves_the_keyboard_on_the_row() {
    for end in [Key::Enter, Key::Escape] {
        let mut harness = app();
        go(&mut harness, "Tick 1");
        assert_eq!(key(&mut harness, Key::Enter), "New name");
        assert_eq!(key(&mut harness, end), "Row 1", "{end:?}");
        assert!(harness.state().renaming.is_none());
        assert_eq!(harness.state().left, 0);
    }
}

/// A name typed over the view, begun with a key: the app's keys work again
/// at once, and don't go to whatever is nearest.
#[test]
fn a_name_typed_over_the_view_gives_the_keys_back_to_it() {
    for end in [Key::Enter, Key::Escape] {
        let mut harness = app();
        assert_eq!(key(&mut harness, Key::C), "Over the view");
        harness.event(egui::Event::Text("Rock".into()));
        harness.run_steps(2);
        assert_eq!(key(&mut harness, end), "nothing", "{end:?}");
        assert!(harness.state().over.is_none());
        assert_eq!(harness.state().left, 0);
    }
}

#[test]
fn a_menu_closed_gives_the_keyboard_back_and_the_next_esc_only_lets_go() {
    let mut harness = app();
    go(&mut harness, "First");
    assert_eq!(key(&mut harness, Key::Enter), "Only entry");
    assert_eq!(key(&mut harness, Key::Escape), "First");
    assert_eq!(key(&mut harness, Key::Escape), "nothing");
    assert_eq!(harness.state().left, 0);
}

#[test]
fn everything_in_the_window_is_framed_and_brought_into_sight() {
    let mut harness = app();
    go(&mut harness, "Row 0");
    let mut seen = Vec::new();
    for way in [Key::End, Key::Tab, Key::Tab] {
        key(&mut harness, way);
        harness.run_steps(90);
        let name = on(&harness);
        let rect = harness.get_by_label(&name).rect();
        let frames = focus::frames(&harness);
        assert_eq!(frames.len(), 1, "{name}");
        // The whole of it, not what of it isn't scrolled away.
        assert!(
            frames[0].contains_rect(rect),
            "{name}: {frames:?}, {rect:?}"
        );
        seen.push(name);
    }
    assert_eq!(seen, ["Row 11", "Last", "First"]);
    // The frame has its dark line inside, for a light ground.
    let dark = |s: &egui::epaint::ClippedShape| {
        matches!(&s.shape, egui::Shape::Rect(r)
            if r.stroke.color == crate::theme::KEYBOARD_DARK && r.stroke.width == 1.0)
    };
    assert!(harness.output().shapes.iter().any(dark));
    // Not for the mouse.
    click(&mut harness, "Two");
    assert!(focus::frames(&harness).is_empty());
}

#[test]
fn the_frame_shows_on_the_panel_and_on_every_accent() {
    let light = |c: egui::Color32| {
        let part = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
    };
    let apart = |a, b| {
        let (a, b) = (light(a), light(b));
        (f32::max(a, b) + 0.05) / (f32::min(a, b) + 0.05)
    };
    for accent in crate::theme::Accent::ALL {
        let colors = accent.colors();
        for ground in [crate::theme::PANEL, crate::theme::PALETTE, colors.fill] {
            let best = apart(colors.light, ground).max(apart(crate::theme::KEYBOARD_DARK, ground));
            assert!(best >= 3.0, "{accent:?} on {ground:?}: {best}");
        }
        assert!(apart(colors.light, crate::theme::KEYBOARD_DARK) >= 3.0);
    }
}

#[test]
fn every_part_that_scrolls_keeps_what_has_the_keyboard_in_sight() {
    let mut left = Vec::new();
    focus::tests::each_source(|name, text| {
        for (at, _) in text.match_indices("ScrollArea::") {
            // (A function that gives one back is shown elsewhere.)
            let rest = &text[at..];
            let end = rest.find(";\n").unwrap_or(rest.len());
            let ours = rest[..end].contains("show_in_sight(") || rest[..end].contains("// (");
            if !ours && rest[..end].contains(".show(") {
                let line = text[..at].lines().count();
                left.push(format!("{name}:{line}"));
            }
        }
    });
    assert!(left.is_empty(), "shown without `show_in_sight`: {left:#?}");
}
