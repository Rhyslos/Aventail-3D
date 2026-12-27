//! Tests for how strokes from decision 0337 on land: thin lines and hard
//! edges, weak paint, grain and leaning pens.

use super::tests::{cube, front_view};
use super::*;
use crate::Tip;
use crate::tip::TipDab;

/// A stroke across the cube's front from `from` to `to` (world x and z),
/// `radius` world units, on a texture `size` across.
fn across_the_front(size: u32, brush: Brush, radius: f32, line: [(f32, f32); 2]) -> Image {
    let (surface, view) = (cube(), front_view());
    let facing = -view.forward;
    let side = facing.cross(Vec3::Z);
    let place = |(x, z): (f32, f32)| facing * 50.0 + side * x + Vec3::Z * z;
    let (a, b) = (place(line[0]), place(line[1]));
    let count = (a.distance(b) / (radius * 0.16).max(0.05)).ceil() as u32;
    let points = view
        .screen(a + Vec3::Z)
        .unwrap()
        .0
        .distance(view.screen(a).unwrap().0);
    let brush = Brush {
        radius: radius * points,
        ..brush
    };
    let jobs: Vec<DabJob<'_>> = (0..=count)
        .map(|i| {
            let world = a.lerp(b, i as f32 / count.max(1) as f32);
            DabJob {
                target: Target {
                    surface: &surface,
                    slots: &[0],
                    model: Mat4::IDENTITY,
                    view: &view,
                    depth: None,
                },
                brush,
                dab: Dab {
                    screen: view.screen(world).unwrap().0,
                    world,
                    radius: brush.radius,
                    world_radius: radius,
                    strength: 1.0,
                    angle: 0.0,
                    way: (b - a).normalize_or_zero(),
                    seed: i,
                    lean: Vec2::ZERO,
                    mirrored: false,
                    gone: i as f32 * a.distance(b) / count.max(1) as f32 / radius,
                    sprout: crate::Sprout::None,
                },
                laying: Laying::Fine,
            }
        })
        .collect();
    let mut canvas = StrokeCanvas::new(Image::new(size).unwrap());
    canvas.set_laying(Laying::Fine, brush.seed);
    paint_dabs(&mut canvas, &jobs);
    canvas.image().clone()
}

/// How much paint lies in each column of `image` that has any, in texels,
/// or in each row, whichever the paint runs along.
fn thickness(image: &Image) -> Vec<f32> {
    let n = image.size();
    let along = |by_column: bool| -> Vec<f32> {
        let of = |i: u32, j: u32| {
            if by_column {
                image.pixel(i, j)
            } else {
                image.pixel(j, i)
            }
        };
        (0..n)
            .map(|i| (0..n).map(|j| f32::from(of(i, j)[3]) / 255.0).sum())
            .filter(|sum: &f32| *sum > 0.0)
            .collect()
    };
    let (columns, rows) = (along(true), along(false));
    if columns.len() > rows.len() {
        columns
    } else {
        rows
    }
}

#[test]
fn a_line_thinner_than_a_texel_has_no_gaps_and_no_lumps() {
    let hard = Brush {
        hardness: 0.95,
        ..Brush::default()
    };
    // A texel is a little under a unit wide here.
    for radius in [0.08, 0.15, 0.3, 0.6, 1.2] {
        // Slanting, and over the diagonal where the side's two triangles
        // meet.
        let line = [(-35.0, 41.0), (35.0, 55.0)];
        let sums = thickness(&across_the_front(512, hard, radius, line));
        let middle = &sums[4..sums.len() - 4];
        let mean = middle.iter().sum::<f32>() / middle.len() as f32;
        assert!(middle.len() > 60);
        for sum in middle {
            assert!(
                (sum - mean).abs() < mean * 0.25 + 0.02,
                "{radius}: {sum} of {mean}"
            );
        }
    }
}

#[test]
fn a_thinner_brush_lays_less() {
    let hard = Brush {
        hardness: 1.0,
        ..Brush::default()
    };
    let much = |radius| {
        let sums = thickness(&across_the_front(
            512,
            hard,
            radius,
            [(-35.0, 41.0), (35.0, 55.0)],
        ));
        sums.iter().sum::<f32>() / sums.len() as f32
    };
    let (thin, twice) = (much(0.1), much(0.2));
    assert!((1.7..2.3).contains(&(twice / thin)), "{thin} {twice}");
}

/// The review's finding B6: at 5% flow, grey never got to its colour.
#[test]
fn weak_paint_gets_to_its_colour() {
    let to = [200, 150, 90, 255];
    for flow in [0.02f32, 0.05, 0.3] {
        for base in [[0u8; 4], [100, 100, 100, 255], [201, 149, 91, 255]] {
            let mut image = Image::new(16).unwrap();
            (0..256).for_each(|i| image.set_pixel(i % 16, i / 16, base));
            let brush = Brush {
                flow,
                color: to,
                ..Brush::default()
            };
            let mut mean = Vec::new();
            for stroke in 0..(40.0 / flow) as u32 {
                let mut canvas = StrokeCanvas::new(image);
                canvas.set_laying(Laying::Fine, stroke);
                (0..256).for_each(|i| canvas.cover(i % 16, i / 16, 1.0, &brush));
                image = canvas.image().clone();
                let red: u32 = (0..256)
                    .map(|i| u32::from(image.pixel(i % 16, i / 16)[0]))
                    .sum();
                mean.push(red as f32 / 256.0);
            }
            for i in 0..256 {
                assert_eq!(image.pixel(i % 16, i / 16), to, "{flow} over {base:?}");
            }
            // And as fast as it should, on average.
            if base[3] == 255 {
                let after = (1.0 / flow).floor();
                let left = f32::from(base[0].abs_diff(to[0])) * (1.0 - flow).powf(after);
                let now = mean[after as usize - 1];
                assert!((now - (200.0 - left)).abs() < 3.0, "{flow}: {now} {left}");
            }
        }
    }
}

