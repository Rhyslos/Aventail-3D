//! Tests for painting strokes on a shape.

use super::*;
use crate::brush::Brush;
use crate::surface::PaintSurface;
use mesh::PrimitiveKind;

/// A right-handed view matrix looking from `eye` at `target`.
pub(super) fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        glam::Vec4::new(s.x, u.x, -f.x, 0.0),
        glam::Vec4::new(s.y, u.y, -f.y, 0.0),
        glam::Vec4::new(s.z, u.z, -f.z, 0.0),
        glam::Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

/// A right-handed perspective (depth 0 to 1).
pub(super) fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let h = 1.0 / (fov_y * 0.5).tan();
    let w = h / aspect;
    let r = far / (near - far);
    Mat4::from_cols(
        glam::Vec4::new(w, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, h, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, r, -1.0),
        glam::Vec4::new(0.0, 0.0, r * near, 0.0),
    )
}

/// A camera 400 cm in front of the cube (looking along +Y at its front),
/// in a 400 × 400 view.
fn front_view() -> View {
    let eye = Vec3::new(0.0, -400.0, 50.0);
    let target = Vec3::new(0.0, 0.0, 50.0);
    let view = look_at(eye, target, Vec3::Z);
    let projection = perspective(0.8, 1.0, 1.0, 5000.0);
    View {
        view_projection: projection * view,
        size: Vec2::splat(400.0),
        eye,
        forward: Vec3::Y,
        flat: false,
    }
}

pub(super) fn cube() -> PaintSurface {
    PaintSurface::of(&PrimitiveKind::Cube.standard().mesh())
}

/// Every painted texel's place in the texture (x, y), and the triangles'
/// normals (by which side of the cube) they were painted through.
pub(super) fn painted(image: &Image) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for y in 0..image.size() {
        for x in 0..image.size() {
            if image.pixel(x, y)[3] > 0 {
                out.push((x, y));
            }
        }
    }
    out
}

/// Which side of the cube each painted texel belongs to, from the cube's
/// own UVs: the side whose UV triangle holds it.
fn sides_painted(surface: &PaintSurface, image: &Image) -> BTreeSet<[i32; 3]> {
    let size = image.size() as f32;
    let mut sides = BTreeSet::new();
    for (x, y) in painted(image) {
        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
        for t in surface.triangles() {
            let texel = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
            if let Some(w) = barycentric(p, texel)
                && w.iter().all(|v| *v >= -0.02)
            {
                sides.insert(t.normal.round().as_ivec3().to_array());
            }
        }
    }
    sides
}

fn dab_at(view: &View, world: Vec3, radius: f32) -> Dab {
    let (screen, _) = view.screen(world).unwrap();
    // How big the dab is on the surface: the world size of a point there.
    let one = view.screen(world + Vec3::X).unwrap().0;
    let per_point = 1.0 / one.distance(screen).max(1e-6);
    Dab {
        strength: 1.0,
        angle: 0.0,
        way: Vec3::ZERO,
        seed: 0,
        screen,
        world,
        radius,
        world_radius: radius * per_point,
    }
}

fn paint(surface: &PaintSurface, view: &View, depth: bool, brush: &Brush, at: Vec3) -> Image {
    let map = DepthMap::of(surface, Mat4::IDENTITY, view);
    let target = Target {
        surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view,
        depth: depth.then_some(&map),
    };
    let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
    paint_dab(&mut canvas, &target, brush, &dab_at(view, at, brush.radius));
    canvas.image().clone()
}

#[test]
fn a_dab_paints_the_side_it_lands_on() {
    let surface = cube();
    let view = front_view();
    let brush = Brush {
        radius: 20.0,
        color: [255, 0, 0, 255],
        ..Brush::default()
    };
    let image = paint(&surface, &view, true, &brush, Vec3::new(0.0, -50.0, 50.0));
    assert!(!painted(&image).is_empty());
    let sides = sides_painted(&surface, &image);
    assert_eq!(sides, BTreeSet::from([[0, -1, 0]]), "only the front");
    // Its middle is painted at full strength in its colour.
    let (x, y) = painted(&image)[painted(&image).len() / 2];
    assert_eq!(image.pixel(x, y)[0], 255);
}

