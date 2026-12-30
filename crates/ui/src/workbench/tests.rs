//! Tests for the workbench, run through the real interface without a window.

use super::*;
use crate::viewport::NoRenderer;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

pub(crate) fn info() -> AppInfo {
    AppInfo {
        name: "Test App".into(),
        version: "9.9.9".into(),
        build: Some(42),
        report_url: "https://example.com/report".into(),
        manual_url: "https://example.com/manual".into(),
        manual_file: None,
        script_name: "aventail".into(),
        script_library: None,
        alpha_library: None,
    }
}

/// A stand-in renderer: draws nothing (like having no GPU), and answers
/// every question about the point under the mouse at once, with `surface`.
#[derive(Default)]
pub(crate) struct TestRenderer {
    /// What is under the mouse, wherever it is; `None` for background.
    pub(crate) surface: Option<glam::Vec3>,
    /// Whether to answer questions at all (a renderer without picking
    /// answers nothing).
    pub(crate) picks: bool,
    /// How many questions were asked.
    pub(crate) asks: usize,
    /// Every view asked for, oldest first.
    pub(crate) drawn: Vec<crate::ViewportView>,
    /// Every Material preview asked for, oldest first (decision 0260).
    pub(crate) previews: Vec<crate::ViewportView>,
    /// What it says was too big for the graphics card.
    pub(crate) too_big: crate::TooBig,
}

impl ViewportRenderer for TestRenderer {
    fn render(&mut self, view: &crate::ViewportView) -> Result<egui::TextureId, String> {
        self.drawn.push(view.clone());
        NoRenderer::default().render(view)
    }

    fn render_preview(&mut self, view: &crate::ViewportView) -> Result<egui::TextureId, String> {
        self.previews.push(view.clone());
        NoRenderer::default().render_preview(view)
    }

    fn too_big(&self) -> crate::TooBig {
        self.too_big.clone()
    }

    fn pick(&mut self, ask: Option<crate::PickAsk>) -> crate::PickReply {
        let Some(ask) = ask.filter(|_| self.picks) else {
            return crate::PickReply::default();
        };
        self.asks += 1;
        crate::PickReply {
            answer: Some(crate::Picked {
                pixel: ask.pixel,
                point: self.surface,
            }),
            waiting: false,
        }
    }
}

/// The workbench plus every action it has returned so far.
pub(crate) struct State {
    pub(crate) workbench: Workbench,
    pub(crate) actions: Vec<WorkbenchAction>,
    pub(crate) renderer: TestRenderer,
}

pub(crate) fn harness_for(workbench: Workbench) -> Harness<'static, State> {
    harness_with(workbench, TestRenderer::default())
}

pub(super) fn harness_with(
    workbench: Workbench,
    renderer: TestRenderer,
) -> Harness<'static, State> {
    harness_built(Harness::builder(), workbench, renderer)
}

/// A harness whose frames are 1/60 s apart (rather than the standard
/// quarter second), so two clicks can be close enough to be a double click.
pub(super) fn quick_harness() -> Harness<'static, State> {
    let mut harness = harness_built(
        Harness::builder().with_step_dt(1.0 / 60.0),
        with_a_cube(Workbench::new(info(), None)),
        TestRenderer::default(),
    );
    harness.run();
    harness
}

fn harness_built(
    builder: egui_kittest::HarnessBuilder<State>,
    workbench: Workbench,
    renderer: TestRenderer,
) -> Harness<'static, State> {
    harness_built_sized(builder, workbench, renderer, [1440.0, 900.0])
}

pub(super) fn harness_built_sized(
    builder: egui_kittest::HarnessBuilder<State>,
    mut workbench: Workbench,
    renderer: TestRenderer,
    size: [f32; 2],
) -> Harness<'static, State> {
    // Tests run frames until the window rests: no steady drawing
    // (decision 0231) unless a test asks for it.
    workbench.viewport.options_mut().steady_frames = crate::viewport::SteadyFrames::Off;
    builder.with_size(size).build_ui_state(
        |ui, state: &mut State| {
            let actions = state.workbench.show(ui, &mut state.renderer);
            state.actions.extend(actions);
        },
        State {
            workbench,
            actions: Vec::new(),
            renderer,
        },
    )
}

/// Opens the UV menu and points at its group `group` (decision 0113), so
/// the group's entries show.
pub(super) fn uv_group(harness: &mut Harness<'static, State>, group: &str) {
    main_menu(harness, "UV").click();
    harness.run();
    harness.get_by_label_contains(group).hover();
    // The submenu may still be opening: a few frames, not until still.
    harness.run_steps(8);
}

/// A menu on the main menu bar (the panels and the viewport have menus
/// with some of the same names, lower down).
pub(super) fn main_menu<'h>(
    harness: &'h Harness<'static, State>,
    name: &'h str,
) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label(name)
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .unwrap_or_else(|| panic!("no menu {name}"))
}

/// The button that opens the list for `what` and shows what is chosen: "Lit
/// (Look)".
pub(super) fn that_sets<'h>(
    harness: &'h Harness<'static, State>,
    what: &str,
) -> egui_kittest::Node<'h> {
    let what = format!(" ({what})");
    let said = egui_kittest::kittest::by()
        .predicate(move |n| n.label().is_some_and(|name| name.ends_with(&what)));
    harness.get(said)
}

/// Opens the Mesh menu and its group `group` (decision 0126).
pub(super) fn mesh_group(harness: &mut Harness<'static, State>, group: &str) {
    use egui_kittest::kittest::NodeT;
    main_menu(harness, "Mesh").click();
    harness.run();
    harness
        .get_all_by_label_contains(group)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::MenuItem)
        .unwrap_or_else(|| panic!("no Mesh group {group}"))
        .hover();
    harness.run_steps(8);
}

pub(crate) fn fresh() -> Harness<'static, State> {
    let mut harness = harness_for(with_a_cube(Workbench::new(info(), None)));
    harness.run();
    harness
}

/// The workbench with a standard cube in its scene (as an undoable step),
/// nothing selected.
pub(super) fn with_a_cube(mut workbench: Workbench) -> Workbench {
    let cube = scene::PrimitiveKind::Cube.standard();
    workbench
        .document_mut()
        .execute(scene::Command::Create(scene::ObjectKind::Primitive(cube)))
        .unwrap();
    workbench.document_mut().clear_selection();
    workbench
}

/// Shows the settings of `id`'s modifier at `index` in the Attributes
/// panel, as clicking its row in the Objects panel does (decision 0168),
/// selecting `id` alone.
pub(super) fn open_modifier(
    harness: &mut Harness<'static, State>,
    id: scene::ObjectId,
    index: usize,
) {
    let workbench = &mut harness.state_mut().workbench;
    workbench.document_mut().set_selection([id]);
    let modifier = workbench.document().scene().modifiers(id)[index].id;
    workbench.attributes.picked_modifier = Some((id, modifier));
    harness.run();
}

/// A new window with an empty scene.
pub(super) fn empty() -> Harness<'static, State> {
    let mut harness = harness_for(Workbench::new(info(), None));
    harness.run();
    harness
}

/// The panels that show a tab: all but the viewport, whose own menu line
/// takes the tab's place.
fn tabbed_panels() -> impl Iterator<Item = Panel> {
    Panel::ALL.into_iter().filter(|p| *p != Panel::Viewport)
}

#[test]
fn all_panel_tabs_are_visible() {
    let harness = fresh();
    for panel in tabbed_panels() {
        assert!(
            harness.query_by_label(panel.title()).is_some(),
            "missing tab: {}",
            panel.title()
        );
    }
    assert!(harness.query_by_label(crate::VIEWPORT_LABEL).is_some());
}

