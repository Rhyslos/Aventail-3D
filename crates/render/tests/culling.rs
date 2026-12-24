//! Drawing only what can be seen, on a real GPU (the viewport overhaul,
//! milestone 3, decision 0316): leaving out what is out of view changes
//! no pixel from any camera, a heavy shape out of view costs nothing,
//! picking draws only what is under the mouse and answers the same, and
//! the boxes follow sculpting on the GPU's side too.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    Chunking, FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry,
    OutlineGeometry, PALETTE_SIZE, PickRequest, SurfaceDraw, ViewportRenderer, ViewportTarget,
    read_pixels,
};
use tools::Camera;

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
        eprintln!("No GPU adapter available; skipping the culling tests.");
    }
    found
}

fn plain(key: u64, model: Mat4) -> MeshDraw {
    MeshDraw {
        full_detail: false,
        key,
        model,
        edge_color: [1.0, 1.0, 1.0, 0.8],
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

/// Chunks of `chunk_triangles` for any mesh, however light.
fn small(chunk_triangles: usize) -> Chunking {
    Chunking {
        from_triangles: 0,
        chunk_triangles,
    }
}

fn chunked(mesh: &mesh::Mesh, chunk_triangles: usize) -> MeshGeometry {
    MeshGeometry::shaded_in_chunks(mesh, mesh::Hardness::Marked, small(chunk_triangles))
}

fn whole(mesh: &mesh::Mesh) -> MeshGeometry {
    MeshGeometry::shaded_in_chunks(mesh, mesh::Hardness::Marked, Chunking::WHOLE)
}

fn frame(camera: &Camera, size: [u32; 2]) -> FrameParams {
    FrameParams {
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        camera_position: camera.position,
        focus: Vec3::ZERO,
        sky_top: [0.29; 3],
        sky_horizon: [0.24; 3],
        ground: [0.22; 3],
        fine_spacing: None,
        flat_height: camera.ortho_height,
        grid_plane: render::GROUND_PLANE,
        look: FrameLook::default(),
    }
}

/// Draws a frame and reads it back.
fn shot(
    gpu: &Gpu,
    renderer: &ViewportRenderer,
    target: &ViewportTarget,
    setup: &FrameSetup,
) -> (Vec<u8>, FrameStats) {
    let stats = renderer.render(&gpu.device, &gpu.queue, target, setup);
    (read_pixels(&gpu.device, &gpu.queue, target).unwrap(), stats)
}

/// Numbers from 0 to 1 by a fixed rule: the same every run.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    fn point(&mut self, reach: f32) -> Vec3 {
        Vec3::new(
            self.between(-reach, reach),
            self.between(-reach, reach),
            self.between(-reach, reach),
        )
    }
}

fn ball(sides: u32) -> mesh::Mesh {
    mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides,
        rings: sides / 2,
    })
    .mesh()
}

/// A scene of balls and cubes all over, in small chunks, turned,
/// stretched and mirrored, some with wide edges, dots, outlines and the
/// selection's outline.
fn scattered(gpu: &Gpu, renderer: &mut ViewportRenderer, dice: &mut Dice) -> Vec<MeshDraw> {
    let ball = ball(32);
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    renderer.set_mesh(&gpu.device, 1, &chunked(&ball, 24));
    renderer.set_mesh(&gpu.device, 2, &chunked(&cube, 2));
    renderer.set_mesh(&gpu.device, 3, &whole(&ball));
    renderer.set_outline(&gpu.device, 1, &OutlineGeometry::of(&ball));
    renderer.set_outline(&gpu.device, 2, &OutlineGeometry::of(&cube));
    (0..14)
        .map(|i| {
            let scale = Vec3::new(
                dice.between(0.4, 2.5) * if i % 3 == 0 { -1.0 } else { 1.0 },
                dice.between(0.4, 2.5),
                dice.between(0.4, 2.5) * if i % 5 == 0 { -1.0 } else { 1.0 },
            );
            let turn = glam::Quat::from_euler(
                glam::EulerRot::XYZ,
                dice.between(-3.0, 3.0),
                dice.between(-3.0, 3.0),
                dice.between(-3.0, 3.0),
            );
            let model = Mat4::from_scale_rotation_translation(scale, turn, dice.point(260.0));
            MeshDraw {
                edges: i % 2 == 0,
                points: (i % 4 == 1).then_some(([1.0, 0.8, 0.2, 1.0], 9.0)),
                outline: (i % 4 == 2).then_some(([0.9, 0.2, 0.1, 1.0], 9.0)),
                selected: i % 6 == 0,
                faces: i % 7 != 3,
                ..plain(1 + i % 3, model)
            }
        })
        .collect()
}

