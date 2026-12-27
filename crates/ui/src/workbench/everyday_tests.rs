//! The everyday annoyances the December 2026 review found (U5 to U33),
//! each tried as the person met it.

use super::brushing_tests::{painted_pixels, painting, stroke};
use super::heavy_check::on_screen;
use super::tests::{State, fresh, harness_built_sized, harness_for, info, with_a_cube};
use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use glam::Vec3;
use scene::ObjectKind;
use std::sync::Arc;

type H = egui_kittest::Harness<'static, State>;

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

/// A press and its release that arrive in one frame.
fn quick_click(harness: &mut H, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run_steps(3);
}

/// The middle of the standard cube's front, on screen.
fn cube_front(harness: &H) -> Pos2 {
    on_screen(harness, Vec3::new(0.0, -50.0, 50.0))
}

/// Swaps the cube's shape for one without UVs, as Remesh makes.
fn without_uvs(harness: &mut H) {
    let corners = vec![
        Vec3::new(-50.0, -50.0, 0.0),
        Vec3::new(50.0, -50.0, 0.0),
        Vec3::new(50.0, -50.0, 100.0),
        Vec3::new(-50.0, -50.0, 100.0),
    ];
    let face = (0..4).map(scene::VertexId::from_raw).collect();
    let points = corners.into_iter().map(Some).collect();
    let bare = scene::Mesh::from_slots(points, vec![Some(face)], []).unwrap();
    assert!(!mesh::uvs::has_uvs(&bare));
    let document = harness.state_mut().workbench.document_mut();
    let cube = document.scene().walk()[0].0;
    document.execute(Command::Delete(vec![cube])).unwrap();
    document
        .execute(Command::Create(ObjectKind::Mesh(Arc::new(bare))))
        .unwrap();
    let id = document.scene().walk()[0].0;
    document.set_selection([id]);
    harness.run_steps(3);
}

// ------------------------------------------------------- U15: quick clicks ---

#[test]
fn a_click_within_one_frame_paints_a_dab() {
    let mut harness = painting();
    let at = cube_front(&harness);
    quick_click(&mut harness, at);
    assert!(painted_pixels(&harness) > 0, "a dab");
    let doc = harness.state().workbench.document();
    let layer = &doc.scene().paint().set("Default").unwrap().layers[0];
    assert_eq!(layer.strokes.len(), 1);
}

#[test]
fn a_click_within_one_frame_fills_and_undo_says_it_was_a_fill() {
    let mut harness = painting();
    harness.state_mut().workbench.attributes.brush.choose_fill();
    let at = cube_front(&harness);
    quick_click(&mut harness, at);
    assert!(painted_pixels(&harness) > 1000, "the polygon");
    assert_eq!(
        harness.state().workbench.document().undo_label(),
        Some("Fill with colour")
    );
    // The brush's step keeps its own name.
    harness.state_mut().workbench.attributes.brush.tool = crate::attributes::PaintTool::Brush;
    quick_click(&mut harness, at);
    assert_eq!(
        harness.state().workbench.document().undo_label(),
        Some("Paint stroke")
    );
}

