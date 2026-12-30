//! Tests for the tools without a drag (decision 0374): typed equals
//! dragged, the result shown before it is done and let go of without a
//! trace, what is refused and why, and each tool from start to end by keys
//! alone.

use super::modelling_tests::{H, cube, drag, last_operation, note, on_screen, press, shape};
use super::tests::fresh;
use super::*;
use crate::attributes::amounts::{DO_IT, LineAsk};
use crate::palette::Mode;
use crate::transforming::Tool;
use egui::{Event, PointerButton};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use scene::{
    Command, Element, ElementSelection, Mesh, ObjectId, ObjectKind, Operation, PrimitiveKind,
    Transform,
};
use std::sync::Arc;

const NONE: Modifiers = Modifiers::NONE;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn select(harness: &mut H, id: ObjectId, elements: Vec<Element>) {
    let chosen = [(id, ElementSelection::of(elements))];
    bench(harness)
        .document_mut()
        .select_elements(chosen, "Select", None);
    harness.run();
}

/// The cube selected in `mode`, with `elements` of it, and `tool` taken.
fn with(mode: Mode, tool: Tool, elements: impl Fn(&Mesh) -> Vec<Element>) -> H {
    with_shape(
        PrimitiveKind::Cube,
        Transform::default(),
        mode,
        tool,
        elements,
    )
}

/// The same with another shape, somewhere else.
fn with_shape(
    kind: PrimitiveKind,
    transform: Transform,
    mode: Mode,
    tool: Tool,
    elements: impl Fn(&Mesh) -> Vec<Element>,
) -> H {
    let mut harness = fresh();
    let cube = cube(&harness);
    let bench = bench(&mut harness);
    let doc = bench.document_mut();
    doc.execute(Command::Delete(vec![cube])).unwrap();
    let object = ObjectKind::Primitive(kind.standard());
    doc.execute(Command::Create(object)).unwrap();
    let id = doc.selection()[0];
    if transform != Transform::default() {
        let place = Command::SetTransforms(vec![(id, transform)]);
        doc.execute(place).unwrap();
    }
    bench.mode = mode;
    harness.run();
    let chosen = elements(&shape(&harness));
    assert!(!chosen.is_empty());
    select(&mut harness, id, chosen);
    self::bench(&mut harness).set_tool(tool);
    harness.run();
    harness
}

fn top(mesh: &Mesh) -> Vec<Element> {
    vec![Element::Polygon(super::modelling_tests::top_face(mesh))]
}

/// Some polygons beside each other, looking different ways.
fn patch(mesh: &Mesh) -> Vec<Element> {
    let first = super::modelling_tests::top_face(mesh);
    let mut faces = mesh.topology().face_neighbours(first);
    faces.push(first);
    faces.into_iter().map(Element::Polygon).collect()
}

fn some_edges(mesh: &Mesh) -> Vec<Element> {
    let edges = mesh
        .topology()
        .face_edges(super::modelling_tests::top_face(mesh));
    edges.iter().take(2).map(|e| Element::Edge(*e)).collect()
}

fn border(mesh: &Mesh) -> Vec<Element> {
    let edges = mesh.topology().border_edges();
    edges.into_iter().take(2).map(Element::Edge).collect()
}

fn corner(mesh: &Mesh) -> Vec<Element> {
    mesh.vertices()
        .take(1)
        .map(|(v, _)| Element::Point(v))
        .collect()
}

/// How `id` is drawn now.
fn drawn(harness: &H, id: ObjectId) -> Arc<Mesh> {
    let drawing = &harness.state().workbench.drawing.summary().drawing;
    let item = drawing.items.iter().find(|i| i.id == id).unwrap();
    Arc::clone(&item.drawn)
}

fn same(a: &Mesh, b: &Mesh) -> bool {
    a.vertices().eq(b.vertices()) && a.faces().eq(b.faces())
}

/// Types `text` and presses Enter.
fn type_in(harness: &mut H, text: &str) {
    harness.event(Event::Text(text.into()));
    harness.run();
    press(harness, NONE, Key::Enter);
}

/// The keyboard into the tool's first number, by the command search.
fn to_the_amount(harness: &mut H) {
    press(harness, NONE, Key::Space);
    type_in(harness, "amount");
    harness.run();
}

/// Changes an amount as its field does.
fn set(harness: &mut H, change: impl FnOnce(&mut crate::attributes::amounts::Amounts)) {
    let by = &mut bench(harness).attributes.by_number;
    change(&mut by.amounts);
    by.touched = true;
    harness.run();
    harness.run();
}

