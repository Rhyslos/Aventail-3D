//! What a screen reader is given, each rule by itself. The whole app is
//! walked in `workbench::access_tests`.

use super::super::{self as focus, Folds, Place, When, WhyNot, WithKeys};
use super::keys_in;
use crate::number_field::{NumberField, NumberSlider};
use egui::accesskit::{HasPopup, Role, Toggled};
use egui::{Button, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, ()>;

fn shown(mut add: impl FnMut(&mut Ui) + 'static) -> H {
    let mut harness = Harness::builder()
        .with_size([500.0, 400.0])
        .build_ui(move |ui| {
            focus::install(ui.ctx());
            add(ui);
        });
    harness.run_steps(3);
    harness
}

/// The one thing of kind `role`: its name, and what it holds.
fn one(harness: &H, role: Role) -> (String, Option<String>) {
    let node = harness.get_by_role(role);
    let node = node.accesskit_node();
    (node.label().unwrap_or_default(), node.value())
}

#[test]
fn a_control_is_called_by_the_label_before_it() {
    let mut value = 3.0_f32;
    let harness = shown(move |ui| {
        ui.horizontal(|ui| {
            ui.label("Distance");
            ui.add(NumberSlider::new(&mut value, 0.0..=10.0));
        });
    });
    // The slider, and the number that belongs to it.
    assert_eq!(one(&harness, Role::Slider).0, "Distance");
    assert_eq!(one(&harness, Role::SpinButton).0, "Distance");
    // Above it in a narrow panel; not a sentence, and not one far away.
    for (label, gap, name) in [
        ("Strength", 0.0, "Strength"),
        ("Strength", 40.0, ""),
        (
            "How strong the bevel is, measured along the edge it is on",
            0.0,
            "",
        ),
    ] {
        let harness = shown(move |ui| {
            ui.label(label);
            ui.add_space(gap);
            ui.add(NumberField::new(&mut value));
        });
        assert_eq!(one(&harness, Role::SpinButton).0, name, "{label} {gap}");
    }
    // The second of two fields is not the first one's.
    let mut other = 1.0_f32;
    let harness = shown(move |ui| {
        ui.horizontal(|ui| {
            ui.label("From");
            ui.add(NumberField::new(&mut value));
            ui.add(NumberField::new(&mut other));
        });
    });
    let fields: Vec<_> = harness.get_all_by_role(Role::SpinButton).collect();
    let names = fields.iter().map(|n| n.accesskit_node().label());
    let names: Vec<_> = names.collect();
    assert_eq!(names, [Some("From".to_string()), None]);
}

#[test]
fn a_number_without_an_end_has_none() {
    let mut value = 3.0_f32;
    let mut count = 3_u32;
    let harness = shown(move |ui| {
        ui.add(NumberField::new(&mut value).range(0.0..=f32::MAX));
        ui.add(NumberField::new(&mut count));
    });
    for node in harness.get_all_by_role(Role::SpinButton) {
        let node = node.accesskit_node();
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), None);
    }
}

#[test]
fn a_list_is_called_by_what_opened_it_and_its_entries_are_entries() {
    let harness = shown(|ui| {
        let button = ui.button("Shape");
        focus::tell_menu(&button);
        egui::Popup::menu(&button)
            .open_memory(Some(egui::SetOpenCommand::Bool(true)))
            .show_with_keys(|ui| {
                let _ = ui.add(Button::new("Undo").shortcut_text("Ctrl+Z"));
                let _ = ui.selectable_label(true, "Edges");
                let _ = ui.radio(false, "Round");
            });
    });
    assert_eq!(one(&harness, Role::Menu).0, "Shape menu");
    let by = harness.get_by_role(Role::Button);
    let by = by.accesskit_node();
    assert_eq!(
        (by.label(), by.value()),
        (Some("Shape".into()), Some("open".into()))
    );
    assert_eq!(by.has_popup(), Some(HasPopup::Menu));
    let undo = harness.get_by_role(Role::MenuItem);
    let undo = undo.accesskit_node();
    assert_eq!(undo.data().keyboard_shortcut(), Some("Ctrl+Z"));
    let edges = harness.get_by_role(Role::MenuItemCheckBox);
    assert_eq!(edges.accesskit_node().toggled(), Some(Toggled::True));
    assert!(harness.query_by_role(Role::MenuItemRadio).is_some());
}

/// Settings in a pop-up aren't a menu: a reader would read past the fields.
#[test]
fn a_pop_up_with_fields_is_a_group() {
    let mut value = 1.0_f32;
    let harness = shown(move |ui| {
        let button = ui.button("Symmetry");
        egui::Popup::menu(&button)
            .open_memory(Some(egui::SetOpenCommand::Bool(true)))
            .show_with_keys(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Weld");
                    ui.add(NumberField::new(&mut value));
                });
                let _ = ui.button("Apply");
            });
    });
    assert_eq!(one(&harness, Role::Group).0, "Settings of Symmetry");
    assert!(harness.query_by_role(Role::MenuItem).is_none());
}