#[test]
fn menus_follow_the_design_order() {
    let harness = fresh();
    let menus = [
        "File", "Edit", "Create", "Modes", "Select", "Tools", "Mesh", "UV", "View", "Window",
        "Scripts", "Help",
    ];
    let mut last_x = f32::MIN;
    for menu in menus {
        let node = main_menu(&harness, menu);
        let x = node.rect().min.x;
        assert!(x > last_x, "{menu} is out of order");
        last_x = x;
    }
}

#[test]
fn attributes_sit_above_objects_on_the_right() {
    let harness = fresh();
    let attributes = harness.get_by_label("Attributes").rect();
    let objects = harness.get_by_label("Objects").rect();
    let viewport = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    assert!(
        attributes.min.y < objects.min.y,
        "Attributes must be on top"
    );
    assert!(
        attributes.min.x > viewport.min.x,
        "the managers are right of the viewport"
    );
    assert!((attributes.min.x - objects.min.x).abs() < 2.0, "one column");
}

#[test]
fn coordinates_sit_below_the_viewport() {
    let harness = fresh();
    let viewport = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let coordinates = harness.get_by_label("Coordinates").rect();
    assert!(coordinates.min.y > viewport.min.y);
}

#[test]
fn ctrl_q_does_not_quit() {
    // No key closes the app: Ctrl and Q are both used all the time.
    let mut harness = empty();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Q);
    harness.run();
    assert!(harness.state().actions.is_empty());
    assert!(!harness.state().workbench.is_asking_to_save());
}

#[test]
fn file_quit_asks_to_quit() {
    let mut harness = empty();
    main_menu(&harness, "File").click();
    harness.run();
    // The button's label includes its shortcut, such as "Quit Ctrl+Q".
    harness.get_by_label_contains("Quit").click();
    harness.run();
    assert_eq!(harness.state().actions, vec![WorkbenchAction::Quit]);
}

#[test]
fn clicking_a_mode_selects_it() {
    let mut harness = fresh();
    assert_eq!(harness.state().workbench.mode(), Mode::Model);
    harness.get_by_label("Polygons mode").click();
    harness.run();
    assert_eq!(harness.state().workbench.mode(), Mode::Polygons);
    assert!(harness.query_by_label_contains("Polygons mode.").is_some());
}

#[test]
fn the_modes_menu_selects_a_mode_too() {
    let mut harness = fresh();
    main_menu(&harness, "Modes").click();
    harness.run();
    harness.get_by_label("Edges 2").click();
    harness.run();
    assert_eq!(harness.state().workbench.mode(), Mode::Edges);
}

#[test]
fn five_modes_and_edit_pivot_is_a_switch() {
    // The Object mode is the Model mode with Edit pivot on (decision 0126).
    let mut harness = fresh();
    assert!(harness.query_by_label_contains("Object mode").is_none());
    // The switch sits in the mode palette, right under the Model mode.
    let model = harness.get_by_label("Model mode").rect();
    let points = harness.get_by_label("Points mode").rect();
    let pivot = harness
        .get_by_label(crate::palette::EDIT_PIVOT_LABEL)
        .rect();
    assert!(
        (pivot.center().x - model.center().x).abs() < 1.0,
        "in the same column"
    );
    assert!(
        pivot.min.y >= model.max.y && pivot.max.y <= points.min.y,
        "between Model and Points"
    );
    harness
        .get_by_label(crate::palette::EDIT_PIVOT_LABEL)
        .click();
    harness.run();
    assert_eq!(harness.state().workbench.mode(), Mode::Object);
    // The Model mode shows as the one in use.
    assert!(
        harness
            .get_by_label_contains("Model mode")
            .accesskit_node()
            .is_selected()
            .unwrap_or(true)
    );
    harness
        .get_by_label(crate::palette::EDIT_PIVOT_LABEL)
        .click();
    harness.run();
    assert_eq!(harness.state().workbench.mode(), Mode::Model);
    // From the Points mode it goes to the Model mode with Edit pivot on.
    harness.state_mut().workbench.mode = Mode::Points;
    harness.run();
    harness
        .get_by_label(crate::palette::EDIT_PIVOT_LABEL)
        .click();
    harness.run();
    assert_eq!(harness.state().workbench.mode(), Mode::Object);
}

#[test]
fn the_palette_search_button_opens_command_search() {
    let mut harness = fresh();
    harness.get_by_label(crate::palette::SEARCH_LABEL).click();
    harness.run();
    assert!(harness.state().workbench.is_search_open());
}

#[test]
fn reset_layout_restores_the_standard_arrangement() {
    // A user's own arrangement: every panel as a tab in one group.
    let mut harness = harness_for(Workbench::new(
        info(),
        Some(DockState::new(vec![
            Panel::Objects,
            Panel::Viewport,
            Panel::Attributes,
            Panel::Coordinates,
        ])),
    ));
    harness.run();
    main_menu(&harness, "View").click();
    harness.run();
    harness.get_by_label("Reset panel layout").click();
    harness.run();
    let workbench = &harness.state().workbench;
    // Every panel always in a layout, and Levels beside Attributes
    // (decision 0165).
    assert_eq!(
        workbench.layout().iter_all_tabs().count(),
        Panel::ALL.len() + 1
    );
    assert!(workbench.layout().find_tab(&Panel::Levels).is_some());
    assert!(workbench.note().is_some_and(|n| n.contains("reset")));
    let attributes = harness.get_by_label("Attributes").rect();
    let objects = harness.get_by_label("Objects").rect();
    assert!(attributes.min.y < objects.min.y);
}

#[test]
fn a_broken_saved_layout_is_replaced_and_explained() {
    let broken = DockState::new(vec![Panel::Viewport]);
    let mut harness = harness_for(Workbench::new(info(), Some(broken)));
    harness.run();
    assert!(harness.query_by_label("Attributes").is_some());
    assert!(harness.query_by_label_contains("standard layout").is_some());
}

#[test]
fn help_opens_the_about_box() {
    let mut harness = fresh();
    main_menu(&harness, "Help").click();
    harness.run();
    harness.get_by_label("About Test App").click();
    harness.run();
    assert!(harness.state().workbench.is_about_open());
    // About shows the build number; the title leaves it out (decision 0169).
    assert!(harness.query_by_label("Version 9.9.9 (build 42)").is_some());
    assert!(!harness.state().workbench.title().contains("build"));
}

#[test]
fn window_title_shows_name_and_version() {
    let workbench = Workbench::new(info(), None);
    assert_eq!(workbench.window_title(), "Test App 9.9.9");
}

#[test]
fn panels_explain_what_is_coming() {
    let harness = fresh();
    assert!(harness.query_by_label("Nothing selected").is_some());
}

#[test]
fn the_themed_interface_still_shows_everything() {
    let mut harness = harness_for(Workbench::new(info(), None));
    crate::theme::apply(&harness.ctx);
    harness.run();
    for panel in tabbed_panels() {
        assert!(harness.query_by_label(panel.title()).is_some());
    }
    harness.get_by_label("Points mode").click();
    harness.run();
    assert_eq!(harness.state().workbench.mode(), Mode::Points);
}

#[test]
fn coordinates_fit_their_rows_with_no_empty_space_below() {
    // With the real theme, whose rows are taller than egui's defaults.
    let mut harness = harness_for(Workbench::new(info(), None));
    crate::theme::apply(&harness.ctx);
    harness.run();
    harness.run();
    let tab = harness.get_by_label("Coordinates").rect();
    let last_row = harness.get_by_label("Rotation Z").rect();
    // The window is 900 high and the status bar 24: the Coordinates panel
    // ends at about 876, a few pixels below its last row.
    assert!(
        876.0 - last_row.max.y < 24.0,
        "{} px of empty space under the last row",
        876.0 - last_row.max.y
    );
    assert!(tab.min.y > 700.0, "Coordinates start at {}", tab.min.y);
}

#[test]
fn a_saved_layout_keeps_the_users_sizes() {
    let saved = crate::layout::default_layout();
    let workbench = Workbench::new(info(), Some(saved));
    assert!(!workbench.fit_pending);
}