/// Drags the tool in use, takes it back, does it by the amount the drag
/// left, and compares: the shape, the edit, the undo step and its name.
fn typed_equals_dragged(mut harness: H, far: f32, what: &str) {
    let id = cube(&harness);
    let was = shape(&harness);
    let steps = bench(&mut harness).document().undo_steps();
    // (A bevel grows away from its edges, which is down here.)
    let bevel = bench(&mut harness).tool() == Tool::Bevel;
    drag(&mut harness, if bevel { -far } else { far });
    let dragged = (shape(&harness), last_operation(&harness));
    let (label, seen) = {
        let doc = bench(&mut harness).document();
        assert_eq!(doc.undo_steps(), steps + 1, "{what}");
        (doc.undo_label().map(String::from), drawn(&harness, id))
    };
    assert!(!same(&dragged.0, &was), "{what}: the drag did something");
    bench(&mut harness).document_mut().undo().unwrap();
    harness.run();
    assert!(same(&shape(&harness), &was), "{what}");
    // Shown first, and only shown.
    let revision = bench(&mut harness).document().revision();
    set(&mut harness, |_| {});
    assert!(
        same(&drawn(&harness, id), &seen),
        "{what}: shown as it will be"
    );
    assert_eq!(
        bench(&mut harness).document().revision(),
        revision,
        "{what}"
    );
    assert!(same(&shape(&harness), &was), "{what}: nothing done yet");
    press(&mut harness, NONE, Key::Enter);
    harness.run();
    assert_eq!(last_operation(&harness), dragged.1, "{what}: the same edit");
    assert!(same(&shape(&harness), &dragged.0), "{what}: the same shape");
    assert!(same(&drawn(&harness, id), &seen), "{what}: drawn the same");
    let doc = bench(&mut harness).document_mut();
    assert_eq!(doc.undo_steps(), steps + 1, "{what}: one undo step");
    assert_eq!(doc.undo_label(), label.as_deref(), "{what}");
    doc.undo().unwrap();
    harness.run();
    assert!(same(&shape(&harness), &was), "{what}: undone");
}

/// Turned, moved, and stretched unevenly.
fn awkward() -> Transform {
    Transform {
        position: Vec3::new(30.0, -20.0, 10.0),
        rotation: Vec3::new(0.4, 0.6, -0.2),
        scale: Vec3::new(1.5, 0.6, 1.1),
    }
}

type Pick = fn(&Mesh) -> Vec<Element>;

/// Each tool that is dragged anywhere, with what it works on.
const DRAGGED: [(Mode, Tool, Pick); 7] = [
    (Mode::Polygons, Tool::Extrude, top),
    (Mode::Polygons, Tool::Extrude, patch),
    (Mode::Polygons, Tool::Inset, patch),
    (Mode::Edges, Tool::Bevel, some_edges),
    (Mode::Points, Tool::Bevel, corner),
    (Mode::Edges, Tool::Groove, some_edges),
    (Mode::Edges, Tool::Extrude, |m| {
        let sides = m.topology().face_edges(super::modelling_tests::top_face(m));
        sides.iter().map(|e| Element::Edge(*e)).collect()
    }),
];

#[test]
fn typed_equals_dragged_for_every_tool() {
    for (mode, tool, pick) in DRAGGED {
        let harness = with(mode, tool, pick);
        typed_equals_dragged(harness, 60.0, &format!("{tool:?} in {mode:?}"));
    }
}

#[test]
fn typed_equals_dragged_on_awkward_shapes() {
    for kind in [PrimitiveKind::Sphere, PrimitiveKind::Cylinder] {
        for (mode, tool, pick) in DRAGGED {
            let harness = with_shape(kind, awkward(), mode, tool, pick);
            typed_equals_dragged(harness, 25.0, &format!("{tool:?} on {kind:?}"));
        }
    }
    // A strip from an open border.
    let plane = PrimitiveKind::Plane;
    let harness = with_shape(plane, awkward(), Mode::Edges, Tool::Extrude, border);
    typed_equals_dragged(harness, 40.0, "a strip");
}

#[test]
fn typed_equals_dragged_with_symmetry_and_live_modifiers() {
    for (mode, tool, pick) in DRAGGED {
        let mut harness = with(mode, tool, pick);
        let id = cube(&harness);
        bench(&mut harness).toggle_symmetry();
        let bevel = crate::modifiers::command(
            bench(&mut harness).document(),
            crate::commands::CommandId::Subdivide,
        );
        bench(&mut harness)
            .document_mut()
            .execute(bevel.unwrap())
            .unwrap();
        harness.run();
        assert!(drawn(&harness, id).face_count() > shape(&harness).face_count());
        typed_equals_dragged(harness, 60.0, &format!("{tool:?} mirrored, subdivided"));
    }
}

#[test]
fn a_bent_extrude_by_number_is_the_dragged_one() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    let bend = |harness: &mut H| {
        let bend = &mut bench(harness).attributes.bend;
        (bend.angle, bend.radius) = (90.0, 20.0);
    };
    bend(&mut harness);
    drag(&mut harness, 60.0);
    let dragged = last_operation(&harness);
    assert!(matches!(dragged, Some(Operation::ExtrudeBent { .. })));
    bench(&mut harness).document_mut().undo().unwrap();
    harness.run();
    bend(&mut harness);
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(last_operation(&harness), dragged);
    // As after a drag, the next one starts straight.
    assert_eq!(bench(&mut harness).attributes.bend.angle, 0.0);
}

