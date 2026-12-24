//! What is drawn along a shape's outline (decision 0318), checked on a
//! GPU by numbers.
//!
//! Both sides of every face are drawn, and edges lie on faces at exactly
//! the same depth. Surfaces used to be pushed back by their slope so the
//! edges drew cleanly on top, which put a face seen edge-on (those along a
//! shape's outline) behind the back of the shape: the inside showed
//! through for a pixel or two, as specks, and as a dark ragged band with
//! cavity on. These tests hold the surfaces to where they are, the
//! selection's outline to the smoothed edge, and the lines to lying on the
//! surfaces as before.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set, as CI's window job does.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, GpuSupport, MeshDraw, MeshGeometry, Overlay, PALETTE_SIZE,
    PaintPreview, SurfaceDraw, ViewportRenderer, read_pixels,
};
use tools::Camera;

const SIZE: [u32; 2] = [400, 300];
/// The selection's colour, linear: far from every grey.
const ACCENT: [f32; 3] = [0.9, 0.45, 0.05];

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
        eprintln!("No GPU adapter available; skipping the outline tests.");
    }
    found
}

/// One object to draw.
#[derive(Clone)]
struct Thing {
    mesh: mesh::Mesh,
    draw: MeshDraw,
}

/// A frame to draw.
#[derive(Clone)]
struct Scene {
    things: Vec<Thing>,
    camera: Camera,
    look: FrameLook,
    /// The backdrop, one colour all over (sRGB, 0 to 1).
    backdrop: [f32; 3],
    cavity: bool,
    grid: bool,
    edge_width: f32,
    /// The selection outline's width; 0 for none.
    outline: f32,
    overlay: Overlay,
    /// A painted texture under key 9.
    texture: Option<Vec<u8>>,
    samples: u32,
}

fn plain(model: Mat4) -> MeshDraw {
    MeshDraw {
        full_detail: false,
        key: 0,
        model,
        edge_color: [0.95, 0.95, 0.97, 0.4],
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

fn thing(mesh: mesh::Mesh) -> Thing {
    Thing {
        mesh,
        draw: plain(Mat4::IDENTITY),
    }
}

/// The standard ball (24 sides), and one with four times the sides.
fn ball() -> mesh::Mesh {
    mesh::PrimitiveKind::Sphere.standard().mesh()
}

fn dense_ball() -> mesh::Mesh {
    mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides: 96,
        rings: 48,
    })
    .mesh()
}

/// The camera looking at the middle of `mesh` from the front, above and
/// to the right, `far` times as far away as fills the view.
fn looking_at(mesh: &mesh::Mesh, far: f32) -> Camera {
    let centre = mesh.bounds().unwrap().centre();
    Camera::looking_at(centre + Vec3::new(90.0, -150.0, 80.0) * far, centre)
}

fn scene(things: Vec<Thing>, camera: Camera) -> Scene {
    Scene {
        things,
        camera,
        look: FrameLook::default(),
        backdrop: [0.2, 0.2, 0.22],
        cavity: false,
        grid: false,
        edge_width: 1.0,
        outline: 0.0,
        overlay: Overlay::default(),
        texture: None,
        samples: 4,
    }
}

/// A picture: RGBA bytes, row by row.
struct Shot(Vec<u8>);

impl Shot {
    fn at(&self, x: u32, y: u32) -> [i32; 3] {
        let i = ((y * SIZE[0] + x) * 4) as usize;
        [
            i32::from(self.0[i]),
            i32::from(self.0[i + 1]),
            i32::from(self.0[i + 2]),
        ]
    }

    /// The most any colour of pixel (x, y) differs from `other`'s.
    fn apart(&self, other: &Shot, x: u32, y: u32) -> i32 {
        let (a, b) = (self.at(x, y), other.at(x, y));
        (0..3).map(|c| (a[c] - b[c]).abs()).max().unwrap_or(0)
    }
}

fn pixels() -> impl Iterator<Item = (u32, u32)> {
    (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)))
}

