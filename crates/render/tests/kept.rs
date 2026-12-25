//! Surfaces kept between frames, on a real GPU (the viewport overhaul,
//! milestone 4, decision 0316): a frame that changes only what lies over
//! the surfaces (the overlay, edges, dots) puts the surfaces back from
//! the view's last frames and draws none of their triangles, and the
//! picture is the same to the last bit as one drawn whole.
//!
//! **A kept picture must never be shown stale.** So most of this file is
//! the other half: every kind of change to what the surfaces show (the
//! camera, the look, a placement, a mesh, a material, the paint, the
//! selection, what is shown, cavity, a matcap, the light, the grid) is
//! made after the surfaces were kept, and each time the next frame draws
//! them again and matches a renderer that never kept anything.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry,
    OutlineGeometry, Overlay, PALETTE_SIZE, PaintPreview, SurfaceDraw, ViewportRenderer,
    ViewportTarget, read_pixels,
};
use std::sync::Arc;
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
        eprintln!("No GPU adapter available; skipping the tests of kept surfaces.");
    }
    // A driver that copies multisampled images wrongly keeps nothing: the
    // app draws every frame whole there, and there is nothing to test.
    let found = found?;
    let trial = ViewportRenderer::new(&found.device, GpuSupport::of(&found.adapter));
    if !trial.keeps_surfaces_now(&found.device, &found.queue, 4) {
        let name = found.adapter.get_info().name;
        assert!(
            std::env::var_os("REQUIRE_GPU").is_none(),
            "REQUIRE_GPU is set, but \"{name}\" doesn't copy images faithfully"
        );
        eprintln!("\"{name}\" doesn't copy images faithfully; skipping kept surfaces.");
        return None;
    }
    Some(found)
}

const SIZE: [u32; 2] = [320, 200];

fn plain(key: u64, model: Mat4) -> MeshDraw {
    MeshDraw {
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
        full_detail: false,
    }
}

fn camera() -> Camera {
    Camera::looking_at(Vec3::new(190.0, -300.0, 200.0), Vec3::new(65.0, 0.0, 45.0))
}

fn params(camera: &Camera, size: [u32; 2]) -> FrameParams {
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

fn cube() -> mesh::Mesh {
    mesh::PrimitiveKind::Cube.standard().mesh()
}

fn ball() -> mesh::Mesh {
    mesh::PrimitiveKind::Sphere.standard().mesh()
}

const AT_BALL: Vec3 = Vec3::new(130.0, 60.0, 0.0);

/// A painted texture: squares of two colours.
fn texture(tint: u8) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32u8 {
        for x in 0..32u8 {
            let light = (x / 8 + y / 8) % 2 == 0;
            rgba.extend_from_slice(&if light {
                [220, tint, 60, 255]
            } else {
                [40, 90, tint, 255]
            });
        }
    }
    rgba
}

/// Everything a picture is made from, so that the same picture can be
/// made by a renderer that kept its surfaces and by a new one that never
/// kept anything.
#[derive(Clone)]
struct World {
    /// Each object's shape under its key (1, 2, …), with an outline
    /// shell or not.
    shapes: Vec<(Arc<MeshGeometry>, Option<Arc<OutlineGeometry>>)>,
    /// The objects placed for each view.
    draws: Vec<Vec<MeshDraw>>,
    overlay: Overlay,
    /// The painted texture under key 1 and the checker image.
    paint: Vec<u8>,
    checker: Vec<u8>,
    setup: FrameSetup,
    samples: u32,
}

/// A cube and a ball with the grid: surfaces of 540 triangles.
fn world() -> World {
    let shapes = vec![
        (Arc::new(MeshGeometry::new(&cube())), None),
        (Arc::new(MeshGeometry::new(&ball())), None),
    ];
    let draws = vec![
        plain(1, Mat4::IDENTITY),
        plain(2, Mat4::from_translation(AT_BALL)),
    ];
    World {
        shapes,
        draws: vec![draws, Vec::new()],
        overlay: Overlay::default(),
        paint: texture(200),
        checker: texture(20),
        setup: FrameSetup {
            // Light scenes keep too, in these tests.
            keep_from_triangles: 0,
            ..FrameSetup::new(params(&camera(), SIZE))
        },
        samples: 4,
    }
}

impl World {
    /// A renderer holding everything, with nothing drawn yet.
    fn renderer(&self, gpu: &Gpu) -> ViewportRenderer {
        let support = GpuSupport::of(&gpu.adapter);
        let mut renderer = ViewportRenderer::new(
            &gpu.device,
            GpuSupport {
                sample_count: self.samples.min(support.sample_count),
                ..support
            },
        );
        self.upload(gpu, &mut renderer);
        assert!(renderer.keeps_surfaces_now(&gpu.device, &gpu.queue, 4));
        renderer
    }

