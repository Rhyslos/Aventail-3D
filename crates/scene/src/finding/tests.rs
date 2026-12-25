//! Tests for edits finding their elements again (decision 0324): a table
//! of first edits, of what is done to them, and of later edits on elements
//! they never touched and on ones they did.

use crate::*;
use glam::Vec3;
use mesh::{Anchors, CubeParams, EdgeKey, Element, ElementKind, FaceId, Mesh, VertexId};
use std::collections::{BTreeMap, BTreeSet};

type Faces = Vec<FaceId>;

fn cube(size: f32, segments: u32) -> ObjectKind {
    ObjectKind::Primitive(Primitive::Cube(CubeParams {
        size: Vec3::splat(size),
        segments: [segments; 3],
    }))
}

fn document(base: ObjectKind) -> (Document, ObjectId) {
    let mut doc = Document::new();
    doc.execute(Command::Create(base)).unwrap();
    let id = doc.selection()[0];
    (doc, id)
}

fn shape(doc: &Document, id: ObjectId) -> Mesh {
    (*doc.scene().evaluated(id).unwrap().mesh).clone()
}

fn missing(doc: &Document, id: ObjectId) -> usize {
    let warnings = doc.scene().evaluated(id).unwrap().warnings;
    warnings.iter().map(|w| w.missing).sum()
}

fn corners(mesh: &Mesh, faces: &[FaceId]) -> Vec<Vec<VertexId>> {
    faces
        .iter()
        .map(|f| mesh.face(*f).unwrap().to_vec())
        .collect()
}

fn on_faces(mesh: &Mesh, faces: &[FaceId]) -> Option<Anchors> {
    Anchors::record(mesh, ElementKind::Polygons, &corners(mesh, faces))
}

fn on_edges(mesh: &Mesh, edges: &[EdgeKey]) -> Option<Anchors> {
    let ends: Vec<_> = edges
        .iter()
        .map(|e| vec![e.ends().0, e.ends().1])
        .collect();
    Anchors::record(mesh, ElementKind::Edges, &ends)
}

fn facing(mesh: &Mesh, way: Vec3) -> Faces {
    mesh.faces()
        .map(|(f, _)| f)
        .filter(|f| mesh.face_normal(*f).dot(way) > 0.99)
        .collect()
}

fn middle(mesh: &Mesh, face: FaceId) -> Vec3 {
    let list = mesh.face(face).unwrap();
    list.iter()
        .map(|v| mesh.position(*v).unwrap())
        .sum::<Vec3>()
        / list.len() as f32
}

fn extrude(mesh: &Mesh, faces: Faces, distance: f32, steps: u32) -> Operation {
    Operation::ExtrudePolygons {
        anchors: on_faces(mesh, &faces),
        faces,
        distance,
        grouping: Grouping::Together,
        shape: ExtrudeShape {
            steps,
            ..Default::default()
        },
        stretch: Vec3::ONE,
    }
}

fn inset(mesh: &Mesh, faces: Faces, distance: f32) -> Operation {
    Operation::InsetPolygons {
        anchors: on_faces(mesh, &faces),
        faces,
        distance,
        grouping: Grouping::Together,
        stretch: Vec3::ONE,
    }
}

fn bevel(mesh: &Mesh, edges: Vec<EdgeKey>, width: f32, segments: u32) -> Operation {
    Operation::BevelEdges {
        anchors: on_edges(mesh, &edges),
        edges,
        shape: BevelShape {
            width,
            segments,
            ..Default::default()
        },
        stretch: Vec3::ONE,
    }
}

fn material(mesh: &Mesh, faces: Faces) -> Operation {
    Operation::SetMaterial {
        anchors: on_faces(mesh, &faces),
        faces,
        slot: 1,
    }
}

/// The edges of `mesh` both of whose ends are where `there` says.
fn edges_where(mesh: &Mesh, there: impl Fn(Vec3) -> bool) -> Vec<EdgeKey> {
    let at = |v| mesh.position(v).unwrap();
    mesh.edges()
        .iter()
        .copied()
        .filter(|e| there(at(e.ends().0)) && there(at(e.ends().1)))
        .collect()
}

