//! Smoother lines, highlights and backdrop, and the Smoothing setting
//! (the viewport overhaul, milestone 5, decision 0316), checked on a GPU
//! by numbers: each line gives a pixel what it covers of it at any slope,
//! with and without several samples a pixel; the backdrop has no steps;
//! highlights roll off without flattening and mid-tones stay; the screen
//! effects are one draw over what objects cover; and one renderer draws
//! images of either number of samples in any order, never from what it
//! kept of the other.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set, as CI's window job does.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry, Overlay,
    PALETTE_SIZE, Pipelines, SurfaceDraw, ViewportRenderer, read_pixels,
};
use tools::Camera;

const SIZE: [u32; 2] = [320, 200];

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
        eprintln!("No GPU adapter available; skipping the smoothing tests.");
    }
    found
}

fn renderer(gpu: &Gpu) -> ViewportRenderer {
    ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter))
}

/// The look's lights and backdrop don't matter to most tests here; its
/// finish does.
fn look(finish: bool) -> FrameLook {
    FrameLook {
        finish,
        ..FrameLook::default()
    }
}

fn params(camera: &Camera, look: FrameLook) -> FrameParams {
    FrameParams {
        view_projection: camera.view_projection(Vec2::new(SIZE[0] as f32, SIZE[1] as f32)),
        camera_position: camera.position,
        focus: Vec3::ZERO,
        sky_top: [0.0; 3],
        sky_horizon: [0.0; 3],
        ground: [0.0; 3],
        fine_spacing: None,
        flat_height: camera.ortho_height,
        grid_plane: render::GROUND_PLANE,
        look,
    }
}

/// A flat view from the front, a centimetre a pixel, X right and Z up,
/// the origin in the middle.
fn flat() -> Camera {
    Camera {
        ortho_height: Some(SIZE[1] as f32),
        ..Camera::looking_at(Vec3::new(0.0, -500.0, 0.0), Vec3::ZERO)
    }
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
        faintest: 1.0,
        palette: [0; PALETTE_SIZE],
        surface: SurfaceDraw::Plain,
        outline: None,
        selected: false,
    }
}

fn shot(
    gpu: &Gpu,
    renderer: &ViewportRenderer,
    samples: u32,
    setup: &FrameSetup,
) -> (Vec<u8>, FrameStats) {
    let target = renderer.create_target_with(&gpu.device, SIZE, samples);
    let stats = renderer.render(&gpu.device, &gpu.queue, &target, setup);
    (
        read_pixels(&gpu.device, &gpu.queue, &target).unwrap(),
        stats,
    )
}

/// The red of pixel `x`, `y` as linear light.
fn light(picture: &[u8], x: u32, y: u32) -> f32 {
    let at = ((y * SIZE[0] + x) * 4) as usize;
    render::srgb_to_linear(f32::from(picture[at]) / 255.0)
}

/// How much of pixel `x`, `y` a line from `a` to `b` (pixels from the
/// image's middle, y up), `width` wide and running `cap` past its ends,
/// truly covers: counted at 32 × 32 places in it.
fn truly_covered(x: u32, y: u32, a: Vec2, b: Vec2, width: f32, cap: f32) -> f32 {
    let along = (b - a).normalize();
    let across = Vec2::new(-along.y, along.x);
    // Nowhere near it: nothing to count.
    let middle = Vec2::new(
        x as f32 + 0.5 - SIZE[0] as f32 * 0.5,
        SIZE[1] as f32 * 0.5 - y as f32 - 0.5,
    );
    if (middle - a).dot(across).abs() > width * 0.5 + 1.0 {
        return 0.0;
    }
    let mut inside = 0;
    for i in 0..32 {
        for j in 0..32 {
            let at = Vec2::new(
                x as f32 + (i as f32 + 0.5) / 32.0 - SIZE[0] as f32 * 0.5,
                SIZE[1] as f32 * 0.5 - y as f32 - (j as f32 + 0.5) / 32.0,
            );
            let (t, s) = ((at - a).dot(along), (at - a).dot(across));
            let long = t >= -cap && t <= (b - a).length() + cap;
            inside += u32::from(long && s.abs() <= width * 0.5);
        }
    }
    inside as f32 / 1024.0
}

