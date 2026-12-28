//! Tests for painting through a stencil
//! ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)).

use super::tests::{cube, front_view};
use super::*;
use std::sync::Arc;

/// A painting without two texels alike side by side, so that every brush
/// changes something on it.
fn speckled() -> Image {
    let mut image = Image::new(256).unwrap();
    for y in 0..256 {
        for x in 0..256 {
            let n = noise(x, y, 7);
            image.set_pixel(x, y, [n as u8, (n >> 8) as u8 / 2, 60, 255]);
        }
    }
    image
}

/// Light on the left half and dark on the right, `right` points right of
/// the middle of the view, turned round or not.
fn half_light(view: &View, right: f32, turned_round: bool) -> Through {
    let two = [[255; 4], [0, 0, 0, 255]].concat();
    let mut stencil = Stencil::new(2, 1, two).unwrap();
    stencil.scale = 4000.0;
    stencil.centre = view.size * 0.5 + Vec2::X * right;
    Through {
        stencil: Arc::new(stencil),
        turned_round,
    }
}

/// A short stroke of `kind` over the cube's front.
fn stroke(kind: BrushKind, on: &Image, through: Option<Through>, cores: usize) -> Image {
    let (surface, view) = (cube(), front_view());
    let mut canvas = StrokeCanvas::new(on.clone());
    canvas.set_laying(Laying::Fine, 3);
    canvas.set_source(match kind {
        BrushKind::Projection => {
            let mut picture = Stencil::new(1, 1, vec![9, 200, 9, 255]).unwrap();
            (picture.centre, picture.scale) = (view.size * 0.5, 4000.0);
            Source::Stencil(Arc::new(picture))
        }
        BrushKind::Clone => Source::Offset(-17, 5),
        _ => Source::Own,
    });
    canvas.set_through(through);
    let brush = Brush {
        kind,
        hue_shift: 0.4,
        radius: 40.0,
        flow: 1.0,
        ..Brush::default()
    };
    // The front is 350 cm away: a point is 0.74 cm there.
    let per_point = 0.74;
    let target = Target {
        surface: &surface,
        slots: &[0],
        model: Mat4::IDENTITY,
        view: &view,
        depth: None,
    };
    let jobs: Vec<_> = (0..6)
        .map(|i| {
            let right = i as f32 * 8.0 - 20.0;
            let world = Vec3::new(right * per_point, -50.0, 50.0);
            DabJob {
                target,
                brush,
                dab: Dab {
                    screen: view.screen(world).unwrap().0,
                    world,
                    radius: 40.0,
                    world_radius: 40.0 * per_point,
                    strength: 1.0,
                    angle: 0.0,
                    way: Vec3::X,
                    seed: i,
                    lean: Vec2::ZERO,
                    mirrored: false,
                    gone: 0.0,
                    sprout: crate::Sprout::None,
                },
                laying: Laying::Fine,
            }
        })
        .collect();
    paint_dabs_on(&mut canvas, &jobs, cores);
    canvas.image().clone()
}

/// Every brush but the seam blend one, which paints seams alone.
fn kinds() -> impl Iterator<Item = BrushKind> {
    let seams = |k: &BrushKind| *k != BrushKind::SeamBlend;
    BrushKind::ALL.into_iter().filter(seams)
}

#[test]
fn every_brush_paints_through_a_stencils_light_parts_alone() {
    let (view, bare) = (front_view(), speckled());
    for kind in kinds() {
        let free = stroke(kind, &bare, None, 1);
        assert_ne!(free, bare, "{kind:?}");
        // (Beyond the middle of a pixel at its picture's edge it is all of
        // that pixel's colour: light from 2200 on, dark from there back.)
        for (right, turned_round, lets) in [
            (2200.0, false, true),
            (-2200.0, false, false),
            (2200.0, true, false),
            (-2200.0, true, true),
        ] {
            let through = half_light(&view, right, turned_round);
            let got = stroke(kind, &bare, Some(through), 1);
            let wanted = if lets { &free } else { &bare };
            assert!(got == *wanted, "{kind:?} {right} {turned_round}");
        }
        // Beside the picture nothing is painted, either way round.
        for turned_round in [false, true] {
            let through = half_light(&view, 9000.0, turned_round);
            assert!(stroke(kind, &bare, Some(through), 1) == bare, "{kind:?}");
        }
    }
}

#[test]
fn a_turned_stencil_stops_what_lies_under_its_dark_half() {
    let (view, surface) = (front_view(), cube());
    let bare = Image::new(256).unwrap();
    // 8 light and 8 dark pixels side by side, turned a quarter: the light
    // ones on top.
    let row = [[255u8; 4].repeat(8), [0, 0, 0, 255].repeat(8)].concat();
    let mut stencil = Stencil::new(16, 16, row.repeat(16)).unwrap();
    stencil.scale = 20.0;
    stencil.centre = view.size * 0.5;
    stencil.turn = std::f32::consts::FRAC_PI_2;
    let through = Through {
        stencil: Arc::new(stencil),
        turned_round: false,
    };
    let image = stroke(BrushKind::Paint, &bare, Some(through), 1);
    let paint_at = |z: f32| {
        let (i, w) = surface.closest(Vec3::new(0.0, -50.0, z), &[0]).unwrap();
        let uvs = surface.triangles()[i].uvs;
        let uv = uvs[0] * w[0] + uvs[1] * w[1] + uvs[2] * w[2];
        image.pixel((uv.x * 256.0) as u32, ((1.0 - uv.y) * 256.0) as u32)[3]
    };
    assert!(paint_at(62.0) > 100, "{}", paint_at(62.0));
    assert_eq!(paint_at(38.0), 0);
}

#[test]
fn many_threads_paint_through_it_as_one_does() {
    let (view, bare) = (front_view(), speckled());
    for kind in kinds() {
        let through = || Some(half_light(&view, 30.0, false));
        let one = stroke(kind, &bare, through(), 1);
        assert!(one == stroke(kind, &bare, through(), 4), "{kind:?}");
    }
}