#[test]
fn two_quick_clicks_in_one_frame_are_two_dabs() {
    let mut harness = painting();
    let at = cube_front(&harness);
    harness.event(Event::PointerMoved(at));
    harness.step();
    for (pressed, x) in [(true, 0.0), (false, 0.0), (true, 25.0), (false, 25.0)] {
        harness.event(Event::PointerButton {
            pos: at + egui::vec2(x, 0.0),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run_steps(3);
    let doc = harness.state().workbench.document();
    let layer = &doc.scene().paint().set("Default").unwrap().layers[0];
    assert_eq!(layer.strokes.len(), 2);
}

#[test]
fn a_quick_click_beside_the_model_says_what_to_do() {
    let mut harness = painting();
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let away = view.left_center() + egui::vec2(40.0, 40.0);
    quick_click(&mut harness, away);
    assert!(note(&harness).starts_with("Paint on a shape with UVs"));
    harness.state_mut().workbench.attributes.brush.choose_fill();
    quick_click(&mut harness, away);
    assert!(
        note(&harness).starts_with("Nothing there to fill"),
        "{}",
        note(&harness)
    );
}

// --------------------------------------------------- U7: shapes without UVs ---

#[test]
fn painting_a_shape_without_uvs_says_so_and_names_the_way_out() {
    let mut harness = painting();
    without_uvs(&mut harness);
    let at = cube_front(&harness);
    quick_click(&mut harness, at);
    let said = note(&harness);
    assert!(
        said.contains("has no UVs yet") && said.contains("UV → Lay out → Unwrap"),
        "{said}"
    );
    // The UV Editor says the same, and not that it has too many polygons.
    let editor = &harness.state().workbench.uv_editor;
    let title = editor.plain_title().unwrap_or_default();
    assert!(title.contains("no UVs yet"), "{title}");
}

// ------------------------------------------------------ U17: too few points ---

#[test]
fn the_first_stroke_on_a_cube_says_it_has_too_few_points() {
    let mut harness = harness_for(with_a_cube(Workbench::new(info(), None)));
    harness.run();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    let workbench = &mut harness.state_mut().workbench;
    workbench.document_mut().set_selection([cube]);
    workbench.mode = Mode::Sculpt;
    harness.run();
    let at = cube_front(&harness);
    stroke(
        &mut harness,
        at,
        at + egui::vec2(20.0, 0.0),
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let said = note(&harness);
    assert!(
        said.contains("Too few points") && said.contains("Remesh"),
        "{said}"
    );
}

#[test]
fn a_stroke_on_a_shape_with_points_enough_says_nothing() {
    let mut harness = super::sculpt_tests::sculpting();
    let points = super::sculpt_tests::shape(&harness).vertex_count();
    super::sculpt_tests::sculpt_stroke(&mut harness, Modifiers::NONE);
    assert_eq!(
        note(&harness).contains("Too few points"),
        points < 500,
        "{points} points"
    );
}

// ------------------------------------------- U20: back where you came from ---

#[test]
fn leaving_a_page_goes_back_to_the_layout_it_was_entered_from() {
    for page in [
        LayoutChoice::Paint,
        LayoutChoice::Sculpt,
        LayoutChoice::Material,
    ] {
        for from in [LayoutChoice::UvEdit, LayoutChoice::Standard] {
            let mut harness = fresh();
            harness.state_mut().workbench.switch_layout(from);
            harness.run_steps(3);
            // By its button, then Esc (or the Model mode).
            harness.state_mut().workbench.switch_layout(page);
            harness.run_steps(3);
            harness.state_mut().workbench.mode = Mode::Model;
            harness.run_steps(3);
            assert_eq!(
                harness.state().workbench.layout_choice(),
                from,
                "{page:?} from {from:?}"
            );
        }
    }
    // From one page to another and out: the layout before the first.
    let mut harness = fresh();
    harness
        .state_mut()
        .workbench
        .switch_layout(LayoutChoice::UvEdit);
    harness.run_steps(3);
    for mode in [Mode::Paint, Mode::Material, Mode::Sculpt] {
        harness.state_mut().workbench.mode = mode;
        harness.run_steps(3);
    }
    harness.state_mut().workbench.mode = Mode::Model;
    harness.run_steps(3);
    assert_eq!(
        harness.state().workbench.layout_choice(),
        LayoutChoice::UvEdit
    );
}

// ------------------------------------------------- U18: the brush size keys ---

#[test]
fn the_brush_size_keys_are_named_as_the_keyboard_prints_them() {
    let mut harness = painting();
    harness.state_mut().workbench.set_system_language("nb-NO");
    harness.run_steps(2);
    assert_eq!(crate::text::tr("[ and ] change it"), "Å and ¨ change it");
    let size = harness.state().workbench.attributes.brush.brush.radius;
    // By their place, whatever they print.
    harness.key_press(Key::CloseBracket);
    harness.run_steps(2);
    let bigger = harness.state().workbench.attributes.brush.brush.radius;
    assert!(bigger > size);
    // A German keyboard prints a plus there.
    harness.state_mut().workbench.set_system_language("de-DE");
    harness.event(Event::Key {
        key: Key::Plus,
        physical_key: Some(Key::CloseBracket),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(2);
    assert!(harness.state().workbench.attributes.brush.brush.radius > bigger);
    crate::text::use_brackets(["[", "]"]);
}

// ----------------------------------------------- U5, U33 and other wording ---

#[test]
fn slits_hints_say_what_esc_does() {
    let mut harness = fresh();
    harness.state_mut().workbench.set_tool(Tool::Slit);
    harness.run_steps(2);
    let said = note(&harness);
    assert!(said.contains("Enter finishes, Esc cancels"), "{said}");
}

#[test]
fn the_search_box_has_a_name_that_is_not_drawn() {
    let mut harness = fresh();
    harness.key_press(Key::Space);
    harness.run();
    let named: Vec<_> = harness
        .root()
        .children_recursive()
        .filter(|n| {
            n.accesskit_node().label().as_deref() == Some(crate::command_search::SEARCH_LABEL)
        })
        .map(|n| n.accesskit_node().role())
        .collect();
    assert_eq!(named, [egui::accesskit::Role::TextInput]);
}

// ------------------------------------------- U11: every menu fits and scrolls ---

#[test]
fn the_display_menu_fits_a_small_window_whatever_the_surface() {
    for size in [[1280.0, 720.0], [1152.0, 720.0], [1024.0, 576.0]] {
        let mut harness = harness_built_sized(
            egui_kittest::Harness::builder(),
            with_a_cube(Workbench::new(info(), None)),
            super::tests::TestRenderer::default(),
            size,
        );
        harness.run();
        harness.state_mut().workbench.viewport.options_mut().surface =
            crate::viewport::Surface::Painted;
        harness.run();
        harness.get_by_label("Display").click();
        harness.run();
        let last = harness.get_by_label_contains(crate::viewport::chrome::SETTINGS_ENTRY);
        let fits = last.rect().max.y <= size[1];
        if size[1] >= 720.0 {
            assert!(fits, "{size:?}: {:?}", last.rect());
        } else if !fits {
            // It scrolls: turning the wheel brings the last entry in.
            let at = harness.get_by_label_contains("Cavity").rect().center();
            harness.event(Event::PointerMoved(at));
            harness.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -2000.0),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
            });
            harness.run();
            let last = harness.get_by_label_contains(crate::viewport::chrome::SETTINGS_ENTRY);
            assert!(last.rect().max.y <= size[1], "{:?}", last.rect());
        }
    }
}

// ------------------------------- small windows: nothing over anything else ---

/// A window as small as a laptop's 1440 × 900 at 150%.
fn small(layout: LayoutChoice) -> H {
    let mut harness = harness_built_sized(
        egui_kittest::Harness::builder(),
        with_a_cube(Workbench::new(info(), None)),
        super::tests::TestRenderer::default(),
        [960.0, 600.0],
    );
    harness.state_mut().workbench.switch_layout(layout);
    harness.run();
    harness
}

#[test]
fn the_layout_buttons_leave_out_their_names_when_the_menus_need_the_room() {
    for layout in [LayoutChoice::Standard, LayoutChoice::Sculpt] {
        let mut harness = small(layout);
        let keys = harness.get_by_label(super::shortcuts::KEYS_BUTTON).rect();
        // The only other "Paint" is the mode's: the button is in the bar.
        let paint = harness
            .get_all_by_label("Paint")
            .map(|n| n.rect())
            .find(|r| r.top() < 30.0)
            .unwrap();
        let first = paint.left() - 3.0 * paint.width();
        assert!(
            first > keys.right() + 80.0,
            "{layout:?}: {keys:?} {paint:?}"
        );
        // Still a button that works.
        harness.event(Event::PointerMoved(paint.center()));
        harness.run();
        quick_click(&mut harness, paint.center());
        assert_eq!(harness.state().workbench.layout_choice, LayoutChoice::Paint);
    }
}

#[test]
fn a_narrow_viewport_keeps_its_menus_and_buttons_apart() {
    let harness = small(LayoutChoice::UvEdit);
    let menu = harness.get_by_label("Panel").rect();
    let maximise = harness
        .get_by_label(crate::viewport::chrome::FOUR_VIEWS_BUTTON)
        .rect();
    assert!(menu.right() <= maximise.left(), "{menu:?} {maximise:?}");
    for name in [
        crate::viewport::chrome::PAN_BUTTON,
        crate::viewport::chrome::ZOOM_BUTTON,
        crate::viewport::chrome::ORBIT_BUTTON,
    ] {
        if let Some(button) = harness.query_by_label(name) {
            assert!(menu.right() <= button.rect().left(), "{name}");
        }
    }
    // In a wide one they are all there.
    let harness = harness_for(with_a_cube(Workbench::new(info(), None)));
    harness.get_by_label(crate::viewport::chrome::PAN_BUTTON);
}

#[test]
fn a_narrow_uv_editor_shows_all_its_menus() {
    let harness = small(LayoutChoice::UvEdit);
    let history = harness.get_by_label("History").rect();
    let view = harness
        .get_all_by_label("View")
        .map(|n| n.rect())
        .find(|r| (r.center().y - history.center().y).abs() < 2.0 && r.left() < history.left())
        .unwrap();
    let editor = harness.state().workbench.uv_editor.drawn().unwrap();
    assert!(
        view.left() >= editor.left() && history.right() <= editor.right(),
        "{view:?} {history:?} {editor:?}"
    );
}

#[test]
fn narrow_attributes_show_the_whole_of_a_field() {
    let mut harness = small(LayoutChoice::UvEdit);
    let document = harness.state_mut().workbench.document_mut();
    let cube = document.scene().walk()[0].0;
    document.set_selection([cube]);
    harness.run();
    let angle = harness.get_by_label("Smoothing angle").rect();
    assert!(angle.right() <= 960.0 - 6.0, "{angle:?}");
}

#[test]
fn the_uv_editors_name_is_under_a_brush_bar_of_several_rows() {
    let ctx = egui::Context::default();
    let at = Pos2::new(100.0, 50.0);
    assert_eq!(crate::paint_bar::below(&ctx, at, 80.0), 50.0, "no bar");
    let place = |rect: egui::Rect| {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(crate::paint_bar::BAR_PLACE), rect));
    };
    let bar = |right: f32| egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(right, 110.0));
    place(bar(150.0));
    assert!(crate::paint_bar::below(&ctx, at, 80.0) > 110.0);
    place(bar(90.0));
    assert_eq!(crate::paint_bar::below(&ctx, at, 80.0), 50.0, "beside it");
}

#[test]
fn a_narrow_coordinates_line_slides_to_its_last_field() {
    let mut harness = small(LayoutChoice::Standard);
    let last = |harness: &H| harness.get_by_label("Rotation Z").rect();
    let panel = harness.get_by_label("Position X").rect();
    let before = last(&harness);
    harness.event(Event::PointerMoved(panel.center()));
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -400.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let after = last(&harness);
    assert!(
        after.right() < before.right() - 50.0,
        "{before:?} {after:?}"
    );
}