    /// Gives `renderer` everything the world holds.
    fn upload(&self, gpu: &Gpu, renderer: &mut ViewportRenderer) {
        for (i, (shape, shell)) in self.shapes.iter().enumerate() {
            let key = i as u64 + 1;
            renderer.set_mesh(&gpu.device, key, shape);
            if let Some(shell) = shell {
                renderer.set_outline(&gpu.device, key, shell);
            }
        }
        renderer.set_paint_texture(&gpu.device, &gpu.queue, 1, 32, &self.paint);
        renderer.set_grid_image(&gpu.device, &gpu.queue, 32, &self.checker);
        for (view, draws) in self.draws.iter().enumerate() {
            renderer.set_draws(&gpu.device, &gpu.queue, view, draws);
        }
        renderer.set_overlay(&gpu.device, &self.overlay);
    }

    /// The picture drawn whole by a new renderer that keeps nothing.
    fn whole(&self, gpu: &Gpu) -> (Vec<u8>, FrameStats) {
        let renderer = self.renderer(gpu);
        let target = renderer.create_target(&gpu.device, SIZE);
        let setup = FrameSetup {
            keep_surfaces: false,
            ..self.setup
        };
        let stats = renderer.render(&gpu.device, &gpu.queue, &target, &setup);
        assert!(!stats.surfaces_put_back && !stats.surfaces_kept);
        (
            read_pixels(&gpu.device, &gpu.queue, &target).unwrap(),
            stats,
        )
    }
}

/// A renderer drawing a world frame after frame into one view's images.
struct Live {
    renderer: ViewportRenderer,
    target: ViewportTarget,
}

impl Live {
    fn of(gpu: &Gpu, world: &World) -> Self {
        let renderer = world.renderer(gpu);
        let target = renderer.create_target(&gpu.device, SIZE);
        Self { renderer, target }
    }

    fn frame(&self, gpu: &Gpu, world: &World) -> (Vec<u8>, FrameStats) {
        let stats = self
            .renderer
            .render(&gpu.device, &gpu.queue, &self.target, &world.setup);
        (
            read_pixels(&gpu.device, &gpu.queue, &self.target).unwrap(),
            stats,
        )
    }

    /// Hands the world's overlay to the renderer.
    fn overlay(&mut self, gpu: &Gpu, world: &World) {
        self.renderer.set_overlay(&gpu.device, &world.overlay);
    }

    /// Places the world's objects again, for every view.
    fn place(&mut self, gpu: &Gpu, world: &World) {
        for (view, draws) in world.draws.iter().enumerate() {
            self.renderer
                .set_draws(&gpu.device, &gpu.queue, view, draws);
        }
    }

    /// Draws until the view is at rest with its surfaces kept: a whole
    /// frame, and a second that keeps them. Both are right.
    fn rest(&self, gpu: &Gpu, world: &World) {
        let whole = world.whole(gpu).0;
        let (first, stats) = self.frame(gpu, world);
        assert!(!stats.surfaces_put_back, "nothing to put back yet");
        assert!(first == whole, "the first frame");
        let (second, stats) = self.frame(gpu, world);
        assert!(stats.surfaces_kept && !stats.surfaces_put_back);
        assert!(second == whole, "the frame that keeps its surfaces");
    }

    /// A frame over the kept surfaces: none of their triangles drawn
    /// (or, with `depth_again`, only as depth), and the picture the
    /// same to the last bit as one drawn whole.
    fn over_kept(&self, gpu: &Gpu, world: &World, depth_again: bool, what: &str) -> FrameStats {
        let (got, stats) = self.frame(gpu, world);
        let (want, whole) = world.whole(gpu);
        assert!(
            stats.surfaces_put_back,
            "{what}: the surfaces were drawn again"
        );
        assert!(got == want, "{what}: not the picture drawn whole");
        let depth = if depth_again {
            // Once, as depth; the frame drawn whole sends them once for
            // the picture, and once more if lines lie on them.
            whole.surface_triangles.min(540)
        } else {
            0
        };
        assert_eq!(stats.surface_triangles, depth, "{what}");
        assert!(!stats.surfaces_kept, "{what}");
        stats
    }

    /// A frame after a change to what the surfaces show: drawn whole
    /// again, never from what was kept, and right.
    fn drawn_again(&self, gpu: &Gpu, world: &World, what: &str) -> FrameStats {
        let (got, stats) = self.frame(gpu, world);
        let (want, whole) = world.whole(gpu);
        assert!(!stats.surfaces_put_back, "{what}: stale surfaces put back");
        assert!(got == want, "{what}: not the picture drawn whole");
        assert_eq!(stats.surface_triangles, whole.surface_triangles, "{what}");
        stats
    }
}

