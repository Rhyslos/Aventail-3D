//! Tests for dabs that vary and have a form, laid on shapes: on seams, on
//! mirror painting's other side, painted again, and in colours of their own.

use super::*;
use crate::brush::{Brush, BrushKind, Laying};
use crate::flat::{FlatDab, paint_flat_dab};
use crate::form::{Form, Grain, Turns, Vary};
use crate::image::Image;
use crate::set::{DabRecord, StrokeRecord};
use crate::stroke::tests::{cube, front_view, look_at, perspective};
use crate::stroke::{Dab, StrokeCanvas, View, paint_dabs};
use crate::{Alignment, Outline, PaintSurface, Tip, TipPicture};
use glam::Mat4;
use sculpt::alpha::{Made, made};
use std::sync::Arc;

const SIZE: u32 = 1024;

fn leaf() -> Arc<TipPicture> {
    Arc::new(TipPicture::new(made(Made::Leaf)))
}

fn hard(tip: Tip, form: Form) -> Brush {
    Brush {
        tip,
        form,
        hardness: 1.0,
        seed: 4,
        ..Brush::default()
    }
}

/// A place on the cube's front, across and up from its middle.
fn on_front(x: f32, z: f32) -> Vec3 {
    let view = front_view();
    let facing = -view.forward;
    facing * 50.0 + facing.cross(Vec3::Z) * x + Vec3::Z * z
}

fn job<'a>(
    surface: &'a PaintSurface,
    view: &'a View,
    brush: Brush,
    (world, way): (Vec3, Vec3),
    (radius, seed): (f32, u32),
) -> DabJob<'a> {
    let (screen, depth) = view.screen(world).unwrap();
    let per_point = view
        .unproject(screen + Vec2::X, depth)
        .unwrap()
        .distance(world);
    DabJob {
        target: Target {
            surface,
            slots: &[0],
            model: Mat4::IDENTITY,
            view,
            depth: None,
        },
        brush: Brush {
            radius: radius / per_point,
            ..brush
        },
        dab: Dab {
            screen,
            world,
            radius: radius / per_point,
            world_radius: radius,
            strength: 1.0,
            angle: 0.0,
            way,
            seed,
            lean: Vec2::ZERO,
            mirrored: false,
            gone: seed as f32 * 0.4,
            sprout: crate::Sprout::None,
        },
        laying: Laying::Fine,
    }
}

