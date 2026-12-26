//! Renders real frames on a GPU and checks the pixels.
//!
//! Machines without a GPU skip these tests with a note, unless the
//! environment variable `REQUIRE_GPU` is set, in which case a missing GPU is
//! a failure. CI sets it in the window test job, which has a software
//! Vulkan driver, so these tests always run somewhere.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Vec2, Vec3};
use render::{
    FrameParams, FrameSetup, GpuSupport, PickRequest, ViewportRenderer, ViewportTarget, read_pixels,
};
use tools::Camera;

/// The viewport backdrop, sRGB 0 to 1 (as in the interface theme).
const SKY_TOP: [u8; 3] = [0x4a, 0x4a, 0x4a];
const SKY_HORIZON: [u8; 3] = [0x3e, 0x3e, 0x3e];
const GROUND: [u8; 3] = [0x38, 0x38, 0x38];

fn srgb(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

/// A focus point so far away that no grid is drawn near the camera.
const NO_GRID: Vec3 = Vec3::new(1.0e7, 1.0e7, 0.0);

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
        eprintln!("No GPU adapter available; skipping GPU rendering test.");
    }
    found
}

/// Edge length of the test cube, in centimetres (2 m), standing on the
/// grid at the origin.
const TEST_CUBE_SIZE: f32 = 200.0;
/// The key of the test cube's mesh.
const TEST_CUBE_KEY: u64 = u64::MAX;

/// A renderer with the switches the tests set, kept as the frame's setup
/// is made from them (`FrameSetup`), and the 2 m test cube every test
/// starts with unless it takes it away.
struct Renderer {
    inner: ViewportRenderer,
    show_faces: bool,
    show_cavity: bool,
    show_grid: bool,
    edge_width: f32,
    selection_outline: ([f32; 3], f32),
    test_cube: bool,
    draws: Vec<render::MeshDraw>,
}

impl From<ViewportRenderer> for Renderer {
    fn from(inner: ViewportRenderer) -> Self {
        Self {
            inner,
            show_faces: true,
            show_cavity: false,
            show_grid: true,
            edge_width: 1.0,
            selection_outline: ([0.0; 3], 0.0),
            test_cube: false,
            draws: Vec::new(),
        }
    }
}

impl std::ops::Deref for Renderer {
    type Target = ViewportRenderer;
    fn deref(&self) -> &ViewportRenderer {
        &self.inner
    }
}

impl std::ops::DerefMut for Renderer {
    fn deref_mut(&mut self) -> &mut ViewportRenderer {
        &mut self.inner
    }
}

impl Renderer {
    /// A renderer showing the test cube: a cube mesh, grey with faint
    /// edges.
    fn with_test_cube(gpu: &Gpu, support: GpuSupport) -> Self {
        let mut renderer = Self::from(ViewportRenderer::new(&gpu.device, support));
        let cube = mesh::PrimitiveKind::Cube.standard().mesh();
        renderer.set_mesh(
            &gpu.device,
            TEST_CUBE_KEY,
            &render::MeshGeometry::new(&cube),
        );
        renderer.test_cube = true;
        renderer.place(gpu);
        renderer
    }

    fn place(&mut self, gpu: &Gpu) {
        self.place_on(&gpu.device, &gpu.queue);
    }

    /// Places the objects drawn, with the test cube if it's there.
    fn place_on(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let all = if self.test_cube {
            self.draws_with_test_cube()
        } else {
            self.draws.clone()
        };
        self.inner.set_draws(device, queue, 0, &all);
    }

    /// The objects placed, the test cube among them.
    fn draws_with_test_cube(&self) -> Vec<render::MeshDraw> {
        let mut all = self.draws.clone();
        all.push(render::MeshDraw {
            full_detail: false,
            key: TEST_CUBE_KEY,
            model: glam::Mat4::from_scale(Vec3::splat(TEST_CUBE_SIZE / 100.0)),
            edge_color: render::EDGE_COLOR,
            edges: true,
            faces: true,
            points: None,
            faintest: 0.0,
            palette: [0; render::PALETTE_SIZE],
            surface: render::SurfaceDraw::Plain,
            outline: None,
            selected: false,
        });
        all
    }

    fn remove_test_cube(&mut self, gpu: &Gpu) {
        self.test_cube = false;
        self.place(gpu);
    }

    fn set_draws(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        draws: &[render::MeshDraw],
    ) {
        self.draws = draws.to_vec();
        self.place_on(device, queue);
    }

    fn set_show_faces(&mut self, show: bool) {
        self.show_faces = show;
    }

    fn shows_faces(&self) -> bool {
        self.show_faces
    }

    fn set_show_cavity(&mut self, show: bool) {
        self.show_cavity = show;
    }

    fn set_show_grid(&mut self, show: bool) {
        self.show_grid = show;
    }

    fn set_edge_width(&mut self, width: f32) {
        self.edge_width = width;
    }

    fn set_selection_outline(&mut self, color: [f32; 4], width: f32) {
        self.selection_outline = ([color[0], color[1], color[2]], width);
    }

    /// Draws a frame with the switches set.
    fn draw(&self, gpu: &Gpu, target: &ViewportTarget, frame: FrameParams) -> render::FrameStats {
        let setup = FrameSetup {
            show_faces: self.show_faces,
            show_cavity: self.show_cavity,
            show_grid: self.show_grid,
            edge_width: self.edge_width,
            selection_outline: self.selection_outline,
            ..FrameSetup::new(frame)
        };
        self.inner.render(&gpu.device, &gpu.queue, target, &setup)
    }
}

/// A rendered image and the camera that produced it.
struct Shot {
    pixels: Vec<u8>,
    size: [u32; 2],
    camera: Camera,
}

impl Shot {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.size[0] + x) * 4) as usize;
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }

    /// The pixel where a world point appears.
    fn at(&self, point: Vec3) -> [u8; 4] {
        let size = Vec2::new(self.size[0] as f32, self.size[1] as f32);
        let p = self.camera.project(point, size).expect("point is in view");
        self.pixel(p.x as u32, p.y as u32)
    }
}

fn brightness(p: [u8; 4]) -> i32 {
    i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
}

/// Renders what `camera` sees, with the grid around `focus`.
fn render(
    gpu: &Gpu,
    renderer: &Renderer,
    target: &ViewportTarget,
    camera: Camera,
    focus: Vec3,
) -> Shot {
    render_with(gpu, renderer, target, camera, focus, None)
}

fn render_with(
    gpu: &Gpu,
    renderer: &Renderer,
    target: &ViewportTarget,
    camera: Camera,
    focus: Vec3,
    fine_spacing: Option<f32>,
) -> Shot {
    render_look(
        gpu,
        renderer,
        target,
        camera,
        focus,
        fine_spacing,
        render::FrameLook::default(),
    )
}

/// Renders with a viewport look (decision 0230).
fn render_look(
    gpu: &Gpu,
    renderer: &Renderer,
    target: &ViewportTarget,
    camera: Camera,
    focus: Vec3,
    fine_spacing: Option<f32>,
    look: render::FrameLook,
) -> Shot {
    let size = target.size();
    let params = FrameParams {
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        camera_position: camera.position,
        focus,
        sky_top: srgb(SKY_TOP),
        sky_horizon: srgb(SKY_HORIZON),
        ground: srgb(GROUND),
        fine_spacing,
        flat_height: camera.ortho_height,
        grid_plane: render::GROUND_PLANE,
        look,
    };
    renderer.draw(gpu, target, params);
    let pixels = read_pixels(&gpu.device, &gpu.queue, target).unwrap();
    // Set DUMP_DIR to a folder to save every rendered frame there as a PPM
    // image, for looking at what a failing test saw.
    if let Some(dir) = std::env::var_os("DUMP_DIR") {
        let mut ppm = format!("P6 {} {} 255\n", size[0], size[1]).into_bytes();
        for px in pixels.chunks(4) {
            ppm.extend_from_slice(&px[..3]);
        }
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::fs::write(std::path::Path::new(&dir).join(format!("{n}.ppm")), ppm).unwrap();
    }
    Shot {
        pixels,
        size,
        camera,
    }
}

fn setup(gpu: &Gpu, size: [u32; 2]) -> (Renderer, ViewportTarget) {
    let renderer = Renderer::with_test_cube(gpu, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target(&gpu.device, size);
    (renderer, target)
}

fn close_to(got: [u8; 4], want: [u8; 3], tolerance: i32) -> bool {
    (0..3).all(|c| (i32::from(got[c]) - i32::from(want[c])).abs() <= tolerance)
}

#[test]
fn the_sky_is_above_the_horizon_and_the_ground_below() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [320, 200]);
    // Looking level, away from the test cube and the Z axis at the origin:
    // the horizon runs across the middle.
    let level = Camera::looking_at(
        Vec3::new(5000.0, -1000.0, 100.0),
        Vec3::new(5000.0, 0.0, 100.0),
    );
    let shot = render(&gpu, &renderer, &target, level, NO_GRID);
    let above = shot.pixel(160, 90);
    let below = shot.pixel(160, 110);
    assert!(close_to(above, SKY_HORIZON, 3), "{above:?}");
    assert!(close_to(below, GROUND, 3), "{below:?}");
    let top = shot.pixel(160, 1);
    assert!(
        brightness(top) > brightness(above),
        "the sky lightens upwards"
    );
    let bottom = shot.pixel(160, 198);
    assert!(
        brightness(bottom) < brightness(below),
        "the ground darkens downwards"
    );
    assert_eq!(top[3], 255);
}

#[test]
fn looking_up_shows_the_sky_and_down_shows_the_ground() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [320, 200]);
    let up = Camera::looking_at(
        Vec3::new(3000.0, 3000.0, 0.0),
        Vec3::new(3000.0, 3000.01, 100.0),
    );
    let shot = render(&gpu, &renderer, &target, up, NO_GRID);
    assert!(
        close_to(shot.pixel(160, 100), SKY_TOP, 3),
        "{:?}",
        shot.pixel(160, 100)
    );
    let down = Camera::looking_at(
        Vec3::new(3000.0, 3000.0, 500.0),
        Vec3::new(3000.0, 3000.01, 0.0),
    );
    let shot = render(&gpu, &renderer, &target, down, NO_GRID);
    let middle = shot.pixel(160, 100);
    assert!(brightness(middle) < i32::from(GROUND[0]) * 3, "{middle:?}");
    assert!(
        close_to(middle, [middle[0]; 3], 2),
        "neutral grey: {middle:?}"
    );
}

#[test]
fn the_cube_is_shaded_like_a_studio_light() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [640, 400]);
    let shot = render(
        &gpu,
        &renderer,
        &target,
        Camera::default(),
        tools::camera::DEFAULT_TARGET,
    );
    let h = TEST_CUBE_SIZE / 2.0;
    // Off-centre: the green Z axis comes out of the middle of the top.
    let top = shot.at(Vec3::new(40.0, -40.0, TEST_CUBE_SIZE));
    let front = shot.at(Vec3::new(0.0, -h, TEST_CUBE_SIZE / 2.0));
    let right = shot.at(Vec3::new(h, 0.0, TEST_CUBE_SIZE / 2.0));
    let sky = shot.pixel(10, 10);
    // Top lightest, then the front, then the right side, as in the mockup;
    // the top is lighter than the background.
    assert!(brightness(top) > brightness(front), "{top:?} vs {front:?}");
    assert!(
        brightness(front) > brightness(right),
        "{front:?} vs {right:?}"
    );
    assert!(brightness(top) > brightness(sky) + 60);
    // Neutral grey: no colour cast.
    for p in [top, front, right] {
        assert!((i32::from(p[0]) - i32::from(p[2])).abs() < 12, "{p:?}");
    }
}

#[test]
fn the_x_axis_is_red_and_the_y_axis_blue() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [640, 400]);
    // From above, so the axes are easy to hit and the cube is out of the way.
    let camera = Camera::looking_at(
        Vec3::new(-600.0, -600.0, 900.0),
        Vec3::new(-300.0, -300.0, 0.0),
    );
    let shot = render(
        &gpu,
        &renderer,
        &target,
        camera,
        Vec3::new(-300.0, -300.0, 0.0),
    );
    let size = Vec2::new(640.0, 400.0);
    let redness = |p: [u8; 4]| i32::from(p[0]) - i32::from(p[1]);
    let blueness = |p: [u8; 4]| i32::from(p[2]) - i32::from(p[0]).max(i32::from(p[1]));
    // The best match within a couple of pixels of where each axis passes.
    let best = |point: Vec3, score: &dyn Fn([u8; 4]) -> i32| {
        let c = camera.project(point, size).unwrap();
        let mut best = i32::MIN;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let p = shot.pixel((c.x as i32 + dx) as u32, (c.y as i32 + dy) as u32);
                best = best.max(score(p));
            }
        }
        best
    };
    assert!(
        best(Vec3::new(-400.0, 0.0, 0.0), &redness) > 25,
        "X axis not red"
    );
    assert!(
        best(Vec3::new(0.0, -400.0, 0.0), &blueness) > 15,
        "Y axis not blue"
    );
}

