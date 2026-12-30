//! The Settings window in the whole app: its pages, search, going back,
//! undo, the keyboard, and its place. [`choose`] and the others are for the
//! tests of what the settings do, too.

use super::super::held::tests::all_chosen;
use super::super::pages::{colours, interface, mouse, painting, uvs, viewport};
use super::*;
use crate::Workbench;
use crate::workbench::tests::{State, fresh, harness_for, info};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H<S = State> = Harness<'static, S>;

/// A click on what is called `name`, scrolled to first; a few frames after
/// it (with the steady frame rate on Always the app never rests).
pub(crate) fn click<S>(harness: &mut H<S>, name: &str) {
    harness.get_by_label(name).scroll_to_me();
    harness.run_steps(6);
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

/// Goes to the page called `name`.
pub(crate) fn page<S>(harness: &mut H<S>, name: &str) {
    harness
        .get_by_label(&format!("Settings page: {name}"))
        .click();
    harness.run_steps(4);
}

/// Chooses `choice` in the row called `row`: side by side, or in a list.
pub(crate) fn choose<S>(harness: &mut H<S>, row: &str, choice: &str) {
    let label = format!("{row}: ");
    let stop = |h: &H<S>| {
        h.query_all_by_label_contains(&label)
            .find(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.starts_with(&label))
                    && n.accesskit_node().role() == egui::accesskit::Role::ComboBox
            })
            .unwrap_or_else(|| panic!("no row {row}"))
            .rect()
    };
    harness
        .query_all_by_label_contains(&label)
        .next()
        .expect("the row")
        .scroll_to_me();
    harness.run_steps(6);
    let at = stop(harness);
    let beside = harness
        .query_all_by_label(choice)
        .any(|n| at.contains(n.rect().center()));
    if beside {
        harness
            .query_all_by_label(choice)
            .find(|n| at.contains(n.rect().center()))
            .expect("the choice")
            .click();
    } else {
        press(harness, at.center());
        harness
            .query_all_by_label(choice)
            .last()
            .unwrap_or_else(|| panic!("{row} has no {choice}"))
            .click();
    }
    harness.run_steps(4);
}

/// A click of the mouse at `at`.
fn press<S>(harness: &mut H<S>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(4);
}

/// Asks to put everything back, without answering.
pub(crate) fn ask_for_everything<S>(harness: &mut H<S>) {
    click(harness, "More for this page");
    // (Saving and backups has a button for it too, under the menu.)
    harness
        .query_all_by_label(EVERYTHING_BACK)
        .last()
        .expect("the entry")
        .click();
    harness.run_steps(4);
}

/// Every setting in the window back to standard.
pub(crate) fn everything_back<S>(harness: &mut H<S>) {
    ask_for_everything(harness);
    click(harness, super::super::restoring::PUT_BACK);
}

fn opened(settings: Settings) -> H {
    let steady = &pages::speed::STEADY_FRAMES;
    let steady_here = settings.get(steady);
    let workbench = Workbench::new(info(), None).with_kept_settings(settings);
    let mut harness = harness_for(workbench);
    // (Off in other tests, which would count as changed.)
    let bench = &mut harness.state_mut().workbench;
    bench.change_setting(steady, steady_here);
    crate::theme::apply(&harness.ctx);
    harness.state_mut().workbench.open_settings();
    harness.run_steps(4);
    harness
}

fn kept(harness: &H) -> Settings {
    harness.state().workbench.kept_settings()
}

fn window(harness: &H) -> &SettingsWindow {
    harness.state().workbench.settings_state()
}

fn key(harness: &mut H, key: Key) {
    harness.key_press(key);
    harness.run_steps(3);
}

/// `rect` as the place of a window is kept: whole points.
fn rounded(rect: Rect) -> Rect {
    let size = rect.size().round();
    Rect::from_min_size(rect.min.round(), size)
}

fn type_in(harness: &mut H, text: &str) {
    harness.event(egui::Event::Text(text.into()));
    harness.run_steps(3);
}

/// The setting whose row has the keyboard.
fn on_row(harness: &H) -> Option<&'static str> {
    let focused = harness.ctx.memory(|m| m.focused())?;
    let stops = &window(harness).stops;
    stops
        .iter()
        .find(|(_, id)| *id == focused)
        .map(|(id, _)| *id)
}

