//! Tests for dabs that grow from their stroke: which does what, the order
//! they are laid in, and that a foot never leaves the stroke.

use super::*;
use crate::flat::{FlatDab, paint_flat_dab, paint_wrapped_dab};
use crate::form::{Form, Vary, flat_outline};
use crate::image::Image;
use crate::stroke::tests::{cube, front_view};
use crate::stroke::{Dab, DabJob, StrokeCanvas, Target, View, paint_dabs};
use crate::{Alignment, Laying, PaintSurface, Trail};
use glam::{Mat4, Vec3};
use sculpt::Alpha;
use sculpt::alpha::{Made, made};
use std::sync::Arc;

fn leaf() -> Arc<TipPicture> {
    Arc::new(TipPicture::new(made(Made::Leaf)))
}

/// A brush of leaves, each just like the others.
fn leaves(grow: Grow) -> Brush {
    Brush {
        tip: Tip::Picture,
        hardness: 1.0,
        spacing: 0.3,
        seed: 3,
        form: Form {
            grow: Some(grow),
            ..Form::default()
        },
        ..Brush::default()
    }
    .with_foot(Some(&leaf()))
}

fn sprouts(grow: Grow, stroke: u32, count: u32) -> Vec<Sprout> {
    (0..count).map(|n| grow.sprout(stroke, n)).collect()
}

#[test]
fn as_many_lie_on_top_as_asked_for_and_the_others_take_the_sides_in_turn() {
    for stroke in [0u32, 1, 7, 1 << 20] {
        for (over, wanted) in [
            (0.0, 0),
            (0.1, 40),
            (0.25, 100),
            (0.5, 200),
            (0.75, 300),
            (1.0, 400),
        ] {
            let grow = Grow {
                over,
                ..Grow::default()
            };
            let all = sprouts(grow, stroke, 400);
            let on_top = all.iter().filter(|s| **s == Sprout::Over).count();
            assert_eq!(on_top, wanted, "{stroke} {over}");
            let mut sides = all.iter().filter(|s| **s != Sprout::Over);
            let first = sides.next();
            let mut last = first;
            for side in sides {
                assert_ne!(Some(side), last, "in turn: {stroke} {over}");
                last = Some(side);
            }
        }
    }
    // About one in four: one in each four, not always the same of them.
    let all = sprouts(Grow::default(), 5, 80);
    let places: Vec<usize> = (all.chunks(4))
        .map(|run| run.iter().position(|s| *s == Sprout::Over).unwrap())
        .collect();
    assert!((0..4).all(|p| places.contains(&p)), "{places:?}");
    // Another stroke has them elsewhere, the same one in the same places.
    assert_eq!(all, sprouts(Grow::default(), 5, 80));
    assert_ne!(all, sprouts(Grow::default(), 6, 80));
}

#[test]
fn one_side_only_has_some_on_top_too() {
    for (side, sprout) in [(Side::Left, Sprout::Left), (Side::Right, Sprout::Right)] {
        let grow = Grow {
            side,
            ..Grow::default()
        };
        let all = sprouts(grow, 2, 40);
        assert_eq!(all.iter().filter(|s| **s == Sprout::Over).count(), 10);
        assert_eq!(all.iter().filter(|s| **s == sprout).count(), 30);
        assert_eq!(grow.sides(), [sprout]);
    }
    // Odd numbers do no harm.
    for over in [f32::NAN, -1.0, 7.0, 1e-9, 0.9999] {
        let grow = Grow {
            over,
            ..Grow::default()
        };
        sprouts(grow, 1, 50);
        grow.sprout(9, u32::MAX);
    }
}

#[test]
fn numbers_and_names_go_with_each_other() {
    for side in Side::ALL {
        assert_eq!(Side::from_index(side.index()), Some(side));
    }
    for sprout in Sprout::ALL {
        assert_eq!(Sprout::from_index(sprout.index()), Some(sprout));
    }
    assert_eq!((Side::from_index(3), Sprout::from_index(5)), (None, None));
}