#[test]
fn grid_lines_are_lighter_than_the_ground_between_them() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [640, 400]);
    let camera = Camera::looking_at(
        Vec3::new(-300.0, -300.0, 600.0),
        Vec3::new(-300.0, -300.0, 0.0),
    );
    let shot = render(
        &gpu,
        &renderer,
        &target,
        camera,
        Vec3::new(-300.0, -300.0, 0.0),
    );
    // x = -400 is a 1 m line; x = -455, y = -255 is between all lines.
    let on_line = shot.at(Vec3::new(-400.0, -255.0, 0.0));
    let between = shot.at(Vec3::new(-455.0, -255.0, 0.0));
    assert!(
        brightness(on_line) > brightness(between) + 6,
        "{on_line:?} vs {between:?}"
    );
}

#[test]
fn fine_and_half_metre_grid_lines_show_only_when_chosen() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [640, 400]);
    let camera = Camera::looking_at(
        Vec3::new(-300.0, -300.0, 600.0),
        Vec3::new(-300.0, -300.0, 0.0),
    );
    // Looking almost straight down, world X runs up the screen and Y
    // across it, so these points share a screen row (and so the same
    // background shade): y = -210 is a 10 cm line only, y = -255 lies
    // between all lines, y = -200 is a 1 m line.
    let fine_line = Vec3::new(-455.0, -210.0, 0.0);
    let between = Vec3::new(-455.0, -255.0, 0.0);
    let on = render_with(
        &gpu,
        &renderer,
        &target,
        camera,
        Vec3::new(-300.0, -300.0, 0.0),
        Some(10.0),
    );
    assert!(
        brightness(on.at(fine_line)) > brightness(on.at(between)) + 3,
        "{:?} vs {:?}",
        on.at(fine_line),
        on.at(between)
    );
    let off = render_with(
        &gpu,
        &renderer,
        &target,
        camera,
        Vec3::new(-300.0, -300.0, 0.0),
        None,
    );
    assert!(
        (brightness(off.at(fine_line)) - brightness(off.at(between))).abs() <= 2,
        "{:?} vs {:?}",
        off.at(fine_line),
        off.at(between)
    );
    // The 1 m lines are there either way.
    let metre_line = Vec3::new(-455.0, -200.0, 0.0);
    assert!(brightness(off.at(metre_line)) > brightness(off.at(between)) + 6);
    // Half-metre lines: y = -250 is one, y = -210 and y = -225 are not.
    let half = render_with(
        &gpu,
        &renderer,
        &target,
        camera,
        Vec3::new(-300.0, -300.0, 0.0),
        Some(50.0),
    );
    let half_line = Vec3::new(-455.0, -250.0, 0.0);
    let off_line = Vec3::new(-455.0, -225.0, 0.0);
    assert!(
        brightness(half.at(half_line)) > brightness(half.at(off_line)) + 3,
        "{:?} vs {:?}",
        half.at(half_line),
        half.at(off_line)
    );
    assert!(
        (brightness(half.at(fine_line)) - brightness(half.at(off_line))).abs() <= 2,
        "no 10 cm lines in the half-metre grid"
    );
}

#[test]
fn resizing_makes_a_new_target_of_the_right_size() {
    let Some(gpu) = gpu() else { return };
    let (renderer, _) = setup(&gpu, [64, 64]);
    let target = renderer.create_target(&gpu.device, [300, 150]);
    assert_eq!(target.size(), [300, 150]);
    let zero = renderer.create_target(&gpu.device, [0, 0]);
    assert_eq!(zero.size(), [1, 1], "empty sizes become 1×1, never a crash");
    let shot = render(
        &gpu,
        &renderer,
        &target,
        Camera::default(),
        tools::camera::DEFAULT_TARGET,
    );
    assert_eq!(shot.pixels.len(), 300 * 150 * 4);
}

fn pick_request(camera: &Camera, pixel: Vec2, size: [u32; 2]) -> PickRequest {
    PickRequest {
        view: 0,
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        pixel: pixel.to_array(),
        size,
    }
}

#[test]
fn picking_finds_the_surface_under_a_pixel() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, _) = setup(&gpu, [8, 8]);
    let size = [640, 400];
    let camera = Camera::default();
    let h = TEST_CUBE_SIZE / 2.0;
    for surface in [
        Vec3::new(0.0, -h, 100.0),
        Vec3::new(h, 30.0, 150.0),
        Vec3::new(-40.0, -40.0, TEST_CUBE_SIZE),
    ] {
        let pixel = camera
            .project(surface, Vec2::new(640.0, 400.0))
            .expect("in view");
        let result = renderer
            .pick_now(&gpu.device, &gpu.queue, pick_request(&camera, pixel, size))
            .expect("an answer");
        let point = result.point.expect("the cube is there");
        assert!((point - surface).length() < 2.0, "{point} vs {surface}");
        assert_eq!(result.pixel, pixel.to_array());
    }
}

#[test]
fn picking_the_background_finds_nothing() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, _) = setup(&gpu, [8, 8]);
    let camera = Camera::default();
    // The sky in the top-left corner; the grid and axes are not surfaces.
    for pixel in [Vec2::new(10.0, 10.0), Vec2::new(40.0, 390.0)] {
        let result = renderer
            .pick_now(
                &gpu.device,
                &gpu.queue,
                pick_request(&camera, pixel, [640, 400]),
            )
            .expect("an answer");
        assert_eq!(result.point, None, "{pixel}");
    }
}

#[test]
fn picking_never_waits_and_asks_one_question_at_a_time() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, _) = setup(&gpu, [8, 8]);
    let camera = Camera::default();
    let request = pick_request(&camera, Vec2::new(320.0, 200.0), [640, 400]);
    assert!(renderer.request_pick(&gpu.device, &gpu.queue, request));
    assert!(renderer.is_picking());
    assert!(
        !renderer.request_pick(&gpu.device, &gpu.queue, request),
        "busy: the second question is refused"
    );
    let mut answer = None;
    for _ in 0..200 {
        answer = renderer.poll_pick(&gpu.device);
        if answer.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(answer.is_some(), "the answer arrives on a later poll");
    assert!(!renderer.is_picking());
    assert!(
        renderer.request_pick(&gpu.device, &gpu.queue, request),
        "free again"
    );
}

#[test]
fn a_broken_pick_request_is_refused() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, _) = setup(&gpu, [8, 8]);
    let camera = Camera::default();
    let mut request = pick_request(&camera, Vec2::new(f32::NAN, 1.0), [640, 400]);
    assert!(!renderer.request_pick(&gpu.device, &gpu.queue, request));
    request.pixel = [1.0, 1.0];
    request.size = [0, 0];
    assert!(
        renderer
            .pick_now(&gpu.device, &gpu.queue, request)
            .is_none()
    );
}

/// Renders a flat front view (looking along +Y) of the test cube, with
/// the grid standing upright in the X–Z plane.
fn render_front(gpu: &Gpu, renderer: &Renderer, target: &ViewportTarget) -> Shot {
    let view = tools::Navigator::for_view(tools::ViewKind::Front);
    let camera = *view.camera();
    let size = target.size();
    let params = FrameParams {
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        camera_position: camera.position,
        focus: view.pivot(),
        sky_top: srgb(SKY_TOP),
        sky_horizon: srgb(SKY_HORIZON),
        ground: srgb(GROUND),
        fine_spacing: None,
        flat_height: camera.ortho_height,
        grid_plane: [Vec3::X, Vec3::Z],
        look: render::FrameLook::default(),
    };
    renderer.draw(gpu, target, params);
    let pixels = read_pixels(&gpu.device, &gpu.queue, target).unwrap();
    Shot {
        pixels,
        size,
        camera,
    }
}

#[test]
fn a_flat_view_has_a_plain_backdrop_and_an_upright_grid() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [640, 400]);
    let shot = render_front(&gpu, &renderer, &target);
    // x = 300 is a 1 m line standing up beside the cube; x = 350 is between.
    let on_line = shot.at(Vec3::new(300.0, 0.0, 250.0));
    let between = shot.at(Vec3::new(350.0, 0.0, 250.0));
    assert!(
        brightness(on_line) > brightness(between) + 6,
        "{on_line:?} vs {between:?}"
    );
    // The same backdrop top and bottom: no horizon in a flat view.
    let (top, bottom) = (shot.pixel(5, 3), shot.pixel(5, 396));
    assert!(
        (brightness(top) - brightness(bottom)).abs() <= 3,
        "{top:?} vs {bottom:?}"
    );
    // The cube's front face is there, flat on, lit and neutral.
    let face = shot.at(Vec3::new(0.0, -100.0, 100.0));
    assert!(brightness(face) > brightness(between) + 150, "{face:?}");
}

#[test]
fn picking_works_in_a_flat_view() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, _) = setup(&gpu, [8, 8]);
    let view = tools::Navigator::for_view(tools::ViewKind::Top);
    let camera = *view.camera();
    let top_of_cube = Vec3::new(30.0, -20.0, TEST_CUBE_SIZE);
    let pixel = camera
        .project(top_of_cube, Vec2::new(640.0, 400.0))
        .unwrap();
    let result = renderer
        .pick_now(
            &gpu.device,
            &gpu.queue,
            pick_request(&camera, pixel, [640, 400]),
        )
        .unwrap();
    let point = result.point.expect("the cube's top");
    assert!((point - top_of_cube).length() < 2.0, "{point}");
}

#[test]
fn without_a_shape_only_the_backdrop_is_drawn_and_nothing_is_picked() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let camera = Camera::default();
    let centre = Vec3::new(0.0, 0.0, TEST_CUBE_SIZE / 2.0);
    let middle = camera
        .project(centre, Vec2::new(320.0, 200.0))
        .expect("in view");
    let with_cube = render(&gpu, &renderer, &target, camera, Vec3::ZERO);
    renderer.remove_test_cube(&gpu);
    let without = render(&gpu, &renderer, &target, camera, Vec3::ZERO);
    assert!(
        brightness(with_cube.at(centre)) > brightness(without.at(centre)) + 60,
        "the light grey cube is gone"
    );
    let result = renderer
        .pick_now(
            &gpu.device,
            &gpu.queue,
            pick_request(&camera, middle, [320, 200]),
        )
        .expect("an answer");
    assert_eq!(result.point, None, "nothing to pick");
}

/// Whether a pixel is clearly the overlay's pure red.
fn is_red(p: [u8; 4]) -> bool {
    p[0] > 180 && p[1] < 80 && p[2] < 80
}

#[test]
fn the_overlay_draws_points_thick_lines_and_tints_hidden_behind_surfaces() {
    use render::Overlay;
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [640, 400]);
    let camera = Camera::default();
    let h = TEST_CUBE_SIZE / 2.0;
    let red = [1.0, 0.0, 0.0, 1.0];
    let near_corner = Vec3::new(h, -h, TEST_CUBE_SIZE);
    let far_corner = Vec3::new(-h, h, 0.0);
    let mut overlay = Overlay::default();
    overlay.point(near_corner, 10.0, red);
    overlay.point(far_corner, 10.0, red);
    renderer.set_overlay(&gpu.device, &overlay);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(
        is_red(shot.at(near_corner)),
        "the near corner's point shows"
    );
    // Points are round: red beside the middle, but not in the corners
    // of the square they are drawn in.
    let p = camera
        .project(near_corner, Vec2::new(640.0, 400.0))
        .unwrap();
    let (x, y) = (p.x as u32, p.y as u32);
    assert!(is_red(shot.pixel(x + 3, y)), "the dot is 10 pixels across");
    assert!(
        !is_red(shot.pixel(x + 4, y + 4)) && !is_red(shot.pixel(x - 4, y - 4)),
        "round: the square's corners are cut away"
    );
    assert!(
        !is_red(shot.at(far_corner)),
        "the far corner's is hidden by the cube"
    );

    // A thick line along the front-top edge: red a few pixels to the side.
    let a = Vec3::new(-h, -h, TEST_CUBE_SIZE);
    let b = Vec3::new(h, -h, TEST_CUBE_SIZE);
    let mut overlay = Overlay::default();
    overlay.line(a, b, 6.0, red);
    renderer.set_overlay(&gpu.device, &overlay);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    let size = Vec2::new(640.0, 400.0);
    let middle = camera.project(a.lerp(b, 0.5), size).unwrap();
    assert!(is_red(shot.pixel(middle.x as u32, middle.y as u32)));
    assert!(
        is_red(shot.pixel(middle.x as u32, middle.y as u32 + 2)),
        "thick"
    );
    assert!(
        !is_red(shot.pixel(middle.x as u32, middle.y as u32 + 12)),
        "not too thick"
    );

    // A see-through tint over the front face.
    let mut overlay = Overlay::default();
    overlay.triangle(
        [
            Vec3::new(-h, -h, 0.0),
            Vec3::new(h, -h, 0.0),
            Vec3::new(h, -h, TEST_CUBE_SIZE),
        ],
        [1.0, 0.0, 0.0, 0.5],
    );
    renderer.set_overlay(&gpu.device, &overlay);
    let before = shot.at(Vec3::new(h * 0.6, -h, TEST_CUBE_SIZE * 0.2));
    let tinted = render(&gpu, &renderer, &target, camera, NO_GRID).at(Vec3::new(
        h * 0.6,
        -h,
        TEST_CUBE_SIZE * 0.2,
    ));
    assert!(
        i32::from(tinted[0]) > i32::from(before[0]) + 20,
        "{before:?} -> {tinted:?}"
    );
    assert!(tinted[1] < before[1]);

    // An empty overlay draws nothing.
    renderer.set_overlay(&gpu.device, &Overlay::default());
    let clean = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(!is_red(clean.at(near_corner)));
}