/// An overlay as hovering over the cube's top leaves it: a tinted
/// polygon, its outline and a dot, `n` saying where.
fn hover(n: u32) -> Overlay {
    let mut overlay = Overlay::default();
    let x = -40.0 + 15.0 * n as f32;
    let (a, b, c) = (
        Vec3::new(x, -30.0, 100.0),
        Vec3::new(x + 30.0, -30.0, 100.0),
        Vec3::new(x + 30.0, 20.0, 100.0),
    );
    overlay.triangle([a, b, c], [1.0, 0.6, 0.1, 0.45]);
    overlay.line(a, b, 4.0, [1.0, 0.6, 0.1, 1.0]);
    overlay.line(b, c, 4.0, [1.0, 0.6, 0.1, 1.0]);
    overlay.point(a, 10.0, [1.0, 0.9, 0.6, 1.0]);
    overlay.line_on_top(a, a + Vec3::Z * 60.0, 2.0, [0.2, 0.8, 1.0, 1.0]);
    overlay
}

#[test]
fn this_gpu_copies_images_faithfully() {
    // The trial copy made at start: on the driver the tests run on it
    // comes out right, smoothed and plain, so surfaces are kept.
    let Some(gpu) = gpu() else { return };
    for samples in [4, 1] {
        let world = World { samples, ..world() };
        let renderer = world.renderer(&gpu);
        assert!(
            renderer.keeps_surfaces_now(&gpu.device, &gpu.queue, 4),
            "{samples}"
        );
        // Asked again, it isn't tried again.
        assert!(renderer.keeps_surfaces_now(&gpu.device, &gpu.queue, 4));
        // Renderers sharing the pipelines share the answer.
        let other = ViewportRenderer::sharing(&gpu.device, renderer.pipelines());
        other.try_keeping_surfaces(&gpu.device, &gpu.queue, 4);
        assert!(other.keeps_surfaces_now(&gpu.device, &gpu.queue, 4));
    }
}

#[test]
fn a_frame_that_only_changes_the_overlay_draws_no_surface() {
    // Hovering and selecting points, edges and polygons: whatever the
    // surfaces show and however the view is set up, a new overlay costs
    // the copy and the lines.
    let Some(gpu) = gpu() else { return };
    let base = world();
    type Dress = fn(&mut World);
    let scenes: [(&str, Dress); 10] = [
        ("plain", |_| {}),
        ("with edges and dots", |w| {
            for draw in &mut w.draws[0] {
                draw.edges = true;
                draw.points = Some(([1.0, 0.9, 0.3, 1.0], 5.0));
            }
            w.setup.edge_width = 2.0;
        }),
        ("with cavity and the selection outlined", |w| {
            w.setup.show_cavity = true;
            w.setup.selection_outline = ([1.0, 0.5, 0.1], 3.0);
            w.draws[0][1].selected = true;
            w.draws[0][0].edges = true;
        }),
        ("a look with shadows and shine", |w| {
            let look = &mut w.setup.frame.look;
            (look.shine, look.warmth, look.main_light) = (0.3, 1.0, 0.8);
            look.shadows[0] = [15.0, 17.0, 85.0, 0.7];
            look.shadow_count = 1;
            w.draws[0][0].edges = true;
        }),
        ("painted and checkered", |w| {
            let mut textures = [0u64; PALETTE_SIZE];
            textures[0] = 1;
            w.draws[0][0].surface = SurfaceDraw::Painted {
                textures,
                preview: PaintPreview::Lit,
                light: 0.0,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            };
            w.draws[0][1].surface = SurfaceDraw::NumberedChecker { hue: 0.2 };
            w.draws[0][1].edges = true;
        }),
        ("with an outline shell and a matcap", |w| {
            w.shapes[0].1 = Some(Arc::new(OutlineGeometry::of(&cube())));
            w.draws[0][0].outline = Some(([0.0, 0.0, 0.0, 1.0], 3.0));
            w.draws[0][1].surface = SurfaceDraw::Matcap {
                look: 1,
                masked: false,
            };
            w.draws[0][1].edges = true;
        }),
        ("a flat view", |w| {
            let mut flat =
                Camera::looking_at(Vec3::new(60.0, -500.0, 50.0), Vec3::new(60.0, 0.0, 50.0));
            flat.ortho_height = Some(260.0);
            w.setup.frame = FrameParams {
                grid_plane: [Vec3::X, Vec3::Z],
                ..params(&flat, SIZE)
            };
            w.draws[0][0].edges = true;
        }),
        ("a wireframe", |w| {
            w.setup.show_faces = false;
            for draw in &mut w.draws[0] {
                draw.edges = true;
            }
        }),
        ("without smoothing", |w| {
            w.samples = 1;
            w.draws[0][0].edges = true;
        }),
        ("without the grid", |w| {
            w.setup.show_grid = false;
            w.draws[0][0].edges = true;
        }),
    ];
    for (name, dress) in scenes {
        let mut world = base.clone();
        dress(&mut world);
        world.overlay = hover(0);
        let mut live = Live::of(&gpu, &world);
        live.rest(&gpu, &world);
        for n in 1..4 {
            world.overlay = hover(n);
            live.overlay(&gpu, &world);
            let stats = live.over_kept(&gpu, &world, false, name);
            // One pass: the lines and the overlay over the copy.
            assert_eq!(stats.passes, 1, "{name}");
            assert_eq!(
                stats.whole_view_draws,
                u32::from(world.setup.show_grid),
                "{name}"
            );
            let pixels = u64::from(SIZE[0] * SIZE[1]);
            assert_eq!(
                stats.copied_bytes,
                pixels * 4 * u64::from(world.samples),
                "{name}"
            );
        }
        // Nothing under the mouse any more, but edges or dots still lie
        // on the surfaces (or there are none): still no surface drawn.
        world.overlay = Overlay::default();
        live.overlay(&gpu, &world);
        let lines = world.draws[0].iter().any(|d| d.edges || d.points.is_some());
        let surfaces = world.setup.show_faces;
        live.over_kept(&gpu, &world, surfaces && !lines, name);
    }
}

