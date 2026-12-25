//! Soft corners and glow (the viewport overhaul, milestone 6, decision
//! 0316), checked on a GPU by numbers: what soft corners shade and what
//! they leave alone, that they neither halo nor flicker, that switched off
//! they leave nothing behind, that they work at any size, smoothing and
//! kind of view and over surfaces kept between frames; and that glow shows
//! only where it is painted, in the previews it belongs to, spilling round
//! it and hidden behind what is in front.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set, as CI's window job does.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry, Overlay,
    PALETTE_SIZE, PaintMap, PaintPreview, SurfaceDraw, ViewportRenderer, read_pixels,
};
use tools::Camera;

const SIZE: [u32; 2] = [480, 300];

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
        eprintln!("No GPU adapter available; skipping the looks' tests.");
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

/// The frame `camera` sees at `size`, with a backdrop and no grid.
fn setup(camera: &Camera, size: [u32; 2]) -> FrameSetup {
    FrameSetup {
        show_grid: false,
        ..FrameSetup::new(FrameParams {
            view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
            camera_position: camera.position,
            focus: Vec3::ZERO,
            sky_top: [0.4; 3],
            sky_horizon: [0.28; 3],
            ground: [0.18; 3],
            fine_spacing: None,
            flat_height: camera.ortho_height,
            grid_plane: render::GROUND_PLANE,
            look: FrameLook {
                finish: true,
                ..FrameLook::default()
            },
        })
    }
}

/// A picture of `setup` in new images.
fn shot(
    gpu: &Gpu,
    renderer: &ViewportRenderer,
    size: [u32; 2],
    samples: u32,
    setup: &FrameSetup,
) -> (Vec<u8>, FrameStats) {
    let target = renderer.create_target_with(&gpu.device, size, samples);
    let stats = renderer.render(&gpu.device, &gpu.queue, &target, setup);
    let picture = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
    (picture, stats)
}

/// How many levels darker each pixel of `after` is than of `before`.
fn darker(before: &[u8], after: &[u8]) -> Vec<i32> {
    before
        .chunks(4)
        .zip(after.chunks(4))
        .map(|(a, b)| i32::from(a[1]) - i32::from(b[1]))
        .collect()
}

/// The pixel of an image of `size` that shows the world's point `at`.
fn pixel(setup: &FrameSetup, size: [u32; 2], at: Vec3) -> usize {
    let clip = setup.frame.view_projection * at.extend(1.0);
    let x = (clip.x / clip.w * 0.5 + 0.5) * size[0] as f32;
    let y = (0.5 - clip.y / clip.w * 0.5) * size[1] as f32;
    y as usize * size[0] as usize + x as usize
}

/// A floor of 400 cm with a wall along its back, and a cube of a metre on
/// it, against the wall: keys 1 (all cubes) and 2 (a smooth ball).
fn corner(gpu: &Gpu, renderer: &mut ViewportRenderer) -> Vec<MeshDraw> {
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let ball = mesh::PrimitiveKind::Sphere.standard().mesh();
    renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&cube));
    renderer.set_mesh(&gpu.device, 2, &MeshGeometry::new(&ball));
    let slab =
        |at: Vec3, scale: Vec3| plain(1, Mat4::from_translation(at) * Mat4::from_scale(scale));
    vec![
        slab(Vec3::new(0.0, 0.0, -20.0), Vec3::new(4.0, 4.0, 0.2)),
        slab(Vec3::new(0.0, 210.0, 0.0), Vec3::new(4.0, 0.2, 2.5)),
        slab(Vec3::new(-60.0, 100.0, 0.0), Vec3::ONE),
    ]
}

fn at_the_corner() -> Camera {
    Camera::looking_at(Vec3::new(180.0, -420.0, 300.0), Vec3::new(0.0, 60.0, 30.0))
}

