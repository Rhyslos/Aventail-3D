use super::*;
use crate::surface::{PaintTriangle, barycentric};
use mesh::PrimitiveKind;

/// The distance along `surface` from `centre` to each of `places`, laid
/// out within `reach`; infinite for one not reached.
pub(crate) fn distances(
    surface: &PaintSurface,
    centre: Vec3,
    reach: f32,
    places: &[Vec3],
) -> Vec<f32> {
    let (triangle, centre) = land(surface, Mat4::IDENTITY, centre, reach, Vec3::Z).unwrap();
    let normal = surface.triangles()[triangle].normal;
    let across = normal.any_orthonormal_vector();
    let landing = Landing {
        triangle,
        centre,
        across,
        down: normal.cross(across),
    };
    let mut unfolder = Unfolder::default();
    unfolder.unfold(surface, Mat4::IDENTITY, &landing, reach);
    places
        .iter()
        .map(|p| {
            let mut least = f32::INFINITY;
            for (i, t) in surface.triangles().iter().enumerate() {
                let (on, w) = closest_on_triangle(*p, &t.points);
                if on.distance(*p) > 1e-3 {
                    continue;
                }
                for laid in unfolder.ways_to(i) {
                    least = least.min(laid.distance(laid.at(w)));
                }
            }
            least
        })
        .collect()
}

fn near(a: f32, b: f32, by: f32) {
    assert!((a - b).abs() <= by, "{a} is not {b}, give or take {by}");
}

fn cube() -> PaintSurface {
    PaintSurface::of(&PrimitiveKind::Cube.standard().mesh())
}

#[test]
fn a_flat_side_measures_straight_and_an_edge_bends() {
    // The cube is 100 cm across, standing on the ground.
    let centre = Vec3::new(30.0, -50.0, 50.0);
    let d = distances(
        &cube(),
        centre,
        60.0,
        &[
            Vec3::new(10.0, -50.0, 60.0),
            // Round the right edge: 20 to it, then 20 on.
            Vec3::new(50.0, -30.0, 50.0),
            // And slanting: laid out flat, 40 across and 30 up.
            Vec3::new(50.0, -30.0, 80.0),
            // The far side isn't reached.
            Vec3::new(30.0, 50.0, 50.0),
        ],
    );
    near(d[0], 500.0f32.sqrt(), 1e-3);
    near(d[1], 40.0, 1e-3);
    near(d[2], 50.0, 1e-3);
    assert!(d[3].is_infinite());
}

#[test]
fn round_a_boxs_corner_the_shorter_side_counts() {
    // Near the front's top right corner, 10 from the side and 20 from the
    // top. Places on the top and the right side, some behind the corner.
    let centre = Vec3::new(40.0, -50.0, 80.0);
    let places = [
        Vec3::new(45.0, -40.0, 100.0),
        Vec3::new(50.0, -40.0, 95.0),
        Vec3::new(48.0, -20.0, 100.0),
        Vec3::new(50.0, -20.0, 98.0),
    ];
    let d = distances(&cube(), centre, 90.0, &places);
    // By hand: straight over the one edge, or over both.
    let top = |x: f32, y: f32| {
        let over = Vec2::new(x - 40.0, 20.0 + y + 50.0).length();
        // Round by the right side: laid out turned a quarter.
        let round = Vec2::new(10.0 + y + 50.0, 20.0 + 50.0 - x).length();
        over.min(round)
    };
    let right = |y: f32, z: f32| {
        let over = Vec2::new(10.0 + y + 50.0, z - 80.0).length();
        let round = Vec2::new(10.0 + 100.0 - z, 20.0 + y + 50.0).length();
        over.min(round)
    };
    near(d[0], top(45.0, -40.0), 1e-3);
    near(d[1], right(-40.0, 95.0), 1e-3);
    near(d[2], top(48.0, -20.0), 1e-3);
    near(d[3], right(-20.0, 98.0), 1e-3);
}

#[test]
fn a_ball_measures_along_its_curve() {
    let surface = PaintSurface::of(&PrimitiveKind::Sphere.standard().mesh());
    let bounds = surface.triangles().iter().flat_map(|t| t.points);
    let (lo, hi) = bounds.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
    let (middle, r) = ((lo + hi) / 2.0, (hi - lo).max_element() / 2.0);
    let on = |up: f32, round: f32| {
        let (s, c) = up.sin_cos();
        let way = Vec3::new(c * round.sin(), -c * round.cos(), s);
        let (d, _) = surface.hit(middle, way).unwrap();
        middle + way * d
    };
    let centre = on(0.3, 0.02);
    // A quarter of the way round and more: far past where the straight
    // distance would do.
    for (up, round) in [
        (0.3, 0.5),
        (0.9, 0.1),
        (-0.4, 0.6),
        (0.31, -1.2),
        (-1.0, 0.7),
    ] {
        let place = on(up, round);
        let angle = (centre - middle).angle_between(place - middle);
        let d = distances(&surface, centre, r * 2.5, &[place])[0];
        near(d / (r * angle), 1.0, 0.02);
    }
}

