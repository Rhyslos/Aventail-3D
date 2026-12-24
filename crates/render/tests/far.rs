//! Simpler drawing from afar, on a real GPU (the viewport overhaul,
//! milestone 4, decision 0316): a heavy shape small on screen is drawn
//! from its simplified copy only where that can't be seen. At the very
//! distance where the renderer switches, the two drawings are the same
//! within the reference pictures' tolerance, from whichever side the
//! camera comes; the copy is never drawn under edges, dots or an
//! object being worked on, never once the shape has changed, and never
//! for finding what is under the mouse.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, MeshDraw, MeshGeometry,
    OutlineGeometry, PALETTE_SIZE, PickRequest, Simplified, SurfaceDraw, ViewportRenderer,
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
        eprintln!("No GPU adapter available; skipping the tests of drawing from afar.");
    }
    found
}

/// Whether how good a picture is can be judged by numbers here: they
/// were measured on Mesa's software driver (lavapipe), as the reference
/// pictures were, and CI's window job has it. Another driver places its
/// samples and rounds its own way.
fn judges_pictures(gpu: &Gpu) -> bool {
    let name = gpu.adapter.get_info().name;
    let lavapipe = name.to_ascii_lowercase().contains("llvmpipe");
    if !lavapipe {
        assert!(
            std::env::var_os("REQUIRE_GPU").is_none(),
            "REQUIRE_GPU is set, but the adapter is \"{name}\", not lavapipe"
        );
        eprintln!("The adapter is \"{name}\", not lavapipe; skipping.");
    }
    lavapipe
}

/// The pictures' size.
const SIZE: [u32; 2] = [1280, 800];
/// The reference pictures' tolerance (`tests/pictures.rs`): how many
/// levels of 255 a pixel may differ by, and the share of pixels that may
/// differ by more.
const LEVELS: u8 = 3;
const STRAY_SHARE: f64 = 0.005;

const KEY: u64 = 1;