#[test]
fn a_big_dab_on_several_threads_paints_as_on_one() {
    // A big chalk dab over an edge of the cube (two sides, many tiles) on
    // a 1024 px texture: shared out over four threads, and on one.
    let surface = cube();
    let view = front_view();
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: Some(&map),
    };
    let brush = Brush {
        radius: 120.0,
        tip: crate::Tip::Chalk,
        color: [10, 200, 90, 255],
        hardness: 0.4,
        ..Brush::default()
    };
    let dab = dab_at(&view, Vec3::new(30.0, -50.0, 80.0), brush.radius);
    let mut images = Vec::new();
    for cores in [1, 4] {
        let mut base = Image::new(1024).unwrap();
        base.set_pixel(500, 500, [1, 2, 3, 255]);
        let mut canvas = StrokeCanvas::new(base);
        paint_dab_on(&mut canvas, &target, &brush, &dab, cores);
        // A second, overlapping dab keeps the larger cover either way.
        paint_dab_on(
            &mut canvas,
            &target,
            &brush,
            &dab_at(&view, Vec3::new(10.0, -50.0, 70.0), 80.0),
            cores,
        );
        images.push((canvas.image().clone(), canvas.touched()));
    }
    assert!(images[0].1.len() > 20, "many tiles: {}", images[0].1.len());
    assert_eq!(images[0].1, images[1].1);
    let size = images[0].0.size();
    for y in 0..size {
        for x in 0..size {
            assert_eq!(
                images[0].0.pixel(x, y),
                images[1].0.pixel(x, y),
                "({x}, {y})"
            );
        }
    }
}

#[test]
fn a_dab_on_an_edge_paints_both_sides_of_the_seam() {
    let surface = cube();
    // Looking at the front right edge from the front right.
    let eye = Vec3::new(300.0, -300.0, 50.0);
    let view = View {
        view_projection: perspective(0.8, 1.0, 1.0, 5000.0)
            * look_at(eye, Vec3::new(0.0, 0.0, 50.0), Vec3::Z),
        size: Vec2::splat(400.0),
        eye,
        forward: (Vec3::new(0.0, 0.0, 50.0) - eye).normalize(),
        flat: false,
    };
    let brush = Brush {
        radius: 25.0,
        ..Brush::default()
    };
    let image = paint(&surface, &view, true, &brush, Vec3::new(50.0, -50.0, 50.0));
    let sides = sides_painted(&surface, &image);
    assert!(sides.contains(&[0, -1, 0]), "the front: {sides:?}");
    assert!(sides.contains(&[1, 0, 0]), "the right side: {sides:?}");
}

#[test]
fn hidden_and_far_sides_are_left_alone_unless_painting_through() {
    let surface = cube();
    let view = front_view();
    // A huge dab over the whole cube: the front only.
    let brush = Brush {
        radius: 400.0,
        ..Brush::default()
    };
    let image = paint(&surface, &view, true, &brush, Vec3::new(0.0, -50.0, 50.0));
    let sides = sides_painted(&surface, &image);
    assert!(!sides.contains(&[0, 1, 0]), "not the back: {sides:?}");
    // Painting through: the back too.
    let through = Brush {
        through: true,
        ..brush
    };
    let image = paint(&surface, &view, true, &through, Vec3::new(0.0, -50.0, 50.0));
    let sides = sides_painted(&surface, &image);
    assert!(sides.contains(&[0, 1, 0]), "the back: {sides:?}");
}

#[test]
fn overlapping_dabs_in_one_stroke_dont_pile_up() {
    let surface = cube();
    let view = front_view();
    let brush = Brush {
        radius: 20.0,
        flow: 0.5,
        color: [0, 0, 0, 255],
        ..Brush::default()
    };
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: Some(&map),
    };
    let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
    let at = Vec3::new(0.0, -50.0, 50.0);
    for _ in 0..5 {
        paint_dab(&mut canvas, &target, &brush, &dab_at(&view, at, 20.0));
    }
    let image = canvas.image();
    let alphas: Vec<u8> = painted(image)
        .iter()
        .map(|&(x, y)| image.pixel(x, y)[3])
        .collect();
    assert!(alphas.iter().all(|a| *a <= 128), "half flow stays half");
    // A second stroke builds up.
    let mut again = StrokeCanvas::new(image.clone());
    paint_dab(&mut again, &target, &brush, &dab_at(&view, at, 20.0));
    let (x, y) = painted(image)
        .into_iter()
        .max_by_key(|&(x, y)| image.pixel(x, y)[3])
        .unwrap();
    assert!(again.image().pixel(x, y)[3] > 180);
}

