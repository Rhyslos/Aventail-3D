//! Tests for clean shapes laid on a model and on the texture.

use super::super::tests::{cube, front_view};
use super::super::{DepthMap, Laying, View};
use super::*;
use crate::follow::Shape;
use crate::set::FigureRecord;
use crate::{BrushKind, Figure, FigureKind, Image, StrokeRecord};
use glam::Mat4;
use std::sync::Arc;

const RED: [u8; 4] = [200, 40, 30, 255];

fn brush() -> Brush {
    Brush {
        flow: 1.0,
        ..Default::default()
    }
}

/// A circle `half` points in radius in the middle of `view`.
fn circle(view: &View, half: f32) -> Figure {
    Figure {
        kind: FigureKind::Ellipse,
        centre: view.size * 0.5,
        half: Vec2::splat(half),
        ..Default::default()
    }
}

fn laid(on: &FigureOn<'_>, figure: &Figure, size: u32, cores: usize) -> Image {
    let mut canvas = StrokeCanvas::new(Image::new(size).unwrap());
    canvas.set_laying(Laying::Fine, 0);
    let ready = (&figure.ready(), figure.bounds());
    paint_on(&mut canvas, on, ready, (&brush(), RED), cores);
    canvas.image().clone()
}

/// How much paint `image` holds, in shares of the whole texture.
fn paint_on_it(image: &Image) -> f32 {
    let n = image.size();
    let sum: f64 = (0..n * n)
        .map(|i| f64::from(image.pixel(i % n, i / n)[3]) / 255.0)
        .sum();
    (sum / f64::from(n) / f64::from(n)) as f32
}

/// The cube's front seen from somewhat to the side and above.
fn slanting() -> View {
    let front = front_view();
    let turned = Mat4::from_rotation_z(0.7) * Mat4::from_rotation_x(0.35);
    View {
        view_projection: front.view_projection * turned.inverse(),
        eye: turned.transform_point3(front.eye),
        forward: turned.transform_vector3(front.forward),
        ..front
    }
}

#[test]
fn a_circle_is_as_big_on_the_texture_whatever_its_size() {
    let surface = cube();
    // Seen aslant it goes over the cube's edges, where the pieces' edges are
    // painted a little past, by about a texel, more or less as the texels
    // fall: 4% at 128, 3.3% at 256 and 0.9% at 512 of what it is at 1024.
    for (view, past) in [(front_view(), 0.0), (slanting(), 10.0)] {
        let on = FigureOn::Model(Target {
            surface: &surface,
            slots: &[0],
            model: Mat4::IDENTITY,
            view: &view,
            depth: None,
        });
        let figure = circle(&view, 40.0);
        let big = paint_on_it(&laid(&on, &figure, 1024, 1));
        assert!(big > 0.002, "{big}");
        for size in [128, 256, 512] {
            let small = paint_on_it(&laid(&on, &figure, size, 1));
            let most = 0.001 + past / size as f32;
            assert!((small - big).abs() / big < most, "{size}: {small} {big}");
        }
    }
}

#[test]
fn an_edge_on_the_model_is_one_texel_wide() {
    let surface = cube();
    for view in [front_view(), slanting()] {
        let on = FigureOn::Model(Target {
            surface: &surface,
            slots: &[0],
            model: Mat4::IDENTITY,
            view: &view,
            depth: None,
        });
        let image = laid(&on, &circle(&view, 40.0), 512, 1);
        // Along each row and column: nothing, a step or two, full.
        let mut widest = 0;
        for i in 0..512 {
            for across in [true, false] {
                let at = |j: u32| {
                    if across {
                        image.pixel(j, i)
                    } else {
                        image.pixel(i, j)
                    }
                };
                let soft = |a: u8| a > 8 && a < 247;
                // (Where the edge runs along the row it is long.)
                let steep = |j: u32| {
                    let beside = |k: u32| {
                        if across {
                            image.pixel(j, k)
                        } else {
                            image.pixel(k, j)
                        }
                    };
                    let (up, down) = (beside(i.max(1) - 1)[3], beside((i + 1).min(511))[3]);
                    let (left, right) = (at(j.max(1) - 1)[3], at((j + 1).min(511))[3]);
                    left.abs_diff(right) > up.abs_diff(down)
                };
                let mut run = 0;
                for j in 0..512 {
                    run = if soft(at(j)[3]) && steep(j) {
                        run + 1
                    } else {
                        0
                    };
                    widest = widest.max(run);
                }
            }
        }
        assert!((1..=2).contains(&widest), "{widest}");
    }
}