#[test]
fn coordinates_show_every_field_as_in_the_mockup() {
    let harness = fresh();
    for group in ["Position", "Size"] {
        for axis in ["X", "Y", "Z"] {
            assert!(harness.query_by_label(&format!("{group} {axis}")).is_some());
        }
    }
    for axis in ["X", "Y", "Z"] {
        assert!(
            harness
                .query_by_label(&format!("Rotation {axis}"))
                .is_some()
        );
    }
    // One slim line (decision 0126): every field on the same row, wide
    // enough to read, and "World" still on screen at the end.
    let first = harness.get_by_label("Position X").rect();
    assert!(first.width() >= 44.0);
    for label in ["Size Z", "Rotation Z"] {
        let rect = harness.get_by_label(label).rect();
        assert!((rect.center().y - first.center().y).abs() < 1.0, "{label}");
    }
    // ...before the panels on the right begin.
    let world = harness.get_by_label("World").rect();
    let right = harness
        .query_all_by_label("Attributes")
        .map(|n| n.rect().min.x)
        .fold(f32::INFINITY, f32::min);
    assert!(
        world.max.x <= right,
        "World fits: {world:?}, right panels at {right}"
    );
}

/// A renderer that records what it was asked to draw.
#[derive(Default)]
struct Recorder {
    views: Vec<crate::viewport::ViewportView>,
}

impl ViewportRenderer for Recorder {
    fn render(&mut self, view: &crate::viewport::ViewportView) -> Result<egui::TextureId, String> {
        self.views.push(view.clone());
        Ok(egui::TextureId::User(7))
    }
}

#[test]
fn the_viewport_asks_for_an_image_the_size_of_its_panel() {
    let mut recorder = Recorder::default();
    let mut workbench = Workbench::new(info(), None);
    let mut harness = Harness::builder()
        .with_size([1440.0, 900.0])
        .build_ui(|ui| {
            workbench.show(ui, &mut recorder);
        });
    harness.run();
    let panel = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    drop(harness);
    let view = recorder.views.last().expect("the viewport rendered");
    assert_eq!(view.size_px[0], panel.width().round() as u32);
    assert_eq!(view.size_px[1], panel.height().round() as u32);
    assert_eq!(view.camera_position, workbench.viewport().camera().position);
}

#[test]
fn without_a_gpu_the_viewport_explains_why() {
    let harness = fresh();
    assert!(
        harness
            .query_by_label_contains("can't be shown: no graphics device")
            .is_some()
    );
    assert!(harness.query_by_label(crate::VIEWPORT_LABEL).is_some());
}

// ---------------------------------------------------------- navigation ---

/// Drags across the viewport's middle with `button`, holding `modifiers`,
/// in a few small steps as a real mouse would.
pub(super) fn drag_viewport(
    harness: &mut Harness<'static, State>,
    button: egui::PointerButton,
    modifiers: Modifiers,
    by: egui::Vec2,
) {
    let start = viewport_spot(harness);
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.event(egui::Event::PointerMoved(start));
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: start,
        button,
        pressed: true,
        modifiers,
    });
    harness.step();
    let steps = 6;
    for i in 1..=steps {
        let at = start + by * (i as f32 / steps as f32);
        harness.event(egui::Event::PointerMoved(at));
        harness.step();
    }
    harness.event(egui::Event::PointerButton {
        pos: start + by,
        button,
        pressed: false,
        modifiers,
    });
    harness.step();
    harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    harness.run();
}

/// A point in the viewport clear of the message shown in the middle when
/// there is no GPU (as in these tests).
pub(super) fn viewport_spot(harness: &Harness<'static, State>) -> egui::Pos2 {
    harness.get_by_label(crate::VIEWPORT_LABEL).rect().center() - egui::vec2(0.0, 120.0)
}

pub(super) fn camera(harness: &Harness<'static, State>) -> tools::Camera {
    *harness.state().workbench.viewport().camera()
}

#[test]
fn an_orbit_turns_by_the_whole_drag_from_the_first_pixel() {
    let mut harness = fresh();
    let before = camera(&harness);
    // A slow start: 2 pixels a frame, so egui only takes it for a drag
    // after a few frames. Those first pixels must still turn the view.
    let start = viewport_spot(&harness);
    let button = egui::PointerButton::Secondary;
    harness.event(egui::Event::PointerMoved(start));
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: start,
        button,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    for i in 1..=30 {
        harness.event(egui::Event::PointerMoved(
            start + egui::vec2(2.0 * i as f32, 0.0),
        ));
        harness.step();
    }
    harness.event(egui::Event::PointerButton {
        pos: start + egui::vec2(60.0, 0.0),
        button,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let turned = before.yaw - camera(&harness).yaw;
    let expected = 60.0 * tools::navigation::ORBIT_SPEED;
    assert!((turned - expected).abs() < 1e-4, "{turned} vs {expected}");
}

#[test]
fn alt_left_drag_orbits_the_view() {
    let mut harness = fresh();
    let before = camera(&harness);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Primary,
        Modifiers::ALT,
        egui::vec2(120.0, 0.0),
    );
    let after = camera(&harness);
    assert!(
        after.yaw < before.yaw,
        "dragging right turns the scene right"
    );
    // Started over empty space (no GPU here, so nothing is found under
    // the mouse): around the middle of what's shown, the cube.
    let navigator = harness.state().workbench.viewport().navigator();
    assert_eq!(navigator.pivot(), glam::Vec3::new(0.0, 0.0, 50.0));
    assert!(harness.state().workbench.viewport().active_drag().is_none());
}

#[test]
fn a_plain_left_drag_leaves_the_camera_alone() {
    let mut harness = fresh();
    let before = camera(&harness);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Primary,
        Modifiers::NONE,
        egui::vec2(120.0, 60.0),
    );
    assert_eq!(camera(&harness), before);
}

#[test]
fn alt_middle_drag_pans_the_view() {
    let mut harness = fresh();
    let before = camera(&harness);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Middle,
        Modifiers::ALT,
        egui::vec2(90.0, 40.0),
    );
    let after = camera(&harness);
    assert_eq!((after.yaw, after.pitch), (before.yaw, before.pitch));
    assert_ne!(after.position, before.position);
    let pivot = harness.state().workbench.viewport().navigator().pivot();
    assert_ne!(
        pivot,
        tools::camera::DEFAULT_TARGET,
        "the pivot moves along"
    );
}

#[test]
fn alt_right_drag_zooms_the_view() {
    let mut harness = fresh();
    let before = harness.state().workbench.viewport().navigator().distance();
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::ALT,
        egui::vec2(100.0, 0.0),
    );
    let after = harness.state().workbench.viewport().navigator().distance();
    assert!(
        after < before,
        "dragging right zooms in: {after} vs {before}"
    );
}

#[test]
fn the_mouse_wheel_zooms_over_the_viewport_only() {
    let mut harness = fresh();
    let before = harness.state().workbench.viewport().navigator().distance();
    let wheel = |harness: &mut Harness<'static, State>, at: egui::Pos2| {
        harness.event(egui::Event::PointerMoved(at));
        harness.step();
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    };
    let objects = harness.get_by_label("Objects").rect().center() + egui::vec2(0.0, 60.0);
    wheel(&mut harness, objects);
    let unchanged = harness.state().workbench.viewport().navigator().distance();
    assert_eq!(
        unchanged, before,
        "scrolling elsewhere leaves the view alone"
    );
    let spot = viewport_spot(&harness);
    wheel(&mut harness, spot);
    let after = harness.state().workbench.viewport().navigator().distance();
    assert!(after < before * 0.95, "one notch away from you zooms in");
}

#[test]
fn view_reset_view_returns_to_the_opening_camera() {
    let mut harness = fresh();
    drag_viewport(
        &mut harness,
        egui::PointerButton::Primary,
        Modifiers::ALT,
        egui::vec2(150.0, 80.0),
    );
    assert_ne!(camera(&harness), tools::Camera::default());
    main_menu(&harness, "View").click();
    harness.run();
    harness.get_by_label("Reset view").click();
    harness.run();
    let navigator = *harness.state().workbench.viewport().navigator();
    assert_eq!(navigator, tools::Navigator::default());
}