#[test]
fn each_is_drawn_on_its_page_and_reached_with_tab() {
    for settings in [Settings::default(), all_chosen()] {
        let mut harness = opened(settings);
        for (group, pages) in pages::GROUPS {
            for described in *pages {
                harness
                    .state_mut()
                    .workbench
                    .settings_state_mut()
                    .open_page(described.page);
                harness.run_steps(3);
                // Every More opened.
                let mut settings = kept(&harness);
                let all = described.sections.iter();
                let all: std::collections::BTreeSet<String> =
                    all.map(|s| opened_key(described.page, s)).collect();
                settings.set(&interface::SETTINGS_OPENED, all);
                let mut workbench = Workbench::new(info(), None).with_kept_settings(settings);
                workbench.settings_state_mut().open_page(described.page);
                harness.state_mut().workbench = workbench;
                harness.run_steps(4);
                let now = kept(&harness);
                let own_look = now.get(&viewport::LOOK) == crate::viewport::LookChoice::Custom;
                let shown = |s: &&SectionOf| !s.hides_when_off || own_look;
                let want: Vec<&str> = described
                    .sections
                    .iter()
                    .filter(shown)
                    .flat_map(|s| {
                        let (rare, usual): (Vec<_>, Vec<_>) = s.rows.iter().partition(|r| r.rare());
                        usual.into_iter().chain(rare).map(|r: &&dyn Row| r.id())
                    })
                    .collect();
                let drawn: Vec<&str> = window(&harness).stops.iter().map(|(id, _)| *id).collect();
                assert_eq!(drawn, want, "{group} {}", described.name);
                // From the field on, Tab comes to each that works.
                let mut reached = Vec::new();
                for _ in 0..200 {
                    key(&mut harness, Key::Tab);
                    if let Some(id) = on_row(&harness)
                        && !reached.contains(&id)
                    {
                        reached.push(id);
                    }
                    if window(&harness).in_field {
                        break;
                    }
                }
                assert!(window(&harness).in_field, "Tab goes round in the window");
                let row = |id: &str| {
                    let mut all = described.sections.iter().flat_map(|s| s.rows);
                    *all.find(|r| r.id() == id).unwrap()
                };
                let works = want.iter().copied().filter(|id| row(id).works(&now));
                assert_eq!(reached, works.collect::<Vec<_>>(), "{}", described.name);
            }
        }
    }
}

#[test]
fn search_finds_on_every_page_marks_and_counts() {
    let mut harness = opened(Settings::default());
    // The field has the keyboard as the window opens.
    assert!(window(&harness).in_field);
    type_in(&mut harness, "grid");
    let found: Vec<&str> = window(&harness).stops.iter().map(|(id, _)| *id).collect();
    for id in [
        "viewport.grid",
        "snapping.grid",
        "view.paint_grid",
        "project.kit_step",
    ] {
        assert!(found.contains(&id), "{id}: {found:?}");
    }
    // Changed right there.
    click(&mut harness, "Show the grid on the Paint page");
    assert!(kept(&harness).get(&painting::GRID));
    // Esc empties the field, then closes.
    key(&mut harness, Key::Escape);
    assert!(window(&harness).open && window(&harness).query.is_empty());
    key(&mut harness, Key::Escape);
    assert!(!window(&harness).open);
}

#[test]
fn what_is_not_found_offers_the_nearest_and_the_keys() {
    let mut harness = opened(Settings::default());
    type_in(&mut harness, "acent");
    assert!(harness.query_by_label("Nothing found").is_some());
    assert_eq!(window(&harness).stops[0].0, colours::ACCENT.id);
    click(&mut harness, "Look in Keys…");
    assert!(!window(&harness).open, "it makes way");
    assert!(harness.state().workbench.are_keys_open());
}

