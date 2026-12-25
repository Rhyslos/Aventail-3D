//! What is too big for the graphics card, on a real GPU given small
//! limits (the review of December 2026, S5 and S19): a shape or a
//! selection over the largest buffer the card allows, and a card that is
//! lost, must never reach wgpu's error handler, which ends the program.
//! Every device here keeps that standard handler, so a test fails by
//! panicking when one gets through; only the lost card's listens as the
//! app does (`Trouble`).
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry,
    OutlineGeometry, Overlay, PALETTE_SIZE, PaintMap, PickRequest, SurfaceDraw, Trouble,
    ViewportRenderer, ViewportTarget, read_pixels,
};
use std::sync::Arc;
use tools::Camera;

const SIZE: [u32; 2] = [128, 80];
const KEY: u64 = 1;

struct Gpu {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// A device that allows no more than `limits`.
fn gpu(limits: wgpu::Limits) -> Option<Gpu> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        assert!(
            std::env::var_os("REQUIRE_GPU").is_none(),
            "REQUIRE_GPU is set but no GPU adapter was found"
        );
        eprintln!("No GPU adapter available; skipping the tests of the card's limits.");
        return None;
    };
    let descriptor = wgpu::DeviceDescriptor {
        required_limits: limits,
        ..wgpu::DeviceDescriptor::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).unwrap();
    Some(Gpu {
        adapter,
        device,
        queue,
    })
}

fn roomy() -> Option<Gpu> {
    gpu(wgpu::Limits::default())
}

/// A device whose buffers hold at most `bytes`.
fn small(bytes: u64) -> Option<Gpu> {
    gpu(wgpu::Limits {
        max_buffer_size: bytes,
        ..wgpu::Limits::default()
    })
}

fn renderer(gpu: &Gpu) -> (ViewportRenderer, ViewportTarget) {
    let renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, SIZE);
    (renderer, target)
}

fn plain(model: Mat4) -> MeshDraw {
    MeshDraw {
        key: KEY,
        model,
        edge_color: [1.0, 0.1, 0.1, 1.0],
        edges: true,
        faces: true,
        points: Some(([0.1, 1.0, 0.1, 1.0], 3.0)),
        faintest: 1.0,
        palette: [0; PALETTE_SIZE],
        surface: SurfaceDraw::Plain,
        outline: None,
        selected: true,
        full_detail: false,
    }
}

fn camera() -> Camera {
    Camera::looking_at(Vec3::new(120.0, -330.0, 160.0), Vec3::new(0.0, 0.0, 50.0))
}

fn view_projection() -> Mat4 {
    camera().view_projection(Vec2::new(SIZE[0] as f32, SIZE[1] as f32))
}

fn setup() -> FrameSetup {
    FrameSetup::new(FrameParams {
        view_projection: view_projection(),
        camera_position: camera().position,
        focus: Vec3::ZERO,
        sky_top: [0.29; 3],
        sky_horizon: [0.24; 3],
        ground: [0.22; 3],
        fine_spacing: None,
        flat_height: None,
        grid_plane: render::GROUND_PLANE,
        look: FrameLook::default(),
    })
}

fn shot(gpu: &Gpu, renderer: &ViewportRenderer, target: &ViewportTarget) -> (Vec<u8>, FrameStats) {
    let stats = renderer.render(&gpu.device, &gpu.queue, target, &setup());
    let pixels = read_pixels(&gpu.device, &gpu.queue, target).unwrap();
    (pixels, stats)
}

/// How many pixels differ clearly.
fn apart(a: &[u8], b: &[u8]) -> usize {
    let pairs = a.chunks(4).zip(b.chunks(4));
    pairs
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 8))
        .count()
}

/// Where the middle of the view meets a surface.
fn picked(gpu: &Gpu, renderer: &mut ViewportRenderer) -> Option<Vec3> {
    let request = PickRequest {
        view_projection: view_projection(),
        pixel: [64.0, 40.0],
        size: SIZE,
        view: 0,
    };
    renderer
        .pick_now(&gpu.device, &gpu.queue, request)
        .and_then(|found| found.point)
}