fn draw(gpu: &Gpu, scene: &Scene) -> Shot {
    let support = GpuSupport {
        sample_count: scene.samples,
        ..GpuSupport::of(&gpu.adapter)
    };
    let mut renderer = ViewportRenderer::new(&gpu.device, support);
    let target = renderer.create_target(&gpu.device, SIZE);
    if let Some(texture) = &scene.texture {
        renderer.set_paint_texture(&gpu.device, &gpu.queue, 9, 64, texture);
    }
    let mut draws = Vec::new();
    for (i, thing) in scene.things.iter().enumerate() {
        let key = i as u64 + 1;
        renderer.set_mesh(&gpu.device, key, &MeshGeometry::new(&thing.mesh));
        draws.push(MeshDraw { key, ..thing.draw });
    }
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
    renderer.set_overlay(&gpu.device, &scene.overlay);
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    let params = FrameParams {
        view_projection: scene.camera.view_projection(size),
        camera_position: scene.camera.position,
        focus: Vec3::ZERO,
        sky_top: scene.backdrop,
        sky_horizon: scene.backdrop,
        ground: scene.backdrop,
        fine_spacing: None,
        flat_height: scene.camera.ortho_height,
        grid_plane: render::GROUND_PLANE,
        look: scene.look,
    };
    let setup = FrameSetup {
        show_cavity: scene.cavity,
        show_grid: scene.grid,
        edge_width: scene.edge_width,
        selection_outline: (ACCENT, scene.outline),
        ..FrameSetup::new(params)
    };
    renderer.render(&gpu.device, &gpu.queue, &target, &setup);
    Shot(read_pixels(&gpu.device, &gpu.queue, &target).unwrap())
}

/// How much of each pixel the scene's surfaces truly cover, 0 to 1: the
/// same shapes drawn one flat white, unlit, on black, with nothing else
/// (the picture's levels turned back into light).
fn coverage(gpu: &Gpu, scene: &Scene) -> Vec<f32> {
    let flat = Scene {
        things: scene
            .things
            .iter()
            .map(|t| Thing {
                mesh: t.mesh.clone(),
                draw: MeshDraw {
                    edges: false,
                    points: None,
                    selected: false,
                    palette: render::palette(&[[1.0, 1.0, 1.0]]),
                    surface: SurfaceDraw::Painted {
                        textures: [0; PALETTE_SIZE],
                        preview: PaintPreview::Unlit,
                        light: 0.0,
                        bump: 0.0,
                        glow: 0.0,
                        environment: 0,
                        exposure: 0.0,
                        cut_out: false,
                    },
                    ..t.draw
                },
            })
            .collect(),
        backdrop: [0.0; 3],
        cavity: false,
        grid: false,
        outline: 0.0,
        overlay: Overlay::default(),
        texture: None,
        samples: 4,
        ..scene.clone()
    };
    let shot = draw(gpu, &flat);
    pixels()
        .map(|(x, y)| render::srgb_to_linear(shot.at(x, y)[0] as f32 / 255.0))
        .collect()
}

/// For every pixel, whether a covered pixel lies within `reach` pixels.
fn near_covered(covered: &[f32], reach: f32) -> Vec<bool> {
    let (w, h) = (SIZE[0] as i32, SIZE[1] as i32);
    let r = reach.ceil() as i32;
    let mut near = vec![false; covered.len()];
    for y in 0..h {
        for x in 0..w {
            if covered[(y * w + x) as usize] <= 0.0 {
                continue;
            }
            for dy in -r..=r {
                for dx in -r..=r {
                    let (nx, ny) = (x + dx, y + dy);
                    let within = ((dx * dx + dy * dy) as f32).sqrt() <= reach;
                    if within && nx >= 0 && ny >= 0 && nx < w && ny < h {
                        near[(ny * w + nx) as usize] = true;
                    }
                }
            }
        }
    }
    near
}

#[test]
fn cavity_darkens_nothing_along_a_round_shapes_outline() {
    // A ball has no creases, so cavity has nothing on it to darken. When
    // the back of the ball showed through along its outline, cavity read
    // the jump from the front's facing to the back's as a deep crease: a
    // dark band of hundreds of pixels, sixty levels darker.
    let Some(gpu) = gpu() else { return };
    let matcap = |look| SurfaceDraw::Matcap {
        look,
        masked: false,
    };
    for (name, mesh) in [
        ("the standard ball", ball()),
        ("a dense ball", dense_ball()),
    ] {
        for far in [1.0, 3.0] {
            for surface in [SurfaceDraw::Plain, matcap(0), matcap(1)] {
                for edges in [false, true] {
                    let mut ball = thing(mesh.clone());
                    ball.draw.surface = surface;
                    ball.draw.edges = edges;
                    let without = scene(vec![ball], looking_at(&mesh, far));
                    let with = Scene {
                        cavity: true,
                        ..without.clone()
                    };
                    let (without, with) = (draw(&gpu, &without), draw(&gpu, &with));
                    let darker = pixels()
                        .filter(|(x, y)| {
                            let (a, b) = (with.at(*x, *y), without.at(*x, *y));
                            (0..3).any(|c| a[c] < b[c] - 8)
                        })
                        .count();
                    assert!(
                        darker < 10,
                        "{name}, {far} times as far, {surface:?}, edges {edges}: cavity darkens {darker} pixels"
                    );
                }
            }
        }
    }
}