/// How far off what the line truly covers the drawn pixels are: the
/// average over the pixels it touches, and the most.
fn off_the_truth(picture: &[u8], a: Vec2, b: Vec2, width: f32, cap: f32) -> (f32, f32) {
    let (mut total, mut most, mut touched) = (0.0f32, 0.0f32, 0);
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let want = truly_covered(x, y, a, b, width, cap);
            let got = light(picture, x, y);
            if want > 0.0 || got > 0.0 {
                let off = (want - got).abs();
                total += off;
                most = most.max(off);
                touched += 1;
            }
        }
    }
    (total / touched.max(1) as f32, most)
}

/// Lines from nearly level to nearly upright.
const SLOPES: [f32; 7] = [0.0, 0.03, 0.09, 0.3, 0.785, 1.3, 1.54];

fn line_at(slope: f32) -> (Vec2, Vec2) {
    let way = Vec2::from_angle(slope);
    // Off the pixels' own grid.
    let middle = Vec2::new(3.3, -7.2);
    (middle - way * 80.0, middle + way * 80.0)
}

fn in_world(p: Vec2) -> Vec3 {
    Vec3::new(p.x, 0.0, p.y)
}

#[test]
fn a_line_gives_each_pixel_what_it_covers_of_it_at_every_slope() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let mut worst_before = 0.0f32;
    for width in [1.0, 4.5] {
        for slope in SLOPES {
            let (a, b) = line_at(slope);
            let mut overlay = Overlay::default();
            overlay.line(in_world(a), in_world(b), width, [1.0; 4]);
            renderer.set_overlay(&gpu.device, &overlay);
            let mut draw = |finish, samples| {
                let setup = FrameSetup {
                    show_grid: false,
                    ..FrameSetup::new(params(&flat(), look(finish)))
                };
                let (picture, _) = shot(&gpu, &renderer, samples, &setup);
                off_the_truth(&picture, a, b, width, width * 0.5)
            };
            // With four samples and without, alike.
            for samples in [4, 1] {
                let (average, most) = draw(true, samples);
                assert!(
                    average < 0.04 && most < 0.16,
                    "{width} px at {slope}, {samples} samples: {average} off on average, {most} at most"
                );
            }
            // Without the finish, one sample a pixel still smooths them.
            let (average, _) = draw(false, 1);
            assert!(average < 0.04, "Classic without samples: {average}");
            // As before it, by the samples alone.
            worst_before = worst_before.max(draw(false, 4).1);
        }
    }
    // A quarter of a pixel is as fine as four samples can tell.
    assert!(
        worst_before > 0.2,
        "the comparison means something: {worst_before}"
    );
}