#[test]
fn the_status_bar_explains_navigation() {
    let harness = fresh();
    let hint = crate::navigation_hint(tools::Scheme::MouseOnly);
    assert!(harness.query_by_label(&hint).is_some());
    assert!(hint.contains("Right drag"));
}

// --------------------------------------------------------- grid detail ---

#[test]
fn the_grid_starts_calm_and_the_palette_steps_through_the_levels() {
    use crate::GridDetail;
    let mut harness = fresh();
    let detail = |h: &Harness<'_, State>| h.state().workbench.view_options().grid_detail;
    assert_eq!(detail(&harness), GridDetail::Metre);
    for expected in [
        GridDetail::HalfMetre,
        GridDetail::TenCentimetres,
        GridDetail::Metre,
    ] {
        harness
            .get_by_label(crate::palette::GRID_DETAIL_LABEL)
            .click();
        harness.run();
        assert_eq!(detail(&harness), expected);
    }
}

#[test]
fn the_grid_toggle_sits_on_the_left_palette() {
    let harness = fresh();
    let toggle = harness
        .get_by_label(crate::palette::GRID_DETAIL_LABEL)
        .rect();
    let viewport = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let polygons = harness.get_by_label("Polygons mode").rect();
    assert!(toggle.max.x <= viewport.min.x, "left of the viewport");
    assert!(toggle.min.y > polygons.min.y, "below the modes");
    assert!(
        !harness
            .get_by_label(crate::palette::GRID_DETAIL_LABEL)
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn the_view_menu_chooses_the_grid_level_too() {
    let mut harness = fresh();
    main_menu(&harness, "View").click();
    harness.run();
    harness
        .get_by_label(crate::GridDetail::HalfMetre.label())
        .click();
    harness.run();
    assert_eq!(
        harness.state().workbench.view_options().grid_detail,
        crate::GridDetail::HalfMetre
    );
}

#[test]
fn remembered_view_options_are_restored() {
    let options = crate::ViewOptions {
        grid_detail: crate::GridDetail::TenCentimetres,
        ..crate::ViewOptions::default()
    };
    let workbench = Workbench::new(info(), None).with_view_options(options);
    assert_eq!(workbench.view_options(), options);
    let mut harness = harness_for(workbench);
    harness.run();
    assert_eq!(
        harness.state().workbench.view_options().grid_detail,
        crate::GridDetail::TenCentimetres
    );
}

#[test]
fn an_old_fine_grid_setting_is_restored_as_the_finest_grid() {
    let old: crate::ViewOptions = ron::from_str("(fine_grid: true)").unwrap();
    let workbench = Workbench::new(info(), None).with_view_options(old);
    assert_eq!(
        workbench.view_options().grid_detail,
        crate::GridDetail::TenCentimetres
    );
}

// ------------------------------------------------- navigation controls ---

fn open_picker(harness: &mut Harness<'static, State>) {
    that_sets(harness, crate::PICKER_LABEL).click();
    harness.run();
}

#[test]
fn the_picker_lists_every_scheme_and_switches_between_them() {
    let mut harness = fresh();
    open_picker(&mut harness);
    for scheme in tools::Scheme::ALL {
        assert!(
            harness.query_by_label(scheme.name()).is_some(),
            "{scheme:?}"
        );
    }
    assert_eq!(
        harness.state().workbench.view_options().navigation.scheme,
        tools::Scheme::MouseOnly,
        "the standard"
    );
    harness.get_by_label("Middle orbits").click();
    harness.run();
    let settings = harness.state().workbench.view_options().navigation;
    assert_eq!(settings.scheme, tools::Scheme::MiddleOrbits);
    let hint = crate::navigation_hint(tools::Scheme::MiddleOrbits);
    assert!(
        harness.query_by_label(&hint).is_some(),
        "status bar follows"
    );
}

#[test]
fn the_picker_sits_in_the_bottom_right_of_the_viewport() {
    let harness = fresh();
    let picker = that_sets(&harness, crate::PICKER_LABEL).rect();
    let viewport = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    assert!(viewport.contains_rect(picker));
    assert!(picker.max.x > viewport.max.x - 30.0);
    assert!(picker.max.y > viewport.max.y - 30.0);
}

#[test]
fn the_pickers_switches_change_the_settings() {
    let mut harness = fresh();
    open_picker(&mut harness);
    harness.get_by_label("Invert orbit direction").click();
    harness.run();
    harness
        .get_by_label("Alt + mouse works in every scheme")
        .click();
    harness.run();
    let settings = harness.state().workbench.view_options().navigation;
    assert!(settings.invert_orbit);
    assert!(!settings.alt_everywhere);
}

#[test]
fn options_menu_opens_the_picker() {
    let mut harness = fresh();
    harness.get_by_label("Options").click();
    harness.run();
    harness
        .get_by_label(&format!("{}…", crate::PICKER_LABEL))
        .click();
    harness.run();
    assert!(harness.query_by_label("Middle orbits").is_some());
}

#[test]
fn a_plain_right_drag_orbits_as_standard() {
    // Mouse only is the standard scheme: no keys needed.
    let mut harness = fresh();
    let before = camera(&harness);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(120.0, 0.0),
    );
    assert!(camera(&harness).yaw < before.yaw);
}

#[test]
fn inverted_orbit_turns_the_other_way() {
    let mut options = crate::ViewOptions::default();
    options.navigation.invert_orbit = true;
    let mut harness = harness_for(Workbench::new(info(), None).with_view_options(options));
    harness.run();
    let before = camera(&harness);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Primary,
        Modifiers::ALT,
        egui::vec2(120.0, 0.0),
    );
    assert!(camera(&harness).yaw > before.yaw);
}

// ----------------------------------------------- the viewport's header ---

#[test]
fn the_viewport_has_its_own_menu_line_instead_of_a_tab() {
    let harness = fresh();
    let viewport = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    for menu in ["Cameras", "Display", "Options", "Panel"] {
        let rect = harness.get_by_label(menu).rect();
        assert!(
            rect.max.y <= viewport.min.y + 1.0,
            "{menu} sits above the image"
        );
        assert!(rect.min.x >= viewport.min.x - 1.0);
    }
    assert!(harness.query_by_label("Viewport").is_none(), "no tab");
}