#[test]
fn one_on_top_is_laid_once_those_under_it_are_and_nothing_changes_after() {
    for spacing in [0.05, 0.3, 0.6, 2.0] {
        let brush = Brush {
            spacing,
            ..leaves(Grow::default())
        };
        let mut order = Order::default();
        let mut laid = Vec::new();
        for n in 0..60 {
            let before = laid.clone();
            order.found(&brush, n, &mut laid);
            assert_eq!(laid[..before.len()], before, "only ever more");
        }
        order.end(Some(60), &mut laid);
        // Each once, and the last at the end.
        let mut all: Vec<i32> = laid.iter().map(|l| l.0).collect();
        assert_eq!(laid.last(), Some(&(60, Sprout::End)));
        all.sort_unstable();
        assert_eq!(all, (0..=60).collect::<Vec<_>>());
        let place = |n: i32| laid.iter().position(|l| l.0 == n).unwrap();
        for (n, sprout) in &laid {
            if *sprout != Sprout::Over {
                continue;
            }
            // Those before it, and those whose feet are under it: a leaf is
            // nearly as long as the brush is wide.
            let under = (0.95 / spacing) as i32;
            for other in (0..=(n + under).min(59)).filter(|o| o != n) {
                let top = laid[place(other)].1 == Sprout::Over;
                assert!(
                    top || place(other) < place(*n),
                    "{spacing}: {other} is laid over {n}"
                );
            }
        }
    }
    // A brush that doesn't grow lays each as it comes, and none at the end.
    let plain = Brush::default();
    let mut order = Order::default();
    let mut laid = Vec::new();
    (0..5).for_each(|n| order.found(&plain, n, &mut laid));
    order.end(None, &mut laid);
    assert_eq!(laid, (0..5).map(|n| (n, Sprout::None)).collect::<Vec<_>>());
}

/// Where the foot of a dab lies, from the stroke, along it and down across
/// it, in the brush's radii.
fn foot_at(brush: &Brush, by: &Varied) -> (Vec2, Vec2) {
    let (sin, cos) = by.turn.sin_cos();
    let (up, right) = (Vec2::new(cos, -sin), Vec2::new(sin, cos));
    let at = brush.foot.at;
    let foot = by.place + (right * at.x + up * at.y * brush.form.roundness) * by.size;
    // The way it grows from there.
    let (sin, cos) = (by.turn + brush.foot.turned).sin_cos();
    (foot, Vec2::new(cos, -sin))
}

#[test]
fn the_foot_stays_on_the_stroke_however_a_dab_varies_and_it_points_outward() {
    let pictures = [Made::Leaf, Made::Grass, Made::Splatter, Made::Chip];
    for picture in pictures.map(|m| TipPicture::new(made(m))) {
        let mut brush = leaves(Grow::default()).with_foot(Some(&picture));
        brush.form.vary = Vary::from_array([1.0, 1.0, 2.0, 1.0, 0.0, 0.0, 0.0]);
        brush.form.roundness = 0.7;
        for dab in 0..200 {
            for sprout in [Sprout::Left, Sprout::Right, Sprout::Over, Sprout::End] {
                let by = brush.varied(dab, sprout);
                let (foot, way) = foot_at(&brush, &by);
                assert!(foot.length() < 1e-5, "{sprout:?}: {foot}");
                // Along the stroke, and, left being up, out of it.
                let out = (-way.y).atan2(way.x).to_degrees();
                let wanted = match sprout {
                    Sprout::Left => 5.0..95.1,
                    Sprout::Right => -95.1..-5.0,
                    Sprout::Over => -60.0..60.0,
                    _ => -0.01..0.01,
                };
                assert!(wanted.contains(&out), "{sprout:?}: {out}");
            }
        }
    }
}

#[test]
fn angle_and_turns_say_nothing_while_it_grows() {
    let mut brush = leaves(Grow::default());
    let before = brush.varied(4, Sprout::Left);
    brush.form.angle = 77.0;
    brush.form.turns = Turns::Fixed;
    assert_eq!(brush.varied(4, Sprout::Left), before);
    assert_eq!((brush.turns(), brush.turned()), (Turns::Stroke, 0.0));
    assert!(brush.waits_for_a_way() && !brush.minds_the_lean());
    // Only a picture grows, and not what a smudge carries.
    for (tip, kind) in [
        (Tip::Round, BrushKind::Paint),
        (Tip::Square, BrushKind::Paint),
        (Tip::Picture, BrushKind::Smudge),
        (Tip::Picture, BrushKind::SeamBlend),
    ] {
        let other = Brush { tip, kind, ..brush };
        assert!(other.growing().is_none());
        assert_eq!((other.turns(), other.turned()), (Turns::Fixed, 77.0));
    }
    // A round brush that was one of leaves is as plain as ever.
    let mut round = leaves(Grow::default());
    round.tip = Tip::Round;
    assert!(!round.has_form());
}