#[test]
fn soft_corners_shade_where_surfaces_meet_and_leave_open_ones_alone() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let draws = corner(&gpu, &mut renderer);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
    let flat = Camera {
        ortho_height: Some(420.0),
        ..at_the_corner()
    };
    for camera in [at_the_corner(), flat] {
        for samples in [4, 1] {
            let off = setup(&camera, SIZE);
            let on = FrameSetup {
                soft_corners: true,
                ..off
            };
            let (before, plain) = shot(&gpu, &renderer, SIZE, samples, &off);
            let (after, stats) = shot(&gpu, &renderer, SIZE, samples, &on);
            // Three steps in small images, and one draw to lay them on.
            assert_eq!(stats.passes, plain.passes + 4);
            assert_eq!(stats.draws, plain.draws + 4);
            let shade = darker(&before, &after);
            let at = |p: Vec3| shade[pixel(&on, SIZE, p)];
            // Where the floor meets the wall, on both; at the cube's
            // foot, and where it stands against the wall.
            for (what, p) in [
                ("the floor by the wall", Vec3::new(60.0, 196.0, 0.0)),
                ("the wall by the floor", Vec3::new(60.0, 200.0, 4.0)),
                ("the floor by the cube", Vec3::new(-50.0, 46.0, 0.0)),
                ("the cube by the floor", Vec3::new(-50.0, 50.0, 4.0)),
            ] {
                assert!(at(p) >= 8, "{what}: {} levels", at(p));
                assert!(at(p) <= 45, "{what}: soft, not {}", at(p));
            }
            // In the open, nothing (a level here and there: 1 at most on
            // lavapipe, with a little room for other drivers, as in every
            // limit below).
            for (what, p) in [
                ("the floor in front", Vec3::new(40.0, -80.0, 0.0)),
                ("the wall higher up", Vec3::new(100.0, 200.0, 170.0)),
                ("the cube's top in front", Vec3::new(-60.0, 60.0, 100.0)),
            ] {
                assert!(at(p) <= 3, "{what}: {} levels", at(p));
            }
            // Never lighter, and the backdrop exactly as it was.
            assert!(shade.iter().all(|d| *d >= 0));
            let empty: Vec<MeshDraw> = Vec::new();
            renderer.set_draws(&gpu.device, &gpu.queue, 0, &empty);
            let (nothing, _) = shot(&gpu, &renderer, SIZE, samples, &off);
            renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
            let backdrop = nothing.chunks(4).zip(before.chunks(4));
            let backdrop: Vec<bool> = backdrop.map(|(a, b)| a == b).collect();
            assert!(backdrop.iter().filter(|b| **b).count() > 10_000);
            for (i, is_backdrop) in backdrop.iter().enumerate() {
                assert!(!is_backdrop || shade[i] == 0);
            }
        }
    }
}

#[test]
fn soft_corners_shade_nothing_on_a_shape_that_only_bulges() {
    // A ball of few, smoothly shaded pieces, seen all over the view: no
    // spots where its flat pieces meet, no dark rim, no noise.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    corner(&gpu, &mut renderer);
    let row: Vec<MeshDraw> = (-3..=3)
        .map(|i| plain(2, Mat4::from_translation(Vec3::X * 130.0 * i as f32)))
        .collect();
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &row);
    let camera = Camera::looking_at(Vec3::new(0.0, -480.0, 60.0), Vec3::new(0.0, 0.0, 40.0));
    let off = setup(&camera, SIZE);
    let on = FrameSetup {
        soft_corners: true,
        ..off
    };
    for samples in [4, 1] {
        let (before, _) = shot(&gpu, &renderer, SIZE, samples, &off);
        let (after, _) = shot(&gpu, &renderer, SIZE, samples, &on);
        let shade = darker(&before, &after);
        let most = shade.iter().max().unwrap();
        let shaded = shade.iter().filter(|d| **d > 1).count();
        assert!(*most <= 8 && shaded < 60, "{most} levels, {shaded} pixels");
    }
}