#[test]
fn edges_are_smoothed_as_the_overlays_lines_are() {
    // An object's edge, read from storage, through the same strips: one
    // lone edge of a thin triangle's three.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    if !renderer.pipelines().vertex_storage() {
        return;
    }
    for slope in SLOPES {
        let (a, b) = line_at(slope);
        // The other two edges run far out of the view and back.
        let far = Vec2::new(-(b - a).y, (b - a).x) * 1000.0;
        let mut mesh = mesh::Mesh::new();
        let ids = [a, b, b + far, a + far].map(|p| mesh.add_vertex(in_world(p)).unwrap());
        mesh.add_face(&ids).unwrap();
        renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&mesh));
        let draw = MeshDraw {
            faces: false,
            edges: true,
            ..plain(1, Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let setup = FrameSetup {
            show_grid: false,
            edge_width: 2.0,
            ..FrameSetup::new(params(&flat(), look(true)))
        };
        let pictures = [4, 1].map(|samples| shot(&gpu, &renderer, samples, &setup).0);
        for (picture, samples) in pictures.iter().zip([4, 1]) {
            // Along the edge's middle part, away from its corners.
            let (middle, way) = ((a + b) * 0.5, (b - a).normalize() * 60.0);
            let mut most = 0.0f32;
            for y in 0..SIZE[1] {
                for x in 0..SIZE[0] {
                    let at = Vec2::new(
                        x as f32 + 0.5 - SIZE[0] as f32 * 0.5,
                        SIZE[1] as f32 * 0.5 - y as f32 - 0.5,
                    );
                    if (at - middle).dot(way.normalize()).abs() < 55.0 {
                        let want = truly_covered(x, y, middle - way, middle + way, 2.0, 0.0);
                        most = most.max((want - light(picture, x, y)).abs());
                    }
                }
            }
            assert!(most < 0.16, "{samples} samples at {slope}: {most} off");
        }
    }
}

#[test]
fn edges_a_pixel_or_two_long_are_left_to_the_samples() {
    // A heavy shape's edges, millions of them that short: drawn exactly
    // as before the finish, at its cost. Longer ones aren't.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    if !renderer.pipelines().vertex_storage() || renderer.sample_count() < 4 {
        return;
    }
    let ball = mesh::samples::heavy_ball(5_000, 40.0);
    renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&ball));
    let mut same = |scale: f32| {
        let draw = MeshDraw {
            faces: false,
            edges: true,
            ..plain(1, Mat4::from_scale(Vec3::splat(scale)))
        };
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let [with, without] = [true, false].map(|finish| {
            let setup = FrameSetup {
                show_grid: false,
                ..FrameSetup::new(params(&flat(), look(finish)))
            };
            shot(&gpu, &renderer, 4, &setup).0
        });
        assert!(with.chunks(4).any(|p| p[0] > 100), "the edges show");
        with == without
    };
    // A centimetre a pixel: about 2 cm long on the ball as it is.
    assert!(same(0.6), "short edges by the samples alone");
    assert!(!same(4.0), "long ones fade their own sides");
}

#[test]
fn a_line_running_behind_the_camera_is_drawn_where_it_is() {
    // An overlay line from in front of the camera to behind it: only the
    // part in front shows, along the right way on screen.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let camera = Camera::looking_at(Vec3::new(0.0, -300.0, 60.0), Vec3::new(0.0, 0.0, 20.0));
    let (front, behind) = (Vec3::new(40.0, 100.0, 0.0), Vec3::new(-30.0, -900.0, 0.0));
    // The same line cut off a little in front of the camera.
    let cut = front + (behind - front) * 0.39;
    for finish in [true, false] {
        let setup = FrameSetup {
            show_grid: false,
            ..FrameSetup::new(params(&camera, look(finish)))
        };
        let pictures = [behind, cut].map(|end| {
            let mut overlay = Overlay::default();
            overlay.line(front, end, 3.0, [1.0; 4]);
            renderer.set_overlay(&gpu.device, &overlay);
            shot(&gpu, &renderer, 4, &setup).0
        });
        let lit = |p: &[u8]| p.chunks(4).filter(|c| c[0] > 60).count();
        assert!(lit(&pictures[1]) > 150, "the line shows");
        let off = pictures[0]
            .chunks(4)
            .zip(pictures[1].chunks(4))
            .filter(|(a, b)| a[0].abs_diff(b[0]) > 12)
            .count();
        assert!(off < 12, "finish {finish}: {off} pixels differ");
    }
}