#[test]
fn a_dot_marks_what_is_changed_and_puts_it_back() {
    let mut harness = opened(Settings::default());
    page(&mut harness, "Colours and sizes");
    let dot = "High contrast: changed. Back to standard";
    assert!(harness.query_by_label(dot).is_none());
    assert!(harness.query_by_label("Changed (0)").is_some());
    click(&mut harness, "High contrast");
    assert!(kept(&harness).get(&colours::HIGH_CONTRAST));
    assert!(harness.query_by_label("Changed (1)").is_some());
    click(&mut harness, dot);
    assert!(!kept(&harness).get(&colours::HIGH_CONTRAST));
    assert!(harness.query_by_label(dot).is_none());
    // And back again: putting back is a change like any other.
    click(&mut harness, UNDO);
    assert!(kept(&harness).get(&colours::HIGH_CONTRAST));
}

#[test]
fn changed_lists_only_what_is_changed() {
    let mut harness = opened(Settings::default());
    click(&mut harness, "Changed (0)");
    assert!(
        harness
            .query_by_label("Everything is as it comes")
            .is_some()
    );
    click(&mut harness, "Changed (0)");
    page(&mut harness, "Colours and sizes");
    click(&mut harness, "High contrast");
    page(&mut harness, "General");
    click(&mut harness, "Changed (1)");
    let shown: Vec<&str> = window(&harness).stops.iter().map(|(id, _)| *id).collect();
    assert_eq!(shown, [colours::HIGH_CONTRAST.id]);
}

#[test]
fn a_page_goes_back_whole_and_the_others_stay() {
    let mut harness = opened(all_chosen());
    let before = kept(&harness);
    page(&mut harness, "Selecting and snapping");
    click(&mut harness, "More for this page");
    harness.get_by_label(PAGE_BACK).click();
    harness.run_steps(4);
    let now = kept(&harness);
    for (page, _, row) in pages::rows() {
        let there = page.page != Page::Selecting;
        assert_eq!(now.is_changed(row.id()), there, "{}", row.id());
    }
    click(&mut harness, UNDO);
    let now = kept(&harness);
    for (_, _, row) in pages::rows() {
        assert_eq!(row.value(&now), row.value(&before));
    }
}

#[test]
fn undo_goes_one_by_one_to_when_the_window_opened() {
    let mut harness = opened(Settings::default());
    let undo = |h: &mut H| {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(4);
    };
    let steps = harness.state().workbench.document().undo_steps();
    page(&mut harness, "Colours and sizes");
    click(&mut harness, "Olive");
    click(&mut harness, "High contrast");
    // Changed meanwhile somewhere else: undo leaves it.
    let bench = &mut harness.state_mut().workbench;
    bench.viewport_mut().options_mut().four_views = true;
    harness.run_steps(2);
    undo(&mut harness);
    let now = kept(&harness);
    assert!(!now.get(&colours::HIGH_CONTRAST));
    assert_eq!(now.get(&colours::ACCENT), crate::theme::Accent::Olive);
    undo(&mut harness);
    undo(&mut harness);
    let now = kept(&harness);
    assert_eq!(now.get(&colours::ACCENT), crate::theme::Accent::Red);
    assert!(now.get(&viewport::FOUR_VIEWS));
    let doc = harness.state().workbench.document();
    assert_eq!(doc.undo_steps(), steps, "never the project's own steps");
}

#[test]
fn a_drag_is_one_step_and_the_window_nearly_clear_meanwhile() {
    let mut settings = Settings::default();
    settings.set(&viewport::LOOK, crate::viewport::LookChoice::Custom);
    let mut harness = opened(settings);
    page(&mut harness, "Viewport");
    let slider = |h: &H| {
        h.get_all_by_role(egui::accesskit::Role::Slider)
            .find(|n| n.accesskit_node().label().as_deref() == Some("Light from above"))
            .expect("the slider")
            .rect()
    };
    harness.get_by_label("Light from above").scroll_to_me();
    harness.run_steps(6);
    let at = slider(&harness);
    let now = |h: &H| h.ctx.input(|i| i.time);
    harness.hover_at(at.left_center() + vec2(8.0, 0.0));
    harness.drag_at(at.left_center() + vec2(8.0, 0.0));
    harness.step();
    assert!(
        !window(&harness).is_nearly_clear(now(&harness)),
        "a click never makes it blink"
    );
    harness.run_steps(3);
    for x in [40.0, 60.0, 80.0] {
        harness.hover_at(at.left_center() + vec2(x, 0.0));
        harness.run_steps(2);
        assert!(window(&harness).is_nearly_clear(now(&harness)), "{x}");
    }
    harness.drop_at(at.left_center() + vec2(80.0, 0.0));
    harness.run_steps(4);
    let dragged = kept(&harness).get(&viewport::MAIN_LIGHT);
    assert!(!window(&harness).is_nearly_clear(now(&harness)));
    assert_eq!(kept(&harness).get(&viewport::MAIN_LIGHT), dragged);
    assert_ne!(dragged, viewport::MAIN_LIGHT.standard);
    assert_eq!(window(&harness).steps.len(), 1);
    click(&mut harness, UNDO);
    assert!(!kept(&harness).is_changed(viewport::MAIN_LIGHT.id));
}