#[test]
fn the_eraser_takes_paint_away() {
    let mut base = Image::new(64).unwrap();
    base.set_pixel(3, 3, [10, 20, 30, 255]);
    let mut canvas = StrokeCanvas::new(base);
    let eraser = Brush {
        kind: BrushKind::Erase,
        ..Brush::default()
    };
    canvas.cover(3, 3, 1.0, &eraser);
    assert_eq!(canvas.image().pixel(3, 3)[3], 0);
    assert_eq!(canvas.touched().len(), 1);
}

#[test]
fn only_the_texture_sets_slots_are_painted() {
    let surface = cube();
    let view = front_view();
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let target = Target {
        surface: &surface,
        slots: &[3],
        model: Mat4::IDENTITY,
        view: &view,
        depth: Some(&map),
    };
    let mut canvas = StrokeCanvas::new(Image::new(64).unwrap());
    let brush = Brush::default();
    paint_dab(
        &mut canvas,
        &target,
        &brush,
        &dab_at(&view, Vec3::new(0.0, -50.0, 50.0), 20.0),
    );
    assert!(canvas.image().is_empty());
}

#[test]
fn dabs_are_spaced_along_the_path() {
    let mut since = None;
    let first = dabs_along(Vec2::ZERO, Vec2::new(10.0, 0.0), 4.0, &mut since);
    assert_eq!(
        first,
        vec![Vec2::ZERO, Vec2::new(4.0, 0.0), Vec2::new(8.0, 0.0)]
    );
    // The next move carries on from where the last dab was.
    let next = dabs_along(Vec2::new(10.0, 0.0), Vec2::new(13.0, 0.0), 4.0, &mut since);
    assert_eq!(next, vec![Vec2::new(12.0, 0.0)]);
    // A tiny move adds nothing.
    assert!(dabs_along(Vec2::new(13.0, 0.0), Vec2::new(13.5, 0.0), 4.0, &mut since).is_empty());
}

#[test]
fn a_placed_and_mirrored_shape_is_painted_where_it_is() {
    let surface = cube();
    let view = front_view();
    // The cube moved 200 cm to the right and mirrored left to right.
    let model = Mat4::from_translation(Vec3::new(200.0, 0.0, 0.0))
        * Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    let map = DepthMap::of(&surface, model, &view);
    let target = Target {
        surface: &surface,
        slots: &[0],
        model,
        view: &view,
        depth: Some(&map),
    };
    let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
    let brush = Brush::default();
    paint_dab(
        &mut canvas,
        &target,
        &brush,
        &dab_at(&view, Vec3::new(200.0, -50.0, 50.0), 20.0),
    );
    assert!(!canvas.image().is_empty(), "painted where the cube is now");
}

#[test]
fn the_depth_maps_neighbourhood_is_worked_out_right() {
    // The table made once matches looking round each spot.
    let surface = cube();
    let view = front_view();
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    for y in 0..map.height {
        for x in 0..map.width {
            let table = map.farthest[y * map.width + x];
            let looked = map.farthest_around(x as i64, y as i64);
            assert!(
                table == looked || (table.is_infinite() && looked.is_infinite()),
                "({x}, {y})"
            );
        }
    }
    // Off the map, the spots along its edge still count.
    assert!(map.visible(Vec2::new(-0.5, -0.5), 0.0));
}

#[test]
fn the_depth_map_sees_the_front() {
    let surface = cube();
    let view = front_view();
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let (near, far) = (Vec3::new(0.0, -50.0, 50.0), Vec3::new(0.0, 50.0, 50.0));
    let (front, _) = view.screen(near).unwrap();
    assert!(map.visible(front, view.distance(near)));
    assert!(
        !map.visible(front, view.distance(far)),
        "the back is behind the front"
    );
}