/// Everything selected on a dense sheet facing the camera: tints, lines
/// and dots, and lines over everything.
fn big_selection() -> Overlay {
    let mut overlay = Overlay::default();
    let at = |x: usize, z: usize| Vec3::new(x as f32 * 4.0 - 100.0, 0.0, z as f32 * 4.0);
    for x in 0..50 {
        for z in 0..25 {
            let tint = [0.9, (x % 5) as f32 * 0.2, (z % 3) as f32 * 0.4, 0.8];
            overlay.triangle([at(x, z), at(x + 1, z), at(x + 1, z + 1)], tint);
            overlay.triangle([at(x, z), at(x + 1, z + 1), at(x, z + 1)], tint);
            if x % 7 == 0 {
                overlay.line(at(x, z), at(x, z + 1), 2.0, [0.1, 0.3, 1.0, 1.0]);
                overlay.line_on_top(at(x, z), at(x + 2, z), 1.0, [1.0, 1.0, 0.2, 1.0]);
            }
            overlay.point(at(x, z), 2.0, [1.0, 1.0, 1.0, 1.0]);
        }
    }
    overlay
}

#[test]
fn a_selection_over_the_limit_is_drawn_whole_in_pieces() {
    // S5: Ctrl + A on 1.7 million quads made one buffer of 286 MB, and
    // the app crashed on a card that allows 256.
    let (Some(big), Some(tight)) = (roomy(), small(50_000)) else {
        return;
    };
    let overlay = big_selection();
    let bytes = std::mem::size_of_val(overlay.tints.as_slice());
    assert!(bytes > 200_000, "over the small limit: {bytes}");
    let draw = |gpu: &Gpu| {
        let (mut renderer, target) = renderer(gpu);
        renderer.set_overlay(&gpu.device, &overlay);
        assert!(!renderer.overlay_cut_short());
        shot(gpu, &renderer, &target)
    };
    let (want, whole) = draw(&big);
    let (got, pieces) = draw(&tight);
    assert!(want == got, "the very same picture");
    assert!(pieces.draws > whole.draws, "in more draws");
    assert_eq!(pieces.triangles, whole.triangles);
    // And back to nothing.
    let (mut renderer, target) = renderer(&tight);
    renderer.set_overlay(&tight.device, &overlay);
    renderer.set_overlay(&tight.device, &Overlay::default());
    assert!(!renderer.overlay_cut_short());
    assert_ne!(shot(&tight, &renderer, &target).0, want);
}

#[test]
fn a_shape_over_the_limit_is_drawn_as_a_box_and_a_smaller_one_whole() {
    let ball = mesh::samples::heavy_ball(3_000, 50.0);
    let geometry = MeshGeometry::new(&ball);
    let bytes = geometry.vertex_count() as u64 * 24;
    let Some(gpu) = small(bytes - 4) else { return };
    let (mut renderer, target) = renderer(&gpu);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[]);
    let (empty, _) = shot(&gpu, &renderer, &target);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    assert!(renderer.stands_in(KEY));
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(Mat4::IDENTITY)]);
    let (boxed, stats) = shot(&gpu, &renderer, &target);
    assert!(apart(&boxed, &empty) > 500, "something stands there");
    assert_eq!(
        stats.surface_triangles, 24,
        "a box, and its depth for the lines on it"
    );
    // It is where the shape is: found under the mouse, on its near side.
    let hit = picked(&gpu, &mut renderer).expect("found under the mouse");
    let bounds = ball.bounds().unwrap();
    let near = |v: Vec3| v.cmpge(bounds.min - 0.5).all() && v.cmple(bounds.max + 0.5).all();
    assert!(near(hit), "{hit} in {bounds:?}");
    // The points move, and the box with them.
    let mut moved = ball.clone();
    let there: Vec<_> = ball
        .vertices()
        .map(|(v, p)| (v, p + Vec3::X * 60.0))
        .collect();
    moved.set_positions(&there);
    let mut follows = geometry.clone();
    let update = follows.moved(&moved, &moved.moved_since(&ball).unwrap());
    assert!(!update.is_empty());
    renderer.update_mesh(&gpu.device, &gpu.queue, KEY, &follows, &update);
    renderer.update_boxes(KEY, &follows);
    assert!(renderer.stands_in(KEY));
    let (after, _) = shot(&gpu, &renderer, &target);
    assert!(apart(&after, &boxed) > 300, "the box moved along");
    // A mask changes nothing on it, and stops nothing.
    let mask = vec![0u8; ball.vertices().count()];
    let update = follows.shade_points(&moved, &mask, None);
    renderer.update_mesh(&gpu.device, &gpu.queue, KEY, &follows, &update);
    // A shape at the very limit is itself again.
    let least = mesh::samples::heavy_ball(1_500, 50.0);
    renderer.set_mesh(&gpu.device, KEY, &MeshGeometry::new(&least));
    assert!(!renderer.stands_in(KEY));
    assert!(shot(&gpu, &renderer, &target).1.surface_triangles > 1_000);
}