#[test]
fn lines_on_top_show_through_surfaces() {
    // Decision 0158: a deformer's axis runs through its shape, so it is
    // drawn over everything, where an ordinary overlay line is hidden.
    use render::Overlay;
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [640, 400]);
    let camera = Camera::default();
    let h = TEST_CUBE_SIZE / 2.0;
    let red = [1.0, 0.0, 0.0, 1.0];
    // Up through the middle of the cube, hidden inside it.
    let (a, b) = (Vec3::ZERO, Vec3::Z * TEST_CUBE_SIZE);
    let middle = Vec3::new(0.0, 0.0, h);
    let mut overlay = Overlay::default();
    overlay.line(a, b, 6.0, red);
    renderer.set_overlay(&gpu.device, &overlay);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(!is_red(shot.at(middle)), "an ordinary line is hidden");
    let mut overlay = Overlay::default();
    overlay.line_on_top(a, b, 6.0, red);
    assert!(!overlay.is_empty());
    renderer.set_overlay(&gpu.device, &overlay);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(is_red(shot.at(middle)), "a line on top shows through");
}

// ---------------------------------------------------------- object meshes ---

/// The cube as an object mesh, the renderer's own test cube removed.
fn with_object_cube(gpu: &Gpu, renderer: &mut Renderer) -> render::MeshGeometry {
    renderer.remove_test_cube(gpu);
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let geometry = render::MeshGeometry::new(&cube);
    renderer.set_mesh(&gpu.device, 7, &geometry);
    geometry
}

fn place(model: glam::Mat4) -> render::MeshDraw {
    render::MeshDraw {
        full_detail: false,
        key: 7,
        model,
        edge_color: [1.0, 0.0, 0.0, 1.0],
        edges: true,
        faces: true,
        points: None,
        faintest: 0.0,
        palette: [0; render::PALETTE_SIZE],
        surface: render::SurfaceDraw::Plain,
        outline: None,
        selected: false,
    }
}

#[test]
fn object_meshes_are_drawn_and_picked_where_they_are_placed() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let size = Vec2::new(320.0, 200.0);
    // Not placed yet: not drawn.
    let empty = render(&gpu, &renderer, &target, camera, NO_GRID);
    let middle = Vec3::new(0.0, 0.0, 50.0);
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(
        brightness(shot.at(middle)) > brightness(empty.at(middle)) + 60,
        "the grey cube shows"
    );
    let pixel = camera.project(middle, size).unwrap();
    let picked = renderer
        .pick_now(
            &gpu.device,
            &gpu.queue,
            pick_request(&camera, pixel, [320, 200]),
        )
        .and_then(|r| r.point)
        .expect("the cube is picked");
    assert!(picked.y < -45.0, "on its front face: {picked}");
    // Placed a metre to the right, it is drawn there instead.
    let moved = glam::Mat4::from_translation(Vec3::X * 150.0);
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(moved)]);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(brightness(shot.at(middle)) < brightness(empty.at(middle)) + 20);
    assert!(brightness(shot.at(middle + Vec3::X * 150.0)) > brightness(empty.at(middle)) + 60);
    // Forgotten, it isn't drawn.
    renderer.keep_meshes(&[]);
    assert_eq!(renderer.mesh_count(), 0);
    let gone = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(brightness(gone.at(middle + Vec3::X * 150.0)) < brightness(empty.at(middle)) + 20);
}

#[test]
fn an_outline_only_mesh_shows_no_faces_and_is_not_picked() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let size = Vec2::new(320.0, 200.0);
    let empty = render(&gpu, &renderer, &target, camera, NO_GRID);
    let outline = render::MeshDraw {
        faces: false,
        ..place(glam::Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[outline]);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    // The middle of the front face stays the background: no surface.
    let middle = Vec3::new(0.0, -50.0, 50.0);
    assert!(brightness(shot.at(middle)).abs_diff(brightness(empty.at(middle))) < 20);
    // Its edges still show (the red outline at a front corner's edge).
    let edge = Vec3::new(0.0, -50.0, 100.0);
    assert!(shot.at(edge) != empty.at(edge), "the outline is drawn");
    let pixel = camera.project(middle, size).unwrap();
    let picked = renderer
        .pick_now(
            &gpu.device,
            &gpu.queue,
            pick_request(&camera, pixel, [320, 200]),
        )
        .and_then(|r| r.point);
    assert!(picked.is_none(), "nothing to pick: {picked:?}");
}

#[test]
fn moved_points_are_updated_in_place_and_mirrors_shade_the_right_way() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let mut geometry = with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    let plain = render(&gpu, &renderer, &target, camera, NO_GRID);
    // Pull the top up by a metre: only the moved vertices are uploaded.
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let mut taller = cube.clone();
    let top: Vec<mesh::VertexId> = cube
        .vertices()
        .filter(|(_, p)| p.z > 50.0)
        .map(|(v, _)| v)
        .collect();
    for v in &top {
        let p = taller.position(*v).unwrap();
        taller.set_position(*v, p + Vec3::Z * 100.0);
    }
    let update = geometry.moved(&taller, &taller.moved_since(&cube).unwrap());
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
    let high = Vec3::new(0.0, -50.0, 150.0);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(
        brightness(shot.at(high)) > brightness(plain.at(high)) + 60,
        "the cube is taller now"
    );
    // A mirrored placement looks the same as the plain one: the faces'
    // light doesn't turn inside out.
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[place(glam::Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)))],
    );
    let mirrored = render(&gpu, &renderer, &target, camera, NO_GRID);
    let front = Vec3::new(0.0, -50.0, 50.0);
    let difference = (brightness(mirrored.at(front)) - brightness(shot.at(front))).abs();
    assert!(difference < 30, "{difference}");
}

#[test]
fn an_object_can_show_every_point() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [640, 400]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let corner = Vec3::new(50.0, -50.0, 100.0);
    let mut draw = place(glam::Mat4::IDENTITY);
    draw.edge_color = [0.2, 0.2, 0.2, 0.0];
    renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
    let without = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(!is_red(without.at(corner)));
    draw.points = Some(([1.0, 0.0, 0.0, 1.0], 10.0));
    renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
    let with = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(is_red(with.at(corner)), "{:?}", with.at(corner));
}

#[test]
fn without_faces_every_edge_shows_through_the_shape() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [640, 400]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    let size = Vec2::new(640.0, 400.0);
    let red_pixels = |shot: &Shot| {
        shot.pixels
            .chunks(4)
            .filter(|p| is_red([p[0], p[1], p[2], p[3]]))
            .count()
    };
    assert!(renderer.shows_faces());
    let shaded = render(&gpu, &renderer, &target, camera, NO_GRID);
    let middle = Vec3::new(0.0, -50.0, 50.0);
    renderer.set_show_faces(false);
    let wire = render(&gpu, &renderer, &target, camera, NO_GRID);
    // The edges behind the cube show too: about half as many more.
    assert!(
        red_pixels(&wire) > red_pixels(&shaded) * 5 / 4,
        "{} vs {}",
        red_pixels(&wire),
        red_pixels(&shaded)
    );
    assert!(
        brightness(wire.at(middle)) < brightness(shaded.at(middle)) - 40,
        "no grey surface: the backdrop shows through"
    );
    // Picking still finds the shape.
    let pixel = camera.project(middle, size).unwrap();
    let picked = renderer
        .pick_now(
            &gpu.device,
            &gpu.queue,
            pick_request(&camera, pixel, [640, 400]),
        )
        .and_then(|r| r.point);
    assert!(picked.is_some());
}

#[test]
fn cavity_brightens_an_outer_edge_and_leaves_the_backdrop() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [640, 400]);
    with_object_cube(&gpu, &mut renderer);
    let mut draw = place(glam::Mat4::IDENTITY);
    // No edge lines, so only the shading shows.
    draw.edges = false;
    renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
    let camera = Camera::default();
    let size = Vec2::new(640.0, 400.0);
    let plain = render(&gpu, &renderer, &target, camera, NO_GRID);
    renderer.set_show_cavity(true);
    let cavity = render(&gpu, &renderer, &target, camera, NO_GRID);
    // Along the front-top edge (an outer corner: a ridge), the pixels just
    // around it are brighter.
    let edge = camera.project(Vec3::new(0.0, -50.0, 100.0), size).unwrap();
    let lift = |dy: i32| {
        let (x, y) = (edge.x as u32, (edge.y as i32 + dy) as u32);
        brightness(cavity.pixel(x, y)) - brightness(plain.pixel(x, y))
    };
    let most = (-3..=3).map(lift).max().unwrap();
    assert!(most > 20, "the ridge is lit: {most}");
    // The middle of the front face is flat: unchanged.
    let middle = Vec3::new(0.0, -50.0, 50.0);
    let flat = (brightness(cavity.at(middle)) - brightness(plain.at(middle))).abs();
    assert!(flat < 4, "{flat}");
    // The backdrop is untouched.
    let sky = (brightness(cavity.pixel(5, 5)) - brightness(plain.pixel(5, 5))).abs();
    assert_eq!(sky, 0);
    // Without faces (Wireframe) there's nothing to shade.
    renderer.set_show_faces(false);
    let wire = render(&gpu, &renderer, &target, camera, NO_GRID);
    renderer.set_show_cavity(false);
    let wire_plain = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert_eq!(wire.pixels, wire_plain.pixels);
}

#[test]
fn the_checker_and_stretch_views_colour_the_surface_by_its_uvs() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let geometry = with_object_cube(&gpu, &mut renderer);
    assert!(geometry.uv_density > 0.0, "the cube has UVs");
    let camera = Camera::default();
    let draw = |surface| render::MeshDraw {
        surface,
        ..place(glam::Mat4::IDENTITY)
    };
    // The front face, at two spots a quarter of the cube apart.
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let b = Vec3::new(0.0, -50.0, 40.0);
    renderer.set_draws(&gpu.device, &gpu.queue, &[draw(render::SurfaceDraw::Plain)]);
    let plain = render(&gpu, &renderer, &target, camera, NO_GRID);
    let shade = brightness;
    assert!(
        (shade(plain.at(a)) - shade(plain.at(b))).abs() < 25,
        "an even grey"
    );
    // A checker of 16 squares across: neighbouring squares differ.
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[draw(render::SurfaceDraw::Checker { squares: 16.0 })],
    );
    let checker = render(&gpu, &renderer, &target, camera, NO_GRID);
    let spots: Vec<i32> = (0..8)
        .map(|i| shade(checker.at(Vec3::new(-40.0 + i as f32 * 10.0, -50.0, 40.0))))
        .collect();
    let (low, high) = (spots.iter().min().unwrap(), spots.iter().max().unwrap());
    assert!(high - low > 40, "light and dark squares: {spots:?}");
    // The stretch view: the cube's UVs are even and at its own density:
    // green.
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[draw(render::SurfaceDraw::Stretch {
            density: geometry.uv_density,
            part: 0,
        })],
    );
    let even = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(even[1] > even[0] + 20, "green: {even:?}");
    // Compared with four times the density, it is far off: red.
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[draw(render::SurfaceDraw::Stretch {
            density: geometry.uv_density * 4.0,
            part: 0,
        })],
    );
    let off = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(off[0] > off[1] + 20, "red: {off:?}");
    // Its parts apart (decision 0244): the size is off, the angles even.
    for (part, red) in [(1, false), (2, true)] {
        renderer.set_draws(
            &gpu.device,
            &gpu.queue,
            &[draw(render::SurfaceDraw::Stretch {
                density: geometry.uv_density * 4.0,
                part,
            })],
        );
        let c = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
        assert_eq!(c[0] > c[1] + 20, red, "part {part}: {c:?}");
    }
    // The numbered checker (decision 0107): the image given, here one
    // plain blue, laid on by the UVs.
    let blue: Vec<u8> = (0..64 * 64).flat_map(|_| [20u8, 60, 230, 255]).collect();
    renderer.set_grid_image(&gpu.device, &gpu.queue, 64, &blue);
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[draw(render::SurfaceDraw::NumberedChecker { hue: 0.0 })],
    );
    let image = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(
        image[2] > image[0] + 40 && image[2] > image[1] + 20,
        "blue: {image:?}"
    );
    // An object's own hue (decision 0243): a third of the way round, the
    // blue comes out red-ish; the brightness stays about the same.
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[draw(render::SurfaceDraw::NumberedChecker {
            hue: 1.0 / 3.0,
        })],
    );
    let turned = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(turned[0] > turned[2] + 40, "turned: {turned:?}");
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[draw(render::SurfaceDraw::NumberedChecker { hue: 0.0 })],
    );
    // A new image is used at once, with the draws already given.
    let green: Vec<u8> = (0..64 * 64).flat_map(|_| [30u8, 220, 40, 255]).collect();
    renderer.set_grid_image(&gpu.device, &gpu.queue, 64, &green);
    let image = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(
        image[1] > image[0] + 40 && image[1] > image[2] + 40,
        "green: {image:?}"
    );
    // A wrongly sized image is ignored.
    renderer.set_grid_image(&gpu.device, &gpu.queue, 64, &green[..100]);
}

