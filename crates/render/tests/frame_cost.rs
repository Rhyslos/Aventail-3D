//! What frames cost on this machine's GPU: the viewport overhaul's
//! numbers (decision 0316). Not part of the normal run: it is printed with
//! the heavy-mesh check (`tools/heavy/heavy-check.sh`), or on its own with
//! `REQUIRE_GPU=1 cargo test --release -p render --test frame_cost -- --ignored --nocapture`.
//!
//! `FRAME_ROWS` picks rows by a part of their name, several split by
//! `|` (`FRAME_ROWS="Empty: backdrop and grid|behind|seen close"`), for a
//! quick look at a few; without it every row is drawn.
//!
//! On a machine without a graphics card the frames are drawn by Mesa's
//! software driver (lavapipe), on the processor: compare one row with
//! another, never read them as frame rates to expect. The counts
//! ([`FrameStats`]) are the same on every GPU.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry,
    PALETTE_SIZE, SurfaceDraw, ViewportRenderer,
};
use std::time::Instant;
use tools::Camera;

/// How many frames each row's time is the average of.
const FRAMES: u32 = 5;

fn plain(key: u64, model: Mat4) -> MeshDraw {
    MeshDraw {
        key,
        model,
        edge_color: [1.0, 1.0, 1.0, 0.3],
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

/// One row: what is drawn, from where, with which switches.
struct Row {
    what: &'static str,
    draws: Vec<MeshDraw>,
    camera: Camera,
    grid: bool,
    cavity: bool,
    outline: bool,
}

const HEAVY: u64 = 1;
const LIGHT: u64 = 2;

fn rows() -> Vec<Row> {
    let near = Camera::looking_at(Vec3::new(0.0, -420.0, 160.0), Vec3::new(0.0, 0.0, 0.0));
    let row = |what, draws: Vec<MeshDraw>, camera| Row {
        what,
        draws,
        camera,
        grid: true,
        cavity: false,
        outline: false,
    };
    let heavy = |change: fn(&mut MeshDraw)| {
        let mut draw = plain(HEAVY, Mat4::IDENTITY);
        change(&mut draw);
        vec![draw]
    };
    let light: Vec<MeshDraw> = (0..200)
        .map(|i| {
            let at = Vec3::new((i % 20) as f32 * 80.0 - 760.0, (i / 20) as f32 * 80.0, 30.0);
            plain(LIGHT, Mat4::from_translation(at))
        })
        .collect();
    let crowd = Camera::looking_at(Vec3::new(0.0, -1300.0, 900.0), Vec3::new(0.0, 360.0, 0.0));
    vec![
        row("Empty: backdrop and grid", Vec::new(), near),
        Row {
            grid: false,
            ..row("Empty: backdrop only", Vec::new(), near)
        },
        row("200 objects of 5 000 polygons", light.clone(), crowd),
        row(
            "  with edges",
            light
                .iter()
                .map(|d| MeshDraw { edges: true, ..*d })
                .collect(),
            crowd,
        ),
        row("Heavy shape, shaded", heavy(|_| {}), near),
        Row {
            cavity: true,
            ..row("  with cavity", heavy(|_| {}), near)
        },
        Row {
            cavity: true,
            outline: true,
            ..row(
                "  with cavity and the selection outline",
                heavy(|d| d.selected = true),
                near,
            )
        },
        row(
            "  with edges (strips, faint)",
            heavy(|d| d.edges = true),
            near,
        ),
        row(
            "  with every point as a dot",
            heavy(|d| d.points = Some(([1.0, 0.8, 0.2, 1.0], 4.0))),
            near,
        ),
        row(
            "  with a matcap",
            heavy(|d| {
                d.surface = SurfaceDraw::Matcap {
                    look: 0,
                    masked: false,
                };
            }),
            near,
        ),
        row(
            "  behind the camera",
            heavy(|_| {}),
            Camera::looking_at(Vec3::new(0.0, -420.0, 160.0), Vec3::new(0.0, -900.0, 160.0)),
        ),
        // Milestone 3: from just off its side, looking along it, so that
        // a tenth of its triangles are in view (front and back).
        row(
            "  seen close (a tenth of it in view)",
            heavy(|_| {}),
            Camera::looking_at(Vec3::new(0.0, -126.0, 100.0), Vec3::new(80.0, -92.0, 100.0)),
        ),
        row(
            "  far away (a few pixels across)",
            heavy(|_| {}),
            Camera::looking_at(Vec3::new(0.0, -60_000.0, 0.0), Vec3::ZERO),
        ),
    ]
}

/// The frame of `row` in an image of `size`.
fn setup(row: &Row, size: [u32; 2]) -> FrameSetup {
    let camera = row.camera;
    let params = FrameParams {
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        camera_position: camera.position,
        focus: Vec3::ZERO,
        sky_top: [0.29; 3],
        sky_horizon: [0.24; 3],
        ground: [0.22; 3],
        fine_spacing: None,
        flat_height: None,
        grid_plane: render::GROUND_PLANE,
        look: FrameLook::default(),
    };
    FrameSetup {
        show_grid: row.grid,
        show_cavity: row.cavity,
        selection_outline: ([0.9, 0.5, 0.1], if row.outline { 3.0 } else { 0.0 }),
        ..FrameSetup::new(params)
    }
}

#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn frame_cost_check() {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        assert!(std::env::var_os("REQUIRE_GPU").is_none(), "no GPU");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let polygons: usize = std::env::var("HEAVY_POLYGONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000_000);
    let support = GpuSupport::of(&adapter);
    let heavy = MeshGeometry::shaded(
        &mesh::samples::heavy_ball(polygons, 100.0),
        mesh::Hardness::ByAngle(30.0),
    );
    let light = MeshGeometry::shaded(
        &mesh::samples::heavy_ball(5_000, 30.0),
        mesh::Hardness::ByAngle(30.0),
    );
    let wait = || {
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .ok();
    };
    // Each column: image size and samples a pixel.
    let columns: [([u32; 2], u32, &str); 3] = [
        ([1280, 800], 4, "1280x800 4x"),
        ([1280, 800], 1, "1280x800 1x"),
        ([640, 400], 4, "640x400 4x"),
    ];
    // Only the rows asked for, if any were.
    let wanted = std::env::var("FRAME_ROWS").unwrap_or_default();
    let wanted: Vec<&str> = wanted.split('|').filter(|w| !w.is_empty()).collect();
    let rows: Vec<Row> = rows()
        .into_iter()
        .filter(|row| wanted.is_empty() || wanted.iter().any(|w| row.what.contains(w)))
        .collect();
    let mut times = vec![[0.0f64; 3]; rows.len()];
    let mut counts = vec![FrameStats::default(); rows.len()];
    let mut memory = [0u64; 3];
    for (c, (size, samples, _)) in columns.iter().enumerate() {
        let mut renderer = ViewportRenderer::new(
            &device,
            GpuSupport {
                sample_count: (*samples).min(support.sample_count),
                ..support
            },
        );
        renderer.set_mesh(&device, HEAVY, &heavy);
        renderer.set_mesh(&device, LIGHT, &light);
        let target = renderer.create_target(&device, *size);
        memory[c] = target.memory_bytes();
        for (r, row) in rows.iter().enumerate() {
            renderer.set_draws(&device, &queue, 0, &row.draws);
            let setup = setup(row, *size);
            // One frame first, so uploads aren't counted.
            renderer.render(&device, &queue, &target, &setup);
            wait();
            let start = Instant::now();
            for _ in 0..FRAMES {
                let stats = renderer.render(&device, &queue, &target, &setup);
                if c == 0 {
                    counts[r] = stats;
                }
                wait();
            }
            times[r][c] = start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
        }
    }
    println!();
    println!(
        "Frame cost check on {} ({polygons} polygons in the heavy shape; each the average of {FRAMES} frames)",
        adapter.get_info().name
    );
    println!(
        "{:<44} {:>13} {:>13} {:>13}   triangles  lines  whole-view   left out",
        "Frame", columns[0].2, columns[1].2, columns[2].2
    );
    for ((row, time), stats) in rows.iter().zip(&times).zip(&counts) {
        println!(
            "{:<44} {:>10.1} ms {:>10.1} ms {:>10.1} ms {:>11} {:>6} {:>11} {:>10}",
            row.what,
            time[0],
            time[1],
            time[2],
            stats.triangles,
            stats.lines,
            stats.whole_view_draws,
            stats.culled_triangles
        );
    }
    println!(
        "A view's images: {} MB at 1280x800 4x, {} MB at 1280x800 1x, {} MB at 640x400 4x",
        memory[0] / 1_000_000,
        memory[1] / 1_000_000,
        memory[2] / 1_000_000
    );
    // Finding the point under the mouse on the heavy shape (what starts
    // an orbit round it): asked and waited for, at the middle of the
    // view and off to a side of the shape.
    let mut renderer = ViewportRenderer::new(&device, support);
    renderer.set_mesh(&device, HEAVY, &heavy);
    renderer.set_draws(&device, &queue, 0, &[plain(HEAVY, Mat4::IDENTITY)]);
    let camera = Camera::looking_at(Vec3::new(0.0, -420.0, 160.0), Vec3::new(0.0, 0.0, 0.0));
    let ask = |renderer: &mut ViewportRenderer, pixel: [f32; 2]| {
        let request = render::PickRequest {
            view_projection: camera.view_projection(Vec2::new(1280.0, 800.0)),
            pixel,
            size: [1280, 800],
        };
        renderer.pick_now(&device, &queue, request)
    };
    // Once first, so nothing is counted that only the first pick pays.
    ask(&mut renderer, [640.5, 300.5]);
    let pixels = [[640.5, 300.5], [520.5, 250.5], [700.5, 180.5]];
    let start = Instant::now();
    let mut found = 0;
    for _ in 0..PICKS {
        for pixel in pixels {
            let answer = ask(&mut renderer, pixel);
            found += usize::from(answer.is_some_and(|a| a.point.is_some()));
        }
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / (f64::from(PICKS) * pixels.len() as f64);
    println!(
        "{:<44} {:>10.1} ms   ({} triangles drawn for the last; {found} of {} found the shape)",
        "Pick on the heavy shape",
        each,
        renderer.last_pick_stats().triangles,
        PICKS as usize * pixels.len()
    );
}

/// How many times each pixel is picked for the pick's time.
const PICKS: u32 = 5;

/// How many dabs the upload's time is the average of.
const DABS: u32 = 5;

/// What bringing the heavy shape on the GPU up to date costs the window's
/// thread (the viewport overhaul, milestone 2): after each of a stroke's
/// big sculpting dabs, only the places and shading directions of the
/// vertices round the moved points; after a mask over half of it, only
/// the vertices' colours. Printed with the heavy-mesh check, or on its
/// own with
/// `REQUIRE_GPU=1 cargo test --release -p render --test frame_cost upload_cost_check -- --ignored --nocapture`.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn upload_cost_check() {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        assert!(std::env::var_os("REQUIRE_GPU").is_none(), "no GPU");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let (device, queue) = (&device, &queue);
    let polygons: usize = std::env::var("HEAVY_POLYGONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000_000);
    let ball = mesh::samples::heavy_ball(polygons, 100.0);
    let mut geometry = MeshGeometry::shaded(&ball, mesh::Hardness::ByAngle(30.0));
    let heavy = &mut geometry;
    let wait = || {
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .ok();
    };
    let mut renderer = ViewportRenderer::new(device, GpuSupport::of(&adapter));
    let start = Instant::now();
    renderer.set_mesh(device, HEAVY, heavy);
    let whole = start.elapsed().as_secs_f64() * 1000.0;
    wait();
    println!();
    println!(
        "Upload cost check on {} ({polygons} polygons in the heavy shape)",
        adapter.get_info().name
    );
    println!(
        "{:<58} {:>8.1} ms",
        "Upload the heavy shape whole (window's thread)", whole
    );
    // Every point within 52 cm of the front pushed out a little, as the
    // heavy geometry check's big dab (about 135 000 points of 3 million).
    let (front, middle) = (Vec3::new(0.0, -100.0, 100.0), Vec3::new(0.0, 0.0, 100.0));
    let mut shown = ball.clone();
    let (mut took, mut ranges, mut bytes) = (0.0f64, 0usize, 0u64);
    for _ in 0..DABS {
        let dab: Vec<(mesh::VertexId, Vec3)> = shown
            .vertices()
            .filter(|(_, p)| p.distance(front) < 52.0)
            .map(|(v, p)| {
                let out = (p - middle).normalize_or_zero();
                (v, p + out * (1.0 - p.distance(front) / 52.0))
            })
            .collect();
        let mut next = shown.clone();
        next.set_positions(&dab);
        let update = heavy.moved(&next, &next.moved_since(&shown).unwrap());
        let start = Instant::now();
        renderer.update_mesh(device, queue, HEAVY, heavy, &update);
        took += start.elapsed().as_secs_f64() * 1000.0;
        wait();
        ranges = update.hot.len();
        bytes = update.bytes();
        shown = next;
    }
    println!(
        "{:<58} {:>8.1} ms   ({ranges} ranges, {:.1} MB; the average of {DABS} dabs)",
        "Upload after a big sculpting dab (window's thread)",
        took / f64::from(DABS),
        bytes as f64 / 1e6
    );
    let shade: Vec<u8> = shown
        .point_slots()
        .map(|p| if p.is_some_and(|p| p.x < 0.0) { 255 } else { 0 })
        .collect();
    let update = heavy.shade_points(&shown, &shade, None);
    let start = Instant::now();
    renderer.update_mesh(device, queue, HEAVY, heavy, &update);
    println!(
        "{:<58} {:>8.1} ms   ({:.1} MB)",
        "Upload a mask over half the heavy shape (window's thread)",
        start.elapsed().as_secs_f64() * 1000.0,
        update.bytes() as f64 / 1e6
    );
    wait();
}
