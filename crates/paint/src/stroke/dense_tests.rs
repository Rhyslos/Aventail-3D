//! Big dabs on a dense shape: a ball of 200 000 triangles under a 4096 px
//! texture, as the heavy painting check has it. What each brush lays there,
//! as a sum of its texels, and how long that takes.

use super::*;
use crate::tip_picture::TipPicture;
use crate::{Alignment, Form, Tip};
use sculpt::alpha::Made;
use std::sync::Arc;
use std::time::Instant;

const TEXTURE: u32 = 4096;

fn ball() -> PaintSurface {
    let ball = mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides: 448,
        rings: 224,
    });
    PaintSurface::of(&ball.mesh())
}

/// The view the check has of it.
fn view() -> View {
    let columns = [
        [2.581_667_2, -0.239_159_55, -0.486_149_5, -0.486_148_5],
        [1.475_238_4, 0.418_529_2, 0.850_761_6, 0.850_759_86],
        [0.0, 2.365_599_9, -0.199_668_53, -0.199_668_12],
        [0.0, -236.560_01, 1_170.880_7, 1_171.878_4],
    ];
    View {
        view_projection: Mat4::from_cols_array_2d(&columns),
        size: Vec2::new(531.0, 654.0),
        eye: Vec3::new(560.0, -980.0, 330.0),
        forward: Vec3::new(-0.486_148_5, 0.850_759_86, -0.199_668_12),
        flat: false,
    }
}

/// A sum of all of `image`'s texels.
fn sum(image: &Image) -> u64 {
    let mut sum = 0xCBF2_9CE4_8422_2325u64;
    for tile in image.tiles() {
        let bytes: &[u8] = tile.as_ref().map_or(&[1], |t| t.as_slice());
        for part in bytes.chunks(8) {
            let v = part.iter().fold(0u64, |v, b| (v << 8) | u64::from(*b));
            sum = (sum ^ v).wrapping_mul(0x0000_0100_0000_01B3);
            sum ^= sum >> 32;
        }
    }
    sum
}

/// A picture as uneven as a photograph.
fn uneven(side: u32, solid: bool) -> Vec<u8> {
    (0..side * side)
        .flat_map(|i| {
            let (x, y) = (i % side, i / side);
            let v = (noise(x, y, 7) >> 24) as u8;
            let on = (x / 64 + y / 64).is_multiple_of(2);
            let v = if on { 200 + v / 5 } else { v / 9 };
            [v, v / 2 + 9, 255 - v, if solid { 255 } else { 90 + v / 2 }]
        })
        .collect()
}

struct Case {
    name: &'static str,
    brush: Brush,
    strength: f32,
    set: fn(&mut StrokeCanvas),
}

fn cases() -> Vec<Case> {
    let hard = Brush {
        hardness: 0.95,
        radius: 60.0,
        color: [200, 60, 40, 255],
        alignment: Alignment::Wrap,
        seed: 3,
        ..Brush::default()
    };
    let with = |name, brush| Case {
        name,
        brush,
        strength: 1.0,
        set: |_| {},
    };
    let picture = Brush {
        tip: Tip::Picture,
        hardness: 1.0,
        ..hard
    };
    let vary = crate::Vary {
        size: 0.4,
        angle: 0.4,
        place: 0.45,
        hue: 0.04,
        saturation: 0.12,
        lightness: 0.14,
        ..Default::default()
    };
    let leaves = Brush {
        radius: 100.0,
        form: Form {
            vary,
            ..Form::default()
        },
        ..picture
    };
    let some = |c: &mut StrokeCanvas| {
        c.set_tip(Some(Arc::new(TipPicture::new(sculpt::alpha::made(
            Made::Leaf,
        )))))
    };
    vec![
        with("hard 60", hard),
        with(
            "hard 200",
            Brush {
                radius: 200.0,
                ..hard
            },
        ),
        with(
            "soft 60",
            Brush {
                hardness: 0.0,
                flow: 0.6,
                ..hard
            },
        ),
        with(
            "weak 60",
            Brush {
                flow: 0.013,
                ..hard
            },
        ),
        Case {
            strength: 0.4,
            ..with("pressed 60", hard)
        },
        with(
            "erase 60",
            Brush {
                kind: BrushKind::Erase,
                ..hard
            },
        ),
        with(
            "hue 60",
            Brush {
                kind: BrushKind::HueShift,
                ..hard
            },
        ),
        with(
            "chalk 60",
            Brush {
                tip: Tip::Chalk,
                grain: 0.7,
                ..hard
            },
        ),
        with(
            "square flat 60",
            Brush {
                tip: Tip::Square,
                form: Form {
                    roundness: 0.4,
                    angle: 45.0,
                    ..Form::default()
                },
                ..hard
            },
        ),
        with(
            "camera 60",
            Brush {
                alignment: Alignment::Camera,
                ..hard
            },
        ),
        with(
            "planar 60",
            Brush {
                alignment: Alignment::Planar,
                ..hard
            },
        ),
        with(
            "uv 60",
            Brush {
                alignment: Alignment::Uv,
                ..hard
            },
        ),
        with(
            "through 60",
            Brush {
                through: true,
                ..hard
            },
        ),
        Case {
            set: some,
            ..with("leaves 100", leaves)
        },
        Case {
            set: some,
            ..with("picture 60", picture)
        },
        Case {
            set: |c| c.lock(true),
            ..with("locked 60", hard)
        },
        Case {
            set: |c| c.keep_to_rows(Some(1500..2300)),
            ..with("rows 60", hard)
        },
        Case {
            set: |c| {
                let mut s = Stencil::new(1024, 1024, uneven(1024, true)).unwrap();
                (s.centre, s.scale) = (Vec2::new(265.0, 360.0), 0.2);
                c.set_through(Some(Through {
                    stencil: Arc::new(s),
                    turned_round: false,
                }));
            },
            ..with(
                "stencil 200",
                Brush {
                    radius: 200.0,
                    ..hard
                },
            )
        },
        Case {
            set: |c| {
                let mut s = Stencil::new(1024, 1024, uneven(1024, false)).unwrap();
                (s.centre, s.scale, s.turn) = (Vec2::new(262.0, 366.0), 0.15, 0.5);
                c.set_through(Some(Through {
                    stencil: Arc::new(s),
                    turned_round: true,
                }));
                c.set_tip(Some(Arc::new(TipPicture::new(sculpt::alpha::made(
                    Made::Leaf,
                )))));
            },
            ..with("stencil leaves 100", leaves)
        },
        Case {
            set: |c| {
                let squares = (0..1024 * 1024u32).flat_map(|i| {
                    let on = (i % 1024 / 64 + i / 1024 / 64).is_multiple_of(2);
                    let v = if on { 255 } else { 20 };
                    [v, v, v, 255]
                });
                let mut s = Stencil::new(1024, 1024, squares.collect()).unwrap();
                (s.centre, s.scale) = (Vec2::new(265.0, 327.0), 0.5);
                c.set_through(Some(Through {
                    stencil: Arc::new(s),
                    turned_round: false,
                }));
            },
            ..with(
                "squares 200",
                Brush {
                    radius: 200.0,
                    ..hard
                },
            )
        },
        with(
            "smudge 30",
            Brush {
                kind: BrushKind::Smudge,
                radius: 30.0,
                ..hard
            },
        ),
    ]
}

