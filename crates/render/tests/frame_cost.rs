//! What frames cost on this machine's GPU: the viewport overhaul's
//! numbers (decision 0316). Not part of the normal run: it is printed with
//! the heavy-mesh check (`tools/heavy/heavy-check.sh`), or on its own with
//! `REQUIRE_GPU=1 cargo test --release -p render --test frame_cost -- --ignored --nocapture`.
//!
//! `FRAME_ROWS` picks rows by a part of their name, several split by
//! `|` (`FRAME_ROWS="Empty: backdrop and grid|behind|seen close"`), for a
//! quick look at a few; without it every row is drawn.
//!
//! `FRAME_CLASSIC=1` draws as the Classic look does, without the finer
//! finish (lines that fade their own sides, no steps in the backdrop,
//! highlights that roll off), and `FRAME_FULL=1` every shape in full.
//!
//! On a machine without a graphics card the frames are drawn by Mesa's
//! software driver (lavapipe), on the processor: compare one row with
//! another, never read them as frame rates to expect. The counts
//! ([`FrameStats`]) are the same on every GPU.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, Mark, MeshDraw, MeshGeometry,
    Overlay, PALETTE_SIZE, Rims, Simplified, SurfaceDraw, ViewportRenderer,
};
use std::time::Instant;
use tools::Camera;

/// The dark rims round edges, dots and the outline, as the app has them
/// (decision 0372).
const RIMS: Rims = Rims {
    edges: 1.25,
    dots: 1.25,
    outline: 1.5,
    light_left: 0.18,
};

/// How many frames each row's time is the average of.
const FRAMES: u32 = 5;

fn plain(key: u64, model: Mat4) -> MeshDraw {
    MeshDraw {
        full_detail: false,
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
    soft: bool,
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
        soft: false,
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
        // Milestone 6: against the row above, at most 15% more.
        Row {
            cavity: true,
            soft: true,
            ..row("  with cavity and soft corners", heavy(|_| {}), near)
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
        // Milestone 4: small enough on screen to be drawn from its
        // simplified copy, but still a shape to look at.
        row(
            "  small on screen (175 pixels high)",
            heavy(|_| {}),
            Camera::looking_at(Vec3::new(0.0, -1100.0, 260.0), Vec3::new(0.0, 0.0, 100.0)),
        ),
    ]
}

/// What hovering over the heavy shape draws, in the mode it is edited
/// in (milestone 4): the frame changes only its overlay.
struct Hover {
    what: &'static str,
    draw: fn(&mut MeshDraw),
    camera: Camera,
}

fn hovers() -> Vec<Hover> {
    let near = Camera::looking_at(Vec3::new(0.0, -420.0, 160.0), Vec3::new(0.0, 0.0, 0.0));
    let close = Camera::looking_at(Vec3::new(0.0, -126.0, 100.0), Vec3::new(80.0, -92.0, 100.0));
    vec![
        Hover {
            what: "Hover: a polygon (no edges shown)",
            draw: |_| {},
            camera: near,
        },
        Hover {
            what: "Hover: a polygon, seen close",
            draw: |_| {},
            camera: close,
        },
        Hover {
            what: "Hover: an edge (edges shown, seen close)",
            draw: |d| d.edges = true,
            camera: close,
        },
        Hover {
            what: "Hover: a point (edges and dots, seen close)",
            draw: |d| {
                d.edges = true;
                d.points = Some(([0.85, 0.85, 0.85, 0.95], 6.0));
            },
            camera: close,
        },
        Hover {
            what: "Hover: an edge (edges shown, whole in view)",
            draw: |d| d.edges = true,
            camera: near,
        },
    ]
}

/// The overlay of a hovered and a few selected polygons on the front of
/// the heavy ball, with their outlines and a dot: `n` moves it along.
fn hover_overlay(n: u32) -> Overlay {
    let mut overlay = Overlay::default();
    let line = Mark {
        width: 4.0,
        color: [1.0, 0.6, 0.1, 1.0],
        rim: RIMS.outline,
    };
    let turn = 0.02 * n as f32;
    let at = |a: f32, b: f32| {
        let (theta, phi) = (-1.4 + turn + a, 1.3 + b);
        Vec3::new(
            101.0 * phi.sin() * theta.cos(),
            101.0 * phi.sin() * theta.sin(),
            100.0 + 101.0 * phi.cos(),
        )
    };
    for i in 0..4 {
        let step = 0.01 * i as f32;
        let corners = [at(step, 0.0), at(step + 0.01, 0.0), at(step + 0.01, 0.01)];
        overlay.triangle(corners, [1.0, 0.6, 0.1, 0.45]);
        overlay.stroke([corners[0], corners[1]], &line);
        overlay.stroke([corners[1], corners[2]], &line);
    }
    let dot = Mark {
        width: 10.0,
        ..line
    };
    overlay.dot(at(0.0, 0.0), &dot);
    overlay
}

/// Whether frames are drawn with the finer finish of every look but
/// Classic (decision 0316): yes, unless `FRAME_CLASSIC` is set, to
/// compare.
fn finish() -> bool {
    std::env::var_os("FRAME_CLASSIC").is_none()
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
        look: FrameLook {
            finish: finish(),
            ..FrameLook::default()
        },
    };
    FrameSetup {
        show_grid: row.grid,
        show_cavity: row.cavity,
        soft_corners: row.soft,
        selection_outline: ([0.9, 0.5, 0.1], if row.outline { 3.0 } else { 0.0 }),
        // Every frame of a row is drawn whole, as when the view moves:
        // what hovering costs over kept surfaces has rows of its own.
        keep_surfaces: false,
        rims: RIMS,
        ..FrameSetup::new(params)
    }
}

