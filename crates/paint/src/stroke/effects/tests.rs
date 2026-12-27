//! Tests for Smudge, Blur and Blend (decision 0337).

use super::*;
use crate::Laying;
use crate::flat::{FlatDab, paint_flat_dab, paint_wrapped_dab};
use crate::stroke::tests::{cube, front_view};
use crate::stroke::{Dab, DabJob, Target, paint_dabs};
use crate::surface::{PaintSurface, PaintTriangle};
use glam::{Mat4, Vec3};

/// A square filling the texture, 100 units wide.
fn square() -> PaintSurface {
    let p = |x: f32, z: f32| Vec3::new(x * 100.0, 0.0, z * 100.0);
    let corners = [
        [(0., 0.), (1., 0.), (1., 1.)],
        [(0., 0.), (1., 1.), (0., 1.)],
    ];
    PaintSurface::from_triangles(
        corners
            .map(|c| PaintTriangle {
                points: c.map(|(x, z)| p(x, z)),
                uvs: c.map(|(x, z)| Vec2::new(x, z)),
                normal: Vec3::NEG_Y,
                slot: 0,
                face: 0,
                corners: [0; 3],
            })
            .to_vec(),
    )
}

fn painted(size: u32, colour: impl Fn(f32, f32) -> [u8; 4]) -> Image {
    let mut image = Image::new(size).unwrap();
    for y in 0..size {
        for x in 0..size {
            let of = |v: u32| (v as f32 + 0.5) / size as f32;
            image.set_pixel(x, y, colour(of(x), of(y)));
        }
    }
    image
}

/// A stroke of `kind` from `from` to `to` (texture widths, y down), its
/// radius a share of the texture's.
fn stroke(image: Image, kind: BrushKind, flow: f32, radius: f32, line: [Vec2; 2]) -> Image {
    let size = image.size() as f32;
    let mut canvas = StrokeCanvas::new(image);
    let brush = Brush {
        kind,
        flow,
        radius: radius * size,
        hardness: 0.8,
        spacing: 0.08,
        ..Brush::default()
    };
    let count = (line[0].distance(line[1]) * size / brush.step()).ceil() as u32;
    for i in 0..=count {
        let at = line[0].lerp(line[1], i as f32 / count.max(1) as f32) * size;
        let dab = FlatDab::at(at, brush.radius);
        paint_flat_dab(&mut canvas, &square(), &[0], &brush, &dab);
    }
    canvas.image().clone()
}

const RED: [u8; 4] = [220, 40, 40, 255];
const BLUE: [u8; 4] = [40, 60, 220, 255];

fn halves(size: u32) -> Image {
    painted(size, |x, _| if x < 0.5 { RED } else { BLUE })
}

fn pixel(image: &Image, x: f32, y: f32) -> [u8; 4] {
    let n = image.size() as f32;
    image.pixel((x * n) as u32, (y * n) as u32)
}

#[test]
fn smudge_drags_what_lies_there_over_what_comes_next() {
    let line = [Vec2::new(0.3, 0.5), Vec2::new(0.62, 0.5)];
    for size in [256, 1024] {
        let out = stroke(halves(size), BrushKind::Smudge, 0.4, 0.08, line);
        // Red has gone over the edge, thinning out as it goes.
        let red = |x: f32| i32::from(pixel(&out, x, 0.5)[0]);
        assert!(red(0.53) > 120, "{size}: {}", red(0.53));
        assert!(red(0.53) > red(0.6), "{} {}", red(0.53), red(0.6));
        // Beside the stroke, nothing.
        assert_eq!(pixel(&out, 0.53, 0.65), BLUE);
        assert_eq!(pixel(&out, 0.8, 0.5), BLUE);
    }
}

/// The review's own picture (B3): a stroke over stripes left a plain bar.
#[test]
fn smudge_keeps_stripes_that_run_along_it() {
    let striped = |_: f32, y: f32| {
        if ((y * 40.0) as u32).is_multiple_of(2) {
            RED
        } else {
            BLUE
        }
    };
    let before = painted(512, striped);
    let line = [Vec2::new(0.3, 0.5), Vec2::new(0.7, 0.5)];
    let mut out = before.clone();
    for _ in 0..3 {
        out = stroke(out, BrushKind::Smudge, 0.8, 0.08, line);
    }
    for i in -2..3 {
        let y = 0.5 + 0.0125 + i as f32 * 0.025;
        let (was, now) = (pixel(&before, 0.6, y), pixel(&out, 0.6, y));
        for c in 0..3 {
            assert!(was[c].abs_diff(now[c]) < 60, "{y}: {was:?} {now:?}");
        }
    }
}