fn painted(jobs: &[DabJob<'_>], picture: Option<Arc<TipPicture>>, size: u32) -> Image {
    let mut canvas = StrokeCanvas::new(Image::new(size).unwrap());
    canvas.set_laying(Laying::Fine, jobs[0].brush.seed);
    canvas.set_tip(picture);
    paint_dabs(&mut canvas, jobs);
    canvas.image().clone()
}

fn texels(image: &Image) -> Vec<(u32, u32, [u8; 4])> {
    (0..image.size())
        .flat_map(|y| (0..image.size()).map(move |x| (x, y)))
        .map(|(x, y)| (x, y, image.pixel(x, y)))
        .filter(|(.., p)| p[3] > 0)
        .collect()
}

fn much(image: &Image) -> f32 {
    texels(image)
        .iter()
        .map(|(.., p)| f32::from(p[3]) / 255.0)
        .sum()
}

#[test]
fn a_moved_dab_goes_round_the_edge_as_far_as_it_is_moved() {
    let (surface, view) = (cube(), front_view());
    let right = on_front(1.0, 0.0) - on_front(0.0, 0.0);
    // 10 from the edge and moved 30 across: 20 round the corner.
    let at = on_front(40.0, 50.0);
    let landing = {
        let normal = -view.forward;
        let (triangle, centre) = land(&surface, Mat4::IDENTITY, at, 5.0, normal).unwrap();
        Landing {
            triangle,
            centre,
            across: right,
            down: -Vec3::Z,
        }
    };
    let (there, across) = walk(&surface, Mat4::IDENTITY, &landing, Vec2::new(30.0, 5.0));
    let back = view.forward;
    let wanted = on_front(50.0, 45.0) + back * 20.0;
    assert!(there.distance(wanted) < 1e-2, "{there} not {wanted}");
    assert!(across.distance(back) < 1e-3, "{across}");
    // Not moved: where it was.
    let (still, _) = walk(&surface, Mat4::IDENTITY, &landing, Vec2::ZERO);
    assert_eq!(still, landing.centre);
    // Past an open shape's rim it goes on along the flat there.
    let open = PaintSurface::from_triangles(vec![surface.triangles()[landing.triangle]]);
    let alone = Landing {
        triangle: 0,
        ..landing
    };
    let (out, _) = walk(&open, Mat4::IDENTITY, &alone, Vec2::new(30.0, 0.0));
    assert!(out.distance(at + right * 30.0) < 1e-2, "{out}");
    // Far round a shape, and with broken numbers: somewhere, not for ever.
    let far = walk(&surface, Mat4::IDENTITY, &landing, Vec2::new(9e3, 7e3));
    assert!(far.0.is_finite() && far.0.length() < 200.0, "{far:?}");
    let _ = walk(&surface, Mat4::IDENTITY, &landing, Vec2::splat(f32::NAN));
}

#[test]
fn the_same_stroke_varies_the_same_and_another_doesnt() {
    let (surface, view) = (cube(), front_view());
    let form = Form {
        vary: Vary::from_array([0.6, 1.0, 0.5, 0.5, 0.2, 0.2, 0.2]),
        ..Form::default()
    };
    let right = on_front(1.0, 0.0) - on_front(0.0, 0.0);
    let stroke = |seed: u32| {
        let brush = Brush {
            seed,
            ..hard(Tip::Picture, form)
        };
        let jobs: Vec<_> = (0..12)
            .map(|i| {
                let at = on_front(-30.0 + i as f32 * 5.0, 50.0);
                job(&surface, &view, brush, (at, right), (6.0, i))
            })
            .collect();
        painted(&jobs, Some(leaf()), SIZE)
    };
    let first = stroke(4);
    assert!(much(&first) > 500.0);
    assert!(first == stroke(4), "the same");
    assert!(first != stroke(5), "another");
}

/// A record of dabs on the cube, and them as painted.
fn kept_and_painted(brush: Brush, alignment: Alignment) -> (Arc<StrokeRecord>, Image) {
    let (surface, view) = (cube(), front_view());
    let brush = Brush { alignment, ..brush };
    let picture = (brush.tip == Tip::Picture).then(leaf);
    let way = (on_front(1.0, 0.35) - on_front(0.0, 0.0)).normalize();
    let jobs: Vec<_> = (0..9)
        .map(|i| {
            let at = on_front(-30.0 + i as f32 * 6.0, 40.0 + i as f32 * 2.1);
            job(&surface, &view, brush, (at, way), (8.0, i))
        })
        .collect();
    let record = StrokeRecord {
        kind: brush.kind,
        color: brush.color,
        hardness: brush.hardness,
        flow: brush.flow,
        through: false,
        dabs: jobs
            .iter()
            .map(|j| DabRecord {
                at: j.dab.world,
                toward: view.toward_camera(j.dab.world),
                radius: 8.0,
                strength: 1.0,
                way,
                mirrored: false,
                lean: Vec2::ZERO,
                sprout: crate::Sprout::None,
            })
            .collect(),
        fills: Vec::new(),
        figures: Vec::new(),
        tip: brush.tip,
        alignment,
        laying: Laying::Fine,
        grain: brush.grain,
        seed: brush.seed,
        locked: false,
        form: brush.form,
        picture: picture.as_ref().map(|p| Arc::clone(p.alpha())),
        repeats: false,
    };
    // (How far it had gone is worked out from the record.)
    let gone: Vec<f32> = record.gone().collect();
    let jobs: Vec<_> = (jobs.into_iter().zip(gone))
        .map(|(mut j, gone)| {
            j.dab.gone = gone;
            j
        })
        .collect();
    let image = painted(&jobs, picture, SIZE);
    (Arc::new(record), image)
}

/// How much of the paint of `a` and `b` differs clearly.
fn differs(a: &Image, b: &Image) -> f32 {
    let (mut off, mut all) = (0.0, 0.0);
    for y in 0..a.size() {
        for x in 0..a.size() {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            if p[3] > 0 || q[3] > 0 {
                all += 1.0;
                off += f32::from(u8::from(p[3].abs_diff(q[3]) > 60));
            }
        }
    }
    off / f32::max(all, 1.0)
}

#[test]
fn formed_strokes_are_painted_again_as_they_were() {
    let surface = cube();
    let shape = crate::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let vary = Vary::from_array([0.4, 0.7, 0.4, 0.3, 0.1, 0.1, 0.2]);
    let forms = [
        Form {
            roundness: 0.3,
            angle: 25.0,
            ..Form::default()
        },
        Form {
            turns: Turns::Fixed,
            vary,
            ..Form::default()
        },
        Form {
            vary,
            ..Form::default()
        },
    ];
    for alignment in Alignment::ALL {
        for tip in Tip::ALL {
            for form in forms {
                let (record, was) = kept_and_painted(hard(tip, form), alignment);
                let again = crate::resize::repaint(&[record], SIZE, &shape).unwrap();
                let off = differs(&was, &again);
                // (Seen from the camera, dabs stretch a little less flat on.)
                let most = if alignment == Alignment::Camera {
                    0.12
                } else {
                    0.012
                };
                assert!(off < most, "{alignment:?} {tip:?} {form:?}: {off}");
            }
        }
    }
}

#[test]
fn another_texture_size_gets_the_same_dabs() {
    let surface = cube();
    let shape = crate::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let form = Form {
        vary: Vary::from_array([0.5, 1.0, 0.6, 0.2, 0.1, 0.0, 0.2]),
        ..Form::default()
    };
    let (record, _) = kept_and_painted(hard(Tip::Picture, form), Alignment::Wrap);
    let at = |size: u32| crate::resize::repaint(std::slice::from_ref(&record), size, &shape);
    let (small, big) = (at(512).unwrap(), at(2048).unwrap());
    // Each texel of the small one beside those it stands for.
    let (mut off, mut all) = (0.0f32, 0.0f32);
    for y in 0..512 {
        for x in 0..512 {
            let a = f32::from(small.pixel(x, y)[3]);
            let b: f32 = (0..16)
                .map(|i| f32::from(big.pixel(x * 4 + i % 4, y * 4 + i / 4)[3]))
                .sum::<f32>()
                / 16.0;
            all += a.max(b);
            off += (a - b).abs();
        }
    }
    assert!(off / all < 0.12, "{}", off / all);
}

#[test]
fn the_other_side_of_the_model_is_a_mirror_image() {
    // A leaf stamped left of the middle and its reflection: every texel's
    // place on the shape reflected has as much.
    let (surface, view) = (cube(), front_view());
    let right = (on_front(1.0, 0.0) - on_front(0.0, 0.0)).normalize();
    let reflect = |v: Vec3| v - right * 2.0 * v.dot(right);
    let brush = hard(
        Tip::Picture,
        Form {
            angle: 30.0,
            vary: Vary::from_array([0.3, 0.5, 0.3, 0.0, 0.0, 0.0, 0.0]),
            ..Form::default()
        },
    );
    let way = (right + Vec3::Z * 0.4).normalize();
    let at = on_front(-25.0, 55.0);
    let one = job(&surface, &view, brush, (at, way), (12.0, 3));
    let mirror = Mat4::from_cols(
        reflect(Vec3::X).extend(0.0),
        reflect(Vec3::Y).extend(0.0),
        reflect(Vec3::Z).extend(0.0),
        glam::Vec4::W,
    );
    let across = View {
        view_projection: view.view_projection * mirror,
        eye: reflect(view.eye),
        forward: reflect(view.forward),
        ..view
    };
    let mut other = job(
        &surface,
        &across,
        brush,
        (reflect(at), reflect(way)),
        (12.0, 3),
    );
    other.dab.mirrored = true;
    let image = |job| painted(&[job], Some(leaf()), SIZE);
    let (a, b) = (image(one), image(other));
    assert!(much(&a) > 300.0);
    // The front is one square piece of the texture: found by its places.
    let place = |x: u32, y: u32| {
        let uv = Vec2::new(
            (x as f32 + 0.5) / SIZE as f32,
            1.0 - (y as f32 + 0.5) / SIZE as f32,
        );
        let i = crate::flat::triangle_at(&surface, uv)?;
        let t = &surface.triangles()[i];
        let w = crate::surface::barycentric(uv, t.uvs)?;
        Some(t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2])
    };
    let find = |p: Vec3| {
        surface.triangles().iter().find_map(|t| {
            let (w, off) = crate::stroke::on_triangle(&t.points, p)?;
            let uv = t.uvs[0] * w[0] + t.uvs[1] * w[1] + t.uvs[2] * w[2];
            (off < 1e-3 && w.iter().all(|w| *w >= -1e-4)).then(|| {
                let at = Vec2::new(uv.x, 1.0 - uv.y) * SIZE as f32;
                (at.x as u32, at.y as u32)
            })
        })
    };
    let (mut off, mut all) = (0, 0);
    for (x, y, p) in texels(&a) {
        let Some((u, v)) = place(x, y).and_then(|p| find(reflect(p))) else {
            continue;
        };
        all += 1;
        // (Between texels: the nearest of those round it.)
        let near = (0..9)
            .map(|i| (u + i % 3, v + i / 3))
            .map(|(u, v)| b.pixel(u.saturating_sub(1), v.saturating_sub(1))[3].abs_diff(p[3]))
            .min();
        off += u32::from(near.unwrap_or(255) > 60);
    }
    assert!(all > 300 && off * 50 < all, "{off} of {all}");
}