#[test]
fn the_first_highlight_and_its_going_draw_the_surfaces_only_as_depth() {
    // A shape without edges or dots: its kept depth is the surfaces'
    // own. The first highlight needs them pushed back (decision 0318),
    // so they are drawn once more as depth alone; moving the highlight
    // costs nothing; when it goes, the depth is drawn back.
    let Some(gpu) = gpu() else { return };
    let mut world = world();
    let mut live = Live::of(&gpu, &world);
    live.rest(&gpu, &world);
    world.overlay = hover(0);
    live.overlay(&gpu, &world);
    let first = live.over_kept(&gpu, &world, true, "the first highlight");
    assert_eq!(first.passes, 2, "depth, then the lines");
    world.overlay = hover(1);
    live.overlay(&gpu, &world);
    let moved = live.over_kept(&gpu, &world, false, "the highlight moved");
    assert_eq!(moved.passes, 1);
    world.overlay = Overlay::default();
    live.overlay(&gpu, &world);
    let gone = live.over_kept(&gpu, &world, true, "the highlight gone");
    assert_eq!(gone.passes, 2);
    // At rest again, nothing at all is drawn but the lines.
    let (_, still) = live.frame(&gpu, &world);
    assert!(still.surfaces_put_back);
    assert_eq!(still.surface_triangles, 0);
    // The Edges switch turned on: edges over the kept surfaces, the
    // depth pushed back for them once; and off again.
    for draw in &mut world.draws[0] {
        draw.edges = true;
    }
    live.place(&gpu, &world);
    live.over_kept(&gpu, &world, true, "edges switched on");
    world.overlay = hover(2);
    live.overlay(&gpu, &world);
    live.over_kept(&gpu, &world, false, "a highlight over edges");
    for draw in &mut world.draws[0] {
        draw.edges = false;
        draw.edge_color = [0.2, 1.0, 0.4, 1.0];
        draw.faintest = 0.5;
    }
    live.place(&gpu, &world);
    live.over_kept(
        &gpu,
        &world,
        false,
        "edges switched off, the highlight left",
    );
}

/// One change to what the surfaces show: made to the world, and to the
/// renderer that has the world's surfaces kept.
type Change = fn(&Gpu, &mut World, &mut Live);

fn placed(gpu: &Gpu, world: &World, live: &mut Live) {
    live.place(gpu, world);
}