#[test]
fn every_picture_has_paint_at_its_foot_and_none_behind_it() {
    let hold = |picture: &TipPicture| {
        let foot = picture.foot();
        let level = picture.level(0.01, 1.0);
        let way = Vec2::from_angle(std::f32::consts::FRAC_PI_2 + foot.turned);
        let most = |from: i32, to: i32| {
            let steps = (from..=to).map(|i| foot.at + way * i as f32 * 0.01);
            steps.map(|p| picture.read(p, level)).fold(0.0, f32::max)
        };
        // (A crack's end is round, and reaches a little behind its root.)
        (most(0, 6), most(-40, -8))
    };
    for kind in [Made::Leaf, Made::Grass, Made::Crack] {
        let (on, behind) = hold(&TipPicture::new(made(kind)));
        assert!(on > 0.5 && behind < 0.05, "{kind:?}: {on} {behind}");
    }
    // A splash is thrown from where its drop landed.
    let (on, _) = hold(&TipPicture::new(made(Made::Splatter)));
    assert!(on > 0.5, "{on}");
    // One's own: the middle of the bottom of what is in it, whatever is left
    // empty round it.
    let mut values = vec![0u8; 100 * 60];
    for y in 10..40 {
        values[y * 100 + 30..y * 100 + 70].fill(255);
    }
    let own = TipPicture::new(Arc::new(Alpha::new(100, 60, values, "Mine").unwrap()));
    let foot = own.foot();
    // (60 high in a square of 100: from 20 down, the 40th row's end.)
    assert!((foot.at - Vec2::new(0.0, -0.2)).abs().max_element() < 1e-5);
    let (on, behind) = hold(&own);
    assert!(on > 0.5 && behind < 0.05, "{on} {behind}");
    assert_eq!(foot.turned, 0.0);
}

fn dabs(
    canvas: &mut StrokeCanvas,
    (surface, view): (&PaintSurface, &View),
    brush: &Brush,
    dabs: &[(Vec3, Vec3, Sprout, bool)],
) {
    let jobs: Vec<_> = (dabs.iter().enumerate())
        .map(|(n, (world, way, sprout, mirrored))| {
            let (screen, _) = view.screen(*world).unwrap();
            let next = view.screen(*world + *way).unwrap().0;
            let per_point = 1.0 / (next - screen).length();
            DabJob {
                target: Target {
                    surface,
                    slots: &[0],
                    model: Mat4::IDENTITY,
                    view,
                    depth: None,
                },
                brush: Brush {
                    radius: 10.0 / per_point,
                    ..*brush
                },
                dab: Dab {
                    screen,
                    world: *world,
                    radius: 10.0 / per_point,
                    world_radius: 10.0,
                    strength: 1.0,
                    angle: (next - screen).to_angle(),
                    way: *way,
                    seed: n as u32,
                    lean: Vec2::ZERO,
                    mirrored: *mirrored,
                    gone: 0.0,
                    sprout: *sprout,
                },
                laying: Laying::Fine,
            }
        })
        .collect();
    paint_dabs(canvas, &jobs);
}

/// The places on `surface` that `canvas` has paint on.
fn painted_places(canvas: &StrokeCanvas, surface: &PaintSurface) -> Vec<Vec3> {
    let image = canvas.image();
    let n = image.size();
    let mut out = Vec::new();
    for y in 0..n {
        for x in 0..n {
            if image.pixel(x, y)[3] < 128 {
                continue;
            }
            let uv = Vec2::new(
                (x as f32 + 0.5) / n as f32,
                1.0 - (y as f32 + 0.5) / n as f32,
            );
            let Some(i) = crate::flat::triangle_at(surface, uv) else {
                continue;
            };
            let t = &surface.triangles()[i];
            let w = crate::surface::barycentric(uv, t.uvs).unwrap();
            out.push(t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2]);
        }
    }
    out
}

