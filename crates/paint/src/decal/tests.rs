use super::*;
use crate::{Image, decal_image};
use mesh::PrimitiveKind;

const RED: [u8; 4] = [250, 0, 0, 255];
const GREEN: [u8; 4] = [0, 250, 0, 255];
const BLUE: [u8; 4] = [0, 0, 250, 255];
const YELLOW: [u8; 4] = [250, 250, 0, 255];

/// Red and green over blue and yellow, a quarter each.
fn quarters() -> Picture {
    let of = |i: u32| match (i % 32 < 16, i / 32 < 16) {
        (true, true) => RED,
        (false, true) => GREEN,
        (true, false) => BLUE,
        (false, false) => YELLOW,
    };
    Picture::new(32, 32, (0..32 * 32).flat_map(of).collect()).unwrap()
}

/// On the front of the cube, which is 100 cm across and stands on the
/// ground.
fn on_the_front(at: Vec3, half: Vec2) -> Decal {
    Decal {
        picture: quarters(),
        object: 1,
        at,
        normal: Vec3::NEG_Y,
        across: Vec3::X,
        half,
        scale: Vec3::ONE,
        flat: false,
    }
}

fn cube() -> PaintSurface {
    PaintSurface::of(&PrimitiveKind::Cube.standard().mesh())
}

/// What `image` shows at `place` on `surface`.
fn seen(surface: &PaintSurface, image: &Image, place: Vec3) -> [u8; 4] {
    let (i, w) = surface.closest(place, &[0]).unwrap();
    let uvs = surface.triangles()[i].uvs;
    let uv = uvs[0] * w[0] + uvs[1] * w[1] + uvs[2] * w[2];
    let n = image.size() as f32;
    image.pixel((uv.x * n) as u32, ((1.0 - uv.y) * n) as u32)
}

fn made(decal: &Decal, surface: &PaintSurface) -> Image {
    decal_image(decal, surface, &[0], 512).unwrap()
}

#[test]
fn it_lies_the_right_way_up_and_as_big_as_it_says() {
    let surface = cube();
    let decal = on_the_front(Vec3::new(0.0, -50.0, 50.0), Vec2::new(30.0, 20.0));
    let image = made(&decal, &surface);
    let at = |x: f32, z: f32| seen(&surface, &image, Vec3::new(x, -50.0, z));
    assert_eq!(at(-15.0, 60.0), RED);
    assert_eq!(at(15.0, 60.0), GREEN);
    assert_eq!(at(-15.0, 40.0), BLUE);
    assert_eq!(at(15.0, 40.0), YELLOW);
    // To its edges, and no further.
    assert_eq!(at(28.0, 68.0), GREEN);
    assert_eq!(at(33.0, 50.0)[3], 0);
    assert_eq!(at(0.0, 73.0)[3], 0);
}

#[test]
fn it_goes_on_round_an_edge_as_far_as_a_sticker_would() {
    let surface = cube();
    // Its middle 10 cm from the right edge: 20 cm go round it.
    let decal = on_the_front(Vec3::new(40.0, -50.0, 50.0), Vec2::splat(30.0));
    let image = made(&decal, &surface);
    let side = |y: f32, z: f32| seen(&surface, &image, Vec3::new(50.0, y, z));
    assert_eq!(side(-40.0, 65.0), GREEN);
    assert_eq!(side(-40.0, 35.0), YELLOW);
    assert_eq!(side(-32.0, 65.0), GREEN);
    assert_eq!(side(-27.0, 65.0)[3], 0);
}

/// A board 9 cm a side from `x` on, its paint from `u` on.
fn board(x: f32, u: f32) -> [crate::surface::PaintTriangle; 2] {
    let corner = |a: f32, b: f32| (Vec3::new(x + a * 9.0, 0.0, b * 9.0), a, b);
    let of = |c: [(Vec3, f32, f32); 3]| crate::surface::PaintTriangle {
        points: c.map(|(p, ..)| p),
        uvs: c.map(|(_, a, b)| Vec2::new(u + a * 0.4, b * 0.4)),
        normal: Vec3::NEG_Y,
        slot: 0,
        face: 0,
        corners: [0; 3],
    };
    let (a, b) = (corner(0.0, 0.0), corner(1.0, 0.0));
    let (c, d) = (corner(1.0, 1.0), corner(0.0, 1.0));
    [of([a, b, c]), of([a, c, d])]
}