/// Effect brushes on the canvas (decision 0186).
mod effects {
    use super::super::*;
    use crate::{Brush, BrushKind, Image};
    use std::sync::Arc;

    fn halves(size: u32) -> Image {
        // Left half red, right half blue.
        let mut image = Image::new(size).unwrap();
        for y in 0..size {
            for x in 0..size {
                let c = if x < size / 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                };
                image.set_pixel(x, y, c);
            }
        }
        image
    }

    fn brush(kind: BrushKind) -> Brush {
        Brush {
            kind,
            flow: 1.0,
            ..Brush::default()
        }
    }

    #[test]
    fn blur_and_blend_mix_neighbours_and_leave_flat_colour_alone() {
        for kind in [BrushKind::Blur, BrushKind::Blend] {
            let mut canvas = StrokeCanvas::new(halves(64));
            canvas.cover(32, 10, 1.0, &brush(kind));
            canvas.cover(5, 10, 1.0, &brush(kind));
            let edge = canvas.image().pixel(32, 10);
            assert!(edge[0] > 0 && edge[2] > 0, "{kind:?} mixes: {edge:?}");
            assert_eq!(canvas.image().pixel(5, 10), [255, 0, 0, 255]);
        }
    }

    #[test]
    fn hue_shift_turns_the_hue() {
        let mut canvas = StrokeCanvas::new(halves(64));
        let shift = Brush {
            hue_shift: 1.0 / 3.0,
            ..brush(BrushKind::HueShift)
        };
        canvas.cover(5, 5, 1.0, &shift);
        // Red a third of the way round is green.
        assert_eq!(canvas.image().pixel(5, 5), [0, 255, 0, 255]);
    }

    #[test]
    fn clone_copies_from_its_offset_and_projection_from_the_picture() {
        let mut canvas = StrokeCanvas::new(halves(64));
        canvas.set_source(Source::Offset(40, 0));
        canvas.cover(5, 5, 1.0, &brush(BrushKind::Clone));
        assert_eq!(canvas.image().pixel(5, 5), [0, 0, 255, 255]);
        // Out of the texture: nothing.
        canvas.cover(50, 5, 1.0, &brush(BrushKind::Clone));
        assert_eq!(canvas.image().pixel(50, 5), [0, 0, 255, 255]);
        let stencil = Stencil {
            width: 2,
            height: 2,
            rgba: Arc::new([9, 9, 9, 255].repeat(4)),
            centre: Vec2::new(100.0, 100.0),
            scale: 10.0,
        };
        let mut canvas = StrokeCanvas::new(halves(64));
        canvas.set_source(Source::Stencil(Arc::new(stencil)));
        let projection = brush(BrushKind::Projection);
        canvas.cover_at(5, 5, 1.0, &projection, Some(Vec2::new(105.0, 95.0)));
        assert_eq!(canvas.image().pixel(5, 5), [9, 9, 9, 255]);
        // Outside the picture, nothing changes.
        canvas.cover_at(6, 5, 1.0, &projection, Some(Vec2::new(500.0, 500.0)));
        assert_eq!(canvas.image().pixel(6, 5), [255, 0, 0, 255]);
        // Flat: the picture stretched over the texture.
        canvas.cover(7, 5, 1.0, &projection);
        assert_eq!(canvas.image().pixel(7, 5), [9, 9, 9, 255]);
    }

    #[test]
    fn smudge_lays_the_colour_it_carries() {
        let mut canvas = StrokeCanvas::new(halves(64));
        let picked = canvas.average(5.0, 5.0, 3.0);
        assert_eq!(picked, [255, 0, 0, 255]);
        canvas.set_carried(picked);
        canvas.cover(50, 5, 1.0, &brush(BrushKind::Smudge));
        assert_eq!(canvas.image().pixel(50, 5), [255, 0, 0, 255]);
        assert_eq!(
            BrushKind::from_index(BrushKind::Clone.index()),
            Some(BrushKind::Clone)
        );
        assert!(BrushKind::Blur.is_effect() && !BrushKind::Paint.is_effect());
    }
}