#[test]
fn a_leaf_on_a_shape_begins_at_the_stroke_and_leans_its_way() {
    let (surface, view) = (cube(), front_view());
    let facing = -view.forward;
    let right = facing.cross(Vec3::Z) * -1.0;
    let right = if view.screen(right * 5.0).unwrap().0.x > view.screen(Vec3::ZERO).unwrap().0.x {
        right
    } else {
        -right
    };
    let at = facing * 50.0 + Vec3::Z * 50.0;
    for alignment in Alignment::ALL {
        for way in [right, Vec3::Z, (right - Vec3::Z).normalize()] {
            // Left of it, as one goes along it and looks at the surface.
            let left = facing.cross(way);
            for (sprout, side) in [
                (Sprout::Left, 1.0),
                (Sprout::Right, -1.0),
                (Sprout::End, 0.0),
            ] {
                let brush = Brush {
                    alignment,
                    ..leaves(Grow::default())
                };
                let mut canvas = StrokeCanvas::new(Image::new(1024).unwrap());
                canvas.set_laying(Laying::Fine, 3);
                canvas.set_tip(Some(leaf()));
                dabs(
                    &mut canvas,
                    (&surface, &view),
                    &brush,
                    &[(at, way, sprout, false)],
                );
                let places = painted_places(&canvas, &surface);
                let what = format!("{alignment:?} {way} {sprout:?}");
                assert!(places.len() > 300, "{what}: {}", places.len());
                let near = places.iter().map(|p| p.distance(at)).fold(1e9, f32::min);
                assert!(near < 0.5, "{what}: begins {near} from the stroke");
                let middle = places.iter().copied().sum::<Vec3>() / places.len() as f32 - at;
                let (along, out) = (middle.dot(way), middle.dot(left) * side);
                assert!(along > 5.0, "{what}: {along} along");
                if side == 0.0 {
                    assert!(middle.dot(left).abs() < 1.0, "{what}");
                } else {
                    assert!((6.0..13.0).contains(&out), "{what}: {out} out");
                }
                // Nothing behind its foot.
                let behind = places
                    .iter()
                    .map(|p| (*p - at).dot(way))
                    .fold(1e9, f32::min);
                assert!(behind > -2.0, "{what}: {behind}");
            }
        }
    }
}

#[test]
fn leaves_grow_over_an_edge_with_their_feet_on_the_stroke() {
    // 3 from the cube's right edge, so most of the leaf lies round it.
    let (surface, view) = (cube(), front_view());
    let facing = -view.forward;
    let up = Vec3::Z;
    let right = up.cross(facing);
    let at = facing * 50.0 + right * 47.0 + up * 50.0;
    let brush = leaves(Grow {
        lean: 90.0,
        ..Grow::default()
    });
    let through = Brush {
        through: true,
        ..brush
    };
    let mut canvas = StrokeCanvas::new(Image::new(1024).unwrap());
    canvas.set_laying(Laying::Fine, 3);
    canvas.set_tip(Some(leaf()));
    dabs(
        &mut canvas,
        (&surface, &view),
        &through,
        &[(at, up, Sprout::Right, false)],
    );
    let places = painted_places(&canvas, &surface);
    let near = places.iter().map(|p| p.distance(at)).fold(1e9, f32::min);
    assert!(near < 0.5, "{near}");
    let round = places.iter().filter(|p| p.dot(right) > 49.9).count();
    let share = round as f32 / places.len() as f32;
    assert!((0.7..1.0).contains(&share), "{share} lies round the edge");
    // As long as it is: 3 on the front, the rest behind the edge.
    let deep = places
        .iter()
        .map(|p| (at - *p).dot(facing))
        .fold(0.0, f32::max);
    assert!((14.0..17.0).contains(&deep), "{deep}");
}

#[test]
fn flat_dabs_grow_too_and_the_other_side_is_the_mirror_image() {
    let mut brush = leaves(Grow::default());
    brush.form.vary = Vary::from_array([0.4, 0.6, 0.5, 0.0, 0.0, 0.0, 0.0]);
    brush.radius = 20.0;
    let whole = |dab: FlatDab| {
        let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
        canvas.set_laying(Laying::Fine, 3);
        canvas.set_tip(Some(leaf()));
        paint_wrapped_dab(&mut canvas, &brush, &dab);
        canvas.image().clone()
    };
    for sprout in [Sprout::Left, Sprout::Right, Sprout::Over, Sprout::End] {
        let one = FlatDab {
            angle: 0.5,
            seed: 6,
            sprout,
            ..FlatDab::at(Vec2::new(60.0, 100.0), 20.0)
        };
        let other = FlatDab {
            centre: Vec2::new(196.0, 100.0),
            angle: std::f32::consts::PI - 0.5,
            mirrored: true,
            ..one
        };
        let (a, b) = (whole(one), whole(other));
        let mut near = f32::MAX;
        let mut count = 0;
        for y in 0..256 {
            for x in 0..256 {
                let (p, q) = (a.pixel(x, y), b.pixel(255 - x, y));
                assert!(p[3].abs_diff(q[3]) <= 2, "{sprout:?} {x} {y}: {p:?} {q:?}");
                if p[3] > 100 {
                    count += 1;
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    near = near.min(at.distance(one.centre));
                }
            }
        }
        assert!(count > 60, "{sprout:?}: {count}");
        assert!(near < 1.6, "{sprout:?}: begins {near} from the stroke");
    }
}