#[test]
fn nothing_is_drawn_outside_what_a_shape_covers() {
    // Outside the shape's true coverage (grown by the outline's width
    // where it is selected, and by half the edges' width where they are
    // shown) the picture is the backdrop, to the level.
    let Some(gpu) = gpu() else { return };
    for (name, mesh) in [
        ("the standard ball", ball()),
        ("a dense ball", dense_ball()),
    ] {
        for (outline, edges, edge_width, cavity) in [
            (0.0, false, 1.0, false),
            (0.0, false, 1.0, true),
            (2.0, false, 1.0, true),
            (3.0, false, 1.0, false),
            (0.0, true, 1.0, true),
            (0.0, true, 4.0, false),
            (2.0, true, 2.0, true),
        ] {
            let mut ball = thing(mesh.clone());
            ball.draw.selected = outline > 0.0;
            ball.draw.edges = edges;
            let drawn = Scene {
                cavity,
                outline,
                edge_width,
                ..scene(vec![ball], looking_at(&mesh, 1.0))
            };
            let empty = Scene {
                things: Vec::new(),
                ..drawn.clone()
            };
            let covered = coverage(&gpu, &drawn);
            // A pixel's middle can lie half a pixel from an edge that
            // touches it.
            let grown = outline + if edges { edge_width * 0.5 } else { 0.0 };
            let near = near_covered(&covered, if grown > 0.0 { grown + 1.5 } else { 0.0 });
            let (drawn, empty) = (draw(&gpu, &drawn), draw(&gpu, &empty));
            let mut outside = 0;
            for (i, (x, y)) in pixels().enumerate() {
                if near[i] {
                    continue;
                }
                outside += 1;
                assert!(
                    drawn.apart(&empty, x, y) <= 1,
                    "{name}, outline {outline}, edges {edges} ({edge_width} wide), cavity {cavity}: \
                     ({x}, {y}) is {:?}, the backdrop {:?}",
                    drawn.at(x, y),
                    empty.at(x, y)
                );
            }
            assert!(outside > 30_000, "the ball leaves room round it");
        }
    }
}

#[test]
fn surfaces_look_the_same_with_and_without_lines_lying_on_them() {
    // Edges, dots and the overlay are hidden behind a depth of their own
    // (the surfaces again, pushed back): the surfaces' own picture never
    // changes with it. Edges too faint to see, and a speck of an overlay
    // far out of view, draw the same picture as none.
    let Some(gpu) = gpu() else { return };
    let mut cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let edges = cube.edges().to_vec();
    mesh::bevel::bevel_edges(
        &mut cube,
        &edges,
        mesh::bevel::BevelShape {
            width: 12.0,
            segments: 3,
            ..Default::default()
        },
    );
    let things = |edge_alpha: Option<f32>| {
        let mut ball = thing(ball());
        ball.draw.model = Mat4::from_translation(Vec3::new(70.0, 30.0, 0.0));
        ball.draw.selected = true;
        let mut cube = thing(cube.clone());
        cube.draw.model = Mat4::from_translation(Vec3::new(-60.0, 0.0, 0.0));
        let mut all = vec![ball, cube];
        for t in &mut all {
            if let Some(alpha) = edge_alpha {
                t.draw.edges = true;
                t.draw.edge_color = [1.0, 1.0, 1.0, alpha];
            }
        }
        all
    };
    let camera = Camera::looking_at(Vec3::new(120.0, -260.0, 150.0), Vec3::new(0.0, 0.0, 50.0));
    let plain = Scene {
        cavity: true,
        outline: 2.0,
        look: FrameLook {
            shine: 0.3,
            ..FrameLook::default()
        },
        ..scene(things(None), camera)
    };
    let unseen_edges = Scene {
        things: things(Some(0.0)),
        ..plain.clone()
    };
    let mut speck = Overlay::default();
    speck.point(Vec3::new(0.0, 0.0, 1.0e6), 1.0, [1.0, 0.0, 0.0, 1.0]);
    let unseen_overlay = Scene {
        overlay: speck,
        ..plain.clone()
    };
    let plain = draw(&gpu, &plain);
    for (name, other) in [("edges", unseen_edges), ("the overlay", unseen_overlay)] {
        let other = draw(&gpu, &other);
        let off = pixels()
            .filter(|(x, y)| plain.apart(&other, *x, *y) > 1)
            .count();
        assert_eq!(off, 0, "{name} change the surfaces under them");
    }
}