#[test]
fn dragging_the_header_buttons_moves_the_view() {
    use crate::viewport_chrome as chrome;
    for (label, check) in [
        (chrome::ORBIT_BUTTON, 0),
        (chrome::PAN_BUTTON, 1),
        (chrome::ZOOM_BUTTON, 2),
    ] {
        let mut harness = fresh();
        let before = *harness.state().workbench.viewport().navigator();
        let at = harness.get_by_label(label).rect().center();
        harness.event(egui::Event::PointerMoved(at));
        harness.step();
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        harness.step();
        for i in 1..=6 {
            harness.event(egui::Event::PointerMoved(
                at + egui::vec2(12.0 * i as f32, 0.0),
            ));
            harness.step();
        }
        harness.event(egui::Event::PointerButton {
            pos: at + egui::vec2(72.0, 0.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        harness.run();
        let after = *harness.state().workbench.viewport().navigator();
        match check {
            0 => assert_ne!(after.camera().yaw, before.camera().yaw, "{label}"),
            1 => assert_ne!(after.pivot(), before.pivot(), "{label}"),
            _ => assert!(after.distance() < before.distance(), "{label}"),
        }
    }
}

#[test]
fn display_menu_chooses_the_grid_level() {
    let mut harness = fresh();
    harness.get_by_label("Display").click();
    harness.run();
    harness
        .get_by_label(crate::GridDetail::TenCentimetres.label())
        .click();
    harness.run();
    assert_eq!(
        harness.state().workbench.view_options().grid_detail,
        crate::GridDetail::TenCentimetres
    );
}

#[test]
fn display_menu_and_the_corner_button_choose_the_shading() {
    use crate::Shading;
    let mut harness = fresh();
    assert_eq!(
        harness.state().workbench.view_options().shading,
        Shading::Shaded
    );
    // The Display menu lists the looks.
    harness.get_by_label("Display").click();
    harness.run();
    harness.get_by_label(Shading::Wireframe.label()).click();
    harness.run();
    assert_eq!(
        harness.state().workbench.view_options().shading,
        Shading::Wireframe
    );
    // The button in the bottom-left corner opens the same list.
    that_sets(&harness, crate::viewport::SHADING_LABEL).click();
    harness.run();
    harness.get_by_label(Shading::Shaded.label()).click();
    harness.run();
    assert_eq!(
        harness.state().workbench.view_options().shading,
        Shading::Shaded
    );
    // It sits in the bottom-left corner of the viewport, beside the axes.
    let button = that_sets(&harness, crate::viewport::SHADING_LABEL).rect();
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    assert!(button.left() < view.center().x && button.bottom() > view.center().y);
}

#[test]
fn cavity_is_on_and_sits_with_hard_edges_in_the_display_menu() {
    use crate::viewport::chrome::{
        CAVITY_ENTRY, HARD_EDGES_ENTRY, NORMALS_ENTRY, SOFT_CORNERS_ENTRY,
    };
    let mut harness = fresh();
    let on =
        |h: &egui_kittest::Harness<'static, State>| !h.state().workbench.view_options().hide_cavity;
    assert!(on(&harness), "on as standard");
    // Not in the corner: no button, and not in the Shading list.
    assert!(harness.query_by_label(CAVITY_ENTRY).is_none());
    that_sets(&harness, crate::viewport::SHADING_LABEL).click();
    harness.run();
    assert!(harness.query_by_label(CAVITY_ENTRY).is_none());
    harness.key_press(egui::Key::Escape);
    harness.run();
    // In the Display menu, in the group with Hard edges and Normals.
    harness.get_by_label("Display").click();
    harness.run();
    let cavity = harness.get_by_label(CAVITY_ENTRY).rect();
    let soft = harness.get_by_label(SOFT_CORNERS_ENTRY).rect();
    let hard = harness.get_by_label(HARD_EDGES_ENTRY).rect();
    let normals = harness.get_by_label(NORMALS_ENTRY).rect();
    // Soft corners (decision 0316) right beside it.
    assert!(cavity.bottom() <= soft.top() + 1.0 && soft.top() - cavity.bottom() < 12.0);
    assert!(soft.bottom() <= hard.top() + 1.0 && hard.top() - soft.bottom() < 12.0);
    assert!(hard.bottom() <= normals.top() + 1.0);
    harness.get_by_label(CAVITY_ENTRY).click();
    harness.run();
    assert!(!on(&harness));
}

#[test]
fn soft_corners_are_off_as_standard_and_the_display_menu_shows_them() {
    // Decision 0316, the project lead's answer 2.
    use crate::viewport::chrome::SOFT_CORNERS_ENTRY;
    let mut harness = fresh();
    let shown = |h: &egui_kittest::Harness<'static, State>| {
        let drawn = h.state().renderer.drawn.last().expect("a view drawn");
        let option = h.state().workbench.view_options().soft_corners;
        assert_eq!(drawn.soft_corners, option, "the view is drawn with it");
        option
    };
    assert!(!shown(&harness), "off as standard");
    for want in [true, false] {
        harness.get_by_label("Display").click();
        harness.run();
        harness.get_by_label(SOFT_CORNERS_ENTRY).click();
        harness.run();
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert_eq!(shown(&harness), want);
    }
}

/// Clicks the view dice's `side` in the single view, holding Ctrl if
/// `ctrl`, and lets the glide finish.
fn click_dice(harness: &mut Harness<'static, State>, side: glam::IVec3, ctrl: bool) {
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let at = crate::viewport::dice_point(&camera(harness), rect, side)
        .unwrap_or_else(|| panic!("{side} shows, looking along {}", camera(harness).forward()));
    let modifiers = if ctrl {
        Modifiers::COMMAND
    } else {
        Modifiers::NONE
    };
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.event(egui::Event::PointerMoved(at));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        });
        harness.run();
    }
    harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    for _ in 0..4 {
        harness.run();
    }
}

#[test]
fn the_view_dice_looks_from_the_side_clicked_and_ctrl_from_the_opposite() {
    use glam::IVec3;
    let mut harness = fresh();
    assert!(
        harness
            .query_by_label(crate::viewport::DICE_LABEL)
            .is_some()
    );
    let pivot_distance = |h: &Harness<'static, State>| {
        let v = h.state().workbench.viewport();
        v.camera().position.distance(v.navigator().pivot())
    };
    let before = pivot_distance(&harness);
    let looks = |h: &Harness<'static, State>, side: IVec3| {
        camera(h).forward().dot(tools::dice::looking_from(side)) > 0.999
    };
    // A corner: the top front right.
    let corner = IVec3::new(1, -1, 1);
    click_dice(&mut harness, corner, false);
    assert!(looks(&harness, corner));
    assert!(
        (pivot_distance(&harness) - before).abs() < 0.5,
        "same distance"
    );
    assert!(!camera(&harness).is_flat(), "the switch is off as standard");
    // The top face, then Ctrl: from the bottom.
    click_dice(&mut harness, IVec3::Z, false);
    assert!(looks(&harness, IVec3::Z));
    click_dice(&mut harness, IVec3::Z, true);
    assert!(looks(&harness, IVec3::NEG_Z));
    // From below, the bottom face's front edge, then from there the edge
    // between the front and the right.
    click_dice(&mut harness, IVec3::new(0, -1, -1), false);
    assert!(looks(&harness, IVec3::new(0, -1, -1)));
    click_dice(&mut harness, IVec3::new(1, -1, 0), false);
    assert!(looks(&harness, IVec3::new(1, -1, 0)));
    // In a flat view the dice works too and the view stays flat: from the
    // Top view, the right face lands exactly on the Right view.
    harness.key_press(egui::Key::F2);
    for _ in 0..4 {
        harness.run();
    }
    assert!(camera(&harness).is_flat());
    click_dice(&mut harness, IVec3::X, false);
    assert!(camera(&harness).is_flat());
    assert_eq!(
        harness.state().workbench.viewport().active_kind(),
        tools::ViewKind::Right
    );
}

#[test]
fn with_the_switch_on_the_dice_turns_the_view_flat_until_orbited_away() {
    use glam::IVec3;
    let mut harness = fresh();
    harness
        .state_mut()
        .workbench
        .viewport_mut()
        .options_mut()
        .flat_from_dice = true;
    harness.run();
    click_dice(&mut harness, IVec3::NEG_Y, false);
    assert!(camera(&harness).is_flat());
    // Straight from the front, flat: exactly the Front view.
    assert_eq!(
        harness.state().workbench.viewport().active_kind(),
        tools::ViewKind::Front
    );
    // Orbiting away freely goes back to perspective.
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(40.0, 0.0),
    );
    assert!(!camera(&harness).is_flat());
    // A view made flat with P stays flat when orbited.
    harness.key_press(egui::Key::P);
    harness.run();
    assert!(camera(&harness).is_flat());
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(40.0, 0.0),
    );
    assert!(camera(&harness).is_flat());
}