#[test]
fn painted_surfaces_show_each_slots_texture_over_its_colour() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let painted = |key: u64| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = key;
        render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview: render::PaintPreview::Lit,
                light: 0.0,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        }
    };
    // No texture for its slot: its own grey, as Plain.
    renderer.set_draws(&gpu.device, &gpu.queue, &[painted(0)]);
    let bare = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(
        (bare[0] as i32 - bare[2] as i32).abs() < 20,
        "grey: {bare:?}"
    );
    // A red texture for slot 0.
    let red: Vec<u8> = (0..64 * 64).flat_map(|_| [230u8, 30, 20, 255]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &red);
    renderer.set_draws(&gpu.device, &gpu.queue, &[painted(7)]);
    let shown = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(shown[0] > shown[1] + 60, "red: {shown:?}");
    // Painted over with green: only the area given is written, here all.
    let green: Vec<u8> = (0..64 * 64).flat_map(|_| [30u8, 220, 40, 255]).collect();
    renderer.update_paint_texture(&gpu.queue, 7, 0, 0, 64, 64, &green);
    let shown = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(shown[1] > shown[0] + 60, "green: {shown:?}");
    // The picture is a finished one (decision 0334): its alpha only says
    // what counts in the smaller copies.
    let counts_for_nothing: Vec<u8> = (0..64 * 64).flat_map(|_| [30u8, 220, 40, 0]).collect();
    renderer.update_paint_texture(&gpu.queue, 7, 0, 0, 64, 64, &counts_for_nothing);
    let same = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert_eq!(same, shown);
    // Areas that don't fit are ignored, and keys forgotten.
    renderer.update_paint_texture(&gpu.queue, 7, 60, 60, 10, 10, &green[..400]);
    assert_eq!(renderer.paint_texture_keys(), vec![7]);
    renderer.remove_paint_texture(7);
    assert!(renderer.paint_texture_keys().is_empty());
    // A buffer grown for more draws keeps painted slots drawable.
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &red);
    let many: Vec<_> = (0..40).map(|_| painted(7)).collect();
    renderer.set_draws(&gpu.device, &gpu.queue, &many);
    let shown = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(shown[0] > shown[1] + 60, "red again: {shown:?}");
}

#[test]
fn nothing_round_the_uv_pieces_shows_from_near_or_far() {
    // The painter's review (R3, B20, B21): the empty texels round the UV
    // pieces showed along every seam, and more from further away, up to
    // 117 levels off on 28% of the cube's pixels.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [640, 400]);
    with_object_cube(&gpu, &mut renderer);
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let uvs = mesh::uvs::Uvs::of(&cube).unwrap();
    let (starts, _) = cube.face_layout();
    for size in [512u32, 2048] {
        let mut cover = paint::Coverage::new(size);
        for (face, list) in cube.faces() {
            let start = starts[face.get() as usize] as usize;
            mesh::face_triangles(&cube, list, |t| cover.add(t.map(|i| uvs.at(start + i))));
        }
        // Orange on every piece and nothing round them, over blue; and
        // orange everywhere.
        let mut image = paint::Image::new(size).unwrap();
        for y in 0..size {
            for x in 0..size {
                if cover.at(i64::from(x), i64::from(y)) {
                    image.set_pixel(x, y, [230, 110, 20, 255]);
                }
            }
        }
        let base = paint::laid::Base::of([0.1, 0.2, 0.9]);
        let paint = paint::laid::Paint::Colour(&image, &base);
        let laid = paint::Laid::of(paint, Some(&std::sync::Arc::new(cover))).unwrap();
        let pieces = laid.image().to_rgba();
        let all = [230u8, 110, 20, 255].repeat((size * size) as usize);
        for preview in [
            render::PaintPreview::Unlit,
            render::PaintPreview::Lit,
            render::PaintPreview::Squint,
        ] {
            let mut textures = [0u64; render::PALETTE_SIZE];
            textures[0] = 7;
            let draw = render::MeshDraw {
                edges: false,
                surface: render::SurfaceDraw::Painted {
                    textures,
                    preview,
                    light: 0.0,
                    bump: 0.0,
                    glow: 1.0,
                    environment: 0,
                    exposure: 0.0,
                    cut_out: false,
                },
                ..place(glam::Mat4::IDENTITY)
            };
            for away in [150.0f32, 250.0, 600.0, 1500.0, 6000.0] {
                let eye = Vec3::new(0.6, -0.7, 0.4) * away + Vec3::Z * 50.0;
                let camera = Camera::looking_at(eye, Vec3::Z * 50.0);
                let mut shot = |rgba: &[u8]| {
                    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, size, rgba);
                    renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
                    render(&gpu, &renderer, &target, camera, NO_GRID)
                };
                let (a, b) = (shot(&pieces), shot(&all));
                let worst = (0..640 * 400u32)
                    .map(|i| {
                        let (p, q) = (a.pixel(i % 640, i / 640), b.pixel(i % 640, i / 640));
                        (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap()
                    })
                    .max();
                assert_eq!(worst, Some(0), "{preview:?}, {size} texels, from {away} cm");
            }
        }
    }
}

#[test]
fn a_painted_surfaces_light_turns_in_lit_and_toon() {
    // The Material preview turns its light in Lit and Toon (decision
    // 0291): turned half way round, a side the key light lit is in shade.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    // On the side facing the camera, which the key light (front, above,
    // left) reaches.
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let white: Vec<u8> = (0..64 * 64).flat_map(|_| [200u8, 200, 200, 255]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &white);
    let painted = |preview: render::PaintPreview, light: f32| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 7;
        render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview,
                light,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        }
    };
    let pi = std::f32::consts::PI;
    for (preview, by) in [
        (render::PaintPreview::Lit, 8),
        (render::PaintPreview::Toon, 40),
        (render::PaintPreview::Realistic, 8),
    ] {
        renderer.set_draws(&gpu.device, &gpu.queue, &[painted(preview, 0.0)]);
        let lit = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
        renderer.set_draws(&gpu.device, &gpu.queue, &[painted(preview, pi)]);
        let turned = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
        assert!(
            i32::from(lit[0]) > i32::from(turned[0]) + by,
            "{preview:?}: {lit:?} then {turned:?}"
        );
    }
    // Unlit has no light: the same either way.
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[painted(render::PaintPreview::Unlit, 0.0)],
    );
    let plain = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[painted(render::PaintPreview::Unlit, pi)],
    );
    assert_eq!(
        render(&gpu, &renderer, &target, camera, NO_GRID).at(a),
        plain
    );
}

#[test]
fn an_alpha_card_is_cut_away_where_its_texture_is_see_through() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let card = |cut_out: bool, selected: bool| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 9;
        render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview: render::PaintPreview::Unlit,
                light: 0.0,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out,
            },
            selected,
            ..place(glam::Mat4::IDENTITY)
        }
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[]);
    let behind = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    // A see-through red texture (alpha under a half).
    let faint: Vec<u8> = (0..64 * 64).flat_map(|_| [230u8, 30, 20, 80]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 9, 64, &faint);
    // Not cut out: the cube shows (its grey, a little red over it).
    renderer.set_draws(&gpu.device, &gpu.queue, &[card(false, false)]);
    let kept = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert_ne!(kept, behind, "the cube is drawn");
    // Cut out: what is behind it shows, selected or not.
    for selected in [false, true] {
        renderer.set_draws(&gpu.device, &gpu.queue, &[card(true, selected)]);
        let cut = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
        for (c, b) in cut.iter().zip(behind) {
            assert!((*c as i32 - b as i32).abs() <= 2, "{cut:?} {behind:?}");
        }
    }
    // A solid texture is never cut away.
    let solid: Vec<u8> = (0..64 * 64).flat_map(|_| [230u8, 30, 20, 255]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 9, 64, &solid);
    renderer.set_draws(&gpu.device, &gpu.queue, &[card(true, false)]);
    let shown = render(&gpu, &renderer, &target, camera, NO_GRID).at(a);
    assert!(shown[0] > shown[1] + 60, "red: {shown:?}");
}

#[test]
fn an_outline_rims_the_object_without_covering_it() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    renderer.set_outline(&gpu.device, 7, &render::OutlineGeometry::of(&cube));
    assert_eq!(renderer.outline_keys(), vec![7]);
    let green = [0.0, 1.0, 0.0, 1.0];
    let plain = render::MeshDraw {
        edges: false,
        ..place(glam::Mat4::IDENTITY)
    };
    let outlined = render::MeshDraw {
        outline: Some((green, 15.0)),
        ..plain
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[plain]);
    let before = render(&gpu, &renderer, &target, camera, NO_GRID);
    renderer.set_draws(&gpu.device, &gpu.queue, &[outlined]);
    let after = render(&gpu, &renderer, &target, camera, NO_GRID);
    // The front face is untouched; just outside its left edge, green.
    let middle = Vec3::new(0.0, -50.0, 50.0);
    assert_eq!(after.at(middle), before.at(middle));
    let beside = Vec3::new(-57.0, -50.0, 50.0);
    let rim = after.at(beside);
    assert!(rim[1] > 200 && rim[0] < 60, "green rim: {rim:?}");
    // A mirrored placement draws its rim too.
    let mirrored = render::MeshDraw {
        model: glam::Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
        ..outlined
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[mirrored]);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert_eq!(shot.at(middle), before.at(middle));
    assert!(shot.at(beside)[1] > 200);
    // No shell, or an empty one: nothing drawn, nothing breaks.
    renderer.set_outline(&gpu.device, 7, &render::OutlineGeometry::default());
    assert!(renderer.outline_keys().is_empty());
    renderer.set_draws(&gpu.device, &gpu.queue, &[outlined]);
    let none = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert_eq!(none.at(beside), before.at(beside));
}

#[test]
fn paint_previews_light_and_show_the_painting_their_own_way() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let show = |renderer: &mut Renderer, preview| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 7;
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview,
                light: 0.0,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        render(&gpu, renderer, &target, camera, NO_GRID).at(a)
    };
    let red: Vec<u8> = (0..64 * 64).flat_map(|_| [230u8, 30, 20, 255]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &red);
    // Unlit: the painted colour itself.
    let unlit = show(&mut renderer, render::PaintPreview::Unlit);
    assert!(
        (unlit[0] as i32 - 230).abs() < 6 && (unlit[1] as i32 - 30).abs() < 6,
        "{unlit:?}"
    );
    let lit = show(&mut renderer, render::PaintPreview::Lit);
    assert_ne!(lit, unlit, "the studio light changes it");
    // Toon: the front faces the key light, so it is the lit band.
    let toon = show(&mut renderer, render::PaintPreview::Toon);
    assert_eq!(toon, unlit);
    // Godot: lit and tone mapped, still red.
    let godot = show(&mut renderer, render::PaintPreview::Godot);
    assert!(godot[0] > godot[1] + 60 && godot != unlit, "{godot:?}");
    let godot_toon = show(&mut renderer, render::PaintPreview::GodotToon);
    assert!(godot_toon[0] > godot_toon[1] + 60, "{godot_toon:?}");
    // Value check: a grey.
    let values = show(&mut renderer, render::PaintPreview::Values);
    assert!(
        values[0] == values[1] && values[1] == values[2],
        "{values:?}"
    );
    // Squint: a fine red and blue checker blurs into purple.
    let checker: Vec<u8> = (0..64 * 64)
        .flat_map(|i| {
            let (x, y) = (i % 64 / 4, i / 64 / 4);
            if (x + y) % 2 == 0 {
                [230u8, 20, 20, 255]
            } else {
                [20u8, 20, 230, 255]
            }
        })
        .collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &checker);
    let sharp = show(&mut renderer, render::PaintPreview::Unlit);
    let blurred = show(&mut renderer, render::PaintPreview::Squint);
    assert!(
        (sharp[0] as i32 - sharp[2] as i32).abs() > 120,
        "red or blue: {sharp:?}"
    );
    assert!(
        (blurred[0] as i32 - blurred[2] as i32).abs() < 60 && blurred[0] > 60,
        "purple: {blurred:?}"
    );
}

