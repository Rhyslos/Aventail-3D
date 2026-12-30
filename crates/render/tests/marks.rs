//! What is drawn over the model, on a GPU (decision 0372): every line and
//! dot has a dark rim, by which it stands out at least 3 to 1 from any
//! surface; rims never lie over a line, nor add up where they cross; and
//! a heavy shape pays nothing for them.
//!
//! Machines without a GPU skip these with a note, unless `REQUIRE_GPU` is
//! set, as CI's window job does.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    FrameLook, FrameParams, FrameSetup, GpuSupport, Mark, MeshDraw, MeshGeometry, Overlay, Rims,
    SurfaceDraw, ViewportRenderer, palette, read_pixels, srgb_to_linear,
};

const SIZE: [u32; 2] = [320, 240];
/// As the app has them (`ui::marks`).
const RIM: f32 = 1.5;
const THIN_RIM: f32 = 1.25;
const LIGHT_LEFT: f32 = 0.18;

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
        eprintln!("No GPU adapter available; skipping the tests of marks.");
    }
    found
}

const FLOOR: u64 = 1;
const BALL: u64 = 2;

fn renderer(gpu: &Gpu) -> ViewportRenderer {
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let plane = mesh::PrimitiveKind::Plane.standard().mesh();
    renderer.set_mesh(&gpu.device, FLOOR, &MeshGeometry::new(&plane));
    renderer
}

fn shape(key: u64, model: Mat4, colour: [u8; 3]) -> MeshDraw {
    MeshDraw {
        full_detail: true,
        key,
        model,
        edge_color: [0.9, 0.9, 0.9, 0.45],
        edges: false,
        faces: true,
        points: None,
        faintest: 0.0,
        palette: palette(&[colour.map(|c| f32::from(c) / 255.0)]),
        surface: SurfaceDraw::Plain,
        outline: None,
        selected: false,
    }
}

/// A floor far bigger than the view, seen from straight above.
fn floor(colour: [u8; 3]) -> MeshDraw {
    shape(FLOOR, Mat4::from_scale(Vec3::splat(20.0)), colour)
}

fn from_above() -> FrameSetup {
    let eye = Vec3::new(0.0, 0.0, 500.0);
    let steep = tools::Camera::looking_at(eye, Vec3::new(0.0, 0.01, 0.0));
    // (As steeply as cameras look, with the world's middle in the middle.)
    let camera = tools::Camera {
        ortho_height: Some(SIZE[1] as f32),
        position: steep.forward() * -500.0,
        ..steep
    };
    seen_by(&camera)
}