#[test]
fn the_interfaces_size_changes_when_the_slider_is_let_go() {
    let mut harness = opened(Settings::default());
    page(&mut harness, "Interface");
    let slider = harness
        .get_all_by_role(egui::accesskit::Role::Slider)
        .next()
        .expect("the size")
        .rect();
    let from = slider.left_center() + vec2(35.0, 0.0);
    harness.hover_at(from);
    harness.drag_at(from);
    harness.run_steps(2);
    harness.hover_at(slider.right_center() - vec2(30.0, 0.0));
    harness.run_steps(3);
    assert_eq!(
        harness.ctx.zoom_factor(),
        1.0,
        "nothing moves under the mouse"
    );
    harness.drop_at(slider.right_center() - vec2(30.0, 0.0));
    harness.run_steps(4);
    let size = kept(&harness).get(&interface::SIZE);
    assert!(size > 150 && size.is_multiple_of(5), "{size}");
    assert_eq!(harness.ctx.zoom_factor(), size as f32 / 100.0);
    // Typed, it may be larger than the slider goes.
    let field = harness
        .get_by_label("Interface size, typed")
        .rect()
        .center();
    press(&mut harness, field);
    type_in(&mut harness, "250");
    key(&mut harness, Key::Enter);
    assert_eq!(kept(&harness).get(&interface::SIZE), 250);
    assert!(window(&harness).open, "that Enter was the number's");
}

#[test]
fn showing_a_value_never_changes_it() {
    // Values between two steps of a slider, or beyond its ends.
    let mut settings = Settings::default();
    settings.set(&viewport::LOOK, crate::viewport::LookChoice::Custom);
    settings.set(&viewport::CAMERA_LIGHT, 0.083);
    settings.set(&viewport::GRID_STRENGTH, 3.99);
    settings.set(&interface::SIZE, 103);
    settings.set(&uvs::RELAX, 777);
    settings.set(&pages::scripts::TIME_LIMIT, 599);
    let mut harness = opened(settings.clone());
    for page in pages::all().map(|p| p.page).chain([Page::Project]) {
        harness
            .state_mut()
            .workbench
            .settings_state_mut()
            .open_page(page);
        harness.run_steps(4);
    }
    let now = kept(&harness);
    for (id, text) in settings.texts() {
        assert!(now.texts().any(|t| t == (id, text)), "{id} was {text}");
    }
    assert!(window(&harness).steps.is_empty());
}

#[test]
fn everything_works_by_keyboard_alone() {
    let mut harness = opened(Settings::default());
    // Down from the field: the first row. Right and left change it.
    key(&mut harness, Key::ArrowDown);
    assert_eq!(on_row(&harness), Some(interface::SIZE.id));
    key(&mut harness, Key::ArrowDown);
    assert_eq!(on_row(&harness), Some(mouse::SCHEME.id));
    let first = kept(&harness).get(&mouse::SCHEME);
    key(&mut harness, Key::ArrowRight);
    assert_ne!(kept(&harness).get(&mouse::SCHEME), first);
    key(&mut harness, Key::Backspace);
    assert_eq!(kept(&harness).get(&mouse::SCHEME), first);
    // Space ticks.
    for _ in 0..3 {
        key(&mut harness, Key::ArrowDown);
    }
    let snapping = &super::super::pages::selecting::SNAPPING;
    assert_eq!(on_row(&harness), Some(snapping.id));
    key(&mut harness, Key::Space);
    assert!(kept(&harness).get(snapping));
    key(&mut harness, Key::ArrowLeft);
    assert!(!kept(&harness).get(snapping));
    // Ctrl + F to the field from anywhere, Tab from there to the pages.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    assert!(window(&harness).in_field);
    for _ in 0..3 {
        key(&mut harness, Key::Tab);
    }
    key(&mut harness, Key::ArrowDown);
    assert_eq!(window(&harness).page, Page::Interface);
    key(&mut harness, Key::ArrowDown);
    assert_eq!(window(&harness).page, Page::Keys);
    key(&mut harness, Key::ArrowUp);
    assert_eq!(window(&harness).page, Page::Interface);
    // Shift + right: ten steps of the size.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    key(&mut harness, Key::ArrowDown);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    harness.run_steps(4);
    assert_eq!(kept(&harness).get(&interface::SIZE), 150);
    key(&mut harness, Key::Backspace);
    // Enter closes, and the app's own keys were never touched.
    let steps = harness.state().workbench.document().undo_steps();
    key(&mut harness, Key::Enter);
    assert!(!window(&harness).open);
    assert_eq!(harness.state().workbench.document().undo_steps(), steps);
}