#[test]
fn the_realistic_preview_shows_metal_and_glow() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let show = |renderer: &mut Renderer, preview, light| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 7;
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview,
                light,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        render(&gpu, renderer, &target, camera, NO_GRID).at(a)
    };
    let fill = |rgba: [u8; 4]| -> Vec<u8> { (0..64 * 64).flat_map(|_| rgba).collect() };
    let red = fill([200, 40, 30, 255]);
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &red);
    // No channels: the standard roughness (80%), not metal.
    let plain = show(&mut renderer, render::PaintPreview::Realistic, 0.0);
    assert!(plain[0] > plain[1] + 40, "red: {plain:?}");
    // Turning the sun away from the front darkens it.
    let turned = show(&mut renderer, render::PaintPreview::Realistic, 3.0);
    assert!(turned[0] + 10 < plain[0], "{turned:?} vs {plain:?}");
    let rough = show(&mut renderer, render::PaintPreview::Roughness, 0.0);
    // 0.8 as a grey, written out as sRGB.
    assert!((i32::from(rough[0]) - 231).abs() < 8, "{rough:?}");
    // Smooth metal: coloured reflection, a different look.
    let metal = fill([20, 255, 0, 255]);
    renderer.set_paint_map(
        &gpu.device,
        &gpu.queue,
        7,
        render::PaintMap::Surface,
        64,
        &metal,
    );
    let shiny = show(&mut renderer, render::PaintPreview::Realistic, 0.0);
    assert_ne!(shiny, plain);
    let metal_only = show(&mut renderer, render::PaintPreview::Metal, 0.0);
    assert!(metal_only[0] > 240, "{metal_only:?}");
    // A green glow brightens green.
    let glow = fill([0, 255, 0, 255]);
    renderer.set_paint_map(
        &gpu.device,
        &gpu.queue,
        7,
        render::PaintMap::Glow,
        64,
        &glow,
    );
    let glowing = show(&mut renderer, render::PaintPreview::Realistic, 0.0);
    assert!(glowing[1] > shiny[1] + 40, "{glowing:?} vs {shiny:?}");
    // Taken away: back to the plain look.
    renderer.remove_paint_map(&gpu.device, 7, render::PaintMap::Surface);
    renderer.remove_paint_map(&gpu.device, 7, render::PaintMap::Glow);
    assert_eq!(
        show(&mut renderer, render::PaintPreview::Realistic, 0.0),
        plain
    );
    assert!(renderer.paint_map_keys(render::PaintMap::Glow).is_empty());
}

#[test]
fn height_and_glow_each_show_on_their_own() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let a = Vec3::new(-25.0, -50.0, 40.0);
    let show = |renderer: &mut Renderer, preview| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 7;
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview,
                light: 0.0,
                bump: 0.0,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        render(&gpu, renderer, &target, camera, NO_GRID).at(a)
    };
    let fill = |rgba: [u8; 4]| -> Vec<u8> { (0..64 * 64).flat_map(|_| rgba).collect() };
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &fill([200, 40, 30, 255]));
    // No channels yet: flat height is mid-grey, and no glow is black.
    let flat = show(&mut renderer, render::PaintPreview::Height);
    assert!(
        (i32::from(flat[0]) - i32::from(flat[2])).abs() < 4,
        "grey: {flat:?}"
    );
    assert!(flat[0] > 120 && flat[0] < 220, "mid: {flat:?}");
    let dark = show(&mut renderer, render::PaintPreview::Glow);
    assert!(dark[0] < 10 && dark[1] < 10, "{dark:?}");
    // Raised everywhere: lighter; a green glow: green on black.
    renderer.set_paint_map(
        &gpu.device,
        &gpu.queue,
        7,
        render::PaintMap::Surface,
        64,
        &fill([128, 0, 255, 255]),
    );
    let raised = show(&mut renderer, render::PaintPreview::Height);
    assert!(raised[0] > flat[0] + 20, "{raised:?} vs {flat:?}");
    renderer.set_paint_map(
        &gpu.device,
        &gpu.queue,
        7,
        render::PaintMap::Glow,
        64,
        &fill([0, 255, 0, 255]),
    );
    let green = show(&mut renderer, render::PaintPreview::Glow);
    assert!(green[1] > 200 && green[0] < 30, "{green:?}");
}

#[test]
fn painted_height_catches_the_light() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let show = |renderer: &mut Renderer, bump: f32| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 7;
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview: render::PaintPreview::Realistic,
                light: 0.0,
                bump,
                glow: 1.0,
                environment: 0,
                exposure: 0.0,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        render(&gpu, renderer, &target, camera, NO_GRID)
    };
    let grey: Vec<u8> = (0..64 * 64).flat_map(|_| [160u8, 160, 160, 255]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &grey);
    // Height in blue: stripes of raised and sunk across the texture.
    let surface: Vec<u8> = (0..64 * 64)
        .flat_map(|i| {
            let h = if (i % 64 / 4) % 2 == 0 { 255 } else { 0 };
            [204u8, 0, h, 255]
        })
        .collect();
    renderer.set_paint_map(
        &gpu.device,
        &gpu.queue,
        7,
        render::PaintMap::Surface,
        64,
        &surface,
    );
    let flat = show(&mut renderer, 0.0);
    let bumpy = show(&mut renderer, 20.0);
    // Along the front, the flat surface is even; the bumpy one varies.
    let spread = |shot: &Shot| {
        let values: Vec<i32> = (0..40)
            .map(|i| i32::from(shot.at(Vec3::new(-40.0 + i as f32 * 2.0, -50.0, 50.0))[0]))
            .collect();
        values.iter().max().unwrap() - values.iter().min().unwrap()
    };
    assert!(spread(&flat) < 6, "flat: {}", spread(&flat));
    assert!(spread(&bumpy) > 20, "bumpy: {}", spread(&bumpy));
}

#[test]
fn shiny_metal_reflects_its_surroundings_and_exposure_brightens() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let show = |renderer: &mut Renderer, environment: u32, exposure: f32| {
        let mut textures = [0u64; render::PALETTE_SIZE];
        textures[0] = 7;
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Painted {
                textures,
                preview: render::PaintPreview::Realistic,
                light: 0.0,
                bump: 0.0,
                glow: 1.0,
                environment,
                exposure,
                cut_out: false,
            },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        let shot = render(&gpu, renderer, &target, camera, NO_GRID);
        shot.at(Vec3::new(0.0, -50.0, 50.0))
    };
    let grey: Vec<u8> = (0..64 * 64).flat_map(|_| [200u8, 200, 200, 255]).collect();
    renderer.set_paint_texture(&gpu.device, &gpu.queue, 7, 64, &grey);
    // Polished metal: roughness 5%, metal 100%.
    let surface: Vec<u8> = (0..64 * 64).flat_map(|_| [13u8, 255, 128, 255]).collect();
    renderer.set_paint_map(
        &gpu.device,
        &gpu.queue,
        7,
        render::PaintMap::Surface,
        64,
        &surface,
    );
    let studio = show(&mut renderer, 0, 0.0);
    let outdoors = show(&mut renderer, 1, 0.0);
    let sunset = show(&mut renderer, 2, 0.0);
    assert_ne!(studio, outdoors, "metal shows what's round it");
    assert!(sunset[0] > sunset[2], "a sunset reflects warm: {sunset:?}");
    let brighter = show(&mut renderer, 0, 2.0);
    let sum = |c: [u8; 4]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
    assert!(sum(brighter) > sum(studio), "{brighter:?} vs {studio:?}");
}

/// The improved bevel's rounded corners (decision 0141), drawn: a cube
/// with every edge rounded, seen from above one corner. The corner patch
/// is lit like the strips beside it, with no holes or dark folds. With
/// `DUMP_DIR` set, the picture is saved to look at.
#[test]
fn a_cube_with_rounded_corners_is_drawn_without_holes() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [480, 360]);
    renderer.remove_test_cube(&gpu);
    let mut cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let edges = cube.edges().to_vec();
    mesh::bevel::bevel_edges(
        &mut cube,
        &edges,
        mesh::bevel::BevelShape {
            width: 20.0,
            segments: 6,
            ..Default::default()
        },
    );
    renderer.set_mesh(&gpu.device, 7, &render::MeshGeometry::new(&cube));
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[render::MeshDraw {
            edges: false,
            ..place(glam::Mat4::IDENTITY)
        }],
    );
    let corner = Vec3::new(50.0, -50.0, 100.0);
    let camera = Camera::looking_at(Vec3::new(260.0, -300.0, 330.0), Vec3::new(0.0, 0.0, 50.0));
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    // Across the rounded corner, from the top through the corner patch to
    // the sides: every pixel is the shape's, never the backdrop behind.
    let ball = Vec3::new(30.0, -30.0, 80.0);
    for k in 0..=20 {
        let t = k as f32 / 20.0;
        let towards = (corner - ball).normalize() + Vec3::new(t - 0.5, t - 0.5, 0.0) * 0.6;
        let on = ball + towards.normalize() * 19.0;
        let p = shot.at(on);
        assert!(brightness(p) > 3 * 0x50, "{on}: {p:?}");
    }
}

/// A remeshed shape (decision 0142), drawn: a torus rebuilt as even quads,
/// seen from above at an angle. Its surface faces out (lit, never the
/// dark inside), with no holes where the backdrop shows through. With
/// `DUMP_DIR` set, the picture is saved to look at.
#[test]
fn a_remeshed_shape_is_drawn_closed_and_facing_out() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [480, 360]);
    renderer.remove_test_cube(&gpu);
    let torus = mesh::PrimitiveKind::Torus.standard().mesh();
    let remeshed = mesh::remesh::remesh(
        &torus,
        &mesh::remesh::RemeshOptions {
            voxel_size: 4.0,
            smooth: 2,
        },
    )
    .unwrap();
    renderer.set_mesh(&gpu.device, 7, &render::MeshGeometry::new(&remeshed));
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    let bounds = remeshed.bounds().unwrap();
    let centre = bounds.centre();
    let camera = Camera::looking_at(centre + Vec3::new(120.0, -160.0, 180.0), centre);
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    // Round the ring's top, half way between its inner and outer edges:
    // every pixel is the shape's, lit.
    let size = bounds.size();
    let (outer, top) = (size.x / 2.0, bounds.max.z);
    let tube = size.z / 2.0;
    let middle = outer - tube;
    for k in 0..16 {
        let a = k as f32 / 16.0 * std::f32::consts::TAU;
        let on = Vec3::new(
            centre.x + middle * a.cos(),
            centre.y + middle * a.sin(),
            top,
        );
        let p = shot.at(on);
        assert!(brightness(p) > 3 * 0x50, "{on}: {p:?}");
    }
}

#[test]
fn a_selected_object_is_outlined_just_outside_what_it_covers() {
    // Decision 0220: with the Edges switch off, the selection shows as an
    // outline round the object on screen, leaving its surface alone.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    renderer.set_selection_outline([0.0, 1.0, 0.0, 1.0], 6.0);
    let plain = render::MeshDraw {
        edges: false,
        ..place(glam::Mat4::IDENTITY)
    };
    let selected = render::MeshDraw {
        selected: true,
        ..plain
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[plain]);
    let before = render(&gpu, &renderer, &target, camera, NO_GRID);
    renderer.set_draws(&gpu.device, &gpu.queue, &[selected]);
    let after = render(&gpu, &renderer, &target, camera, NO_GRID);
    let middle = Vec3::new(0.0, -50.0, 50.0);
    assert_eq!(
        after.at(middle),
        before.at(middle),
        "the surface is left alone"
    );
    // The cube's left edge on screen, then pixels left of it.
    let size = Vec2::new(320.0, 200.0);
    let edge = camera
        .project(Vec3::new(-50.0, -50.0, 50.0), size)
        .expect("in view");
    let (x, y) = (edge.x.floor() as u32, edge.y as u32);
    let rim = after.pixel(x - 3, y);
    assert!(rim[1] > 150 && rim[0] < 100, "green outline: {rim:?}");
    // Further out, the background as before.
    assert_eq!(after.pixel(x - 14, y), before.pixel(x - 14, y));
    // A width of 0 draws none.
    renderer.set_selection_outline([0.0, 1.0, 0.0, 1.0], 0.0);
    let none = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert_eq!(none.pixel(x - 3, y), before.pixel(x - 3, y));
}