#[test]
fn a_shape_far_in_front_of_another_casts_no_halo_on_it() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    corner(&gpu, &mut renderer);
    // A wall filling the view, and a ball three metres in front of it.
    let wall = plain(
        1,
        Mat4::from_translation(Vec3::new(0.0, 300.0, -400.0))
            * Mat4::from_scale(Vec3::new(12.0, 0.2, 9.0)),
    );
    let ball = plain(2, Mat4::IDENTITY);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[wall, ball]);
    let camera = Camera::looking_at(Vec3::new(0.0, -300.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
    let off = setup(&camera, SIZE);
    let on = FrameSetup {
        soft_corners: true,
        ..off
    };
    for samples in [4, 1] {
        let (before, _) = shot(&gpu, &renderer, SIZE, samples, &off);
        let (after, _) = shot(&gpu, &renderer, SIZE, samples, &on);
        // The ball is a circle 61 pixels round in the middle of the view.
        // On its outline a pixel's facing is an average of the ball's and
        // the wall's, and a few of those are shaded by a level or two: 3
        // levels at most in 32 pixels on lavapipe, 4 in 37 on Windows' own
        // software driver. Past it, nothing. A real halo is another thing
        // altogether: with the shader's guard taken out (`near` in
        // `soft_gather_fs` always 1) it's 48 levels in 10 663 pixels,
        // reaching 24 pixels out; without its check of the facing against
        // the depths, 158 pixels of the outline are shaded.
        let (mut on_it, mut most, mut past_it) = (0, 0, 0);
        for (i, shade) in darker(&before, &after).into_iter().enumerate() {
            let at = Vec2::new((i as u32 % SIZE[0]) as f32, (i as u32 / SIZE[0]) as f32);
            let middle = Vec2::new(SIZE[0] as f32, SIZE[1] as f32) * 0.5;
            let past = (at + 0.5).distance(middle) - 61.2;
            if past > 6.0 {
                past_it = past_it.max(shade);
            } else {
                most = most.max(shade);
                on_it += u32::from(shade > 1);
            }
        }
        assert!(
            past_it <= 1,
            "{samples} samples: a halo of {past_it} levels"
        );
        assert!(
            most <= 8 && on_it < 100,
            "{samples} samples: {most} levels at most, {on_it} pixels of the outline"
        );
    }
}

#[test]
fn soft_corners_hold_still_while_the_view_moves() {
    // The same corner seen from a hair further along, a few times over:
    // the shading of what is in the middle of the floor's edge hardly
    // changes from frame to frame.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let draws = corner(&gpu, &mut renderer);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
    let spots: Vec<Vec3> = (0..40)
        .map(|i| Vec3::new(20.0 + 3.0 * i as f32, 192.0, 0.0))
        .chain((0..30).map(|i| Vec3::new(-100.0 + 2.0 * i as f32, 42.0, 0.0)))
        .collect();
    let mut last: Option<Vec<i32>> = None;
    let mut total = 0;
    for step in 0..8 {
        let camera = Camera::looking_at(
            Vec3::new(180.0 + 0.37 * step as f32, -420.0, 300.0),
            Vec3::new(0.0, 60.0, 30.0),
        );
        let off = setup(&camera, SIZE);
        let on = FrameSetup {
            soft_corners: true,
            ..off
        };
        let (before, _) = shot(&gpu, &renderer, SIZE, 4, &off);
        let (after, _) = shot(&gpu, &renderer, SIZE, 4, &on);
        let shade = darker(&before, &after);
        let now: Vec<i32> = spots.iter().map(|p| shade[pixel(&on, SIZE, *p)]).collect();
        assert!(now.iter().sum::<i32>() > 6 * now.len() as i32, "{now:?}");
        if let Some(last) = &last {
            for (a, b) in last.iter().zip(&now) {
                assert!((a - b).abs() <= 6, "a jump from {a} to {b} levels");
                total += (a - b).abs();
            }
        }
        last = Some(now);
    }
    let average = f64::from(total) / (7.0 * spots.len() as f64);
    assert!(average < 0.9, "{average} levels a frame");
}

#[test]
fn soft_corners_fit_any_size_and_look_the_same_bigger() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let draws = corner(&gpu, &mut renderer);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
    let camera = at_the_corner();
    // A view of a pixel, odd ones, a slit each way.
    for size in [[1, 1], [2, 3], [7, 5], [33, 19], [700, 3], [3, 500]] {
        for samples in [4, 1] {
            let off = setup(&camera, size);
            let on = FrameSetup {
                soft_corners: true,
                ..off
            };
            let (before, _) = shot(&gpu, &renderer, size, samples, &off);
            let (after, _) = shot(&gpu, &renderer, size, samples, &on);
            assert!(darker(&before, &after).iter().all(|d| (0..=80).contains(d)));
        }
    }
    // Three times the size: the same shading in the same places.
    let shade = |size: [u32; 2]| {
        let off = setup(&camera, size);
        let on = FrameSetup {
            soft_corners: true,
            ..off
        };
        let (before, _) = shot(&gpu, &renderer, size, 1, &off);
        let (after, _) = shot(&gpu, &renderer, size, 1, &on);
        let shade = darker(&before, &after);
        [
            Vec3::new(60.0, 190.0, 0.0),
            Vec3::new(60.0, 200.0, 10.0),
            Vec3::new(-50.0, 42.0, 0.0),
            Vec3::new(40.0, -80.0, 0.0),
        ]
        .map(|p| shade[pixel(&on, size, p)])
    };
    let (small, huge) = (shade(SIZE), shade([SIZE[0] * 8, SIZE[1] * 8]));
    for (a, b) in small.iter().zip(&huge) {
        assert!((a - b).abs() <= 8, "{small:?} against {huge:?}");
    }
}