#[test]
fn a_picture_runs_on_across_a_seam() {
    // A stamp over the cube's upright edge, whose two sides lie apart on the
    // texture: as much paint as on the flat, and none of it blurred.
    let (surface, view) = (cube(), front_view());
    let brush = hard(
        Tip::Picture,
        Form {
            turns: Turns::Fixed,
            ..Form::default()
        },
    );
    let right = (on_front(1.0, 0.0) - on_front(0.0, 0.0)).normalize();
    let all = |at: Vec3| {
        // Seen from beyond the corner, so both sides are in view.
        let eye = Vec3::Z * 50.0 + (right - view.forward).normalize() * 300.0;
        let look = look_at(eye, Vec3::Z * 50.0, Vec3::Z);
        let lens = perspective(0.6, 1.0, 1.0, 5000.0);
        let corner = View {
            view_projection: lens * look,
            size: Vec2::splat(800.0),
            eye,
            forward: (Vec3::Z * 50.0 - eye).normalize(),
            flat: false,
        };
        painted(
            &[job(&surface, &corner, brush, (at, right), (14.0, 0))],
            Some(leaf()),
            SIZE,
        )
    };
    let (flat, over) = (all(on_front(25.0, 50.0)), all(on_front(50.0, 50.0)));
    let (a, b) = (much(&flat), much(&over));
    // (Both pieces are painted a hair past their edge.)
    assert!((a - b).abs() < a * 0.07, "{a} on the flat, {b} on the seam");
    // Its edges are as sharp: as few texels half covered.
    let soft = |image: &Image| {
        let half = |p: &[u8; 4]| (30..225).contains(&p[3]);
        texels(image).iter().filter(|(.., p)| half(p)).count() as f32
    };
    assert!(soft(&over) < soft(&flat) * 1.15);
}

