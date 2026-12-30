//! Shapes with faces in one plane, on a GPU (decision 0365): while the
//! view turns, the same one shows all the time. Rounding used to pick one
//! pixel by pixel, another way in every picture: over a large area that
//! is flashing, which can bring on a seizure (WCAG 2.3.1).
//!
//! Counted as the accessibility review did: pixels that change from one
//! shape to the other and back while the view turns a little a picture.
//! And nothing else may change for it: what lies a hair further out still
//! hides what is under it, near and far.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set, as CI's window job does.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, GpuSupport, MeshDraw, MeshGeometry, PALETTE_SIZE,
    SurfaceDraw, ViewportRenderer, read_pixels,
};
use tools::Camera;

const SIZE: [u32; 2] = [400, 250];
/// How far the view turns from one picture to the next, and for how many.
const TURN: f32 = 0.6;
const STEPS: usize = 12;

struct Gpu {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let found =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()
            .and_then(|adapter| {
                let (device, queue) =
                    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                        .ok()?;
                Some(Gpu {
                    adapter,
                    device,
                    queue,
                })
            });
    if found.is_none() {
        assert!(
            std::env::var_os("REQUIRE_GPU").is_none(),
            "REQUIRE_GPU is set but no GPU adapter was found"
        );
        eprintln!("No GPU adapter available; skipping the tests of shapes in one plane.");
    }
    found
}

fn renderer(gpu: &Gpu) -> ViewportRenderer {
    ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter))
}

fn plain(key: u64, model: Mat4) -> MeshDraw {
    MeshDraw {
        full_detail: false,
        key,
        model,
        edge_color: [1.0; 4],
        edges: false,
        faces: true,
        points: None,
        faintest: 0.0,
        palette: [0; PALETTE_SIZE],
        surface: SurfaceDraw::Plain,
        outline: None,
        selected: false,
    }
}

/// The colours the two shapes have: told apart by which channel leads.
const COLOURS: [u32; 2] = [0xff20_20f0, 0xfff0_2020];

/// Which shape a pixel shows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shows {
    First,
    Second,
    Neither,
}

fn shape(which: usize, key: u64, model: Mat4) -> MeshDraw {
    let mut draw = plain(key, model);
    draw.palette = [COLOURS[which]; PALETTE_SIZE];
    draw
}

fn setup(camera: &Camera) -> FrameSetup {
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    FrameSetup {
        show_grid: false,
        ..FrameSetup::new(FrameParams {
            view_projection: camera.view_projection(size),
            camera_position: camera.position,
            focus: Vec3::ZERO,
            sky_top: [0.4; 3],
            sky_horizon: [0.28; 3],
            ground: [0.18; 3],
            fine_spacing: None,
            flat_height: camera.ortho_height,
            grid_plane: render::GROUND_PLANE,
            look: FrameLook::default(),
        })
    }
}

fn picture(gpu: &Gpu, renderer: &ViewportRenderer, setup: &FrameSetup) -> Vec<u8> {
    let target = renderer.create_target_with(&gpu.device, SIZE, 1);
    renderer.render(&gpu.device, &gpu.queue, &target, setup);
    read_pixels(&gpu.device, &gpu.queue, &target).unwrap()
}

fn shown(picture: &[u8]) -> Vec<Shows> {
    let which = |p: &[u8]| {
        let (r, b) = (i32::from(p[0]), i32::from(p[2]));
        if r > b + 40 {
            Shows::First
        } else if b > r + 40 {
            Shows::Second
        } else {
            Shows::Neither
        }
    };
    picture.chunks(4).map(which).collect()
}

/// The shapes: a cube (1), a cylinder as wide and as high (2), a plane (3).
fn meshes(gpu: &Gpu, renderer: &mut ViewportRenderer) {
    for (key, kind) in [
        (1, mesh::PrimitiveKind::Cube),
        (2, mesh::PrimitiveKind::Cylinder),
        (3, mesh::PrimitiveKind::Plane),
    ] {
        let mesh = kind.standard().mesh();
        renderer.set_mesh(&gpu.device, key, &MeshGeometry::new(&mesh));
    }
}

/// A camera `turned` degrees round `look_at` and `up` degrees over it.
fn camera(turned: f32, up: f32, away: f32, look_at: Vec3, flat: bool) -> Camera {
    let (turned, up) = (turned.to_radians(), up.to_radians());
    let out = Vec3::new(turned.cos() * up.cos(), turned.sin() * up.cos(), up.sin());
    let camera = Camera::looking_at(look_at + out * away, look_at);
    Camera {
        ortho_height: flat.then_some(away * 0.8),
        ..camera
    }
}