#[test]
fn leaving_out_changes_no_pixel_from_any_camera() {
    // The same scattered scene from sixty cameras, some inside it, some
    // flat, some with nothing in view: each frame drawn once with what is
    // out of view left out and once with everything drawn. Every pixel
    // must be the same, with edges as strips and as the GPU's own lines.
    let Some(gpu) = gpu() else { return };
    let size = [160, 100];
    let (mut all_objects, mut all_chunks, mut all_triangles) = (0, 0, 0);
    for vertex_storage in [true, false] {
        let support = GpuSupport {
            vertex_storage: vertex_storage && GpuSupport::of(&gpu.adapter).vertex_storage,
            ..GpuSupport::of(&gpu.adapter)
        };
        let mut renderer = ViewportRenderer::new(&gpu.device, support);
        let target = renderer.create_target(&gpu.device, size);
        let mut dice = Dice(2026);
        let draws = scattered(&gpu, &mut renderer, &mut dice);
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
        for round in 0..60 {
            let from = dice.point(420.0);
            let mut camera = Camera::looking_at(from, dice.point(260.0));
            if round % 4 == 3 {
                camera.ortho_height = Some(dice.between(60.0, 700.0));
            }
            let setup = FrameSetup {
                show_cavity: round % 2 == 0,
                show_faces: round % 9 != 4,
                edge_width: dice.between(1.0, 8.0),
                selection_outline: ([0.9, 0.5, 0.1], 3.0),
                ..FrameSetup::new(frame(&camera, size))
            };
            let (kept, stats) = shot(&gpu, &renderer, &target, &setup);
            let everything = FrameSetup {
                cull: false,
                ..setup
            };
            let (all, full) = shot(&gpu, &renderer, &target, &everything);
            assert!(
                kept == all,
                "round {round}, strips {vertex_storage}: leaving out changed the picture"
            );
            assert!(stats.triangles <= full.triangles && stats.lines <= full.lines);
            assert_eq!(full.culled_objects + full.culled_chunks, 0);
            all_objects += stats.culled_objects;
            all_chunks += stats.culled_chunks;
            all_triangles += stats.culled_triangles;
        }
    }
    // The cameras do leave a lot out, so the comparison means something.
    assert!(all_objects > 150, "{all_objects} objects left out");
    assert!(all_chunks > 300, "{all_chunks} chunks left out");
    assert!(all_triangles > 50_000, "{all_triangles} triangles left out");
}

/// The heavy test ball of about `polygons` polygons, 2 m tall, standing
/// on the ground.
fn heavy(polygons: usize) -> mesh::Mesh {
    mesh::samples::heavy_ball(polygons, 100.0)
}