#[test]
fn erasing_weakly_ends_with_nothing_there() {
    let mut image = Image::new(16).unwrap();
    image.set_pixel(3, 3, [200, 100, 50, 255]);
    let brush = Brush {
        kind: BrushKind::Erase,
        flow: 0.05,
        ..Brush::default()
    };
    for stroke in 0..600 {
        let mut canvas = StrokeCanvas::new(image);
        canvas.set_laying(Laying::Fine, stroke);
        canvas.cover(3, 3, 1.0, &brush);
        image = canvas.image().clone();
    }
    assert_eq!(image.pixel(3, 3)[3], 0);
}

/// How often the paint starts and stops going across, and how much there
/// is, each beside the texture's size.
fn broken(image: &Image) -> (f32, f32) {
    let n = image.size();
    let mut changes = 0;
    let mut painted = 0;
    for y in 0..n {
        let mut on = false;
        for x in 0..n {
            let now = image.pixel(x, y)[3] > 100;
            painted += u32::from(now);
            changes += u32::from(now != on);
            on = now;
        }
    }
    let n = n as f32;
    (changes as f32 / n, painted as f32 / (n * n))
}

/// The review's finding B8: chalk was a soft round brush on a big texture,
/// and dry brush's gaps turned to dust.
#[test]
fn grain_is_the_same_on_every_size_of_texture() {
    for tip in [Tip::Chalk, Tip::DryBrush] {
        let brush = Brush {
            tip,
            hardness: 0.6,
            grain: crate::grain::width(9.0, 0.3),
            ..Brush::default()
        };
        let at = |size| {
            broken(&across_the_front(
                size,
                brush,
                9.0,
                [(-30.0, 45.0), (30.0, 60.0)],
            ))
        };
        let (small, large) = (at(1024), at(4096));
        assert!(
            (small.0 / large.0 - 1.0).abs() < 0.3,
            "{tip:?}: {small:?} {large:?}"
        );
        assert!(
            (small.1 / large.1 - 1.0).abs() < 0.1,
            "{tip:?}: {small:?} {large:?}"
        );
        // Broken more than a round brush's.
        let round = Brush {
            tip: Tip::Round,
            ..brush
        };
        let whole = broken(&across_the_front(
            1024,
            round,
            9.0,
            [(-30.0, 45.0), (30.0, 60.0)],
        ));
        assert!(small.0 > whole.0 * 1.5, "{tip:?}: {small:?} {whole:?}");
    }
}

/// A dry brush's gaps lie along the stroke, not in blocks: the runs of paint
/// and of nothing along it are many times those across it.
#[test]
fn dry_brush_streaks_along_the_stroke() {
    let brush = Brush {
        tip: Tip::DryBrush,
        hardness: 0.8,
        spacing: 0.05,
        ..Brush::default()
    };
    // Level, and upright: whichever way the texels run.
    for line in [[(-35.0, 50.0), (35.0, 50.0)], [(0.0, 15.0), (0.0, 85.0)]] {
        for size in [1024u32, 2048] {
            let image = across_the_front(size, brush, 9.0, line);
            let on = |x: u32, y: u32| image.pixel(x, y)[3] > 60;
            let (mut across, mut down) = (0u32, 0u32);
            for i in 1..size {
                for j in 0..size {
                    across += u32::from(on(i, j) != on(i - 1, j));
                    down += u32::from(on(j, i) != on(j, i - 1));
                }
            }
            let (long, short) = (across.min(down), across.max(down));
            assert!(short > long * 4, "{line:?} at {size}: {across} {down}");
            // And there are gaps in it.
            assert!(long > size / 40, "{line:?} at {size}: {across} {down}");
        }
    }
}

#[test]
fn a_leaning_pen_presses_the_bristles_on_its_side() {
    let lays = |tip: Tip, lean: Vec2, across: f32| -> f32 {
        let dab = TipDab {
            radius: 10.0,
            turn: (0.0, 1.0),
            seed: 1,
            stroke: 4,
            lean,
            gone: 0.0,
            flipped: false,
        };
        // Over a bristle's width, on high ground.
        (0..20)
            .map(|i| {
                let texel = TipTexel {
                    offset: Vec2::new(0.0, across + i as f32 * 0.11),
                    size: 0.1,
                    round: 1.0,
                    of_grain: 0.1,
                };
                tip.lays(&dab, &texel, || 0.9)
            })
            .sum()
    };
    for tip in [Tip::Bristle, Tip::DryBrush] {
        for side in [-7.0, 5.0] {
            let upright = lays(tip, Vec2::ZERO, side);
            assert!(upright > 1.0);
            // Held as for writing, it paints as an upright one.
            assert_eq!(lays(tip, Vec2::new(0.2, 0.25), side), upright);
            let towards = lays(tip, Vec2::new(0.0, 0.7 * f32::signum(side)), side);
            let away = lays(tip, Vec2::new(0.0, -0.7 * f32::signum(side)), side);
            assert!(towards > upright * 0.75, "{tip:?}: {towards} {upright}");
            assert!(away < upright * 0.45, "{tip:?}: {away} {upright}");
        }
    }
    // The others take no notice.
    assert_eq!(
        lays(Tip::Spatter, Vec2::Y, 3.0),
        lays(Tip::Spatter, Vec2::ZERO, 3.0)
    );
}