#[test]
fn dabs_of_their_own_colours_lie_on_top_of_each_other() {
    let (surface, view) = (cube(), front_view());
    let right = on_front(1.0, 0.0) - on_front(0.0, 0.0);
    let brush = Brush {
        color: [120, 150, 70, 255],
        ..hard(
            Tip::Round,
            Form {
                vary: Vary {
                    lightness: 0.6,
                    hue: 0.2,
                    ..Vary::default()
                },
                ..Form::default()
            },
        )
    };
    let dab = |x: f32, seed| {
        job(
            &surface,
            &view,
            brush,
            (on_front(x, 50.0), right),
            (10.0, seed),
        )
    };
    let first = painted(&[dab(-6.0, 0)], None, SIZE);
    let last = painted(&[dab(6.0, 1)], None, SIZE);
    let both = painted(&[dab(-6.0, 0), dab(6.0, 1)], None, SIZE);
    let colour = |i: &Image| {
        let mut all: Vec<_> = texels(i).into_iter().map(|t| t.2).collect();
        all.sort_unstable();
        all[all.len() / 2]
    };
    assert_ne!(colour(&first), colour(&last));
    // Where the last lies in full it is as it is alone; elsewhere the first.
    let mut mixed = 0;
    for (x, y, p) in texels(&both) {
        let (a, b) = (first.pixel(x, y), last.pixel(x, y));
        if b[3] == 255 {
            assert_eq!(p, b);
        } else if b[3] == 0 {
            assert_eq!(p, a);
        } else if a[3] == 255 {
            // The last one's edge over the first: between the two, whole.
            assert_eq!(p[3], 255);
            mixed += usize::from(p != a && p != b);
        }
    }
    assert!(mixed > 5, "{mixed}");
    // The realism channels lay their own value, whatever the colours do.
    let jobs = [dab(-6.0, 0), dab(6.0, 1)];
    let mut canvas = StrokeCanvas::new(Image::new(SIZE).unwrap());
    canvas.set_laying(Laying::Fine, 4);
    let ready = crate::ReadyDabs::new(&jobs, SIZE);
    ready.paint(&mut canvas, Some([90, 90, 90, 255]));
    assert!(
        texels(canvas.image())
            .iter()
            .all(|(.., p)| p[..3] == [90; 3])
    );
}