/// A first edit, by name, and the same edit with other values.
struct First {
    name: &'static str,
    edit: fn(&Mesh) -> Operation,
    changed: fn(&Mesh) -> Operation,
}

fn top_front(m: &Mesh) -> Vec<EdgeKey> {
    edges_where(m, |p| p.z > 99.9 && p.x > 49.9)
}

fn firsts() -> Vec<First> {
    vec![
        First {
            name: "extrude the top",
            edit: |m| extrude(m, facing(m, Vec3::Z), 50.0, 1),
            changed: |m| extrude(m, facing(m, Vec3::Z), 100.0, 3),
        },
        First {
            name: "extrude one polygon of a side in three rows",
            edit: |m| extrude(m, facing(m, Vec3::X)[..1].to_vec(), 5.0, 3),
            changed: |m| extrude(m, facing(m, Vec3::X)[..1].to_vec(), 5.0, 2),
        },
        First {
            name: "extrude the top along a bend",
            edit: |m| bent(m, 2),
            changed: |m| bent(m, 5),
        },
        First {
            name: "inset the top",
            edit: |m| inset(m, facing(m, Vec3::Z), 10.0),
            changed: |m| inset(m, facing(m, Vec3::Z), -20.0),
        },
        First {
            name: "bevel a top edge",
            edit: |m| bevel(m, top_front(m), 10.0, 2),
            changed: |m| bevel(m, top_front(m), 12.0, 4),
        },
        First {
            name: "delete part of the top",
            edit: |m| delete(m, 1),
            changed: |m| delete(m, 2),
        },
        First {
            name: "loop cut",
            edit: |m| loop_cut(m, 1, 0.5),
            changed: |m| loop_cut(m, 3, 0.4),
        },
        First {
            name: "move the top",
            edit: |m| move_top(m, 30.0),
            changed: |m| move_top(m, 70.0),
        },
    ]
}

fn bent(m: &Mesh, segments: u32) -> Operation {
    let faces = facing(m, Vec3::Z);
    Operation::ExtrudeBent {
        anchors: on_faces(m, &faces),
        faces,
        distance: 20.0,
        grouping: Grouping::Together,
        bend: Bend {
            angle: 45.0,
            radius: 80.0,
            segments,
            ..Default::default()
        },
        stretch: Vec3::ONE,
    }
}

fn delete(m: &Mesh, count: usize) -> Operation {
    let mut faces = facing(m, Vec3::Z);
    faces.truncate(count);
    Operation::DeleteElements {
        points: vec![],
        edges: vec![],
        anchors: on_faces(m, &faces),
        faces,
    }
}

fn loop_cut(m: &Mesh, cuts: u32, position: f32) -> Operation {
    let edge = top_front(m)[0];
    Operation::LoopCut {
        edge,
        cuts,
        position,
        anchors: on_edges(m, &[edge]),
    }
}

fn move_top(m: &Mesh, by: f32) -> Operation {
    let faces = facing(m, Vec3::Z);
    let mut points: Vec<VertexId> = corners(m, &faces).concat();
    points.sort_unstable();
    points.dedup();
    Operation::MovePoints {
        points,
        offset: Vec3::Z * by,
        anchors: on_faces(m, &faces),
        keep_texture: false,
    }
}

/// What is done to the first edit.
const HOWS: [&str; 5] = ["off", "off and on", "deleted", "changed", "moved"];

/// A shape with `first`, then an extrude of the far side, each in a layer
/// of its own.
fn chain(base: ObjectKind, first: &First) -> (Document, ObjectId) {
    let (mut doc, id) = document(base);
    let base = shape(&doc, id);
    let mut record = |make: &dyn Fn(&Mesh) -> Operation, name: &str| {
        let operation = make(&shape(&doc, id));
        doc.execute(Command::Record { id, operation }).unwrap();
        let index = doc.scene().object(id).unwrap().stack.layers().len() - 1;
        doc.execute(Command::ChangeLayer {
            id,
            index,
            change: LayerChange::Rename(name.into()),
        })
        .unwrap();
        doc.execute(Command::AddLayer(vec![id])).unwrap();
    };
    record(&|_| (first.edit)(&base), "first");
    record(
        &|m| {
            let mut side = facing(m, Vec3::NEG_Y);
            side.retain(|f| middle(m, *f).z < 100.0 && middle(m, *f).x < 50.0);
            extrude(m, side, 15.0, 2)
        },
        "second",
    );
    (doc, id)
}