#[test]
fn a_shape_of_exactly_the_limit_is_drawn_whole() {
    let geometry = MeshGeometry::new(&mesh::samples::heavy_ball(3_000, 50.0));
    let largest = [
        geometry.vertex_count() * 24,
        geometry.edges.len() * 4,
        geometry.triangles.len() * 4,
    ];
    let largest = largest.into_iter().max().unwrap() as u64;
    let Some(gpu) = small(largest) else { return };
    let (mut renderer, _) = renderer(&gpu);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    assert!(!renderer.stands_in(KEY));
}

#[test]
fn a_simplified_copy_stands_in_better_than_a_box() {
    let ball = Arc::new(mesh::samples::heavy_ball(20_000, 50.0));
    let geometry = MeshGeometry::new(&ball);
    let Some(gpu) = small(geometry.vertex_count() as u64 * 12) else {
        return;
    };
    let (mut renderer, target) = renderer(&gpu);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(Mat4::IDENTITY)]);
    let (boxed, _) = shot(&gpu, &renderer, &target);
    let copy = geometry.simplifying_from(&ball, 1).unwrap().run().unwrap();
    let version = renderer.mesh_version(KEY).unwrap();
    // Not for another shape than it was made from.
    assert!(!renderer.set_simplified(&gpu.device, KEY, version + 1, &geometry, &copy));
    assert!(renderer.set_simplified(&gpu.device, KEY, version, &geometry, &copy));
    assert!(renderer.stands_in(KEY), "it still isn't the shape itself");
    let (round, stats) = shot(&gpu, &renderer, &target);
    assert!(stats.surface_triangles > 1_000);
    assert!(apart(&round, &boxed) > 200, "round, not a box");
    assert!(picked(&gpu, &mut renderer).is_some());
}