fn seen_by(camera: &tools::Camera) -> FrameSetup {
    FrameSetup {
        show_grid: false,
        rims: Rims {
            edges: THIN_RIM,
            dots: THIN_RIM,
            outline: RIM,
            light_left: LIGHT_LEFT,
        },
        ..FrameSetup::new(FrameParams {
            view_projection: camera.view_projection(Vec2::new(SIZE[0] as f32, SIZE[1] as f32)),
            camera_position: camera.position,
            focus: Vec3::ZERO,
            sky_top: [0.28; 3],
            sky_horizon: [0.28; 3],
            ground: [0.28; 3],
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

/// A frame as light: red, green and blue of each pixel.
fn picture(
    gpu: &Gpu,
    renderer: &mut ViewportRenderer,
    setup: &FrameSetup,
    draws: &[MeshDraw],
    samples: u32,
) -> Vec<[f32; 3]> {
    renderer.set_draws(&gpu.device, &gpu.queue, 0, draws);
    let target = renderer.create_target_with(&gpu.device, SIZE, samples);
    renderer.render(&gpu.device, &gpu.queue, &target, setup);
    let pixels = read_pixels(&gpu.device, &gpu.queue, &target).unwrap();
    assert!(
        pixels.chunks(4).all(|p| p[3] == 255),
        "rims leave the picture whole"
    );
    pixels
        .chunks(4)
        .map(|p| [p[0], p[1], p[2]].map(|c| srgb_to_linear(f32::from(c) / 255.0)))
        .collect()
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The pixel at `at`, measured from the picture's middle, y up.
fn pixel(picture: &[[f32; 3]], at: Vec2) -> [f32; 3] {
    let x = (at.x + SIZE[0] as f32 * 0.5).floor() as usize;
    let y = (SIZE[1] as f32 * 0.5 - at.y).floor() as usize;
    picture[y * SIZE[0] as usize + x]
}

const GROUNDS: [(&str, [u8; 3]); 9] = [
    ("white", [255, 255, 255]),
    ("light grey", [215, 215, 215]),
    ("the grey of a new shape", [190, 190, 192]),
    ("mid-grey", [130, 130, 130]),
    ("dark", [60, 60, 62]),
    ("black", [2, 2, 2]),
    ("skin", [224, 172, 135]),
    ("grass", [96, 140, 60]),
    ("red paint", [200, 50, 40]),
];

/// The marks there are, by the app's numbers: width, colour, rim.
const MARKS: [(&str, f32, [f32; 4], f32); 9] = [
    ("the selection", 4.5, [0.783, 0.171, 0.147, 1.0], RIM),
    ("under the mouse", 4.0, [0.88, 0.54, 0.53, 1.0], RIM),
    ("a selected border", 2.0, [0.783, 0.171, 0.147, 1.0], RIM),
    ("a hard edge", 2.0, [0.25, 0.75, 0.95, 0.9], RIM),
    ("a seam", 2.0, [1.0, 0.36, 0.05, 0.95], RIM),
    ("never a seam", 2.0, [0.07, 0.38, 1.0, 0.95], RIM),
    ("a crease", 2.0, [0.9, 0.1, 0.75, 0.9], RIM),
    ("a normal", 1.5, [0.6, 0.5, 1.0, 1.0], THIN_RIM),
    ("triangles", 1.0, [0.85, 0.87, 0.95, 0.3], THIN_RIM),
];

#[test]
fn every_mark_stands_out_from_every_surface() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let mut weakest: Vec<(f32, &str, &str, f32)> = Vec::new();
    for (ground, colour) in GROUNDS {
        for (what, width, color, rim) in MARKS {
            // On an ordinary screen, and on one of three times as many
            // pixels, where no pixel is shared out between a thin line and
            // what is beside it: that is what the 3 to 1 is for (WCAG
            // leaves smoothed edges out of it).
            for (scale, slope) in [(1.0, 0.0_f32), (1.0, 0.35), (1.0, 1.0), (3.0, 0.35)] {
                let (width, rim) = (width * scale, rim * scale);
                let way = Vec2::from_angle(slope);
                let across = way.perp();
                let mut overlay = Overlay::default();
                let mark = Mark { width, color, rim };
                let ends = [way * -100.0, way * 100.0].map(|p| p.extend(0.0));
                overlay.stroke(ends, &mark);
                let dot = way * -60.0 + across * 40.0;
                let across_dot = 9.0 * scale;
                let round = Mark {
                    width: across_dot,
                    ..mark
                };
                overlay.dot(dot.extend(0.0), &round);
                renderer.set_overlay(&gpu.device, &overlay);
                let seen = picture(&gpu, &mut renderer, &from_above(), &[floor(colour)], 4);
                let behind = luminance(pixel(&seen, across * -25.0));
                // Straight across the line and the dot: the lightest and
                // the darkest pixel there, and what is behind.
                let strip = |middle: Vec2, half: f32| {
                    let steps = (half * 4.0) as i32;
                    let found = (-steps..=steps)
                        .map(|i| luminance(pixel(&seen, middle + across * i as f32 * 0.25)));
                    found.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)))
                };
                let found = |middle: Vec2, half: f32| {
                    let (dark, light) = strip(middle, half);
                    contrast(light, dark)
                        .max(contrast(dark, behind))
                        .max(contrast(light, behind))
                };
                weakest.push((found(dot, across_dot * 0.5 + rim), what, ground, scale));
                // One sees a line, not one pixel of it: on average along it.
                let places = 40;
                let all: f32 = (0..places)
                    .map(|i| found(way * (i as f32 * 1.3), width * 0.5 + rim + 1.0))
                    .sum();
                weakest.push((all / places as f32, what, ground, scale));
            }
        }
    }
    weakest.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (scale, least) in [(1.0, 2.0), (3.0, 3.0)] {
        let mut of = weakest.iter().filter(|w| w.3 == scale);
        let first = of.next().unwrap();
        eprintln!("weakest: {first:.2?}, then {:.2?}", of.next().unwrap());
        assert!(first.0 >= least, "{first:?}");
    }
}

/// A star of lines all meeting in the middle, and a chain of short ones.
fn meeting(mark: &Mark) -> Overlay {
    let mut overlay = Overlay::default();
    for i in 0..7 {
        let way = Vec2::from_angle(i as f32 * 0.9) * 90.0;
        overlay.stroke([Vec3::ZERO, way.extend(0.0)], mark);
    }
    let along = |i: i32| Vec3::new(i as f32 * 3.0 - 140.0, 100.0, 0.0);
    for i in 0..40 {
        overlay.stroke([along(i), along(i + 1)], mark);
    }
    overlay
}

#[test]
fn rims_never_add_up_nor_cut_into_a_line() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let mark = Mark {
        width: 2.0,
        color: [1.0, 0.36, 0.05, 1.0],
        rim: RIM,
    };
    renderer.set_overlay(&gpu.device, &meeting(&mark));
    for samples in [1, 4] {
        let white = [floor([255; 3])];
        let seen = picture(&gpu, &mut renderer, &from_above(), &white, samples);
        let behind = luminance(pixel(&seen, Vec2::new(0.0, -110.0)));
        // Nothing darker than one rim, however many cross.
        let darkest = seen.iter().map(|c| c[2]).fold(f32::MAX, f32::min);
        let one = LIGHT_LEFT.min(mark.color[2]) * behind;
        assert!(darkest >= one * 0.9, "{darkest} but one rim is {one}");
        let blue_under_rims = seen
            .iter()
            .filter(|c| c[0] < LIGHT_LEFT * behind * 0.9)
            .count();
        assert_eq!(blue_under_rims, 0, "no spots where lines meet");
        // And every line is whole in its middle, right up to where they meet.
        for i in 0..7 {
            let way = Vec2::from_angle(i as f32 * 0.9);
            for step in 0..80 {
                let here = pixel(&seen, way * step as f32);
                assert!(here[0] > 0.75, "line {i} at {step}: {here:?}");
            }
        }
    }
}