fn alter(doc: &mut Document, id: ObjectId, first: &First, how: &str, base: &Mesh) {
    let edit = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    let on = |enabled| Command::SetEditEnabled { id, edit, enabled };
    match how {
        "off" => doc.execute(on(false)).unwrap(),
        "off and on" => {
            doc.execute(on(false)).unwrap();
            doc.execute(on(true)).unwrap()
        }
        "deleted" => doc.execute(Command::DeleteEdit { id, edit }).unwrap(),
        "changed" => doc
            .execute(Command::ReplaceOperation {
                id,
                layer: 0,
                index: 0,
                operation: (first.changed)(base),
            })
            .unwrap(),
        _ => doc
            .execute(Command::ChangeLayer {
                id,
                index: 0,
                change: LayerChange::Move { up: true },
            })
            .unwrap(),
    };
}

/// An element by its corners' places, rounded: the same key before and
/// after means the same element, untouched.
type Key = Vec<[i64; 3]>;

fn key(mesh: &Mesh, points: &[VertexId]) -> Key {
    let mut out: Key = points
        .iter()
        .map(|v| {
            let p = mesh.position(*v).unwrap() * 100.0;
            p.to_array().map(|x| x.round() as i64)
        })
        .collect();
    out.sort_unstable();
    out
}

/// Every point, edge and polygon of `mesh`, by its key and with its points;
/// those on one spot with another are left out.
fn everything(mesh: &Mesh) -> Vec<(ElementKind, BTreeMap<Key, (Element, Vec<VertexId>)>)> {
    let list = |all: Vec<(Element, Vec<VertexId>)>| {
        let mut out = BTreeMap::new();
        let mut twice = BTreeSet::new();
        for (element, points) in all {
            let key = key(mesh, &points);
            if out.insert(key.clone(), (element, points)).is_some() {
                twice.insert(key);
            }
        }
        out.retain(|k, _| !twice.contains(k));
        out
    };
    vec![
        (
            ElementKind::Points,
            list(
                mesh.vertices()
                    .map(|(v, _)| (Element::Point(v), vec![v]))
                    .collect(),
            ),
        ),
        (
            ElementKind::Edges,
            list(
                mesh.edges()
                    .iter()
                    .map(|e| (Element::Edge(*e), vec![e.ends().0, e.ends().1]))
                    .collect(),
            ),
        ),
        (
            ElementKind::Polygons,
            list(
                mesh.faces()
                    .map(|(f, c)| (Element::Polygon(f), c.to_vec()))
                    .collect(),
            ),
        ),
    ]
}

/// Checks what became of every element of `before` in `after`: one that is
/// there with the same corners in the same places is found, alone; one that
/// isn't is never taken for another that was there before.
fn check_each(before: &Mesh, after: &Mesh, what: &str) -> (usize, usize) {
    check_each_from(before, before, after, what)
}