#[test]
fn several_objects_go_by_one_number() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    let first = cube(&harness);
    let doc = bench(&mut harness).document_mut();
    let sphere = ObjectKind::Primitive(PrimitiveKind::Sphere.standard());
    doc.execute(Command::Create(sphere)).unwrap();
    let second = doc.selection()[0];
    doc.set_selection([first, second]);
    let faces: Vec<_> = [first, second]
        .map(|id| {
            (
                id,
                ElementSelection::of(top(&doc.scene().evaluated(id).unwrap().mesh)),
            )
        })
        .into();
    doc.select_elements(faces, "Select", None);
    harness.run();
    let steps = bench(&mut harness).document().undo_steps();
    press(&mut harness, NONE, Key::Enter);
    let doc = bench(&mut harness).document_mut();
    assert_eq!(doc.undo_steps(), steps + 1);
    assert_eq!(doc.undo_label(), Some("Extrude 2 polygons"));
    doc.undo().unwrap();
    for id in [first, second] {
        assert!(doc.scene().object(id).unwrap().stack.is_empty());
    }
}

// By keys alone, from an empty hand to the finished edit.

/// Everything by keys: the cube chosen, `mode`'s key, all of it selected,
/// the tool's key.
fn by_keys(mode: Key, tool: Key) -> H {
    let mut harness = fresh();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    press(&mut harness, NONE, mode);
    press(&mut harness, Modifiers::COMMAND, Key::A);
    press(&mut harness, NONE, tool);
    harness
}

#[test]
fn each_tool_changes_the_shape_by_keys_alone() {
    for (mode, tool, key) in [
        (Key::Num3, Tool::Extrude, Key::D),
        (Key::Num3, Tool::Inset, Key::I),
        (Key::Num2, Tool::Bevel, Key::V),
        (Key::Num1, Tool::Bevel, Key::V),
        (Key::Num2, Tool::Groove, Key::G),
        (Key::Num2, Tool::LoopCut, Key::F),
        (Key::Num1, Tool::LoopCut, Key::F),
        (Key::Num3, Tool::LoopCut, Key::F),
        (Key::Num2, Tool::Slit, Key::X),
    ] {
        let key = match tool {
            Tool::Groove => {
                let info = crate::commands::CommandId::Groove.info();
                info.shortcut.unwrap().logical_key
            }
            _ => key,
        };
        let mut harness = by_keys(mode, key);
        assert_eq!(bench(&mut harness).tool(), tool);
        // Every polygon on its own: all of them together have no border.
        bench(&mut harness).attributes.grouping = scene::Grouping::Separate;
        let was = shape(&harness);
        press(&mut harness, NONE, Key::Enter);
        harness.run();
        let now = shape(&harness);
        assert!(!same(&was, &now), "{tool:?}: {}", note(&harness));
        let said = note(&harness);
        assert!(
            said.contains("Ctrl"),
            "{tool:?} says how to go back: {said}"
        );
        press(&mut harness, Modifiers::COMMAND, Key::Z);
        assert!(same(&was, &shape(&harness)), "{tool:?}: one step back");
        assert_eq!(bench(&mut harness).tool(), tool, "still in hand");
    }
}

#[test]
fn an_amount_is_typed_seen_and_done_without_a_mouse() {
    let mut harness = by_keys(Key::Num3, Key::D);
    let id = cube(&harness);
    let chosen = top(&shape(&harness));
    select(&mut harness, id, chosen);
    let revision = bench(&mut harness).document().revision();
    to_the_amount(&mut harness);
    assert!(
        harness.ctx.text_edit_focused(),
        "the keyboard is in the field"
    );
    // The first Enter takes the number: it shows.
    type_in(&mut harness, "0.2");
    harness.run();
    assert_eq!(
        bench(&mut harness).attributes.by_number.amounts.extrude,
        20.0
    );
    let height = |mesh: &Mesh| mesh.bounds().unwrap().max.z;
    assert_eq!(height(&drawn(&harness, id)), 120.0);
    assert_eq!(height(&shape(&harness)), 100.0);
    assert_eq!(bench(&mut harness).document().revision(), revision);
    let said = note(&harness);
    assert!(
        said.starts_with("Extrude 1 polygon: 0.2 m. Shown, not done yet"),
        "{said}"
    );
    assert!(
        harness
            .query_by_label(crate::attributes::amounts::NOT_DONE_YET)
            .is_some()
    );
    // The second does it.
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(height(&shape(&harness)), 120.0);
    let said = note(&harness);
    assert!(
        said.starts_with("Extrude 1 polygon: 0.2 m. Its numbers"),
        "{said}"
    );
    // The result's numbers are there, as after a drag, and are the tool's.
    assert!(
        harness
            .query_by_label_contains("Last edit: Extrude")
            .is_some()
    );
    to_the_amount(&mut harness);
    type_in(&mut harness, "0.35");
    harness.run();
    assert_eq!(height(&shape(&harness)), 135.0);
    assert_eq!(
        bench(&mut harness).attributes.by_number.amounts.extrude,
        35.0
    );
    // Enter in one of its numbers only takes the number: Esc lets go of the
    // field first. Then once more, by the same.
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(height(&shape(&harness)), 135.0);
    press(&mut harness, NONE, Key::Escape);
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(height(&shape(&harness)), 170.0);
}