#[test]
fn holding_ctrl_while_orbiting_snaps_to_the_nearest_dice_side() {
    let mut harness = fresh();
    let start = viewport_spot(&harness);
    let button = egui::PointerButton::Secondary;
    harness.event(egui::Event::PointerMoved(start));
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: start,
        button,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.event(egui::Event::ModifiersChanged(Modifiers::COMMAND));
    for i in 1..=10 {
        harness.event(egui::Event::PointerMoved(
            start + egui::vec2(3.0 * i as f32, 0.0),
        ));
        harness.step();
    }
    // While Ctrl is held the view sits exactly on a side of the dice.
    let forward = camera(&harness).forward();
    let side = tools::dice::nearest(forward);
    assert!(
        forward.dot(tools::dice::looking_from(side)) > 0.9999,
        "{forward}"
    );
    // Let go of Ctrl and the orbit carries on freely from there.
    harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    for i in 11..=14 {
        harness.event(egui::Event::PointerMoved(
            start + egui::vec2(3.0 * i as f32, 0.0),
        ));
        harness.step();
    }
    harness.event(egui::Event::PointerButton {
        pos: start + egui::vec2(42.0, 0.0),
        button,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let free = camera(&harness).forward();
    assert!(
        free.dot(tools::dice::looking_from(side)) < 0.9999,
        "turned on freely"
    );
    assert!(
        free.dot(tools::dice::looking_from(side)) > 0.95,
        "from the snapped side"
    );
}

#[test]
fn the_shading_list_keeps_its_size_while_pointing_at_its_choices() {
    // In the app, a choice's tooltip made the list narrower and "Shaded
    // with wires" wrapped onto two lines (fixed by a fixed width). The test
    // harness lays text out a little differently and never showed the
    // shrink, so this guards the outcome: one line each, tooltips showing.
    use crate::Shading;
    let mut harness = fresh();
    that_sets(&harness, crate::viewport::SHADING_LABEL).click();
    harness.run();
    let size = |h: &egui_kittest::Harness<'static, State>| {
        h.get_by_label(Shading::Shaded.label()).rect().size()
    };
    let before = size(&harness);
    for look in Shading::ALL {
        harness.get_by_label(look.label()).hover();
        // Long enough for the tooltip to appear.
        for _ in 0..8 {
            harness.run();
        }
        assert!(
            harness.query_by_label(look.explanation()).is_some(),
            "{look:?}: its tooltip shows"
        );
        let after = size(&harness);
        assert!(
            (after.y - before.y).abs() < 0.5 && after.x >= before.x - 0.5,
            "{look:?}: {before:?} -> {after:?}"
        );
    }
}

#[test]
fn the_managers_have_their_own_menu_lines() {
    let harness = fresh();
    for menu in ["Units", "Object"] {
        assert!(harness.query_by_label(menu).is_some(), "{menu}");
    }
}

#[test]
fn the_menu_bar_shows_the_layouts() {
    let harness = fresh();
    for name in ["Standard", "UV Edit"] {
        assert!(harness.query_by_label(name).is_some(), "{name}");
    }
    let help = harness.get_by_label("Help").rect();
    assert!(harness.get_by_label("Standard").rect().min.x > help.max.x);
}

// ------------------------------------------------------------- accent ---

#[test]
fn a_remembered_accent_is_restored() {
    let workbench = Workbench::new(info(), None).with_accent(crate::theme::Accent::Olive);
    let mut harness = harness_for(workbench);
    harness.run();
    assert_eq!(
        crate::theme::accent(&harness.ctx),
        crate::theme::Accent::Olive
    );
}

#[test]
fn the_alt_mouse_scheme_can_still_be_picked() {
    let mut harness = fresh();
    open_picker(&mut harness);
    harness.get_by_label("Alt + mouse").click();
    harness.run();
    let before = camera(&harness);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(120.0, 0.0),
    );
    assert_eq!(
        camera(&harness),
        before,
        "a plain right drag no longer orbits"
    );
}

// --------------------------------------- orbit and zoom around the mouse ---

/// A point on the test cube's front face, standing in for whatever is
/// under the mouse.
const SURFACE: glam::Vec3 = glam::Vec3::new(30.0, -100.0, 120.0);

fn with_surface(surface: Option<glam::Vec3>) -> Harness<'static, State> {
    let renderer = TestRenderer {
        surface,
        picks: true,
        ..TestRenderer::default()
    };
    let mut harness = harness_with(Workbench::new(info(), None), renderer);
    harness.run();
    harness
}

fn pivot(harness: &Harness<'static, State>) -> glam::Vec3 {
    harness.state().workbench.viewport().navigator().pivot()
}

#[test]
fn orbiting_turns_around_the_surface_under_the_mouse() {
    let mut harness = with_surface(Some(SURFACE));
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(100.0, 30.0),
    );
    assert_eq!(pivot(&harness), SURFACE);
}

#[test]
fn orbiting_over_empty_space_turns_around_the_middle_of_the_view() {
    // An empty scene, and a pivot that isn't on a surface: the middle of
    // the view, at the pivot's depth.
    let mut harness = with_surface(None);
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(100.0, 30.0),
    );
    assert!(pivot(&harness).distance(tools::camera::DEFAULT_TARGET) < 0.01);
}

#[test]
fn switching_off_around_the_mouse_orbits_around_the_middle() {
    let mut harness = with_surface(Some(SURFACE));
    harness
        .state_mut()
        .workbench
        .viewport_mut()
        .options_mut()
        .navigation
        .around_cursor = false;
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(100.0, 30.0),
    );
    let (seen, middle) = centre_of_view_on_screen(&harness);
    assert!(
        (seen - middle).length() < 1.0,
        "around the middle: {seen} vs {middle}"
    );
    assert!(
        pivot(&harness).distance(SURFACE) > 10.0,
        "not the spot under the mouse"
    );
}

#[test]
fn the_wheel_zooms_towards_the_surface_under_the_mouse() {
    let mut harness = with_surface(Some(SURFACE));
    let spot = viewport_spot(&harness);
    harness.event(egui::Event::PointerMoved(spot));
    harness.run();
    let before = harness
        .state()
        .workbench
        .viewport()
        .camera()
        .position
        .distance(SURFACE);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(pivot(&harness), SURFACE);
    assert!(harness.state().workbench.viewport().navigator().distance() < before);
}

#[test]
fn the_wheel_over_the_ground_zooms_towards_the_ground() {
    // No surface anywhere: the ground under the mouse is the target.
    let mut harness = with_surface(None);
    let below_middle =
        harness.get_by_label(crate::VIEWPORT_LABEL).rect().center() + egui::vec2(-150.0, 180.0);
    harness.event(egui::Event::PointerMoved(below_middle));
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let target = pivot(&harness);
    assert!(target.z.abs() < 0.5, "on the ground: {target}");
    // ...under the mouse, which zooming keeps it under.
    let body = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let size = glam::Vec2::new(body.width(), body.height());
    let seen = harness
        .state()
        .workbench
        .viewport()
        .camera()
        .project(target, size)
        .unwrap();
    let mouse = below_middle - body.min;
    assert!(
        (seen.x - mouse.x).abs() < 2.0 && (seen.y - mouse.y).abs() < 2.0,
        "{seen} vs {mouse:?}"
    );
}

#[test]
fn a_resting_mouse_asks_only_once() {
    let mut harness = with_surface(Some(SURFACE));
    let spot = viewport_spot(&harness);
    harness.event(egui::Event::PointerMoved(spot));
    harness.run();
    let asks = harness.state().renderer.asks;
    for _ in 0..5 {
        harness.step();
    }
    assert_eq!(harness.state().renderer.asks, asks, "no new questions");
    assert!(asks >= 1);
    harness.event(egui::Event::PointerMoved(spot + egui::vec2(20.0, 0.0)));
    harness.run();
    assert!(harness.state().renderer.asks > asks, "moving asks again");
}

#[test]
fn the_around_the_mouse_switch_is_in_the_picker_and_options() {
    let mut harness = fresh();
    open_picker(&mut harness);
    harness
        .get_by_label(crate::viewport::AROUND_CURSOR_LABEL)
        .click();
    harness.run();
    assert!(
        !harness
            .state()
            .workbench
            .view_options()
            .navigation
            .around_cursor
    );
}