/// How long dabs take on a 4K texture (not part of the normal run:
/// `cargo test --release -p paint dab_speed -- --ignored --nocapture`).
#[test]
#[ignore = "a timing, run by hand"]
fn dab_speed() {
    let surface = cube();
    let view = front_view();
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: Some(&map),
    };
    for radius in [10.0, 40.0, 150.0] {
        for cores in [1, 8] {
            let brush = Brush {
                radius,
                color: [200, 40, 40, 255],
                ..Brush::default()
            };
            let mut canvas = StrokeCanvas::new(Image::new(4096).unwrap());
            let start = std::time::Instant::now();
            let count = 20;
            for i in 0..count {
                let x = -30.0 + 60.0 * i as f32 / count as f32;
                let dab = dab_at(&view, Vec3::new(x, -50.0, 50.0), radius);
                paint_dab_on(&mut canvas, &target, &brush, &dab, cores);
            }
            let took = start.elapsed();
            println!(
                "radius {radius:>5} pt, {cores} cores: {:.2} ms a dab, {} tiles",
                took.as_secs_f64() * 1000.0 / count as f64,
                canvas.touched().len()
            );
        }
    }
}

/// The cube with every UV moved `by` (whole squares or not).
fn cube_moved(by: Vec2) -> PaintSurface {
    let mut m = PrimitiveKind::Cube.standard().mesh();
    let faces: Vec<_> = m.faces().map(|(f, _)| f).collect();
    mesh::uvs::transform_uvs(&mut m, &faces, &[], glam::Affine2::from_translation(by));
    PaintSurface::of(&m)
}

#[test]
fn uvs_past_the_square_paint_where_the_texture_repeats() {
    let view = front_view();
    let brush = Brush {
        radius: 20.0,
        color: [255, 0, 0, 255],
        ..Brush::default()
    };
    let at = Vec3::new(0.0, -50.0, 50.0);
    let home = paint(&cube(), &view, true, &brush, at);
    // The same UVs a whole square (and two) to the right, as a trim strip
    // running along its row: the same texels.
    for by in [Vec2::new(1.0, 0.0), Vec2::new(-2.0, 0.0)] {
        let moved = paint(&cube_moved(by), &view, true, &brush, at);
        assert_eq!(painted(&moved), painted(&home), "{by}");
    }
}

#[test]
fn a_stroke_kept_to_rows_leaves_the_others_alone() {
    let surface = cube();
    let view = front_view();
    let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: Some(&map),
    };
    let brush = Brush {
        radius: 60.0,
        color: [255, 0, 0, 255],
        ..Brush::default()
    };
    let at = Vec3::new(0.0, -50.0, 50.0);
    let mut free = StrokeCanvas::new(Image::new(256).unwrap());
    paint_dab(&mut free, &target, &brush, &dab_at(&view, at, brush.radius));
    let rows: Vec<u32> = painted(free.image()).iter().map(|(_, y)| *y).collect();
    let (lo, hi) = (*rows.iter().min().unwrap(), *rows.iter().max().unwrap());
    let middle = (lo + hi) / 2;
    let mut kept = StrokeCanvas::new(Image::new(256).unwrap());
    kept.keep_to_rows(Some(middle..hi + 1));
    paint_dab(&mut kept, &target, &brush, &dab_at(&view, at, brush.radius));
    let kept_rows: Vec<u32> = painted(kept.image()).iter().map(|(_, y)| *y).collect();
    assert!(!kept_rows.is_empty());
    assert!(kept_rows.iter().all(|y| (middle..=hi).contains(y)));
    // Back to every row.
    kept.keep_to_rows(None);
    paint_dab(&mut kept, &target, &brush, &dab_at(&view, at, brush.radius));
    assert!(painted(kept.image()).iter().any(|(_, y)| *y < middle));
}

/// A camera looking at the cube's front from `degrees` off to the side
/// (turned round the up axis), 400 cm away.
pub(super) fn side_view(degrees: f32) -> View {
    let a = degrees.to_radians();
    let target = Vec3::new(0.0, -50.0, 50.0);
    let eye = target + Vec3::new(a.sin(), -a.cos(), 0.0) * 400.0;
    let projection = perspective(0.8, 1.0, 1.0, 5000.0);
    View {
        view_projection: projection * look_at(eye, target, Vec3::Z),
        size: Vec2::splat(400.0),
        eye,
        forward: (target - eye).normalize(),
        flat: false,
    }
}

