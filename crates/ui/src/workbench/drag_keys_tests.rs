//! Every shortcut pressed in the middle of every kind of drag and stroke
//! (C9 and C10 of the December 2026 review): nothing may change but by
//! the drag itself, and letting go ends it as if no key had been pressed.

use super::brushing_tests::painting;
use super::modelling_tests::{H, bevel_ready, empty_spot, on_screen, press, ready};
use super::sculpt_tests::sculpting;
use super::uv_brushing_tests::{on_editor, painting_in_the_editor};
use super::*;
use super::{
    box_painting_tests, creases_tests, material_mode_tests, material_shape_tests, uv_brushes_tests,
};
use crate::keyboard::KeyId;
use egui::{Event, Key, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use glam::{Vec2, Vec3};

/// A drag to try the keys in: a window ready for it, and where it goes.
struct Case {
    name: &'static str,
    make: fn() -> H,
    from_to: fn(&H) -> (Pos2, Pos2),
}

fn over_the_cube(harness: &H) -> (Pos2, Pos2) {
    let from = on_screen(harness, Vec3::new(-30.0, -50.0, 40.0));
    (from, on_screen(harness, Vec3::new(30.0, -50.0, 70.0)))
}

fn anywhere(harness: &H) -> (Pos2, Pos2) {
    let from = empty_spot(harness);
    (from, from + egui::vec2(60.0, -60.0))
}

fn with_select_tool(tool: crate::selecting::SelectTool) -> H {
    let mut harness = ready(Key::Q);
    harness.state_mut().workbench.viewport.set_select_tool(tool);
    harness.run();
    harness
}

fn paint_with(change: impl FnOnce(&mut Workbench)) -> H {
    let mut harness = painting();
    change(&mut harness.state_mut().workbench);
    harness.run();
    harness
}

/// A plane's UVs in the UV Edit layout.
fn in_the_uv_editor() -> H {
    let mut harness = uv_brushes_tests::grid();
    let bench = &mut harness.state_mut().workbench;
    bench.switch_layout(LayoutChoice::UvEdit);
    harness.run();
    harness.run();
    harness
}

const CASES: &[Case] = &[
    Case {
        name: "extrude",
        make: || ready(Key::D),
        from_to: anywhere,
    },
    Case {
        name: "inset",
        make: || ready(Key::I),
        from_to: anywhere,
    },
    Case {
        name: "bevel",
        make: || {
            let mut harness = bevel_ready(Key::Num2, |mesh| scene::Element::Edge(mesh.edges()[0]));
            press(&mut harness, Modifiers::NONE, Key::V);
            harness
        },
        from_to: anywhere,
    },
    Case {
        name: "loop cut",
        make: || ready(Key::F),
        from_to: |harness| {
            let from = on_screen(harness, Vec3::new(0.0, -50.0, 100.0));
            (from, from + egui::vec2(30.0, 12.0))
        },
    },
    Case {
        name: "gizmo",
        make: || ready(Key::W),
        from_to: |harness| {
            let from = on_screen(harness, Vec3::new(0.0, 0.0, 100.0));
            (from, from + egui::vec2(50.0, -30.0))
        },
    },
    Case {
        name: "box select",
        make: || with_select_tool(crate::selecting::SelectTool::Box),
        from_to: anywhere,
    },
    Case {
        name: "lasso select",
        make: || with_select_tool(crate::selecting::SelectTool::Lasso),
        from_to: anywhere,
    },
    Case {
        name: "brush select",
        make: || with_select_tool(crate::selecting::SelectTool::Brush),
        from_to: over_the_cube,
    },
    Case {
        name: "paint",
        make: || paint_with(|_| ()),
        from_to: over_the_cube,
    },
    Case {
        name: "erase",
        make: || paint_with(|bench| bench.attributes.brush.brush.kind = paint::BrushKind::Erase),
        from_to: over_the_cube,
    },
    Case {
        name: "smudge",
        make: || paint_with(|bench| bench.attributes.brush.brush.kind = paint::BrushKind::Smudge),
        from_to: over_the_cube,
    },
    Case {
        name: "vertex colours",
        make: || {
            paint_with(|bench| {
                bench.attributes.brush.paint_on = crate::attributes::PaintOn::VertexColours;
            })
        },
        from_to: over_the_cube,
    },
    Case {
        name: "paint in the UV Editor",
        make: painting_in_the_editor,
        from_to: |harness| {
            let from = on_editor(harness, Vec2::new(0.3, 0.3));
            (from, on_editor(harness, Vec2::new(0.6, 0.6)))
        },
    },
    Case {
        name: "sculpt",
        make: sculpting,
        from_to: |harness| {
            let middle = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
            (middle, middle + egui::vec2(40.0, 10.0))
        },
    },
    Case {
        name: "a mask brush",
        make: || {
            let mut harness = sculpting();
            let bench = &mut harness.state_mut().workbench;
            bench.choose_sculpt_brush(sculpt::BrushKind::Mask);
            harness.run();
            harness
        },
        from_to: |harness| {
            let middle = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
            (middle, middle + egui::vec2(40.0, 10.0))
        },
    },
    Case {
        name: "a box mask",
        make: || {
            let mut harness = sculpting();
            let bench = &mut harness.state_mut().workbench;
            bench.choose_sculpt_brush(sculpt::BrushKind::Mask);
            bench.attributes.sculpt.mask_tool = crate::sculpt_masks::MaskTool::Box;
            harness.run();
            harness
        },
        from_to: |harness| {
            let middle = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
            (middle, middle + egui::vec2(40.0, 30.0))
        },
    },
    Case {
        name: "a UV brush",
        make: || {
            let mut harness = in_the_uv_editor();
            let bench = &mut harness.state_mut().workbench;
            bench.start_uv_brush(uv::brush::UvBrushKind::Grab);
            harness.run();
            harness
        },
        from_to: |harness| {
            let from = on_editor(harness, Vec2::new(0.4, 0.4));
            (from, on_editor(harness, Vec2::new(0.55, 0.5)))
        },
    },
    Case {
        name: "a box in the UV Editor",
        make: in_the_uv_editor,
        from_to: |harness| {
            let from = on_editor(harness, Vec2::new(-0.1, -0.1));
            (from, on_editor(harness, Vec2::new(0.4, 0.4)))
        },
    },
    Case {
        name: "boxes on the node canvas",
        make: material_mode_tests::quick_page,
        from_to: |harness| {
            let canvas = harness.state().workbench.material.canvas.last_rect.unwrap();
            let from = canvas.left_bottom() + egui::vec2(30.0, -40.0);
            (from, from + egui::vec2(120.0, -80.0))
        },
    },
    Case {
        name: "a piece on the shape canvas",
        make: || {
            let mut harness = material_shape_tests::canvas_page();
            material_shape_tests::with_square(&mut harness);
            harness
        },
        from_to: |harness| {
            let shape = harness.state().workbench.material.shape.as_ref().unwrap();
            let from = shape
                .view
                .on_screen(shape.area.unwrap(), Vec2::new(0.5, 0.5));
            (from, from + egui::vec2(50.0, 20.0))
        },
    },
    Case {
        name: "a painted box",
        make: box_painting_tests::view_page,
        from_to: |harness| {
            let paint = harness.state().workbench.material.paint.as_ref().unwrap();
            let middle = paint.area.unwrap().center();
            (middle, middle + egui::vec2(50.0, 20.0))
        },
    },
    Case {
        name: "a number in Attributes",
        make: || creases_tests::ready(Key::Num2, 1),
        from_to: |harness| {
            let field = harness
                .get_all_by_label("Crease")
                .max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
                .unwrap();
            let from = field.rect().center();
            (from, from + egui::vec2(40.0, 0.0))
        },
    },
];

/// What a key pressed on the way could have changed, besides the shape.
#[derive(Debug, PartialEq)]
struct Kept {
    mode: Mode,
    tool: Tool,
    undo: usize,
    redo: usize,
    selection: Vec<scene::ObjectId>,
    elements: usize,
    windows: bool,
    actions: usize,
    paint_tool: String,
    note_of_a_window: bool,
}

fn kept(harness: &H) -> Kept {
    let state = harness.state();
    let bench = &state.workbench;
    let document = bench.document();
    let ids = document.selection();
    let selected = ids.iter().filter_map(|id| document.elements(*id));
    Kept {
        mode: bench.mode,
        tool: bench.tool,
        undo: document.undo_steps(),
        redo: document.redo_steps(),
        selection: document.selection(),
        elements: selected.map(mesh::ElementSelection::len).sum(),
        windows: bench.window_open(),
        // (A backup copy may be due by now: no key asked for it.)
        actions: state
            .actions
            .iter()
            .filter(|a| !matches!(a, WorkbenchAction::Autosave { .. }))
            .count(),
        paint_tool: format!(
            "{:?} {:?} {}",
            bench.attributes.brush.tool,
            bench.attributes.brush.brush.kind,
            bench.brushing.selecting
        ),
        note_of_a_window: bench.shape_picker.is_open() || bench.tool_menu.is_open(),
    }
}

fn mouse(harness: &mut H, at: Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

/// Presses and lets go of a key without running to rest (a stroke goes on
/// for as long as the button is held).
fn tap(harness: &mut H, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        harness.event(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
    if modifiers.is_none()
        && let Some(letter) = Some(key.name()).filter(|n| n.len() == 1)
    {
        harness.event(Event::Text(letter.to_lowercase()));
    }
    // The clipboard's keys come as events of their own.
    if modifiers.command && modifiers.shift_only() {
        match key {
            Key::C => harness.event(Event::Copy),
            Key::X => harness.event(Event::Cut),
            Key::V => harness.event(Event::Paste("text".into())),
            _ => {}
        }
    }
    harness.step();
    harness.step();
}

/// Every shortcut the Keys window lists, but for the drag's own.
fn shortcuts(dragging: drag_keys::Dragging) -> Vec<(Modifiers, Key, String)> {
    let mut all: Vec<(Modifiers, Key, String)> = shortcuts::bindings(Default::default())
        .into_iter()
        .filter_map(|b| match b.key {
            KeyId::Key(key) => Some((b.modifiers, key, b.action)),
            _ => None,
        })
        .chain((0..10).map(|n| {
            let key = Key::from_name(&n.to_string()).unwrap();
            (Modifiers::NONE, key, format!("digit {n}"))
        }))
        .filter(|(modifiers, key, _)| !dragging.keeps(*key, *modifiers))
        .collect();
    all.sort_by_key(|(m, k, _)| (format!("{m:?}"), *k));
    all.dedup_by(|a, b| (a.0, a.1) == (b.0, b.1));
    all
}

/// Drags as `case` says, pressing keys on the way with `pressing`. Gives
/// back the window after letting go.
fn dragged(case: &Case, mut pressing: impl FnMut(&mut H)) -> H {
    let mut harness = (case.make)();
    let (from, to) = (case.from_to)(&harness);
    harness.event(Event::PointerMoved(from));
    harness.step();
    harness.step();
    mouse(&mut harness, from, true);
    let half = from + (to - from) * 0.5;
    for part in [0.25, 0.5] {
        harness.event(Event::PointerMoved(from + (to - from) * part));
        harness.step();
        harness.step();
    }
    pressing(&mut harness);
    harness.event(Event::PointerMoved(half + (to - half) * 0.5));
    harness.step();
    harness.event(Event::PointerMoved(to));
    harness.step();
    harness.step();
    mouse(&mut harness, to, false);
    for _ in 0..4 {
        harness.step();
    }
    harness
}

/// The case's drag, once with every key pressed in the middle of it and
/// once with none.
fn every_key_waits_in(case: &Case) {
    let mut pressed = 0;
    let after = dragged(case, |harness| {
        let ctx = harness.ctx.clone();
        let dragging = harness.state().workbench.drag_under_way(&ctx);
        let dragging = dragging.unwrap_or_else(|| panic!("{}: not dragging", case.name));
        let before = kept(harness);
        for (modifiers, key, action) in shortcuts(dragging) {
            tap(harness, modifiers, key);
            pressed += 1;
            let ctx = harness.ctx.clone();
            assert_eq!(
                harness.state().workbench.drag_under_way(&ctx),
                Some(dragging),
                "{}: {action} ended the drag",
                case.name
            );
            assert_eq!(
                kept(harness),
                before,
                "{}: {action} ({modifiers:?} {key:?})",
                case.name
            );
        }
    });
    assert!(pressed > 60, "{pressed} shortcuts tried");
    let plain = dragged(case, |_| ());
    assert_eq!(kept(&after), kept(&plain), "{}", case.name);
    let scene = |harness: &H| harness.state().workbench.document().scene().clone();
    assert!(
        scene(&after) == scene(&plain),
        "{}: the keys changed what the drag made",
        case.name
    );
    // Nothing is left in use, and the keys work again.
    let mut after = after;
    let bench = &after.state().workbench;
    assert!(bench.modelling_session.is_none() && bench.gizmo_session.is_none());
    assert!(!bench.brushing.stroking() && !bench.sculpting.stroking());
    let ctx = after.ctx.clone();
    assert_eq!(after.state().workbench.drag_under_way(&ctx), None);
    let steps = after.state().workbench.document().undo_steps();
    if steps > 0 {
        tap(&mut after, Modifiers::COMMAND, Key::Z);
        let now = after.state().workbench.document().undo_steps();
        assert!(now < steps, "{}: undo works again", case.name);
    }
}

macro_rules! cases {
    ($($test:ident = $name:literal),* $(,)?) => {
        $(#[test]
        fn $test() {
            every_key_waits_in(CASES.iter().find(|c| c.name == $name).unwrap());
        })*

        #[test]
        fn every_case_has_a_test() {
            let named = [$($name),*];
            for case in CASES {
                assert!(named.contains(&case.name), "{}", case.name);
            }
        }
    };
}

cases! {
    keys_wait_while_extruding = "extrude",
    keys_wait_while_insetting = "inset",
    keys_wait_while_bevelling = "bevel",
    keys_wait_while_a_loop_cut_slides = "loop cut",
    keys_wait_while_the_gizmo_is_dragged = "gizmo",
    keys_wait_while_a_box_selects = "box select",
    keys_wait_while_a_lasso_selects = "lasso select",
    keys_wait_while_the_brush_selects = "brush select",
    keys_wait_while_painting = "paint",
    keys_wait_while_erasing = "erase",
    keys_wait_while_smudging = "smudge",
    keys_wait_while_painting_vertex_colours = "vertex colours",
    keys_wait_while_painting_in_the_uv_editor = "paint in the UV Editor",
    keys_wait_while_sculpting = "sculpt",
    keys_wait_while_masking = "a mask brush",
    keys_wait_while_a_box_masks = "a box mask",
    keys_wait_while_a_uv_brush_strokes = "a UV brush",
    keys_wait_while_a_box_selects_uvs = "a box in the UV Editor",
    keys_wait_while_dragging_on_the_node_canvas = "boxes on the node canvas",
    keys_wait_while_a_drawn_piece_moves = "a piece on the shape canvas",
    keys_wait_while_painting_a_box = "a painted box",
    keys_wait_while_a_number_is_dragged = "a number in Attributes",
}