#[test]
fn lengths_can_be_typed_with_their_unit() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    to_the_amount(&mut harness);
    type_in(&mut harness, "25 cm");
    assert_eq!(
        bench(&mut harness).attributes.by_number.amounts.extrude,
        25.0
    );
}

#[test]
fn esc_lets_go_without_a_trace() {
    let mut harness = with(Mode::Polygons, Tool::Inset, top);
    let id = cube(&harness);
    let was = drawn(&harness, id);
    let doc = bench(&mut harness).document();
    let before = (doc.revision(), doc.undo_steps(), doc.elements(id).cloned());
    set(&mut harness, |a| a.inset = 12.0);
    assert!(!same(&drawn(&harness, id), &was));
    press(&mut harness, NONE, Key::Escape);
    harness.run();
    assert!(same(&drawn(&harness, id), &was));
    let doc = bench(&mut harness).document();
    let after = (doc.revision(), doc.undo_steps(), doc.elements(id).cloned());
    assert_eq!(before, after);
    assert!(note(&harness).contains("Nothing was changed"));
    // The number is what it was, and the tool still in hand.
    assert_eq!(bench(&mut harness).attributes.by_number.amounts.inset, 5.0);
    assert_eq!(bench(&mut harness).tool(), Tool::Inset);
    // Only the next Esc deselects.
    press(&mut harness, NONE, Key::Escape);
    let doc = bench(&mut harness).document();
    assert!(doc.elements(id).is_none_or(|e| e.polygons().count() == 0));
}

#[test]
fn undo_lets_go_first_and_takes_nothing_else_back() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    let steps = bench(&mut harness).document().undo_steps();
    set(&mut harness, |a| a.extrude = 40.0);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(bench(&mut harness).document().undo_steps(), steps);
    assert!(!bench(&mut harness).shows_a_result());
    assert!(note(&harness).contains("Nothing was changed"));
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(bench(&mut harness).document().undo_steps(), steps - 1);
}

#[test]
fn choosing_something_else_lets_go() {
    let start = || {
        let mut harness = with(Mode::Polygons, Tool::Extrude, top);
        set(&mut harness, |a| a.extrude = 40.0);
        assert!(bench(&mut harness).shows_a_result());
        harness
    };
    let gone = |harness: &mut H, what: &str| {
        harness.run();
        harness.run();
        assert!(!bench(harness).shows_a_result(), "{what}");
        assert!(
            same(&drawn(harness, cube(harness)), &shape(harness)),
            "{what}"
        );
        assert_eq!(shape(harness).face_count(), 6, "{what}: nothing was done");
    };
    let mut harness = start();
    press(&mut harness, NONE, Key::I);
    gone(&mut harness, "another tool");
    let mut harness = start();
    press(&mut harness, NONE, Key::Num2);
    gone(&mut harness, "another mode");
    let mut harness = start();
    press(&mut harness, Modifiers::COMMAND, Key::I);
    gone(&mut harness, "another selection");
    // The number typed stays, for what is chosen now.
    assert_eq!(
        bench(&mut harness).attributes.by_number.amounts.extrude,
        40.0
    );
    // A drag is the drag's own: one step, as far as it goes.
    let mut harness = start();
    let steps = bench(&mut harness).document().undo_steps();
    drag(&mut harness, 60.0);
    assert!(!bench(&mut harness).shows_a_result());
    assert_eq!(bench(&mut harness).document().undo_steps(), steps + 1);
    assert_eq!(shape(&harness).face_count(), 10);
}

#[test]
fn what_is_shown_follows_the_other_settings_and_the_scene() {
    let mut harness = with(Mode::Edges, Tool::Bevel, some_edges);
    let id = cube(&harness);
    set(&mut harness, |a| a.bevel = 10.0);
    let flat = drawn(&harness, id).face_count();
    bench(&mut harness).attributes.bevel.segments = 4;
    harness.run();
    harness.run();
    assert!(drawn(&harness, id).face_count() > flat, "its rows");
    // The shape changed under it: made anew on the shape as it is.
    let wide = mesh::CubeParams {
        size: [300.0, 100.0, 100.0].into(),
        ..Default::default()
    };
    let command = Command::SetPrimitive {
        ids: vec![id],
        primitive: scene::Primitive::Cube(wide),
    };
    bench(&mut harness).document_mut().execute(command).unwrap();
    harness.run();
    harness.run();
    assert!(bench(&mut harness).shows_a_result());
    let bounds = drawn(&harness, id).bounds().unwrap();
    assert_eq!(bounds.max.x - bounds.min.x, 300.0);
}