/// The same, for elements recorded on `recorded`, which has the elements of
/// `before` under the same numbers, elsewhere.
fn check_each_from(recorded: &Mesh, before: &Mesh, after: &Mesh, what: &str) -> (usize, usize) {
    let (mut kept, mut lost) = (0, 0);
    for ((kind, then), (_, now)) in everything(before).into_iter().zip(everything(after)) {
        for (key, (_, points)) in &then {
            let anchors = Anchors::record(recorded, kind, std::slice::from_ref(points)).unwrap();
            let found: Vec<Element> = match anchors.refind(after) {
                Some(found) => found.of(0).to_vec(),
                None => {
                    let ids = anchors.points.iter().map(|(v, _)| *v).collect::<Vec<_>>();
                    everything(after)
                        .iter()
                        .flat_map(|(_, all)| all.values())
                        .filter(|(e, p)| {
                            let mut p = p.clone();
                            p.sort_unstable();
                            e.kind() == kind && p == ids
                        })
                        .map(|(e, _)| *e)
                        .collect()
                }
            };
            if let Some((element, _)) = now.get(key) {
                assert_eq!(found, vec![*element], "{what}: untouched {kind:?} {key:?}");
                kept += 1;
                continue;
            }
            lost += usize::from(found.is_empty());
            for element in &found {
                let (there, _) = now
                    .iter()
                    .find(|(_, (e, _))| e == element)
                    .unwrap_or_else(|| panic!("{what}: {element:?} isn't in the shape"));
                assert!(
                    !then.contains_key(there),
                    "{what}: {kind:?} {key:?} was taken for {there:?}, another one"
                );
            }
        }
    }
    (kept, lost)
}

#[test]
fn every_element_is_found_after_any_change_to_an_earlier_edit() {
    let plain = {
        let (mut doc, id) = document(cube(100.0, 2));
        doc.execute(Command::MakeEditable(vec![id])).unwrap();
        doc.scene().object(id).unwrap().kind.clone()
    };
    for (base_name, base) in [
        ("one segment", cube(100.0, 1)),
        ("two segments", cube(100.0, 2)),
        ("a plain mesh", plain),
    ] {
        for first in firsts() {
            for how in HOWS {
                let what = format!("{base_name}, {}, {how}", first.name);
                let (alone, only) = document(base.clone());
                let start = shape(&alone, only);
                let (mut doc, id) = chain(base.clone(), &first);
                let before = shape(&doc, id);
                alter(&mut doc, id, &first, how, &start);
                let after = shape(&doc, id);
                assert_eq!(missing(&doc, id), 0, "{what}: the second edit held");
                let (kept, lost) = check_each(&before, &after, &what);
                println!("{what}: kept {kept} lost {lost}");
                assert!(kept > 20, "{what}: only {kept} untouched elements");
            }
        }
    }
}

/// A primitive resized under edits, and an earlier edit switched off as
/// well: places go where the resizing took them, not where the shape's box
/// went.
#[test]
fn elements_are_found_on_a_resized_primitive() {
    let cylinder = |radius: f32, sides: u32| {
        ObjectKind::Primitive(Primitive::Cylinder(mesh::CylinderParams {
            radius,
            height: radius * 2.0,
            sides,
            height_segments: 2,
            ..Default::default()
        }))
    };
    let torus = |radius: f32| {
        ObjectKind::Primitive(Primitive::Torus(mesh::TorusParams {
            radius,
            sides: 12,
            tube_sides: 6,
            ..Default::default()
        }))
    };
    for (name, small, big) in [
        ("cube", cube(100.0, 2), cube(170.0, 2)),
        ("cylinder", cylinder(50.0, 7), cylinder(65.0, 7)),
        ("torus", torus(50.0), torus(60.0)),
    ] {
        for how in ["off", "on"] {
            let what = format!("{name}, resized and {how}");
            let make = |base: &ObjectKind| {
                let (mut doc, id) = document(base.clone());
                let start = shape(&doc, id);
                let faces = start.faces().map(|(f, _)| f).take(1).collect();
                let operation = extrude(&start, faces, 40.0, 2);
                doc.execute(Command::Record { id, operation }).unwrap();
                (doc, id)
            };
            let (mut doc, id) = make(&small);
            let recorded = shape(&doc, id);
            let edit = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
            let ObjectKind::Primitive(primitive) = big.clone() else {
                unreachable!()
            };
            let ids = vec![id];
            doc.execute(Command::SetPrimitive { ids, primitive })
                .unwrap();
            let before = shape(&doc, id);
            assert_eq!(missing(&doc, id), 0);
            if how == "off" {
                let enabled = false;
                doc.execute(Command::SetEditEnabled { id, edit, enabled })
                    .unwrap();
            }
            let (kept, _) = check_each_from(&recorded, &before, &shape(&doc, id), &what);
            assert!(kept > 40, "{what}: {kept}");
        }
    }
}