#[test]
fn a_smudge_that_goes_nowhere_changes_nothing() {
    let before = halves(256);
    let at = [Vec2::new(0.5, 0.5); 2];
    assert!(stroke(before.clone(), BrushKind::Smudge, 1.0, 0.1, at) == before);
}

/// How far the edge between two colours is spread, in texture widths.
fn spread(image: &Image) -> f32 {
    let n = image.size();
    let between = (0..n).filter(|x| {
        let [r, ..] = image.pixel(*x, n / 2);
        (55..205).contains(&r)
    });
    between.count() as f32 / n as f32
}

#[test]
fn blur_and_blend_go_with_the_brush_and_not_with_the_texture() {
    let line = [Vec2::new(0.5, 0.2), Vec2::new(0.5, 0.8)];
    for kind in [BrushKind::Blur, BrushKind::Blend] {
        let at = |size: u32, radius: f32| spread(&stroke(halves(size), kind, 1.0, radius, line));
        let (small, large) = (at(512, 0.1), at(2048, 0.1));
        assert!(small > 0.012, "{kind:?}: {small}");
        assert!(
            (small - large).abs() < small * 0.15,
            "{kind:?}: {small} {large}"
        );
        // A brush twice as big softens twice as far.
        let wide = at(1024, 0.2);
        assert!(
            (1.6..2.4).contains(&(wide / large)),
            "{kind:?}: {large} {wide}"
        );
    }
}

/// The review's finding B18: Blend read every third texel only, and left a
/// weave.
#[test]
fn blend_leaves_no_pattern_of_its_own() {
    // Lines and squares finer than the brush reads.
    let fine = |x: f32, y: f32| {
        if ((x * 512.0) as u32 + (y * 512.0) as u32 / 2).is_multiple_of(3) {
            RED
        } else {
            BLUE
        }
    };
    let mut image = painted(512, fine);
    let line = [Vec2::new(0.3, 0.5), Vec2::new(0.7, 0.5)];
    for _ in 0..6 {
        image = stroke(image, BrushKind::Blend, 1.0, 0.1, line);
    }
    let reds = (0..40u32).flat_map(|i| (0..20u32).map(move |j| (236 + i, 246 + j)));
    let reds: Vec<u8> = reds.map(|(x, y)| image.pixel(x, y)[0]).collect();
    let (least, most) = (reds.iter().min().unwrap(), reds.iter().max().unwrap());
    assert!(most - least <= 4, "{least} to {most}");
}

#[test]
fn a_stroke_softens_a_place_once_however_often_it_passes() {
    let line = [Vec2::new(0.5, 0.45), Vec2::new(0.5, 0.55)];
    let once = stroke(halves(256), BrushKind::Blur, 1.0, 0.15, line);
    let size = 256.0;
    let mut canvas = StrokeCanvas::new(halves(256));
    let brush = Brush {
        kind: BrushKind::Blur,
        flow: 1.0,
        radius: 0.15 * size,
        hardness: 0.8,
        ..Brush::default()
    };
    for _ in 0..4 {
        for y in [0.45, 0.5, 0.55] {
            let dab = FlatDab::at(Vec2::new(0.5, y) * size, brush.radius);
            paint_flat_dab(&mut canvas, &square(), &[0], &brush, &dab);
        }
    }
    let (a, b) = (spread(&once), spread(canvas.image()));
    assert!((a - b).abs() < 0.01, "{a} {b}");
}