#[test]
fn the_selection_is_marked_where_it_would_be() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    let highest = |harness: &mut H| {
        let overlay = bench(harness).components.overlay();
        let marked = overlay.tints.iter().flat_map(|(corners, _)| corners);
        marked.map(|p| p.z).fold(f32::MIN, f32::max)
    };
    assert_eq!(highest(&mut harness), 100.0);
    set(&mut harness, |a| a.extrude = 40.0);
    assert_eq!(highest(&mut harness), 140.0);
    press(&mut harness, NONE, Key::Escape);
    harness.run();
    assert_eq!(highest(&mut harness), 100.0);
}

#[test]
fn a_copy_and_a_cutter_show_it_too() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    let id = cube(&harness);
    let doc = bench(&mut harness).document_mut();
    let elements = doc.elements(id).cloned().unwrap();
    doc.execute(Command::Duplicate {
        ids: vec![id],
        instances: true,
    })
    .unwrap();
    let copy = doc.selection()[0];
    doc.set_selection([id]);
    doc.select_elements([(id, elements)], "Select", None);
    harness.run();
    set(&mut harness, |a| a.extrude = 40.0);
    assert_eq!(drawn(&harness, copy).face_count(), 10);
    press(&mut harness, NONE, Key::Escape);
    harness.run();
    assert_eq!(drawn(&harness, copy).face_count(), 6);
}

// What can't be done says why.

#[test]
fn numbers_that_cannot_be_are_refused_with_the_reason() {
    for (mode, tool, pick, typed, why) in [
        (
            Mode::Polygons,
            Tool::Inset,
            top as Pick,
            "-3",
            "An inset only goes inward: its distance can't be below 0. It is still 0.05 m.",
        ),
        (
            Mode::Edges,
            Tool::Bevel,
            some_edges,
            "-3",
            "A bevel's width can't be below 0. It is still 0.02 m.",
        ),
        (
            Mode::Polygons,
            Tool::Extrude,
            top,
            "20 km",
            "The most a tool can go is 10000 m. It is still 0.1 m.",
        ),
        (
            Mode::Edges,
            Tool::LoopCut,
            some_edges,
            "140",
            "A cut sits between 0% and 100% of the edge. It is still 50%.",
        ),
        (
            Mode::Edges,
            Tool::Groove,
            some_edges,
            "deep",
            "\"deep\" isn't a length: it is still -0.01 m.",
        ),
    ] {
        let mut harness = with(mode, tool, pick);
        let revision = bench(&mut harness).document().revision();
        to_the_amount(&mut harness);
        type_in(&mut harness, typed);
        assert!(
            note(&harness).starts_with(why),
            "{tool:?}: {}",
            note(&harness)
        );
        assert!(!bench(&mut harness).shows_a_result(), "{tool:?}");
        assert_eq!(bench(&mut harness).document().revision(), revision);
    }
    // Nothing goes nowhere.
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    to_the_amount(&mut harness);
    type_in(&mut harness, "0");
    assert!(note(&harness).contains("at 0 nothing changes"));
}

#[test]
fn with_nothing_to_work_on_enter_says_what_to_select() {
    for (mode, tool, says) in [
        (
            Mode::Polygons,
            Tool::Extrude,
            "Extrude: select some polygons first",
        ),
        (
            Mode::Polygons,
            Tool::Inset,
            "Inset: select some polygons first",
        ),
        (Mode::Edges, Tool::Bevel, "Bevel: select some edges first"),
        (Mode::Points, Tool::Bevel, "Bevel: select some points first"),
        (Mode::Edges, Tool::Groove, "Groove: select some edges first"),
        (Mode::Edges, Tool::LoopCut, "Loop cut: select an edge"),
        (Mode::Points, Tool::Weld, "Weld: select two to 64 points"),
        (Mode::Edges, Tool::Bridge, "Bridge: select two open edges"),
        (Mode::Points, Tool::Slit, "Slit: select two or more points"),
        (Mode::Points, Tool::Inset, "Inset works on polygons"),
    ] {
        let mut harness = with(mode, tool, corner);
        let id = cube(&harness);
        select(&mut harness, id, Vec::new());
        let revision = bench(&mut harness).document().revision();
        press(&mut harness, NONE, Key::Enter);
        assert!(
            note(&harness).starts_with(says),
            "{tool:?}: {}",
            note(&harness)
        );
        assert_eq!(bench(&mut harness).document().revision(), revision);
    }
}