/// A dab at `world`, `world_radius` across on the surface, its screen
/// radius measured upright (along Z, which no side view shortens).
pub(super) fn sized_on(view: &View, world: Vec3, world_radius: f32) -> Dab {
    let (screen, _) = view.screen(world).unwrap();
    let up = view.screen(world + Vec3::Z * world_radius).unwrap().0;
    Dab {
        strength: 1.0,
        angle: 0.0,
        way: Vec3::ZERO,
        seed: 0,
        screen,
        world,
        radius: up.distance(screen),
        world_radius,
    }
}

fn paint_aligned(view: &View, alignment: Alignment, at: Vec3, world_radius: f32) -> Image {
    let surface = cube();
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view,
        depth: None,
    };
    let brush = Brush {
        hardness: 1.0,
        color: [255, 0, 0, 255],
        alignment,
        ..Brush::default()
    };
    let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
    paint_dab(
        &mut canvas,
        &target,
        &brush,
        &sized_on(view, at, world_radius),
    );
    canvas.image().clone()
}

/// The painted texels' box: width over height (the longer over the
/// shorter).
fn stretch(image: &Image) -> f32 {
    let texels = painted(image);
    assert!(!texels.is_empty());
    let (x0, x1) = (
        texels.iter().map(|t| t.0).min().unwrap(),
        texels.iter().map(|t| t.0).max().unwrap(),
    );
    let (y0, y1) = (
        texels.iter().map(|t| t.1).min().unwrap(),
        texels.iter().map(|t| t.1).max().unwrap(),
    );
    let (w, h) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
    w.max(h) / w.min(h)
}

/// How many painted texels lie on the side of the cube facing `normal`.
pub(super) fn texels_on(image: &Image, normal: [i32; 3]) -> usize {
    texels_on_at_least(image, normal, 1)
}

/// How many texels painted at least `alpha` lie on the side facing
/// `normal`.
fn texels_on_at_least(image: &Image, normal: [i32; 3], alpha: u8) -> usize {
    let surface = cube();
    let size = image.size() as f32;
    painted(image)
        .into_iter()
        .filter(|(x, y)| image.pixel(*x, *y)[3] >= alpha)
        .filter(|(x, y)| {
            let p = Vec2::new(*x as f32 + 0.5, *y as f32 + 0.5);
            surface.triangles().iter().any(|t| {
                let texel = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
                t.normal.round().as_ivec3().to_array() == normal
                    && barycentric(p, texel).is_some_and(|w| w.iter().all(|v| *v >= -0.02))
            })
        })
        .count()
}

#[test]
fn a_camera_dab_stretches_on_a_turned_surface_and_a_surface_dab_does_not() {
    // Seen 70° from straight on, a dab round on screen is about three
    // times as long as it is high on the surface.
    let view = side_view(70.0);
    let middle = Vec3::new(0.0, -50.0, 50.0);
    let camera = stretch(&paint_aligned(&view, Alignment::Camera, middle, 12.0));
    assert!(camera > 2.0, "camera stretches: {camera}");
    for alignment in [Alignment::Planar, Alignment::Wrap, Alignment::Uv] {
        let ratio = stretch(&paint_aligned(&view, alignment, middle, 12.0));
        assert!(ratio < 1.25, "{alignment:?} stays round: {ratio}");
    }
    // Straight on, every way paints the same round dab.
    let front = side_view(0.0);
    for alignment in Alignment::ALL {
        let ratio = stretch(&paint_aligned(&front, alignment, middle, 12.0));
        assert!(ratio < 1.15, "{alignment:?} straight on: {ratio}");
    }
}