/// Turns the view round `draws`; gives how many pixels change from one
/// shape to the other and back, three times or more over, and the most
/// that change from one picture to the next.
fn flicker(
    gpu: &Gpu,
    renderer: &mut ViewportRenderer,
    draws: &[MeshDraw],
    views: impl Fn(f32) -> Camera,
) -> (usize, usize) {
    renderer.set_draws(&gpu.device, &gpu.queue, 0, draws);
    let mut changes = vec![0u32; (SIZE[0] * SIZE[1]) as usize];
    let mut last: Option<Vec<Shows>> = None;
    let mut most = 0;
    for step in 0..STEPS {
        let seen = shown(&picture(gpu, renderer, &setup(&views(step as f32 * TURN))));
        if let Some(last) = last {
            let mut now = 0;
            for (i, (a, b)) in last.iter().zip(&seen).enumerate() {
                if a != b && *a != Shows::Neither && *b != Shows::Neither {
                    changes[i] += 1;
                    now += 1;
                }
            }
            most = most.max(now);
        }
        last = Some(seen);
    }
    (changes.iter().filter(|c| **c >= 3).count(), most)
}

#[test]
fn faces_in_one_plane_never_flicker_while_the_view_turns() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    meshes(&gpu, &mut renderer);
    let top = |scale: f32| Vec3::new(0.0, 0.0, 100.0 * scale);
    let on_top = Mat4::from_translation(top(1.0)) * Mat4::from_scale(Vec3::splat(0.8));
    // Shaded softly, a shape's corners don't say which way its faces lie.
    for (key, kind) in [
        (11, mesh::PrimitiveKind::Cube),
        (12, mesh::PrimitiveKind::Cylinder),
    ] {
        let soft = joined(&[(kind, Mat4::IDENTITY)]);
        renderer.set_mesh(&gpu.device, key, &MeshGeometry::new(&soft));
    }
    let turned = Mat4::from_rotation_z(0.5) * Mat4::from_scale(Vec3::new(0.9, 0.9, 1.0));
    let pairs: [(&str, [(u64, Mat4); 2]); 7] = [
        (
            "soft: a cylinder as high",
            [(11, Mat4::IDENTITY), (12, Mat4::IDENTITY)],
        ),
        (
            "soft: one turned about",
            [(11, Mat4::IDENTITY), (11, turned)],
        ),
        ("soft on hard", [(1, Mat4::IDENTITY), (11, turned)]),
        (
            "a cylinder as high",
            [(1, Mat4::IDENTITY), (2, Mat4::IDENTITY)],
        ),
        (
            "a copy on itself",
            [(1, Mat4::IDENTITY), (1, Mat4::IDENTITY)],
        ),
        ("a plane on it", [(1, Mat4::IDENTITY), (3, on_top)]),
        (
            "one turned about",
            [
                (1, Mat4::IDENTITY),
                (
                    1,
                    Mat4::from_rotation_z(0.5) * Mat4::from_scale(Vec3::new(0.9, 0.9, 1.0)),
                ),
            ],
        ),
    ];
    let mut worst = Vec::new();
    for (what, pair) in pairs {
        for selected in [None, Some(0), Some(1)] {
            // Everything ten and a hundred times the size, or smaller,
            // seen from as much further away.
            for scale in [0.05, 1.0, 100.0] {
                for (up, away) in [(50.0, 420.0), (4.0, 300.0), (50.0, 1500.0)] {
                    for flat in [false, true] {
                        let draws: Vec<MeshDraw> = (0..2)
                            .map(|i| {
                                let (key, model) = pair[i];
                                let bigger = Mat4::from_scale(Vec3::splat(scale));
                                let mut draw = shape(i, key, bigger * model);
                                draw.selected = selected == Some(i);
                                draw
                            })
                            .collect();
                        let (flickers, most) = flicker(&gpu, &mut renderer, &draws, |turn| {
                            camera(30.0 + turn, up + turn * 0.1, away * scale, top(scale), flat)
                        });
                        if flickers > 0 {
                            worst.push((flickers, most, what, selected, scale, up, away, flat));
                        }
                    }
                }
            }
        }
    }
    worst.sort_by_key(|w| std::cmp::Reverse(w.0));
    for w in worst.iter().take(20) {
        eprintln!("{w:?}");
    }
    let total: usize = worst.iter().map(|w| w.0).sum();
    eprintln!("{} of 378 ways flicker, {total} pixels in all", worst.len());
    // A pixel at the edge of a shape may go to and fro as it moves.
    assert!(
        worst.iter().all(|w| w.0 <= 12),
        "{} ways flicker, {total} pixels: {:?}",
        worst.len(),
        &worst[..worst.len().min(12)]
    );
}