#[test]
fn edges_are_drawn_as_wide_as_asked() {
    // Decision 0221: edges are strips a set number of pixels wide, so a
    // high-density screen can draw them as wide as they look elsewhere.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let edges_only = render::MeshDraw {
        faces: false,
        ..place(glam::Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[edges_only]);
    // The front face's left edge on screen, and a pixel 3 to its left.
    let size = Vec2::new(320.0, 200.0);
    let edge = camera
        .project(Vec3::new(-50.0, -50.0, 50.0), size)
        .expect("in view");
    let (x, y) = (edge.x.round() as u32, edge.y as u32);
    let red = |p: [u8; 4]| p[0] > 150 && p[1] < 100;
    renderer.set_edge_width(1.0);
    let thin = render(&gpu, &renderer, &target, camera, NO_GRID);
    let on_edge = (x - 1..=x + 1).any(|x| red(thin.pixel(x, y)));
    assert!(on_edge, "the edge: {:?}", thin.pixel(x, y));
    assert!(!red(thin.pixel(x - 3, y)), "one pixel wide");
    renderer.set_edge_width(8.0);
    let wide = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(
        red(wide.pixel(x - 3, y)),
        "eight wide: {:?}",
        wide.pixel(x - 3, y)
    );
    // Nonsense is kept in range.
    renderer.set_edge_width(f32::NAN);
    let back = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(!red(back.pixel(x - 3, y)));
}

#[test]
fn the_grid_and_axes_can_be_left_out() {
    // Decision 0223: the Paint page draws no grid unless asked for.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    renderer.set_draws(&gpu.device, &gpu.queue, &[]);
    let camera = Camera::looking_at(Vec3::new(300.0, -600.0, 400.0), Vec3::ZERO);
    let with = render(&gpu, &renderer, &target, camera, Vec3::ZERO);
    renderer.set_show_grid(false);
    let without = render(&gpu, &renderer, &target, camera, Vec3::ZERO);
    let differ = (0..200)
        .flat_map(|y| (0..320).map(move |x| (x, y)))
        .filter(|&(x, y)| with.pixel(x, y) != without.pixel(x, y))
        .count();
    assert!(
        differ > 500,
        "the grid and axes were drawn: {differ} pixels"
    );
    // The origin, where the axes cross, is plain ground without them.
    let origin = without.at(Vec3::ZERO);
    let beside = without.at(Vec3::new(20.0, 20.0, 0.0));
    assert!(close_to(origin, [beside[0], beside[1], beside[2]], 6));
    renderer.set_show_grid(true);
    let back = render(&gpu, &renderer, &target, camera, Vec3::ZERO);
    assert_eq!(back.at(Vec3::ZERO), with.at(Vec3::ZERO));
}

// ---------------------------------------------------------------- looks ---
// The viewport looks (decision 0230).

#[test]
fn without_a_horizon_line_the_backdrop_runs_on_smoothly() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [320, 200]);
    let level = Camera::looking_at(
        Vec3::new(5000.0, -1000.0, 100.0),
        Vec3::new(5000.0, 0.0, 100.0),
    );
    let look = render::FrameLook {
        horizon_line: false,
        ..render::FrameLook::default()
    };
    let shot = render_look(&gpu, &renderer, &target, level, NO_GRID, None, look);
    // Both sides of the horizon are close to its colour: no step.
    let above = shot.pixel(160, 98);
    let below = shot.pixel(160, 102);
    assert!(close_to(above, SKY_HORIZON, 3), "{above:?}");
    assert!(close_to(below, SKY_HORIZON, 4), "{below:?}");
    // And it still darkens towards the bottom.
    assert!(brightness(shot.pixel(160, 198)) < brightness(below));
}

#[test]
fn a_soft_shadow_darkens_the_ground_under_it_even_without_the_grid() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let down = Camera::looking_at(
        Vec3::new(3000.0, 3000.0, 1500.0),
        Vec3::new(3000.0, 3000.01, 0.0),
    );
    let mut look = render::FrameLook::default();
    look.shadows[0] = [3000.0, 3000.0, 300.0, 0.6];
    look.shadow_count = 1;
    renderer.set_show_grid(false);
    let plain = render_with(&gpu, &renderer, &target, down, NO_GRID, None);
    let shaded = render_look(&gpu, &renderer, &target, down, NO_GRID, None, look);
    let middle = (shaded.pixel(160, 100), plain.pixel(160, 100));
    assert!(
        brightness(middle.0) + 20 < brightness(middle.1),
        "darker under it: {middle:?}"
    );
    // Its edge is soft, and far from it the ground is untouched.
    let corner = (shaded.pixel(2, 2), plain.pixel(2, 2));
    assert!(
        (brightness(corner.0) - brightness(corner.1)).abs() <= 3,
        "{corner:?}"
    );
    // A broken shadow is left out rather than drawn.
    look.shadows[0] = [f32::NAN, 0.0, 300.0, 0.6];
    let broken = render_look(&gpu, &renderer, &target, down, NO_GRID, None, look);
    assert!((brightness(broken.pixel(160, 100)) - brightness(middle.1)).abs() <= 3);
}

#[test]
fn the_camera_light_and_shine_brighten_the_cube() {
    let Some(gpu) = gpu() else { return };
    let (renderer, target) = setup(&gpu, [640, 400]);
    let h = TEST_CUBE_SIZE / 2.0;
    let front = Vec3::new(0.0, -h, TEST_CUBE_SIZE / 2.0);
    let classic = render(
        &gpu,
        &renderer,
        &target,
        Camera::default(),
        tools::camera::DEFAULT_TARGET,
    );
    let bright = render_look(
        &gpu,
        &renderer,
        &target,
        Camera::default(),
        tools::camera::DEFAULT_TARGET,
        None,
        render::FrameLook {
            camera_light: 0.6,
            shine: 0.4,
            ..render::FrameLook::default()
        },
    );
    assert!(
        brightness(bright.at(front)) > brightness(classic.at(front)) + 20,
        "{:?} vs {:?}",
        bright.at(front),
        classic.at(front)
    );
}

// ------------------------------------------------- sleeping tabs (0267) ---

#[test]
fn forgetting_the_scene_frees_its_memory_and_drawing_it_again_works() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let empty_scene = renderer.scene_memory();
    with_object_cube(&gpu, &mut renderer);
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    renderer.set_grid_image(&gpu.device, &gpu.queue, 64, &[200; 64 * 64 * 4]);
    let camera = Camera::default();
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let before = render(&gpu, &renderer, &target, camera, NO_GRID);
    let held = renderer.scene_memory();
    assert!(held.gpu > empty_scene.gpu + 64 * 64 * 4, "{held:?}");
    assert!(target.memory_bytes() >= 320 * 200 * 4);
    // Asleep: nothing of the scene is kept, and nothing is drawn.
    renderer.forget_scene(&gpu.device);
    assert_eq!(renderer.mesh_count(), 0);
    assert!(renderer.scene_memory().gpu <= empty_scene.gpu.max(4));
    let asleep = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(brightness(asleep.at(middle)) + 40 < brightness(before.at(middle)));
    // Awake: uploaded again, it is drawn as before.
    with_object_cube(&gpu, &mut renderer);
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    let awake = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(brightness(awake.at(middle)).abs_diff(brightness(before.at(middle))) < 4);
}

/// How long waking a sleeping tab takes on this GPU (decision 0267): the
/// renderer made again (its shaders and pipelines), a heavy shape and a
/// scene of many light ones turned into GPU geometry and uploaded, and
/// the first frame drawn. Not part of the normal run:
/// `REQUIRE_GPU=1 cargo test --release -p render --test gpu tab_wake_check -- --ignored --nocapture`
/// (with `WGPU_BACKEND=gl` under `xvfb-run` on a machine without a GPU).
#[test]
#[ignore = "heavy: run by hand for the sleeping tabs' numbers"]
fn tab_wake_check() {
    use std::time::Instant;
    let Some(gpu) = gpu() else { return };
    let polygons: usize = std::env::var("HEAVY_POLYGONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000_000);
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    println!();
    println!("Sleeping tabs: waking on {:?}", gpu.adapter.get_info().name);
    let start = Instant::now();
    let mut renderer = Renderer::from(ViewportRenderer::new(
        &gpu.device,
        GpuSupport::of(&gpu.adapter),
    ));
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .ok();
    println!(
        "{:<58} {:>8.1}ms",
        "Make a renderer (shaders, pipelines)",
        ms(start)
    );
    let target = renderer.create_target(&gpu.device, [1280, 800]);
    let draw = |renderer: &Renderer| {
        let size = target.size();
        let camera = Camera::default();
        let params = FrameParams {
            view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
            camera_position: camera.position,
            focus: NO_GRID,
            sky_top: srgb(SKY_TOP),
            sky_horizon: srgb(SKY_HORIZON),
            ground: srgb(GROUND),
            fine_spacing: None,
            flat_height: None,
            grid_plane: render::GROUND_PLANE,
            look: render::FrameLook::default(),
        };
        renderer.draw(&gpu, &target, params);
        read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
    };
    draw(&renderer);

    let wait = || {
        gpu.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .ok();
    };
    let row = |what: String, took: f64| println!("{what:<58} {took:>8.1}ms");

    // Many light objects: built on the window's thread when woken.
    let light = mesh::samples::heavy_ball(5_000, 30.0);
    let count = 40u64;
    let start = Instant::now();
    let geometries: Vec<render::MeshGeometry> = (0..count)
        .map(|_| render::MeshGeometry::shaded(&light, mesh::Hardness::ByAngle(30.0)))
        .collect();
    row(
        format!("{count} objects of 5,000 polygons: geometry"),
        ms(start),
    );
    let start = Instant::now();
    let mut draws = Vec::new();
    for (key, geometry) in (0..count).zip(&geometries) {
        renderer.set_mesh(&gpu.device, key, geometry);
        draws.push(render::MeshDraw {
            key,
            ..place(glam::Mat4::from_translation(Vec3::X * key as f32 * 70.0))
        });
    }
    renderer.set_draws(&gpu.device, &gpu.queue, &draws);
    wait();
    row("  upload".to_string(), ms(start));
    let start = Instant::now();
    draw(&renderer);
    row("  first frame".to_string(), ms(start));
    let start = Instant::now();
    draw(&renderer);
    row("  an ordinary frame, for comparison".to_string(), ms(start));
    let light_memory = renderer.scene_memory();
    renderer.forget_scene(&gpu.device);

    // One heavy object: its geometry is worked out in the background.
    let heavy = mesh::samples::heavy_ball(polygons, 100.0);
    let start = Instant::now();
    let geometry = render::MeshGeometry::shaded(&heavy, mesh::Hardness::ByAngle(30.0));
    row(
        format!("One object of {polygons} polygons: geometry (background)"),
        ms(start),
    );
    let start = Instant::now();
    renderer.set_mesh(&gpu.device, 1, &geometry);
    renderer.set_draws(
        &gpu.device,
        &gpu.queue,
        &[render::MeshDraw {
            key: 1,
            ..place(glam::Mat4::IDENTITY)
        }],
    );
    wait();
    row("  upload (window's thread)".to_string(), ms(start));
    let start = Instant::now();
    draw(&renderer);
    row("  first frame".to_string(), ms(start));
    let start = Instant::now();
    draw(&renderer);
    row("  an ordinary frame, for comparison".to_string(), ms(start));
    let heavy_memory = renderer.scene_memory();
    println!(
        "Freed by sleeping: {} MB on the GPU for the light scene, {} MB for the heavy one",
        light_memory.gpu / 1_000_000,
        heavy_memory.gpu / 1_000_000
    );
    println!(
        "Each 1280 x 800 view's images: {} MB",
        target.memory_bytes() / 1_000_000
    );
}

#[test]
fn each_matcap_shows_its_own_material_and_reads_the_forms() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let front = Vec3::new(-25.0, -50.0, 40.0);
    let top = Vec3::new(0.0, 0.0, 100.0);
    let show = |renderer: &mut Renderer, look: u8, at: Vec3| {
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Matcap {
                look,
                masked: false,
            },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        render(&gpu, renderer, &target, camera, NO_GRID).at(at)
    };
    let clay = show(&mut renderer, 0, front);
    let wax = show(&mut renderer, 1, front);
    let stone = show(&mut renderer, 2, front);
    let studio = show(&mut renderer, 3, front);
    let skin = show(&mut renderer, 4, front);
    // Clay is warm, wax is red, stone is grey, studio clay a darker grey
    // and skin a warmer, redder clay (decision 0316).
    let warmth = |c: [u8; 4]| i32::from(c[0]) - i32::from(c[2]);
    assert!(warmth(studio).abs() < 12, "studio clay {studio:?}");
    assert!(studio[1] + 15 < stone[1], "{studio:?} against {stone:?}");
    assert!(warmth(skin) > warmth(clay) + 15, "skin {skin:?}");
    assert!(warmth(skin) + 40 < warmth(wax), "skin {skin:?}");
    // A number past the last shows the last.
    assert_eq!(show(&mut renderer, 200, front), skin);
    assert_eq!(render::MATCAPS, 5);
    assert!(clay[0] > clay[2] + 10, "clay {clay:?}");
    assert!(wax[0] > wax[1] + 60, "wax {wax:?}");
    assert!(
        (i32::from(stone[0]) - i32::from(stone[2])).abs() < 12,
        "stone {stone:?}"
    );
    // Two faces turned differently to the view are lit differently.
    let clay_top = show(&mut renderer, 0, top);
    let apart: i32 = (0..3)
        .map(|k| (i32::from(clay[k]) - i32::from(clay_top[k])).abs())
        .sum();
    assert!(apart > 15, "{clay:?} vs {clay_top:?}");
}