#[test]
fn no_key_reaches_the_scene_behind_it() {
    let mut harness = opened(Settings::default());
    let doc = harness.state_mut().workbench.document_mut();
    let cube = scene::PrimitiveKind::Cube.standard();
    let create = scene::Command::Create(scene::ObjectKind::Primitive(cube));
    doc.execute(create).unwrap();
    harness.run_steps(2);
    let state = |h: &H| {
        let bench = &h.state().workbench;
        let doc = bench.document();
        (doc.undo_steps(), doc.selection(), bench.mode_name())
    };
    let before = state(&harness);
    // A click where nothing is: the window is in front, nothing in it has
    // the keyboard.
    let whole = window(&harness).rect.expect("drawn");
    press(&mut harness, pos2(whole.max.x - 60.0, whole.max.y - 80.0));
    harness.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    harness.run_steps(2);
    for pressed in Key::ALL {
        if matches!(pressed, Key::Escape | Key::Enter) {
            continue;
        }
        harness.key_press(*pressed);
        harness.run_steps(2);
        assert!(window(&harness).open, "{pressed:?}");
        assert_eq!(state(&harness), before, "{pressed:?}");
    }
    // Letters and Esc in one frame, as fast hands on a slow computer have
    // them: egui takes the keyboard from the field first.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    let now = harness.ctx.input(|i| i.time);
    let events = [Key::I, Key::T, Key::Delete, Key::Escape].map(|key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.input_mut().events.extend(events);
    harness.input_mut().time = Some(now + 0.02);
    harness.run_steps(3);
    assert_eq!(state(&harness), before, "typed with Esc");
    harness.state_mut().workbench.open_settings();
    harness.run_steps(3);
    // The view clicked, the keys are the scene's again.
    press(&mut harness, pos2(200.0, 300.0));
    assert!(!window(&harness).front && window(&harness).open);
}

#[test]
fn it_is_moved_made_larger_and_comes_back_there() {
    let mut harness = opened(Settings::default());
    page(&mut harness, "Painting");
    let rect = |h: &H| window(h).rect.expect("drawn");
    let first = rect(&harness);
    let drag = |h: &mut H, from: egui::Pos2, by: Vec2| {
        h.hover_at(from);
        h.drag_at(from);
        h.run_steps(2);
        h.hover_at(from + by / 2.0);
        h.run_steps(2);
        h.hover_at(from + by);
        h.run_steps(2);
        h.drop_at(from + by);
        h.run_steps(3);
    };
    let title = first.min + vec2(70.0, 26.0);
    drag(&mut harness, title, vec2(-80.0, 20.0));
    let moved = rect(&harness);
    assert_eq!(moved.size(), first.size());
    assert!(moved.min.x < first.min.x && moved.min.y > first.min.y);
    drag(
        &mut harness,
        moved.right_bottom() - vec2(3.0, 3.0),
        vec2(-120.0, -60.0),
    );
    let smaller = rect(&harness);
    assert_eq!(smaller.min, moved.min);
    assert!(smaller.width() < moved.width() - 80.0 && smaller.height() < moved.height() - 30.0);
    // Closed and opened; and in an app started anew: there, on its page.
    key(&mut harness, Key::Escape);
    harness.state_mut().workbench.open_settings();
    harness.run_steps(4);
    assert_eq!(rect(&harness), rounded(smaller));
    let mut harness = opened(kept(&harness));
    harness.run_steps(2);
    assert_eq!(rect(&harness), rounded(smaller));
    assert_eq!(window(&harness).page, Page::Painting);
    // Never outside a smaller app window, and as it was in a large one.
    harness.set_size(egui::vec2(640.0, 480.0));
    harness.run_steps(3);
    assert!(harness.ctx.content_rect().contains_rect(rect(&harness)));
}

#[test]
fn every_page_fits_at_every_size_in_a_small_window() {
    for size in [75, 100, 125, 150, 200] {
        let mut settings = Settings::default();
        settings.set(&interface::SIZE, size);
        let mut harness = opened(settings);
        let points = egui::vec2(960.0, 600.0) / (size as f32 / 100.0);
        harness.set_size(points);
        harness.run_steps(3);
        let every = pages::all().map(|p| p.page).chain([Page::Project]);
        for page in every {
            harness
                .state_mut()
                .workbench
                .settings_state_mut()
                .open_page(page);
            harness.run_steps(3);
            let screen = harness.ctx.content_rect();
            let whole = window(&harness).rect.expect("drawn");
            assert!(screen.contains_rect(whole), "{size}% {page:?}");
            for (id, stop) in &window(&harness).stops {
                let at = harness.ctx.read_response(*stop).expect("drawn").rect;
                assert!(
                    at.min.x >= whole.min.x && at.max.x <= whole.max.x,
                    "{size}% {id}: {at:?} in {whole:?}"
                );
            }
        }
    }
}

#[test]
fn the_command_search_opens_a_settings_row_lit() {
    let mut harness = fresh();
    crate::theme::apply(&harness.ctx);
    let entries = harness.state().workbench.search_entries(&harness.ctx);
    for (_, _, row) in pages::rows() {
        let found = entries.iter().any(|e| {
            e.action == crate::command_search::SearchAction::Setting(row.id())
                && e.name == tr(row.name())
        });
        assert!(found, "{} isn't in the command search", row.id());
    }
    // By its name and words, not by a tool its explanation mentions.
    let names = |query: &str| -> Vec<String> {
        let found = crate::command_search::matches(&entries, query);
        found.iter().map(|e| e.name.clone()).collect()
    };
    assert!(names("space between").contains(&"Space between pieces".to_string()));
    assert!(names("msaa").contains(&"Smooth outlines".to_string()));
    assert!(!names("bev").contains(&"Straighten strips when unwrapping".to_string()));
    // One under More: that opens too.
    let ctx = harness.ctx.clone();
    harness.state_mut().workbench.run_search(
        crate::command_search::SearchAction::Setting(uvs::BUDGET_ON.id),
        &ctx,
        &mut Vec::new(),
        &mut Vec::new(),
    );
    harness.run_steps(2);
    assert_eq!(window(&harness).page, Page::Uvs);
    assert_eq!(window(&harness).lit(), Some(uvs::BUDGET_ON.id));
    assert_eq!(on_row(&harness), Some(uvs::BUDGET_ON.id));
    harness.run_steps(12);
    assert_eq!(window(&harness).lit(), None, "for a moment");
}

#[test]
fn a_switch_elsewhere_and_its_row_agree() {
    let mut harness = opened(Settings::default());
    page(&mut harness, "Viewport");
    let bench = &mut harness.state_mut().workbench;
    bench.viewport_mut().options_mut().show_seams = true;
    harness.run_steps(2);
    let seams = harness.get_by_label("Show seams");
    let ticked = seams.accesskit_node().toggled();
    assert_eq!(ticked, Some(egui::accesskit::Toggled::True));
    click(&mut harness, "Show seams");
    assert!(!harness.state().workbench.view_options().show_seams);
}

#[test]
fn random_keys_and_clicks_never_panic_or_lose_a_setting() {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let keys = [
        Key::Tab,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Space,
        Key::Backspace,
        Key::Escape,
        Key::Z,
        Key::F,
    ];
    let mut harness = opened(all_chosen());
    for _ in 0..250 {
        if !window(&harness).open {
            harness.state_mut().workbench.open_settings();
        }
        match next(6) {
            0 => {
                let screen = harness.ctx.content_rect();
                let x = next(screen.width() as u64) as f32;
                let y = next(screen.height() as u64) as f32;
                // (Not on another window it opened.)
                if window(&harness)
                    .rect
                    .is_some_and(|r| r.contains(pos2(x, y)))
                {
                    press(&mut harness, pos2(x, y));
                }
            }
            1 => type_in(&mut harness, ["a", "1", "grid", "é", " "][next(5) as usize]),
            _ => {
                let mods = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND];
                let key = keys[next(keys.len() as u64) as usize];
                harness.key_press_modifiers(mods[next(3) as usize], key);
                harness.run_steps(2);
            }
        }
        // Every value there is can be read.
        assert!(super::super::unreadable(&kept(&harness)).is_empty());
    }
}