#[test]
fn a_heavy_shape_out_of_view_sends_nothing_and_seen_close_only_a_part() {
    let Some(gpu) = gpu() else { return };
    let size = [320, 200];
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, size);
    // 40 000 triangles in chunks of 500, as the heavy shape's six million
    // are in chunks of 16 000.
    let geometry = chunked(&heavy(20_000), 500);
    let triangles = geometry.triangles.len() as u64 / 3;
    let edges = geometry.edges.len() as u64 / 2;
    renderer.set_mesh(&gpu.device, 1, &geometry);
    let draw = MeshDraw {
        edges: true,
        selected: true,
        ..plain(1, Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
    let setup = |camera: &Camera| FrameSetup {
        show_cavity: true,
        selection_outline: ([0.9, 0.5, 0.1], 3.0),
        ..FrameSetup::new(frame(camera, size))
    };
    // The backdrop and the grid: three triangles and the axes' lines.
    let empty = (3, 500);
    // Edges are strips of two triangles where the GPU can draw them so.
    let strips = renderer.pipelines().vertex_storage();
    let edge_triangles = if strips { edges * 2 } else { 0 };
    // Whole in view: everything, in one draw each for faces and edges,
    // and the faces once more as the depth the edges are hidden behind
    // (decision 0318).
    let whole_view = Camera::looking_at(Vec3::new(0.0, -520.0, 160.0), Vec3::new(0.0, 0.0, 100.0));
    let (_, stats) = shot(&gpu, &renderer, &target, &setup(&whole_view));
    assert_eq!(
        stats.triangles,
        empty.0 + 1 + triangles * 2 + edge_triangles
    );
    assert_eq!((stats.culled_objects, stats.culled_chunks), (0, 0));
    assert_eq!(
        stats.passes, 4,
        "cavity and the outline get their pass, the lines' depth another"
    );
    assert_eq!(stats.draws, 7, "the chunks in view joined into one draw");
    // Behind the camera: the frame of an empty view, and no pass over the
    // view for cavity and the outline.
    let away = Camera::looking_at(Vec3::new(0.0, -520.0, 160.0), Vec3::new(0.0, -900.0, 160.0));
    let (_, stats) = shot(&gpu, &renderer, &target, &setup(&away));
    assert_eq!((stats.triangles, stats.lines), empty);
    assert_eq!(stats.culled_objects, 1);
    assert_eq!(stats.culled_triangles, triangles);
    assert_eq!((stats.passes, stats.draws), (2, 3));
    assert_eq!(stats.whole_view_draws, 2);
    // Far off to the side, and far above a flat view.
    for camera in [
        Camera::looking_at(
            Vec3::new(3000.0, -520.0, 160.0),
            Vec3::new(3000.0, 0.0, 100.0),
        ),
        Camera {
            ortho_height: Some(300.0),
            ..Camera::looking_at(Vec3::new(0.0, -520.0, 900.0), Vec3::new(0.0, 0.0, 900.0))
        },
    ] {
        let (_, stats) = shot(&gpu, &renderer, &target, &setup(&camera));
        assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
    }
    // Seen close: a part of it, the same picture as drawing it all.
    // From just off its side, looking along it.
    let close = Camera::looking_at(
        Vec3::new(0.0, -108.0, 100.0),
        Vec3::new(100.0, -100.0, 110.0),
    );
    let (kept, stats) = shot(&gpu, &renderer, &target, &setup(&close));
    let everything = FrameSetup {
        cull: false,
        ..setup(&close)
    };
    let (all, full) = shot(&gpu, &renderer, &target, &everything);
    assert!(kept == all, "seen close: leaving out changed the picture");
    assert_eq!(full.triangles, empty.0 + 1 + triangles * 2 + edge_triangles);
    assert!(
        stats.triangles * 3 < full.triangles,
        "{} of {} triangles",
        stats.triangles,
        full.triangles
    );
    assert!(stats.culled_chunks > 40, "{}", stats.culled_chunks);
    assert_eq!(stats.culled_objects, 0);
    assert!(stats.culled_triangles > triangles / 2);
    // Every triangle of the surface is either drawn or counted as left
    // out (without the edges: the backdrop, the grid, and cavity with the
    // outline are four triangles).
    let faces_only = MeshDraw {
        edges: false,
        ..draw
    };
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[faces_only]);
    let (_, stats) = shot(&gpu, &renderer, &target, &setup(&close));
    assert_eq!(stats.triangles - 4 + stats.culled_triangles, triangles);
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
    // In wireframe only the edges count; with the object's faces off
    // (a cutter) too.
    let wire = FrameSetup {
        show_faces: false,
        ..setup(&away)
    };
    let (_, stats) = shot(&gpu, &renderer, &target, &wire);
    assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
    assert_eq!(stats.culled_triangles, 0, "no surface was asked for");
}

fn pick(camera: &Camera, pixel: [f32; 2], size: [u32; 2]) -> PickRequest {
    PickRequest {
        view: 0,
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        pixel,
        size,
    }
}

