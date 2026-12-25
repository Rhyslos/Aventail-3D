//! Tests of reading typed numbers, and that every field goes through here.

use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::{Path, PathBuf};

fn takes(sign: &str, whole: bool) -> Takes {
    Takes {
        sign: sign.to_string(),
        whole,
    }
}

#[test]
fn a_comma_is_a_decimal_point_and_spaces_are_left_out() {
    for (text, value) in [
        ("2.5", 2.5),
        ("2,5", 2.5),
        (",5", 0.5),
        ("0,25", 0.25),
        (" -1,75 ", -1.75),
        ("\u{2212}3", -3.0),
        ("+4", 4.0),
        ("1 000,5", 1000.5),
        ("1\u{a0}000", 1000.0),
        ("1e3", 1000.0),
        ("0", 0.0),
    ] {
        assert_eq!(read(text), Some(value), "{text}");
    }
    for text in [
        "", " ", ".", ",", "-", "e", "abc", "1,000.5", "1.2.3", "nan", "inf", "1e999", "2-3", "½",
        "0x10",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_length_is_read_in_the_unit_typed() {
    let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9 * b.abs());
    for (text, cm) in [
        ("5 mm", 0.5),
        ("50cm", 50.0),
        ("50 CM", 50.0),
        ("2,5 m", 250.0),
        ("0.001km", 100.0),
        ("10in", 25.4),
        ("2 ft", 60.96),
        ("-3cm", -3.0),
    ] {
        for (sign, unit) in [("m", 100.0), ("cm", 1.0), ("mm", 0.1)] {
            let read = takes(sign, false).read(text);
            assert!(near(read, cm / unit), "{text} in {sign}: {read:?}");
        }
    }
    // No unit: the field's own.
    assert_eq!(takes("m", false).read("50"), Some(50.0));
    for text in ["5 px", "5°", "5%", "5 miles", "m", "cm 5", "5 c m x"] {
        assert_eq!(takes("m", false).read(text), None, "{text}");
    }
}

#[test]
fn other_fields_take_their_own_sign_and_no_other() {
    for (sign, text, value) in [
        ("°", "45°", 45.0),
        ("°", "45,5 °", 45.5),
        ("° of square", "12°", 12.0),
        ("%", "50%", 50.0),
        ("% of its size", "2,5 %", 2.5),
        ("px", "16 px", 16.0),
        ("px", "16PX", 16.0),
        ("px/m", "512 px/m", 512.0),
        ("×", "×2", 2.0),
        ("×", "2x", 2.0),
        ("MB", "64 mb", 64.0),
    ] {
        assert_eq!(takes(sign, false).read(text), Some(value), "{text}");
    }
    for (sign, text) in [
        ("°", "45cm"),
        ("%", "5px"),
        ("px", "5%"),
        ("", "5cm"),
        ("", "5%"),
    ] {
        assert_eq!(takes(sign, false).read(text), None, "{text} in {sign}");
    }
}

#[test]
fn a_whole_number_is_never_guessed_at() {
    let count = takes("", true);
    assert_eq!(count.read("12"), Some(12.0));
    assert_eq!(count.read("12 000"), Some(12_000.0));
    assert_eq!(count.read("3,0"), Some(3.0));
    // A thousand or one? And half a segment?
    for text in ["1,000", "1.000", "2,5", "2.5"] {
        assert_eq!(count.read(text), None, "{text}");
    }
}

#[test]
fn any_text_gives_a_real_number_or_none() {
    // A steady stream of odd text (xorshift, the same each run).
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let letters: Vec<char> = "0123456789.,-+eE mckinft°%×x\u{2212}½é\u{a0}"
        .chars()
        .collect();
    for _ in 0..50_000 {
        let mut text = String::new();
        for _ in 0..(seed % 12) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            text.push(letters[(seed % letters.len() as u64) as usize]);
        }
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1) | 1;
        for field in [
            takes("m", false),
            takes("°", false),
            takes("×", false),
            takes("", true),
        ] {
            if let Some(value) = field.read(&text) {
                assert!(value.is_finite(), "{text}");
            }
        }
    }
}

/// A field, or a slider, for a value of 1 between 0 and 100 metres.
fn field(slider: bool) -> Harness<'static, f32> {
    Harness::new_ui_state(
        move |ui, value: &mut f32| {
            if slider {
                ui.add(NumberSlider::new(value, 0.0..=100.0).suffix(" m"));
            } else {
                ui.add(
                    NumberField::new(value)
                        .range(0.0..=100.0)
                        .speed(0.1)
                        .suffix(" m"),
                );
            }
        },
        1.0,
    )
}