/// On the model, paint is dragged and softened across a UV seam.
#[test]
fn they_work_across_seams_on_the_model() {
    let surface = cube();
    let view = front_view();
    // The front red, the side to its right blue.
    let map = PieceMap::of([(&surface, &[0u32][..])], 256);
    let mut start = Image::new(256).unwrap();
    let side = |normal: Vec3| {
        let t = surface
            .triangles()
            .iter()
            .find(|t| t.normal.dot(normal) > 0.9);
        let uv = t.map(|t| (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0).unwrap();
        map.at((uv.x * 256.0) as u32, ((1.0 - uv.y) * 256.0) as u32)
    };
    let front = side(-view.forward);
    for i in 0..256 * 256u32 {
        let (x, y) = (i % 256, i / 256);
        match map.at(x, y) {
            0 => {}
            piece => start.set_pixel(x, y, if piece == front { RED } else { BLUE }),
        }
    }
    for kind in [BrushKind::Smudge, BrushKind::Blend] {
        let mut canvas = StrokeCanvas::new(start.clone());
        canvas.set_pieces(std::sync::Arc::new(PieceMap::of(
            [(&surface, &[0u32][..])],
            256,
        )));
        let brush = Brush {
            kind,
            flow: 1.0,
            hardness: 1.0,
            radius: 12.0,
            through: true,
            ..Brush::default()
        };
        // Along the front face to its top edge and over it.
        let facing = -view.forward;
        let jobs: Vec<Dab> = (0..14)
            .map(|i| {
                let z = 88.0 + i as f32 * 1.5;
                let over = (z - 100.0).max(0.0);
                let world = facing * (50.0 - over) + Vec3::Z * z.min(100.0);
                let screen = view.screen(world).unwrap().0;
                Dab {
                    screen,
                    world,
                    radius: 12.0,
                    world_radius: 12.0,
                    strength: 1.0,
                    angle: 0.0,
                    way: Vec3::ZERO,
                    seed: i,
                    lean: Vec2::ZERO,
                    mirrored: false,
                    gone: 0.0,
                    sprout: crate::Sprout::None,
                }
            })
            .collect();
        let jobs: Vec<DabJob<'_>> = jobs
            .into_iter()
            .map(|dab| DabJob {
                target: Target {
                    surface: &surface,
                    slots: &[0],
                    model: Mat4::IDENTITY,
                    view: &view,
                    depth: None,
                },
                brush,
                dab,
                laying: Laying::Fine,
            })
            .collect();
        paint_dabs(&mut canvas, &jobs);
        // Some of the front's red lies on another piece now.
        let out = canvas.image();
        let over = (0..256 * 256u32).filter(|i| {
            let (x, y) = (i % 256, i / 256);
            map.at(x, y) != front && out.pixel(x, y)[3] > 0 && out.pixel(x, y)[0] > 100
        });
        assert!(over.count() > 8, "{kind:?}");
    }
}

#[test]
fn a_repeating_texture_is_dragged_over_its_edge() {
    let mut canvas = StrokeCanvas::new(halves(128));
    let brush = Brush {
        kind: BrushKind::Smudge,
        flow: 1.0,
        radius: 10.0,
        ..Brush::default()
    };
    // From the blue at the right edge into the red at the left.
    for i in 0..20 {
        let dab = FlatDab::at(Vec2::new(116.0 + i as f32, 60.0), 10.0);
        paint_wrapped_dab(&mut canvas, &brush, &dab);
    }
    assert!(canvas.image().pixel(4, 60)[2] > 150);
    assert_eq!(canvas.image().pixel(4, 90), RED);
}

#[test]
fn odd_dabs_do_no_harm() {
    let before = halves(64);
    for kind in [BrushKind::Smudge, BrushKind::Blur, BrushKind::Blend] {
        let brush = Brush {
            kind,
            ..Brush::default()
        };
        for (at, radius) in [
            (Vec2::splat(f32::NAN), 5.0),
            (Vec2::splat(20.0), 0.0),
            (Vec2::splat(20.0), f32::INFINITY),
            (Vec2::splat(-500.0), 5.0),
            (Vec2::splat(32.0), 1e-4),
            (Vec2::splat(32.0), 1e5),
        ] {
            let mut canvas = StrokeCanvas::new(before.clone());
            for i in 0..2 {
                let dab = FlatDab::at(at + i as f32, radius);
                paint_flat_dab(&mut canvas, &square(), &[0], &brush, &dab);
            }
        }
    }
}