/// The heavy shape's simplified copy, as the app makes it once the
/// shape has stayed still, with how long that took.
fn simplified(
    heavy: &MeshGeometry,
    ball: &std::sync::Arc<mesh::Mesh>,
) -> Option<(Simplified, f64)> {
    let job = heavy.simplifying(ball)?;
    let start = Instant::now();
    let copy = job.run()?;
    Some((copy, start.elapsed().as_secs_f64() * 1000.0))
}

/// Gives `renderer` the heavy mesh with its copy, if it has one.
fn set_heavy(
    device: &wgpu::Device,
    renderer: &mut ViewportRenderer,
    heavy: &MeshGeometry,
    copy: Option<&Simplified>,
) {
    renderer.set_mesh(device, HEAVY, heavy);
    if let (Some(copy), Some(version)) = (copy, renderer.mesh_version(HEAVY)) {
        assert!(renderer.set_simplified(device, HEAVY, version, heavy, copy));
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
    let ball = std::sync::Arc::new(mesh::samples::heavy_ball(polygons, 100.0));
    let heavy = MeshGeometry::shaded(&ball, mesh::Hardness::ByAngle(30.0));
    // With `FRAME_FULL` set, no simplified copy: every shape in full, as
    // before milestone 4, to compare.
    let copy = simplified(&heavy, &ball).filter(|_| std::env::var_os("FRAME_FULL").is_none());
    let copy_ref = copy.as_ref().map(|(copy, _)| copy);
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
        set_heavy(&device, &mut renderer, &heavy, copy_ref);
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
        "{:<44} {:>13} {:>13} {:>13}   triangles  lines  whole-view   left out  from a copy",
        "Frame", columns[0].2, columns[1].2, columns[2].2
    );
    for ((row, time), stats) in rows.iter().zip(&times).zip(&counts) {
        println!(
            "{:<44} {:>10.1} ms {:>10.1} ms {:>10.1} ms {:>11} {:>6} {:>11} {:>10} {:>12}",
            row.what,
            time[0],
            time[1],
            time[2],
            stats.triangles,
            stats.lines,
            stats.whole_view_draws,
            stats.culled_triangles,
            stats.simplified_objects
        );
    }
    match &copy {
        Some((copy, took)) => println!(
            "The heavy shape's simplified copy: {} of {} triangles, {:.1} MB on the \
             graphics card, made in {took:.0} ms; drawn where its edges are under {} pixels apart",
            copy.triangle_count(),
            copy.full_triangles,
            copy.gpu_bytes() as f64 / 1e6,
            render::SIMPLIFIED_BELOW
        ),
        None => println!("No simplified copy: every shape drawn in full"),
    }
    // Hovering over the heavy shape (milestone 4): each frame has
    // another overlay over the same surfaces. Put back from the view's
    // kept surfaces, and drawn whole as before.
    let hovers: Vec<Hover> = hovers()
        .into_iter()
        .filter(|h| wanted.is_empty() || wanted.iter().any(|w| h.what.contains(w)))
        .collect();
    if !hovers.is_empty() {
        println!(
            "{:<44} {:>13} {:>13} {:>13} {:>13}   surface triangles (kept, whole)",
            "A new overlay each frame, 1280x800", "kept 4x", "whole 4x", "kept 1x", "whole 1x"
        );
    }
    let mut hover_times = vec![[0.0f64; 4]; hovers.len()];
    let mut hover_counts = vec![[0u64; 2]; hovers.len()];
    let mut kept_bytes = 0;
    for (c, samples) in [4u32, 1].into_iter().enumerate() {
        let mut renderer = ViewportRenderer::new(
            &device,
            GpuSupport {
                sample_count: samples.min(support.sample_count),
                ..support
            },
        );
        set_heavy(&device, &mut renderer, &heavy, copy_ref);
        assert!(
            renderer.keeps_surfaces_now(&device, &queue, samples),
            "copies work"
        );
        let target = renderer.create_target(&device, [1280, 800]);
        for (h, hover) in hovers.iter().enumerate() {
            let mut draw = plain(HEAVY, Mat4::IDENTITY);
            // An object being worked on is always drawn in full.
            draw.full_detail = true;
            (hover.draw)(&mut draw);
            renderer.set_draws(&device, &queue, 0, &[draw]);
            let row = Row {
                what: hover.what,
                draws: Vec::new(),
                camera: hover.camera,
                grid: true,
                cavity: false,
                soft: false,
                outline: false,
            };
            for (k, keep) in [true, false].into_iter().enumerate() {
                let setup = FrameSetup {
                    keep_surfaces: keep,
                    ..setup(&row, [1280, 800])
                };
                // At rest first: a whole frame, and one that keeps.
                for n in 0..3 {
                    renderer.set_overlay(&device, &hover_overlay(n));
                    renderer.render(&device, &queue, &target, &setup);
                    wait();
                }
                if keep && c == 0 {
                    kept_bytes = kept_bytes.max(target.kept_bytes());
                }
                let start = Instant::now();
                for n in 0..FRAMES {
                    renderer.set_overlay(&device, &hover_overlay(n + 3));
                    let stats = renderer.render(&device, &queue, &target, &setup);
                    // (A lighter shape than the standard three million
                    // polygons may be under the million triangles from
                    // which a view keeps its surfaces.)
                    let heavy_enough = heavy.triangle_count() as u64 >= render::KEEP_FROM_TRIANGLES;
                    assert_eq!(
                        stats.surfaces_put_back,
                        keep && heavy_enough,
                        "{}",
                        hover.what
                    );
                    hover_counts[h][k] = stats.surface_triangles;
                    wait();
                }
                hover_times[h][c * 2 + k] =
                    start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
            }
        }
    }
    for ((hover, time), count) in hovers.iter().zip(&hover_times).zip(&hover_counts) {
        println!(
            "{:<44} {:>10.1} ms {:>10.1} ms {:>10.1} ms {:>10.1} ms {:>11} {:>11}",
            hover.what, time[0], time[1], time[2], time[3], count[0], count[1]
        );
    }
    if !hovers.is_empty() {
        println!(
            "Surfaces kept for a heavy view at rest: {:.1} MB more at 1280x800 4x",
            kept_bytes as f64 / 1e6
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
    set_heavy(&device, &mut renderer, &heavy, copy_ref);
    renderer.set_draws(&device, &queue, 0, &[plain(HEAVY, Mat4::IDENTITY)]);
    let camera = Camera::looking_at(Vec3::new(0.0, -420.0, 160.0), Vec3::new(0.0, 0.0, 0.0));
    let ask = |renderer: &mut ViewportRenderer, pixel: [f32; 2]| {
        let request = render::PickRequest {
            view: 0,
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
    // Once the shape has stayed still, its simplified copy arrives from
    // another thread (milestone 4): its vertices read from the full
    // shape's, and all of it uploaded.
    let shown = std::sync::Arc::new(shown);
    if let Some((copy, _)) = simplified(heavy, &shown) {
        let version = renderer.mesh_version(HEAVY).unwrap();
        let start = Instant::now();
        assert!(renderer.set_simplified(device, HEAVY, version, heavy, &copy));
        println!(
            "{:<58} {:>8.1} ms   ({:.1} MB)",
            "Upload its simplified copy, once still (window's thread)",
            start.elapsed().as_secs_f64() * 1000.0,
            copy.gpu_bytes() as f64 / 1e6
        );
        wait();
    }
}