/// Clicks the number and types `text` key by key.
fn type_over(harness: &mut Harness<'static, f32>, text: &str) {
    harness.run();
    harness
        .get_by_role(egui::accesskit::Role::SpinButton)
        .click();
    harness.run();
    for c in text.chars() {
        harness.event(Event::Text(c.to_string()));
        harness.step();
    }
}

#[test]
fn a_number_is_used_once_when_typing_ends() {
    for slider in [false, true] {
        for (text, value) in [("0.25", 0.25), ("2,5", 2.5), ("50cm", 0.5), ("1e9", 100.0)] {
            let mut harness = field(slider);
            type_over(&mut harness, text);
            // Not key by key: 0 would squash a shape, 5 isn't 0.5.
            assert_eq!(*harness.state(), 1.0, "{text}, still typing");
            harness.key_press(Key::Enter);
            harness.run();
            assert_eq!(*harness.state(), value, "{text}, slider: {slider}");
            assert_eq!(take_note(&harness.ctx), None);
        }
    }
}

#[test]
fn what_cant_be_read_changes_nothing_and_is_said() {
    for slider in [false, true] {
        for text in ["2x", "5°", "1,000.5", "metre"] {
            let mut harness = field(slider);
            type_over(&mut harness, text);
            harness.key_press(Key::Enter);
            harness.run();
            assert_eq!(*harness.state(), 1.0, "{text}");
            let note = take_note(&harness.ctx).expect(text);
            assert!(note.contains(text) && note.contains("still 1"), "{note}");
            // Said once.
            harness.run();
            assert_eq!(take_note(&harness.ctx), None);
        }
    }
}

#[test]
fn clicking_into_a_field_and_out_doesnt_round_it() {
    for slider in [false, true] {
        let mut harness = field(slider);
        *harness.state_mut() = 1.234_567;
        type_over(&mut harness, "");
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(*harness.state(), 1.234_567);
        assert_eq!(take_note(&harness.ctx), None);
    }
}

/// A number typed in a menu is used when a click outside closes the menu.
#[test]
fn a_click_that_closes_a_menu_uses_the_number_typed_in_it() {
    let mut harness = Harness::new_ui_state(
        |ui, value: &mut f32| {
            let button = ui.button("Exact");
            egui::Popup::menu(&button)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| ui.add(NumberField::new(value).suffix(" m")));
            ui.allocate_space(egui::vec2(300.0, 300.0));
        },
        1.0,
    );
    harness.get_by_label("Exact").click();
    harness.run();
    type_over(&mut harness, "2,5");
    let away = egui::pos2(280.0, 290.0);
    harness.event(Event::PointerMoved(away));
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: away,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
    let field = harness.query_by_role(egui::accesskit::Role::SpinButton);
    assert!(field.is_none(), "the menu is closed");
    assert_eq!(*harness.state(), 2.5);
}

#[test]
fn the_colour_buttons_own_fields_take_a_comma() {
    let mut harness = Harness::new_ui_state(
        |ui, colour: &mut [f32; 4]| {
            ui.ctx().all_styles_mut(|s| {
                s.visuals.numeric_color_space = egui::style::NumericColorSpace::Linear;
            });
            colour_button_rgba(ui, colour);
        },
        [1.0, 1.0, 1.0, 1.0],
    );
    harness.run();
    harness
        .get_by_role(egui::accesskit::Role::ColorWell)
        .click();
    harness.run();
    harness
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .next()
        .expect("red's field")
        .click();
    harness.run();
    for c in "0,5".chars() {
        harness.event(Event::Text(c.to_string()));
        harness.step();
    }
    harness.key_press(Key::Enter);
    harness.run();
    let red = harness.state()[0];
    assert!((red - 0.5).abs() < 0.01, "{red}");
}

fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every number field goes through this file: one made another way
/// would read "2,5" as 2 again.
#[test]
fn no_other_file_makes_a_number_field_of_its_own() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for name in ["ui", "app"] {
        rust_files(&crates.join(name).join("src"), &mut files);
    }
    assert!(files.len() > 100, "{}", files.len());
    let mut wrong = Vec::new();
    for path in files {
        if path.starts_with(crates.join("ui").join("src").join("number_field"))
            || path.file_name().is_some_and(|n| n == "number_field.rs")
        {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for (n, line) in source.lines().enumerate() {
            let makes = [
                "DragValue::new",
                "DragValue::from_get_set",
                "Slider::from_get_set",
                "color_edit_button",
                "color_picker_",
                "drag_angle",
            ]
            .iter()
            .any(|call| line.contains(call))
                || line
                    .replace("NumberSlider::new", "")
                    .contains("Slider::new");
            if makes && !line.trim_start().starts_with("//") {
                wrong.push(format!("{}:{}", path.display(), n + 1));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "use NumberField, NumberSlider or colour_button (number_field.rs) in: {wrong:#?}"
    );
}
