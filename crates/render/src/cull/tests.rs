//! Tests of leaving out what is out of view: never anything in view,
//! and not much that is out of it.

use super::*;
use glam::{Vec2, Vec3};
use tools::Camera;

const SIZE: [u32; 2] = [640, 400];

fn volume(camera: &Camera) -> Volume {
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    Volume::of_view(camera.view_projection(size), SIZE)
}

/// A camera 5 m in front of the origin, looking at it along Y: X is
/// right on screen and Z up.
fn front() -> Camera {
    Camera::looking_at(Vec3::new(0.0, -500.0, 0.0), Vec3::ZERO)
}

/// The same as a flat view showing 6 m of height: 1.5 cm a pixel.
fn flat() -> Camera {
    Camera {
        ortho_height: Some(600.0),
        ..front()
    }
}

fn cube(centre: Vec3, half: f32) -> Option<Bounds> {
    Bounds::new(centre - Vec3::splat(half), centre + Vec3::splat(half))
}

fn plain() -> Reach {
    Reach::default()
}

/// Where `point` is on screen, in pixels from the middle of the view
/// (right and up), and whether it is between the near and far ends.
fn on_screen(camera: &Camera, point: Vec3) -> (Vec2, bool) {
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    let clip = camera.view_projection(size) * point.extend(1.0);
    let pixels = Vec2::new(clip.x, clip.y) / clip.w * size * 0.5;
    (pixels, clip.w > 0.0 && clip.z >= 0.0 && clip.z <= clip.w)
}

/// How many pixels the nearest corner of `bounds` is past the view's
/// edge in direction `way` on screen (negative: still inside).
fn pixels_past(camera: &Camera, bounds: Bounds, way: Vec2) -> f32 {
    let half = Vec2::new(SIZE[0] as f32, SIZE[1] as f32) * 0.5;
    bounds
        .corners()
        .iter()
        .map(|c| {
            let at = on_screen(camera, *c).0;
            (at * way).element_sum() - (half * way.abs()).element_sum()
        })
        .fold(f32::INFINITY, f32::min)
}

#[test]
fn a_box_is_drawn_until_it_is_wholly_past_an_edge_of_the_view() {
    // A box slid out through each edge of the view, a quarter of a
    // centimetre at a time: it counts as in view all the way out, and is
    // left out between one and three pixels after its last corner left.
    for camera in [front(), flat()] {
        let volume = volume(&camera);
        for (slide, way) in [
            (Vec3::X, Vec2::X),
            (Vec3::NEG_X, Vec2::NEG_X),
            (Vec3::Z, Vec2::Y),
            (Vec3::NEG_Z, Vec2::NEG_Y),
        ] {
            let mut left_at = None;
            for step in 0..4000 {
                let bounds = cube(slide * step as f32 * 0.25, 10.0);
                let seen = volume.seen(&Mat4::IDENTITY, bounds, plain());
                let past = pixels_past(&camera, bounds.unwrap(), way);
                if seen == Seen::Outside {
                    left_at.get_or_insert(past);
                } else {
                    assert_eq!(left_at, None, "it never comes back once out");
                }
                if past <= 0.0 {
                    assert_ne!(seen, Seen::Outside, "{past} pixels past {way}");
                }
                if step == 0 {
                    assert_eq!(seen, Seen::Inside);
                }
            }
            let left_at = left_at.expect("it leaves the view");
            assert!(left_at > 0.9 && left_at < 3.0, "{left_at} past {way}");
        }
    }
}

#[test]
fn behind_the_camera_and_past_its_near_and_far_ends_nothing_is_drawn() {
    for camera in [front(), flat()] {
        let volume = volume(&camera);
        let along = |distance: f32, half: f32| {
            let bounds = cube(camera.position + camera.forward() * distance, half);
            volume.seen(&Mat4::IDENTITY, bounds, plain())
        };
        assert_eq!(along(-300.0, 50.0), Seen::Outside, "behind");
        assert_eq!(along(-50.0, 49.5), Seen::Outside, "just behind");
        assert_eq!(along(0.4, 0.3), Seen::Outside, "nearer than the near end");
        assert_ne!(along(0.0, 50.0), Seen::Outside, "the camera is inside it");
        assert_ne!(along(-49.0, 50.2), Seen::Outside, "its far side is in view");
        assert_eq!(along(500.0, 50.0), Seen::Inside);
        assert_ne!(along(500_000.0, 50.0), Seen::Outside, "across the far end");
        // Past the far end, 5 km away. A flat view tells; in a
        // perspective one depths crowd together out there, closer than
        // the arithmetic can safely tell apart, so it is still drawn
        // (and cut away by the GPU).
        let past_the_end = along(700_000.0, 50.0);
        if camera.is_flat() {
            assert_eq!(past_the_end, Seen::Outside);
        } else {
            assert_ne!(past_the_end, Seen::Inside);
        }
    }
    // Behind a perspective camera, far to the side as well: still out
    // (dividing by the distance would flip it back into view).
    let volume = volume(&front());
    let bounds = cube(Vec3::new(4000.0, -900.0, 4000.0), 50.0);
    assert_eq!(volume.seen(&Mat4::IDENTITY, bounds, plain()), Seen::Outside);
}