#[test]
fn a_wrapped_dab_bends_round_an_edge_and_a_planar_one_fades() {
    // A dab near the front's right edge, seen from in front and a little
    // to the right, so the right side is in view too.
    let view = side_view(35.0);
    let near_edge = Vec3::new(44.0, -50.0, 50.0);
    let right = [1, 0, 0];
    // Fully painted texels on the side: the wrapped dab reaches round the
    // edge at full strength, the planar one fades as the side leaves its
    // flat.
    let wrap = paint_aligned(&view, Alignment::Wrap, near_edge, 16.0);
    let planar = paint_aligned(&view, Alignment::Planar, near_edge, 16.0);
    let (w, p) = (
        texels_on_at_least(&wrap, right, 250),
        texels_on_at_least(&planar, right, 250),
    );
    assert!(w > 0, "wraps onto the side");
    assert!(w > p * 2, "wrap {w}, planar {p}");
    // Round a square edge, a planar dab leaves the side alone: no streaks
    // down it (a review found them).
    let any = texels_on(&planar, right);
    assert!(any <= 4, "planar painted {any} texels on the side");
}

#[test]
fn a_uv_dab_stays_round_in_the_texture_and_stops_at_a_seam() {
    let view = side_view(35.0);
    let near_edge = Vec3::new(44.0, -50.0, 50.0);
    let image = paint_aligned(&view, Alignment::Uv, near_edge, 16.0);
    let texels = painted(&image);
    // Its middle's texel: the front's UVs where the dab lands.
    let surface = cube();
    let size = image.size() as f32;
    let front = surface
        .triangles()
        .iter()
        .find_map(|t| {
            let ([a, b, c], gap) = super::on_triangle(&t.points, near_edge)?;
            (gap < 1e-3 && a >= 0.0 && b >= 0.0 && c >= 0.0).then(|| {
                let uv = t.uvs[0] * a + t.uvs[1] * b + t.uvs[2] * c;
                (
                    Vec2::new(uv.x * size, (1.0 - uv.y) * size),
                    super::texels_per_unit(
                        &t.points,
                        &t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size)),
                    ),
                )
            })
        })
        .unwrap();
    let radius = 16.0 * front.1;
    for (x, y) in &texels {
        let d = Vec2::new(*x as f32 + 0.5, *y as f32 + 0.5).distance(front.0);
        assert!(
            d <= radius + 1.5,
            "({x}, {y}) is {d} from the middle, radius {radius}"
        );
    }
    // The right side lies elsewhere in the texture: a seam stops it.
    let camera = paint_aligned(&view, Alignment::Camera, near_edge, 16.0);
    assert!(
        texels_on(&camera, [1, 0, 0]) > 0,
        "the camera's dab crosses the seam"
    );
}

#[test]
fn every_alignment_paints_the_same_middle() {
    // Whatever the way, the texel under the dab's middle is painted.
    let view = side_view(30.0);
    let middle = Vec3::new(0.0, -50.0, 50.0);
    let counts: Vec<usize> = Alignment::ALL
        .into_iter()
        .map(|a| painted(&paint_aligned(&view, a, middle, 10.0)).len())
        .collect();
    assert!(counts.iter().all(|c| *c > 50), "{counts:?}");
}