#[test]
fn switched_off_soft_corners_leave_nothing_behind() {
    // One view's images, with soft corners off, on and off again: off is
    // the picture it always was, to the bit, for what it always cost.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let draws = corner(&gpu, &mut renderer);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
    let off = FrameSetup {
        show_cavity: true,
        ..setup(&at_the_corner(), SIZE)
    };
    let on = FrameSetup {
        soft_corners: true,
        ..off
    };
    let target = renderer.create_target(&gpu.device, SIZE);
    let draw = |setup: &FrameSetup| {
        let stats = renderer.render(&gpu.device, &gpu.queue, &target, setup);
        let picture = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
        (picture, stats, target.memory_bytes())
    };
    let (before, cost, memory) = draw(&off);
    assert_eq!(target.small_bytes(), 0);
    let (shaded, _, more) = draw(&on);
    assert!(shaded != before);
    // A byte and a half a pixel, held while it is on.
    let pixels = u64::from(SIZE[0] * SIZE[1]);
    assert_eq!(more - memory, pixels * 3 / 2);
    let (after, again, less) = draw(&off);
    assert!(after == before);
    assert_eq!(less, memory);
    assert_eq!(
        (again.passes, again.draws, again.whole_view_samples),
        (cost.passes, cost.draws, cost.whole_view_samples)
    );
    // On, but with no surface to shade: nothing is worked out.
    for nothing in [
        FrameSetup {
            show_faces: false,
            ..on
        },
        FrameSetup { view: 5, ..on },
    ] {
        let (_, stats, held) = draw(&nothing);
        assert_eq!((stats.passes, held), (2, memory));
    }
    // A camera whose numbers aren't numbers shades nothing and holds up
    // nothing.
    let mut broken = on;
    broken.frame.view_projection.x_axis.x = f32::NAN;
    draw(&broken);
}

#[test]
fn the_round_ground_shadows_stay_as_they_are() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    corner(&gpu, &mut renderer);
    let ball = plain(2, Mat4::IDENTITY);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[ball]);
    let camera = Camera::looking_at(Vec3::new(120.0, -300.0, 220.0), Vec3::new(0.0, 0.0, 20.0));
    let mut off = setup(&camera, SIZE);
    off.frame.look.shadows[0] = [0.0, 0.0, 85.0, 0.7];
    let unshadowed = shot(&gpu, &renderer, SIZE, 4, &off).0;
    off.frame.look.shadow_count = 1;
    let on = FrameSetup {
        soft_corners: true,
        ..off
    };
    let before = shot(&gpu, &renderer, SIZE, 4, &off).0;
    let after = shot(&gpu, &renderer, SIZE, 4, &on).0;
    let shadow = darker(&unshadowed, &before);
    assert!(shadow.iter().filter(|d| **d > 10).count() > 1_000);
    // A ball alone has no corners: the ground's shadow, and everything
    // else, is as it was.
    let most = *darker(&before, &after).iter().max().unwrap();
    assert!(most <= 4, "{most} levels");
}

#[test]
fn a_heavy_shape_keeps_its_soft_corners_between_frames() {
    // Kept surfaces (milestone 4) hold the shading: a highlight over them
    // draws no surface and works nothing out again, and the picture is
    // the one a whole frame draws, to the bit.
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let heavy = mesh::samples::heavy_ball(60_000, 50.0);
    renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&heavy));
    renderer.set_mesh(
        &gpu.device,
        2,
        &MeshGeometry::new(&mesh::PrimitiveKind::Cube.standard().mesh()),
    );
    let floor =
        Mat4::from_translation(Vec3::Z * -10.0) * Mat4::from_scale(Vec3::new(3.0, 3.0, 0.1));
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        0,
        &[plain(1, Mat4::IDENTITY), plain(2, floor)],
    );
    let camera = Camera::looking_at(Vec3::new(60.0, -260.0, 120.0), Vec3::new(0.0, 0.0, 30.0));
    for samples in [4, 1] {
        assert!(renderer.keeps_surfaces_now(&gpu.device, &gpu.queue, samples));
        let on = FrameSetup {
            show_cavity: true,
            soft_corners: true,
            keep_from_triangles: 1_000,
            ..setup(&camera, SIZE)
        };
        let target = renderer.create_target_with(&gpu.device, SIZE, samples);
        let mut highlight = |n: u32| {
            let mut overlay = Overlay::default();
            overlay.point(Vec3::new(n as f32, -50.0, 60.0), 9.0, [1.0, 0.5, 0.0, 1.0]);
            renderer.set_overlay(&gpu.device, &overlay);
            let stats = renderer.render(&gpu.device, &gpu.queue, &target, &on);
            let picture = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
            let whole = FrameSetup {
                keep_surfaces: false,
                ..on
            };
            let (fresh, _) = shot(&gpu, &renderer, SIZE, samples, &whole);
            assert!(picture == fresh, "frame {n}, {samples} samples");
            stats
        };
        highlight(0);
        assert!(highlight(1).surfaces_kept);
        for n in 2..5 {
            let stats = highlight(n);
            assert!(stats.surfaces_put_back);
            assert_eq!((stats.surface_triangles, stats.passes), (0, 1));
        }
        // Switched off, the surfaces are drawn again without it.
        let off = FrameSetup {
            soft_corners: false,
            ..on
        };
        let stats = renderer.render(&gpu.device, &gpu.queue, &target, &off);
        assert!(!stats.surfaces_put_back);
        let picture = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
        assert!(picture == shot(&gpu, &renderer, SIZE, samples, &off).0);
    }
}

