//! Tests for finding an edit's elements again by position.

use super::*;
use crate::{CubeParams, PlaneParams, Primitive, PrimitiveKind};

fn cube(size: Vec3, segments: u32) -> Mesh {
    Primitive::Cube(CubeParams {
        size,
        segments: [segments; 3],
    })
    .named_mesh()
}

const SIZE: Vec3 = Vec3::new(100.0, 100.0, 100.0);

/// The points of `mesh` within `filter`.
fn points_where(mesh: &Mesh, filter: impl Fn(Vec3) -> bool) -> Vec<VertexId> {
    mesh.vertices()
        .filter(|(_, p)| filter(*p))
        .map(|(v, _)| v)
        .collect()
}

/// The points, edges' points or polygons' points `anchors` finds in `mesh`,
/// and how many elements are missing; the recorded ones when its numbers
/// are right as they are.
fn find(anchors: &Anchors, mesh: &Mesh) -> (Vec<VertexId>, usize) {
    match anchors.refind(mesh) {
        Some(found) => (found.points(mesh), found.missing),
        None => (anchors.points.iter().map(|(v, _)| *v).collect(), 0),
    }
}

/// `mesh` with a point more, so its structure isn't what was recorded and
/// everything has to be looked at.
fn changed(mesh: &Mesh) -> Mesh {
    let mut more = mesh.clone();
    more.add_vertex(Vec3::ZERO).unwrap();
    more
}

/// The top polygon of a one-segment cube, as its corners.
fn top_polygon(mesh: &Mesh) -> Vec<VertexId> {
    mesh.faces()
        .find(|(f, _)| mesh.face_normal(*f).z > 0.9)
        .map(|(_, c)| c.to_vec())
        .unwrap()
}

#[test]
fn numbers_hold_on_a_resized_shape_but_not_a_renumbered_one() {
    let small = cube(SIZE, 1);
    let anchors = Anchors::record(&small, ElementKind::Polygons, &[top_polygon(&small)]).unwrap();
    assert_eq!(anchors.refind(&small), None);
    // Taller: the same points under the same numbers.
    assert_eq!(
        anchors.refind(&cube(Vec3::new(100.0, 100.0, 250.0), 1)),
        None
    );
    // More segments: the numbers now name other points.
    assert!(anchors.refind(&cube(SIZE, 2)).is_some());
    assert_eq!(anchors.refind(&Mesh::new()).unwrap().missing, 1);
}

#[test]
fn a_polygon_finds_every_polygon_inside_it() {
    let small = cube(SIZE, 1);
    let anchors = Anchors::record(&small, ElementKind::Polygons, &[top_polygon(&small)]).unwrap();
    let finer = cube(SIZE, 2);
    let (found, missing) = find(&anchors, &finer);
    let top = points_where(&finer, |p| (p.z - 100.0).abs() < 1e-3);
    assert_eq!(missing, 0);
    assert_eq!(top.len(), 9, "a 3 × 3 grid of points on top");
    assert_eq!(found.len(), 9);
    assert!(top.iter().all(|v| found.contains(v)));
}

#[test]
fn an_edge_finds_the_edges_along_it() {
    let small = cube(SIZE, 1);
    let front_top: Vec<VertexId> = points_where(&small, |p| {
        (p.z - 100.0).abs() < 1e-3 && (p.y + 50.0).abs() < 1e-3
    });
    assert_eq!(front_top.len(), 2);
    let anchors = Anchors::record(&small, ElementKind::Edges, &[front_top]).unwrap();
    let finer = cube(Vec3::new(200.0, 100.0, 100.0), 3);
    let (found, missing) = find(&anchors, &finer);
    assert_eq!(missing, 0);
    assert_eq!(
        found.len(),
        4,
        "the line, now in three pieces, on the wider cube"
    );
    for v in &found {
        let p = finer.position(*v).unwrap();
        assert!(
            (p.z - 100.0).abs() < 1e-3 && (p.y + 50.0).abs() < 1e-3,
            "{p}"
        );
    }
}