/// Numbers from 0 to 1 by a fixed rule: the same every run.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    fn point(&mut self, reach: f32) -> Vec3 {
        Vec3::new(
            self.between(-reach, reach),
            self.between(-reach, reach),
            self.between(-reach, reach),
        )
    }
}

#[test]
fn nothing_in_view_is_ever_left_out_however_it_is_placed() {
    // Thousands of boxes, turned, stretched and mirrored, seen by
    // cameras all over (some flat): a box with any point of it in view
    // is never left out, and one said to be wholly in view is.
    let mut dice = Dice(7);
    let (mut out, mut partly, mut inside) = (0, 0, 0);
    for round in 0..6000 {
        let from = dice.point(600.0);
        let mut camera = Camera::looking_at(from, dice.point(200.0));
        if round % 3 == 0 {
            camera.ortho_height = Some(dice.between(20.0, 900.0));
        }
        let volume = volume(&camera);
        let scale = Vec3::new(
            dice.between(-3.0, 3.0),
            dice.between(0.1, 3.0),
            dice.between(-2.0, 2.0),
        );
        let turn = glam::Quat::from_euler(
            glam::EulerRot::XYZ,
            dice.between(-3.0, 3.0),
            dice.between(-3.0, 3.0),
            dice.between(-3.0, 3.0),
        );
        let model = Mat4::from_scale_rotation_translation(scale, turn, dice.point(500.0));
        let half = Vec3::new(
            dice.between(0.0, 120.0),
            dice.between(0.0, 120.0),
            dice.between(0.0, 120.0),
        );
        let middle = dice.point(60.0);
        let bounds = Bounds::new(middle - half, middle + half).unwrap();
        let seen = volume.seen(&model, Some(bounds), plain());
        // Points all through the box, its corners among them.
        let mut any_in_view = false;
        let mut corners_in_view = true;
        for i in 0..5 {
            for j in 0..5 {
                for k in 0..5 {
                    let share = Vec3::new(i as f32, j as f32, k as f32) / 4.0;
                    let point = model.transform_point3(bounds.min + bounds.size() * share);
                    let (at, in_depth) = on_screen(&camera, point);
                    let within = |extra: f32| {
                        in_depth
                            && at.x.abs() <= SIZE[0] as f32 * 0.5 + extra
                            && at.y.abs() <= SIZE[1] as f32 * 0.5 + extra
                    };
                    any_in_view |= within(0.0);
                    // "Wholly in view" counts the pixel kept round it.
                    if share.cmpeq(share.round()).all() {
                        corners_in_view &= within(1.01);
                    }
                }
            }
        }
        match seen {
            Seen::Outside => {
                assert!(!any_in_view, "round {round}: left out while in view");
                out += 1;
            }
            Seen::Partly => partly += 1,
            Seen::Inside => {
                assert!(corners_in_view, "round {round}: not wholly in view");
                inside += 1;
            }
        }
    }
    // Every answer comes up often, so each is checked.
    assert!(
        out > 1000 && partly > 500 && inside > 50,
        "{out} {partly} {inside}"
    );
}