/// `shapes` as one mesh, the later ones of another material.
fn joined(shapes: &[(mesh::PrimitiveKind, Mat4)]) -> mesh::Mesh {
    let mut out = mesh::Mesh::new();
    let mut later = Vec::new();
    for (i, (kind, place)) in shapes.iter().enumerate() {
        let shape = kind.standard().mesh();
        let ids: std::collections::HashMap<_, _> = shape
            .vertices()
            .map(|(v, p)| (v, out.add_vertex(place.transform_point3(p)).unwrap()))
            .collect();
        for (_, corners) in shape.faces() {
            let corners: Vec<_> = corners.iter().map(|v| ids[v]).collect();
            let face = out.add_face(&corners).unwrap();
            if i > 0 {
                later.push(face);
            }
        }
    }
    mesh::material::set_material(&mut out, &later, 1);
    out
}

#[test]
fn faces_in_one_plane_inside_one_shape_never_flicker_either() {
    // Shapes joined into one (decision 0372): nothing between objects can
    // tell their faces apart.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    use mesh::PrimitiveKind::{Cube, Cylinder, Plane};
    let on_top = Mat4::from_translation(Vec3::Z * 100.0) * Mat4::from_scale(Vec3::splat(0.8));
    let turned = Mat4::from_rotation_z(0.5) * Mat4::from_scale(Vec3::new(0.9, 0.9, 1.0));
    let all = [
        ("a cylinder as high", Cylinder, Mat4::IDENTITY),
        ("a copy on itself", Cube, Mat4::IDENTITY),
        ("a plane on it", Plane, on_top),
        ("one turned about", Cube, turned),
    ];
    let mut worst = Vec::new();
    for (what, kind, place) in all {
        let both = joined(&[(Cube, Mat4::IDENTITY), (kind, place)]);
        renderer.set_mesh(&gpu.device, 9, &MeshGeometry::new(&both));
        for scale in [0.05, 1.0, 100.0] {
            for (up, away) in [(50.0, 420.0), (4.0, 300.0), (50.0, 1500.0)] {
                for flat in [false, true] {
                    let mut draw = plain(9, Mat4::from_scale(Vec3::splat(scale)));
                    draw.palette[..2].copy_from_slice(&COLOURS);
                    let look_at = Vec3::new(0.0, 0.0, 100.0 * scale);
                    let (flickers, most) = flicker(&gpu, &mut renderer, &[draw], |turn| {
                        camera(30.0 + turn, up + turn * 0.1, away * scale, look_at, flat)
                    });
                    if flickers > 0 {
                        worst.push((flickers, most, what, scale, up, away, flat));
                    }
                    // The later polygons are the ones that show: from
                    // above, the second colour covers more than a little.
                    if up > 10.0 {
                        let seen = shown(&picture(
                            &gpu,
                            &renderer,
                            &setup(&camera(30.0, 80.0, away * scale, look_at, flat)),
                        ));
                        let count = |of| seen.iter().filter(|s| **s == of).count();
                        let (first, second) = (count(Shows::First), count(Shows::Second));
                        assert!(second * 2 > first, "{what}: {second} of {first}");
                    }
                }
            }
        }
    }
    worst.sort_by_key(|w| std::cmp::Reverse(w.0));
    for w in worst.iter().take(12) {
        eprintln!("{w:?}");
    }
    let total: usize = worst.iter().map(|w| w.0).sum();
    eprintln!(
        "inside one shape: {} of 72 ways flicker, {total} pixels",
        worst.len()
    );
    assert!(
        worst.iter().all(|w| w.0 <= 12),
        "{} ways flicker, {total} pixels: {:?}",
        worst.len(),
        &worst[..worst.len().min(12)]
    );
}

#[test]
fn a_selected_shape_shows_whole_over_its_copy() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    meshes(&gpu, &mut renderer);
    for flat in [false, true] {
        for chosen in [0, 1] {
            for step in 0..STEPS {
                let mut draws = [0, 1].map(|i| shape(i, 1, Mat4::IDENTITY));
                draws[chosen].selected = true;
                for draw in &mut draws {
                    draw.edges = true;
                    draw.edge_color = [0.0, 0.0, 0.0, 1.0];
                }
                let view = camera(step as f32 * TURN, 40.0, 420.0, Vec3::ZERO, flat);
                let setup = FrameSetup {
                    selection_outline: ([0.0, 1.0, 0.0], 3.0),
                    ..setup(&view)
                };
                renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
                let both = picture(&gpu, &renderer, &setup);
                // As if it were alone (but for the other's edges, which lie
                // on its own): its faces and its outline.
                draws[1 - chosen].faces = false;
                renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
                let alone = picture(&gpu, &renderer, &setup);
                let differ = both
                    .chunks(4)
                    .zip(alone.chunks(4))
                    .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 60))
                    .count();
                assert!(differ <= 30, "{differ} pixels at step {step}, flat: {flat}");
            }
        }
    }
}