#[test]
fn flat_it_stops_at_the_edge_and_crosses_gaps() {
    let cube = cube();
    let mut decal = on_the_front(Vec3::new(40.0, -50.0, 50.0), Vec2::splat(30.0));
    decal.flat = true;
    let image = made(&decal, &cube);
    let to_the_edge = seen(&cube, &image, Vec3::new(45.0, -50.0, 65.0));
    assert_eq!(to_the_edge, GREEN);
    let round_it = seen(&cube, &image, Vec3::new(50.0, -40.0, 65.0));
    assert_eq!(round_it[3], 0);
    // Two boards with a gap between them: wrapped, it stays on the first.
    let boards = PaintSurface::from_triangles([board(0.0, 0.0), board(10.0, 0.5)].concat());
    let mut decal = on_the_front(Vec3::new(8.0, 0.0, 4.5), Vec2::splat(6.0));
    let there = Vec3::new(12.0, 0.0, 6.0);
    assert_eq!(seen(&boards, &made(&decal, &boards), there)[3], 0);
    decal.flat = true;
    assert_eq!(seen(&boards, &made(&decal, &boards), there), GREEN);
}

/// On a texture stretched four times one way its edges are a texel wide
/// both ways.
#[test]
fn its_edges_are_clean_where_the_texture_is_stretched() {
    let surface = cube();
    for scale in [
        Vec3::ONE,
        Vec3::new(4.0, 1.0, 1.0),
        Vec3::new(1.0, 1.0, 4.0),
    ] {
        for flat in [false, true] {
            let mut decal = on_the_front(Vec3::new(0.0, -50.0, 50.0), Vec2::new(31.7, 30.3));
            (decal.scale, decal.flat) = (scale, flat);
            let image = made(&decal, &surface);
            let soft = |p: [u8; 4]| p[3] > 12 && p[3] < 243;
            let along = |across: bool| {
                (0..512)
                    .map(|i| {
                        let at = |j| {
                            if across {
                                image.pixel(j, i)
                            } else {
                                image.pixel(i, j)
                            }
                        };
                        let run = (0..512).filter(|j| soft(at(*j))).count();
                        // (Two edges in a row; a row along an edge has more.)
                        if (0..512).any(|j| at(j)[3] > 250) {
                            run
                        } else {
                            0
                        }
                    })
                    .max()
                    .unwrap()
            };
            let (rows, columns) = (along(true), along(false));
            assert!(
                rows <= 4 && columns <= 4,
                "{scale} {flat}: {rows} {columns}"
            );
        }
    }
}

#[test]
fn a_stretched_object_has_its_decal_unstretched() {
    let surface = cube();
    let mut decal = on_the_front(Vec3::new(0.0, -50.0, 50.0), Vec2::splat(20.0));
    decal.scale = Vec3::new(4.0, 1.0, 1.0);
    let image = made(&decal, &surface);
    // 20 cm to the right on the object is 5 in its own space.
    let at = |x: f32| seen(&surface, &image, Vec3::new(x, -50.0, 60.0));
    assert_eq!(at(4.0), GREEN);
    assert_eq!(at(6.0)[3], 0);
}

#[test]
fn a_decal_stretched_with_its_object_is_as_big_as_it_looks() {
    let decal = on_the_front(Vec3::new(0.0, -50.0, 50.0), Vec2::new(20.0, 10.0));
    let looks = decal.rescaled(Vec3::new(3.0, 1.0, 0.5));
    assert!(looks.half.distance(Vec2::new(60.0, 5.0)) < 1e-3);
    assert!(looks.normal.distance(Vec3::NEG_Y) < 1e-6);
    assert!(looks.is_valid());
    // It paints the same place: only along its edges, smoothed over texels
    // that are longer one way now, are texels a little lighter or darker.
    let surface = cube();
    let (a, b) = (made(&decal, &surface), made(&looks, &surface));
    let differ = (0..512 * 512)
        .filter(|i| {
            let (p, q) = (a.pixel(i % 512, i / 512), b.pixel(i % 512, i / 512));
            p.iter().zip(q).any(|(p, q)| p.abs_diff(q) > 128)
        })
        .count();
    assert!(differ < 40, "{differ}");
    assert_eq!(decal.rescaled(Vec3::ONE), decal);
}