/// Every kind of change that must draw the surfaces again.
fn changes() -> Vec<(&'static str, Change)> {
    vec![
        ("the camera moved", |_, w, _| {
            let camera =
                Camera::looking_at(Vec3::new(200.0, -290.0, 200.0), Vec3::new(65.0, 0.0, 45.0));
            w.setup.frame = params(&camera, SIZE);
        }),
        ("the camera turned a hair", |_, w, _| {
            w.setup.frame.view_projection.x_axis.x *= 1.0001;
        }),
        ("the look's light", |_, w, _| {
            w.setup.frame.look.main_light += 0.2
        }),
        ("the finer finish", |_, w, _| {
            w.setup.frame.look.finish = true
        }),
        ("the look's shine", |_, w, _| w.setup.frame.look.shine = 0.4),
        ("the look's warmth", |_, w, _| {
            w.setup.frame.look.warmth = 0.8
        }),
        ("the light from the camera", |_, w, _| {
            w.setup.frame.look.camera_light += 0.2;
        }),
        ("a shadow on the ground", |_, w, _| {
            w.setup.frame.look.shadows[0] = [15.0, 17.0, 85.0, 0.7];
            w.setup.frame.look.shadow_count = 1;
        }),
        ("the horizon line", |_, w, _| {
            w.setup.frame.look.horizon_line = false;
        }),
        ("the sky", |_, w, _| w.setup.frame.sky_top = [0.5, 0.3, 0.2]),
        ("the ground's colour", |_, w, _| {
            w.setup.frame.ground = [0.1, 0.3, 0.2]
        }),
        ("the grid's colour", |_, w, _| {
            w.setup.frame.look.grid_colour = [1.0, 0.4, 0.4];
        }),
        ("the grid's detail", |_, w, _| {
            w.setup.frame.fine_spacing = Some(10.0)
        }),
        ("the grid hidden", |_, w, _| w.setup.show_grid = false),
        ("the edges' width", |_, w, _| w.setup.edge_width = 3.0),
        ("cavity", |_, w, _| w.setup.show_cavity = true),
        ("soft corners", |_, w, _| w.setup.soft_corners = true),
        ("glow ruled out", |_, w, _| w.setup.glow = false),
        ("wireframe", |_, w, _| w.setup.show_faces = false),
        ("the selection's outline width", |_, w, _| {
            w.setup.selection_outline.1 = 5.0;
        }),
        ("the selection's outline colour", |_, w, _| {
            w.setup.selection_outline.0 = [0.1, 0.9, 0.4];
        }),
        ("an object selected", |gpu, w, live| {
            w.draws[0][0].selected = true;
            placed(gpu, w, live);
        }),
        ("an object deselected", |gpu, w, live| {
            w.draws[0][1].selected = false;
            placed(gpu, w, live);
        }),
        ("an object moved", |gpu, w, live| {
            w.draws[0][1].model = Mat4::from_translation(AT_BALL + Vec3::X * 0.5);
            placed(gpu, w, live);
        }),
        ("an object turned and scaled", |gpu, w, live| {
            w.draws[0][0].model = Mat4::from_rotation_z(0.3) * Mat4::from_scale(Vec3::splat(0.9));
            placed(gpu, w, live);
        }),
        ("an object hidden", |gpu, w, live| {
            w.draws[0].pop();
            placed(gpu, w, live);
        }),
        ("an object shown", |gpu, w, live| {
            w.draws[0].push(plain(
                2,
                Mat4::from_translation(Vec3::new(-90.0, 80.0, 0.0)),
            ));
            placed(gpu, w, live);
        }),
        ("an object turned into a cutter", |gpu, w, live| {
            w.draws[0][0].faces = false;
            placed(gpu, w, live);
        }),
        ("another view's objects", |_, w, _| w.setup.view = 1),
        ("a material's colour", |gpu, w, live| {
            w.draws[0][0].palette = render::palette(&[[0.9, 0.2, 0.2]]);
            placed(gpu, w, live);
        }),
        ("the checker laid on", |gpu, w, live| {
            w.draws[0][0].surface = SurfaceDraw::Checker { squares: 8.0 };
            placed(gpu, w, live);
        }),
        ("a matcap", |gpu, w, live| {
            for draw in &mut w.draws[0] {
                draw.surface = SurfaceDraw::Matcap {
                    look: 0,
                    masked: false,
                };
            }
            placed(gpu, w, live);
        }),
        ("another matcap", |gpu, w, live| {
            for draw in &mut w.draws[0] {
                draw.surface = SurfaceDraw::Matcap {
                    look: 2,
                    masked: true,
                };
            }
            placed(gpu, w, live);
        }),
        ("the paint's light turned", |gpu, w, live| {
            let mut textures = [0u64; PALETTE_SIZE];
            textures[0] = 1;
            w.draws[0][0].surface = SurfaceDraw::Painted {
                textures,
                preview: PaintPreview::Toon,
                light: 0.7,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            };
            placed(gpu, w, live);
        }),
        ("a stroke of paint", |gpu, w, live| {
            // A square painted into the texture, as a brush dab is.
            let dab = vec![255u8; 8 * 8 * 4];
            for y in 0..8 {
                for x in 0..8 {
                    let at = ((y + 4) * 32 + x + 4) * 4;
                    w.paint[at..at + 4].copy_from_slice(&[255; 4]);
                }
            }
            live.renderer
                .update_paint_texture(&gpu.queue, 1, 4, 4, 8, 8, &dab);
        }),
        ("another painted texture", |gpu, w, live| {
            w.paint = texture(90);
            live.renderer
                .set_paint_texture(&gpu.device, &gpu.queue, 1, 32, &w.paint);
        }),
        ("the checker's image", |gpu, w, live| {
            w.checker = texture(120);
            live.renderer
                .set_grid_image(&gpu.device, &gpu.queue, 32, &w.checker);
        }),
        ("an outline round an object", |gpu, w, live| {
            w.draws[0][1].outline = Some(([0.1, 0.1, 0.1, 1.0], 4.0));
            placed(gpu, w, live);
        }),
        ("an outline's shell replaced", |gpu, w, live| {
            let shell = OutlineGeometry::of(&cube());
            w.shapes[1].1 = Some(Arc::new(shell.clone()));
            live.renderer.set_outline(&gpu.device, 2, &shell);
        }),
        ("an outline's shell taken away", |_, w, live| {
            w.shapes[1].1 = None;
            live.renderer.remove_outline(2);
        }),
        ("a shape's points moved", |gpu, w, live| {
            let before = cube();
            let mut after = before.clone();
            let top: Vec<(mesh::VertexId, Vec3)> = before
                .vertices()
                .filter(|(_, p)| p.z > 50.0)
                .map(|(v, p)| (v, p + Vec3::new(8.0, 0.0, 12.0)))
                .collect();
            after.set_positions(&top);
            let mut geometry = (*w.shapes[0].0).clone();
            let update = geometry.moved(&after, &after.moved_since(&before).unwrap());
            live.renderer
                .update_mesh(&gpu.device, &gpu.queue, 1, &geometry, &update);
            w.shapes[0].0 = Arc::new(geometry);
        }),
        ("a mask over a shape", |gpu, w, live| {
            let shape = ball();
            let mask: Vec<u8> = shape
                .point_slots()
                .map(|p| {
                    if p.is_some_and(|p| p.z > 50.0) {
                        255
                    } else {
                        0
                    }
                })
                .collect();
            let mut geometry = (*w.shapes[1].0).clone();
            let update = geometry.shade_points(&shape, &mask, None);
            live.renderer
                .update_mesh(&gpu.device, &gpu.queue, 2, &geometry, &update);
            w.shapes[1].0 = Arc::new(geometry);
        }),
        ("another shape under the same key", |gpu, w, live| {
            let geometry = MeshGeometry::new(&cube());
            live.renderer.set_mesh(&gpu.device, 2, &geometry);
            w.shapes[1].0 = Arc::new(geometry);
        }),
        ("leaving out turned off", |_, w, _| w.setup.cull = false),
        ("simpler drawing turned off", |_, w, _| {
            w.setup.simplified_below = None;
        }),
        ("the caller saying so", |_, _, live| {
            live.target.surfaces_changed()
        }),
        ("the tab put to sleep and woken", |gpu, w, live| {
            // Asleep, the scene is let go of (decision 0267); awake, it
            // is uploaded again, the same as it was. (The app lets go
            // of the views' images too.)
            live.renderer.forget_scene(&gpu.device);
            w.upload(gpu, &mut live.renderer);
        }),
        ("the view resized", |gpu, _, live| {
            // The window's images are made anew at the same size here;
            // nothing kept in the old ones comes along.
            live.target = live.renderer.create_target(&gpu.device, SIZE);
        }),
    ]
}