#[test]
fn the_view_is_watched_with_the_arrow_keys_too() {
    let mut settings = Settings::default();
    settings.set(&viewport::LOOK, crate::viewport::LookChoice::Custom);
    let mut harness = opened(settings);
    let shine = viewport::SHINE.id;
    harness
        .state_mut()
        .workbench
        .settings_state_mut()
        .open_at(shine);
    harness.run_steps(4);
    let clear = |h: &H| window(h).is_nearly_clear(h.ctx.input(|i| i.time));
    // One press changes it, and nothing blinks.
    harness.key_press(Key::ArrowRight);
    harness.step();
    assert!(kept(&harness).is_changed(shine) && !clear(&harness));
    harness.run_steps(12);
    assert!(!clear(&harness), "nor later");
    // Pressed on and on, the view is seen, and stays so between presses.
    let mut seen = Vec::new();
    for _ in 0..8 {
        harness.key_press(Key::ArrowRight);
        harness.step();
        seen.push(clear(&harness));
    }
    let first = seen.iter().position(|c| *c).expect("it clears");
    assert!(
        seen[first..].iter().all(|c| *c),
        "without blinking: {seen:?}"
    );
    harness.run_steps(12);
    assert!(!clear(&harness));
    assert_eq!(on_row(&harness), Some(shine), "the keyboard is still there");
    assert_eq!(
        window(&harness).steps.len(),
        2,
        "one press, then one long one"
    );
    // A tick or a choice is done at once.
    harness
        .state_mut()
        .workbench
        .settings_state_mut()
        .open_at(viewport::SEAMS.id);
    harness.run_steps(4);
    for _ in 0..6 {
        key(&mut harness, Key::Space);
        assert!(!clear(&harness));
    }
}