fn wall(points: [Vec3; 4]) -> [PaintTriangle; 2] {
    let make = |p: [Vec3; 3]| PaintTriangle {
        points: p,
        uvs: [Vec2::ZERO, Vec2::X, Vec2::Y],
        normal: (p[1] - p[0]).cross(p[2] - p[0]).normalize(),
        slot: 0,
        face: 0,
        corners: [0; 3],
    };
    let [a, b, c, d] = points;
    [make([a, b, c]), make([a, c, d])]
}

#[test]
fn the_way_bends_at_the_inner_corner_of_an_open_shape() {
    // An L of three squares, 10 across, lying flat: from one arm to the
    // other the way goes round the inner corner at (10, 10).
    let square = |x: f32, y: f32| {
        wall([
            Vec3::new(x, y, 0.0),
            Vec3::new(x + 10.0, y, 0.0),
            Vec3::new(x + 10.0, y + 10.0, 0.0),
            Vec3::new(x, y + 10.0, 0.0),
        ])
    };
    let list = [square(0.0, 0.0), square(10.0, 0.0), square(0.0, 10.0)].concat();
    let surface = PaintSurface::from_triangles(list);
    let centre = Vec3::new(18.0, 9.0, 0.0);
    let places = [
        Vec3::new(9.0, 18.0, 0.0),
        Vec3::new(2.0, 2.0, 0.0),
        Vec3::new(6.0, 11.0, 0.0),
    ];
    let d = distances(&surface, centre, 40.0, &places);
    let corner = Vec3::new(10.0, 10.0, 0.0);
    near(
        d[0],
        centre.distance(corner) + corner.distance(places[0]),
        1e-2,
    );
    near(d[1], centre.distance(places[1]), 1e-3);
    near(
        d[2],
        centre.distance(corner) + corner.distance(places[2]),
        1e-2,
    );
}

#[test]
fn nothing_comes_through_a_plate_or_jumps_to_a_near_part() {
    // A cube flattened to a plate 1 thick, and another beside it.
    let flat = Mat4::from_scale(Vec3::new(1.0, 1.0, 0.01));
    let plate = cube();
    let placed = |by: Vec3| {
        plate
            .triangles()
            .iter()
            .map(|t| {
                let points = t.points.map(|p| flat.transform_point3(p) + by);
                PaintTriangle {
                    points,
                    normal: t.normal,
                    ..*t
                }
            })
            .collect::<Vec<_>>()
    };
    let list = [placed(Vec3::ZERO), placed(Vec3::Z * 1.2)].concat();
    let surface = PaintSurface::from_triangles(list);
    let d = distances(
        &surface,
        Vec3::new(40.0, 0.0, 1.0),
        30.0,
        &[
            Vec3::new(30.0, 5.0, 1.0),
            // Under it, and on the plate a hair above.
            Vec3::new(40.0, 0.0, 0.0),
            Vec3::new(40.0, 0.0, 1.2),
            Vec3::new(20.0, 0.0, 0.0),
        ],
    );
    near(d[0], 125.0f32.sqrt(), 1e-3);
    // Round the plate's rim: 10 out, 1 down, 10 back.
    near(d[1], 21.0, 1e-3);
    // Never the other plate, and the far places under it are out of reach.
    assert!(d[2].is_infinite() && d[3] > 30.0, "{d:?}");
}