/// The backdrop of the standard look, seen level so that it runs from the
/// ground's colour to the sky's.
fn backdrop(finish: bool) -> FrameSetup {
    let camera = Camera::looking_at(Vec3::new(0.0, -300.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
    let colour = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    FrameSetup {
        show_grid: false,
        ..FrameSetup::new(FrameParams {
            sky_top: colour([0x65, 0x67, 0x6b]),
            sky_horizon: colour([0x46, 0x47, 0x4b]),
            ground: colour([0x2d, 0x2e, 0x31]),
            ..params(
                &camera,
                FrameLook {
                    horizon_line: false,
                    ..look(finish)
                },
            )
        })
    }
}

#[test]
fn the_backdrop_has_no_steps() {
    let Some(gpu) = gpu() else { return };
    let renderer = renderer(&gpu);
    // The average level of each row of a block of columns in the middle,
    // where the gradient is the same all along a row.
    let rows = |finish, samples| -> (Vec<f32>, Vec<u8>) {
        let (picture, _) = shot(&gpu, &renderer, samples, &backdrop(finish));
        let rows = (0..SIZE[1])
            .map(|y| {
                let block = 144..176u32;
                let level = |x: u32| f32::from(picture[((y * SIZE[0] + x) * 4) as usize]);
                block.clone().map(level).sum::<f32>() / block.len() as f32
            })
            .collect();
        (rows, picture)
    };
    let steepest = |rows: &[f32]| {
        // Between the averages of eight rows and the next eight... one
        // row on: a step shows as a jump, a gradient doesn't.
        rows.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    let (before, stepped) = rows(false, 4);
    assert!(steepest(&before) > 0.9, "a step was a whole level");
    for samples in [4, 1] {
        let (after, picture) = rows(true, samples);
        assert!(
            steepest(&after) < 0.75,
            "{samples} samples: a step of {} levels",
            steepest(&after)
        );
        // The colour is the same, never more than a level off anywhere.
        for (a, b) in before.iter().zip(&after) {
            assert!((a - b).abs() < 0.8, "{a} against {b}");
        }
        let most = picture.iter().zip(&stepped).map(|(a, b)| a.abs_diff(*b));
        assert!(most.max().unwrap() <= 1);
        // And the same every frame: nothing shimmers.
        assert!(picture == rows(true, samples).1);
    }
    // A flat view's plain backdrop stays one colour.
    let setup = FrameSetup {
        show_grid: false,
        ..FrameSetup::new(FrameParams {
            sky_horizon: [0.3; 3],
            ..params(&flat(), look(true))
        })
    };
    let (picture, _) = shot(&gpu, &renderer, 1, &setup);
    assert!(picture.chunks(4).all(|p| p == &picture[..4]));
}

#[test]
fn highlights_roll_off_and_everything_darker_stays() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let ball = mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides: 96,
        rings: 48,
    });
    renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&ball.mesh()));
    let camera = Camera::looking_at(Vec3::new(60.0, -140.0, 90.0), Vec3::ZERO);
    // Studio's lights: a strong key light and shine.
    let studio = |finish| FrameLook {
        main_light: 0.8,
        camera_light: 0.08,
        shine: 0.3,
        ..look(finish)
    };
    let mut draw = |grey: f32, finish| {
        let draw = MeshDraw {
            palette: render::palette(&[[grey; 3]]),
            ..plain(1, Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let setup = FrameSetup {
            show_grid: false,
            ..FrameSetup::new(params(&camera, studio(finish)))
        };
        // One sample a pixel: no pixel mixes the ball with the backdrop.
        shot(&gpu, &renderer, 1, &setup).0
    };
    let flat_white = |p: &[u8]| p.chunks(4).filter(|c| c[..3] == [255; 3]).count();
    let (before, after) = (draw(1.0, false), draw(1.0, true));
    assert!(flat_white(&before) > 2_000, "white flattened into white");
    assert!(
        flat_white(&after) < 40,
        "{} pixels still do",
        flat_white(&after)
    );
    // Linear 0.8, where the curve starts, is level 231: up to there not a
    // level changes; above it nothing gets brighter, nor much darker, and
    // what was brighter stays so.
    for (a, b) in before.chunks(4).zip(after.chunks(4)) {
        if a[0] <= 230 {
            assert_eq!(a, b);
        } else {
            // (A level more only where rounding falls the other way.)
            let near = b[0] <= a[0].saturating_add(1) && a[0].saturating_sub(b[0]) <= 8;
            assert!(near, "{} became {}", a[0], b[0]);
            assert!(b[0] >= 230);
        }
    }
    // The standard grey never gets near it.
    assert!(draw(0.5, false) == draw(0.5, true));
}

/// A ball small in the view, `selected` or not.
fn small_ball(renderer: &mut ViewportRenderer, gpu: &Gpu, selected: bool) -> Camera {
    let ball = mesh::PrimitiveKind::Sphere.standard().mesh();
    renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&ball));
    let draw = MeshDraw {
        selected,
        ..plain(1, Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
    Camera::looking_at(Vec3::new(500.0, -900.0, 500.0), Vec3::new(100.0, 0.0, 0.0))
}

#[test]
fn the_screen_effects_are_one_draw_over_what_objects_cover() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let camera = small_ball(&mut renderer, &gpu, true);
    let setup = |cavity, width, cull| FrameSetup {
        show_cavity: cavity,
        selection_outline: ([0.9, 0.45, 0.05], width),
        cull,
        ..FrameSetup::new(params(&camera, look(true)))
    };
    let samples = 4;
    let whole = u64::from(SIZE[0]) * u64::from(SIZE[1]) * u64::from(renderer.samples(samples));
    let (_, plain) = shot(&gpu, &renderer, samples, &setup(false, 0.0, true));
    assert_eq!((plain.passes, plain.whole_view_draws), (2, 2));
    assert_eq!(plain.whole_view_samples, whole * 2);
    // Cavity and the outline together: one draw more, over a small part.
    let (picture, both) = shot(&gpu, &renderer, samples, &setup(true, 3.0, true));
    assert_eq!((both.passes, both.whole_view_draws), (3, 3));
    let part = both.whole_view_samples - whole * 2;
    assert!(part > 0 && part < whole / 10, "{part} of {whole}");
    // Worked out for the whole view it's the same picture, to the bit.
    let (everywhere, all) = shot(&gpu, &renderer, samples, &setup(true, 3.0, false));
    assert_eq!(all.whole_view_samples, whole * 3);
    assert!(picture == everywhere);
    // Nothing selected and no cavity: no draw for them, whatever width
    // the outline would have.
    let camera = small_ball(&mut renderer, &gpu, false);
    let none = FrameSetup {
        selection_outline: ([0.9, 0.45, 0.05], 3.0),
        ..FrameSetup::new(params(&camera, look(true)))
    };
    let (_, stats) = shot(&gpu, &renderer, samples, &none);
    assert_eq!((stats.passes, stats.whole_view_draws), (2, 2));
}

