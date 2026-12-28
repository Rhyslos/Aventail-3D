//! Bevels that end on a flat side with plain edges across it (decision
//! 0360): the plain edges end on the bevel, and nothing is left behind.

use super::*;
use crate::{CubeParams, MeshReport, PlaneParams, Primitive, SphereParams};

/// An L seen from above, 100 tall, its top and bottom each two polygons
/// split from the outer corner (0, 0) to the inner corner (40, 40): both
/// corners have a plain edge running across the flat side.
fn corner_piece() -> (Mesh, Vec<VertexId>) {
    let outline = [
        (0.0, 0.0),
        (100.0, 0.0),
        (100.0, 40.0),
        (40.0, 40.0),
        (40.0, 100.0),
        (0.0, 100.0),
    ];
    let mut mesh = Mesh::new();
    let mut points = Vec::new();
    for z in [0.0, 100.0] {
        for (x, y) in outline {
            points.push(mesh.add_vertex(Vec3::new(x, y, z)).unwrap());
        }
    }
    let n = outline.len();
    let at = |list: &[usize]| list.iter().map(|i| points[*i]).collect::<Vec<_>>();
    mesh.add_face(&at(&[6, 7, 8, 9])).unwrap();
    mesh.add_face(&at(&[6, 9, 10, 11])).unwrap();
    mesh.add_face(&at(&[3, 2, 1, 0])).unwrap();
    mesh.add_face(&at(&[5, 4, 3, 0])).unwrap();
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_face(&at(&[i, j, j + n, i + n])).unwrap();
    }
    (mesh, points)
}

fn round(width: f32, segments: u32, profile: f32) -> BevelShape {
    BevelShape {
        width,
        segments,
        profile,
        ..BevelShape::default()
    }
}

/// The signed area of a polygon seen from above.
fn area_from_above(mesh: &Mesh, corners: &[VertexId]) -> f32 {
    let p: Vec<Vec3> = corners.iter().map(|v| mesh.position(*v).unwrap()).collect();
    (0..p.len())
        .map(|i| {
            let q = p[(i + 1) % p.len()];
            (p[i].x * q.y - q.x * p[i].y) * 0.5
        })
        .sum()
}

/// The top is covered exactly once: its polygons all face up and together
/// are as large as the outline round them.
fn top_is_covered_once(mesh: &Mesh, what: &str) {
    let mut total = 0.0;
    let mut outline = 0.0;
    let on_top = |v: VertexId| mesh.position(v).unwrap().z > 99.9;
    for (_, corners) in mesh.faces() {
        if corners.iter().all(|v| on_top(*v)) {
            let area = area_from_above(mesh, corners);
            assert!(area > 0.1, "{what}: a polygon of {area} on the top");
            total += area;
        } else {
            // A side's edge along the top runs against the outline.
            for i in 0..corners.len() {
                let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                if on_top(a) && on_top(b) {
                    let (p, q) = (mesh.position(b).unwrap(), mesh.position(a).unwrap());
                    outline += (p.x * q.y - q.x * p.y) * 0.5;
                }
            }
        }
    }
    assert!(
        (total - outline).abs() < 0.5,
        "{what}: {total} inside an outline of {outline}"
    );
}

fn sound(mesh: &Mesh, what: &str) {
    let r = MeshReport::new(mesh);
    assert!(r.is_closed() && !r.has_problems(), "{what}: {r:?}");
}