#[test]
fn one_thread_and_many_lay_the_same() {
    let surface = cube();
    let view = slanting();
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: None,
    };
    let row = Figure {
        half: Vec2::new(12.0, 30.0),
        copies: 5,
        step: Vec2::new(17.0, 3.0),
        soft: 0.3,
        ..circle(&view, 1.0)
    };
    let flat = Figure {
        centre: Vec2::splat(0.5),
        half: Vec2::new(0.4, 0.3),
        turn: 0.3,
        corner: 0.4,
        ..Default::default()
    };
    for (on, figure) in [
        (FigureOn::Model(target), row),
        (FigureOn::Texture(&surface, &[0]), flat),
    ] {
        let one = laid(&on, &figure, 512, 1);
        assert!(!one.is_empty());
        assert_eq!(one, laid(&on, &figure, 512, 5));
    }
}

#[test]
fn hidden_and_turned_away_sides_stay_bare_unless_it_paints_through() {
    let surface = cube();
    let view = front_view();
    let depth = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let mut both = Vec::new();
    for through in [false, true] {
        let target = Target {
            surface: &surface,
            slots: &[0],
            model: Mat4::IDENTITY,
            view: &view,
            depth: Some(&depth),
        };
        let figure = circle(&view, 30.0);
        let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
        let brush = Brush { through, ..brush() };
        let ready = (&figure.ready(), figure.bounds());
        paint_figure(&mut canvas, &FigureOn::Model(target), ready, &brush, RED);
        both.push(paint_on_it(canvas.image()));
    }
    // The back too, seen a little smaller from further away.
    assert!(both[1] > both[0] * 1.6, "{both:?}");
}

#[test]
fn a_flat_one_lies_on_the_pieces_only() {
    let surface = cube();
    let slots = [0];
    let on = FigureOn::Texture(&surface, &slots);
    let whole = Figure {
        centre: Vec2::splat(0.5),
        half: Vec2::splat(0.5),
        ..Default::default()
    };
    let image = laid(&on, &whole, 256, 1);
    let mut covered = crate::Coverage::new(256);
    for t in surface.triangles() {
        covered.add(t.uvs);
    }
    for y in 0..256u32 {
        for x in 0..256 {
            if covered.at(i64::from(x), i64::from(y)) {
                assert!(image.pixel(x, y)[3] > 100, "{x} {y}");
            }
        }
    }
    let other = FigureOn::Texture(&surface, &[7]);
    assert!(laid(&other, &whole, 256, 1).is_empty(), "another material");
}

fn record(view: Option<View>, figure: Figure) -> Arc<StrokeRecord> {
    let b = brush();
    Arc::new(StrokeRecord {
        kind: BrushKind::Paint,
        color: RED,
        hardness: b.hardness,
        flow: 1.0,
        through: false,
        dabs: Vec::new(),
        fills: Vec::new(),
        figures: vec![FigureRecord { figure, view }],
        tip: b.tip,
        alignment: b.alignment,
        laying: Laying::Fine,
        grain: 0.0,
        seed: 0,
        locked: false,
        form: b.form,
        picture: None,
        repeats: false,
    })
}

/// A shape moved, turned and stretched: what it kept in its own space
/// paints what was painted in the world.
#[test]
fn a_kept_one_is_laid_again_the_same_and_as_clean_at_another_size() {
    let surface = cube();
    let model = Mat4::from_translation(Vec3::new(30.0, -20.0, 10.0))
        * Mat4::from_rotation_z(0.4)
        * Mat4::from_scale(Vec3::new(1.2, 0.8, 1.0));
    let view = slanting();
    let depth = DepthMap::of(&surface, model, &view);
    let figure = Figure {
        half: Vec2::new(35.0, 20.0),
        turn: 0.5,
        corner: 0.3,
        ..Figure {
            kind: FigureKind::Rectangle,
            ..circle(&view, 1.0)
        }
    };
    let target = Target {
        surface: &surface,
        slots: &[0],
        model,
        view: &view,
        depth: Some(&depth),
    };
    let kept = record(view.in_space_of(&model), figure.clone());
    assert!(kept.is_valid());
    let shape = Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    for size in [128, 256, 1024] {
        let now = laid(&FigureOn::Model(target), &figure, size, 1);
        let again = crate::resize::repaint(&[Arc::clone(&kept)], size, &shape).unwrap();
        assert!(!now.is_empty());
        let mut off = 0;
        for i in 0..size * size {
            let (a, b) = (
                now.pixel(i % size, i / size),
                again.pixel(i % size, i / size),
            );
            off = off.max(a[3].abs_diff(b[3]));
        }
        assert!(off <= 3, "{size}: {off}");
    }
}