#[test]
fn edges_and_dots_have_rims_that_fade_where_they_lie_close() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let ball = mesh::samples::heavy_ball(900, 100.0);
    renderer.set_mesh(&gpu.device, BALL, &MeshGeometry::new(&ball));
    let view = |away: f32| {
        let middle = Vec3::new(0.0, 0.0, 100.0);
        seen_by(&tools::Camera::looking_at(
            middle + Vec3::new(0.3, -1.0, 0.2) * away,
            middle,
        ))
    };
    let mut white = shape(BALL, Mat4::IDENTITY, [255; 3]);
    white.edges = true;
    white.points = Some(([0.85, 0.85, 0.85, 0.95], 6.0));
    // How much darker rims make the picture, near and far.
    let mut darker = |away: f32| {
        let with = picture(&gpu, &mut renderer, &view(away), &[white], 4);
        let without = FrameSetup {
            rims: Rims::default(),
            ..view(away)
        };
        let without = picture(&gpu, &mut renderer, &without, &[white], 4);
        let changed = with
            .iter()
            .zip(&without)
            .filter(|(a, b)| luminance(**b) - luminance(**a) > 0.1)
            .count();
        // Nothing gets lighter, but where a dot's soft side lay.
        for (a, b) in with.iter().zip(&without) {
            assert!(luminance(*a) <= luminance(*b) + 0.02);
        }
        changed
    };
    assert!(darker(200.0) > 2000, "near, rims show");
    assert_eq!(darker(4000.0), 0, "from afar the shape isn't darkened");
}

