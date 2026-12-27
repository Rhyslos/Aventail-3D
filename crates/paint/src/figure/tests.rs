use super::*;

/// A texel one unit wide.
const UNIT: [Vec2; 2] = [Vec2::X, Vec2::Y];

fn figure(kind: FigureKind) -> Figure {
    Figure {
        kind,
        centre: Vec2::new(50.0, 40.0),
        half: Vec2::new(30.0, 20.0),
        ..Default::default()
    }
}

/// How much of a 100 by 100 sheet `figure` covers, in units, in texels
/// `texel` wide.
fn area(figure: &Figure, texel: f32) -> f32 {
    let ready = figure.ready();
    let n = (100.0 / texel) as u32;
    let spans = UNIT.map(|s| s * texel);
    let mut sum = 0.0;
    for y in 0..n {
        for x in 0..n {
            let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * texel;
            sum += ready.cover(at, spans);
        }
    }
    sum * texel * texel
}

fn triangle() -> FigureKind {
    FigureKind::Polygon(Arc::new(vec![
        Vec2::new(-1.0, 1.0),
        Vec2::new(0.0, -1.0),
        Vec2::ONE,
    ]))
}

#[test]
fn each_shape_covers_its_own_area_at_every_size_and_turn() {
    let round = Figure {
        corner: 0.5,
        ..figure(FigureKind::Rectangle)
    };
    let pi = std::f32::consts::PI;
    for (figure, exact) in [
        (figure(FigureKind::Rectangle), 2400.0),
        (round, 2400.0 - (4.0 - pi) * 100.0),
        (figure(FigureKind::Ellipse), 600.0 * pi),
        (figure(triangle()), 1200.0),
    ] {
        for (turn, texel) in [(0.0, 1.0), (0.0, 0.3), (0.7, 1.0), (2.1, 0.5), (0.7, 2.5)] {
            let turned = Figure {
                turn,
                ..figure.clone()
            };
            assert!(turned.is_valid());
            let covers = area(&turned, texel);
            let off = (covers - exact).abs() / exact;
            assert!(
                off < 0.006,
                "{:?} {turn} {texel}: {covers} {exact}",
                figure.kind
            );
        }
    }
}

#[test]
fn an_edge_falls_within_one_texel_whichever_way_texels_lie() {
    let ready = figure(FigureKind::Ellipse).ready();
    // Texels wide across and thin down, and slanting ones.
    for spans in [
        [Vec2::X * 4.0, Vec2::Y * 0.5],
        [Vec2::new(1.0, 1.0), Vec2::new(-0.3, 0.6)],
    ] {
        // The right end of the ellipse, its edge going straight down.
        let wide = Vec2::new(spans[0].x, spans[1].x).length();
        let at = |x: f32| ready.cover(Vec2::new(80.0 + x, 40.0), spans);
        assert!((at(0.0) - 0.5).abs() < 0.01);
        assert!(at(wide * 0.55) < 0.01 && at(-wide * 0.55) > 0.99);
    }
}

#[test]
fn a_soft_edge_fades_inwards_and_stays_inside() {
    let soft = Figure {
        soft: 0.5,
        ..figure(FigureKind::Rectangle)
    };
    let ready = soft.ready();
    let at = |x: f32| ready.cover(Vec2::new(20.0 + x, 40.0), UNIT);
    // Half way to the middle of the shorter side: 10 units.
    assert!(at(-0.6) <= 0.0 && at(0.5) < 0.03);
    assert!((at(5.0) - 0.5).abs() < 0.02);
    assert!(at(10.6) > 0.999);
    // Evenly on the way.
    let steps: Vec<f32> = (0..11).map(|i| at(i as f32)).collect();
    assert!(steps.windows(2).all(|p| p[1] > p[0]), "{steps:?}");
}

#[test]
fn a_line_thinner_than_a_texel_covers_as_much_less() {
    let thin = Figure {
        half: Vec2::new(30.0, 0.1),
        ..figure(FigureKind::Rectangle)
    };
    let covers = area(&thin, 1.0);
    assert!((covers - 12.0).abs() < 1.5, "{covers}");
    // Nothing at all of one with no height.
    let none = Figure {
        half: Vec2::new(30.0, 0.0),
        ..thin
    };
    assert_eq!(area(&none, 1.0), 0.0);
}

#[test]
fn a_row_is_each_of_its_copies() {
    let mut row = Figure {
        half: Vec2::splat(4.0),
        centre: Vec2::new(10.0, 10.0),
        turn: 0.4,
        copies: 7,
        step: Vec2::new(11.0, 9.0),
        ..figure(FigureKind::Ellipse)
    };
    let one = std::f32::consts::PI * 16.0;
    assert!((area(&row, 0.5) - one * 7.0).abs() < 2.0);
    // Overlapping, as much as the outline round them all.
    row.step = Vec2::new(1.0, 0.0);
    let joined = one + 8.0 * 6.0;
    assert!(
        (area(&row, 0.5) - joined).abs() < 1.5,
        "{}",
        area(&row, 0.5)
    );
    // On top of one another: one.
    row.step = Vec2::ZERO;
    assert!((area(&row, 0.5) - one).abs() < 0.5);
    let (lo, hi) = Figure {
        step: Vec2::new(-5.0, 2.0),
        turn: 0.0,
        ..row
    }
    .bounds();
    assert_eq!((lo, hi), (Vec2::new(-24.0, 6.0), Vec2::new(14.0, 26.0)));
}