#[test]
fn a_resized_layer_has_clean_edges() {
    let surface = cube();
    let shape = Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let view = slanting();
    let kept = vec![record(Some(view), circle(&view, 45.0))];
    let mut layer = crate::Layer::paint("P", crate::resize::repaint(&kept, 256, &shape).unwrap());
    layer.strokes = kept.clone();
    let mut set = crate::TextureSet::new(256).unwrap();
    set.layers.push(layer);
    let bigger = crate::resize::resized(&set, 1024, &[shape]).unwrap();
    let there = bigger.layers[0].image().unwrap();
    let right = crate::resize::repaint(&kept, 1024, &shape).unwrap();
    assert_eq!(there, &right);
}

#[test]
fn a_place_past_the_views_edge_is_hidden_as_well() {
    // The cube's front, the view's middle slid off beside it: places on the
    // cube then lie left of the view.
    let surface = cube();
    let front = front_view();
    let view = View {
        view_projection: Mat4::from_translation(Vec3::new(-3.0, 0.0, 0.0)) * front.view_projection,
        flat: front.flat,
        ..front
    };
    let at = Vec3::new(0.0, 49.0, 50.0);
    let back = view.screen(at).unwrap().0;
    assert!(back.x < 0.0, "{back}");
    let near = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    assert!(near.visible(back, view.distance(at)), "no telling");
    let reach = (back, view.size);
    let far = DepthMap::reaching(&surface, Mat4::IDENTITY, &view, &[], reach);
    assert!(!far.visible(back, view.distance(at)));
    let front = at * Vec3::new(1.0, -1.0, 1.0) - Vec3::Y;
    assert!(far.visible(view.screen(front).unwrap().0, view.distance(front)));
}

/// How long shapes as big as the model take: run with
/// `cargo test --release -p paint figure_speed -- --ignored --nocapture`.
#[test]
#[ignore = "a timing, not a test"]
#[allow(clippy::print_stdout)]
fn figure_speed() {
    let surface = cube();
    let view = slanting();
    let depth = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: Some(&depth),
    };
    let lasso = |i: i32| {
        let a = i as f32 * 0.015;
        Vec2::from_angle(a) * (0.8 + 0.2 * (a * 9.0).sin())
    };
    let lasso = FigureKind::Polygon(Arc::new((0..418).map(lasso).collect()));
    for kind in [FigureKind::Rectangle, FigureKind::Ellipse, lasso] {
        let figure = Figure {
            kind,
            ..circle(&view, view.size.y * 0.5)
        };
        for size in [2048, 4096] {
            let start = std::time::Instant::now();
            let image = laid(&FigureOn::Model(target), &figure, size, 8);
            println!(
                "{size} {:.60} {:.0} ms, {:.0}% of the texture",
                format!("{:?}", figure.kind),
                start.elapsed().as_secs_f64() * 1e3,
                paint_on_it(&image) * 100.0
            );
        }
    }
}

#[test]
fn a_shape_is_laid_through_a_stencil() {
    use crate::stroke::{Stencil, Through};
    let (surface, view) = (cube(), front_view());
    let on = FigureOn::Model(Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: None,
    });
    let figure = circle(&view, 40.0);
    let whole = paint_on_it(&laid(&on, &figure, 512, 1));
    // Its left half lets paint through.
    let two = [[255; 4], [0, 0, 0, 255]].concat();
    let mut stencil = Stencil::new(2, 1, two).unwrap();
    (stencil.centre, stencil.scale) = (view.size * 0.5, 100.0);
    let mut shares = Vec::new();
    for turned_round in [false, true] {
        let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
        canvas.set_laying(Laying::Fine, 0);
        canvas.set_through(Some(Through {
            stencil: Arc::new(stencil.clone()),
            turned_round,
        }));
        let ready = (&figure.ready(), figure.bounds());
        paint_on(&mut canvas, &on, ready, (&brush(), RED), 1);
        shares.push(paint_on_it(canvas.image()) / whole);
    }
    // (It runs from white to black in the middle.)
    assert!(shares.iter().all(|s| (s - 0.5).abs() < 0.02), "{shares:?}");
}