#[test]
fn many_threads_give_what_one_does() {
    let (surface, view) = (cube(), front_view());
    let right = on_front(1.0, 0.0) - on_front(0.0, 0.0);
    let form = Form {
        vary: Vary::from_array([0.4, 1.0, 0.8, 0.3, 0.3, 0.3, 0.3]),
        ..Form::default()
    };
    let jobs: Vec<_> = (0..20)
        .map(|i| {
            let at = on_front(-30.0 + i as f32 * 3.0, 50.0);
            job(
                &surface,
                &view,
                hard(Tip::Picture, form),
                (at, right),
                (15.0, i),
            )
        })
        .collect();
    let on = |cores| {
        let mut canvas = StrokeCanvas::new(Image::new(2048).unwrap());
        canvas.set_laying(Laying::Fine, 4);
        canvas.set_tip(Some(leaf()));
        crate::stroke::ReadyDabs::on(&jobs, 2048, (cores, &[])).paint(&mut canvas, None);
        canvas.image().clone()
    };
    assert!(on(1) == on(5));
}

#[test]
fn flat_dabs_vary_too_and_mirror() {
    let surface = cube();
    let t = surface.triangles()[0];
    let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
    let brush = hard(
        Tip::Picture,
        Form {
            roundness: 0.6,
            vary: Vary::from_array([0.5, 0.6, 0.2, 0.0, 0.0, 0.0, 0.0]),
            ..Form::default()
        },
    );
    let paint = |dab: FlatDab, brush: &Brush| {
        let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
        canvas.set_laying(Laying::Fine, 4);
        canvas.set_tip(Some(leaf()));
        paint_flat_dab(&mut canvas, &surface, &[0], brush, &dab);
        canvas.image().clone()
    };
    let at = Vec2::new(uv.x, 1.0 - uv.y) * 512.0;
    let dab = |seed| FlatDab {
        seed,
        angle: 0.5,
        ..FlatDab::at(at, 14.0)
    };
    assert!(paint(dab(1), &brush) == paint(dab(1), &brush));
    assert!(paint(dab(1), &brush) != paint(dab(2), &brush));
    // On a texture that repeats, the flipped one is the mirror image.
    let whole = |dab: FlatDab| {
        let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
        canvas.set_laying(Laying::Fine, 4);
        canvas.set_tip(Some(leaf()));
        crate::flat::paint_wrapped_dab(&mut canvas, &brush, &dab);
        canvas.image().clone()
    };
    let one = FlatDab {
        angle: 0.5,
        seed: 6,
        ..FlatDab::at(Vec2::new(60.0, 100.0), 20.0)
    };
    let other = FlatDab {
        centre: Vec2::new(196.0, 100.0),
        angle: std::f32::consts::PI - 0.5,
        mirrored: true,
        ..one
    };
    let (a, b) = (whole(one), whole(other));
    assert!(much(&a) > 100.0);
    for (x, y, p) in texels(&a) {
        let q = b.pixel(255 - x, y);
        assert!(p[3].abs_diff(q[3]) <= 2, "{x} {y}: {p:?} {q:?}");
    }
}