#[test]
fn what_lies_a_hair_further_out_still_hides_what_is_under_it() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    meshes(&gpu, &mut renderer);
    // A plate a millimetre over a selected cube's top, and one a
    // millimetre over that: from 3 m, 12 m and 40 m away.
    let plate = |z: f32| {
        Mat4::from_translation(Vec3::new(0.0, 0.0, z)) * Mat4::from_scale(Vec3::splat(0.99))
    };
    for flat in [false, true] {
        for away in [300.0, 1200.0, 4000.0] {
            for up in [80.0, 45.0, 15.0] {
                let mut cube = shape(0, 1, Mat4::IDENTITY);
                cube.selected = true;
                let draws = [cube, shape(1, 3, plate(100.1))];
                renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
                let view = camera(25.0, up, away, Vec3::new(0.0, 0.0, 100.0), flat);
                let setup = setup(&view);
                let seen = shown(&picture(&gpu, &renderer, &setup));
                renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws[1..]);
                let alone = shown(&picture(&gpu, &renderer, &setup));
                let whole = alone.iter().filter(|s| **s == Shows::Second).count();
                let through = seen
                    .iter()
                    .zip(&alone)
                    .filter(|(a, b)| **b == Shows::Second && **a == Shows::First)
                    .count();
                eprintln!("{away} cm, {up} degrees, flat {flat}: {through} of {whole}");
                assert!(
                    through <= 4,
                    "{through} of {whole} pixels at {away} cm, {up} degrees, flat: {flat}"
                );
            }
        }
    }
}

/// How many pixels' worth of black lines `with` has more than `without`:
/// a line lying across two pixels counts as much as one that fills one.
fn ink(with: &[u8], without: &[u8]) -> f32 {
    let darker = |(a, b): (&[u8], &[u8])| {
        // As light, not as the screen's numbers: that is what is mixed.
        let light = |p: &[u8]| -> f32 {
            p[..3]
                .iter()
                .map(|c| (f32::from(*c) / 255.0).powf(2.2))
                .sum()
        };
        (1.0 - light(a) / light(b).max(1e-3)).max(0.0)
    };
    with.chunks(4).zip(without.chunks(4)).map(darker).sum()
}

#[test]
fn a_shapes_edges_lie_on_it_wherever_it_stands() {
    // Places far from the middle of the world round more coarsely: the
    // edges must not go in and out of the faces they lie on.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    meshes(&gpu, &mut renderer);
    for flat in [false, true] {
        for step in 0..STEPS {
            let mut found = Vec::new();
            for middle in [Vec3::ZERO, Vec3::new(20_000.0, -30_000.0, 0.0)] {
                // Straight at a side, where a face has no slope.
                let look_at = middle + Vec3::new(0.0, 0.0, 50.0);
                let view = camera(step as f32 * TURN - 3.0, 0.5, 260.0, look_at, flat);
                let setup = setup(&view);
                let mut draw = shape(0, 1, Mat4::from_translation(middle));
                draw.edge_color = [0.0, 0.0, 0.0, 1.0];
                let [without, with] = [false, true].map(|edges| {
                    draw.edges = edges;
                    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
                    picture(&gpu, &renderer, &setup)
                });
                // The four edges round the side it looks at are in full
                // sight: so many pixels long.
                let half = Vec2::new(SIZE[0] as f32, SIZE[1] as f32) * 0.5;
                let corners =
                    [(-50.0, 0.0), (50.0, 0.0), (50.0, 100.0), (-50.0, 100.0)].map(|(y, z)| {
                        let clip = setup.frame.view_projection
                            * (middle + Vec3::new(50.0, y, z)).extend(1.0);
                        Vec2::new(clip.x, clip.y) / clip.w * half
                    });
                let round: f32 = (0..4)
                    .map(|i| corners[i].distance(corners[(i + 1) % 4]))
                    .sum();
                found.push(ink(&with, &without) / round);
            }
            eprintln!("step {step}, flat {flat}: {found:?}");
            // (A little of a line is lost where one ends on another.)
            assert!(
                found.iter().all(|share| *share > 0.9),
                "edges come and go: {found:?} of them shown; step {step}, flat: {flat}"
            );
        }
    }
}