/// What was there before: paint of many colours, some see-through, on a part
/// of the texture.
fn before() -> Image {
    let mut image = Image::new(TEXTURE).unwrap();
    for index in 0..image.tile_count() {
        if index % 4 == 1 {
            continue;
        }
        let plain = index % 4 == 2;
        let tile: Vec<u8> = (0..crate::TILE * crate::TILE)
            .flat_map(|i| match plain {
                true => [90, 130, index as u8, 255],
                false => (noise(i, index as u32, 1) | 0x0100_0000).to_le_bytes(),
            })
            .collect();
        image.set_tile(index, Some(Arc::new(tile)));
    }
    image
}

/// Prints what each brush's stroke over the ball gives and takes.
#[test]
#[ignore = "a timing: run in release, with --nocapture"]
fn dense_speed() {
    // (Or a shape of few big triangles: CUBE=1.)
    let on_the_cube = std::env::var("CUBE").is_ok();
    let (surface, view) = match on_the_cube {
        true => (super::tests::cube(), super::tests::front_view()),
        false => (ball(), view()),
    };
    surface.links();
    let depth = DepthMap::of(&surface, Mat4::IDENTITY, &view);
    let painted = before();
    let only = std::env::var("ONLY").ok();
    for case in cases() {
        if only
            .as_ref()
            .is_some_and(|o| !case.name.contains(o.as_str()))
        {
            continue;
        }
        for base in [None, Some(&painted)] {
            let image = base
                .cloned()
                .unwrap_or_else(|| Image::new(TEXTURE).unwrap());
            let mut canvas = StrokeCanvas::new(image);
            canvas.set_laying(Laying::Fine, 3);
            canvas.one_by_one = std::env::var("ONE_BY_ONE").is_ok();
            (case.set)(&mut canvas);
            let mut times = Vec::new();
            for n in 0..4u32 {
                // Over the ball, which is 70 points across.
                let screen = match on_the_cube {
                    true => Vec2::new(150.0 + 25.0 * n as f32, 200.0 - 6.0 * n as f32),
                    false => Vec2::new(252.0 + 9.0 * n as f32, 372.0 - 3.0 * n as f32),
                };
                let far = view.unproject(screen, 0.5).unwrap();
                let way = (far - view.eye).normalize();
                let (d, _) = surface.hit(view.eye, way).unwrap();
                let world = view.eye + way * d;
                let away = (world - view.eye).dot(view.forward);
                let per_point = away * 2.0 / (2.413 * view.size.y);
                let job = DabJob {
                    target: Target {
                        surface: &surface,
                        slots: &[0],
                        model: Mat4::IDENTITY,
                        view: &view,
                        depth: Some(&depth),
                    },
                    brush: case.brush,
                    dab: Dab {
                        screen,
                        world,
                        radius: case.brush.radius,
                        world_radius: case.brush.radius * per_point,
                        strength: case.strength,
                        angle: 0.0,
                        way: Vec3::new(0.8, 0.6, 0.0),
                        seed: n,
                        lean: Vec2::ZERO,
                        mirrored: false,
                        gone: n as f32,
                        sprout: crate::Sprout::None,
                    },
                    laying: Laying::Fine,
                };
                let start = Instant::now();
                paint_dabs(&mut canvas, &[job]);
                times.push(start.elapsed().as_secs_f64() * 1e3);
            }
            let times: Vec<String> = times.iter().map(|t| format!("{t:6.1}")).collect();
            println!(
                "{:<18} {:016x} {:>5} tiles  {}",
                case.name,
                sum(canvas.image()),
                canvas.touched().len(),
                times.join(" ")
            );
        }
    }
}