#[test]
fn without_samples_the_selections_outline_ends_softly_all_round() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    small_ball(&mut renderer, &gpu, true);
    // The ball large, on black: what is orange is outline.
    let camera = Camera::looking_at(Vec3::new(90.0, -160.0, 100.0), Vec3::new(0.0, 0.0, 50.0));
    let setup = FrameSetup {
        show_grid: false,
        selection_outline: ([1.0, 0.0, 0.0], 3.0),
        ..FrameSetup::new(params(&camera, look(true)))
    };
    let ring = |samples| {
        let (picture, _) = shot(&gpu, &renderer, samples, &setup);
        let red: Vec<f32> = picture
            .chunks(4)
            .filter(|p| p[0] > 4 && p[1] < p[0] / 4)
            .map(|p| render::srgb_to_linear(f32::from(p[0]) / 255.0))
            .collect();
        let part = red.iter().filter(|c| (0.05..0.95).contains(*c)).count();
        // What the ball itself covers, as grey as it is.
        let ball = picture.chunks(4).filter(|p| p[1] > 60).count();
        (red.iter().sum::<f32>(), part, ball)
    };
    for samples in [4, 1] {
        let (area, _, ball) = ring(samples);
        // A round shape covering this much, with a band 3 pixels wide.
        let radius = (ball as f32 / std::f32::consts::PI).sqrt();
        let want = std::f32::consts::PI * ((radius + 3.0).powi(2) - radius.powi(2));
        assert!(
            (area / want - 1.0).abs() < 0.15,
            "{samples} samples: {area} against {want}"
        );
    }
    let (_, part, _) = ring(1);
    assert!(part > 150, "only {part} pixels of it are partly covered");
}