#[test]
fn picking_draws_only_what_is_under_the_mouse_and_answers_the_same() {
    // The same shape twice in one renderer: in chunks under key 1, whole
    // under key 2. A pick on either gives the same point, to the last
    // bit, from perspective and flat views and through placements that
    // mirror and stretch; the chunked one draws only a few chunks for it.
    let Some(gpu) = gpu() else { return };
    let size = [320, 200];
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let shape = heavy(20_000);
    let in_chunks = chunked(&shape, 500);
    let triangles = in_chunks.triangles.len() as u64 / 3;
    renderer.set_mesh(&gpu.device, 1, &in_chunks);
    renderer.set_mesh(&gpu.device, 2, &whole(&shape));
    let perspective =
        Camera::looking_at(Vec3::new(110.0, -250.0, 180.0), Vec3::new(0.0, 0.0, 95.0));
    let flat = Camera {
        ortho_height: Some(330.0),
        ..Camera::looking_at(Vec3::new(0.0, -5000.0, 100.0), Vec3::new(0.0, 0.0, 100.0))
    };
    let placements = [
        Mat4::IDENTITY,
        Mat4::from_translation(Vec3::new(30.0, 0.0, 10.0))
            * Mat4::from_rotation_z(0.7)
            * Mat4::from_scale(Vec3::new(-1.3, 0.8, 0.9)),
    ];
    let (mut hits, mut misses, mut most) = (0, 0, 0);
    for camera in [perspective, flat] {
        for model in placements {
            for row in 0..7 {
                for column in 0..11 {
                    let pixel = [column as f32 * 31.0 + 4.5, row as f32 * 31.0 + 6.5];
                    let request = pick(&camera, pixel, size);
                    let mut asked = |key: u64| {
                        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(key, model)]);
                        let point = renderer
                            .pick_now(&gpu.device, &gpu.queue, request)
                            .expect("an answer")
                            .point;
                        (point, renderer.last_pick_stats())
                    };
                    let (chunked_point, chunked_stats) = asked(1);
                    let (whole_point, whole_stats) = asked(2);
                    assert_eq!(chunked_point, whole_point, "pixel {pixel:?}");
                    assert!(chunked_stats.triangles <= whole_stats.triangles);
                    most = most.max(chunked_stats.triangles);
                    match whole_point {
                        Some(_) => {
                            hits += 1;
                            assert_eq!(whole_stats.triangles, triangles);
                            assert!(chunked_stats.triangles > 0);
                        }
                        None => misses += 1,
                    }
                }
            }
        }
    }
    assert!(hits > 60 && misses > 60, "{hits} hits, {misses} misses");
    // Never more than a few of the eighty chunks for one pixel (a line
    // of sight grazing the shape crosses the most boxes).
    assert!(most * 5 < triangles, "{most} triangles for a pick");
    // Looking away from the shape: its box isn't under any pixel, so a
    // pick draws nothing at all.
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(2, Mat4::IDENTITY)]);
    let away = Camera::looking_at(perspective.position, perspective.position - Vec3::Y * 100.0);
    let result = renderer
        .pick_now(&gpu.device, &gpu.queue, pick(&away, [160.5, 100.5], size))
        .unwrap();
    assert_eq!(result.point, None);
    assert_eq!(renderer.last_pick_stats().draws, 0);
    // A shape in front hides the one behind it, whichever is in chunks;
    // one that isn't drawn with faces isn't found.
    let middle = perspective
        .project(Vec3::new(0.0, 0.0, 100.0), Vec2::new(320.0, 200.0))
        .unwrap();
    let request = pick(&perspective, middle.to_array(), size);
    // A second shape further along the same line of sight.
    let line = perspective.ray_through(middle, Vec2::new(320.0, 200.0));
    let behind = Mat4::from_translation(line.at(1200.0) - Vec3::Z * 100.0);
    let mut picked = |draws: &[MeshDraw]| {
        renderer.set_draws(&gpu.device, &gpu.queue, 0, draws);
        let result = renderer.pick_now(&gpu.device, &gpu.queue, request);
        result.unwrap().point
    };
    let front = picked(&[plain(1, Mat4::IDENTITY)]).expect("the shape");
    let both = picked(&[plain(2, behind), plain(1, Mat4::IDENTITY)]).expect("the shape");
    assert_eq!(front, both);
    let swapped = picked(&[plain(1, behind), plain(2, Mat4::IDENTITY)]).expect("the shape");
    assert_eq!(front, swapped);
    let cutter = MeshDraw {
        faces: false,
        edges: true,
        ..plain(1, Mat4::IDENTITY)
    };
    let far = picked(&[plain(2, behind), cutter]).expect("the one behind");
    assert!(far.distance(front) > 500.0, "{far} against {front}");
}

/// `mesh` with every point within `reach` of `middle` moved by `by`.
fn pushed(mesh: &mesh::Mesh, middle: Vec3, reach: f32, by: Vec3) -> mesh::Mesh {
    let moves: Vec<(mesh::VertexId, Vec3)> = mesh
        .vertices()
        .filter(|(_, p)| p.distance(middle) < reach)
        .map(|(v, p)| (v, p + by * (1.0 - p.distance(middle) / reach)))
        .collect();
    assert!(!moves.is_empty());
    let mut after = mesh.clone();
    after.set_positions(&moves);
    after
}