#[test]
fn a_point_finds_the_point_in_its_place() {
    let small = cube(SIZE, 1);
    let corner = points_where(&small, |p| p == Vec3::new(50.0, -50.0, 100.0));
    let anchors = Anchors::record(&small, ElementKind::Points, &[corner]).unwrap();
    let finer = cube(SIZE, 4);
    let (found, missing) = find(&anchors, &finer);
    assert_eq!(missing, 0);
    assert_eq!(found.len(), 1);
    assert_eq!(
        finer.position(found[0]),
        Some(Vec3::new(50.0, -50.0, 100.0))
    );
}

#[test]
fn elements_with_no_place_left_are_counted_missing() {
    // A point in the middle of the top of a two-segment cube has no place
    // on a one-segment cube.
    let finer = cube(SIZE, 2);
    let middle = points_where(&finer, |p| p == Vec3::new(0.0, 0.0, 100.0));
    let anchors = Anchors::record(&finer, ElementKind::Points, &[middle]).unwrap();
    let coarse = cube(SIZE, 1);
    let (found, missing) = find(&anchors, &coarse);
    assert!(found.is_empty());
    assert_eq!(missing, 1);
    assert_eq!(anchors.element_count(), 1);
    // An empty shape has nothing at all.
    let (found, missing) = find(&anchors, &Mesh::new());
    assert!(found.is_empty() && missing == 1);
}

#[test]
fn flat_shapes_keep_their_height() {
    // A plane has no height: its box is flat, which must not divide by
    // zero.
    let plane = |segments| {
        Primitive::Plane(PlaneParams {
            width: 100.0,
            depth: 100.0,
            segments: [segments, segments],
        })
        .named_mesh()
    };
    let one = plane(1);
    let face = one.faces().next().unwrap().1.to_vec();
    let anchors = Anchors::record(&one, ElementKind::Polygons, &[face]).unwrap();
    let finer = plane(3);
    let (found, missing) = find(&anchors, &finer);
    assert_eq!(missing, 0);
    assert_eq!(found.len(), 16, "every point of the 3 × 3 plane");
    assert!(anchors.memory_size() > 0);
    assert!(Anchors::record(&Mesh::new(), ElementKind::Points, &[]).is_none());
}

/// A long strip of narrow polygons: each is narrower than the shape-wide
/// tolerance, as on a very dense mesh.
fn narrow_strip() -> Mesh {
    let mut mesh = Mesh::new();
    let columns: Vec<[VertexId; 2]> = (0..=2000)
        .map(|i| {
            let x = i as f32 * 0.5 - 500.0;
            [
                mesh.add_vertex(Vec3::new(x, 0.0, 0.0)).unwrap(),
                mesh.add_vertex(Vec3::new(x, 1.0, 0.0)).unwrap(),
            ]
        })
        .collect();
    for pair in columns.windows(2) {
        mesh.add_face(&[pair[0][0], pair[1][0], pair[1][1], pair[0][1]])
            .unwrap();
    }
    mesh
}

#[test]
fn on_a_dense_mesh_a_polygon_finds_only_itself() {
    let strip = narrow_strip();
    let middle = strip
        .faces()
        .find(|(_, c)| {
            let x: f32 = c.iter().map(|v| strip.position(*v).unwrap().x).sum::<f32>() / 4.0;
            x.abs() < 0.3
        })
        .map(|(_, c)| c.to_vec())
        .unwrap();
    let anchors =
        Anchors::record(&strip, ElementKind::Polygons, std::slice::from_ref(&middle)).unwrap();
    let (found, missing) = find(&anchors, &changed(&strip));
    assert_eq!(missing, 0);
    let mut expected = middle;
    expected.sort();
    assert_eq!(found, expected, "not its neighbours too");
}

#[test]
fn on_a_dense_mesh_an_edge_finds_only_itself() {
    let strip = narrow_strip();
    let topology = strip.topology();
    let edge = topology
        .edges()
        .find(|e| {
            let (a, b) = e.ends();
            let (pa, pb) = (strip.position(a).unwrap(), strip.position(b).unwrap());
            (pa.x - pb.x).abs() > 0.1 && pa.x.abs() < 0.3 && pa.y > 0.0
        })
        .unwrap();
    let (a, b) = edge.ends();
    let anchors = Anchors::record(&strip, ElementKind::Edges, &[vec![a, b]]).unwrap();
    let (found, missing) = find(&anchors, &changed(&strip));
    assert_eq!(missing, 0);
    assert_eq!(found, vec![a.min(b), a.max(b)]);
}