fn centre_of_view_on_screen(harness: &Harness<'static, State>) -> (glam::Vec2, glam::Vec2) {
    let body = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let size = glam::Vec2::new(body.width(), body.height());
    let seen = harness
        .state()
        .workbench
        .viewport()
        .camera()
        .project(pivot(harness), size)
        .unwrap();
    (seen, size / 2.0)
}

#[test]
fn switched_off_orbits_turn_around_the_middle_again() {
    let mut harness = with_surface(Some(SURFACE));
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(80.0, 20.0),
    );
    assert_eq!(pivot(&harness), SURFACE, "first, around the grabbed spot");
    harness
        .state_mut()
        .workbench
        .viewport_mut()
        .options_mut()
        .navigation
        .around_cursor = false;
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(80.0, 20.0),
    );
    let (seen, middle) = centre_of_view_on_screen(&harness);
    assert!((seen - middle).length() < 1.0, "{seen} vs {middle}");
}

#[test]
fn zooming_while_a_button_is_held_keeps_the_pivot() {
    let mut harness = with_surface(Some(SURFACE));
    let start = viewport_spot(&harness);
    harness.event(egui::Event::PointerMoved(start));
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: start,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    for i in 1..=4 {
        harness.event(egui::Event::PointerMoved(
            start + egui::vec2(15.0 * i as f32, 0.0),
        ));
        harness.step();
    }
    assert_eq!(pivot(&harness), SURFACE);
    // The stand-in renderer would now answer "background" anywhere else:
    // a wheel turn mid-drag must not chase it.
    harness.state_mut().renderer.surface = None;
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: start + egui::vec2(60.0, 0.0),
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert_eq!(pivot(&harness), SURFACE, "the pivot stayed put");
}

// ------------------------------------------------------------- framing ---

fn all_of_the_scene_in_view(harness: &Harness<'static, State>) -> bool {
    let body = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let size = glam::Vec2::new(body.width(), body.height());
    let camera = *harness.state().workbench.viewport().camera();
    let b = crate::DEFAULT_FRAME;
    (0..8).all(|i| {
        let corner = glam::Vec3::new(
            if i & 1 == 0 { b.min.x } else { b.max.x },
            if i & 2 == 0 { b.min.y } else { b.max.y },
            if i & 4 == 0 { b.min.z } else { b.max.z },
        );
        camera
            .project(corner, size)
            .is_some_and(|p| p.x > 0.0 && p.y > 0.0 && p.x < size.x && p.y < size.y)
    })
}

/// Zooms right in on the cube's corner, so most of it is out of view.
fn zoomed_in_close() -> Harness<'static, State> {
    let mut harness = fresh();
    for _ in 0..12 {
        harness
            .state_mut()
            .workbench
            .viewport_mut()
            .navigator_mut()
            .dolly(0.3);
    }
    harness.run();
    assert!(!all_of_the_scene_in_view(&harness));
    harness
}

#[test]
fn h_frames_everything() {
    let mut harness = zoomed_in_close();
    let direction = harness.state().workbench.viewport().camera().forward();
    harness.key_press(Key::H);
    harness.run();
    assert!(all_of_the_scene_in_view(&harness));
    assert!(
        !harness.state().workbench.viewport().is_gliding(),
        "settled"
    );
    let after = harness.state().workbench.viewport().camera().forward();
    assert!((after - direction).length() < 1e-5, "same direction");
    assert_eq!(pivot(&harness), crate::DEFAULT_FRAME.centre());
}

#[test]
fn z_frames_everything_while_nothing_is_selected() {
    let mut harness = zoomed_in_close();
    harness.key_press(Key::Z);
    harness.run();
    assert!(all_of_the_scene_in_view(&harness));
}

#[test]
fn the_view_menus_frame_too() {
    for (menu, item) in [("main", "Frame all"), ("viewport", "Frame selected")] {
        let mut harness = zoomed_in_close();
        if menu == "main" {
            main_menu(&harness, "View").click();
        } else {
            // The viewport's own View menu sits just above the image (the
            // Objects panel has a View menu too, further down).
            let image_top = harness.get_by_label(crate::VIEWPORT_LABEL).rect().min.y;
            harness
                .get_all_by_label("View")
                .min_by(|a, b| {
                    (a.rect().max.y - image_top)
                        .abs()
                        .total_cmp(&(b.rect().max.y - image_top).abs())
                })
                .unwrap()
                .click();
        }
        harness.run();
        harness.get_by_label_contains(item).click();
        harness.run();
        assert!(all_of_the_scene_in_view(&harness), "{menu} {item}");
    }
}

#[test]
fn framing_keys_need_no_modifiers() {
    let mut harness = zoomed_in_close();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::H);
    harness.run();
    assert!(
        !all_of_the_scene_in_view(&harness),
        "Ctrl + H is not framing"
    );
}

// --------------------------------------------------------------- views ---

/// The label of one view's image while four are showing.
fn view_label(kind: tools::ViewKind) -> String {
    format!("{} ({})", crate::VIEWPORT_LABEL, kind.name())
}

fn four_views() -> Harness<'static, State> {
    let mut harness = fresh();
    harness.key_press(Key::F5);
    harness.run();
    harness
}

/// The kinds of view drawn in the last frame, in the order drawn.
fn drawn_last_frame(harness: &mut Harness<'static, State>) -> Vec<tools::ViewKind> {
    harness.state_mut().renderer.drawn.clear();
    harness.step();
    harness
        .state()
        .renderer
        .drawn
        .iter()
        .map(|v| match (v.flat_height, v.grid_plane) {
            (None, _) => tools::ViewKind::Perspective,
            (Some(_), [_, glam::Vec3::Y]) => tools::ViewKind::Top,
            (Some(_), [glam::Vec3::X, _]) => tools::ViewKind::Front,
            (Some(_), _) => tools::ViewKind::Right,
        })
        .collect()
}