#[test]
fn the_boxes_follow_dabs_and_undo_on_the_gpus_side() {
    // A view just to the right of the shape, with nothing of it in view.
    // A dab pulls part of it into the view: only ranges of its vertices
    // are uploaded, and the boxes must follow, or the pulled part would
    // still be left out.
    let Some(gpu) = gpu() else { return };
    let size = [320, 200];
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, size);
    let camera = Camera {
        ortho_height: Some(150.0),
        ..Camera::looking_at(
            Vec3::new(240.0, -900.0, 100.0),
            Vec3::new(240.0, 0.0, 100.0),
        )
    };
    let setup = FrameSetup::new(frame(&camera, size));
    let draw = |key: u64| MeshDraw {
        edges: true,
        ..plain(key, Mat4::IDENTITY)
    };
    // In chunks and whole, where the dab moves few enough vertices for
    // the boxes to be fitted exactly at once; and a denser shape, where
    // it moves so many that they are left loose until settled.
    for (polygons, chunk_triangles) in [(8_000, 400), (8_000, usize::MAX), (120_000, 2_000)] {
        let start = heavy(polygons);
        let cut = if chunk_triangles == usize::MAX {
            Chunking::WHOLE
        } else {
            small(chunk_triangles)
        };
        let build =
            |mesh: &mesh::Mesh| MeshGeometry::shaded_in_chunks(mesh, mesh::Hardness::Marked, cut);
        let mut geometry = build(&start);
        renderer.set_mesh(&gpu.device, 7, &geometry);
        let show = |renderer: &mut ViewportRenderer, key: u64| {
            renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw(key)]);
            shot(&gpu, renderer, &target, &setup)
        };
        let (nothing, stats) = show(&mut renderer, 7);
        assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
        // The dab: the shape's right side pulled 1.2 m further right.
        let dabbed = pushed(&start, Vec3::new(100.0, 0.0, 100.0), 60.0, Vec3::X * 120.0);
        let update = geometry.moved(&dabbed, &dabbed.moved_since(&start).unwrap());
        renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
        let (followed, stats) = show(&mut renderer, 7);
        assert!(followed != nothing, "the pulled part shows");
        assert_eq!(stats.culled_objects, 0);
        assert!(stats.triangles > 100, "{}", stats.triangles);
        // As the dabbed shape uploaded whole draws, with everything
        // drawn. (A followed shape keeps the average edge length it was
        // uploaded with, which the fading of dense edges goes by.)
        let mut fresh = build(&dabbed);
        fresh.edge_length = geometry.edge_length;
        renderer.set_mesh(&gpu.device, 8, &fresh);
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw(8)]);
        let everything = FrameSetup {
            cull: false,
            ..setup
        };
        let (whole, _) = shot(&gpu, &renderer, &target, &everything);
        // The same but for a pixel or two at the pulled part's outline,
        // where two triangles are at the same depth and the one drawn
        // last shows: the fresh upload has its chunks in another order.
        let apart = followed
            .chunks(4)
            .zip(whole.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 2))
            .count();
        assert!(apart <= 4, "after the dab: {apart} pixels apart");
        // And exactly the same as itself with nothing left out.
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw(7)]);
        let (all, _) = shot(&gpu, &renderer, &target, &everything);
        assert!(followed == all, "leaving out changed the picture");
        if chunk_triangles != usize::MAX {
            assert!(stats.culled_chunks > 5, "{}", stats.culled_chunks);
        }
        // A mask changes no box: the same picture's worth of triangles.
        let shade = vec![255u8; dabbed.point_slot_count()];
        let mask = geometry.shade_points(&dabbed, &shade, None);
        renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &mask);
        let (_, masked) = show(&mut renderer, 7);
        assert_eq!(masked.triangles, stats.triangles);
        // Undo: out of view again.
        let update = geometry.moved(&start, &start.moved_since(&dabbed).unwrap());
        renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
        let (undone, stats) = show(&mut renderer, 7);
        assert!(undone == nothing, "back to an empty view");
        // After the big move the boxes may still reach where the dab had
        // pulled them, until they are settled; after a small one they
        // are exact at once. Either way it is left out again then.
        let loose = geometry.chunks().loose();
        assert_eq!(loose > 0, polygons == 120_000, "{loose} loose");
        if loose == 0 {
            assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
        }
        assert_eq!(geometry.settle_boxes(), loose > 0);
        renderer.update_boxes(7, &geometry);
        let (settled, stats) = show(&mut renderer, 7);
        assert!(settled == nothing);
        assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
        // Boxes meant for another shape are not taken over.
        renderer.update_boxes(7, &build(&heavy(500)));
        renderer.update_boxes(99, &geometry);
        let (_, stats) = show(&mut renderer, 7);
        assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
    }
}

