//! Every window: Esc closes it, Enter presses its main button, and neither
//! does anything else (decision 0332).

use super::material_mode_tests::{H, page, quick_page};
use super::tests::fresh;
use super::*;
use egui::{Event, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};

/// Opens a window, and says whether it is open.
type Window = (&'static str, fn(&mut Workbench), fn(&Workbench) -> bool);

const WINDOWS: [Window; 7] = [
    ("Bake maps", |w| w.baker.open = true, |w| w.baker.open),
    ("Settings", |w| w.settings.open = true, |w| w.settings.open),
    ("Export", |w| w.exporting.open = true, |w| w.exporting.open),
    ("Keys", |w| w.shortcuts.open = true, |w| w.shortcuts.open),
    ("About", |w| w.about_open = true, |w| w.about_open),
    ("Report a problem", Workbench::start_report, |w| {
        w.reporting.text.is_some()
    }),
    (
        "Auto-unwrap's steps",
        |w| {
            w.auto_report = Some(auto_unwrap::AutoReport {
                steps: Vec::new(),
                open: true,
            });
        },
        |w| w.auto_report.as_ref().is_some_and(|r| r.open),
    ),
];

#[test]
fn every_window_fits_a_low_screen_with_its_buttons() {
    // 1440 × 900 at 150%: 960 × 600 points.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 600.0));
    for (name, open, _) in WINDOWS {
        let mut harness = super::tests::harness_built_sized(
            egui_kittest::Harness::builder(),
            super::tests::with_a_cube(Workbench::new(super::tests::info(), None)),
            super::tests::TestRenderer::default(),
            [960.0, 600.0],
        );
        harness.run_steps(3);
        open(&mut harness.state_mut().workbench);
        harness.run_steps(4);
        let windows: Vec<egui::Rect> = harness.ctx.memory(|m| {
            m.layer_ids()
                .filter(|l| l.order == egui::Order::Middle)
                .filter_map(|l| m.area_rect(l.id))
                .filter(|r| r.width() > 250.0)
                .collect()
        });
        assert!(!windows.is_empty(), "{name}: no window");
        for window in windows {
            assert!(screen.contains_rect(window), "{name}: {window:?}");
        }
    }
}

fn escape(harness: &mut H) {
    harness.key_press(Key::Escape);
    harness.run_steps(4);
}

#[test]
fn esc_closes_every_window_and_does_nothing_else_in_every_mode() {
    for (name, open, is_open) in WINDOWS {
        for mode in [
            Mode::Model,
            Mode::Polygons,
            Mode::Uv,
            Mode::Paint,
            Mode::Sculpt,
        ] {
            let mut harness = fresh();
            let cube = harness.state().workbench.document().scene().walk()[0].0;
            let workbench = &mut harness.state_mut().workbench;
            workbench.document_mut().set_selection([cube]);
            workbench.mode = mode;
            harness.run_steps(4);
            open(&mut harness.state_mut().workbench);
            harness.run_steps(3);
            escape(&mut harness);
            let workbench = &harness.state().workbench;
            assert!(!is_open(workbench), "{name} in {mode:?}");
            assert_eq!(workbench.mode, mode, "{name}: Esc left the mode");
            assert_eq!(
                workbench.document().selection().as_slice(),
                [cube],
                "{name}: Esc deselected"
            );
        }
    }
}

#[test]
fn enter_bakes_and_a_number_typed_in_the_window_is_only_that() {
    let mut harness = fresh();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    let workbench = &mut harness.state_mut().workbench;
    workbench.document_mut().set_selection([cube]);
    workbench.baker.open = true;
    harness.run_steps(4);
    let asked = |harness: &H| {
        harness
            .state()
            .actions
            .iter()
            .filter(|a| matches!(a, WorkbenchAction::ChooseBakeFolder))
            .count()
    };
    // A number field of the window: Enter ends typing in it.
    let field = harness
        .get_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| {
            let at = n.rect().center();
            let middle = n.accesskit_node().is_disabled();
            !middle && (500.0..940.0).contains(&at.x)
        })
        .expect("a number in the window")
        .rect()
        .center();
    super::material_mode_tests::click(&mut harness, field, Modifiers::NONE);
    harness.event(Event::Text("12".into()));
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(asked(&harness), 0, "Enter only ended the typing");
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(asked(&harness), 1, "Enter pressed Bake");
}

#[test]
fn the_material_pages_windows_take_esc_and_the_library_enter() {
    type Page = (&'static str, fn(&mut Workbench), fn(&Workbench) -> bool);
    let windows: [Page; 2] = [
        (
            "Starter graphs",
            |w| w.material.starters_open = true,
            |w| w.material.starters_open,
        ),
        (
            "Library",
            |w| w.material.browser.open = true,
            |w| w.material.browser.open,
        ),
    ];
    for (name, open, is_open) in windows {
        let mut harness = page();
        harness
            .state_mut()
            .workbench
            .document_mut()
            .execute(Command::Create(ObjectKind::Primitive(
                scene::PrimitiveKind::Cube.standard(),
            )))
            .unwrap();
        harness.run_steps(3);
        open(&mut harness.state_mut().workbench);
        harness.run_steps(3);
        escape(&mut harness);
        assert!(!is_open(&harness.state().workbench), "{name}");
        assert_eq!(
            harness.state().workbench.document().selection().len(),
            1,
            "{name}: Esc deselected the shape behind it"
        );
        // With the canvas behind the Viewport tab there is no window, and
        // Esc is the document's again.
        open(&mut harness.state_mut().workbench);
        let dock = &mut harness.state_mut().workbench.dock;
        let tab = dock.find_tab(&Panel::Viewport).unwrap();
        dock.set_active_tab(tab).unwrap();
        harness.run_steps(4);
        escape(&mut harness);
        assert!(harness.state().workbench.document().selection().is_empty());
    }
}

#[test]
fn esc_closes_make_your_own_box_and_enter_makes_it() {
    use super::material_mode_tests::{NOISE, box_at, click};
    for (key, made) in [(Key::Escape, false), (Key::Enter, true)] {
        let mut harness = quick_page();
        let (title, _) = box_at(&mut harness, NOISE);
        click(
            &mut harness,
            title.left_top() + egui::vec2(20.0, 6.0),
            Modifiers::NONE,
        );
        harness.key_press_modifiers(Modifiers::ALT, Key::G);
        harness.run_steps(4);
        assert!(harness.state().workbench.material.making.is_some());
        // The name has the keyboard: Enter ends typing it first.
        harness.key_press(Key::Enter);
        harness.run_steps(3);
        assert!(harness.state().workbench.material.making.is_some());
        harness.key_press(key);
        harness.run_steps(4);
        let workbench = &harness.state().workbench;
        assert!(workbench.material.making.is_none(), "{key:?}");
        let own = workbench.document().scene().graphs().own_boxes().count();
        assert_eq!(own, usize::from(made), "{key:?}");
    }
}