#[test]
fn blurring_along_a_seam_leaves_the_pieces_whole_and_apart() {
    // The painter's review (R5, R18): the empty texels beside a piece were
    // taken in as see-through paint, so its edge fell from 255 to 151, 132
    // and 119 in three passes and the seam opened; Blend took in the colour
    // of the piece 8 texels away.
    let square = |face: u32, x0: f32, x1: f32| {
        let corner = |(x, y): (f32, f32)| Vec2::new(x / 256.0, y / 256.0);
        let t = [
            [(x0, 10.0), (x1, 10.0), (x1, 200.0)],
            [(x0, 10.0), (x1, 200.0), (x0, 200.0)],
        ];
        t.map(|t| crate::surface::PaintTriangle {
            points: t.map(|(x, y)| Vec3::new(x, y, 0.0)),
            uvs: t.map(corner),
            normal: Vec3::Z,
            slot: 0,
            face,
            corners: t.map(|(x, y)| face * 4 + u32::from(x > x0) + 2 * u32::from(y > 10.0)),
        })
    };
    let surface =
        PaintSurface::from_triangles([square(0, 20.0, 100.0), square(1, 108.0, 200.0)].concat());
    let map = std::sync::Arc::new(crate::PieceMap::of([(&surface, &[0u32][..])], 256));
    let (red, blue) = ([200, 40, 40, 255], [20, 40, 220, 255]);
    let mut start = Image::new(256).unwrap();
    for i in 0..256 * 256 {
        let (x, y) = (i % 256, i / 256);
        match map.at(x, y) {
            0 => {}
            piece if piece == map.at(60, 100) => start.set_pixel(x, y, red),
            _ => start.set_pixel(x, y, blue),
        }
    }
    for kind in [BrushKind::Blur, BrushKind::Blend, BrushKind::Smudge] {
        let brush = Brush {
            kind,
            flow: 1.0,
            hardness: 1.0,
            ..Brush::default()
        };
        let mut image = start.clone();
        for _ in 0..5 {
            let mut canvas = StrokeCanvas::new(image);
            canvas.set_pieces(std::sync::Arc::clone(&map));
            let picked = canvas.average(99.5, 120.0, 3.0);
            canvas.set_carried(picked);
            for i in 0..40 * 20u32 {
                canvas.cover(85 + i % 15, 100 + i / 15, 1.0, &brush);
            }
            image = canvas.image().clone();
        }
        assert!(image == start, "{kind:?}: one colour stays as it is");
    }
    // What is see-through on the piece itself still blurs into the rest.
    start.set_pixel(97, 120, [0; 4]);
    let mut canvas = StrokeCanvas::new(start);
    canvas.set_pieces(map);
    let blur = Brush {
        kind: BrushKind::Blur,
        flow: 1.0,
        ..Brush::default()
    };
    canvas.cover(98, 120, 1.0, &blur);
    let edge = canvas.image().pixel(98, 120);
    assert!((200..255).contains(&edge[3]), "{edge:?}");
}

#[test]
fn what_stands_in_front_hides_what_is_behind_it_and_nothing_else() {
    let view = front_view();
    let surface = cube();
    let small = mesh::Primitive::Cube(mesh::CubeParams {
        size: Vec3::splat(20.0),
        ..Default::default()
    })
    .mesh();
    let at = |place: Vec3| Mat4::from_translation(place);
    let seen = |others: &[(&mesh::Mesh, Mat4)], x: f32| {
        let map = DepthMap::among(&surface, Mat4::IDENTITY, &view, others);
        let spot = Vec3::new(x, -50.0, 50.0);
        map.visible(view.screen(spot).unwrap().0, view.distance(spot))
    };
    assert!(seen(&[], 0.0));
    let front = (&small, at(Vec3::new(0.0, -120.0, 40.0)));
    assert!(!seen(&[front], 0.0) && seen(&[front], 30.0));
    // Behind it, inside it, to its side, behind the camera, or placed out
    // of all sense: in nobody's way.
    for place in [
        Vec3::new(0.0, 200.0, 40.0),
        Vec3::new(0.0, 0.0, 40.0),
        Vec3::new(160.0, -120.0, 40.0),
        Vec3::new(0.0, -900.0, 40.0),
        Vec3::splat(f32::NAN),
        Vec3::splat(1e30),
    ] {
        assert!(seen(&[(&small, at(place))], 0.0), "{place}");
    }
    // Reaching from in front of the shape to behind the camera.
    let long = Mat4::from_translation(Vec3::new(0.0, -300.0, 40.0))
        * Mat4::from_scale(Vec3::new(1.0, 20.0, 1.0));
    assert!(seen(&[(&small, long)], 40.0));
}

/// How long it takes to see heavy shapes standing in front: `cargo test -p
/// paint --release depth_speed -- --ignored --nocapture`.
#[test]
#[ignore = "a timing"]
fn depth_speed() {
    let view = front_view();
    let surface = cube();
    for n in [100u32, 400, 800] {
        let ball = mesh::Primitive::Sphere(mesh::SphereParams {
            radius: 40.0,
            sides: 2 * n,
            rings: n,
        })
        .mesh();
        let place = Mat4::from_translation(Vec3::new(0.0, -120.0, 0.0));
        for _ in 0..3 {
            let start = std::time::Instant::now();
            let map = DepthMap::among(&surface, Mat4::IDENTITY, &view, &[(&ball, place)]);
            let took = start.elapsed().as_secs_f64() * 1e3;
            assert!(!map.visible(Vec2::splat(200.0), 350.0));
            println!("{} polygons in front: {took:.1} ms", ball.face_count());
        }
    }
}