#[test]
fn every_point_of_a_dense_mesh_is_found_in_its_own_place() {
    let strip = narrow_strip();
    let all: Vec<VertexId> = strip.vertices().map(|(v, _)| v).collect();
    let anchors = Anchors::record(&strip, ElementKind::Points, std::slice::from_ref(&all)).unwrap();
    let (found, missing) = find(&anchors, &changed(&strip));
    assert_eq!(missing, 0);
    assert_eq!(found, all);
}

#[test]
fn the_structure_fingerprint_follows_faces_and_point_slots_only() {
    let a = cube(SIZE, 1);
    let mut moved = a.clone();
    let v = moved.vertices().next().unwrap().0;
    moved.set_position(v, Vec3::splat(999.0));
    assert_eq!(a.structure_fingerprint(), moved.structure_fingerprint());
    assert_eq!(
        a.structure_fingerprint(),
        cube(Vec3::new(10.0, 20.0, 30.0), 1).structure_fingerprint(),
        "a resized cube has the same structure"
    );
    assert_ne!(
        a.structure_fingerprint(),
        cube(SIZE, 2).structure_fingerprint()
    );
    let mut more = a.clone();
    more.add_vertex(Vec3::ZERO).unwrap();
    assert_ne!(a.structure_fingerprint(), more.structure_fingerprint());
    let mut fewer = a.clone();
    fewer.delete_faces(&[FaceId::from_raw(0)]);
    assert_ne!(a.structure_fingerprint(), fewer.structure_fingerprint());
    // It is saved in project files, so it must never change between
    // versions of the app: this value is fixed.
    assert_eq!(Mesh::new().structure_fingerprint(), 0xdfeb_b0bf_8d1d_4a20);
    assert_eq!(a.structure_fingerprint(), 0xeac8_5ef3_7e0f_d7e8);
}

#[test]
fn anchors_know_the_structure_they_were_made_on() {
    let small = cube(SIZE, 1);
    let anchors = Anchors::record(&small, ElementKind::Polygons, &[top_polygon(&small)]).unwrap();
    assert!(anchors.same_structure(&small));
    assert!(anchors.same_structure(&cube(Vec3::new(10.0, 20.0, 30.0), 1)));
    assert!(!anchors.same_structure(&cube(SIZE, 2)));
}

#[test]
fn many_polygons_are_recorded_the_same_the_quick_way() {
    for primitive in PrimitiveKind::ALL {
        let mut mesh = primitive.standard().named_mesh();
        for step in 0..2 {
            let all: Vec<FaceId> = mesh.faces().map(|(f, _)| f).collect();
            let gone = FaceId::from_raw(u32::MAX - 1);
            for every in [1, 3] {
                let some: Vec<FaceId> = all.iter().rev().step_by(every).copied().collect();
                let lists: Vec<Vec<VertexId>> = some
                    .iter()
                    .map(|f| mesh.face(*f).unwrap().to_vec())
                    .collect();
                let slow = Anchors::record(&mesh, ElementKind::Polygons, &lists).unwrap();
                let mut asked = some.clone();
                asked.insert(some.len() / 2, gone);
                let quick = Anchors::record_faces(&mesh, &asked).unwrap();
                assert_eq!(quick, slow, "{primitive:?} {step}");
                assert_eq!(quick.names, slow.names);
                assert_eq!(quick.faces, slow.faces);
                assert_eq!(quick.base, slow.base);
            }
            mesh.begin_naming(7);
            crate::extrude::extrude_polygons(
                &mut mesh,
                &all[..1],
                5.0,
                crate::extrude::Grouping::Together,
            );
            mesh.end_naming();
        }
    }
    assert!(Anchors::record_faces(&Mesh::new(), &[]).is_none());
}