#[test]
fn an_outline_or_a_copy_over_the_limit_is_left_out_and_the_shape_stays() {
    let ball = Arc::new(mesh::samples::heavy_ball(3_000, 50.0));
    let geometry = MeshGeometry::new(&ball);
    let mut shell = OutlineGeometry::of(&ball);
    let Some(gpu) = small(geometry.vertex_count() as u64 * 24) else {
        return;
    };
    let (mut renderer, target) = renderer(&gpu);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    assert!(!renderer.stands_in(KEY));
    assert!(renderer.set_outline(&gpu.device, KEY, &shell), "it fits");
    // Many times the shell: over the limit.
    let once = shell.triangles.clone();
    for _ in 0..20 {
        shell.triangles.extend(&once);
    }
    assert!(!renderer.set_outline(&gpu.device, KEY, &shell));
    assert!(
        renderer.outline_keys().is_empty(),
        "the old one is gone too"
    );
    let outlined = MeshDraw {
        outline: Some(([0.0, 0.0, 0.0, 1.0], 2.0)),
        ..plain(Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[outlined]);
    assert!(shot(&gpu, &renderer, &target).1.surface_triangles > 1_000);
}

#[test]
fn more_objects_than_there_is_room_for_draw_as_many_as_there_is() {
    // Each object's placement takes part of one buffer.
    let Some(gpu) = small(100_000) else { return };
    let (mut renderer, target) = renderer(&gpu);
    let cube = MeshGeometry::new(&mesh::PrimitiveKind::Cube.standard().mesh());
    renderer.set_mesh(&gpu.device, KEY, &cube);
    let many = vec![plain(Mat4::IDENTITY); 5_000];
    for view in 0..4 {
        renderer.set_draws(&gpu.device, &gpu.queue, view, &many);
    }
    let (_, stats) = shot(&gpu, &renderer, &target);
    assert!(stats.surface_triangles > 0);
    // Fewer again, and the last one is there.
    for view in 0..4 {
        renderer.set_draws(&gpu.device, &gpu.queue, view, &many[..1]);
    }
    let cube = shot(&gpu, &renderer, &target).1.surface_triangles;
    assert!(cube > 0 && stats.surface_triangles % cube == 0);
}

#[test]
fn pictures_over_the_largest_image_are_shown_smaller() {
    let limits = wgpu::Limits {
        max_texture_dimension_2d: 256,
        ..wgpu::Limits::default()
    };
    let Some(gpu) = gpu(limits) else { return };
    let (mut renderer, _) = renderer(&gpu);
    // A view larger than the largest image is brought within it.
    let target = renderer.create_target(&gpu.device, [5_000, 80]);
    assert_eq!(target.size(), [256, 80]);
    let picture = vec![180u8; 1024 * 1024 * 4];
    renderer.set_grid_image(&gpu.device, &gpu.queue, 1024, &picture);
    for map in [PaintMap::Colour, PaintMap::Surface, PaintMap::Glow] {
        renderer.set_paint_map(&gpu.device, &gpu.queue, 5, map, 1024, &picture);
        let part = vec![20u8; 64 * 64 * 4];
        renderer.update_paint_map(&gpu.queue, 5, map, 512, 512, 64, 64, &part);
    }
    let cube = MeshGeometry::new(&mesh::PrimitiveKind::Cube.standard().mesh());
    renderer.set_mesh(&gpu.device, KEY, &cube);
    let checker = MeshDraw {
        surface: SurfaceDraw::NumberedChecker { hue: 0.0 },
        ..plain(Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[checker]);
    renderer.render(&gpu.device, &gpu.queue, &target, &setup());
}

#[test]
fn a_lost_card_never_ends_the_program() {
    // S19: a driver update or reset. The app opens its window again on a
    // new device; until it does, everything asked of the old one is
    // passed over.
    let Some(gpu) = roomy() else { return };
    let trouble = Trouble::listen(&gpu.device);
    let (mut renderer, target) = renderer(&gpu);
    let ball = mesh::samples::heavy_ball(1_000, 50.0);
    let mut geometry = MeshGeometry::new(&ball);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(Mat4::IDENTITY)]);
    renderer.render(&gpu.device, &gpu.queue, &target, &setup());
    let picture = vec![180u8; 256 * 256 * 4];
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 5, 256, &picture);

    assert!(!trouble.lost());
    assert_eq!(trouble.take_refused(), None, "nothing wrong so far");
    gpu.device.destroy();
    // A device ended on purpose says so once the work it was given is
    // done (one lost by itself, at once).
    let start = std::time::Instant::now();
    while !trouble.lost() {
        assert!(start.elapsed().as_secs() < 30, "never heard of it");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    renderer.render(&gpu.device, &gpu.queue, &target, &setup());
    let mut moved = ball.clone();
    let there: Vec<_> = ball
        .vertices()
        .step_by(7)
        .map(|(v, p)| (v, p + Vec3::X * 5.0))
        .collect();
    moved.set_positions(&there);
    let update = geometry.moved(&moved, &moved.moved_since(&ball).unwrap());
    renderer.update_mesh(&gpu.device, &gpu.queue, KEY, &geometry, &update);
    let request = PickRequest {
        view_projection: view_projection(),
        pixel: [64.0, 40.0],
        size: SIZE,
        view: 0,
    };
    renderer.request_pick(&gpu.device, &gpu.queue, request);
    let _ = renderer.poll_pick(&gpu.device);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    renderer.set_mesh(&gpu.device, 2, &geometry);
    renderer.set_outline(&gpu.device, KEY, &OutlineGeometry::of(&ball));
    renderer.set_overlay(&gpu.device, &big_selection());
    renderer.set_grid_image(&gpu.device, &gpu.queue, 256, &picture);
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 6, 256, &picture);
    renderer.update_paint_texture(&gpu.queue, 5, 0, 0, 8, 8, &picture[..8 * 8 * 4]);
    let many = vec![plain(Mat4::IDENTITY); 300];
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &many);
    let other = renderer.create_target(&gpu.device, [64, 64]);
    renderer.try_keeping_surfaces(&gpu.device, &gpu.queue, other.samples());
    renderer.render(&gpu.device, &gpu.queue, &other, &setup());
    renderer.forget_scene(&gpu.device);
    // A second renderer made on it: a tab opened in that moment.
    let (second, target) = self::renderer(&gpu);
    second.render(&gpu.device, &gpu.queue, &target, &setup());
    assert!(read_pixels(&gpu.device, &gpu.queue, &target).is_err());
    assert_eq!(trouble.take_refused(), None, "lost says it all");
}

#[test]
fn what_a_card_refuses_is_heard_and_the_program_goes_on() {
    let Some(gpu) = small(1_000_000) else { return };
    let trouble = Trouble::listen(&gpu.device);
    let _ = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("too big"),
        size: 2_000_000,
        usage: wgpu::BufferUsages::VERTEX,
        mapped_at_creation: false,
    });
    let said = trouble.take_refused().expect("heard");
    assert!(said.contains("too big"), "{said}");
    assert!(!trouble.lost());
}