#[test]
fn a_masked_part_shows_darker_over_the_matcap() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let mut geometry = with_object_cube(&gpu, &mut renderer);
    let cube = mesh::PrimitiveKind::Cube.standard().mesh();
    let camera = Camera::default();
    let front = Vec3::new(-25.0, -50.0, 40.0);
    let show = |renderer: &mut Renderer, masked: bool| {
        let draw = render::MeshDraw {
            surface: render::SurfaceDraw::Matcap { look: 0, masked },
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw]);
        render(&gpu, renderer, &target, camera, NO_GRID).at(front)
    };
    let free = show(&mut renderer, true);
    // Every point fully masked: darker, only the vertices uploaded.
    let shade = vec![255u8; cube.point_slot_count()];
    let update = geometry.shade_points(&cube, &shade, None);
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
    let masked = show(&mut renderer, true);
    let sum = |c: [u8; 4]| c[..3].iter().map(|x| u32::from(*x)).sum::<u32>();
    assert!(
        sum(masked) * 10 < sum(free) * 7,
        "{masked:?} against {free:?}"
    );
    // Not marked as masked, the same vertices show as before.
    let unmarked = show(&mut renderer, false);
    assert!(
        sum(unmarked).abs_diff(sum(free)) < 6,
        "{unmarked:?} against {free:?}"
    );
}

// ------------------------------------------------- the overhaul's frame ---

/// The frame `camera` sees in `target`, with no grid near.
fn frame_for(camera: Camera, target: &ViewportTarget) -> FrameParams {
    let size = target.size();
    FrameParams {
        view_projection: camera.view_projection(Vec2::new(size[0] as f32, size[1] as f32)),
        camera_position: camera.position,
        focus: NO_GRID,
        sky_top: srgb(SKY_TOP),
        sky_horizon: srgb(SKY_HORIZON),
        ground: srgb(GROUND),
        fine_spacing: None,
        flat_height: camera.ortho_height,
        grid_plane: render::GROUND_PLANE,
        look: render::FrameLook::default(),
    }
}

#[test]
fn renderers_on_one_device_share_their_pipelines() {
    // Decision 0316: the Material mode's previews and other tabs make no
    // shaders or pipelines of their own.
    let Some(gpu) = gpu() else { return };
    let support = GpuSupport::of(&gpu.adapter);
    let before = render::Pipelines::made_on_this_thread();
    let first = ViewportRenderer::new(&gpu.device, support);
    // Its pipelines are made with the first image drawn.
    let drawn = |renderer: &ViewportRenderer| {
        let target = renderer.create_target(&gpu.device, [64, 40]);
        let setup = FrameSetup::new(frame_for(Camera::default(), &target));
        renderer.render(&gpu.device, &gpu.queue, &target, &setup)
    };
    drawn(&first);
    let made = render::Pipelines::made_on_this_thread() - before;
    assert!(made >= 13, "the first renderer makes them: {made}");
    let preview = ViewportRenderer::sharing(&gpu.device, first.pipelines());
    // A preview draws as the view does, with images of its own.
    assert_eq!(drawn(&preview).passes, 2);
    assert_eq!(
        render::Pipelines::made_on_this_thread() - before,
        made,
        "a preview sharing them makes none"
    );
    assert!(std::sync::Arc::ptr_eq(
        &first.pipelines(),
        &preview.pipelines()
    ));
}

#[test]
fn without_storage_in_vertex_shaders_edges_are_one_pixel_lines() {
    // Some old GPUs can't read storage in vertex shaders (wgpu's
    // VERTEX_STORAGE): the edges are then the GPU's own one-pixel lines,
    // however wide they're asked for.
    let Some(gpu) = gpu() else { return };
    let support = GpuSupport {
        vertex_storage: false,
        ..GpuSupport::of(&gpu.adapter)
    };
    let mut renderer = Renderer::with_test_cube(&gpu, support);
    assert!(!renderer.pipelines().vertex_storage());
    let target = renderer.create_target(&gpu.device, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let edges_only = render::MeshDraw {
        faces: false,
        ..place(glam::Mat4::IDENTITY)
    };
    renderer.set_draws(&gpu.device, &gpu.queue, &[edges_only]);
    let size = Vec2::new(320.0, 200.0);
    let edge = camera
        .project(Vec3::new(-50.0, -50.0, 50.0), size)
        .expect("in view");
    let (x, y) = (edge.x.round() as u32, edge.y as u32);
    let red = |p: [u8; 4]| p[0] > 150 && p[1] < 100;
    renderer.set_edge_width(8.0);
    let stats = renderer.draw(&gpu, &target, frame_for(camera, &target));
    let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
    assert!(
        (x - 1..=x + 1).any(|x| red(shot.pixel(x, y))),
        "the edge is drawn: {:?}",
        shot.pixel(x, y)
    );
    assert!(!red(shot.pixel(x - 3, y)), "one pixel wide");
    assert_eq!(stats.lines, 12 + 500, "the cube's twelve edges as lines");
}

#[test]
fn a_zero_sized_view_is_drawn_as_one_pixel() {
    let Some(gpu) = gpu() else { return };
    let (renderer, _) = setup(&gpu, [8, 8]);
    let target = renderer.create_target(&gpu.device, [0, 0]);
    assert_eq!(target.size(), [1, 1]);
    let stats = renderer.draw(&gpu, &target, frame_for(Camera::default(), &target));
    // The surfaces, their depth pushed back behind the test cube's edges
    // (decision 0318), and the lines.
    assert_eq!(stats.passes, 3);
    let pixels = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
    assert_eq!(pixels.len(), 4);
}

#[test]
fn each_view_keeps_its_own_placements() {
    // Decision 0316: the four views of a tab place their objects apart,
    // so one view's never overwrite another's.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    with_object_cube(&gpu, &mut renderer);
    let camera = Camera::default();
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let right = Vec3::X * 150.0;
    let frame = frame_for(camera, &target);
    let shot = |renderer: &Renderer, view: usize| {
        renderer.render(
            &gpu.device,
            &gpu.queue,
            &target,
            &FrameSetup {
                view,
                ..FrameSetup::new(frame)
            },
        );
        Shot {
            pixels: read_pixels(&gpu.device, &gpu.queue, &target).unwrap(),
            size: target.size(),
            camera,
        }
    };
    let empty = shot(&renderer, 5);
    renderer
        .inner
        .set_draws(&gpu.device, &gpu.queue, 0, &[place(glam::Mat4::IDENTITY)]);
    // View 1 has more objects than view 0 had room for: the buffer is
    // laid out again, and view 0 keeps its own.
    let moved: Vec<render::MeshDraw> = (0..5)
        .map(|i| {
            place(glam::Mat4::from_translation(
                right + Vec3::Y * 300.0 * i as f32,
            ))
        })
        .collect();
    renderer.inner.set_draws(&gpu.device, &gpu.queue, 1, &moved);
    let zero = shot(&renderer, 0);
    let one = shot(&renderer, 1);
    let lit = |s: &Shot, at: Vec3| brightness(s.at(at)) > brightness(empty.at(at)) + 60;
    assert!(lit(&zero, middle) && !lit(&zero, middle + right));
    assert!(lit(&one, middle + right) && !lit(&one, middle));
    // Placing view 0 again the same way uploads nothing new.
    renderer
        .inner
        .set_draws(&gpu.device, &gpu.queue, 0, &[place(glam::Mat4::IDENTITY)]);
    let stats = renderer.render(&gpu.device, &gpu.queue, &target, &FrameSetup::new(frame));
    assert_eq!(stats.uploaded_bytes, 672, "only the frame's settings");
    // Picking looks at the view it names, whichever was drawn last
    // (decision 0316: views may differ in what they hold).
    let size = Vec2::new(320.0, 200.0);
    let pixel = camera.project(middle + right, size).unwrap();
    for drawn_last in [0, 1] {
        shot(&renderer, drawn_last);
        let mut pick = |view: usize| {
            let request = PickRequest {
                view,
                ..pick_request(&camera, pixel, [320, 200])
            };
            renderer
                .pick_now(&gpu.device, &gpu.queue, request)
                .and_then(|r| r.point)
        };
        assert!(pick(1).is_some(), "view 1's cube is picked");
        assert!(pick(0).is_none(), "view 0 has nothing there");
        // A view nothing was placed for has nothing to find.
        assert!(pick(7).is_none());
    }
}

#[test]
fn a_smoothed_views_images_take_56_bytes_a_pixel() {
    // Decision 0316: the facing image at 4 bytes a pixel instead of 8.
    let Some(gpu) = gpu() else { return };
    let (renderer, _) = setup(&gpu, [8, 8]);
    let target = renderer.create_target(&gpu.device, [1280, 800]);
    let per_pixel = if target.samples() == 4 { 56 } else { 16 };
    assert_eq!(target.memory_bytes(), 1280 * 800 * per_pixel);
    if target.samples() == 4 {
        assert!(target.memory_bytes() < 58_000_000, "was 77 MB");
    }
}

#[test]
fn a_frame_counts_what_it_cost() {
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    let camera = Camera::default();
    // The test cube: its 12 triangles, the same again as the depth its
    // edges are hidden behind (a pass of its own, decision 0318), and
    // its 12 edges as strips.
    let cube = renderer.draw(&gpu, &target, frame_for(camera, &target));
    assert_eq!(cube.passes, 3);
    assert_eq!(cube.whole_view_draws, 2, "the backdrop and the grid");
    assert_eq!(cube.triangles, 1 + 2 + 12 + 12 + 12 * 2);
    assert_eq!(cube.lines, 500, "the axes");
    assert_eq!(
        cube.whole_view_samples,
        2 * 320 * 200 * u64::from(target.samples())
    );
    // Cavity adds a pass and a draw over the view; Wireframe takes the
    // surfaces and cavity away.
    renderer.set_show_cavity(true);
    let cavity = renderer.draw(&gpu, &target, frame_for(camera, &target));
    assert_eq!((cavity.passes, cavity.whole_view_draws), (4, 3));
    renderer.set_show_faces(false);
    let wire = renderer.draw(&gpu, &target, frame_for(camera, &target));
    assert_eq!((wire.passes, wire.whole_view_draws), (2, 2));
    assert_eq!(wire.triangles, 1 + 2 + 12 * 2);
    // Without the grid: the backdrop alone over the view, and no axes.
    renderer.set_show_grid(false);
    let bare = renderer.draw(&gpu, &target, frame_for(camera, &target));
    assert_eq!((bare.whole_view_draws, bare.lines), (1, 0));
    // Surfaces with nothing lying on them are drawn once: no edges, no
    // extra pass.
    renderer.set_show_faces(true);
    renderer.set_show_grid(true);
    renderer.set_show_cavity(false);
    let mut plain = renderer.draws_with_test_cube();
    for draw in &mut plain {
        draw.edges = false;
    }
    renderer.remove_test_cube(&gpu);
    renderer.set_draws(&gpu.device, &gpu.queue, &plain);
    let once = renderer.draw(&gpu, &target, frame_for(camera, &target));
    assert_eq!((once.passes, once.triangles), (2, 1 + 2 + 12));
}

// ------------------------------------------ the overhaul's two streams ---

/// The points of `mesh` within `reach` of `middle` pushed outwards, as a
/// sculpting dab does.
fn dabbed(mesh: &mesh::Mesh, middle: Vec3, reach: f32) -> mesh::Mesh {
    let centre = mesh.bounds().unwrap().centre();
    let moves: Vec<(mesh::VertexId, Vec3)> = mesh
        .vertices()
        .filter(|(_, p)| p.distance(middle) < reach)
        .map(|(v, p)| {
            let out = (p - centre).normalize_or_zero();
            (v, p + out * 12.0 * (1.0 - p.distance(middle) / reach))
        })
        .collect();
    assert!(!moves.is_empty());
    let mut after = mesh.clone();
    after.set_positions(&moves);
    after
}

/// The most any colour of any pixel differs between two pictures.
fn most_apart(a: &Shot, b: &Shot) -> u8 {
    assert_eq!(a.pixels.len(), b.pixels.len());
    a.pixels
        .iter()
        .zip(&b.pixels)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_dab_uploads_only_places_and_shading_and_a_mask_only_colours() {
    // Decision 0316, milestone 2: the vertices are two streams, so a dab
    // sends 24 bytes a vertex and a mask 16, never the whole 40.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [64, 40]);
    renderer.remove_test_cube(&gpu);
    let ball = mesh::samples::heavy_ball(20_000, 100.0);
    let mut geometry = render::MeshGeometry::new(&ball);
    renderer.set_mesh(&gpu.device, 7, &geometry);
    renderer.set_draws(&gpu.device, &gpu.queue, &[place(glam::Mat4::IDENTITY)]);
    let frame = frame_for(Camera::default(), &target);
    let first = renderer.draw(&gpu, &target, frame).uploaded_bytes;
    let quiet = renderer.draw(&gpu, &target, frame).uploaded_bytes;
    assert!(
        first - quiet >= geometry.vertex_count() as u64 * 40,
        "the whole mesh was uploaded: {first}"
    );
    // A dab on its front: several runs of vertices, sent in one go.
    let after = dabbed(&ball, Vec3::new(0.0, -100.0, 100.0), 30.0);
    let moved = after.moved_since(&ball).unwrap();
    let update = geometry.moved(&after, &moved);
    assert!(update.hot.len() > 5, "{} ranges", update.hot.len());
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
    let stats = renderer.draw(&gpu, &target, frame);
    assert_eq!(
        stats.uploaded_bytes - quiet,
        update.hot_vertices() as u64 * 24
    );
    assert!(update.hot_vertices() < geometry.vertex_count() / 10);
    // Masking the moved points: only their colours.
    let mut shade = vec![0u8; after.point_slot_count()];
    for v in &moved {
        shade[v.get() as usize] = 255;
    }
    let update = geometry.shade_points(&after, &shade, Some(&moved));
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
    let stats = renderer.draw(&gpu, &target, frame);
    assert_eq!(
        stats.uploaded_bytes - quiet,
        update.cold_vertices() as u64 * 16
    );
    assert!(update.cold_vertices() >= moved.len());
    // The mask over everything: the whole cold stream, in one range.
    let update = geometry.shade_points(&after, &shade, None);
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
    let stats = renderer.draw(&gpu, &target, frame);
    assert_eq!(
        stats.uploaded_bytes - quiet,
        geometry.vertex_count() as u64 * 16
    );
    // Nothing to upload, an unknown mesh, and ranges past the end: no
    // bytes sent, nothing broken.
    let nothing = render::VertexUpdate::default();
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &nothing);
    renderer.update_mesh(&gpu.device, &gpu.queue, 99, &geometry, &update);
    let count = geometry.vertex_count();
    let beyond = render::VertexUpdate {
        hot: vec![count..count + 4, 7..7],
        cold: vec![usize::MAX - 1..usize::MAX, count + 1..count + 2],
    };
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &beyond);
    assert_eq!(renderer.draw(&gpu, &target, frame).uploaded_bytes, quiet);
}