#[test]
fn enter_is_only_the_tools_in_the_element_modes() {
    let mut harness = fresh();
    let id = cube(&harness);
    bench(&mut harness).document_mut().set_selection([id]);
    let revision = bench(&mut harness).document().revision();
    press(&mut harness, NONE, Key::Enter);
    press(&mut harness, NONE, Key::Num3);
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(bench(&mut harness).document().revision(), revision);
}

// The tools that need a place.

#[test]
fn a_loop_cut_by_number_is_the_clicked_one() {
    let mut harness = with(Mode::Edges, Tool::LoopCut, some_edges);
    let id = cube(&harness);
    let at = on_screen(&harness, Vec3::new(50.0, -20.0, 100.0));
    harness.event(Event::PointerMoved(at));
    harness.run();
    for pressed in [true, false] {
        super::modelling_tests::button(&mut harness, at, pressed, PointerButton::Primary, NONE);
    }
    let Some(Operation::LoopCut { edge, position, .. }) = last_operation(&harness) else {
        panic!("not cut")
    };
    let (clicked, op, said) = (shape(&harness), last_operation(&harness), note(&harness));
    assert_eq!(
        bench(&mut harness).attributes.by_number.amounts.position,
        position
    );
    bench(&mut harness).document_mut().undo().unwrap();
    harness.event(Event::PointerMoved(egui::pos2(2.0, 2.0)));
    harness.run();
    select(&mut harness, id, vec![Element::Edge(edge)]);
    set(&mut harness, |_| {});
    assert!(same(&drawn(&harness, id), &clicked), "shown");
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(last_operation(&harness), op);
    assert!(same(&shape(&harness), &clicked));
    assert_eq!(note(&harness), said, "said as after a click");
}

#[test]
fn which_loop_is_cut_is_chosen_among_the_selected_edges() {
    // A polygon's sides lie on two loops.
    let mut harness = with(Mode::Polygons, Tool::LoopCut, top);
    let id = cube(&harness);
    let by = &bench(&mut harness).attributes.by_number;
    assert_eq!(by.loops, 2);
    assert!(harness.query_all_by_label("Which loop").count() >= 1);
    let mut cuts = Vec::new();
    for across in [1, 2] {
        set(&mut harness, |a| a.across = across);
        cuts.push(drawn(&harness, id));
    }
    assert!(!same(&cuts[0], &cuts[1]), "another way");
    press(&mut harness, NONE, Key::Enter);
    assert!(same(&shape(&harness), &cuts[1]));
    // A whole ring of edges is one loop: nothing to choose.
    let harness = with(Mode::Edges, Tool::LoopCut, |mesh| {
        let upright = |e: &scene::EdgeKey| {
            let (a, b) = e.ends();
            (mesh.position(a).unwrap().z - mesh.position(b).unwrap().z).abs() > 1.0
        };
        let edges = mesh.edges().iter().copied().filter(upright);
        edges.map(Element::Edge).collect()
    });
    assert_eq!(harness.state().workbench.attributes.by_number.loops, 1);
}