#[test]
fn every_control_can_be_heard_and_is_large_enough() {
    use egui::accesskit::Role;
    let mut harness = opened(all_chosen());
    let every = pages::all().map(|p| p.page).chain([Page::Project]);
    for page in every {
        harness
            .state_mut()
            .workbench
            .settings_state_mut()
            .open_page(page);
        harness.run_steps(3);
        let whole = window(&harness).rect.expect("drawn");
        let settings = kept(&harness);
        let project = this_project::of(harness.state().workbench.document().scene());
        for (id, stop) in window(&harness).stops.clone() {
            let at = harness.ctx.read_response(stop).expect("drawn").rect;
            assert!(at.width() >= 24.0 && at.height() >= 24.0, "{id}: {at:?}");
        }
        // Whatever can be used says what it is, what it is set to and what
        // it does.
        let rows: Vec<&'static dyn Row> = pages::of(page)
            .unwrap_or(&this_project::PAGE)
            .sections
            .iter()
            .flat_map(|s| s.rows.iter().copied())
            .collect();
        let mut heard = 0;
        for node in harness.query_all(egui_kittest::kittest::by()) {
            let node = node.accesskit_node();
            let described = node.data().description().unwrap_or_default().to_string();
            if !(described.contains("Standard: ") || described.contains("In a new project: ")) {
                continue;
            }
            heard += 1;
            let label = node.label().unwrap_or_default();
            let named = |r: &&&'static dyn Row| {
                label == tr(r.name()) || label.starts_with(&format!("{}: ", tr(r.name())))
            };
            let row = rows
                .iter()
                .filter(named)
                .max_by_key(|r| r.name().len())
                .unwrap_or_else(|| panic!("{page:?}: no row is called {label:?}"));
            let store = if page == Page::Project {
                &project
            } else {
                &settings
            };
            let value = match node.role() {
                Role::CheckBox => node.toggled().is_some(),
                Role::Slider => node.numeric_value().is_some(),
                Role::ComboBox => label.ends_with(&row.value(store)),
                Role::ColorWell | Role::Button => true,
                other => panic!("{label}: {other:?}"),
            };
            assert!(value, "{label}: its value isn't told");
            if page != Page::Project && settings.is_changed(row.id()) {
                assert!(described.starts_with("Changed"), "{label}: {described}");
            }
        }
        assert_eq!(heard, window(&harness).stops.len(), "{page:?}");
        // Everything the keyboard stops at has a name.
        for node in harness.query_all(egui_kittest::kittest::by()) {
            let node = node.accesskit_node();
            let inside = node
                .bounding_box()
                .is_some_and(|b| whole.contains(pos2(b.x0 as f32 + 1.0, b.y0 as f32 + 1.0)));
            let used = matches!(
                node.role(),
                Role::Button
                    | Role::CheckBox
                    | Role::ComboBox
                    | Role::Slider
                    | Role::SpinButton
                    | Role::TextInput
                    | Role::ColorWell
            );
            if inside && used {
                assert!(
                    node.label().is_some_and(|l| !l.trim().is_empty()),
                    "{page:?}: a {:?} without a name",
                    node.role()
                );
            }
        }
    }
}