#[test]
fn an_open_drop_down_says_which_entry_is_chosen_and_how_many_there_are() {
    let mut harness = shown(|ui| {
        ui.horizontal(|ui| {
            ui.label("Axis");
            let mut axis = 1;
            egui::ComboBox::from_id_salt("axis")
                .selected_text("Y")
                .show_ui(ui, |ui| {
                    for (i, name) in ["Across X", "Across Y", "Across Z"].iter().enumerate() {
                        ui.selectable_value(&mut axis, i, *name);
                    }
                });
        });
    });
    assert_eq!(
        one(&harness, Role::ComboBox),
        ("Axis".into(), Some("Y".into()))
    );
    harness.get_by_role(Role::ComboBox).click();
    harness.run_steps(3);
    let list = harness.get_by_role(Role::ListBox);
    assert_eq!(
        list.accesskit_node().label().as_deref(),
        Some("Choices for Axis")
    );
    assert_eq!(list.accesskit_node().size_of_set(), Some(3));
    let entries: Vec<_> = harness.get_all_by_role(Role::ListBoxOption).collect();
    let chosen: Vec<_> = (entries.iter())
        .map(|n| {
            let node = n.accesskit_node();
            (node.position_in_set(), node.is_selected())
        })
        .collect();
    assert_eq!(
        chosen,
        [
            (Some(0), Some(false)),
            (Some(1), Some(true)),
            (Some(2), Some(false))
        ]
    );
}

#[test]
fn what_is_greyed_out_says_why() {
    let mut value = 1.0_f32;
    let harness = shown(move |ui| {
        ui.add_when(false, "Copy a piece first", Button::new("Paste"));
        ui.show_when(false, "Turn symmetry on first", |ui| {
            let _ = ui.button("Across X");
            ui.show_when(false, "Tick Radial first", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Copies");
                    ui.add(NumberField::new(&mut value));
                });
            });
        });
        ui.add_enabled(false, Button::new("Apply"))
            .greyed_because("There is no mirror");
        ui.add_when(true, "Never said", Button::new("Copy"));
    });
    let why = |name: &str| {
        let node = harness.get_by_label(name);
        node.accesskit_node().description()
    };
    assert_eq!(why("Paste").as_deref(), Some("Copy a piece first"));
    assert_eq!(why("Across X").as_deref(), Some("Turn symmetry on first"));
    // The nearer reason counts.
    assert_eq!(why("Copies").as_deref(), Some("Tick Radial first"));
    assert_eq!(why("Apply").as_deref(), Some("There is no mirror"));
    assert_eq!(why("Copy"), None);
}

/// A row's number and the length of its list, as AccessKit hands them on to
/// Windows: the number counted from 0, the length on the list.
#[test]
fn a_row_says_where_it_stands() {
    let harness = shown(|ui| {
        ui.vertical(|ui| {
            focus::tell_rows(ui, "Objects", true, true);
            for (at, name) in ["Table", "Leg"].into_iter().enumerate() {
                let row = ui.selectable_label(at == 1, name);
                let place = Place {
                    at,
                    count: 2,
                    depth: Some(at),
                };
                focus::tell_entry(&row, place, at == 1);
            }
        });
    });
    let tree = harness.get_by_role(Role::Tree);
    assert_eq!(tree.accesskit_node().size_of_set(), Some(2));
    assert!(tree.accesskit_node().is_multiselectable());
    let leg = harness.get_by_label("Leg");
    let leg = leg.accesskit_node();
    assert_eq!(leg.role(), Role::TreeItem);
    assert_eq!(leg.position_in_set(), Some(1));
    assert_eq!((leg.level(), leg.is_selected()), (Some(2), Some(true)));
    assert_eq!(leg.toggled(), None);
}

/// Everything read, in its order.
fn read(harness: &H) -> Vec<String> {
    let all = harness.root().children_recursive();
    all.filter_map(|n| {
        let node = n.accesskit_node();
        (node.role() == Role::Button).then(|| node.label().unwrap_or_default())
    })
    .collect()
}

#[test]
fn the_parts_come_in_the_order_they_are_read() {
    let harness = shown(|ui| {
        egui::Panel::bottom("status").show(ui, |ui| {
            focus::read_last(ui);
            let _ = ui.button("Stop");
        });
        ui.horizontal(|ui| {
            for name in ["Layout", "Other", "Project"] {
                let _ = ui.button(name);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let _ = ui.button("Save");
            let _ = ui.button("Cancel");
            let _ = ui.button("Don't save");
            focus::read_backwards(ui);
        });
    });
    assert_eq!(
        read(&harness),
        [
            "Layout",
            "Other",
            "Project",
            "Don't save",
            "Cancel",
            "Save",
            "Stop"
        ]
    );
}

#[test]
fn words_that_go_somewhere_are_a_link() {
    let harness = shown(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Set it up under ");
            let _ = ui.link("Game project");
            ui.label(" in the list.");
        });
    });
    let link = harness.get_by_role_and_label(Role::Link, "Game project");
    assert_eq!(link.accesskit_node().value(), None);
}