#[test]
fn updates_after_dabs_undo_a_mask_and_a_new_shape_draw_as_a_fresh_upload() {
    // A shape followed through dabs, undo and a mask (only ranges of its
    // streams uploaded) must draw as the same shape uploaded whole:
    // surfaces, edges as strips and dots, which all read the streams.
    let Some(gpu) = gpu() else { return };
    let (mut renderer, target) = setup(&gpu, [320, 200]);
    renderer.remove_test_cube(&gpu);
    renderer.set_edge_width(2.0);
    let camera = Camera::looking_at(Vec3::new(120.0, -330.0, 220.0), Vec3::new(0.0, 0.0, 100.0));
    let draw = |key: u64| render::MeshDraw {
        key,
        points: Some(([1.0, 0.9, 0.2, 1.0], 3.0)),
        surface: render::SurfaceDraw::Matcap {
            look: 0,
            masked: true,
        },
        ..place(glam::Mat4::IDENTITY)
    };
    // The shape under key 7 follows; key 8 is uploaded whole each time.
    let show = |renderer: &mut Renderer, key: u64| {
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw(key)]);
        render(&gpu, renderer, &target, camera, NO_GRID)
    };
    // (A followed shape keeps the average edge length it was uploaded
    // with, which the fading of dense edges and dots goes by: the whole
    // upload is given the same.)
    let fresh = |renderer: &mut Renderer, mesh: &mesh::Mesh, shade: Option<&[u8]>, length: f32| {
        let mut geometry = render::MeshGeometry::new(mesh);
        if let Some(shade) = shade {
            geometry.shade_points(mesh, shade, None);
        }
        geometry.edge_length = length;
        renderer.set_mesh(&gpu.device, 8, &geometry);
        show(renderer, 8)
    };
    let start = mesh::samples::heavy_ball(4_000, 100.0);
    let mut geometry = render::MeshGeometry::new(&start);
    renderer.set_mesh(&gpu.device, 7, &geometry);
    let at_start = show(&mut renderer, 7);
    // Three dabs, the second over the first.
    let mut shown = start.clone();
    let mut history = vec![start.clone()];
    for (middle, reach) in [
        (Vec3::new(0.0, -100.0, 100.0), 45.0),
        (Vec3::new(30.0, -95.0, 120.0), 60.0),
        (Vec3::new(80.0, -40.0, 160.0), 40.0),
    ] {
        let after = dabbed(&shown, middle, reach);
        let update = geometry.moved(&after, &after.moved_since(&shown).unwrap());
        renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
        let followed = show(&mut renderer, 7);
        let whole = fresh(&mut renderer, &after, None, geometry.edge_length);
        let apart = most_apart(&followed, &whole);
        assert!(apart <= 2, "after a dab: {apart} levels apart");
        history.push(after.clone());
        shown = after;
    }
    assert!(
        most_apart(&show(&mut renderer, 7), &at_start) > 40,
        "it changed"
    );
    // A mask over the left half: only colours uploaded.
    let shade: Vec<u8> = shown
        .point_slots()
        .map(|p| if p.is_some_and(|p| p.x < 0.0) { 255 } else { 0 })
        .collect();
    let half: Vec<mesh::VertexId> = (0..shade.len() as u32)
        .filter(|i| shade[*i as usize] != 0)
        .map(mesh::VertexId::from_raw)
        .collect();
    let before_mask = show(&mut renderer, 7);
    for part in half.chunks(half.len() / 5 + 1) {
        let update = geometry.shade_points(&shown, &shade, Some(part));
        assert!(update.hot.is_empty());
        renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
    }
    let followed = show(&mut renderer, 7);
    assert!(most_apart(&followed, &before_mask) > 40, "the mask shows");
    let whole = fresh(&mut renderer, &shown, Some(&shade), geometry.edge_length);
    let apart = most_apart(&followed, &whole);
    assert!(apart <= 2, "after a mask: {apart} levels apart");
    // Undo, step by step back to the start, the mask kept.
    for before in history.iter().rev().skip(1) {
        let update = geometry.moved(before, &before.moved_since(&shown).unwrap());
        renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &update);
        shown = before.clone();
        let followed = show(&mut renderer, 7);
        let whole = fresh(&mut renderer, &shown, Some(&shade), geometry.edge_length);
        let apart = most_apart(&followed, &whole);
        assert!(apart <= 2, "after undo: {apart} levels apart");
    }
    // Another shape under the same key (a remesh, another detail level):
    // uploaded whole, and an update still on its way for the old shape
    // (another number of vertices) changes nothing.
    let finer = mesh::samples::heavy_ball(9_000, 100.0);
    let mut finer_geometry = render::MeshGeometry::new(&finer);
    assert_ne!(finer_geometry.vertex_count(), geometry.vertex_count());
    renderer.set_mesh(&gpu.device, 7, &finer_geometry);
    let stale = geometry.shade_points(&shown, &vec![255; shade.len()], None);
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &geometry, &stale);
    let replaced = show(&mut renderer, 7);
    let whole = fresh(&mut renderer, &finer, None, finer_geometry.edge_length);
    assert_eq!(
        most_apart(&replaced, &whole),
        0,
        "the new shape, as uploaded"
    );
    // And the new shape follows its own dabs.
    let after = dabbed(&finer, Vec3::new(0.0, -100.0, 100.0), 50.0);
    let update = finer_geometry.moved(&after, &after.moved_since(&finer).unwrap());
    renderer.update_mesh(&gpu.device, &gpu.queue, 7, &finer_geometry, &update);
    let followed = show(&mut renderer, 7);
    let whole = fresh(&mut renderer, &after, None, finer_geometry.edge_length);
    let apart = most_apart(&followed, &whole);
    assert!(
        apart <= 2,
        "the new shape after a dab: {apart} levels apart"
    );
}

/// A GPU device whose shaders may read at most `bytes` of one storage
/// buffer: a small mesh then stands at the limit a huge one meets on a
/// real device.
fn gpu_with_storage_limit(bytes: u64) -> Option<Gpu> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    let descriptor = wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits {
            max_storage_buffer_binding_size: bytes,
            ..wgpu::Limits::default()
        },
        ..wgpu::DeviceDescriptor::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).ok()?;
    Some(Gpu {
        adapter,
        device,
        queue,
    })
}

#[test]
fn a_mesh_at_the_storage_limit_keeps_its_strips_and_one_past_it_gets_lines() {
    // The edges' strips read the places from the hot stream as storage
    // (decision 0221), so the hot stream alone must fit the GPU's storage
    // limit: 24 bytes a vertex, where the one record of 40 fitted fewer.
    if gpu().is_none() {
        return;
    }
    // Few enough polygons that the edges are well apart on screen (dense
    // ones fade).
    let ball = mesh::samples::heavy_ball(200, 100.0);
    let at_limit = render::MeshGeometry::new(&ball);
    let mut bigger = ball.clone();
    bigger.add_vertex(Vec3::new(0.0, 0.0, 300.0)).unwrap();
    let past_limit = render::MeshGeometry::new(&bigger);
    assert_eq!(past_limit.vertex_count(), at_limit.vertex_count() + 1);
    let limit = at_limit.vertex_count() as u64 * 24;
    assert!(
        at_limit.vertex_count() as u64 * 40 > limit && at_limit.edges.len() as u64 * 4 <= limit
    );
    let gpu = gpu_with_storage_limit(limit).expect("a device with a smaller storage limit");
    let mut renderer = Renderer::from(ViewportRenderer::new(
        &gpu.device,
        GpuSupport::of(&gpu.adapter),
    ));
    assert!(renderer.pipelines().vertex_storage());
    let target = renderer.create_target(&gpu.device, [320, 200]);
    renderer.set_edge_width(6.0);
    let camera = Camera::looking_at(Vec3::new(0.0, -330.0, 100.0), Vec3::new(0.0, 0.0, 100.0));
    let mut edges_of = |geometry: &render::MeshGeometry| {
        renderer.set_mesh(&gpu.device, 7, geometry);
        let draw = |edges: bool| render::MeshDraw {
            edges,
            faces: false,
            ..place(glam::Mat4::IDENTITY)
        };
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw(false)]);
        let without = renderer.draw(&gpu, &target, frame_for(camera, &target));
        renderer.set_draws(&gpu.device, &gpu.queue, &[draw(true)]);
        let with = renderer.draw(&gpu, &target, frame_for(camera, &target));
        let shot = render(&gpu, &renderer, &target, camera, NO_GRID);
        let red = shot
            .pixels
            .chunks(4)
            .filter(|p| p[0] > 150 && p[1] < 100)
            .count();
        (
            with.lines - without.lines,
            with.triangles - without.triangles,
            red,
        )
    };
    let edges = at_limit.edges.len() as u64 / 2;
    // At the limit: strips, two triangles an edge, wide.
    let (lines, triangles, wide) = edges_of(&at_limit);
    assert_eq!((lines, triangles), (0, edges * 2));
    // One vertex past it: the GPU's own one-pixel lines, still drawn.
    let (lines, triangles, thin) = edges_of(&past_limit);
    assert_eq!((lines, triangles), (edges, 0));
    assert!(thin > 200, "the edges are drawn: {thin} pixels");
    assert!(wide > thin * 2, "strips are wider: {wide} against {thin}");
}