#[test]
fn heavy_and_far_shapes_draw_no_rims_round_their_edges() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    // Light and near; light but far; heavy and near.
    for (polygons, away, rimmed) in [
        (600, 400.0, true),
        (600, 6000.0, false),
        (20_000, 400.0, false),
    ] {
        let ball = mesh::samples::heavy_ball(polygons, 100.0);
        renderer.set_mesh(&gpu.device, BALL, &MeshGeometry::new(&ball));
        let mut draw = shape(BALL, Mat4::IDENTITY, [200; 3]);
        draw.edges = true;
        renderer.set_draws(&gpu.device, &gpu.queue, 0, &[draw]);
        let target = renderer.create_target(&gpu.device, SIZE);
        let middle = Vec3::new(0.0, 0.0, 100.0);
        let camera = tools::Camera::looking_at(Vec3::new(0.0, -away, 100.0), middle);
        let [with, without] = [seen_by(&camera).rims, Rims::default()].map(|rims| {
            let setup = FrameSetup {
                rims,
                ..seen_by(&camera)
            };
            renderer.render(&gpu.device, &gpu.queue, &target, &setup)
        });
        let what = format!("{polygons} from {away}");
        assert_eq!(with.triangles > without.triangles, rimmed, "{what}");
        assert_eq!(with.draws > without.draws, rimmed, "{what}");
    }
}

#[test]
fn the_selections_outline_has_a_rim_outside_it() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    for (ground, colour) in GROUNDS {
        for samples in [1, 4] {
            let mut card = shape(FLOOR, Mat4::from_translation(Vec3::Z), colour);
            card.selected = true;
            let mut setup = from_above();
            setup.selection_outline = ([0.783, 0.171, 0.147], 2.0);
            // On a floor as light as itself.
            let draws = [card, floor(colour)];
            let seen = picture(&gpu, &mut renderer, &setup, &draws, samples);
            let row = |x: f32| pixel(&seen, Vec2::new(x, 10.5));
            let inside = luminance(row(30.0));
            let outside = luminance(row(80.0));
            let found: Vec<f32> = (480..600).map(|i| luminance(row(i as f32 * 0.1))).collect();
            let dark = found.iter().copied().fold(f32::MAX, f32::min);
            let light = found.iter().copied().fold(f32::MIN, f32::max);
            let most = contrast(light, dark)
                .max(contrast(dark, outside))
                .max(contrast(light, inside));
            assert!(most >= 3.0, "on {ground}, {samples} samples: {most}");
            // The colour touches the shape; the rim lies outside it.
            let at = |x: f32| row(x)[0] / row(x)[1].max(1e-3);
            assert!(at(51.0) > at(80.0) * 1.2 || colour[0] > colour[1] + 90);
        }
    }
}

#[test]
fn marks_drawn_over_everything_have_rims_too() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let mark = Mark {
        width: 1.5,
        color: [0.2, 0.75, 0.95, 0.95],
        rim: THIN_RIM,
    };
    let below = [Vec3::new(-80.0, 0.0, -50.0), Vec3::new(80.0, 0.0, -50.0)];
    for (on_top, shows) in [(false, false), (true, true)] {
        let mut overlay = Overlay::default();
        if on_top {
            overlay.stroke_on_top(below, &mark);
        } else {
            overlay.stroke(below, &mark);
        }
        renderer.set_overlay(&gpu.device, &overlay);
        let white = [floor([255; 3])];
        let seen = picture(&gpu, &mut renderer, &from_above(), &white, 4);
        let behind = luminance(pixel(&seen, Vec2::new(0.0, 40.0)));
        let darkest = (-3..=3)
            .map(|y| luminance(pixel(&seen, Vec2::new(10.0, y as f32))))
            .fold(f32::MAX, f32::min);
        assert_eq!(contrast(darkest, behind) > 2.5, shows, "{darkest}");
    }
}

#[test]
fn broken_rims_draw_none() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = renderer(&gpu);
    let mut draw = floor([200; 3]);
    draw.edges = true;
    draw.points = Some(([1.0; 4], 6.0));
    let plain = FrameSetup {
        rims: Rims::default(),
        ..from_above()
    };
    let without = picture(&gpu, &mut renderer, &plain, &[draw], 4);
    for bad in [f32::NAN, f32::NEG_INFINITY, -4.0] {
        let setup = FrameSetup {
            rims: Rims {
                edges: bad,
                dots: bad,
                outline: bad,
                light_left: bad,
            },
            ..from_above()
        };
        let seen = picture(&gpu, &mut renderer, &setup, &[draw], 4);
        assert!(seen == without, "{bad}");
    }
}