// -------------------------------------------------------------- glow ---

/// A painted texture: dark, its middle glowing orange when `glows`.
fn painted_maps(gpu: &Gpu, renderer: &mut ViewportRenderer, key: u64, glows: bool) {
    let mut colour = Vec::new();
    let mut glow = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let middle = (x - 32_i32).abs() < 10 && (y - 32_i32).abs() < 10;
            colour.extend_from_slice(&[60, 60, 70, 255]);
            glow.extend_from_slice(if middle {
                &[255, 140, 30, 255]
            } else {
                &[0, 0, 0, 255]
            });
        }
    }
    renderer.set_paint_texture(&gpu.device, &gpu.queue, key, 64, &colour);
    if glows {
        renderer.set_paint_map(&gpu.device, &gpu.queue, key, PaintMap::Glow, 64, &glow);
    }
}

fn painted(key: u64, preview: PaintPreview, glow: f32) -> SurfaceDraw {
    let mut textures = [0u64; PALETTE_SIZE];
    textures[0] = key;
    SurfaceDraw::Painted {
        textures,
        preview,
        light: 0.0,
        bump: 0.0,
        glow,
        environment: 0,
        exposure: 0.0,
        cut_out: false,
    }
}

const PREVIEWS: [PaintPreview; 12] = [
    PaintPreview::Lit,
    PaintPreview::Unlit,
    PaintPreview::Toon,
    PaintPreview::Godot,
    PaintPreview::Values,
    PaintPreview::Squint,
    PaintPreview::GodotToon,
    PaintPreview::Realistic,
    PaintPreview::Roughness,
    PaintPreview::Metal,
    PaintPreview::Height,
    PaintPreview::Glow,
];

/// How many levels lighter each pixel of `after` is than of `before`, in
/// red.
fn lighter(before: &[u8], after: &[u8]) -> Vec<i32> {
    before
        .chunks(4)
        .zip(after.chunks(4))
        .map(|(a, b)| i32::from(b[0]) - i32::from(a[0]))
        .collect()
}