#[test]
fn every_change_to_what_the_surfaces_show_draws_them_again() {
    let Some(gpu) = gpu() else { return };
    // Starting from surfaces that show everything a change could touch:
    // a selected, outlined, matcapped ball with a shell beside a painted
    // cube, with cavity's switch off so that turning it on is a change.
    let mut base = world();
    base.setup.selection_outline = ([1.0, 0.5, 0.1], 3.0);
    base.draws[0][1].selected = true;
    base.draws[0][1].outline = Some(([0.0, 0.0, 0.0, 1.0], 2.0));
    base.shapes[1].1 = Some(Arc::new(OutlineGeometry::of(&ball())));
    base.draws[0][1].surface = SurfaceDraw::Matcap {
        look: 1,
        masked: true,
    };
    let mut textures = [0u64; PALETTE_SIZE];
    textures[0] = 1;
    base.draws[0][0].surface = SurfaceDraw::Painted {
        textures,
        preview: PaintPreview::Lit,
        light: 0.0,
        bump: 0.0,
        glow: 1.0,
        environment: 0,
        exposure: 0.0,
        cut_out: false,
    };
    base.draws[0][0].edges = true;
    base.draws[1] = vec![plain(1, Mat4::from_translation(Vec3::Y * 40.0))];
    base.overlay = hover(0);
    let list = changes();
    assert!(list.len() >= 47, "each kind of change");
    for (what, change) in list {
        let mut world = base.clone();
        let mut live = Live::of(&gpu, &world);
        live.rest(&gpu, &world);
        // The surfaces are kept and would be put back...
        world.overlay = hover(1);
        live.overlay(&gpu, &world);
        live.over_kept(&gpu, &world, false, what);
        // ...until this.
        change(&gpu, &mut world, &mut live);
        live.drawn_again(&gpu, &world, what);
        // And what is kept afterwards is the changed picture: at rest
        // again, a new highlight goes over the new surfaces.
        // (Kept by the frame after the change; or already by the frame
        // of the change itself, when only the caller knew of it and the
        // renderer saw the same surfaces twice running.)
        let (_, stats) = live.frame(&gpu, &world);
        assert!(
            stats.surfaces_kept || stats.surfaces_put_back,
            "{what}: kept again once at rest"
        );
        world.overlay = hover(2);
        live.overlay(&gpu, &world);
        live.over_kept(&gpu, &world, false, what);
    }
}

#[test]
fn what_lies_over_the_surfaces_changes_without_drawing_them() {
    // The other way round: none of these may cost the surfaces.
    let Some(gpu) = gpu() else { return };
    let mut world = world();
    for draw in &mut world.draws[0] {
        draw.edges = true;
    }
    world.overlay = hover(0);
    let mut live = Live::of(&gpu, &world);
    live.rest(&gpu, &world);
    world.draws[0][0].edge_color = [1.0, 0.3, 0.1, 0.9];
    live.place(&gpu, &world);
    live.over_kept(&gpu, &world, false, "an edge colour");
    world.draws[0][1].points = Some(([0.4, 1.0, 0.5, 1.0], 6.0));
    live.place(&gpu, &world);
    live.over_kept(&gpu, &world, false, "every point as a dot");
    world.draws[0][1].points = Some(([1.0, 1.0, 0.2, 1.0], 9.0));
    world.draws[0][1].faintest = 0.4;
    live.place(&gpu, &world);
    live.over_kept(&gpu, &world, false, "the dots' colour and size");
    world.draws[0][0].edges = false;
    live.place(&gpu, &world);
    live.over_kept(&gpu, &world, false, "one object's edges off");
    // The boxes that what is in view is found by, fitted again: no
    // pixel changes, so nothing is drawn again.
    live.renderer.update_boxes(1, &world.shapes[0].0);
    live.over_kept(&gpu, &world, false, "the boxes fitted again");
    // The same frame asked for again.
    live.over_kept(&gpu, &world, false, "nothing at all");
}

