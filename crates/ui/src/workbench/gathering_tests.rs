//! What a big selection needs each frame is gathered once, and again only
//! when something it depends on changes (P13 of the December 2026 review).

use super::tests::{State, harness_for, info};
use super::*;
use crate::transforming::{Axes, GATHERED, Target};
use glam::Vec3;
use scene::{Command, Element, ElementSelection, ObjectId, ObjectKind, Operation, PrimitiveKind};

type H = egui_kittest::Harness<'static, State>;

/// How much was gathered while `run` ran.
fn gathered(run: impl FnOnce()) -> usize {
    let before = GATHERED.get();
    run();
    GATHERED.get() - before
}

/// Two cubes apart, the first one's elements all selected in `mode`, with
/// the Move tool.
fn all_selected(mode: Mode) -> (H, [ObjectId; 2]) {
    let mut workbench = Workbench::new(info(), None);
    let doc = workbench.document_mut();
    let ids = [0.0, 300.0].map(|x| {
        doc.execute(Command::Create(ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let id = doc.selection()[0];
        doc.execute(Command::SetTransforms(vec![(id, at(x))]))
            .unwrap();
        id
    });
    doc.set_selection([ids[0]]);
    select_all(doc, ids[0], mode);
    workbench.mode = mode;
    workbench.tool = Tool::Move;
    let mut harness = harness_for(workbench);
    harness.run();
    (harness, ids)
}

fn at(x: f32) -> scene::Transform {
    scene::Transform {
        position: Vec3::X * x,
        ..Default::default()
    }
}

fn select_all(doc: &mut Document, id: ObjectId, mode: Mode) {
    let Some(kind) = components::kind_for(mode) else {
        return;
    };
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let all = mesh::selection::all(&mesh, mesh.topology(), kind);
    doc.select_elements([(id, ElementSelection::of(all))], "Select", None);
}

/// The gizmo stands and points where a target gathered afresh would.
fn check_gizmo(harness: &H, what: &str) {
    let workbench = &harness.state().workbench;
    let axes = workbench.viewport.options().axes;
    let drawing = &workbench.drawing.summary().drawing;
    let fresh = Target::of(&workbench.document, drawing, workbench.mode, axes);
    let gizmo = workbench.viewport().gizmo();
    assert_eq!(
        gizmo.map(|g| (g.origin, g.axes)),
        fresh.map(|t| (t.pivot, t.axes)),
        "{what}"
    );
}

#[test]
fn nothing_is_gathered_again_while_nothing_changes() {
    for mode in [Mode::Model, Mode::Points, Mode::Edges, Mode::Polygons] {
        let (mut harness, _) = all_selected(mode);
        assert!(harness.state().workbench.viewport().gizmo().is_some());
        let again = gathered(|| {
            for i in 0..5 {
                let at = egui::pos2(600.0 + i as f32 * 9.0, 400.0);
                harness.event(egui::Event::PointerMoved(at));
                harness.step();
            }
        });
        assert_eq!(again, 0, "{mode:?}");
    }
}

#[test]
fn the_gizmo_follows_everything_it_is_placed_by() {
    for mode in [Mode::Model, Mode::Points, Mode::Edges, Mode::Polygons] {
        let (mut harness, [id, other]) = all_selected(mode);
        check_gizmo(&harness, "at first");
        let mut last = harness.state().workbench.viewport().gizmo();
        let mut step = |harness: &mut H, what: &str, change: &dyn Fn(&mut Workbench)| {
            change(&mut harness.state_mut().workbench);
            harness.run();
            check_gizmo(harness, &format!("{mode:?}: {what}"));
            let now = harness.state().workbench.viewport().gizmo();
            assert_ne!(now, last, "{mode:?}: {what} moves it");
            last = now;
        };
        step(&mut harness, "a move", &|w| {
            let moved = Command::SetTransforms(vec![(id, at(50.0))]);
            w.document_mut().execute(moved).unwrap();
        });
        step(&mut harness, "a turn, with the object's axes", &|w| {
            w.viewport.options_mut().axes = Axes::Object;
            let mut turned = at(50.0);
            turned.rotation.x = 0.5;
            let turned = Command::SetTransforms(vec![(id, turned)]);
            w.document_mut().execute(turned).unwrap();
        });
        step(&mut harness, "the world's axes", &|w| {
            w.viewport.options_mut().axes = Axes::World;
        });
        if mode != Mode::Model {
            step(&mut harness, "an edit", &|w| {
                let doc = w.document_mut();
                let mesh = doc.scene().evaluated(id).unwrap().mesh;
                let operation = Operation::MovePoints {
                    points: mesh.vertices().map(|(v, _)| v).collect(),
                    offset: Vec3::Z * 40.0,
                    anchors: None,
                    keep_texture: false,
                };
                doc.execute(Command::Record { id, operation }).unwrap();
            });
            step(&mut harness, "one element", &|w| {
                let mesh = w.document.scene().evaluated(id).unwrap().mesh;
                let one = match mode {
                    Mode::Points => Element::Point(mesh.vertices().next().unwrap().0),
                    Mode::Edges => Element::Edge(mesh.topology().edges().next().unwrap()),
                    _ => Element::Polygon(mesh.faces().next().unwrap().0),
                };
                let one = ElementSelection::of([one]);
                w.document_mut()
                    .select_elements([(id, one)], "Select", None);
            });
        }
        step(&mut harness, "another object selected", &|w| {
            select_all(w.document_mut(), other, mode);
            w.document_mut().set_selection([other]);
        });
        step(&mut harness, "undo", &|w| {
            w.document_mut().undo();
        });
        step(&mut harness, "nothing selected", &|w| {
            w.document_mut().clear_selection();
        });
    }
}

#[test]
fn the_selected_edges_values_follow_the_edges_and_the_selection() {
    let (mut harness, [id, _]) = all_selected(Mode::Edges);
    let values = |harness: &mut H| {
        harness.run();
        let values = harness.state().workbench.attributes.selected_edges;
        let crease = values.unwrap().crease;
        (crease.edges, crease.value, crease.mixed)
    };
    assert_eq!(values(&mut harness), (12, 0.0, false));
    harness.state_mut().workbench.run_creases(1.0);
    assert_eq!(values(&mut harness), (12, 1.0, false));
    // Four of them back to none.
    let shape = harness.state().workbench.document.scene().evaluated(id);
    let four: Vec<_> = shape.unwrap().mesh.topology().edges().take(4).collect();
    let some = |w: &mut Workbench, n: usize| {
        let some = four[..n].iter().map(|e| Element::Edge(*e));
        let some = ElementSelection::of(some);
        w.document_mut()
            .select_elements([(id, some)], "Select", None);
    };
    some(&mut harness.state_mut().workbench, 4);
    harness.state_mut().workbench.run_creases(0.0);
    assert_eq!(values(&mut harness), (4, 0.0, false));
    select_all(
        harness.state_mut().workbench.document_mut(),
        id,
        Mode::Edges,
    );
    let all = values(&mut harness);
    assert_eq!((all.0, all.2), (12, true));
    some(&mut harness.state_mut().workbench, 1);
    assert_eq!(values(&mut harness), (1, 0.0, false));
}