fn click_view(harness: &mut Harness<'static, State>, label: &str, button: egui::PointerButton) {
    let at = harness.get_by_label(label).rect().center() - egui::vec2(0.0, 60.0);
    harness.event(egui::Event::PointerMoved(at));
    harness.step();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

#[test]
fn one_perspective_view_shows_to_start_with() {
    let mut harness = fresh();
    assert!(!harness.state().workbench.viewport().four_views());
    assert_eq!(
        drawn_last_frame(&mut harness),
        [tools::ViewKind::Perspective]
    );
}

#[test]
fn f5_shows_four_views_side_by_side() {
    let mut harness = four_views();
    use tools::ViewKind::*;
    assert!(harness.query_by_label(crate::VIEWPORT_LABEL).is_none());
    let rect = |kind| harness.get_by_label(&view_label(kind)).rect();
    let (perspective, top, front, right) = (rect(Perspective), rect(Top), rect(Front), rect(Right));
    assert!(top.min.x > perspective.max.x, "top is right of perspective");
    assert!(
        front.min.y > perspective.max.y,
        "front is below perspective"
    );
    assert!(
        right.min.x > front.max.x && right.min.y > top.max.y,
        "right is bottom right"
    );
    assert_eq!(
        drawn_last_frame(&mut harness),
        [Perspective, Top, Front, Right]
    );
    // The choice is remembered with the other view options.
    assert!(harness.state().workbench.view_options().four_views);
}

#[test]
fn f1_to_f4_show_one_view_filling_the_viewport() {
    use tools::ViewKind::*;
    for (key, kind) in [
        (Key::F2, Top),
        (Key::F3, Right),
        (Key::F4, Front),
        (Key::F1, Perspective),
    ] {
        let mut harness = four_views();
        harness.key_press(key);
        harness.run();
        assert!(!harness.state().workbench.viewport().four_views());
        assert_eq!(harness.state().workbench.viewport().active_kind(), kind);
        assert!(harness.query_by_label(crate::VIEWPORT_LABEL).is_some());
        assert_eq!(drawn_last_frame(&mut harness), [kind], "{key:?}");
    }
}

#[test]
fn clicking_a_view_makes_it_the_one_the_menus_act_on() {
    let mut harness = four_views();
    click_view(
        &mut harness,
        &view_label(tools::ViewKind::Front),
        egui::PointerButton::Primary,
    );
    let viewport = harness.state().workbench.viewport();
    assert_eq!(viewport.active_kind(), tools::ViewKind::Front);
    assert!(viewport.camera().is_flat());
}

#[test]
fn a_middle_click_switches_between_one_view_and_four() {
    let mut harness = four_views();
    let label = view_label(tools::ViewKind::Right);
    click_view(&mut harness, &label, egui::PointerButton::Middle);
    let viewport = harness.state().workbench.viewport();
    assert!(
        !viewport.four_views(),
        "the clicked view fills the viewport"
    );
    assert_eq!(viewport.active_kind(), tools::ViewKind::Right);
    click_view(
        &mut harness,
        crate::VIEWPORT_LABEL,
        egui::PointerButton::Middle,
    );
    assert!(
        harness.state().workbench.viewport().four_views(),
        "and back"
    );
}

#[test]
fn a_middle_drag_still_pans_without_switching_views() {
    let mut harness = fresh();
    let before = camera(&harness).position;
    drag_viewport(
        &mut harness,
        egui::PointerButton::Middle,
        Modifiers::NONE,
        egui::vec2(60.0, 0.0),
    );
    assert_ne!(camera(&harness).position, before, "panned");
    assert!(!harness.state().workbench.viewport().four_views());
}

/// Opens one of the viewport's own menus (Cameras and Panel appear
/// nowhere else).
fn viewport_menu(harness: &mut Harness<'static, State>, name: &str) {
    harness.get_by_label(name).click();
    harness.run();
}

#[test]
fn the_cameras_menu_changes_the_active_view() {
    let mut harness = fresh();
    viewport_menu(&mut harness, "Cameras");
    harness.get_by_label_contains("Front").click();
    harness.run();
    let viewport = harness.state().workbench.viewport();
    assert_eq!(viewport.active_kind(), tools::ViewKind::Front);
    assert_eq!(
        *viewport.navigator(),
        tools::Navigator::for_view(tools::ViewKind::Front)
    );
    assert_eq!(drawn_last_frame(&mut harness), [tools::ViewKind::Front]);
}

#[test]
fn p_and_the_cameras_menu_switch_to_orthographic_and_back() {
    let mut harness = fresh();
    let before = *harness.state().workbench.viewport().navigator();
    harness.key_press(Key::P);
    harness.run();
    let viewport = harness.state().workbench.viewport();
    assert_eq!(viewport.active_kind(), tools::ViewKind::Orthographic);
    assert_eq!(
        viewport.camera().forward(),
        before.camera().forward(),
        "it keeps looking the same way"
    );
    harness.state_mut().renderer.drawn.clear();
    harness.step();
    let drawn = &harness.state().renderer.drawn;
    assert!(
        drawn.len() == 1 && drawn[0].flat_height.is_some(),
        "drawn flat"
    );
    // The menu takes it back to perspective, the same way round.
    viewport_menu(&mut harness, "Cameras");
    harness.get_by_label_contains("Perspective").click();
    harness.run();
    let viewport = harness.state().workbench.viewport();
    assert_eq!(viewport.active_kind(), tools::ViewKind::Perspective);
    assert!(
        viewport
            .camera()
            .position
            .distance(before.camera().position)
            < 0.1
    );
    // P in the Top view: perspective from above.
    harness.key_press(Key::F2);
    harness.run();
    harness.key_press(Key::P);
    harness.run();
    let camera = camera(&harness);
    assert!(!camera.is_flat());
    assert!(camera.forward().z < -0.99);
}

#[test]
fn the_panel_menu_and_header_button_switch_the_layout() {
    let mut harness = fresh();
    viewport_menu(&mut harness, "Panel");
    harness.get_by_label_contains("Four views").click();
    harness.run();
    assert!(harness.state().workbench.viewport().four_views());
    harness.get_by_label("Maximise this view").click();
    harness.run();
    assert!(!harness.state().workbench.viewport().four_views());
    harness.get_by_label("Show four views").click();
    harness.run();
    assert!(harness.state().workbench.viewport().four_views());
}

#[test]
fn orbiting_a_flat_view_makes_it_a_free_orthographic_one() {
    let mut harness = fresh();
    harness.key_press(Key::F4);
    harness.run();
    let start = *harness.state().workbench.viewport().navigator();
    drag_viewport(
        &mut harness,
        egui::PointerButton::Secondary,
        Modifiers::NONE,
        egui::vec2(80.0, 40.0),
    );
    let after = *harness.state().workbench.viewport().navigator();
    assert_eq!(after.kind(), tools::ViewKind::Orthographic);
    assert_ne!(after.camera().yaw, start.camera().yaw, "it turned");
    assert!(after.camera().is_flat(), "still without perspective");
    let height = |h: &Harness<'static, State>| camera(h).ortho_height.unwrap();
    let before = height(&harness);
    harness.event(egui::Event::PointerMoved(viewport_spot(&harness)));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 3.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert!(height(&harness) < before, "zoomed in: shows less");
}

#[test]
fn h_frames_the_active_view_only() {
    let mut harness = four_views();
    click_view(
        &mut harness,
        &view_label(tools::ViewKind::Top),
        egui::PointerButton::Primary,
    );
    let perspective_before = harness.state().workbench.viewport().view_kinds();
    harness.key_press(Key::H);
    harness.run();
    let viewport = harness.state().workbench.viewport();
    assert_eq!(viewport.navigator().pivot(), crate::DEFAULT_FRAME.centre());
    assert_eq!(viewport.view_kinds(), perspective_before);
}

#[test]
fn only_the_view_under_the_mouse_asks_what_is_there() {
    let renderer = TestRenderer {
        surface: Some(SURFACE),
        picks: true,
        ..TestRenderer::default()
    };
    let mut harness = harness_with(Workbench::new(info(), None), renderer);
    harness.key_press(Key::F5);
    harness.run();
    let top = harness
        .get_by_label(&view_label(tools::ViewKind::Top))
        .rect();
    let spot = top.center() - egui::vec2(0.0, 60.0);
    harness.event(egui::Event::PointerMoved(spot));
    harness.run();
    assert!(harness.state().renderer.asks >= 1);
    // Orbiting in the perspective view is unaffected by the top view's
    // answer: the answer belongs to the top view.
    let perspective_pivot = harness.state().workbench.viewport().navigator().pivot();
    assert_ne!(perspective_pivot, SURFACE);
}

// --------------------------------------------------------- undo memory ---

#[test]
fn a_remembered_undo_memory_is_restored() {
    let workbench = Workbench::new(info(), None).with_undo_memory(crate::UndoMemory::Unlimited);
    assert_eq!(workbench.undo_memory(), crate::UndoMemory::Unlimited);
    assert_eq!(
        workbench.document().history_limit(),
        scene::HistoryLimit::Unlimited
    );
}

#[test]
fn the_status_bar_says_once_when_old_steps_start_to_be_forgotten() {
    let mut harness = empty();
    harness
        .state_mut()
        .workbench
        .document_mut()
        .set_history_limit(scene::HistoryLimit::Bytes(1));
    harness.get_by_label("Create group").click();
    harness.run();
    assert!(
        harness.state().workbench.note().is_none(),
        "nothing forgotten yet"
    );
    harness.get_by_label("Create group").click();
    harness.run();
    assert!(
        harness
            .state()
            .workbench
            .note()
            .is_some_and(|n| n.starts_with("Undo memory is full"))
    );
    harness.get_by_label("Create group").click();
    harness.run();
    assert!(harness.state().workbench.note().is_none(), "said only once");
    assert_eq!(harness.state().workbench.document().undo_steps(), 1);
}