#[test]
fn tab_goes_as_the_eye_does() {
    let mut harness = opened(Settings::default());
    page(&mut harness, "Interface");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    let whole = window(&harness).rect.expect("drawn");
    // Which part of the window: its title bar, the pages, the page, its foot.
    let part = |r: Rect| {
        if r.center().y < whole.min.y + TITLE_HEIGHT {
            0
        } else if r.center().y > whole.max.y - FOOT {
            3
        } else {
            1 + usize::from(r.min.x > whole.min.x + dialog::SIDE_WIDTH)
        }
    };
    let mut last: Option<(usize, Rect)> = None;
    let mut count = 0;
    loop {
        let focused = harness.ctx.memory(|m| m.focused()).expect("somewhere");
        let at = harness.ctx.read_response(focused).expect("drawn").rect;
        if let Some((before, from)) = last {
            let now = part(at);
            let later = at.center().y > from.center().y + 4.0 || at.min.x > from.min.x;
            assert!(
                now > before || (now == before && later),
                "{from:?} to {at:?}"
            );
        }
        last = Some((part(at), at));
        count += 1;
        key(&mut harness, Key::Tab);
        if window(&harness).in_field || count > 60 {
            break;
        }
    }
    assert!((12..60).contains(&count), "{count} stops, and round again");
    // Backwards from the field: the last, Done.
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run_steps(4);
    let focused = harness.ctx.memory(|m| m.focused()).expect("somewhere");
    let at = harness.ctx.read_response(focused).expect("drawn").rect;
    assert_eq!(part(at), 3);
}

#[test]
fn the_new_settings_do_what_they_say() {
    use crate::settings::pages::uvs::{HISTORY_KEPT, HISTORY_ON};
    // How strongly a stencil shows is one value, in the tab and here.
    let mut settings = Settings::default();
    settings.set(&painting::PICTURE_SHOWN, 0.8);
    let mut harness = opened(settings);
    assert_eq!(harness.state().workbench.picture_strength(), 0.8);
    page(&mut harness, "Painting");
    let row = "How strongly a picture over the view shows";
    click(&mut harness, &format!("{row}: changed. Back to standard"));
    assert_eq!(harness.state().workbench.picture_strength(), 0.5);
    // How many old unwraps are kept waits for whether any are.
    page(&mut harness, "UVs");
    let kept_row = |h: &H| {
        let slider = h.get_by_label("Old unwraps kept");
        slider.accesskit_node().is_disabled()
    };
    assert!(!kept_row(&harness));
    click(&mut harness, "Keep old unwraps by itself");
    assert!(!kept(&harness).get(&HISTORY_ON) && kept_row(&harness));
    assert_eq!(kept(&harness).get(&HISTORY_KEPT), 10);
}