fn plain(model: Mat4) -> MeshDraw {
    MeshDraw {
        key: KEY,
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

fn frame(camera: &Camera) -> FrameParams {
    FrameParams {
        view_projection: camera.view_projection(Vec2::new(SIZE[0] as f32, SIZE[1] as f32)),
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

/// A camera `distance` from the middle of a shape standing on the
/// ground, looking at it from the front, a little from above.
fn camera_at(distance: f32) -> Camera {
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let from = Vec3::new(0.35, -1.0, 0.4).normalize();
    Camera::looking_at(middle + from * distance, middle)
}

/// A shape on the GPU with its simplified copy.
struct Scene {
    renderer: ViewportRenderer,
    target: ViewportTarget,
    geometry: MeshGeometry,
    mesh: Arc<mesh::Mesh>,
    copy: Simplified,
}

/// A copy of a mesh of any weight (the app only makes one for a mesh of
/// 200 000 triangles or more).
fn simplified(geometry: &MeshGeometry, mesh: &Arc<mesh::Mesh>) -> Simplified {
    let job = geometry.simplifying_from(mesh, 1).unwrap();
    job.run().expect("a dense shape has a simplified copy")
}

fn scene(gpu: &Gpu, mesh: mesh::Mesh, hardness: mesh::Hardness) -> Scene {
    scene_of(gpu, MeshGeometry::shaded(&mesh, hardness), mesh)
}

/// `mesh` on the GPU as `geometry`, with its copy, placed at the origin.
fn scene_of(gpu: &Gpu, geometry: MeshGeometry, mesh: mesh::Mesh) -> Scene {
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, SIZE);
    let mesh = Arc::new(mesh);
    renderer.set_mesh(&gpu.device, KEY, &geometry);
    let copy = simplified(&geometry, &mesh);
    let version = renderer.mesh_version(KEY).unwrap();
    assert!(renderer.set_simplified(&gpu.device, KEY, version, &geometry, &copy));
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &[plain(Mat4::IDENTITY)]);
    // View 1 has nothing in it: the backdrop and the grid alone.
    renderer.set_draws(&gpu.device, &gpu.queue, 1, &[]);
    Scene {
        renderer,
        target,
        geometry,
        mesh,
        copy,
    }
}

/// How a frame is drawn.
#[derive(Clone, Copy)]
struct How {
    /// The copy's edges may be this many pixels apart; `None`: the shape
    /// always in full.
    below: Option<f32>,
    /// Cavity and the grid, as the app shows them; or the surface alone.
    dressed: bool,
    view: usize,
}

const FULL: How = How {
    below: None,
    dressed: true,
    view: 0,
};
const FROM_AFAR: How = How {
    below: Some(render::SIMPLIFIED_BELOW),
    ..FULL
};

impl Scene {
    fn shot(&self, gpu: &Gpu, setup: &FrameSetup) -> (Vec<u8>, FrameStats) {
        let stats = self
            .renderer
            .render(&gpu.device, &gpu.queue, &self.target, setup);
        (
            read_pixels(&gpu.device, &gpu.queue, &self.target).unwrap(),
            stats,
        )
    }

    fn setup(distance: f32, how: How) -> FrameSetup {
        FrameSetup {
            simplified_below: how.below,
            show_cavity: how.dressed,
            show_grid: how.dressed,
            view: how.view,
            ..FrameSetup::new(frame(&camera_at(distance)))
        }
    }

    /// The frame from `distance`.
    fn from(&self, gpu: &Gpu, distance: f32, how: How) -> (Vec<u8>, FrameStats) {
        self.shot(gpu, &Self::setup(distance, how))
    }

    /// The distance where the renderer starts drawing the copy, found
    /// by halving: the full shape just nearer, the copy from there on.
    fn switch(&self, gpu: &Gpu, how: How) -> f32 {
        let copy = |distance: f32| self.from(gpu, distance, how).1.simplified_objects == 1;
        let (mut near, mut far) = (60.0f32, 40_000.0f32);
        assert!(!copy(near) && copy(far));
        while far - near > 0.01 {
            let middle = (near + far) * 0.5;
            if copy(middle) {
                far = middle;
            } else {
                near = middle;
            }
        }
        far
    }

    /// The true picture of the surface alone from `distance`, as near as
    /// can be had: the full shape with 64 samples a pixel (drawn four
    /// times as wide and high with 4× smoothing, then averaged), as
    /// levels of 0 to 255 for each pixel's red, green and blue.
    fn truth(&self, gpu: &Gpu, distance: f32) -> Vec<f32> {
        let big = [SIZE[0] * 4, SIZE[1] * 4];
        let target = self.renderer.create_target(&gpu.device, big);
        let how = How {
            dressed: false,
            ..FULL
        };
        let setup = Self::setup(distance, how);
        self.renderer
            .render(&gpu.device, &gpu.queue, &target, &setup);
        let huge = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
        let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
        let mut truth = vec![0f32; w * h * 3];
        for (i, pixel) in huge.chunks(4).enumerate() {
            let (x, y) = (i % (w * 4), i / (w * 4));
            for c in 0..3 {
                truth[((y / 4) * w + x / 4) * 3 + c] += f32::from(pixel[c]) / 16.0;
            }
        }
        truth
    }
}

/// How `got` differs from `want`: the share of pixels off by more than
/// [`LEVELS`], and the most any channel is off.
fn difference(got: &[u8], want: &[u8]) -> (f64, u8) {
    let mut stray = 0usize;
    let mut most = 0u8;
    for (a, b) in got.chunks(4).zip(want.chunks(4)) {
        let off = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
        most = most.max(off);
        if off > LEVELS {
            stray += 1;
        }
    }
    (stray as f64 / (got.len() / 4).max(1) as f64, most)
}

/// Which pixels of `picture` the shape covers: those that differ from
/// the picture of the empty view.
fn covered(picture: &[u8], empty: &[u8]) -> Vec<bool> {
    let differs = |(a, b): (&[u8], &[u8])| (0..3).any(|c| a[c].abs_diff(b[c]) > 2);
    picture
        .chunks(4)
        .zip(empty.chunks(4))
        .map(differs)
        .collect()
}

/// How far `picture` is from `truth` on the pixels `on`: the root of the
/// mean of the squared differences, in levels.
fn off_the_truth(picture: &[u8], truth: &[f32], on: &[bool]) -> f64 {
    let (mut sum, mut count) = (0f64, 0u32);
    for (i, pixel) in picture.chunks(4).enumerate() {
        if on[i] {
            for c in 0..3 {
                sum += (f64::from(pixel[c]) - f64::from(truth[i * 3 + c])).powi(2);
            }
            count += 3;
        }
    }
    (sum / f64::from(count.max(1))).sqrt()
}

/// How much brighter `got` is than `want` on the pixels `on`, on
/// average, in levels.
fn brighter(got: &[u8], want: &[u8], on: &[bool]) -> f64 {
    let (mut sum, mut count) = (0f64, 0u32);
    for (i, (a, b)) in got.chunks(4).zip(want.chunks(4)).enumerate() {
        if on[i] {
            for c in 0..3 {
                sum += f64::from(a[c]) - f64::from(b[c]);
            }
            count += 3;
        }
    }
    sum / f64::from(count.max(1))
}

/// A ball of about 100 000 four-sided polygons, gently bumpy and fluted.
fn dense_ball() -> mesh::Mesh {
    mesh::samples::heavy_ball(101_250, 50.0)
}

/// A cube of 60 000 four-sided polygons with sharp edges and corners.
fn dense_cube() -> mesh::Mesh {
    mesh::Primitive::Cube(mesh::CubeParams {
        size: Vec3::splat(100.0),
        segments: [100, 100, 100],
    })
    .mesh()
}

/// The dense ball with every point pushed in or out a little by a rule
/// of its own: as rough as a surface gets, detail the size of a polygon.
fn rough_ball() -> mesh::Mesh {
    let mut ball = dense_ball();
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let moves: Vec<(mesh::VertexId, Vec3)> = ball
        .vertices()
        .map(|(v, p)| {
            let n = v.get().wrapping_mul(2_654_435_761);
            let push = ((n >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.5;
            (v, p + (p - middle).normalize_or_zero() * push)
        })
        .collect();
    ball.set_positions(&moves);
    ball
}

fn shapes() -> [(&'static str, mesh::Mesh, mesh::Hardness); 3] {
    [
        ("a smooth ball", dense_ball(), mesh::Hardness::ByAngle(30.0)),
        ("a sharp cube", dense_cube(), mesh::Hardness::ByAngle(30.0)),
        ("a rough ball", rough_ball(), mesh::Hardness::ByAngle(180.0)),
    ]
}

#[test]
fn where_it_switches_the_copy_is_as_true_a_picture_as_the_shape() {
    // The measure for "can't be seen". The copy is drawn from the
    // distance where its own edges are under a pixel and a half apart.
    // The full shape's triangles are then smaller than the gaps between
    // the four places a pixel is sampled at, so its own drawing is partly
    // chance. Against the true picture (64 samples a pixel), the copy is
    // no further off than the full shape's drawing is: for a smooth
    // shape, for sharp edges and corners, and for a surface rough down
    // to single polygons. Right at that distance the copy's triangles
    // are at their biggest on screen, so this is the worst case.
    let Some(gpu) = gpu() else { return };
    if !judges_pictures(&gpu) {
        return;
    }
    for (name, mesh, hardness) in shapes() {
        let scene = scene(&gpu, mesh, hardness);
        let switch = scene.switch(&gpu, FROM_AFAR);
        let bare = |how: How| How {
            dressed: false,
            ..how
        };
        let empty = scene
            .from(
                &gpu,
                switch,
                How {
                    view: 1,
                    ..bare(FULL)
                },
            )
            .0;
        let (full, whole) = scene.from(&gpu, switch, bare(FULL));
        let (copy, stats) = scene.from(&gpu, switch, bare(FROM_AFAR));
        assert_eq!((whole.simplified_objects, stats.simplified_objects), (0, 1));
        let on = covered(&full, &empty);
        let truth = scene.truth(&gpu, switch);
        let (full_off, copy_off) = (
            off_the_truth(&full, &truth, &on),
            off_the_truth(&copy, &truth, &on),
        );
        let pixels = on.iter().filter(|p| **p).count();
        eprintln!(
            "{name}: switches at {switch:.0} cm, {pixels} pixels big; {} of {} triangles; off \
             the true picture by {full_off:.2} levels in full, {copy_off:.2} from the copy",
            stats.surface_triangles, whole.surface_triangles
        );
        assert!(pixels > 1_500, "{name}: big enough to judge");
        assert!(
            copy_off <= full_off * 1.1,
            "{name}: the copy is {copy_off:.2} levels off the true picture, the shape {full_off:.2}"
        );
        // A sixth of the triangles or fewer.
        assert!(
            stats.surface_triangles * 6 <= whole.surface_triangles,
            "{name}"
        );
        // As the app shows it, with cavity and the grid: within the
        // reference pictures' tolerance, the same pixels covered, and
        // neither brighter nor darker.
        let (full, _) = scene.from(&gpu, switch, FULL);
        let (copy, _) = scene.from(&gpu, switch, FROM_AFAR);
        let (share, most) = difference(&copy, &full);
        assert!(share <= STRAY_SHARE, "{name}: {share} (at most {most})");
        let empty = scene.from(&gpu, switch, How { view: 1, ..FULL }).0;
        let (on_full, on_copy) = (covered(&full, &empty), covered(&copy, &empty));
        let count = |on: &[bool]| on.iter().filter(|p| **p).count() as f64;
        assert!(
            (count(&on_copy) / count(&on_full) - 1.0).abs() < 0.02,
            "{name}: {} pixels covered against {}",
            count(&on_copy),
            count(&on_full)
        );
        let lift = brighter(&copy, &full, &on_full);
        assert!(lift.abs() < 1.0, "{name}: {lift} levels brighter");
    }
}

#[test]
fn a_copy_swapped_in_too_near_is_caught_by_that_measure() {
    // The plan's first number, the full shape's edges a pixel and a half
    // apart, makes the copy's three times that: its triangles show (a
    // ridge wobbles, a rough surface turns coarser). The measure above
    // says so, which is why the copy is only drawn three times further
    // away.
    let Some(gpu) = gpu() else { return };
    if !judges_pictures(&gpu) {
        return;
    }
    let too_near = How {
        below: Some(render::SIMPLIFIED_BELOW * 3.0),
        dressed: false,
        view: 0,
    };
    let (_, mesh, hardness) = shapes().into_iter().nth(2).unwrap();
    let scene = scene(&gpu, mesh, hardness);
    let switch = scene.switch(&gpu, too_near);
    assert!(switch * 2.0 < scene.switch(&gpu, FROM_AFAR));
    let bare = How {
        dressed: false,
        ..FULL
    };
    let empty = scene.from(&gpu, switch, How { view: 1, ..bare }).0;
    let full = scene.from(&gpu, switch, bare).0;
    let copy = scene.from(&gpu, switch, too_near).0;
    let on = covered(&full, &empty);
    let truth = scene.truth(&gpu, switch);
    let (full_off, copy_off) = (
        off_the_truth(&full, &truth, &on),
        off_the_truth(&copy, &truth, &on),
    );
    assert!(
        copy_off > full_off * 1.25,
        "{copy_off} from the copy, {full_off} in full"
    );
}

#[test]
fn coming_nearer_and_going_away_switch_at_the_same_place() {
    // Nothing is remembered about which drawing was used last: a frame
    // depends on the camera alone. So there is one distance where the
    // drawing changes, the same from both sides, and the camera resting
    // on it can't make the picture flicker between the two.
    let Some(gpu) = gpu() else { return };
    let scene = scene(&gpu, dense_ball(), mesh::Hardness::ByAngle(30.0));
    let switch = scene.switch(&gpu, FROM_AFAR);
    let steps = [-40.0, -5.0, -0.5, -0.02, 0.0, 0.5, 5.0, 40.0];
    let going_away: Vec<(Vec<u8>, FrameStats)> = steps
        .iter()
        .map(|step| scene.from(&gpu, switch + step, FROM_AFAR))
        .collect();
    let coming_nearer: Vec<(Vec<u8>, FrameStats)> = steps
        .iter()
        .rev()
        .map(|step| scene.from(&gpu, switch + step, FROM_AFAR))
        .collect();
    for (i, step) in steps.iter().enumerate() {
        let (away, nearer) = (&going_away[i], &coming_nearer[steps.len() - 1 - i]);
        assert!(away.0 == nearer.0, "{step}: the picture depends on the way");
        assert_eq!(away.1, nearer.1, "{step}");
        // The full shape nearer than the switch, the copy from it on.
        assert_eq!(away.1.simplified_objects, u32::from(*step >= 0.0), "{step}");
        // The same frame again, and again: the same.
        let again = scene.from(&gpu, switch + step, FROM_AFAR);
        assert!(again.0 == away.0 && again.1 == away.1, "{step}");
    }
    // Across the switch (two centimetres of some twenty metres) the
    // picture stays within the reference pictures' tolerance.
    let (share, most) = difference(&going_away[3].0, &going_away[4].0);
    assert!(share <= STRAY_SHARE, "{share} of pixels, at most {most}");
    // And a frame that draws the copy says what it drew.
    let (copy, full) = (&going_away[4].1, &going_away[3].1);
    assert_eq!(copy.surface_triangles, scene.copy.triangle_count() as u64);
    assert_eq!(
        full.surface_triangles,
        scene.geometry.triangle_count() as u64
    );
    assert_eq!(
        copy.triangles + full.surface_triangles,
        full.triangles + copy.surface_triangles
    );
}

#[test]
fn what_is_worked_on_or_drawn_on_is_always_drawn_in_full() {
    let Some(gpu) = gpu() else { return };
    let mut scene = scene(&gpu, dense_ball(), mesh::Hardness::ByAngle(30.0));
    let shell = OutlineGeometry::of(&scene.mesh);
    scene.renderer.set_outline(&gpu.device, KEY, &shell);
    // The same scene without a copy, to compare with.
    let mut without = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    without.set_mesh(&gpu.device, KEY, &scene.geometry);
    without.set_outline(&gpu.device, KEY, &shell);
    let far = scene.switch(&gpu, FROM_AFAR) * 1.5;
    let base = plain(Mat4::IDENTITY);
    type Case = (&'static str, MeshDraw, fn(&mut FrameSetup), bool);
    let cases: [Case; 9] = [
        ("plain", base, |_| {}, true),
        (
            "selected and outlined",
            MeshDraw {
                selected: true,
                ..base
            },
            |s| {
                s.selection_outline = ([1.0, 0.5, 0.0], 2.0);
            },
            true,
        ),
        (
            "with its edges",
            MeshDraw {
                edges: true,
                ..base
            },
            |_| {},
            false,
        ),
        (
            "with every point as a dot",
            MeshDraw {
                points: Some(([1.0; 4], 4.0)),
                ..base
            },
            |_| {},
            false,
        ),
        (
            "its points, edges or polygons being worked on",
            MeshDraw {
                full_detail: true,
                ..base
            },
            |_| {},
            false,
        ),
        (
            "with an outline shell",
            MeshDraw {
                outline: Some(([0.0, 0.0, 0.0, 1.0], 1.0)),
                ..base
            },
            |_| {},
            false,
        ),
        (
            "a cutter, all edges",
            MeshDraw {
                faces: false,
                edges: true,
                ..base
            },
            |_| {},
            false,
        ),
        (
            "as a wireframe",
            MeshDraw {
                edges: true,
                ..base
            },
            |s| s.show_faces = false,
            false,
        ),
        (
            "with simpler drawing off",
            base,
            |s| s.simplified_below = None,
            false,
        ),
    ];
    for (name, draw, change, from_copy) in cases {
        let mut setup = Scene::setup(far, FROM_AFAR);
        change(&mut setup);
        scene
            .renderer
            .set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let (got, stats) = scene.shot(&gpu, &setup);
        assert_eq!(stats.simplified_objects, u32::from(from_copy), "{name}");
        without.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        without.render(&gpu.device, &gpu.queue, &scene.target, &setup);
        let want = read_pixels(&gpu.device, &gpu.queue, &scene.target).unwrap();
        if from_copy {
            let (share, most) = difference(&got, &want);
            assert!(share <= STRAY_SHARE, "{name}: {share}, at most {most}");
        } else {
            assert!(got == want, "{name}: not the full shape's picture");
        }
    }
}

#[test]
fn a_copy_goes_the_moment_the_shape_changes_and_a_stale_one_is_refused() {
    // The regression this guards: a copy made from an earlier shape
    // shown for the shape as it is now. The renderer itself lets go of
    // the copy on every change to the vertices, and takes one only for
    // the shape it was made from.
    let Some(gpu) = gpu() else { return };
    // (Shaded by its marks: a move then never turns an edge hard.)
    let mut scene = scene(&gpu, dense_ball(), mesh::Hardness::Marked);
    let far = scene.switch(&gpu, FROM_AFAR) * 1.2;
    let (device, queue) = (&gpu.device, &gpu.queue);
    let copies = |scene: &Scene| scene.from(&gpu, far, FROM_AFAR).1.simplified_objects;
    assert_eq!(copies(&scene), 1);
    assert!(scene.renderer.has_simplified(KEY));
    assert_eq!(scene.renderer.simplified_bytes(), scene.copy.gpu_bytes());
    let made_for = scene.renderer.mesh_version(KEY).unwrap();
    // A renderer that is given the same shape and the same changes, and
    // never a copy.
    let mut without = ViewportRenderer::new(device, GpuSupport::of(&gpu.adapter));
    without.set_mesh(device, KEY, &scene.geometry);
    without.set_draws(device, queue, 0, &[plain(Mat4::IDENTITY)]);
    // A sculpting dab: half the ball pushed out by a fifth.
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let dab: Vec<(mesh::VertexId, Vec3)> = scene
        .mesh
        .vertices()
        .filter(|(_, p)| p.x > 0.0)
        .map(|(v, p)| (v, middle + (p - middle) * 1.2))
        .collect();
    let mut moved = (*scene.mesh).clone();
    moved.set_positions(&dab);
    let update = scene
        .geometry
        .moved(&moved, &moved.moved_since(&scene.mesh).unwrap());
    scene
        .renderer
        .update_mesh(device, queue, KEY, &scene.geometry, &update);
    assert!(!scene.renderer.has_simplified(KEY), "gone with the move");
    assert_eq!(scene.renderer.simplified_bytes(), 0);
    assert_eq!(copies(&scene), 0);
    // The picture is the moved shape's, drawn in full.
    let got = scene.from(&gpu, far, FROM_AFAR).0;
    without.update_mesh(device, queue, KEY, &scene.geometry, &update);
    without.render(device, queue, &scene.target, &Scene::setup(far, FROM_AFAR));
    assert!(got == read_pixels(device, queue, &scene.target).unwrap());
    // The copy made from the shape before the dab arrives late: refused.
    let now = scene.renderer.mesh_version(KEY).unwrap();
    assert_ne!(now, made_for);
    let stale = scene.copy.clone();
    assert!(
        !scene
            .renderer
            .set_simplified(device, KEY, made_for, &scene.geometry, &stale)
    );
    assert_eq!(copies(&scene), 0);
    // One made from the shape as it is now is taken, and drawn.
    let moved = Arc::new(moved);
    let copy = simplified(&scene.geometry, &moved);
    assert!(
        scene
            .renderer
            .set_simplified(device, KEY, now, &scene.geometry, &copy)
    );
    assert_eq!(copies(&scene), 1);
    let (share, most) = difference(&scene.from(&gpu, far, FROM_AFAR).0, &got);
    assert!(share <= STRAY_SHARE, "{share}, at most {most}");
    // A mask changes the vertices' colours: the copy goes too.
    let mask: Vec<u8> = moved
        .point_slots()
        .map(|p| {
            if p.is_some_and(|p| p.z > 50.0) {
                255
            } else {
                0
            }
        })
        .collect();
    let update = scene.geometry.shade_points(&moved, &mask, None);
    scene
        .renderer
        .update_mesh(device, queue, KEY, &scene.geometry, &update);
    assert!(!scene.renderer.has_simplified(KEY), "gone with the mask");
    // So does a shape uploaded afresh; and a copy can't be given to a
    // mesh that isn't there, or with another shape's geometry.
    let version = scene.renderer.mesh_version(KEY).unwrap();
    assert!(
        scene
            .renderer
            .set_simplified(device, KEY, version, &scene.geometry, &copy)
    );
    scene.renderer.set_mesh(device, KEY, &scene.geometry);
    assert!(
        !scene.renderer.has_simplified(KEY),
        "gone with the new upload"
    );
    let version = scene.renderer.mesh_version(KEY).unwrap();
    assert!(
        !scene
            .renderer
            .set_simplified(device, 99, version, &scene.geometry, &copy)
    );
    assert_eq!(scene.renderer.mesh_version(99), None);
    let other = MeshGeometry::new(&dense_cube());
    assert!(
        !scene
            .renderer
            .set_simplified(device, KEY, version, &other, &copy)
    );
    assert!(!scene.renderer.has_simplified(KEY));
}

#[test]
fn what_is_under_the_mouse_is_found_on_the_full_shape() {
    let Some(gpu) = gpu() else { return };
    let mut scene = scene(&gpu, dense_ball(), mesh::Hardness::ByAngle(30.0));
    let far = scene.switch(&gpu, FROM_AFAR) * 1.3;
    let camera = camera_at(far);
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    let mut without = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    without.set_mesh(&gpu.device, KEY, &scene.geometry);
    without.set_draws(&gpu.device, &gpu.queue, 0, &[plain(Mat4::IDENTITY)]);
    assert_eq!(scene.from(&gpu, far, FROM_AFAR).1.simplified_objects, 1);
    let middle = camera.project(Vec3::new(0.0, 0.0, 50.0), size).unwrap();
    let mut found = 0;
    for (dx, dy) in [
        (0.0, 0.0),
        (9.5, -7.5),
        (-14.5, 3.5),
        (2.5, 16.5),
        (300.0, 200.0),
    ] {
        let request = PickRequest {
            view_projection: camera.view_projection(size),
            pixel: [middle.x.floor() + 0.5 + dx, middle.y.floor() + 0.5 + dy],
            size: SIZE,
            view: 0,
        };
        let with_copy = scene.renderer.pick_now(&gpu.device, &gpu.queue, request);
        let in_full = without.pick_now(&gpu.device, &gpu.queue, request);
        // The same answer, to the last bit.
        assert_eq!(with_copy, in_full);
        assert_eq!(
            scene.renderer.last_pick_stats(),
            without.last_pick_stats(),
            "the same triangles drawn to find it"
        );
        found += usize::from(with_copy.is_some_and(|p| p.point.is_some()));
    }
    assert_eq!(found, 4, "four on the ball, one beside it");
}

#[test]
fn the_copy_shows_the_shapes_materials_colours_and_mask() {
    // Two materials, a colour on every corner and a mask over the top:
    // from afar, drawn from the copy, each shows as in full.
    let Some(gpu) = gpu() else { return };
    let mut ball = dense_ball();
    let middle_of = |mesh: &mesh::Mesh, face: mesh::FaceId| {
        let own = mesh.face(face).unwrap();
        own.iter().map(|v| mesh.position(*v).unwrap()).sum::<Vec3>() / own.len() as f32
    };
    let left: Vec<mesh::FaceId> = ball
        .faces()
        .map(|(f, _)| f)
        .filter(|f| middle_of(&ball, *f).x < 0.0)
        .collect();
    mesh::material::set_material(&mut ball, &left, 1);
    let mut colours = Vec::new();
    for (face, own) in ball.faces() {
        let front = middle_of(&ball, face).y < 0.0;
        for v in own {
            colours.push((
                face,
                *v,
                if front {
                    [255, 200, 60, 255]
                } else {
                    [60, 200, 255, 255]
                },
            ));
        }
    }
    mesh::colours::set_colours(&mut ball, &colours);
    let mask: Vec<u8> = ball
        .point_slots()
        .map(|p| {
            if p.is_some_and(|p| p.z > 60.0) {
                255
            } else {
                0
            }
        })
        .collect();
    let mut geometry = MeshGeometry::shaded(&ball, mesh::Hardness::ByAngle(30.0));
    geometry.shade_points(&ball, &mask, None);
    let mut scene = scene_of(&gpu, geometry, ball);
    assert_eq!(scene.copy.slot_ranges.len(), 2, "both materials");
    let far = scene.switch(&gpu, FROM_AFAR) * 1.05;
    let palette = render::palette(&[[0.9, 0.2, 0.2], [0.2, 0.3, 0.9]]);
    let base = MeshDraw {
        palette,
        ..plain(Mat4::IDENTITY)
    };
    let surfaces = [
        ("materials", SurfaceDraw::Plain),
        ("vertex colours", SurfaceDraw::VertexColours),
        (
            "the mask",
            SurfaceDraw::Matcap {
                look: 0,
                masked: true,
            },
        ),
    ];
    for (name, surface) in surfaces {
        let draw = MeshDraw { surface, ..base };
        scene
            .renderer
            .set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let empty = scene.from(&gpu, far, How { view: 1, ..FULL }).0;
        let (full, _) = scene.from(&gpu, far, FULL);
        let (copy, stats) = scene.from(&gpu, far, FROM_AFAR);
        assert_eq!(stats.simplified_objects, 1, "{name}");
        let (share, most) = difference(&copy, &full);
        assert!(share <= STRAY_SHARE, "{name}: {share}, at most {most}");
        // The same colours where the shape is: each of red, green and
        // blue within two levels on average.
        let on = covered(&full, &empty);
        for c in 0..3 {
            let mean = |picture: &[u8]| {
                let (mut sum, mut count) = (0f64, 0f64);
                for (i, pixel) in picture.chunks(4).enumerate() {
                    if on[i] {
                        sum += f64::from(pixel[c]);
                        count += 1.0;
                    }
                }
                sum / count.max(1.0)
            };
            let (a, b) = (mean(&full), mean(&copy));
            assert!(
                (a - b).abs() < 2.0,
                "{name}: channel {c} is {b} against {a}"
            );
        }
        // And they aren't one flat colour: the halves differ.
        let variety = full.chunks(4).enumerate().filter(|(i, _)| on[*i]);
        let reds: Vec<u8> = variety.map(|(_, p)| p[0]).collect();
        let spread = reds.iter().max().unwrap() - reds.iter().min().unwrap();
        assert!(spread > 40, "{name}: {spread}");
    }
}