#[test]
fn the_outline_goes_round_in_stretches_between_corners() {
    let sharp = figure(FigureKind::Rectangle).outline(0.1);
    assert_eq!(sharp.len(), 4);
    assert!(sharp.iter().all(|s| s.points.len() == 2));
    let begins: Vec<bool> = sharp.iter().map(|s| s.begins).collect();
    assert_eq!(begins, [true, false, false, false]);
    // Each goes on where the last ended, and the last ends at the first.
    for (i, s) in sharp.iter().enumerate() {
        assert_eq!(s.points.last(), sharp[(i + 1) % 4].points.first());
    }
    // Round ones have no corner, and stay on the edge.
    for figure in [
        figure(FigureKind::Ellipse),
        Figure {
            corner: 1.0,
            turn: 1.0,
            ..figure(FigureKind::Rectangle)
        },
    ] {
        let outline = figure.outline(0.1);
        assert_eq!(outline.len(), 1, "{:?}", figure.kind);
        let points = &outline[0].points;
        assert!(points.len() > 12);
        assert!(points[0].distance(points[points.len() - 1]) < 1e-3);
        let ready = figure.ready();
        for pair in points.windows(2) {
            let middle = (pair[0] + pair[1]) * 0.5;
            let cover = ready.cover(middle, UNIT);
            assert!((0.35..0.7).contains(&cover), "{middle} {cover}");
        }
    }
    let row = Figure {
        copies: 3,
        step: Vec2::new(70.0, 0.0),
        ..figure(triangle())
    };
    let outline = row.outline(0.1);
    assert_eq!(outline.len(), 9);
    assert_eq!(outline.iter().filter(|s| s.begins).count(), 3);
    let by = outline[3].points[0] - outline[0].points[0];
    assert!(by.distance(Vec2::new(70.0, 0.0)) < 1e-4);
}

#[test]
fn numbers_out_of_range_are_not_valid() {
    let good = figure(triangle());
    assert!(good.is_valid());
    let bad: [fn(&mut Figure); 10] = [
        |f| f.centre.x = f32::NAN,
        |f| f.half.y = -1.0,
        |f| f.half.x = 1e9,
        |f| f.turn = f32::INFINITY,
        |f| f.corner = 1.5,
        |f| f.soft = -0.1,
        |f| f.copies = 0,
        |f| f.copies = MAX_COPIES + 1,
        |f| f.step.y = f32::NAN,
        |f| f.kind = FigureKind::Polygon(Arc::new(vec![Vec2::ZERO; 2])),
    ];
    for damage in bad {
        let mut figure = good.clone();
        damage(&mut figure);
        assert!(!figure.is_valid(), "{figure:?}");
    }
    let outside = FigureKind::Polygon(Arc::new(vec![Vec2::ZERO, Vec2::X * 2.0, Vec2::Y]));
    assert!(!figure(outside).is_valid());
}

/// Anything valid is asked about without a panic, and answers with a share.
#[test]
fn fuzz_any_figure_covers_a_share() {
    let mut n = 7u32;
    let mut next = move || {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as f32 / (u32::MAX >> 8) as f32
    };
    for _ in 0..400 {
        let kind = match (next() * 3.0) as u32 {
            0 => FigureKind::Rectangle,
            1 => FigureKind::Ellipse,
            _ => {
                let corners = 3 + (next() * 20.0) as usize;
                let corner = |_| Vec2::new(next(), next()) * 2.0 - 1.0;
                FigureKind::Polygon(Arc::new((0..corners).map(corner).collect()))
            }
        };
        let size = 10f32.powf(next() * 8.0 - 4.0);
        let figure = Figure {
            kind,
            centre: Vec2::new(next(), next()) * 100.0,
            half: Vec2::new(next(), if next() < 0.1 { 0.0 } else { next() }) * size,
            turn: next() * 10.0 - 5.0,
            corner: next(),
            soft: next(),
            copies: 1 + (next() * 99.0) as u32,
            step: Vec2::new(next(), next()) * size * next(),
        };
        assert!(figure.is_valid());
        let ready = figure.ready();
        for _ in 0..50 {
            let at = figure.centre + (Vec2::new(next(), next()) - 0.5) * size * 4.0;
            let span = Vec2::new(next(), next()) * size * next();
            let cover = ready.cover(at, [span, span.perp()]);
            assert!((0.0..=1.0).contains(&cover), "{cover} {figure:?}");
        }
        for s in figure.outline(size * 0.01) {
            assert!(s.points.len() >= 2 && s.points.iter().all(|p| p.is_finite()));
        }
    }
}