#[test]
fn glow_spills_only_in_the_realistic_and_godot_previews() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    corner(&gpu, &mut renderer);
    painted_maps(&gpu, &mut renderer, 1, true);
    painted_maps(&gpu, &mut renderer, 2, false);
    // The cube's front, the glowing square in its middle.
    let camera = Camera::looking_at(Vec3::new(0.0, -260.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
    let on = setup(&camera, SIZE);
    let off = FrameSetup { glow: false, ..on };
    let mut both = |surface: SurfaceDraw, samples: u32| {
        let draw = MeshDraw {
            surface,
            ..plain(1, Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let (before, plain) = shot(&gpu, &renderer, SIZE, samples, &off);
        let (after, stats) = shot(&gpu, &renderer, SIZE, samples, &on);
        (before, after, plain, stats)
    };
    for preview in PREVIEWS {
        let spreads = preview.spreads_glow();
        let expected = matches!(
            preview,
            PaintPreview::Realistic | PaintPreview::Godot | PaintPreview::GodotToon
        );
        assert_eq!(spreads, expected, "{preview:?}");
        for samples in [4, 1] {
            let (before, after, plain, stats) = both(painted(1, preview, 1.0), samples);
            if !spreads {
                assert!(before == after, "{preview:?}");
                assert_eq!(plain.passes, stats.passes, "{preview:?}");
                continue;
            }
            let light = lighter(&before, &after);
            // Beside the square, and off the cube altogether; not a pixel
            // darker.
            let beside = light[pixel(&on, SIZE, Vec3::new(20.0, -50.0, 50.0))];
            let further = light[pixel(&on, SIZE, Vec3::new(45.0, -50.0, 50.0))];
            assert!(beside > 10, "{preview:?}: {beside} levels beside it");
            assert!(further > 1 && further < beside, "{preview:?}: {further}");
            assert!(light.iter().all(|l| *l >= 0));
            // It fades out: far off, the picture is as it was.
            let corner = SIZE[0] as usize * 4 + 4;
            assert_eq!(light[corner], 0, "{preview:?}");
        }
        // Without a glow map, or with the glow turned right down, nothing
        // is worked out and the picture is the same to the bit.
        for surface in [painted(2, preview, 1.0), painted(1, preview, 0.0)] {
            let (before, after, plain, stats) = both(surface, 4);
            assert!(before == after, "{preview:?}");
            assert_eq!(plain.passes, stats.passes, "{preview:?}");
        }
    }
    // A plain shape, whatever else is uploaded, never glows.
    let (before, after, plain, stats) = both(SurfaceDraw::Plain, 4);
    assert!(before == after && plain.passes == stats.passes);
}

#[test]
fn glow_is_hidden_behind_what_is_in_front_and_let_go_of_after() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    corner(&gpu, &mut renderer);
    painted_maps(&gpu, &mut renderer, 1, true);
    let camera = Camera::looking_at(Vec3::new(0.0, -400.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
    let on = setup(&camera, SIZE);
    let glowing = MeshDraw {
        surface: painted(1, PaintPreview::Realistic, 1.0),
        ..plain(1, Mat4::IDENTITY)
    };
    // A plain cube right in front of it, hiding all of it.
    let screen = plain(
        1,
        Mat4::from_translation(Vec3::new(0.0, -120.0, -20.0)) * Mat4::from_scale(Vec3::splat(1.4)),
    );
    let target = renderer.create_target(&gpu.device, SIZE);
    let mut draw = |draws: &[MeshDraw], setup: &FrameSetup| {
        renderer.set_draws(&gpu.device, &gpu.queue, 0, draws);
        renderer.render(&gpu.device, &gpu.queue, &target, setup);
        let picture = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
        (picture, target.small_bytes())
    };
    let off = FrameSetup { glow: false, ..on };
    let (seen_off, none) = draw(&[glowing], &off);
    let (seen, held) = draw(&[glowing], &on);
    assert!(lighter(&seen_off, &seen).iter().any(|l| *l > 40));
    assert_eq!(none, 0);
    // About four bytes a pixel, while it glows.
    let pixels = u64::from(SIZE[0] * SIZE[1]);
    assert!(held > pixels * 3 && held < pixels * 4, "{held}");
    let (hidden_off, _) = draw(&[glowing, screen], &off);
    let (hidden, _) = draw(&[glowing, screen], &on);
    assert!(hidden == hidden_off, "nothing of it shows");
    let (_, after) = draw(&[screen], &on);
    assert_eq!(after, 0, "let go of");
}

#[test]
fn glow_fits_any_size_and_its_strength_is_never_too_much() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    corner(&gpu, &mut renderer);
    painted_maps(&gpu, &mut renderer, 1, true);
    let camera = Camera::looking_at(Vec3::new(0.0, -260.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
    // As bright as it is painted, and as a set turned far up would have
    // it; and numbers that aren't.
    for strength in [1.0, 40.0, 1e30, f32::INFINITY, f32::NAN, -3.0] {
        let draw = MeshDraw {
            surface: painted(1, PaintPreview::Realistic, strength),
            ..plain(1, Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        for size in [[1, 1], [2, 5], [61, 7], SIZE] {
            let on = setup(&camera, size);
            let off = FrameSetup { glow: false, ..on };
            for samples in [4, 1] {
                let (before, _) = shot(&gpu, &renderer, size, samples, &off);
                let (after, _) = shot(&gpu, &renderer, size, samples, &on);
                let light = lighter(&before, &after);
                assert!(light.iter().all(|l| *l >= 0), "{strength} at {size:?}");
                if size == SIZE {
                    // The view's far corner is never flooded.
                    assert!(light[0] < 12, "{strength}: {}", light[0]);
                }
            }
        }
    }
}