#[test]
fn one_renderer_draws_images_of_either_smoothing_in_any_order() {
    // What the Smoothing setting asks for while the app runs: other
    // images, other pipelines, other kept surfaces and a trial copy of
    // its own, everything else as it was.
    let Some(gpu) = gpu() else { return };
    let support = GpuSupport::of(&gpu.adapter);
    let mut renderer = renderer(&gpu);
    let camera = small_ball(&mut renderer, &gpu, true);
    let setup = FrameSetup {
        show_cavity: true,
        selection_outline: ([0.9, 0.45, 0.05], 2.0),
        keep_from_triangles: 0,
        ..FrameSetup::new(params(&camera, look(true)))
    };
    let hover = |renderer: &mut ViewportRenderer, n: u32| {
        let mut overlay = Overlay::default();
        overlay.point(Vec3::new(n as f32 * 7.0, -50.0, 50.0), 9.0, [1.0; 4]);
        renderer.set_overlay(&gpu.device, &overlay);
    };
    // The same picture drawn whole by a renderer that never drew another.
    let alone = |samples: u32, n: u32| {
        let mut own = ViewportRenderer::new(&gpu.device, support);
        small_ball(&mut own, &gpu, true);
        hover(&mut own, n);
        let whole = FrameSetup {
            keep_surfaces: false,
            ..setup
        };
        shot(&gpu, &own, samples, &whole).0
    };
    let most = support.sample_count;
    let mut target = renderer.create_target_with(&gpu.device, SIZE, 4);
    assert_eq!(target.samples(), most);
    let mut made = Vec::new();
    let mut n = 0;
    for samples in [4, 1, 4, 1, 1, 4] {
        if target.samples() != renderer.samples(samples) {
            // The setting changed: the view gets other images.
            target = renderer.create_target_with(&gpu.device, SIZE, samples);
        }
        assert_eq!(target.samples(), if samples == 1 { 1 } else { most });
        assert!(renderer.keeps_surfaces_now(&gpu.device, &gpu.queue, samples));
        let before = Pipelines::made_on_this_thread();
        let mut put_back = 0;
        for _ in 0..4 {
            n += 1;
            hover(&mut renderer, n);
            let stats = renderer.render(&gpu.device, &gpu.queue, &target, &setup);
            put_back += u32::from(stats.surfaces_put_back);
            let got = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
            assert!(got == alone(samples, n), "{samples} samples, frame {n}");
        }
        assert!(put_back >= 2, "its surfaces are kept, once at rest");
        let of_its_own = u64::from(target.kept_bytes() > 0);
        assert_eq!(of_its_own, 1);
        let pixels = u64::from(SIZE[0]) * u64::from(SIZE[1]);
        assert_eq!(
            target.kept_bytes(),
            pixels * 4 * u64::from(target.samples())
        );
        made.push(Pipelines::made_on_this_thread() - before);
    }
    // `alone` makes pipelines of its own each time; the renderer itself
    // made each kind of set once, the first time it was drawn with.
    let own = made[2];
    assert!(made[0] > own && made[1] > own, "{made:?}");
    assert!(made[2..].iter().all(|m| *m == own), "{made:?}");
}