#[test]
fn a_shape_with_a_place_that_is_not_a_number_is_drawn_not_left_out() {
    // A broken position can't be boxed: the object (and the chunks using
    // it) are then drawn wherever the camera looks, and the GPU makes of
    // it what it can. Nothing crashes.
    let Some(gpu) = gpu() else { return };
    let size = [64, 40];
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, size);
    let ball = ball(32);
    let corner = ball.vertices().next().unwrap().0;
    let mut broken = ball.clone();
    broken.set_position(corner, Vec3::new(f32::NAN, 0.0, 0.0));
    let away = Camera::looking_at(Vec3::new(0.0, -500.0, 0.0), Vec3::new(0.0, -900.0, 0.0));
    for chunk_triangles in [24, usize::MAX] {
        let mut geometry = chunked(&ball, chunk_triangles);
        renderer.set_mesh(&gpu.device, 1, &geometry);
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(1, Mat4::IDENTITY)]);
        let setup = FrameSetup::new(frame(&away, size));
        let (_, stats) = shot(&gpu, &renderer, &target, &setup);
        assert_eq!((stats.triangles, stats.culled_objects), (3, 1));
        let update = geometry.moved(&broken, &[corner]);
        renderer.update_mesh(&gpu.device, &gpu.queue, 1, &geometry, &update);
        let (_, stats) = shot(&gpu, &renderer, &target, &setup);
        assert_eq!(stats.culled_objects, 0, "not left out");
        assert!(stats.triangles > 3);
        // In chunks, only those using the broken point are kept.
        if chunk_triangles == 24 {
            assert!(stats.culled_chunks > 10);
        }
        // A placement that isn't a number: drawn too.
        let nowhere = Mat4::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
        renderer.set_mesh(&gpu.device, 1, &chunked(&ball, chunk_triangles));
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(1, nowhere)]);
        let (_, stats) = shot(&gpu, &renderer, &target, &setup);
        assert_eq!(stats.culled_objects, 0);
        let request = pick(&away, [32.0, 20.0], size);
        let result = renderer.pick_now(&gpu.device, &gpu.queue, request).unwrap();
        assert_eq!(result.point, None);
    }
}

#[test]
fn every_view_leaves_out_by_its_own_camera() {
    // Two views of one renderer: the same objects placed for both, each
    // frame leaving out what its own camera doesn't show.
    let Some(gpu) = gpu() else { return };
    let size = [160, 100];
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, size);
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    renderer.set_mesh(&gpu.device, 1, &MeshGeometry::new(&cube));
    let left = plain(1, Mat4::from_translation(Vec3::X * -2000.0));
    let right = plain(1, Mat4::from_translation(Vec3::X * 2000.0));
    for view in [0, 1] {
        renderer.set_draws(&gpu.device, &gpu.queue, view, &[left, right]);
    }
    let at = |x: f32| Camera::looking_at(Vec3::new(x, -500.0, 100.0), Vec3::new(x, 0.0, 50.0));
    let draw = |view: usize, camera: Camera| {
        let setup = FrameSetup {
            view,
            ..FrameSetup::new(frame(&camera, size))
        };
        renderer.render(&gpu.device, &gpu.queue, &target, &setup)
    };
    for (view, x) in [(0, -2000.0), (1, 2000.0), (0, 2000.0)] {
        let stats = draw(view, at(x));
        assert_eq!((stats.triangles, stats.culled_objects), (3 + 12, 1));
    }
    let stats = draw(1, at(0.0));
    assert_eq!((stats.triangles, stats.culled_objects), (3, 2));
    // A pick looks under its own pixel, whatever the views last showed.
    let camera = at(2000.0);
    let pixel = camera
        .project(Vec3::new(2000.0, -50.0, 50.0), Vec2::new(160.0, 100.0))
        .unwrap();
    let request = pick(&camera, pixel.to_array(), size);
    let result = renderer.pick_now(&gpu.device, &gpu.queue, request).unwrap();
    let point = result.point.expect("the cube on the right");
    assert!(
        point.distance(Vec3::new(2000.0, -50.0, 50.0)) < 2.0,
        "{point}"
    );
    assert_eq!(renderer.last_pick_stats().triangles, 12, "one cube drawn");
}
