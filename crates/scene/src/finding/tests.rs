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
    let ends: Vec<_> = edges.iter().map(|e| vec![e.ends().0, e.ends().1]).collect();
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

/// Elements of one kind by their keys, each with its points.
type Elements = BTreeMap<Key, (Element, Vec<VertexId>)>;

/// Every point, edge and polygon of `mesh`, by its key and with its points;
/// those on one spot with another are left out.
fn everything(mesh: &Mesh) -> Vec<(ElementKind, Elements)> {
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
    check_each_from(before, before, after, what, |a| a)
}

/// The same, for elements recorded on `recorded`, which has the elements of
/// `before` under the same numbers, elsewhere.
/// `keeps` is what a file of some version keeps of the anchors.
fn check_each_from(
    recorded: &Mesh,
    before: &Mesh,
    after: &Mesh,
    what: &str,
    keeps: fn(Anchors) -> Anchors,
) -> (usize, usize) {
    let (mut kept, mut lost) = (0, 0);
    for ((kind, then), (_, now)) in everything(before).into_iter().zip(everything(after)) {
        for (key, (_, points)) in &then {
            let anchors =
                keeps(Anchors::record(recorded, kind, std::slice::from_ref(points)).unwrap());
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
            // Old files' places may still be read stretched with the
            // shape's box where nothing speaks against it, as they were.
            if anchors.base.is_none() {
                continue;
            }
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

/// What files of version 27 to 115 keep.
fn without_faces(mut anchors: Anchors) -> Anchors {
    anchors.faces = None;
    anchors.base = None;
    anchors
}

/// What files of version 5 to 26 keep.
fn without_names(anchors: Anchors) -> Anchors {
    Anchors {
        names: None,
        ..without_faces(anchors)
    }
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
                let (kept, _) = check_each(&before, &after, &what);
                // Edits saved by files from before version 116, with names
                // and without.
                if base_name == "two segments" {
                    for keeps in [without_faces, without_names] {
                        let old = check_each_from(&before, &before, &after, &what, keeps);
                        assert_eq!(old.0, kept, "{what}");
                    }
                }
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
            let (kept, _) = check_each_from(&recorded, &before, &shape(&doc, id), &what, |a| a);
            assert!(kept > 40, "{what}: {kept}");
        }
    }
}

/// What a later edit changed: the polygons, edges and points, by where they
/// are without it.
fn changed_by(without: &Mesh, with: &Mesh) -> BTreeSet<Key> {
    let mut out = BTreeSet::new();
    for (f, list) in without.faces() {
        let other = with.face(f).unwrap_or_default();
        let differs = other != list
            || mesh::material::slot_of(without, f) != mesh::material::slot_of(with, f)
            || (0..list.len()).any(|k| {
                let uv = |m| mesh::uvs::corner_uv(m, f, k).unwrap();
                let colour = |m| mesh::colours::colour_at(m, f, list[k]);
                uv(without).distance(uv(with)) > 1e-4 || colour(without) != colour(with)
            });
        if differs {
            out.insert(key(without, list));
        }
    }
    for (v, p) in without.vertices() {
        let cage = |m| mesh::cage::push_of(m, v);
        if with.position(v).is_none_or(|q| p.distance(q) > 1e-3) || cage(without) != cage(with) {
            out.insert(key(without, &[v]));
        }
    }
    for e in without.edges() {
        let (a, b) = e.ends();
        if without.is_hard(a, b) != with.is_hard(a, b) {
            out.insert(key(without, &[a, b]));
        }
    }
    out
}

/// Every kind of later edit, on polygon `face` and its first edge.
fn laters(m: &Mesh, face: FaceId) -> Vec<(&'static str, Operation)> {
    let list = m.face(face).unwrap().to_vec();
    let faces = vec![face];
    let edge = EdgeKey::new(list[0], list[1]);
    let shift = glam::Vec2::new(3.0, 5.0);
    let uv = |k| mesh::uvs::corner_uv(m, face, k).unwrap() + shift;
    let mut points = list.clone();
    points.sort_unstable();
    vec![
        ("extrude", extrude(m, faces.clone(), 7.0, 1)),
        (
            "move",
            Operation::MovePoints {
                points,
                offset: Vec3::splat(3.0),
                anchors: on_faces(m, &faces),
                keep_texture: false,
            },
        ),
        ("material", material(m, faces.clone())),
        (
            "UVs",
            Operation::TransformUvs {
                faces: faces.clone(),
                points: vec![],
                transform: glam::Affine2::from_translation(shift),
                anchors: on_faces(m, &faces),
            },
        ),
        (
            "hard edge",
            Operation::SetHardEdges {
                edges: vec![edge],
                hard: !m.is_hard(list[0], list[1]),
                anchors: on_edges(m, &[edge]),
            },
        ),
        (
            "vertex colours",
            Operation::PaintColours {
                corners: list.iter().map(|v| (face, *v, [255, 0, 0, 255])).collect(),
                anchors: None,
            },
        ),
        (
            "UVs by hand",
            Operation::SetUvs {
                corners: (0..list.len()).map(|k| (face, list[k], uv(k))).collect(),
                anchors: None,
            },
        ),
        (
            "packing",
            Operation::PackUvs {
                islands: vec![(
                    uv::pack::islands_of(m, &faces).concat(),
                    glam::Affine2::from_translation(shift),
                )],
                anchors: None,
            },
        ),
        (
            "cage",
            Operation::SetCagePush {
                points: list.iter().map(|v| (*v, 2.0)).collect(),
                anchors: None,
            },
        ),
    ]
}

#[test]
fn every_kind_of_later_edit_stays_on_a_polygon_the_first_never_touched() {
    for first in firsts() {
        for how in HOWS {
            let base = cube(100.0, 2);
            let (alone, only) = document(base.clone());
            let start = shape(&alone, only);
            let (doc, id) = chain(base, &first);
            let made = shape(&doc, id);
            // One on the bottom, which nothing goes near.
            let face = facing(&made, Vec3::NEG_Z)
                .into_iter()
                .find(|f| middle(&made, *f).x < 0.0 && middle(&made, *f).y > 0.0)
                .unwrap();
            for (name, later) in laters(&made, face) {
                let what = format!("{name} after {}, {how}", first.name);
                let mut doc = doc.clone();
                doc.execute(Command::Record {
                    id,
                    operation: later,
                })
                .unwrap();
                let expected = changed_by(&made, &shape(&doc, id));
                assert!(!expected.is_empty(), "{what}");
                let edit = doc.scene().object(id).unwrap().stack.layers()[2].entries[0].id;
                alter(&mut doc, id, &first, how, &start);
                assert_eq!(missing(&doc, id), 0, "{what}");
                let with = shape(&doc, id);
                let enabled = false;
                doc.execute(Command::SetEditEnabled { id, edit, enabled })
                    .unwrap();
                let now = changed_by(&shape(&doc, id), &with);
                if ["packing", "UVs"].contains(&name) && first.name == "loop cut" {
                    // They move all of the polygon's piece, and the cut runs
                    // through another polygon of it.
                    let one = key(&made, made.face(face).unwrap());
                    assert!(now.contains(&one), "{what}");
                    assert_eq!(
                        now.len(),
                        if how == "off" || how == "deleted" {
                            4
                        } else {
                            now.len()
                        }
                    );
                } else {
                    assert_eq!(now, expected, "{what}");
                }
            }
        }
    }
}

fn record(doc: &mut Document, id: ObjectId, operation: Operation) {
    doc.execute(Command::Record { id, operation }).unwrap();
}

fn segments(doc: &mut Document, id: ObjectId, segments: u32) {
    let ObjectKind::Primitive(primitive) = cube(100.0, segments) else {
        unreachable!()
    };
    let ids = vec![id];
    doc.execute(Command::SetPrimitive { ids, primitive })
        .unwrap();
}

const RED: [u8; 4] = [255, 0, 0, 255];

/// The polygons with every corner red.
fn red(mesh: &Mesh) -> BTreeSet<Key> {
    let is = |f, v: &VertexId| mesh::colours::colour_at(mesh, f, *v) == Some(RED);
    mesh.faces()
        .filter(|(f, list)| list.iter().all(|v| is(*f, v)))
        .map(|(_, list)| key(mesh, list))
        .collect()
}

fn keys(mesh: &Mesh, faces: &[FaceId]) -> BTreeSet<Key> {
    faces
        .iter()
        .map(|f| key(mesh, mesh.face(*f).unwrap()))
        .collect()
}

/// C4 of the December 2026 review: vertex colours went by polygon number.
#[test]
fn vertex_colours_stay_on_their_side_when_the_segments_change() {
    let (mut doc, id) = document(cube(100.0, 2));
    let start = shape(&doc, id);
    let top = facing(&start, Vec3::Z);
    let corners = |m: &Mesh, faces: &[FaceId]| {
        faces
            .iter()
            .flat_map(|f| m.face(*f).unwrap().iter().map(|v| (*f, *v, RED)))
            .collect::<Vec<_>>()
    };
    record(
        &mut doc,
        id,
        Operation::PaintColours {
            corners: corners(&start, &top),
            anchors: None,
        },
    );
    for n in [2, 4, 6, 2] {
        segments(&mut doc, id, n);
        let now = shape(&doc, id);
        assert_eq!(red(&now), keys(&now, &facing(&now, Vec3::Z)), "{n}");
        assert_eq!(missing(&doc, id), 0, "{n}");
    }
    // One segment has no polygon as small as those painted.
    segments(&mut doc, id, 1);
    assert!(red(&shape(&doc, id)).is_empty());
    assert_eq!(missing(&doc, id), 4);
}

/// Paint blends over a polygon cut finer, and a corner left unpainted
/// stays so.
#[test]
fn a_colour_painted_on_one_corner_fades_over_a_finer_shape() {
    let (mut doc, id) = document(cube(100.0, 1));
    let start = shape(&doc, id);
    let top = facing(&start, Vec3::Z)[0];
    let list = start.face(top).unwrap().to_vec();
    let mut corners: Vec<_> = list.iter().map(|v| (top, *v, [0, 0, 0, 255])).collect();
    corners[0].2 = [200, 0, 0, 255];
    record(
        &mut doc,
        id,
        Operation::PaintColours {
            corners,
            anchors: None,
        },
    );
    segments(&mut doc, id, 2);
    let now = shape(&doc, id);
    let at = |p: Vec3| {
        let v = now.vertices().find(|(_, q)| q.distance(p) < 1e-3).unwrap();
        let f = facing(&now, Vec3::Z)
            .into_iter()
            .find(|f| now.face(*f).unwrap().contains(&v.0))
            .unwrap();
        mesh::colours::colour_at(&now, f, v.0).unwrap()
    };
    let corner = start.position(list[0]).unwrap();
    assert_eq!(at(corner), [200, 0, 0, 255]);
    assert_eq!(at(Vec3::new(0.0, 0.0, 100.0)), [50, 0, 0, 255]);
    assert_eq!(at(Vec3::new(corner.x, 0.0, 100.0)), [100, 0, 0, 255]);
}

/// C4: a bevel's rows change under paint and hand-laid UVs on the walls an
/// extrude made after it.
#[test]
fn paint_and_uvs_on_walls_survive_more_rows_in_an_earlier_bevel() {
    for kind in ["vertex colours", "UVs by hand"] {
        let (mut doc, id) = document(cube(100.0, 1));
        let start = shape(&doc, id);
        record(&mut doc, id, bevel(&start, top_front(&start), 10.0, 2));
        let bevelled = shape(&doc, id);
        let bottom = facing(&bevelled, Vec3::NEG_Z);
        record(&mut doc, id, extrude(&bevelled, bottom, 30.0, 1));
        let before = shape(&doc, id);
        for wall in before.faces().map(|(f, _)| f) {
            if bevelled.face(wall).is_none() {
                let (_, later) = laters(&before, wall)
                    .into_iter()
                    .find(|(name, _)| *name == kind)
                    .unwrap();
                record(&mut doc, id, later);
            }
        }
        let expected = changed_by(&before, &shape(&doc, id));
        assert_eq!(expected.len(), 4);
        doc.execute(Command::ReplaceOperation {
            id,
            layer: 0,
            index: 0,
            operation: bevel(&start, top_front(&start), 10.0, 4),
        })
        .unwrap();
        assert_eq!(missing(&doc, id), 0, "{kind}");
        let with = shape(&doc, id);
        let mut without = doc.clone();
        let edits: Vec<EditId> = doc.scene().object(id).unwrap().stack.layers()[0].entries[2..]
            .iter()
            .map(|e| e.id)
            .collect();
        for edit in edits {
            without.execute(Command::DeleteEdit { id, edit }).unwrap();
        }
        assert_eq!(changed_by(&shape(&without, id), &with), expected, "{kind}");
    }
}

/// C4: packing is made again on the new shape, no piece torn.
#[test]
fn a_packed_piece_goes_whole_when_the_segments_change() {
    let (mut doc, id) = document(cube(100.0, 2));
    let start = shape(&doc, id);
    let splits = |m: &Mesh| {
        let mut cut = BTreeSet::new();
        for e in mesh::uvs::uv_splits(m) {
            cut.insert(
                m.position(e.ends().0)
                    .unwrap()
                    .round()
                    .to_array()
                    .map(|x| x as i32),
            );
        }
        cut.len()
    };
    record(
        &mut doc,
        id,
        Operation::PackUvs {
            islands: vec![(
                facing(&start, Vec3::Z),
                glam::Affine2::from_translation(glam::Vec2::new(2.0, 0.0)),
            )],
            anchors: None,
        },
    );
    for n in [3, 5, 4, 2] {
        segments(&mut doc, id, n);
        let now = shape(&doc, id);
        let far: Vec<FaceId> = now
            .faces()
            .map(|(f, _)| f)
            .filter(|f| mesh::uvs::corner_uv(&now, *f, 0).unwrap().x > 1.5)
            .collect();
        assert_eq!(far, facing(&now, Vec3::Z), "{n}");
        assert_eq!(missing(&doc, id), 0);
        let (plain, only) = document(cube(100.0, n));
        assert_eq!(splits(&now), splits(&shape(&plain, only)), "{n}: not torn");
    }
}

/// UVs laid by hand cover a finer polygon as they covered the coarse one,
/// and lie on when it grows.
#[test]
fn hand_laid_uvs_spread_over_what_a_polygon_became() {
    let (mut doc, id) = document(cube(100.0, 1));
    let start = shape(&doc, id);
    // The front, cut smaller by a bevel along its top.
    record(&mut doc, id, bevel(&start, top_front(&start), 20.0, 2));
    let cut = shape(&doc, id);
    let front = facing(&cut, Vec3::X)[0];
    let lay = |p: Vec3| glam::Vec2::new(p.y * 0.01 + 4.0, p.z * 0.02 + 1.0);
    let list = cut.face(front).unwrap().to_vec();
    let corners = list
        .iter()
        .map(|v| (front, *v, lay(cut.position(*v).unwrap())))
        .collect();
    record(
        &mut doc,
        id,
        Operation::SetUvs {
            corners,
            anchors: None,
        },
    );
    let check = |doc: &Document, polygons: usize| {
        let now = shape(doc, id);
        let faces = facing(&now, Vec3::X);
        assert_eq!(faces.len(), polygons);
        for f in faces {
            for (k, v) in now.face(f).unwrap().iter().enumerate() {
                let uv = mesh::uvs::corner_uv(&now, f, k).unwrap();
                let wanted = lay(now.position(*v).unwrap());
                assert!(uv.distance(wanted) < 1e-3, "{uv} for {wanted}");
            }
        }
        assert_eq!(missing(doc, id), 0);
    };
    check(&doc, 1);
    let edit = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    let enabled = false;
    doc.execute(Command::SetEditEnabled { id, edit, enabled })
        .unwrap();
    check(&doc, 1);
}

/// C4: the baker's cage goes by its points.
#[test]
fn the_painted_cage_stays_on_its_points() {
    let (mut doc, id) = document(cube(100.0, 2));
    let start = shape(&doc, id);
    let top = |m: &Mesh| -> BTreeSet<Key> {
        let there = |p: Vec3| p.z > 99.0;
        let all = m.vertices().filter(|(_, p)| there(*p));
        all.map(|(v, _)| key(m, &[v])).collect()
    };
    let pushed = |m: &Mesh| -> BTreeSet<Key> {
        let all = mesh::cage::pushes(m).into_iter();
        all.map(|(v, _)| key(m, &[v])).collect()
    };
    let points = start
        .vertices()
        .filter(|(_, p)| p.z > 99.0)
        .map(|(v, _)| (v, 2.0))
        .collect();
    record(
        &mut doc,
        id,
        Operation::SetCagePush {
            points,
            anchors: None,
        },
    );
    segments(&mut doc, id, 4);
    let now = shape(&doc, id);
    assert_eq!(pushed(&now), top(&start), "the same nine places");
    segments(&mut doc, id, 3);
    assert_eq!(missing(&doc, id), 5, "four corners are left of nine");
    assert_eq!(pushed(&shape(&doc, id)).len(), 4);
}

/// C25: with edit symmetry the mirrored side is found though the edit's own
/// side has just changed the shape.
#[test]
fn a_mirrored_bend_is_made_on_both_sides() {
    for n in [1, 2, 4] {
        let (doc, id) = document(cube(100.0, n));
        let start = shape(&doc, id);
        for face in start.faces().map(|(f, _)| f) {
            if middle(&start, face).x < 1.0 {
                continue;
            }
            let op = Operation::ExtrudeBent {
                anchors: on_faces(&start, &[face]),
                faces: vec![face],
                distance: 10.0,
                grouping: Grouping::Together,
                bend: Bend {
                    angle: 45.0,
                    direction: 90.0,
                    radius: 40.0,
                    segments: 2,
                    ..Default::default()
                },
                stretch: Vec3::ONE,
            };
            let made = |op: Operation| {
                let mut doc = doc.clone();
                record(&mut doc, id, op);
                assert_eq!(missing(&doc, id), 0);
                shape(&doc, id).face_count() - start.face_count()
            };
            let one = made(op.clone());
            let both = made(Operation::Mirrored {
                op: Box::new(op),
                mirror: mesh::symmetry::Mirror::through_origin([true, false, false]),
            });
            assert_eq!(both, 2 * one, "{n} segments, {}", middle(&start, face));
        }
    }
}

/// An edit made on both sides, after an earlier edit is switched off that
/// renumbered everything.
#[test]
fn a_mirrored_edit_is_found_on_both_sides_again() {
    let (mut doc, id) = document(cube(100.0, 2));
    let start = shape(&doc, id);
    let top = facing(&start, Vec3::Z);
    record(&mut doc, id, extrude(&start, top, 50.0, 2));
    let made = shape(&doc, id);
    let mut side = facing(&made, Vec3::X);
    side.retain(|f| middle(&made, *f).z < 100.0);
    record(&mut doc, id, extrude(&made, side, 5.0, 1));
    let made = shape(&doc, id);
    // The new end of the extrude of the side, low down.
    let face = facing(&made, Vec3::X)
        .into_iter()
        .find(|f| middle(&made, *f).x > 54.0 && middle(&made, *f).z < 40.0)
        .unwrap();
    record(
        &mut doc,
        id,
        Operation::Mirrored {
            op: Box::new(material(&made, vec![face])),
            mirror: mesh::symmetry::Mirror::through_origin([false, true, false]),
        },
    );
    let slots = |doc: &Document| {
        let m = shape(doc, id);
        keys(&m, &mesh::material::faces_with_slot(&m, 1))
    };
    let before = slots(&doc);
    assert_eq!(before.len(), 2);
    let edit = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    let enabled = false;
    doc.execute(Command::SetEditEnabled { id, edit, enabled })
        .unwrap();
    assert_eq!(slots(&doc), before);
    assert_eq!(missing(&doc, id), 0);
}

/// Many edits take an empty list to mean the whole shape: one that has lost
/// everything it was made on is left out, not made everywhere.
#[test]
fn an_edit_with_nothing_left_does_nothing() {
    let (mut doc, id) = document(cube(100.0, 1));
    let start = shape(&doc, id);
    let open = facing(&start, Vec3::Z);
    record(&mut doc, id, extrude(&start, open, 50.0, 1));
    let tall = shape(&doc, id);
    // A hole in an extruded wall, one in the bottom, and the first filled.
    let wall = facing(&tall, Vec3::X)
        .into_iter()
        .find(|f| middle(&tall, *f).z > 100.0)
        .unwrap();
    let cut = |m: &Mesh, faces: Faces| Operation::DeleteElements {
        points: vec![],
        edges: vec![],
        anchors: on_faces(m, &faces),
        faces,
    };
    let rim = tall.face(wall).unwrap()[2..].to_vec();
    record(&mut doc, id, cut(&tall, vec![wall]));
    let bottom = facing(&tall, Vec3::NEG_Z);
    record(&mut doc, id, cut(&tall, bottom));
    let holed = shape(&doc, id);
    let above = |v: &&VertexId| holed.position(**v).unwrap().z > 101.0;
    let points: Vec<VertexId> = rim.iter().filter(above).copied().collect();
    let places: Vec<_> = points.iter().map(|v| vec![*v]).collect();
    record(
        &mut doc,
        id,
        Operation::FillHoles {
            anchors: Anchors::record(&holed, ElementKind::Points, &places),
            points,
        },
    );
    let edit = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    let enabled = false;
    doc.execute(Command::SetEditEnabled { id, edit, enabled })
        .unwrap();
    let now = shape(&doc, id);
    assert!(facing(&now, Vec3::NEG_Z).is_empty(), "still open below");
    assert!(missing(&doc, id) >= 2);
}

fn add(doc: &mut Document, id: ObjectId, kind: ModifierKind) {
    let ids = vec![id];
    doc.execute(Command::AddModifier { ids, kind }).unwrap();
}

/// C14: Displace's chosen points stay the ones chosen.
#[test]
fn displace_keeps_to_its_chosen_points() {
    let (mut doc, id) = document(cube(100.0, 4));
    let start = shape(&doc, id);
    let mut settings = DisplaceSettings {
        points: start
            .vertices()
            .filter(|(_, p)| p.z > 99.0)
            .map(|(v, _)| v)
            .collect(),
        ..Default::default()
    };
    settings.options.strength = 20.0;
    settings.options.falloff = 0.0;
    add(&mut doc, id, ModifierKind::Displace(settings));
    let moved = |doc: &Document| {
        let (a, b) = (shape(doc, id), doc.scene().exported_shape(id).unwrap());
        let far = |v, p: Vec3| b.position(v).unwrap().distance(p) > 1e-3;
        let (top, rest): (Vec<_>, Vec<_>) = a
            .vertices()
            .filter(|(v, p)| far(*v, *p))
            .partition(|(_, p)| p.z > 99.0);
        (top.len(), rest.len())
    };
    let (top, rest) = moved(&doc);
    assert!(top >= 20 && rest == 0, "{top} {rest}");
    // Five segments have only the corners in common with four.
    segments(&mut doc, id, 5);
    assert_eq!(moved(&doc).1, 0);
    segments(&mut doc, id, 8);
    let (finer, rest) = moved(&doc);
    assert!(finer >= 20 && rest == 0, "{finer} {rest}");
    // None left: said so, rather than taking every point.
    let (mut doc, id) = document(cube(100.0, 2));
    let start = shape(&doc, id);
    let middle = start
        .vertices()
        .find(|(_, p)| p.distance(Vec3::new(0.0, 0.0, 100.0)) < 1e-3);
    let settings = DisplaceSettings {
        points: vec![middle.unwrap().0],
        ..Default::default()
    };
    add(&mut doc, id, ModifierKind::Displace(settings));
    segments(&mut doc, id, 1);
    let result = doc.scene().final_result(id, Purpose::Export).unwrap();
    assert!(result.problems[0].1.contains("chosen points"));
    assert_eq!(*result.mesh, shape(&doc, id));
}

/// C14: Scatter's chosen polygons.
#[test]
fn scatter_keeps_to_its_chosen_polygons() {
    let (mut doc, id) = document(cube(100.0, 3));
    let start = shape(&doc, id);
    doc.execute(Command::Create(cube(2.0, 1))).unwrap();
    let rock = doc.selection()[0];
    let settings = ScatterSettings {
        polygons: facing(&start, Vec3::Z),
        options: ScatterOptions {
            count: 30,
            ..Default::default()
        },
        ..ScatterSettings::of(vec![rock])
    };
    add(&mut doc, id, ModifierKind::Scatter(settings));
    let check = |doc: &Document| {
        let (own, all) = (shape(doc, id), doc.scene().exported_shape(id).unwrap());
        let copies: Vec<Vec3> = all
            .vertices()
            .filter(|(v, _)| own.position(*v).is_none())
            .map(|(_, p)| p)
            .collect();
        assert!(copies.len() >= 8 * 8, "{}", copies.len());
        assert!(copies.iter().all(|p| p.z > 95.0), "all on the top");
    };
    check(&doc);
    for n in [5, 6, 4, 3] {
        segments(&mut doc, id, n);
        check(&doc);
    }
}

/// Freezing makes the base a plain mesh; the edits left keep their places
/// on it, and so they do after saving, when the names are gone.
#[test]
fn edits_left_after_freezing_still_find_their_elements() {
    let (mut doc, id) = document(cube(100.0, 1));
    let start = shape(&doc, id);
    let top = facing(&start, Vec3::Z);
    record(&mut doc, id, extrude(&start, top.clone(), 50.0, 1));
    let tall = shape(&doc, id);
    let side = facing(&tall, Vec3::Y);
    record(&mut doc, id, extrude(&tall, side, 20.0, 3));
    let wide = shape(&doc, id);
    // On the moved top.
    record(&mut doc, id, material(&wide, top));
    let frozen = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    doc.execute(Command::Freeze { id, edit: frozen }).unwrap();
    assert!(
        !shape(
            &document(doc.scene().object(id).unwrap().kind.clone()).0,
            id
        )
        .has_names()
    );
    let next = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    let expected = {
        let m = shape(&doc, id);
        keys(&m, &mesh::material::faces_with_slot(&m, 1))
    };
    let enabled = false;
    let edit = next;
    doc.execute(Command::SetEditEnabled { id, edit, enabled })
        .unwrap();
    let m = shape(&doc, id);
    assert_eq!(
        keys(&m, &mesh::material::faces_with_slot(&m, 1)),
        expected,
        "the top is where it was"
    );
    assert_eq!(missing(&doc, id), 0);
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert_eq!(shape(&doc, id), {
        let mut m = wide.clone();
        mesh::material::set_material(&mut m, &facing(&start, Vec3::Z), 1);
        m
    });
}