#[test]
fn a_simplified_copy_arriving_redraws_only_a_view_that_would_use_it() {
    let Some(gpu) = gpu() else { return };
    let dense = Arc::new(mesh::samples::heavy_ball(20_000, 50.0));
    let geometry = MeshGeometry::new(&dense);
    let copy = geometry.simplifying_from(&dense, 1).unwrap().run().unwrap();
    let mut world = world();
    world.shapes[1].0 = Arc::new(geometry);
    world.overlay = hover(0);
    // Near: the copy isn't drawn, so its arriving changes nothing.
    let near = Live::of(&gpu, &world);
    near.rest(&gpu, &world);
    let mut near = near;
    let version = near.renderer.mesh_version(2).unwrap();
    assert!(
        near.renderer
            .set_simplified(&gpu.device, 2, version, &world.shapes[1].0, &copy)
    );
    let (_, stats) = near.frame(&gpu, &world);
    assert!(stats.surfaces_put_back && stats.simplified_objects == 0);
    // Far: the frame would draw the copy now, so the surfaces kept from
    // the full shape are not put back.
    let far = Camera::looking_at(
        Vec3::new(1900.0, -3000.0, 2000.0),
        Vec3::new(65.0, 0.0, 45.0),
    );
    world.setup.frame = params(&far, SIZE);
    let mut far = Live::of(&gpu, &world);
    far.rest(&gpu, &world);
    let version = far.renderer.mesh_version(2).unwrap();
    assert!(
        far.renderer
            .set_simplified(&gpu.device, 2, version, &world.shapes[1].0, &copy)
    );
    let (_, stats) = far.frame(&gpu, &world);
    assert!(!stats.surfaces_put_back, "drawn again, from the copy");
    assert_eq!(stats.simplified_objects, 1);
    // At rest with the copy drawn, it is kept and put back like any.
    let (kept, stats) = far.frame(&gpu, &world);
    assert!(stats.surfaces_kept);
    far.renderer.set_overlay(&gpu.device, &hover(1));
    far.renderer.set_overlay(&gpu.device, &world.overlay);
    let (again, stats) = far.frame(&gpu, &world);
    assert!(stats.surfaces_put_back && again == kept);
    assert_eq!(stats.surface_triangles, 0);
}

#[test]
fn only_heavy_views_at_rest_keep_and_the_copy_costs_what_it_should() {
    let Some(gpu) = gpu() else { return };
    let mut world = world();
    world.overlay = hover(0);
    let pixels = u64::from(SIZE[0] * SIZE[1]);
    // The standard: a million triangles or more. This view has 540.
    world.setup.keep_from_triangles = render::KEEP_FROM_TRIANGLES;
    assert_eq!(render::KEEP_FROM_TRIANGLES, 1_000_000);
    let live = Live::of(&gpu, &world);
    let images = live.target.memory_bytes();
    assert_eq!(images, pixels * 56, "56 bytes a pixel with 4× smoothing");
    for _ in 0..4 {
        let (_, stats) = live.frame(&gpu, &world);
        assert!(!stats.surfaces_kept && !stats.surfaces_put_back);
        assert_eq!(stats.copied_bytes, 0);
    }
    assert_eq!(live.target.kept_bytes(), 0);
    // Heavy enough (by exactly its 540 triangles): kept once at rest,
    // 16 bytes a pixel more.
    world.setup.keep_from_triangles = 540;
    live.frame(&gpu, &world);
    assert_eq!(live.target.kept_bytes(), 0, "not on the first frame");
    let (_, stats) = live.frame(&gpu, &world);
    assert!(stats.surfaces_kept);
    assert_eq!(live.target.kept_bytes(), pixels * 16);
    assert_eq!(live.target.memory_bytes(), images + pixels * 16);
    assert_eq!(stats.copied_bytes, pixels * 16);
    // One triangle short of heavy: what is kept is let go of.
    world.setup.keep_from_triangles = 541;
    let (_, stats) = live.frame(&gpu, &world);
    assert!(!stats.surfaces_put_back);
    assert_eq!(live.target.kept_bytes(), 0);
    // Keeping turned off does the same.
    world.setup.keep_from_triangles = 0;
    live.frame(&gpu, &world);
    live.frame(&gpu, &world);
    assert_eq!(live.target.kept_bytes(), pixels * 16);
    world.setup.keep_surfaces = false;
    let (got, stats) = live.frame(&gpu, &world);
    assert!(!stats.surfaces_put_back && got == world.whole(&gpu).0);
    assert_eq!(live.target.kept_bytes(), 0);
    // Without smoothing the copy is 4 bytes a pixel.
    let plain = World {
        samples: 1,
        setup: FrameSetup {
            keep_surfaces: true,
            ..world.setup
        },
        ..world.clone()
    };
    let unsmoothed = Live::of(&gpu, &plain);
    unsmoothed.rest(&gpu, &plain);
    assert_eq!(unsmoothed.target.kept_bytes(), pixels * 4);
}