#[test]
fn effect_brushes_have_the_tips_shape() {
    // Stripes, blurred with a flat brush: only under it.
    let (surface, view) = (cube(), front_view());
    let right = (on_front(1.0, 0.0) - on_front(0.0, 0.0)).normalize();
    let mut stripes = Image::new(SIZE).unwrap();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let v = if (x + y) / 6 % 2 == 0 { 255 } else { 0 };
            stripes.set_pixel(x, y, [v, v, v, 255]);
        }
    }
    let changed = |kind: BrushKind, form: Form| {
        let brush = Brush {
            kind,
            ..hard(Tip::Square, form)
        };
        let jobs: Vec<_> = (0..4)
            .map(|i| {
                let at = on_front(i as f32 * 0.5, 50.0);
                job(&surface, &view, brush, (at, right), (10.0, i))
            })
            .collect();
        let mut canvas = StrokeCanvas::new(stripes.clone());
        canvas.set_laying(Laying::Fine, 4);
        paint_dabs(&mut canvas, &jobs);
        let out = canvas.image();
        (0..SIZE)
            .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
            .filter(|(x, y)| out.pixel(*x, *y) != stripes.pixel(*x, *y))
            .count() as f32
    };
    let flat = Form {
        roundness: 0.25,
        ..Form::default()
    };
    for kind in [
        BrushKind::Blur,
        BrushKind::Blend,
        BrushKind::Smudge,
        BrushKind::HueShift,
        BrushKind::Erase,
    ] {
        let (whole, less) = (changed(kind, Form::default()), changed(kind, flat));
        // (Grey has no hue to shift.)
        if kind == BrushKind::HueShift {
            continue;
        }
        assert!(whole > 500.0, "{kind:?}: {whole}");
        let share = less / whole;
        assert!((0.15..0.6).contains(&share), "{kind:?}: {share}");
    }
}

#[test]
fn an_outline_on_the_shape_is_where_the_paint_ends() {
    let (surface, view) = (cube(), front_view());
    let right = (on_front(1.0, 0.0) - on_front(0.0, 0.0)).normalize();
    let form = Form {
        roundness: 0.25,
        angle: 30.0,
        vary: Vary::from_array([1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]),
        ..Form::default()
    };
    for alignment in [Alignment::Wrap, Alignment::Planar, Alignment::Uv] {
        for tip in [Tip::Square, Tip::Round, Tip::Picture] {
            let brush = Brush {
                alignment,
                ..hard(tip, form)
            };
            let picture = leaf();
            let at = on_front(0.0, 50.0);
            let job = job(&surface, &view, brush, (at, right), (12.0, 0));
            let line = Outline::of(&job, SIZE, false, Some(&picture));
            let length: f32 = line
                .edge
                .iter()
                .flat_map(|l| l.windows(2))
                .map(|p| p[0].distance(p[1]))
                .sum();
            // Round about 24 by 6: 60 for the box, 51 for the oval.
            let wanted = match tip {
                Tip::Square => 57.0..62.0,
                Tip::Round => 48.0..53.0,
                _ => 25.0..60.0,
            };
            assert!(wanted.contains(&length), "{alignment:?} {tip:?}: {length}");
            for p in line.edge.iter().flatten() {
                let far = p.distance(at);
                assert!(far < 12.6 && far > 2.0, "{alignment:?} {tip:?}: {far}");
            }
            assert!(line.core.is_empty());
        }
    }
}

#[test]
fn grain_can_be_coarser_and_finer() {
    let form = |much: f32| Form {
        grain: Grain {
            much,
            ..Grain::default()
        },
        ..Form::default()
    };
    let (surface, view) = (cube(), front_view());
    let right = on_front(1.0, 0.0) - on_front(0.0, 0.0);
    let chalk = |much: f32, wide: f32| {
        let brush = Brush {
            grain: wide,
            hardness: 0.3,
            ..hard(Tip::Chalk, form(much))
        };
        painted(
            &[job(
                &surface,
                &view,
                brush,
                (on_front(0.0, 50.0), right),
                (14.0, 0),
            )],
            None,
            SIZE,
        )
    };
    assert!(much(&chalk(0.0, 2.0)) > much(&chalk(0.5, 2.0)) * 1.1);
    assert!(chalk(0.5, 1.0) != chalk(0.5, 4.0));
}