#[test]
fn a_flat_dab_on_a_piece_keeps_to_it() {
    let surface = cube();
    let t = surface.triangles()[0];
    let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
    let brush = Brush {
        radius: 30.0,
        ..leaves(Grow::default())
    };
    let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
    canvas.set_laying(Laying::Fine, 3);
    canvas.set_tip(Some(leaf()));
    let at = Vec2::new(uv.x, 1.0 - uv.y) * 512.0;
    let dab = FlatDab {
        sprout: Sprout::Left,
        ..FlatDab::at(at, 30.0)
    };
    paint_flat_dab(&mut canvas, &surface, &[0], &brush, &dab);
    let there = painted_places(&canvas, &surface);
    assert!(there.len() > 100);
}

#[test]
fn gaps_vary_along_the_stroke_and_the_same_way_however_it_is_cut_up() {
    let mut brush = leaves(Grow::default());
    brush.form.vary.place = 1.0;
    let line = |parts: usize| {
        let (mut since, mut gaps, mut out) = (None, Gaps::default().of(&brush), Vec::new());
        for n in 0..parts {
            let at = |n: usize| Vec2::new(900.0 * n as f32 / parts as f32, 7.0);
            let line = (at(n), at(n + 1));
            gaps = gaps.of(&brush);
            out.extend(crate::stroke::dabs_apart(line, 12.0, &mut since, &mut gaps));
        }
        out
    };
    let whole = line(1);
    assert!((60..=92).contains(&whole.len()), "{}", whole.len());
    let gaps: Vec<f32> = whole.windows(2).map(|p| p[1].x - p[0].x).collect();
    let least = gaps.iter().copied().fold(f32::MAX, f32::min);
    let most = gaps.iter().copied().fold(0.0, f32::max);
    assert!(
        (2.3..6.0).contains(&least) && (18.0..21.7).contains(&most),
        "{least} {most}"
    );
    assert!(
        whole.iter().all(|p| (p.y - 7.0).abs() < 1e-3),
        "never off it"
    );
    for (a, b) in whole.iter().zip(line(37)) {
        assert!(a.distance(b) < 0.05, "{a} {b}");
    }
    // Without variation, and for a brush that doesn't grow, all alike.
    brush.form.vary.place = 0.0;
    assert_eq!(Gaps::default().of(&brush).next(), 1.0);
    brush.form.vary.place = 1.0;
    brush.form.grow = None;
    assert_eq!(Gaps::default().of(&brush).next(), 1.0);
}

#[test]
fn a_trail_on_a_surface_has_the_same_gaps() {
    let mut brush = leaves(Grow::default());
    brush.form.vary.place = 0.5;
    let mut find = |screen: Vec2, along: f32| {
        Some(crate::Spot {
            screen,
            along,
            world: screen.extend(0.0),
            triangle: 0,
            gap: 12.0,
            way: Vec3::ZERO,
        })
    };
    let mut trail = Trail::default().spaced(&brush);
    let line = (Vec2::ZERO, Vec2::new(900.0, 0.0));
    let spots = trail.go(line, &mut find, &crate::trail::in_the_world);
    let mut gaps = Gaps::default().of(&brush);
    for pair in spots.windows(2) {
        let gap = pair[1].world.x - pair[0].world.x;
        assert!((gap - 12.0 * gaps.next()).abs() < 0.2, "{gap}");
        gaps.on();
    }
    assert_eq!(trail.way(), Vec3::X);
}

#[test]
fn the_outline_shows_a_leaf_on_each_side_it_grows_on() {
    let picture = leaf();
    let mut brush = leaves(Grow::default());
    // (The brush itself: how one dab varies doesn't show.)
    brush.form.vary = Vary::from_array([1.0; 7]);
    let up = -std::f32::consts::FRAC_PI_2;
    let both = flat_outline(&brush, up, Some(&picture)).unwrap();
    assert_eq!(both.len(), 2);
    for (line, side) in both.iter().zip([-1.0, 1.0]) {
        assert_eq!(line.first(), line.last());
        let near = line.iter().map(|p| p.length()).fold(f32::MAX, f32::min);
        assert!(near < 0.2, "it begins at the pointer: {near}");
        let middle = line.iter().copied().sum::<Vec2>() / line.len() as f32;
        assert!(middle.x * side > 0.5 && middle.y < -0.4, "{middle}");
    }
    brush.form.grow = Some(Grow {
        side: Side::Right,
        ..Grow::default()
    });
    assert_eq!(flat_outline(&brush, up, Some(&picture)).unwrap().len(), 1);
}