#[test]
fn laid_out_triangles_keep_their_shape_and_broken_ones_do_no_harm() {
    let mesh = PrimitiveKind::Torus.standard().mesh();
    let surface = PaintSurface::of(&mesh);
    // Placed squashed and mirrored.
    let model = Mat4::from_scale(Vec3::new(-1.0, 0.6, 1.4));
    let at = model.transform_point3(
        surface.triangles()[40].points[0] * 0.4
            + surface.triangles()[40].points[1] * 0.3
            + surface.triangles()[40].points[2] * 0.3,
    );
    let (triangle, centre) = land(&surface, model, at, 50.0, Vec3::Z).unwrap();
    let world = surface.triangles()[triangle]
        .points
        .map(|p| model.transform_point3(p));
    let normal = facing_of(&world, model);
    let across = normal.any_orthonormal_vector();
    let landing = Landing {
        triangle,
        centre,
        across,
        down: normal.cross(across),
    };
    let mut unfolder = Unfolder::default();
    let first = unfolder.unfold(&surface, model, &landing, 50.0).to_vec();
    assert!(first.len() > 20);
    for laid in &first {
        let world = surface.triangles()[laid.triangle as usize]
            .points
            .map(|p| model.transform_point3(p));
        for k in 0..3 {
            let (a, b) = (k, (k + 1) % 3);
            near(
                laid.corners[a].distance(laid.corners[b]),
                world[a].distance(world[b]),
                2e-3,
            );
        }
        assert!(barycentric(laid.corners[0], laid.corners).is_some());
    }
    // Again, after another: the same.
    unfolder.unfold(&surface, model, &landing, 5.0);
    assert_eq!(
        unfolder.unfold(&surface, model, &landing, 50.0),
        first.as_slice()
    );
    // Triangles without area or place, and dabs of no size or none.
    let bad = |p: [Vec3; 3]| PaintTriangle {
        points: p,
        ..surface.triangles()[0]
    };
    let odd = PaintSurface::from_triangles(vec![
        bad([Vec3::ZERO, Vec3::X, Vec3::Y]),
        bad([Vec3::ZERO, Vec3::X, Vec3::X * 0.5]),
        bad([Vec3::ZERO, Vec3::ZERO, Vec3::Y]),
        bad([Vec3::ZERO, Vec3::Y, Vec3::NAN]),
    ]);
    for reach in [0.0, 1.0, f32::INFINITY, f32::NAN] {
        for at in [Vec3::ZERO, Vec3::X * 0.5, Vec3::NAN] {
            if let Some((triangle, centre)) = land(&odd, Mat4::IDENTITY, at, reach, Vec3::Z) {
                let landing = Landing {
                    triangle,
                    centre,
                    across: Vec3::X,
                    down: Vec3::Y,
                };
                unfolder.unfold(&odd, Mat4::IDENTITY, &landing, reach);
            }
        }
    }
}

#[test]
fn a_dense_shape_is_laid_out_the_same_by_its_folds() {
    // A shape of enough triangles to keep them, placed askew.
    let ball = mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides: 160,
        rings: 80,
    });
    let surface = PaintSurface::of(&ball.mesh());
    let model = Mat4::from_rotation_x(0.4) * Mat4::from_scale(Vec3::new(1.3, 0.8, 1.1));
    let at = model.transform_point3(surface.triangles()[9000].points[0]);
    let (triangle, centre) = land(&surface, model, at, 20.0, Vec3::Z).unwrap();
    let landing = Landing {
        triangle,
        centre,
        across: Vec3::X,
        down: Vec3::Y,
    };
    let mut unfolder = Unfolder::default();
    for reach in [300.0, 90.0, 20.0] {
        assert!(
            surface.folds(model).is_none(),
            "none are kept to begin with"
        );
        let plain = unfolder.unfold(&surface, model, &landing, reach).to_vec();
        surface.keep_folds(model);
        let folded = unfolder.unfold(&surface, model, &landing, reach).to_vec();
        assert!(plain == folded, "reach {reach}");
        // Those of another place are no use.
        surface.keep_folds(Mat4::IDENTITY);
    }
    // A big dab leaves them for the next one, a small one doesn't.
    let fresh = surface.clone();
    unfolder.unfold(&fresh, model, &landing, 5.0);
    assert!(fresh.folds(model).is_none());
    unfolder.unfold(&fresh, model, &landing, 300.0);
    assert!(fresh.folds(model).is_some());
}

#[test]
fn folds_know_edges_with_nothing_and_with_several_triangles_beyond() {
    // Three walls on one line, and their other edges open.
    let line = [Vec3::ZERO, Vec3::Z * 10.0];
    let walls = [Vec3::X, Vec3::Y, Vec3::new(-1.0, -1.0, 0.0)].map(|way| {
        let mut t = PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh()).triangles()[0];
        t.points = [line[0], line[1], way * 10.0];
        t
    });
    let surface = PaintSurface::from_triangles(walls.to_vec());
    let landing = Landing {
        triangle: 0,
        centre: Vec3::new(3.0, 0.0, 3.0),
        across: Vec3::X,
        down: Vec3::Z,
    };
    let mut unfolder = Unfolder::default();
    let plain = unfolder
        .unfold(&surface, Mat4::IDENTITY, &landing, 20.0)
        .to_vec();
    assert_eq!(plain.len(), 3, "onto both other walls");
    surface.keep_folds(Mat4::IDENTITY);
    let folded = unfolder.unfold(&surface, Mat4::IDENTITY, &landing, 20.0);
    assert!(plain == folded);
}
