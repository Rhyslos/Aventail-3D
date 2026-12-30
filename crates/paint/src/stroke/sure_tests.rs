//! That what is sure of whole triangles ([`super::sure`]) leaves the paint as
//! it is when every texel is looked at, to the byte.

use super::tests::{cube, look_at, perspective};
use super::*;
use crate::tip_picture::TipPicture;
use crate::{Alignment, Form, Tip, Vary};
use sculpt::alpha::Made;
use std::sync::Arc;

/// Steady numbers that look like chance.
struct Chance(u32);

impl Chance {
    /// From 0 to 1.
    fn share(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        (noise(self.0, 77, 5) >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.share()
    }

    fn of<T: Clone>(&mut self, list: &[T]) -> T {
        let at = (self.share() * list.len() as f32) as usize;
        list[at.min(list.len() - 1)].clone()
    }

    fn is(&mut self, share: f32) -> bool {
        self.share() < share
    }
}

fn ball(sides: u32, rings: u32) -> PaintSurface {
    PaintSurface::of(
        &mesh::Primitive::Sphere(mesh::SphereParams {
            radius: 50.0,
            sides,
            rings,
        })
        .mesh(),
    )
}

fn view_of(chance: &mut Chance, at: Vec3) -> View {
    let flat = chance.is(0.2);
    let far = chance.of(&[70.0, 160.0, 400.0, 1200.0]);
    let round = chance.between(0.0, std::f32::consts::TAU);
    let way = Vec3::new(round.cos(), round.sin(), chance.between(-0.6, 0.9)).normalize();
    let eye = at + way * far;
    let size = Vec2::new(500.0, 400.0);
    let projection = if flat {
        let wide = 2.0 / 180.0;
        Mat4::from_cols(
            Vec4::new(wide * 0.8, 0.0, 0.0, 0.0),
            Vec4::new(0.0, wide, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0 / 5000.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, 1.0),
        )
    } else {
        perspective(0.8, size.x / size.y, 0.5, 5000.0)
    };
    View {
        view_projection: projection * look_at(eye, at, Vec3::Z),
        size,
        eye,
        forward: -way,
        flat,
    }
}

fn brush_of(chance: &mut Chance) -> Brush {
    let tip = chance.of(&[
        Tip::Round,
        Tip::Round,
        Tip::Round,
        Tip::Picture,
        Tip::Picture,
        Tip::Chalk,
        Tip::Square,
        Tip::Bristle,
    ]);
    let kinds = [
        BrushKind::Paint,
        BrushKind::Paint,
        BrushKind::Paint,
        BrushKind::Erase,
        BrushKind::HueShift,
        BrushKind::Projection,
        BrushKind::Clone,
    ];
    let vary = Vary {
        size: 0.4,
        angle: 0.6,
        place: 0.5,
        hue: 0.1,
        ..Default::default()
    };
    Brush {
        kind: chance.of(&kinds),
        hardness: chance.of(&[0.0, 0.5, 0.95, 1.0]),
        flow: chance.of(&[1.0, 1.0, 0.6, 0.02]),
        color: [200, 60, 40, chance.of(&[255, 255, 130])],
        through: chance.is(0.1),
        alignment: chance.of(&[
            Alignment::Wrap,
            Alignment::Wrap,
            Alignment::Wrap,
            Alignment::Camera,
            Alignment::Planar,
            Alignment::Uv,
        ]),
        seed: 9,
        tip,
        form: Form {
            roundness: chance.of(&[1.0, 1.0, 0.4]),
            vary: if chance.is(0.3) {
                vary
            } else {
                Vary::default()
            },
            ..Form::default()
        },
        ..Brush::default()
    }
}

/// A picture with flat parts, uneven ones, empty ones and see-through ones.
fn stencil(chance: &mut Chance) -> Stencil {
    let (width, height) = chance.of(&[(64, 64), (200, 90)]);
    let clear = chance.is(0.4);
    let pixels = (0..width * height).flat_map(|i| {
        let (x, y) = (i % width, i / width);
        let v = match (x / 16 + y / 16) % 3 {
            0 => 255,
            1 => 0,
            _ => (noise(x, y, 3) >> 24) as u8,
        };
        [v, v, 255 - v, if clear { v / 2 + 90 } else { 255 }]
    });
    let mut out = Stencil::new(width, height, pixels.collect()).unwrap();
    out.centre = Vec2::new(chance.between(180.0, 320.0), chance.between(120.0, 280.0));
    out.scale = chance.of(&[0.05, 0.9, 3.0, 12.0]);
    out.turn = chance.of(&[0.0, 0.0, 0.7]);
    out
}

/// Paint of many colours on some of its tiles, one colour on others.
fn painted(size: u32) -> Image {
    let mut image = Image::new(size).unwrap();
    for index in 0..image.tile_count() {
        let tile = (0..crate::TILE * crate::TILE)
            .flat_map(|i| match index % 3 {
                0 => [90, 130, 20, 255],
                _ => noise(i, index as u32, 1).to_le_bytes(),
            })
            .collect();
        if index % 3 != 2 {
            image.set_tile(index, Some(Arc::new(tile)));
        }
    }
    image
}

#[test]
fn a_big_dab_paints_the_same_whether_each_texel_is_looked_at_or_not() {
    let shapes = [cube(), ball(24, 12), ball(120, 60)];
    let leaf = Arc::new(TipPicture::new(sculpt::alpha::made(Made::Leaf)));
    let mut changed = 0;
    // (More of them by hand: SEEDS=2000.)
    let seeds = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok());
    for seed in 0..seeds.unwrap_or(160) {
        let mut chance = Chance(seed * 1000);
        let surface = chance.of(&[0, 1, 2]);
        let surface = &shapes[surface];
        let model = match chance.of(&[0, 1, 2, 3]) {
            1 => Mat4::from_rotation_z(0.8) * Mat4::from_scale(Vec3::new(1.4, 0.7, 1.0)),
            2 => Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
            _ => Mat4::IDENTITY,
        };
        let middle = model.transform_point3(Vec3::new(0.0, 0.0, 50.0));
        let view = view_of(&mut chance, middle);
        let depth = DepthMap::of(surface, model, &view);
        let brush = brush_of(&mut chance);
        let size = chance.of(&[256, 512, 1024]);
        let image = match chance.is(0.5) {
            true => painted(size),
            false => Image::new(size).unwrap(),
        };
        let mut quick = StrokeCanvas::new(image);
        quick.set_laying(Laying::Fine, 9);
        quick.set_tip(Some(Arc::clone(&leaf)));
        quick.lock(chance.is(0.15));
        if chance.is(0.3) {
            quick.set_through(Some(Through {
                stencil: Arc::new(stencil(&mut chance)),
                turned_round: chance.is(0.3),
            }));
        }
        match brush.kind {
            BrushKind::Projection => {
                quick.set_source(Source::Stencil(Arc::new(stencil(&mut chance))));
            }
            BrushKind::Clone => quick.set_source(Source::Offset(40, -13)),
            _ => {}
        }
        if chance.is(0.15) {
            quick.keep_to_rows(Some(size / 5..size * 3 / 5));
        }
        let mut slow = quick.clone();
        slow.one_by_one = true;

        let mut at = Vec2::new(chance.between(210.0, 290.0), chance.between(160.0, 240.0));
        let radius = chance.of(&[6.0, 40.0, 150.0]);
        for n in 0..5 {
            at += Vec2::new(chance.between(-9.0, 25.0), chance.between(-15.0, 15.0));
            // (The mouse, or a pen pressed more or less.)
            let strength = if seed % 3 == 0 {
                chance.between(0.2, 1.0)
            } else {
                1.0
            };
            let deep = view.screen(middle).unwrap().1;
            let beside = view.unproject(at, deep).unwrap();
            let (from, way) = match view.flat {
                true => (beside - view.forward * 400.0, view.forward),
                false => (view.eye, beside - view.eye),
            };
            let inverse = model.inverse();
            let (origin, way) = (
                inverse.transform_point3(from),
                inverse.transform_vector3(way),
            );
            let Some((far, _)) = surface.hit(origin, way) else {
                continue;
            };
            let world = model.transform_point3(origin + way * far);
            let next = view.screen(world + view_side(&view)).unwrap().0;
            let per_point = 1.0 / next.distance(view.screen(world).unwrap().0).max(1e-3);
            let job = DabJob {
                target: Target {
                    surface,
                    slots: &[0],
                    model,
                    view: &view,
                    depth: Some(&depth),
                },
                brush: Brush { radius, ..brush },
                dab: Dab {
                    screen: at,
                    world,
                    radius,
                    world_radius: radius * per_point,
                    strength,
                    angle: 0.3,
                    way: Vec3::new(0.8, 0.5, 0.2),
                    seed: n,
                    lean: Vec2::ZERO,
                    mirrored: false,
                    gone: n as f32,
                    sprout: crate::Sprout::None,
                },
                laying: Laying::Fine,
            };
            // (Two of a frame, now and then.)
            let twice = Dab {
                seed: n + 50,
                ..job.dab
            };
            let jobs = [job, DabJob { dab: twice, ..job }];
            let count = 1 + usize::from(n % 2 == 1);
            paint_dabs_on(&mut quick, &jobs[..count], 1 + n as usize % 3);
            paint_dabs_on(&mut slow, &jobs[..count], 1);
            assert!(
                quick.image() == slow.image(),
                "seed {seed}, dab {n}: {brush:?}"
            );
            for (a, b) in quick.coverage.iter().zip(&slow.coverage) {
                let texels = |c: &Option<sure::Cover>| c.as_ref().map(|c| c.texels.clone());
                let (a, b) = (texels(a), texels(b));
                let nothing =
                    |c: &Option<Box<[f32]>>| c.as_ref().is_none_or(|c| c.iter().all(|v| *v == 0.0));
                assert!(
                    a == b || (nothing(&a) && nothing(&b)),
                    "seed {seed}, dab {n}"
                );
            }
        }
        changed += usize::from(quick.has_changed());
    }
    assert!(changed > 100, "most of them paint something: {changed}");
}

/// A way across `view`, one world unit long.
fn view_side(view: &View) -> Vec3 {
    view.forward.cross(Vec3::Z).normalize()
}

#[test]
fn whole_levels_round_as_ever() {
    let odd = [
        f32::NAN,
        f32::INFINITY,
        -3.0,
        -0.0,
        0.49999997,
        254.5,
        255.4,
        1e9,
    ];
    let many = (0..200_000).map(|i| i as f32 * 0.001_3);
    for v in odd.into_iter().chain(many) {
        assert_eq!(whole(v), v.round().clamp(0.0, 255.0) as u8, "{v}");
    }
}