#[test]
fn edges_still_lie_cleanly_on_their_surfaces() {
    // The push that lets a face's own edges draw on top of it is now in
    // the lines' depth alone. A ball's edges, drawn white and solid: of
    // the pixels within the ball, about as many are edge as the edges'
    // width and length make, front edges only (none of the back's show
    // through), and wider edges cover about twice as many.
    let Some(gpu) = gpu() else { return };
    let mesh = ball();
    let edge_pixels = |width: f32| {
        let mut ball = thing(mesh.clone());
        ball.draw.edges = true;
        ball.draw.edge_color = [1.0, 1.0, 1.0, 1.0];
        ball.draw.palette = render::palette(&[[0.1, 0.1, 0.1]]);
        let shown = Scene {
            edge_width: width,
            ..scene(vec![ball], looking_at(&mesh, 1.0))
        };
        let covered = coverage(&gpu, &shown);
        let shot = draw(&gpu, &shown);
        // How much edge there is, in whole pixels of white.
        let white: f32 = pixels()
            .enumerate()
            .filter(|(i, _)| covered[*i] >= 1.0)
            .map(|(_, (x, y))| (shot.at(x, y)[1] as f32 - 60.0).max(0.0) / 195.0)
            .sum();
        white
    };
    let (thin, wide) = (edge_pixels(1.0), edge_pixels(3.0));
    // The ball is about 220 pixels across here; its front half shows
    // about 12 rings and 12 sides of some 300 pixels each.
    assert!(thin > 3_000.0 && thin < 9_000.0, "one pixel wide: {thin}");
    assert!(
        wide > thin * 2.2 && wide < thin * 3.4,
        "three pixels wide: {wide} against {thin}"
    );
}

#[test]
fn the_selections_outline_joins_the_smoothed_edge() {
    // The outline is a band its width in pixels round the selection's
    // true edge. It used to paint every pixel the edge runs through all
    // over (stairs, where the surface's own edge is smoothed).
    let Some(gpu) = gpu() else { return };
    let mesh = dense_ball();
    let view = tools::Navigator::for_view(tools::ViewKind::Front);
    let mut camera = *view.camera();
    let centre = mesh.bounds().unwrap().centre();
    camera.position.x = centre.x;
    camera.position.z = centre.z;
    camera.ortho_height = Some(160.0);
    let backdrop = [0.2, 0.2, 0.22];
    for width in [2.0_f32, 3.0, 4.5] {
        let mut ball = thing(mesh.clone());
        ball.draw.selected = true;
        // A surface as dark as the backdrop: the accent is all that
        // stands out.
        ball.draw.surface = SurfaceDraw::Painted {
            textures: [0; PALETTE_SIZE],
            preview: PaintPreview::Unlit,
            light: 0.0,
            bump: 0.0,
            glow: 0.0,
            environment: 0,
            exposure: 0.0,
            cut_out: false,
        };
        ball.draw.palette = render::palette(&[backdrop]);
        let outlined = Scene {
            outline: width,
            backdrop,
            ..scene(vec![ball], camera)
        };
        let covered = coverage(&gpu, &outlined);
        let shot = draw(&gpu, &outlined);
        // How much of each pixel is the accent, from its red (the accent
        // is far redder than the backdrop), in linear light.
        let linear = |v: i32| render::srgb_to_linear(v as f32 / 255.0);
        let base = linear((backdrop[0] * 255.0_f32).round() as i32);
        let share = |x: u32, y: u32| {
            ((linear(shot.at(x, y)[0]) - base) / (ACCENT[0] - base)).clamp(0.0, 1.0)
        };
        // The band's area is the ring's, from the ball's own area.
        let area: f32 = covered.iter().sum();
        let radius = (area / std::f32::consts::PI).sqrt();
        let ring = std::f32::consts::PI * ((radius + width).powi(2) - radius.powi(2));
        let ink: f32 = pixels().map(|(x, y)| share(x, y)).sum();
        assert!(
            (ink - ring).abs() < ring * 0.06,
            "{width} wide: {ink} pixels of outline, the ring is {ring}"
        );
        // A pixel the surface half covers is half outline, not all.
        let mut halves = 0;
        for (i, (x, y)) in pixels().enumerate() {
            if covered[i] > 0.2 && covered[i] < 0.8 {
                halves += 1;
                let free = 1.0 - covered[i];
                assert!(
                    (share(x, y) - free).abs() < 0.2,
                    "{width} wide: ({x}, {y}) is {} outline with {free} of it free",
                    share(x, y)
                );
            }
            // And inside the surface there is none.
            if covered[i] >= 1.0 {
                assert!(share(x, y) < 0.02, "({x}, {y}) inside the ball");
            }
        }
        assert!(halves > 100, "the ball's edge runs through many pixels");
    }
}

