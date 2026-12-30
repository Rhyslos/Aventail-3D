use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::cell::RefCell;
use std::rc::Rc;

/// Six things, as long as a palette's buttons.
fn six() -> Vec<(f32, Use)> {
    [
        Use::Often,
        Use::Seldom,
        Use::Always,
        Use::Often,
        Use::Seldom,
        Use::Sometimes,
    ]
    .map(|used| (34.0, used))
    .to_vec()
}

#[test]
fn all_is_shown_where_there_is_room_for_all() {
    assert_eq!(fitting(&six(), 6.0 * 34.0, 34.0), vec![true; 6]);
    assert_eq!(fitting(&[], 0.0, 34.0), Vec::<bool>::new());
}

#[test]
fn what_is_used_least_goes_first_and_the_later_of_two_alike() {
    // A point too little: the » button takes a place too, so two go.
    let shown = fitting(&six(), 6.0 * 34.0 - 1.0, 34.0);
    assert_eq!(shown, [true, false, true, true, false, true]);
    let shown = fitting(&six(), 4.0 * 34.0, 34.0);
    assert_eq!(shown, [true, false, true, true, false, false]);
    let shown = fitting(&six(), 3.0 * 34.0, 34.0);
    assert_eq!(shown, [true, false, true, false, false, false]);
}

#[test]
fn what_is_in_use_never_goes_however_little_room_there_is() {
    for room in [0.0, 10.0, -50.0, f32::NAN] {
        let shown = fitting(&six(), room, 34.0);
        assert!(shown[2], "{room}");
    }
}

#[test]
fn what_shows_never_takes_more_room_than_there_is() {
    for room in 68..400 {
        let shown = fitting(&six(), room as f32, 34.0);
        let more = if shown.contains(&false) { 34.0 } else { 0.0 };
        let long = shown.iter().filter(|s| **s).count() as f32 * 34.0 + more;
        assert!(long <= room as f32 + 0.5, "{room}: {long}");
    }
}

/// Five menus in a window `width` wide; what is clicked in them is noted.
fn five_menus(width: f32) -> (Harness<'static>, Rc<RefCell<Vec<String>>>) {
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let seen = clicked.clone();
    let harness = Harness::builder()
        .with_size([width, 400.0])
        .build_ui(move |ui| {
            crate::focus::install(ui.ctx());
            egui::MenuBar::new()
                .config(crate::dialog::menu_config())
                .ui(ui, |ui| {
                    let room = ui.available_width();
                    menus(ui, room, |ui| {
                        for title in ["File", "Edit", "Create", "Select", "Window"] {
                            crate::dialog::menu(ui, title, |ui| {
                                if ui.button(format!("{title} entry")).clicked() {
                                    seen.borrow_mut().push(title.to_string());
                                    ui.close();
                                }
                            });
                        }
                    });
                });
        });
    (harness, clicked)
}

#[test]
fn a_row_of_menus_has_no_button_for_more_where_all_fit() {
    let (mut harness, _) = five_menus(600.0);
    harness.run_steps(4);
    assert!(harness.query_by_label(MORE_MENUS_LABEL).is_none());
    assert!(harness.query_by_label("Window").is_some());
}

#[test]
fn a_menu_that_has_no_room_is_behind_the_button_and_works_there() {
    let (mut harness, clicked) = five_menus(150.0);
    harness.run_steps(4);
    // Each is there once: on the line or behind ».
    assert!(harness.query_by_label("File").is_some());
    assert!(harness.query_by_label("Window").is_none());
    let more = harness.get_by_label(MORE_MENUS_LABEL);
    assert!(more.rect().right() <= 150.0, "{:?}", more.rect());
    more.click();
    harness.run_steps(6);
    assert_eq!(harness.query_all_by_label("File").count(), 1);
    harness.get_by_label_contains("Window").click();
    harness.run_steps(8);
    harness.get_by_label("Window entry").click();
    harness.run_steps(4);
    assert_eq!(*clicked.borrow(), ["Window"]);
}

#[test]
fn the_list_behind_the_button_is_used_with_keys_alone() {
    let (mut harness, clicked) = five_menus(150.0);
    harness.run_steps(4);
    harness.get_by_label(MORE_MENUS_LABEL).focus();
    harness.run_steps(2);
    // » opens and its first entry has the keyboard; that opens its menu, whose
    // first entry has it then, and is run.
    for key in [egui::Key::Enter, egui::Key::Enter, egui::Key::Enter] {
        harness.key_press(key);
        harness.run_steps(8);
    }
    assert_eq!(clicked.borrow().len(), 1, "{clicked:?}");
}

#[test]
fn a_bar_of_words_takes_a_second_line_and_goes_back_to_one() {
    let mut harness = Harness::builder().with_size([700.0, 200.0]).build_ui_state(
        |ui, tall: &mut f32| {
            let bar = WordBar::across(ui, "test", ui.max_rect(), 34.0);
            *tall = bar.rect.height();
            bar.show(ui, |ui| {
                for i in 0..8 {
                    let _ = ui.button(format!("Button {i}"));
                }
                true
            });
        },
        0.0,
    );
    harness.run_steps(3);
    assert_eq!(*harness.state(), 34.0, "one line");
    harness.set_size(vec2(300.0, 200.0));
    harness.run_steps(4);
    let tall = *harness.state();
    assert!((60.0..140.0).contains(&tall), "{tall}");
    for i in 0..8 {
        let label = format!("Button {i}");
        let rect = harness.get_by_label(&label).rect();
        assert!(
            rect.right() <= 300.0 && rect.bottom() <= tall + 8.0,
            "{label}: {rect:?}"
        );
    }
    harness.set_size(vec2(700.0, 200.0));
    harness.run_steps(4);
    assert_eq!(*harness.state(), 34.0, "one line again");
}