#[test]
fn it_keeps_to_the_surface_when_the_shape_changes_under_it() {
    let surface = cube();
    // (As if the front had been pushed in by 20 cm since.)
    let decal = on_the_front(Vec3::new(0.0, -70.0, 50.0), Vec2::splat(20.0));
    let standing = decal.standing(&surface).unwrap();
    assert!(standing.centre.distance(Vec3::new(0.0, -50.0, 50.0)) < 1e-3);
    assert!(standing.down.distance(Vec3::NEG_Z) < 1e-5);
    let image = made(&decal, &surface);
    let there = seen(&surface, &image, Vec3::new(-10.0, -50.0, 60.0));
    assert_eq!(there, RED);
}

/// On a shape whose polygons face inwards, seen from outside as any other.
#[test]
fn it_lies_the_right_way_round_on_polygons_that_face_away() {
    let mut inside_out = cube().triangles().to_vec();
    for t in &mut inside_out {
        t.points.swap(0, 1);
        t.uvs.swap(0, 1);
        t.corners.swap(0, 1);
        t.normal = -t.normal;
    }
    let surface = PaintSurface::from_triangles(inside_out);
    let decal = on_the_front(Vec3::new(0.0, -50.0, 50.0), Vec2::splat(20.0));
    let standing = decal.standing(&surface).unwrap();
    assert!(standing.normal.distance(Vec3::NEG_Y) < 1e-5);
    let mut image = made(&decal, &surface);
    let at = |image: &Image, x: f32, z: f32| seen(&surface, image, Vec3::new(x, -50.0, z));
    assert_eq!(at(&image, -10.0, 60.0), RED);
    assert_eq!(at(&image, 10.0, 60.0), GREEN);
    assert_eq!(at(&image, -10.0, 40.0), BLUE);
    image = made(
        &Decal {
            flat: true,
            ..decal
        },
        &surface,
    );
    assert_eq!(at(&image, 10.0, 60.0), GREEN);
}

#[test]
fn odd_decals_are_refused_or_paint_nothing() {
    let surface = cube();
    let mut decal = on_the_front(Vec3::new(0.0, -50.0, 50.0), Vec2::splat(20.0));
    assert!(decal_image(&decal, &PaintSurface::default(), &[0], 64).is_none());
    assert!(decal_image(&decal, &surface, &[0], 4).is_none());
    // On another material's slots.
    let none = decal_image(&decal, &surface, &[3], 64).unwrap();
    assert!(none.is_empty());
    assert!(decal.is_valid());
    for half in [f32::NAN, 0.0, f32::INFINITY] {
        decal.half.x = half;
        assert!(!decal.is_valid());
    }
    decal.half = Decal::usable_half(Vec2::ZERO);
    assert!(decal.is_valid());
    decal.scale.y = 0.0;
    assert!(!decal.is_valid());
}

/// Wherever it lies and however it is turned, it paints something and
/// nothing goes wrong: on a ball, a pipe and a cylinder.
#[test]
fn it_can_lie_anywhere() {
    for kind in [
        PrimitiveKind::Sphere,
        PrimitiveKind::Tube,
        PrimitiveKind::Cylinder,
    ] {
        let surface = PaintSurface::of(&kind.standard().mesh());
        let count = surface.triangles().len();
        for k in 0..12 {
            let t = &surface.triangles()[k * count / 12];
            let way = Vec3::new(1.0, k as f32 - 5.0, 0.3 * k as f32);
            let at = (t.points[0] + t.points[1] + t.points[2]) / 3.0;
            let standing = Standing::at(at, t.normal, way).unwrap();
            for flat in [false, true] {
                let decal = Decal {
                    normal: standing.normal,
                    across: standing.across,
                    flat,
                    ..on_the_front(at, Vec2::new(5.0 + 12.0 * k as f32, 9.0))
                };
                assert!(decal.is_valid());
                let image = decal_image(&decal, &surface, &[0], 128).unwrap();
                assert!(!image.is_empty(), "{kind:?} {k} {flat}");
            }
        }
    }
}