#[test]
fn the_grounds_axes_draw_cleanly_over_a_shape_lying_on_the_ground() {
    // A plane on the ground has its face exactly where the X and Y axes
    // run, and faces are no longer pushed back: the axes are brought
    // forward instead, by the ground's own slope. Along the X axis over
    // the plane, the red line is there without gaps, from steep views
    // down to nearly level ones and straight from above.
    let Some(gpu) = gpu() else { return };
    let plane = mesh::PrimitiveKind::Plane.standard().mesh();
    let bounds = plane.bounds().unwrap();
    assert!(bounds.min.z.abs() < 1e-4 && bounds.max.z.abs() < 1e-4);
    let top = {
        let view = tools::Navigator::for_view(tools::ViewKind::Top);
        let mut camera = *view.camera();
        camera.ortho_height = Some(200.0);
        camera
    };
    let from = |height: f32| Camera::looking_at(Vec3::new(60.0, -220.0, height), Vec3::ZERO);
    for (name, camera) in [
        ("from above", from(260.0)),
        ("from the side", from(90.0)),
        ("low", from(22.0)),
        ("nearly level", from(7.0)),
        ("the top view", top),
    ] {
        let shown = Scene {
            grid: true,
            ..scene(vec![thing(plane.clone())], camera)
        };
        let shot = draw(&gpu, &shown);
        let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
        let to_screen = camera.view_projection(size);
        let (mut on, mut all) = (0, 0);
        // Along the X axis over the plane, away from the other axes.
        let mut x = bounds.min.x + 4.0;
        while x < bounds.max.x - 4.0 {
            if x.abs() > 8.0 {
                let clip = to_screen * Vec3::new(x, 0.0, 0.0).extend(1.0);
                let px = ((clip.x / clip.w * 0.5 + 0.5) * size.x) as i32;
                let py = ((0.5 - clip.y / clip.w * 0.5) * size.y) as i32;
                let red = (-1..=1).any(|d| {
                    let [r, g, b] = shot.at(px as u32, (py + d) as u32);
                    r > g + 25 && r > b + 25
                });
                all += 1;
                on += usize::from(red);
            }
            x += 1.5;
        }
        assert!(all > 30, "{name}: the axis crosses the plane");
        assert_eq!(
            on, all,
            "{name}: the X axis shows over the plane without gaps"
        );
    }
}

#[test]
fn lines_behind_an_alpha_cards_cut_away_part_still_show() {
    // The lines' depth leaves out what the surfaces' own does: a line
    // behind the see-through part of an alpha card (decision 0276) shows,
    // and behind a solid card it is hidden.
    let Some(gpu) = gpu() else { return };
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let card = |cut_out: bool| {
        let mut textures = [0u64; PALETTE_SIZE];
        textures[0] = 9;
        let mut card = thing(cube.clone());
        card.draw.surface = SurfaceDraw::Painted {
            textures,
            preview: PaintPreview::Unlit,
            light: 0.0,
            bump: 0.0,
            glow: 1.0,
            environment: 0,
            exposure: 0.0,
            cut_out,
        };
        card
    };
    let camera = Camera::looking_at(Vec3::new(0.0, -300.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
    // A thick green line behind the cube, across the view.
    let mut line = Overlay::default();
    line.line(
        Vec3::new(-200.0, 150.0, 50.0),
        Vec3::new(200.0, 150.0, 50.0),
        6.0,
        [0.0, 1.0, 0.0, 1.0],
    );
    let texture =
        |alpha: u8| -> Vec<u8> { (0..64 * 64).flat_map(|_| [230u8, 30, 20, alpha]).collect() };
    let middle = (SIZE[0] / 2, SIZE[1] / 2);
    let green = |scene: &Scene| {
        let [r, g, b] = draw(&gpu, scene).at(middle.0, middle.1);
        g > r + 80 && g > b + 80
    };
    let shown = |cut_out: bool, alpha: u8| Scene {
        overlay: line.clone(),
        texture: Some(texture(alpha)),
        ..scene(vec![card(cut_out)], camera)
    };
    assert!(green(&shown(true, 80)), "behind the cut-away card");
    assert!(!green(&shown(true, 255)), "a solid card hides it");
    assert!(!green(&shown(false, 80)), "a card not cut out hides it");
}