#[test]
fn all_of_a_heavy_shape_selected_is_looked_through_quickly() {
    let cube = mesh::CubeParams {
        segments: [120; 3],
        ..Default::default()
    };
    let mesh = scene::Primitive::Cube(cube).mesh();
    mesh.topology();
    let all = mesh.faces().map(|(f, _)| Element::Polygon(f));
    let all = ElementSelection::of(all.collect::<Vec<_>>());
    let start = std::time::Instant::now();
    let loops = super::loop_cut::loops_across(&mesh, &all, Mode::Polygons);
    assert_eq!(loops.len(), 100, "no more than can be chosen among");
    // (A tenth of this, unoptimised; without a limit it was many times it.)
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

#[test]
fn a_weld_by_number_melts_into_the_point_chosen() {
    let points = |mesh: &Mesh| -> Vec<Element> {
        let top = mesh.vertices().filter(|(_, p)| p.z > 99.0);
        top.take(3).map(|(v, _)| Element::Point(v)).collect()
    };
    let mut harness = with(Mode::Points, Tool::Weld, points);
    let id = cube(&harness);
    let targets = bench(&mut harness).attributes.by_number.targets.clone();
    assert_eq!(targets.len(), 3);
    set(&mut harness, |a| a.onto = 2);
    let ring = bench(&mut harness).viewport().tool_path().unwrap().cursor;
    assert_eq!(ring, Some(targets[1]), "the point is ringed");
    let shown = drawn(&harness, id);
    press(&mut harness, NONE, Key::Enter);
    let mesh = shape(&harness);
    assert!(same(&mesh, &shown));
    assert_eq!(mesh.vertex_count(), 6);
    assert!(mesh.vertices().any(|(_, p)| p == targets[1]));
    assert!(
        !mesh
            .vertices()
            .any(|(_, p)| p == targets[0] || p == targets[2])
    );
    // As the drag of a selected point on to another does.
    let Some(Operation::Weld { points, target, .. }) = last_operation(&harness) else {
        panic!("not a weld")
    };
    assert_eq!((points.len(), target.is_some()), (2, true));
    // Too many to tell apart by number.
    let sphere = PrimitiveKind::Sphere;
    let all = |m: &Mesh| m.vertices().map(|(v, _)| Element::Point(v)).collect();
    let mut harness = with_shape(sphere, Transform::default(), Mode::Points, Tool::Weld, all);
    press(&mut harness, NONE, Key::Enter);
    let said = note(&harness);
    assert!(said.starts_with("Weld: select two to 64 points"), "{said}");
}

#[test]
fn two_selected_edges_are_bridged_as_a_drag_does() {
    // A cube without its front and back: two open borders.
    let open = |mesh: &mut Mesh| {
        let faces: Vec<_> = mesh.faces().map(|(f, _)| f).collect();
        faces
            .into_iter()
            .filter(|f| mesh.face_normal(*f).y.abs() > 0.9)
            .collect::<Vec<_>>()
    };
    let mut harness = with(Mode::Polygons, Tool::Select, |mesh| {
        open(&mut mesh.clone())
            .into_iter()
            .map(Element::Polygon)
            .collect()
    });
    let id = cube(&harness);
    press(&mut harness, NONE, Key::Delete);
    assert_eq!(shape(&harness).face_count(), 4);
    let edges: Vec<Element> = shape(&harness)
        .topology()
        .border_edges()
        .into_iter()
        .map(Element::Edge)
        .collect();
    bench(&mut harness).mode = Mode::Edges;
    select(&mut harness, id, edges);
    bench(&mut harness).set_tool(Tool::Bridge);
    harness.run();
    press(&mut harness, NONE, Key::Enter);
    assert!(matches!(
        last_operation(&harness),
        Some(Operation::Bridge { .. })
    ));
    assert!(shape(&harness).face_count() > 4);
    assert_eq!(bench(&mut harness).tool(), Tool::Bridge, "still in hand");
}

/// Asks for `ask` as the Tool section's buttons and fields do.
fn ask(harness: &mut H, ask: LineAsk) {
    bench(harness).attributes.by_number.line_ask = Some(ask);
    harness.run();
    harness.run();
}

#[test]
fn a_slit_by_number_is_the_clicked_one() {
    let mut harness = with(Mode::Edges, Tool::Slit, some_edges);
    let steps = bench(&mut harness).document().undo_steps();
    for x in [-75.0, 40.0] {
        let at = on_screen(&harness, Vec3::new(x, -50.0, 50.0));
        harness.event(Event::PointerMoved(at));
        harness.run();
        for pressed in [true, false] {
            super::modelling_tests::button(&mut harness, at, pressed, PointerButton::Primary, NONE);
        }
    }
    let points = bench(&mut harness).attributes.by_number.line.points.clone();
    assert_eq!(points.len(), 2, "clicked points show in the panel");
    press(&mut harness, NONE, Key::Enter);
    let (clicked, op) = (shape(&harness), last_operation(&harness));
    assert!(clicked.face_count() > 6);
    bench(&mut harness).document_mut().undo().unwrap();
    harness.run();
    for (n, place) in points.iter().enumerate() {
        ask(&mut harness, LineAsk::Add(n.saturating_sub(1)));
        ask(&mut harness, LineAsk::Move(n, *place));
    }
    assert!(same(&shape(&harness), &clicked), "cut as the line grows");
    press(&mut harness, NONE, Key::Enter);
    assert_eq!(last_operation(&harness), op);
    assert_eq!(bench(&mut harness).document().undo_steps(), steps + 1);
    assert!(note(&harness).starts_with("Slit finished"));
}

#[test]
fn a_slit_goes_along_what_is_selected_and_esc_takes_it_back() {
    let ends = |mesh: &Mesh| -> Vec<Element> {
        // Two edges across the top from each other.
        let edges = mesh
            .topology()
            .face_edges(super::modelling_tests::top_face(mesh));
        [edges[0], edges[2]].map(Element::Edge).into()
    };
    let mut harness = with(Mode::Edges, Tool::Slit, ends);
    ask(&mut harness, LineAsk::AlongTheSelection);
    assert_eq!(
        bench(&mut harness).attributes.by_number.line.points.len(),
        2
    );
    assert!(shape(&harness).face_count() > 6, "{}", note(&harness));
    // A third point, typed, and taken out again.
    ask(&mut harness, LineAsk::Add(0));
    assert_eq!(bench(&mut harness).attributes.by_number.point, 2);
    ask(&mut harness, LineAsk::TakeOut(1));
    assert_eq!(
        bench(&mut harness).attributes.by_number.line.points.len(),
        2
    );
    press(&mut harness, NONE, Key::Escape);
    assert_eq!(shape(&harness).face_count(), 6);
    // Do it alone does all of it.
    press(&mut harness, NONE, Key::Enter);
    assert!(shape(&harness).face_count() > 6);
    assert!(bench(&mut harness).slit_session.is_none());
}

#[test]
fn a_line_along_a_selection_goes_from_one_end_to_the_other() {
    use super::by_number::{from_end_to_end, next_place};
    let row = [30.0, 0.0, 20.0, 10.0].map(|x| Vec3::new(x, x * 0.1, 0.0));
    let order: Vec<f32> = from_end_to_end(row.into()).iter().map(|p| p.x).collect();
    assert_eq!(order, [30.0, 20.0, 10.0, 0.0]);
    assert!(from_end_to_end(Vec::new()).is_empty());
    assert_eq!(from_end_to_end(vec![Vec3::ONE; 3]), vec![Vec3::ONE; 3]);
    let step = Vec3::X;
    assert_eq!(next_place(&[], 0, step), None);
    assert_eq!(next_place(&[Vec3::ZERO], 0, step), Some(Vec3::X));
    let two = [Vec3::ZERO, Vec3::X * 4.0];
    assert_eq!(next_place(&two, 0, step), Some(Vec3::X * 2.0));
    assert_eq!(next_place(&two, 1, step), Some(Vec3::X * 8.0));
}

#[test]
fn a_curve_is_drawn_by_number() {
    let mut harness = fresh();
    bench(&mut harness).start_drawing_curve();
    harness.run();
    let objects = bench(&mut harness).document().scene().walk().len();
    for at in 0..3 {
        ask(&mut harness, LineAsk::Add(at));
    }
    ask(&mut harness, LineAsk::Move(2, Vec3::new(100.0, 80.0, 30.0)));
    assert_eq!(
        bench(&mut harness).attributes.by_number.line.points.len(),
        3
    );
    press(&mut harness, NONE, Key::Enter);
    let doc = bench(&mut harness).document();
    assert_eq!(doc.scene().walk().len(), objects + 1);
    assert!(note(&harness).starts_with("Curve made with 3 points"));
}

#[test]
fn the_button_does_it_and_says_what_it_is() {
    let mut harness = with(Mode::Polygons, Tool::Extrude, top);
    harness.get_by_label(DO_IT).click();
    harness.run();
    assert_eq!(shape(&harness).bounds().unwrap().max.z, 110.0);
    // Under the last edit, the same for once more.
    harness.get_by_label("Do it again").click();
    harness.run();
    assert_eq!(shape(&harness).bounds().unwrap().max.z, 120.0);
}

#[test]
fn paint_does_not_follow_what_is_only_shown() {
    let (mut harness, id, _) = super::long_work_tests::painted_cube();
    let scene = bench(&mut harness).document().scene();
    let mesh = scene.evaluated(id).unwrap().mesh;
    bench(&mut harness).document_mut().set_selection([id]);
    bench(&mut harness).mode = Mode::Polygons;
    select(&mut harness, id, top(&mesh));
    bench(&mut harness).set_tool(Tool::Extrude);
    harness.run();
    let now = |harness: &mut H| {
        let doc = bench(harness).document();
        let sets = doc.scene().paint().sets();
        let sets: Vec<_> = sets.map(|(_, set)| Arc::clone(set)).collect();
        (doc.revision(), doc.changes_made(), sets)
    };
    let (revision, changes, sets) = now(&mut harness);
    assert!(!sets.is_empty());
    for far in [10.0, 30.0, 50.0] {
        set(&mut harness, |a| a.extrude = far);
        harness.run();
    }
    press(&mut harness, NONE, Key::Escape);
    harness.run();
    let (revision_now, changes_now, sets_now) = now(&mut harness);
    assert_eq!((revision, changes), (revision_now, changes_now));
    assert!(sets.iter().zip(&sets_now).all(|(a, b)| Arc::ptr_eq(a, b)));
    // Done, it follows as after a drag.
    press(&mut harness, NONE, Key::Enter);
    let doc = bench(&mut harness).document();
    assert!(doc.changes_made() > changes, "{}", note(&harness));
}

#[test]
fn what_changes_nothing_is_said_and_not_recorded() {
    // All of a closed shape, together, has no border to inset.
    let mut harness = by_keys(Key::Num3, Key::I);
    let doc = bench(&mut harness).document();
    let (steps, was) = (doc.undo_steps(), shape(&harness));
    set(&mut harness, |a| a.inset = 7.0);
    let said = note(&harness);
    assert!(
        said.ends_with("It changes nothing on what is selected."),
        "{said}"
    );
    press(&mut harness, NONE, Key::Enter);
    let said = note(&harness);
    assert!(
        said.ends_with("It changes nothing on what is selected."),
        "{said}"
    );
    assert_eq!(bench(&mut harness).document().undo_steps(), steps);
    assert!(same(&was, &shape(&harness)));
}