#[test]
fn a_view_in_motion_keeps_nothing_and_copies_nothing() {
    // Orbiting costs no more than it did: a frame is only kept when the
    // one before it had the same surfaces.
    let Some(gpu) = gpu() else { return };
    let mut world = world();
    let live = Live::of(&gpu, &world);
    for step in 0..6 {
        let from = Vec3::new(190.0 + 4.0 * step as f32, -300.0, 200.0);
        world.setup.frame = params(&Camera::looking_at(from, Vec3::new(65.0, 0.0, 45.0)), SIZE);
        let (got, stats) = live.frame(&gpu, &world);
        assert!(!stats.surfaces_kept && !stats.surfaces_put_back, "{step}");
        assert_eq!(stats.copied_bytes, 0, "{step}");
        assert!(got == world.whole(&gpu).0, "{step}");
    }
    assert_eq!(live.target.kept_bytes(), 0);
}

#[test]
fn a_gpu_that_copies_wrongly_draws_every_frame_whole() {
    // The failure the trial copy is for: every frame is then drawn as
    // it always was, and nothing is kept.
    let Some(gpu) = gpu() else { return };
    let mut world = world();
    world.overlay = hover(0);
    let mut live = Live::of(&gpu, &world);
    live.renderer.pipelines().never_keep_surfaces();
    assert!(!live.renderer.keeps_surfaces_now(&gpu.device, &gpu.queue, 4));
    for n in 0..4 {
        world.overlay = hover(n % 2);
        live.overlay(&gpu, &world);
        let (got, stats) = live.frame(&gpu, &world);
        assert!(!stats.surfaces_kept && !stats.surfaces_put_back, "{n}");
        assert_eq!(
            stats.surface_triangles, 1080,
            "{n}: the picture and the lines' depth"
        );
        // (The comparison's renderer keeps nothing either way.)
        let fresh = world.renderer(&gpu);
        let target = fresh.create_target(&gpu.device, SIZE);
        fresh.render(&gpu.device, &gpu.queue, &target, &world.setup);
        assert!(
            got == read_pixels(&gpu.device, &gpu.queue, &target).unwrap(),
            "{n}"
        );
    }
    assert_eq!(live.target.kept_bytes(), 0);
}

#[test]
fn each_view_keeps_its_own_surfaces() {
    // The four views of a tab share one renderer: what one keeps is
    // never put back into another, and one view's change leaves the
    // others' kept surfaces alone only where they are still right.
    let Some(gpu) = gpu() else { return };
    let mut world = world();
    world.draws[1] = vec![plain(1, Mat4::from_translation(Vec3::Y * 60.0))];
    world.overlay = hover(0);
    let mut live = Live::of(&gpu, &world);
    let second = live.renderer.create_target(&gpu.device, SIZE);
    let other_view = |world: &World| World {
        setup: FrameSetup {
            view: 1,
            ..world.setup
        },
        ..world.clone()
    };
    let shot = |live: &Live, world: &World, target: &ViewportTarget| {
        let stats = live
            .renderer
            .render(&gpu.device, &gpu.queue, target, &world.setup);
        (read_pixels(&gpu.device, &gpu.queue, target).unwrap(), stats)
    };
    // Both at rest, drawn turn and turn about.
    for _ in 0..2 {
        shot(&live, &world, &live.target);
        shot(&live, &other_view(&world), &second);
    }
    world.overlay = hover(1);
    live.overlay(&gpu, &world);
    let (first, stats) = shot(&live, &world, &live.target);
    assert!(stats.surfaces_put_back && first == world.whole(&gpu).0);
    let (other, stats) = shot(&live, &other_view(&world), &second);
    assert!(stats.surfaces_put_back && other == other_view(&world).whole(&gpu).0);
    assert!(first != other);
    // A shape both views show changes: both draw again.
    let geometry = MeshGeometry::new(&ball());
    live.renderer.set_mesh(&gpu.device, 1, &geometry);
    world.shapes[0].0 = Arc::new(geometry);
    let (first, stats) = shot(&live, &world, &live.target);
    assert!(!stats.surfaces_put_back && first == world.whole(&gpu).0);
    let (other, stats) = shot(&live, &other_view(&world), &second);
    assert!(!stats.surfaces_put_back && other == other_view(&world).whole(&gpu).0);
}