#[test]
fn a_bevel_ending_on_a_split_flat_side_leaves_nothing_behind() {
    let (before, points) = corner_piece();
    sound(&before, "before");
    let (outer, inner) = (
        EdgeKey::new(points[0], points[6]),
        EdgeKey::new(points[3], points[9]),
    );
    for (name, edges) in [
        ("outer", vec![outer]),
        ("inner", vec![inner]),
        ("both", vec![outer, inner]),
    ] {
        for segments in [1, 2, 3, 4, 7] {
            for profile in [-1.0, 0.0, 1.0] {
                let what = format!("{name}, {segments} segments, profile {profile}");
                let mut mesh = before.clone();
                let done = bevel_edges(&mut mesh, &edges, round(12.0, segments, profile));
                assert_eq!(done.matched, edges.len());
                sound(&mesh, &what);
                top_is_covered_once(&mesh, &what);
                // Only the strips are new, and the corner points are gone.
                assert_eq!(
                    mesh.face_count(),
                    before.face_count() + edges.len() * segments as usize,
                    "{what}"
                );
                for e in &edges {
                    let (a, b) = e.ends();
                    assert!(
                        mesh.position(a).is_none() && mesh.position(b).is_none(),
                        "{what}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_plain_edge_down_the_middle_ends_in_the_middle_of_the_bevel() {
    let (before, points) = corner_piece();
    let mut mesh = before.clone();
    bevel_edges(
        &mut mesh,
        &[EdgeKey::new(points[0], points[6])],
        round(12.0, 4, 1.0),
    );
    let inner = points[9];
    // The edge across the top still runs from the inner corner, straight
    // towards where the outer corner was.
    let ends: Vec<Vec3> = mesh
        .edges()
        .iter()
        .filter_map(|e| {
            let (a, b) = e.ends();
            (a == inner).then_some(b).or((b == inner).then_some(a))
        })
        .filter_map(|v| mesh.position(v))
        .filter(|p| p.z > 99.0 && p.x < 30.0 && p.y < 30.0)
        .collect();
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert!((ends[0].x - ends[0].y).abs() < 1e-3, "{ends:?}");
}

#[test]
fn a_hard_edge_across_the_side_stays_hard() {
    let (mut before, points) = corner_piece();
    before.set_hard(points[6], points[9], true);
    let mut mesh = before.clone();
    bevel_edges(
        &mut mesh,
        &[
            EdgeKey::new(points[0], points[6]),
            EdgeKey::new(points[3], points[9]),
        ],
        round(12.0, 4, 1.0),
    );
    let across: Vec<EdgeKey> = mesh
        .edges()
        .iter()
        .copied()
        .filter(|e| {
            let (a, b) = e.ends();
            mesh.is_hard(a, b)
        })
        .collect();
    assert_eq!(across.len(), 1);
    let (a, b) = across[0].ends();
    let length = mesh
        .position(a)
        .unwrap()
        .distance(mesh.position(b).unwrap());
    assert!(length > 40.0, "{length}");
}

#[test]
fn a_wide_bevel_stops_before_the_far_end_of_an_edge_across() {
    let (before, points) = corner_piece();
    for profile in [-1.0, 0.0, 1.0] {
        let mut mesh = before.clone();
        bevel_edges(
            &mut mesh,
            &[EdgeKey::new(points[0], points[6])],
            round(500.0, 4, profile),
        );
        sound(&mesh, "wide");
        top_is_covered_once(&mesh, &format!("wide, profile {profile}"));
    }
}

#[test]
fn several_edges_across_share_the_bevels_end_in_order() {
    // A six-sided block whose top is a fan of triangles round one of its corners.
    let mut mesh = Mesh::new();
    let ring = [
        (0.0, 0.0),
        (60.0, -10.0),
        (110.0, 20.0),
        (100.0, 100.0),
        (20.0, 110.0),
        (-10.0, 60.0),
    ];
    let mut low = Vec::new();
    let mut high = Vec::new();
    for (x, y) in ring {
        low.push(mesh.add_vertex(Vec3::new(x, y, 0.0)).unwrap());
        high.push(mesh.add_vertex(Vec3::new(x, y, 100.0)).unwrap());
    }
    let n = ring.len();
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_face(&[low[i], low[j], high[j], high[i]]).unwrap();
    }
    let mut bottom = low.clone();
    bottom.reverse();
    mesh.add_face(&bottom).unwrap();
    // Corners 2, 3 and 4 seen from corner 0.
    mesh.add_face(&[high[0], high[1], high[2]]).unwrap();
    mesh.add_face(&[high[0], high[2], high[3]]).unwrap();
    mesh.add_face(&[high[0], high[3], high[4]]).unwrap();
    mesh.add_face(&[high[0], high[4], high[5]]).unwrap();
    for segments in 1..=8 {
        let mut m = mesh.clone();
        bevel_edges(
            &mut m,
            &[EdgeKey::new(low[0], high[0])],
            round(10.0, segments, 1.0),
        );
        sound(&m, &format!("fan, {segments}"));
        top_is_covered_once(&m, &format!("fan, {segments}"));
        assert!(m.position(high[0]).is_none());
    }
}

#[test]
fn a_bevel_that_stops_along_a_sharp_edge_keeps_its_end() {
    // The box's top front edge in two halves, one of them bevelled: the
    // point where it stops is a corner of the shape and stays.
    let before = Primitive::Cube(CubeParams {
        segments: [2, 1, 1],
        ..Default::default()
    })
    .mesh();
    let middle = before
        .vertices()
        .find(|(_, p)| p.x.abs() < 1e-3 && p.y > 49.0 && p.z > 99.0)
        .map(|(v, _)| v)
        .unwrap();
    let half = before
        .edges()
        .iter()
        .copied()
        .find(|e| {
            let (a, b) = e.ends();
            let other = if a == middle { b } else { a };
            (a == middle || b == middle) && before.position(other).is_some_and(|p| p.x > 49.0)
        })
        .unwrap();
    let mut mesh = before.clone();
    bevel_edges(&mut mesh, &[half], round(10.0, 4, 1.0));
    assert!(mesh.position(middle).is_some());
    sound(&mesh, "stopping along an edge");
}

#[test]
fn bevels_made_before_keep_their_ends() {
    let (before, points) = corner_piece();
    let edge = EdgeKey::new(points[0], points[6]);
    let old = BevelShape {
        options: BevelOptions {
            clean_ends: false,
            ..BevelOptions::default()
        },
        ..round(12.0, 4, 1.0)
    };
    let mut mesh = before.clone();
    bevel_edges(&mut mesh, &[edge], old);
    // The four strips, and a corner polygon at each end.
    assert_eq!(mesh.face_count(), before.face_count() + 4 + 2);
    assert!(mesh.position(points[6]).is_some());
}

#[test]
fn single_edges_on_every_kind_of_shape_stay_whole() {
    let shapes = [
        Primitive::Plane(PlaneParams {
            segments: [4, 4],
            ..Default::default()
        }),
        Primitive::Cube(CubeParams {
            segments: [3, 3, 3],
            ..Default::default()
        }),
        Primitive::Sphere(SphereParams::default()),
    ];
    for shape in shapes {
        let before = shape.mesh();
        let borders = MeshReport::new(&before).border_edges;
        let edges = before.edges().to_vec();
        for edge in edges.iter().step_by(1 + edges.len() / 60) {
            for segments in [1, 2, 3, 4] {
                let mut mesh = before.clone();
                bevel_edges(&mut mesh, &[*edge], round(3.0, segments, 1.0));
                let r = MeshReport::new(&mesh);
                assert_eq!(r.non_manifold_edges + r.flipped_edges, 0, "{r:?}");
                assert!(r.border_edges <= borders + 2 * segments as usize, "{r:?}");
                assert!(mesh.vertices().all(|(_, p)| p.is_finite()));
            }
        }
    }
}