#[test]
fn mirrored_and_scaled_boxes_are_tested_where_they_are_drawn() {
    let volume = volume(&front());
    let bounds = Bounds::new(Vec3::new(100.0, -10.0, -10.0), Vec3::new(200.0, 10.0, 10.0));
    let seen = |model: Mat4| volume.seen(&model, bounds, plain());
    // As it is: to the right of the middle, in view.
    assert_eq!(seen(Mat4::IDENTITY), Seen::Inside);
    // Stretched five times along X: from 5 m to 10 m right, out of view.
    assert_eq!(
        seen(Mat4::from_scale(Vec3::new(5.0, 1.0, 1.0))),
        Seen::Outside
    );
    // That mirrored: out on the left.
    assert_eq!(
        seen(Mat4::from_scale(Vec3::new(-5.0, 1.0, 1.0))),
        Seen::Outside
    );
    // Stretched three times: across the right edge (331 cm from the
    // middle), and mirrored across the left one.
    assert_eq!(
        seen(Mat4::from_scale(Vec3::new(3.0, 1.0, 1.0))),
        Seen::Partly
    );
    assert_eq!(
        seen(Mat4::from_scale(Vec3::new(-3.0, 1.0, 1.0))),
        Seen::Partly
    );
    // Shrunk to nothing and moved out of view, or into it.
    let flat = Mat4::from_scale(Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(
        seen(Mat4::from_translation(Vec3::Z * 900.0) * flat),
        Seen::Outside
    );
    assert_eq!(seen(flat), Seen::Inside);
    // Turned a quarter round Z: X becomes Y, straight away from the
    // camera, still in view.
    assert_eq!(
        seen(Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        Seen::Inside
    );
    // Turned to point at the camera and past it.
    let towards = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    assert_eq!(
        seen(towards * Mat4::from_scale(Vec3::splat(6.0))),
        Seen::Outside
    );
}

#[test]
fn what_is_drawn_round_a_box_reaches_into_view() {
    // A flat view, 1.5 cm a pixel, showing X from -480 to 480 and Z from
    // -300 to 300. A box two pixels (3 cm) past the right edge.
    let volume = volume(&flat());
    let right = Bounds::new(Vec3::new(483.0, -10.0, -10.0), Vec3::new(500.0, 10.0, 10.0));
    let seen = |reach: Reach| volume.seen(&Mat4::IDENTITY, right, reach);
    let pixels = |pixels: f32| Reach { pixels, world: 0.0 };
    let world = |world: f32| Reach { pixels: 0.0, world };
    assert_eq!(seen(plain()), Seen::Outside);
    // Edges 8 pixels wide reach 4 to each side: back into view. So do
    // dots 6 across; dots 1 across don't.
    assert_ne!(seen(pixels(4.0)), Seen::Outside);
    assert_ne!(seen(pixels(3.0)), Seen::Outside);
    assert_eq!(seen(pixels(0.5)), Seen::Outside);
    assert_ne!(seen(pixels(-4.0)), Seen::Outside, "a size given negative");
    // An outline 5 cm wide reaches in; one 1 cm wide doesn't.
    assert_ne!(seen(world(5.0)), Seen::Outside);
    assert_eq!(seen(world(1.0)), Seen::Outside);
    assert_ne!(seen(world(-5.0)), Seen::Outside);
    // An outline's width is in the world, whatever the placement's
    // scale: a box shrunk to a tenth, 3 cm past the edge, still shows
    // its 5 cm outline.
    let small = Bounds::new(
        Vec3::new(4830.0, -10.0, -10.0),
        Vec3::new(4900.0, 10.0, 10.0),
    );
    let shrunk = Mat4::from_scale(Vec3::splat(0.1));
    assert_eq!(volume.seen(&shrunk, small, plain()), Seen::Outside);
    assert_ne!(volume.seen(&shrunk, small, world(5.0)), Seen::Outside);
    assert_eq!(volume.seen(&shrunk, small, world(1.0)), Seen::Outside);
    // In a perspective view too, at any distance: pixels are pixels.
    let camera = front();
    let volume = self::volume(&camera);
    for distance in [50.0, 500.0, 20_000.0] {
        // Five pixels past the right edge at this distance.
        let pixel = distance * (camera.fov_y * 0.5).tan() / 200.0;
        let edge = 320.0 * pixel;
        let at = Vec3::new(edge + 5.0 * pixel, distance - 500.0, 0.0);
        let bounds = Bounds::new(at, at + Vec3::new(pixel, 0.0, pixel));
        let seen = |reach: Reach| volume.seen(&Mat4::IDENTITY, bounds, reach);
        assert_eq!(seen(plain()), Seen::Outside, "{distance}");
        assert_eq!(seen(pixels(3.0)), Seen::Outside, "{distance}");
        assert_ne!(seen(pixels(5.0)), Seen::Outside, "{distance}");
    }
}

#[test]
fn a_box_that_cannot_be_tested_is_always_drawn() {
    let volume = volume(&front());
    let far = cube(Vec3::X * 9000.0, 10.0);
    assert_eq!(volume.seen(&Mat4::IDENTITY, far, plain()), Seen::Outside);
    // No box (a position that isn't a number, see `chunks`).
    assert_eq!(volume.seen(&Mat4::IDENTITY, None, plain()), Seen::Partly);
    // A placement or a reach that isn't a number.
    let broken = Mat4::from_scale(Vec3::new(f32::NAN, 1.0, 1.0));
    assert_ne!(volume.seen(&broken, far, plain()), Seen::Outside);
    let endless = Mat4::from_translation(Vec3::new(f32::INFINITY, 0.0, 0.0));
    assert_ne!(volume.seen(&endless, far, plain()), Seen::Outside);
    for reach in [
        Reach {
            pixels: f32::NAN,
            world: 0.0,
        },
        Reach {
            pixels: 0.0,
            world: f32::INFINITY,
        },
    ] {
        assert_eq!(volume.seen(&Mat4::IDENTITY, far, reach), Seen::Partly);
        assert_ne!(volume.seen(&broken, far, reach), Seen::Outside);
    }
    assert_ne!(
        volume.seen(
            &broken,
            far,
            Reach {
                pixels: 0.0,
                world: 3.0
            }
        ),
        Seen::Outside
    );
    // A camera that isn't one: everything is drawn.
    for matrix in [Mat4::ZERO, Mat4::NAN] {
        let nowhere = Volume::of_view(matrix, SIZE);
        assert_ne!(nowhere.seen(&Mat4::IDENTITY, far, plain()), Seen::Outside);
    }
    // An image without size counts as a pixel across.
    let tiny = Volume::of_view(front().view_projection(Vec2::ONE), [0, 0]);
    assert_eq!(tiny.seen(&Mat4::IDENTITY, far, plain()), Seen::Outside);
    assert_ne!(
        tiny.seen(&Mat4::IDENTITY, cube(Vec3::ZERO, 10.0), plain()),
        Seen::Outside
    );
}

/// A chunk with `triangles` and `edges` (as parts of their lists) in a
/// box of 50 cm round `middle`.
fn chunk(triangles: Range<u32>, edges: Range<u32>, middle: Vec3) -> Chunk {
    Chunk {
        triangles,
        edges,
        bounds: cube(middle, 50.0),
    }
}

/// One run.
fn one(run: Range<u32>) -> Runs {
    Runs::Some(std::iter::once(run).collect())
}

#[test]
fn chunks_in_view_are_drawn_with_neighbours_joined() {
    let volume = volume(&front());
    // Five chunks in a row along X; the view reaches 331 cm each way, so
    // the first and last are out of it.
    let row: Vec<Chunk> = (0..5u32)
        .map(|i| {
            let x = (i as f32 - 2.0) * 200.0 * 1.1;
            chunk(i * 30..(i + 1) * 30, i * 8..(i + 1) * 8, Vec3::X * x)
        })
        .collect();
    let all = Bounds::new(
        Vec3::new(-490.0, -50.0, -50.0),
        Vec3::new(490.0, 50.0, 50.0),
    );
    let of =
        |chunks: &[Chunk], part: Part| runs(&volume, &Mat4::IDENTITY, all, chunks, part, plain());
    assert_eq!(of(&row, Part::Triangles), (one(30..120), 2));
    assert_eq!(of(&row, Part::Edges), (one(8..32), 2));
    // One in the middle moved far up, out of view: two runs.
    let mut gap = row.clone();
    gap[2].bounds = cube(Vec3::Z * 5000.0, 50.0);
    assert_eq!(
        of(&gap, Part::Triangles),
        (Runs::Some(vec![30..60, 90..120]), 3)
    );
    // A chunk with nothing to draw is neither drawn nor counted.
    let mut empty = row.clone();
    empty[0].edges = 0..0;
    empty[2].edges = 16..16;
    assert_eq!(
        of(&empty, Part::Edges),
        (Runs::Some(vec![8..16, 24..32]), 1)
    );
    // A chunk without a box is always drawn.
    let mut unboxed = row.clone();
    unboxed[0].bounds = None;
    assert_eq!(of(&unboxed, Part::Triangles), (one(0..120), 1));
    // Every chunk in view though the mesh's box isn't wholly: all of it,
    // in one draw.
    assert_eq!(of(&row[1..4], Part::Triangles), (Runs::All, 0));
    // No chunk in view though the mesh's box is partly.
    let ends = [row[0].clone(), row[4].clone()];
    assert_eq!(of(&ends, Part::Triangles), (Runs::None, 2));
    // A mesh in one chunk is drawn whole when any of it may be in view.
    assert_eq!(of(&row[..1], Part::Triangles), (Runs::All, 0));
    assert_eq!(of(&[], Part::Triangles), (Runs::All, 0));
    // The mesh wholly in view, or wholly out: no chunk is looked at.
    let moved = |x: f32| {
        let model = Mat4::from_translation(Vec3::X * x) * Mat4::from_scale(Vec3::splat(0.1));
        runs(&volume, &model, all, &row, Part::Triangles, plain())
    };
    assert_eq!(moved(0.0), (Runs::All, 0));
    assert_eq!(moved(2000.0), (Runs::None, 0));
    // Without a box for the mesh, each chunk is tested by its own.
    let unknown = runs(
        &volume,
        &Mat4::IDENTITY,
        None,
        &row,
        Part::Triangles,
        plain(),
    );
    assert_eq!(unknown, (one(30..120), 2));
    // Wide edges reach back in from the chunks just outside.
    let wide = Reach {
        pixels: 400.0,
        world: 0.0,
    };
    let reached = runs(&volume, &Mat4::IDENTITY, all, &row, Part::Edges, wide);
    assert_eq!(reached, (Runs::All, 0));
}

#[test]
fn runs_give_each_part_drawn_within_the_list() {
    let read = |runs: &Runs, count: u32| {
        let mut parts = Vec::new();
        runs.each(count, |run| parts.push(run));
        parts
    };
    assert!(Runs::None.is_none());
    assert!(read(&Runs::None, 90).is_empty());
    assert_eq!(Runs::None.len(90), 0);
    assert_eq!(Runs::Some(read(&Runs::All, 90)), one(0..90));
    assert_eq!(Runs::All.len(90), 90);
    let some = Runs::Some(vec![0..30, 60..90, 120..150]);
    assert!(!some.is_none());
    assert_eq!(read(&some, 150), [0..30, 60..90, 120..150]);
    assert_eq!(some.len(150), 90);
    // A list shorter than the runs say (it never is): cut to it.
    assert_eq!(read(&some, 75), [0..30, 60..75]);
    assert_eq!(some.len(75), 45);
    assert_eq!(Runs::default(), Runs::None);
}

#[test]
fn a_pick_keeps_only_what_the_pixel_under_the_mouse_shows() {
    for camera in [front(), flat()] {
        let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
        let request = crate::PickRequest {
            view: 0,
            view_projection: camera.view_projection(size),
            pixel: [400.5, 150.5],
            size: SIZE,
        };
        let volume = Volume::of_pixel(crate::pick::pick_matrix(&request).unwrap());
        // The line of sight through that pixel.
        let ray = camera.ray_through(Vec2::new(400.5, 150.5), size);
        let seen =
            |middle: Vec3, half: f32| volume.seen(&Mat4::IDENTITY, cube(middle, half), plain());
        for distance in [20.0, 500.0, 3000.0] {
            let on_it = ray.at(distance);
            assert_ne!(seen(on_it, 5.0), Seen::Outside, "{distance}");
            // A box the line passes through off its middle.
            assert_ne!(seen(on_it + camera.right() * 4.0, 5.0), Seen::Outside);
            // Boxes beside, above and below the line, a few pixels off.
            let pixel = camera.world_per_pixel(on_it, size);
            for aside in [camera.right(), -camera.right(), camera.up(), -camera.up()] {
                // (Two centimetres more: the line slants through the box.)
                let off = on_it + aside * (7.0 + 3.0 * pixel);
                assert_eq!(seen(off, 5.0), Seen::Outside, "{distance} {aside}");
            }
        }
        // Behind the camera on the same line.
        assert_eq!(seen(ray.at(-300.0), 50.0), Seen::Outside);
        // A box round everything.
        assert_ne!(seen(Vec3::ZERO, 5000.0), Seen::Outside);
    }
}

#[test]
fn every_side_of_the_view_can_leave_a_box_out() {
    // One box past each side: each is out, for its own reason, and the
    // box in the middle is in.
    let camera = front();
    let volume = volume(&camera);
    let seen = |middle: Vec3| volume.seen(&Mat4::IDENTITY, cube(middle, 20.0), plain());
    assert_eq!(seen(Vec3::ZERO), Seen::Inside);
    for past in [
        Vec3::X * 400.0,
        Vec3::X * -400.0,
        Vec3::Z * 260.0,
        Vec3::Z * -260.0,
        Vec3::Y * -520.0,
    ] {
        assert_eq!(seen(past), Seen::Outside, "{past}");
    }
    // The far end, in a flat view (see the test of the near and far
    // ends for a perspective one).
    let flat = self::volume(&flat());
    let far = cube(Vec3::Y * 600_000.0, 20.0);
    assert_eq!(flat.seen(&Mat4::IDENTITY, far, plain()), Seen::Outside);
    assert_eq!(sizes_of(&Mat4::from_scale(Vec3::splat(-2.0))).x_axis.x, 2.0);
}

#[test]
fn the_area_objects_cover_holds_every_point_of_them_and_little_more() {
    // The screen effects are worked out for this part of the image only
    // (decision 0316), so nothing of a surface may lie outside it.
    let mut rng = Dice(77);
    let mut told = 0;
    for i in 0..4000 {
        let camera = Camera {
            ortho_height: (i % 3 == 0).then_some(500.0),
            ..Camera::looking_at(rng.point(600.0), rng.point(100.0))
        };
        let half = Vec3::new(
            rng.between(1.0, 80.0),
            rng.between(1.0, 80.0),
            rng.between(1.0, 80.0),
        );
        let centre = rng.point(150.0);
        let bounds = Bounds::new(centre - half, centre + half).unwrap();
        let model = Mat4::from_translation(rng.point(200.0))
            * Mat4::from_rotation_z(rng.between(0.0, 6.0))
            * Mat4::from_scale(Vec3::new(-1.0, rng.between(0.2, 3.0), 1.0));
        let area = volume(&camera).covers(&model, Some(bounds), SIZE, 3.0);
        assert!(area.high[0] <= SIZE[0] && area.high[1] <= SIZE[1]);
        assert!(area.low[0] <= area.high[0] && area.low[1] <= area.high[1]);
        if area == Area::whole(SIZE) {
            continue;
        }
        told += 1;
        for _ in 0..40 {
            let inside = centre + half * rng.point(1.0);
            let (at, _) = on_screen(&camera, model.transform_point3(inside));
            let (x, y) = (at.x + SIZE[0] as f32 * 0.5, SIZE[1] as f32 * 0.5 - at.y);
            // Its pixel and the three round it asked for, where they are
            // in the image.
            for (x, y) in [(x - 2.9, y - 2.9), (x + 2.9, y + 2.9)] {
                let on = x >= 0.0 && y >= 0.0 && x < SIZE[0] as f32 && y < SIZE[1] as f32;
                let held = (x as u32) >= area.low[0]
                    && (x as u32) < area.high[0]
                    && (y as u32) >= area.low[1]
                    && (y as u32) < area.high[1];
                assert!(!on || held, "{x}, {y} outside {area:?}");
            }
        }
    }
    assert!(told > 1500, "only {told} boxes had a place on screen");
}

#[test]
fn the_area_is_tight_joined_and_the_whole_image_when_it_cannot_be_told() {
    // 1.5 cm a pixel: a cube 30 cm across is 20 pixels, in the middle.
    let view = volume(&flat());
    let cube_at = |x: f32| view.covers(&Mat4::IDENTITY, cube(Vec3::X * x, 15.0), SIZE, 0.0);
    let middle = cube_at(0.0);
    assert!(middle.low[0].abs_diff(310) <= 1 && middle.high[0].abs_diff(330) <= 1);
    assert!(middle.low[1].abs_diff(190) <= 1 && middle.high[1].abs_diff(210) <= 1);
    // Two of them: the area round both.
    let both = middle.with(cube_at(150.0));
    assert_eq!(both.low, middle.low);
    assert!(both.high[0].abs_diff(430) <= 1);
    assert_eq!(both.with(middle), both);
    // Wholly out of view: no pixels.
    assert_eq!(cube_at(5_000.0).pixels(), 0);
    assert_eq!(cube_at(-5_000.0).pixels(), 0);
    assert_eq!(Area::whole(SIZE).pixels(), 640 * 400);
    // Without a box, with the camera inside it, or with numbers that
    // aren't real: everywhere.
    let whole = Area::whole(SIZE);
    let near = volume(&front());
    assert_eq!(near.covers(&Mat4::IDENTITY, None, SIZE, 0.0), whole);
    let round_camera = cube(Vec3::new(0.0, -500.0, 0.0), 50.0);
    assert_eq!(near.covers(&Mat4::IDENTITY, round_camera, SIZE, 0.0), whole);
    let broken = Mat4::from_translation(Vec3::splat(f32::NAN));
    let some = cube(Vec3::ZERO, 10.0);
    assert_eq!(near.covers(&broken, some, SIZE, 0.0), whole);
}