#[test]
fn a_section_says_whether_it_is_open() {
    let mut harness = shown(|ui| {
        egui::CollapsingHeader::new("Mending").show_told(ui, |ui| ui.label("Inside"));
    });
    let state = |harness: &H| {
        let node = harness.get_by_label("Mending");
        let node = node.accesskit_node();
        (node.value(), node.data().is_expanded(), node.toggled())
    };
    assert_eq!(state(&harness), (Some("closed".into()), Some(false), None));
    harness.get_by_label("Mending").click();
    harness.run_steps(3);
    assert_eq!(state(&harness), (Some("open".into()), Some(true), None));
}

/// What a canvas shows isn't read out as it changes, and stays as it was
/// while a button is held on it.
#[test]
fn a_canvas_says_what_it_shows_and_waits_while_it_is_worked_on() {
    let at = std::rc::Rc::new(std::cell::Cell::new(1));
    let seen = at.clone();
    let mut harness = shown(move |ui| {
        let (_, canvas) = ui.allocate_exact_size(egui::vec2(200.0, 200.0), egui::Sense::DRAG);
        focus::tell_canvas(&canvas, "3D view", || format!("{} chosen", seen.get()));
    });
    let said = |harness: &H| {
        let node = harness.get_by_role(Role::Canvas);
        let node = node.accesskit_node();
        assert_eq!(node.live(), egui::accesskit::Live::Off);
        node.description().unwrap_or_default()
    };
    assert_eq!(said(&harness), "1 chosen");
    harness.drag_at(egui::pos2(100.0, 100.0));
    at.set(2);
    harness.run_steps(2);
    assert_eq!(said(&harness), "1 chosen");
    harness.drop_at(egui::pos2(100.0, 100.0));
    harness.run_steps(2);
    assert_eq!(said(&harness), "2 chosen");
}

#[test]
fn keys_are_told_from_words() {
    for (name, keys) in [
        ("Undo: Move Ctrl+Z", Some("Ctrl+Z")),
        ("Frame all H", Some("H")),
        ("Top F2", Some("F2")),
        ("Delete objects Delete", Some("Delete")),
        ("Delete", None),
        ("Hide the selection", None),
        ("Across x", None),
        ("", None),
    ] {
        assert_eq!(keys_in(name).as_deref(), keys, "{name}");
    }
}

/// The toolkit's own scroll bars, edges and grounds say nothing.
#[test]
fn the_toolkits_own_handles_are_left_out() {
    let harness = shown(|ui| {
        egui::ScrollArea::vertical()
            .max_height(100.0)
            .show(ui, |ui| {
                for i in 0..40 {
                    let _ = ui.button(format!("Row {i}"));
                }
            });
        egui::Window::new("Keys").show(ui.ctx(), |ui| ui.button("Inside"));
    });
    for role in [Role::ScrollBar, Role::Splitter, Role::Unknown] {
        let mut all = harness.query_all_by_role(role);
        assert!(all.all(|n| n.accesskit_node().is_hidden()), "{role:?}");
    }
}

/// What an app this size forgets first: each of these has a way of its own
/// that tells screen readers more, so nothing may use the toolkit's.
#[test]
fn nothing_goes_past_the_shared_ways() {
    let mut past = Vec::new();
    for (path, text) in crate::text_checks::sources() {
        let path = path.to_string_lossy().replace('\\', "/");
        if path.ends_with("focus/telling.rs") {
            continue;
        }
        let mut found = |what: &str, instead: &str| past.push(format!("{path}: {what}: {instead}"));
        if text.contains(".on_disabled_hover_text(") {
            found("on_disabled_hover_text", "greyed_because (focus::WhyNot)");
        }
        if text.contains("WidgetType::Other") {
            found(
                "WidgetType::Other",
                "its own kind, or focus::part, tell_canvas, quiet",
            );
        }
        for (at, _) in text.match_indices("CollapsingHeader::new(") {
            let rest = &text[at..];
            let plain = rest.find(".show(").unwrap_or(usize::MAX);
            if rest.find(".show_told(").unwrap_or(usize::MAX) > plain {
                found("CollapsingHeader::show", "show_told (focus::Folds)");
            }
        }
        for call in [".add_enabled(", ".add_enabled_ui("] {
            for (at, _) in text.match_indices(call) {
                let rest: String = text[at..].lines().take(60).collect();
                if !rest.contains("greyed_because") {
                    found(call, "add_when, show_when (focus::When), with the reason");
                }
            }
        }
    }
    assert!(past.is_empty(), "{past:#?}");
}
