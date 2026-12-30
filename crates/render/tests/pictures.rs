//! Reference pictures: small pictures of fixed scenes, drawn on the GPU
//! and compared with the stored PNGs in `tests/pictures/` (see its
//! README).
//!
//! They prove that a rework of the renderer changes nothing you can see
//! (the viewport overhaul, decision 0316). Each pixel must be within
//! [`LEVELS`] levels of the stored one, with at most [`STRAY_SHARE`] of
//! the pixels further off, since Mesa versions draw very slightly
//! differently.
//!
//! - `PICTURES=marks` draws only the scenes with that in their name.
//! - `BLESS_PICTURES=1` stores what is drawn as the new reference, on
//!   purpose: look at every changed picture before committing it.
//! - A picture that doesn't match is saved beside the target folder's
//!   `pictures-failed/`, with an image of where it differs, to look at.
//!
//! Machines without a GPU skip these, and so do machines with any driver
//! but lavapipe, which the pictures were drawn with (a real card or
//! Windows' software driver differs by more than the tolerance). With
//! `REQUIRE_GPU` set, as in CI's window job, either is a failure.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use glam::{Mat4, Vec2, Vec3};
use render::{
    Chunking, FrameLook, FrameParams, FrameSetup, FrameStats, GpuSupport, Mark, MeshDraw,
    MeshGeometry, Overlay, PALETTE_SIZE, Rims, SurfaceDraw, ViewportRenderer, read_pixels,
};
use std::path::{Path, PathBuf};
use tools::Camera;

/// The pictures' size: small, so the repository stays small, but big
/// enough to show every effect.
const SIZE: [u32; 2] = [256, 160];
/// How many levels (of 255) a pixel's channel may differ by.
const LEVELS: u8 = 3;
/// The share of pixels that may differ by more.
const STRAY_SHARE: f64 = 0.005;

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
        eprintln!("No GPU adapter available; skipping reference pictures.");
    }
    // The pictures were drawn with Mesa's software Vulkan driver (lavapipe),
    // as CI's window job has. Another driver (a real card, or Windows' own
    // software one) draws edges a little differently, by more than the
    // tolerance, so the pictures are only compared on lavapipe.
    let found = found?;
    let info = found.adapter.get_info();
    if !is_lavapipe(&info.name) {
        assert!(
            std::env::var_os("REQUIRE_GPU").is_none(),
            "REQUIRE_GPU is set, but the adapter is \"{}\", not lavapipe, which the reference pictures were drawn with",
            info.name
        );
        eprintln!(
            "The adapter is \"{}\", not lavapipe; skipping reference pictures.",
            info.name
        );
        return None;
    }
    Some(found)
}

/// Whether an adapter's name is Mesa's software Vulkan driver's
/// ("llvmpipe (LLVM 20.1.2, 256 bits)").
fn is_lavapipe(name: &str) -> bool {
    name.to_ascii_lowercase().contains("llvmpipe")
}

#[test]
fn only_lavapipe_counts_as_the_pictures_driver() {
    assert!(is_lavapipe("llvmpipe (LLVM 20.1.2, 256 bits)"));
    assert!(!is_lavapipe("Microsoft Basic Render Driver"));
    assert!(!is_lavapipe("AMD Radeon RX 7900 XT"));
}

/// A backdrop and a light: one of the viewport's looks (decision 0230),
/// with the same numbers as the interface's.
#[derive(Clone, Copy)]
struct Look {
    top: [u8; 3],
    horizon: [u8; 3],
    bottom: [u8; 3],
    frame: FrameLook,
}

fn srgb(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

fn byte_colour(c: [u8; 3]) -> [f32; 3] {
    srgb(c)
}

const CLASSIC: Look = Look {
    top: [0x4a, 0x4a, 0x4a],
    horizon: [0x3e, 0x3e, 0x3e],
    bottom: [0x38, 0x38, 0x38],
    frame: FrameLook {
        horizon_line: true,
        grid_colour: [1.0, 1.0, 1.0],
        grid_strength: 1.0,
        main_light: 0.5,
        camera_light: 0.12,
        shine: 0.0,
        warmth: 0.0,
        shadows: [[0.0; 4]; render::MAX_SHADOWS],
        shadow_count: 0,
        finish: false,
    },
};

fn standard_look() -> Look {
    Look {
        top: [0x65, 0x67, 0x6b],
        horizon: [0x46, 0x47, 0x4b],
        bottom: [0x2d, 0x2e, 0x31],
        frame: FrameLook {
            horizon_line: false,
            grid_colour: byte_colour([0xb4, 0xb6, 0xba]),
            grid_strength: 2.2,
            main_light: 0.25,
            camera_light: 0.42,
            shine: 0.06,
            finish: true,
            ..CLASSIC.frame
        },
    }
}

/// Soft round shadows under the cube and the ball (decision 0230).
fn shadows() -> ([[f32; 4]; render::MAX_SHADOWS], usize) {
    let mut all = [[0.0; 4]; render::MAX_SHADOWS];
    all[0] = [15.0, 17.0, 85.0, 0.7];
    all[1] = [130.0, 60.0, 85.0, 0.6];
    (all, 2)
}

fn studio_look() -> Look {
    let (shadows, shadow_count) = shadows();
    Look {
        top: [0x78, 0x7b, 0x80],
        horizon: [0x5c, 0x5f, 0x63],
        bottom: [0x55, 0x58, 0x5c],
        frame: FrameLook {
            horizon_line: true,
            grid_colour: [1.0, 1.0, 1.0],
            grid_strength: 1.5,
            main_light: 0.8,
            camera_light: 0.08,
            shine: 0.3,
            warmth: 0.0,
            shadows,
            shadow_count,
            finish: true,
        },
    }
}

fn dusk_look() -> Look {
    let (shadows, shadow_count) = shadows();
    Look {
        top: [0x4a, 0x54, 0x66],
        horizon: [0x36, 0x3c, 0x48],
        bottom: [0x2e, 0x33, 0x3b],
        frame: FrameLook {
            horizon_line: true,
            grid_colour: byte_colour([0xa9, 0xc1, 0xea]),
            grid_strength: 1.4,
            main_light: 0.75,
            camera_light: 0.08,
            shine: 0.25,
            warmth: 1.0,
            shadows,
            shadow_count,
            finish: true,
        },
    }
}

/// One object in a scene: its mesh, how it's drawn, and its extras.
struct Object {
    mesh: mesh::Mesh,
    draw: MeshDraw,
    /// An outline shell (decision 0201).
    outline: bool,
    /// A mask over its points, by point slot (decision 0310).
    mask: Option<Vec<u8>>,
    /// How its mesh is cut into chunks (decision 0316): the standard, or
    /// small chunks so a light mesh is drawn as a heavy one is.
    chunking: Chunking,
}

/// A fixed scene to draw.
struct Scene {
    look: Look,
    camera: Camera,
    focus: Vec3,
    /// The grid's plane, for a flat view.
    grid_plane: [Vec3; 2],
    objects: Vec<Object>,
    overlay: Overlay,
    show_faces: bool,
    show_cavity: bool,
    /// Soft corners, and glow round painted glow (the viewport overhaul,
    /// milestone 6).
    soft_corners: bool,
    glow: bool,
    show_grid: bool,
    edge_width: f32,
    /// The selection's outline: colour (linear) and width in pixels.
    selection: ([f32; 3], f32),
    /// The dark rims round edges, dots and the outline.
    rims: Rims,
    /// Painted textures under keys 1 to 3 (the second and third tinted),
    /// and the numbered checker image.
    textures: bool,
    /// Samples a pixel: 4, or 1 as with Smoothing off.
    samples: u32,
}

fn camera() -> Camera {
    Camera::looking_at(Vec3::new(190.0, -300.0, 200.0), Vec3::new(65.0, 0.0, 45.0))
}

fn scene(objects: Vec<Object>) -> Scene {
    Scene {
        look: CLASSIC,
        camera: camera(),
        focus: Vec3::ZERO,
        grid_plane: render::GROUND_PLANE,
        objects,
        overlay: Overlay::default(),
        show_faces: true,
        show_cavity: false,
        soft_corners: false,
        glow: true,
        show_grid: true,
        edge_width: 1.0,
        selection: ([0.0; 3], 0.0),
        rims: Rims::default(),
        textures: false,
        samples: 4,
    }
}

fn plain(model: Mat4) -> MeshDraw {
    MeshDraw {
        full_detail: false,
        key: 0,
        model,
        edge_color: render::EDGE_COLOR,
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

fn object(mesh: mesh::Mesh, draw: MeshDraw) -> Object {
    Object {
        mesh,
        draw,
        outline: false,
        mask: None,
        chunking: Chunking::STANDARD,
    }
}

/// Marks with their dark rims (decision 0372) on a light, a mid-grey and a
/// dark cube: edges and dots, a selected edge, seams that meet, a line over
/// everything, a selected point; and a selected ball, as light as the wall
/// behind it.
fn marks() -> Scene {
    let at = |x: f32| Mat4::from_translation(Vec3::new(x, 0.0, 0.0));
    let shade = |v: f32, model: Mat4| MeshDraw {
        edges: true,
        edge_color: [0.9, 0.9, 0.9, 0.45],
        points: Some(([0.85, 0.85, 0.85, 0.95], 6.0)),
        palette: render::palette(&[[v; 3]]),
        ..plain(model)
    };
    let mark = |width: f32, color: [f32; 4]| Mark {
        width,
        color,
        rim: 1.5,
    };
    let red = [0.783, 0.171, 0.147, 1.0];
    let mut overlay = Overlay::default();
    for x in [-115.0, 0.0, 115.0] {
        let corner = |a: f32, b: f32, c: f32| Vec3::new(x + a * 50.0, b * 50.0, c * 100.0);
        let front = corner(-1.0, -1.0, 1.0);
        let right = corner(1.0, -1.0, 1.0);
        let seam = mark(2.0, [1.0, 0.36, 0.05, 0.95]);
        overlay.stroke([right, corner(1.0, -1.0, 0.0)], &seam);
        overlay.stroke([right, corner(1.0, 1.0, 1.0)], &seam);
        overlay.stroke([front, right], &mark(4.5, red));
        overlay.dot(front, &mark(11.0, red));
        let middle = corner(0.0, 0.0, 0.3);
        let helper = mark(1.5, [0.2, 0.75, 0.95, 0.95]);
        overlay.stroke_on_top([middle, middle + Vec3::Z * 40.0], &helper);
    }
    let wall = Mat4::from_translation(Vec3::new(0.0, 90.0, 0.0))
        * Mat4::from_scale(Vec3::new(5.0, 0.1, 3.0));
    let ball_at =
        Mat4::from_translation(Vec3::new(60.0, 10.0, 125.0)) * Mat4::from_scale(Vec3::splat(0.4));
    let grey = render::palette(&[[0.7; 3]]);
    Scene {
        look: standard_look(),
        camera: Camera::looking_at(Vec3::new(90.0, -330.0, 210.0), Vec3::new(5.0, 0.0, 60.0)),
        overlay,
        show_cavity: true,
        selection: ([0.783, 0.171, 0.147], 2.0),
        rims: Rims {
            edges: 1.25,
            dots: 1.25,
            outline: 1.5,
            light_left: 0.18,
        },
        ..scene(vec![
            object(cube(), shade(1.0, at(-115.0))),
            object(cube(), shade(0.5, at(0.0))),
            object(cube(), shade(0.08, at(115.0))),
            object(
                cube(),
                MeshDraw {
                    palette: grey,
                    ..plain(wall)
                },
            ),
            object(
                ball(),
                MeshDraw {
                    palette: grey,
                    selected: true,
                    ..plain(ball_at)
                },
            ),
        ])
    }
}

fn cube() -> mesh::Mesh {
    mesh::PrimitiveKind::Cube.standard().mesh()
}

fn ball() -> mesh::Mesh {
    mesh::PrimitiveKind::Sphere.standard().mesh()
}

/// A cube with rounded corners: creases and ridges for cavity.
fn rounded_cube() -> mesh::Mesh {
    let mut cube = cube();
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
    cube
}

const AT_BALL: Vec3 = Vec3::new(130.0, 60.0, 50.0);

/// The cube at the origin and a ball beside it, as `draw` makes them.
fn cube_and_ball(draw: impl Fn(Mat4) -> MeshDraw) -> Vec<Object> {
    vec![
        object(cube(), draw(Mat4::IDENTITY)),
        object(ball(), draw(Mat4::from_translation(AT_BALL))),
    ]
}

fn palette_of(colours: &[[f32; 3]]) -> render::Palette {
    render::palette(colours)
}

fn painted(key: u64, preview: render::PaintPreview) -> SurfaceDraw {
    let mut textures = [0u64; PALETTE_SIZE];
    textures[0] = key;
    SurfaceDraw::Painted {
        textures,
        preview,
        light: 0.6,
        bump: 0.0,
        glow: 1.0,
        environment: 0,
        exposure: 0.0,
        cut_out: false,
    }
}

/// Every scene, by name: about fifteen, covering each look and effect.
fn scenes() -> Vec<(&'static str, Scene)> {
    let mut list = Vec::new();
    // Only the backdrop and the grid.
    list.push(("empty", scene(Vec::new())));
    list.push(("classic", scene(cube_and_ball(plain))));
    list.push((
        "standard_look",
        Scene {
            look: standard_look(),
            ..scene(cube_and_ball(plain))
        },
    ));
    list.push((
        "studio_look",
        Scene {
            look: studio_look(),
            ..scene(cube_and_ball(|m| MeshDraw {
                palette: palette_of(&[[0.8, 0.35, 0.25]]),
                ..plain(m)
            }))
        },
    ));
    list.push((
        "dusk_look",
        Scene {
            look: dusk_look(),
            ..scene(cube_and_ball(plain))
        },
    ));
    list.push((
        "cavity",
        Scene {
            show_cavity: true,
            ..scene(vec![
                object(rounded_cube(), plain(Mat4::IDENTITY)),
                object(ball(), plain(Mat4::from_translation(AT_BALL))),
            ])
        },
    ));
    list.push(("cavity_close", {
        // A smooth ball seen close, cavity on: its facing changes slowly
        // across many pixels, where a coarse facing image would band.
        let smooth = mesh::Primitive::Sphere(mesh::SphereParams {
            radius: 50.0,
            sides: 96,
            rings: 48,
        })
        .mesh();
        Scene {
            show_cavity: true,
            camera: Camera::looking_at(Vec3::new(40.0, -120.0, 90.0), Vec3::new(0.0, 0.0, 50.0)),
            ..scene(vec![
                object(
                    smooth,
                    plain(Mat4::from_translation(Vec3::new(0.0, 0.0, 50.0))),
                ),
                object(
                    rounded_cube(),
                    plain(Mat4::from_translation(Vec3::new(-90.0, 40.0, 0.0))),
                ),
            ])
        }
    }));
    list.push((
        "selection_outline",
        Scene {
            selection: ([0.9, 0.45, 0.05], 3.0),
            ..scene(vec![
                object(cube(), plain(Mat4::IDENTITY)),
                object(
                    ball(),
                    MeshDraw {
                        selected: true,
                        ..plain(Mat4::from_translation(AT_BALL))
                    },
                ),
            ])
        },
    ));
    list.push((
        "edges",
        Scene {
            edge_width: 2.0,
            ..scene(cube_and_ball(|m| MeshDraw {
                edges: true,
                edge_color: [1.0, 1.0, 1.0, 0.6],
                ..plain(m)
            }))
        },
    ));
    list.push((
        "wireframe",
        Scene {
            show_faces: false,
            ..scene(cube_and_ball(|m| MeshDraw {
                edges: true,
                edge_color: [0.9, 0.9, 0.9, 0.8],
                ..plain(m)
            }))
        },
    ));
    list.push((
        "points",
        scene(vec![object(
            ball(),
            MeshDraw {
                points: Some(([1.0, 0.8, 0.2, 1.0], 5.0)),
                ..plain(Mat4::from_translation(Vec3::new(60.0, 0.0, 50.0)))
            },
        )]),
    ));
    list.push(("overlay", {
        let mut overlay = Overlay::default();
        let red = [1.0, 0.1, 0.1, 1.0];
        overlay.point(Vec3::new(50.0, -50.0, 100.0), 9.0, red);
        overlay.point(Vec3::new(-50.0, 50.0, 0.0), 9.0, red);
        overlay.line(
            Vec3::new(-50.0, -50.0, 100.0),
            Vec3::new(50.0, -50.0, 100.0),
            4.0,
            [0.2, 0.6, 1.0, 1.0],
        );
        overlay.triangle(
            [
                Vec3::new(-50.0, -50.0, 0.0),
                Vec3::new(50.0, -50.0, 0.0),
                Vec3::new(50.0, -50.0, 100.0),
            ],
            [1.0, 0.6, 0.0, 0.4],
        );
        overlay.line_on_top(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, 160.0),
            3.0,
            [0.2, 1.0, 0.3, 1.0],
        );
        Scene {
            overlay,
            ..scene(vec![object(cube(), plain(Mat4::IDENTITY))])
        }
    }));
    list.push(("marks", marks()));
    list.push((
        "painted",
        Scene {
            textures: true,
            ..scene(vec![
                object(
                    cube(),
                    MeshDraw {
                        surface: painted(1, render::PaintPreview::Lit),
                        ..plain(Mat4::IDENTITY)
                    },
                ),
                object(
                    ball(),
                    MeshDraw {
                        surface: painted(1, render::PaintPreview::Toon),
                        ..plain(Mat4::from_translation(AT_BALL))
                    },
                ),
            ])
        },
    ));
    list.push((
        "checker",
        Scene {
            textures: true,
            ..scene(vec![
                object(
                    cube(),
                    MeshDraw {
                        surface: SurfaceDraw::Checker { squares: 8.0 },
                        ..plain(Mat4::IDENTITY)
                    },
                ),
                object(
                    ball(),
                    MeshDraw {
                        surface: SurfaceDraw::NumberedChecker { hue: 0.3 },
                        ..plain(Mat4::from_translation(AT_BALL))
                    },
                ),
            ])
        },
    ));
    list.push((
        "stretch",
        scene(vec![
            object(
                cube(),
                MeshDraw {
                    surface: SurfaceDraw::Stretch {
                        density: 0.01,
                        part: 0,
                    },
                    ..plain(Mat4::from_scale(Vec3::new(1.6, 1.0, 1.0)))
                },
            ),
            object(
                ball(),
                MeshDraw {
                    surface: SurfaceDraw::Stretch {
                        density: 0.004,
                        part: 0,
                    },
                    ..plain(Mat4::from_translation(AT_BALL))
                },
            ),
        ]),
    ));
    list.push(("matcaps", {
        let matcap = |look: u8, masked: bool, at: Vec3| MeshDraw {
            surface: SurfaceDraw::Matcap { look, masked },
            ..plain(Mat4::from_translation(at))
        };
        let ball_mesh = ball();
        // The right half of the first ball masked.
        let mask: Vec<u8> = ball_mesh
            .point_slots()
            .map(|p| if p.is_some_and(|p| p.x > 0.0) { 255 } else { 0 })
            .collect();
        Scene {
            camera: Camera::looking_at(
                Vec3::new(120.0, -380.0, 140.0),
                Vec3::new(120.0, 0.0, 40.0),
            ),
            ..scene(vec![
                Object {
                    mask: Some(mask),
                    ..object(ball_mesh, matcap(0, true, Vec3::new(0.0, 0.0, 50.0)))
                },
                object(ball(), matcap(1, false, Vec3::new(120.0, 0.0, 50.0))),
                object(ball(), matcap(2, false, Vec3::new(240.0, 0.0, 50.0))),
            ])
        }
    }));
    list.push((
        "outlines",
        Scene {
            look: standard_look(),
            ..scene(vec![
                Object {
                    outline: true,
                    ..object(
                        cube(),
                        MeshDraw {
                            outline: Some(([0.05, 0.05, 0.08, 1.0], 8.0)),
                            ..plain(Mat4::IDENTITY)
                        },
                    )
                },
                object(ball(), plain(Mat4::from_translation(AT_BALL))),
            ])
        },
    ));
    // What a vertex carries besides its place, shading and UV: its
    // polygon's material and its corner's colour, a band of them where
    // the surface is smooth (vertices doubled along it).
    list.push(("vertex_colours", {
        let coloured = |m: Mat4, colours: &[[f32; 3]]| MeshDraw {
            palette: palette_of(colours),
            surface: SurfaceDraw::VertexColours,
            ..plain(m)
        };
        let middle = |mesh: &mesh::Mesh, face: mesh::FaceId| {
            let own = mesh.face(face).unwrap();
            own.iter().map(|v| mesh.position(*v).unwrap()).sum::<Vec3>() / own.len() as f32
        };
        // Every corner of `mesh` coloured by where it and its polygon's
        // middle are.
        let colour_corners = |mesh: &mut mesh::Mesh, of: &dyn Fn(Vec3, Vec3) -> [u8; 4]| {
            let mut list = Vec::new();
            for (face, own) in mesh.faces() {
                let at = middle(mesh, face);
                for v in own {
                    list.push((face, *v, of(mesh.position(*v).unwrap(), at)));
                }
            }
            mesh::colours::set_colours(mesh, &list);
        };
        let faces_where = |mesh: &mesh::Mesh, is: &dyn Fn(Vec3) -> bool| -> Vec<mesh::FaceId> {
            let all = mesh.faces().map(|(f, _)| f);
            all.filter(|f| is(middle(mesh, *f))).collect()
        };
        // The cube: its top a second material, the corners of its sides
        // tinted by where they are, so each side shows a gradient.
        let mut cube = cube();
        let bounds = cube.bounds().unwrap();
        let top = faces_where(&cube, &|at| at.z > bounds.max.z - 1.0);
        assert_eq!(top.len(), 1);
        mesh::material::set_material(&mut cube, &top, 1);
        colour_corners(&mut cube, &|p, middle| {
            let level = |x: f32| if x > 0.0 { 255 } else { 90 };
            let from = p - bounds.centre();
            // The top is left unpainted (alpha 0): its material shows.
            let alpha = if middle.z > bounds.max.z - 1.0 {
                0
            } else {
                255
            };
            [level(from.x), level(-from.y), level(from.z), alpha]
        });
        // The ball: its upper half a third material, a band of polygons
        // round its middle painted red.
        let mut ball = ball();
        let height = ball.bounds().unwrap().centre().z;
        let upper = faces_where(&ball, &|at| at.z > height);
        assert!(!upper.is_empty());
        mesh::material::set_material(&mut ball, &upper, 2);
        colour_corners(&mut ball, &|_, at| {
            // Unpainted outside the band: the two materials show.
            if (at.z - height).abs() < 15.0 {
                [230, 40, 40, 255]
            } else {
                [255, 255, 255, 0]
            }
        });
        let grey = [0.75, 0.75, 0.75];
        scene(vec![
            object(cube, coloured(Mat4::IDENTITY, &[grey, [0.25, 0.5, 0.9]])),
            object(
                ball,
                coloured(
                    Mat4::from_translation(AT_BALL),
                    &[[0.9, 0.65, 0.25], grey, [0.35, 0.7, 0.45]],
                ),
            ),
        ])
    }));
    // A round shape's outline seen close (decision 0318): the standard
    // ball selected, with cavity, as a new ball first shows. The back of
    // the ball once showed through along the outline here, as a dark
    // ragged band, and the selection's outline ran in stairs.
    let close_ball = |edges: bool| Scene {
        look: standard_look(),
        show_cavity: true,
        selection: ([0.9, 0.45, 0.05], 2.0),
        camera: Camera::looking_at(Vec3::new(75.0, -95.0, 105.0), Vec3::new(28.0, -10.0, 78.0)),
        ..scene(vec![object(
            ball(),
            MeshDraw {
                selected: true,
                edges,
                edge_color: [0.9, 0.45, 0.05, 0.9],
                ..plain(Mat4::IDENTITY)
            },
        )])
    };
    list.push(("round_outline", close_ball(false)));
    // The same with its edges shown: they lie on the surface as before,
    // hidden behind a depth of their own.
    list.push(("round_outline_wires", close_ball(true)));
    list.push(("flat_front", {
        let view = tools::Navigator::for_view(tools::ViewKind::Front);
        Scene {
            camera: *view.camera(),
            focus: view.pivot(),
            grid_plane: [Vec3::X, Vec3::Z],
            ..scene(cube_and_ball(|m| MeshDraw {
                edges: true,
                ..plain(m)
            }))
        }
    }));
    culling_scenes(&mut list);
    smoothing_scenes(&mut list);
    look_scenes(&mut list);
    list
}

/// The scenes for the new looks (the viewport overhaul, milestone 6): a
/// few shapes sitting together with soft corners off and on in each of the
/// viewport's looks, in a flat view and without smoothing; the two newer
/// matcaps; and a painted glow in the Realistic and Godot previews, with
/// its spill and without.
fn look_scenes(list: &mut Vec<(&'static str, Scene)>) {
    let group = |look, soft_corners| {
        let slab = |at: Vec3, scale: Vec3| {
            object(
                cube(),
                plain(Mat4::from_translation(at) * Mat4::from_scale(scale)),
            )
        };
        Scene {
            look,
            soft_corners,
            show_cavity: true,
            camera: Camera::looking_at(Vec3::new(190.0, -330.0, 240.0), Vec3::new(5.0, 10.0, 40.0)),
            ..scene(vec![
                slab(Vec3::ZERO, Vec3::new(3.0, 2.2, 0.12)),
                slab(Vec3::new(0.0, 116.0, 0.0), Vec3::new(3.0, 0.1, 1.4)),
                slab(Vec3::new(-75.0, 30.0, 12.0), Vec3::splat(0.8)),
                slab(Vec3::new(-68.0, 38.0, 92.0), Vec3::splat(0.4)),
                object(
                    ball(),
                    plain(Mat4::from_translation(Vec3::new(30.0, 10.0, 12.0))),
                ),
                object(
                    ball(),
                    plain(
                        Mat4::from_translation(Vec3::new(85.0, -60.0, 12.0))
                            * Mat4::from_scale(Vec3::splat(0.4)),
                    ),
                ),
            ])
        }
    };
    for (off, on, look) in [
        ("soft_classic_off", "soft_classic", CLASSIC),
        ("soft_standard_off", "soft_standard", standard_look()),
        ("soft_studio_off", "soft_studio", studio_look()),
        ("soft_dusk_off", "soft_dusk", dusk_look()),
    ] {
        list.push((off, group(look, false)));
        list.push((on, group(look, true)));
    }
    list.push((
        "soft_no_smoothing",
        Scene {
            samples: 1,
            ..group(standard_look(), true)
        },
    ));
    list.push(("soft_flat_view", {
        let seen = group(standard_look(), true);
        Scene {
            camera: Camera {
                ortho_height: Some(260.0),
                ..seen.camera
            },
            ..seen
        }
    }));
    list.push(("more_matcaps", {
        let matcap = |look: u8, at: Vec3| {
            object(
                rounded_cube(),
                MeshDraw {
                    surface: SurfaceDraw::Matcap {
                        look,
                        masked: false,
                    },
                    ..plain(Mat4::from_translation(at) * Mat4::from_rotation_z(0.5))
                },
            )
        };
        let mut ball_too = matcap(4, Vec3::new(205.0, -30.0, 0.0));
        ball_too.mesh = ball();
        Scene {
            look: standard_look(),
            show_cavity: true,
            soft_corners: true,
            camera: Camera::looking_at(Vec3::new(90.0, -380.0, 170.0), Vec3::new(90.0, 0.0, 45.0)),
            ..scene(vec![
                matcap(3, Vec3::new(-20.0, 0.0, 0.0)),
                matcap(4, Vec3::new(100.0, 0.0, 0.0)),
                ball_too,
            ])
        }
    }));
    let glowing = |preview, look, glow| Scene {
        look,
        glow,
        textures: true,
        ..scene(vec![
            object(
                cube(),
                MeshDraw {
                    surface: painted(GLOWING, preview),
                    ..plain(Mat4::IDENTITY)
                },
            ),
            object(ball(), plain(Mat4::from_translation(AT_BALL))),
        ])
    };
    use render::PaintPreview::{Godot, Realistic};
    for (name, preview, look, glow) in [
        ("glow_realistic_off", Realistic, standard_look(), false),
        ("glow_realistic", Realistic, standard_look(), true),
        ("glow_godot_off", Godot, studio_look(), false),
        ("glow_godot", Godot, studio_look(), true),
    ] {
        list.push((name, glowing(preview, look, glow)));
    }
}

/// The painted texture that glows, by key.
const GLOWING: u64 = 4;

/// Its glow map: a blue ring round an orange dot.
fn glow_map() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64_i32 {
        for x in 0..64_i32 {
            let from = ((x - 32).pow(2) + (y - 32).pow(2)) as f32;
            rgba.extend_from_slice(&match from.sqrt() {
                d if d < 7.0 => [255, 120, 30, 255],
                d if (18.0..23.0).contains(&d) => [40, 190, 255, 255],
                _ => [0, 0, 0, 255],
            });
        }
    }
    rgba
}

/// Its colour: plain and dark.
fn dark_paint() -> Vec<u8> {
    [70, 74, 84, 255].repeat(64 * 64)
}

/// The scenes for smoother lines and highlights (the viewport overhaul,
/// milestone 5): edges, dots, the overlay, the grid and the axes at
/// shallow slopes, with a selected ball, drawn with four samples a pixel
/// and (Smoothing off) with one; and white shapes under the standard and
/// the studio light, whose highlights roll off.
fn smoothing_scenes(list: &mut Vec<(&'static str, Scene)>) {
    // Turned a little, so its edges cross the pixels at shallow slopes.
    let turned = Mat4::from_rotation_z(0.12);
    let at = |x, y, z| turned.transform_point3(Vec3::new(x, y, z));
    let lines = |samples| {
        let accent = [0.9, 0.45, 0.05, 1.0];
        let mut overlay = Overlay::default();
        overlay.triangle(
            [
                at(-50.0, -50.0, 100.0),
                at(50.0, -50.0, 100.0),
                at(50.0, 50.0, 100.0),
            ],
            [0.9, 0.45, 0.05, 0.45],
        );
        overlay.line(at(-50.0, -50.0, 100.0), at(50.0, -50.0, 100.0), 4.5, accent);
        overlay.line(
            at(50.0, -50.0, 0.0),
            at(50.0, -50.0, 100.0),
            2.0,
            [0.25, 0.75, 0.95, 0.7],
        );
        overlay.point(at(-50.0, -50.0, 100.0), 11.0, accent);
        overlay.line_on_top(
            Vec3::new(-90.0, -70.0, 10.0),
            Vec3::new(120.0, -60.0, 30.0),
            1.5,
            [0.2, 0.75, 0.95, 0.95],
        );
        Scene {
            look: standard_look(),
            show_cavity: true,
            selection: ([0.9, 0.45, 0.05], 2.0),
            overlay,
            samples,
            ..scene(vec![
                object(
                    cube(),
                    MeshDraw {
                        edges: true,
                        edge_color: [0.95, 0.95, 0.97, 0.7],
                        points: Some(([0.85, 0.85, 0.85, 0.95], 6.0)),
                        ..plain(turned)
                    },
                ),
                object(
                    ball(),
                    MeshDraw {
                        selected: true,
                        ..plain(Mat4::from_translation(AT_BALL))
                    },
                ),
            ])
        }
    };
    list.push(("smooth_lines", lines(4)));
    list.push(("smooth_lines_off", lines(1)));
    // The wireframe with nothing behind it.
    list.push((
        "smooth_wireframe",
        Scene {
            look: standard_look(),
            show_faces: false,
            ..scene(vec![
                object(
                    cube(),
                    MeshDraw {
                        edges: true,
                        edge_color: [0.85, 0.86, 0.9, 0.75],
                        ..plain(turned)
                    },
                ),
                object(
                    ball(),
                    MeshDraw {
                        edges: true,
                        edge_color: [0.85, 0.86, 0.9, 0.75],
                        ..plain(Mat4::from_translation(AT_BALL))
                    },
                ),
            ])
        },
    ));
    let white = |look| Scene {
        look,
        ..scene(cube_and_ball(|m| MeshDraw {
            palette: palette_of(&[[1.0; 3]]),
            ..plain(m)
        }))
    };
    list.push(("white_standard", white(standard_look())));
    list.push(("white_studio", white(studio_look())));
}

/// A ball of 201 600 triangles (about 100 000 four-sided polygons): a
/// mesh of 200 000 or more is drawn in chunks (decision 0316).
fn dense_ball() -> mesh::Mesh {
    mesh::samples::heavy_ball(101_250, 50.0)
}

/// A point `distance` along the standard camera's line of sight through
/// `pixel` of the picture.
fn along(pixel: [f32; 2], distance: f32) -> Vec3 {
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    camera().ray_through(Vec2::from(pixel), size).at(distance)
}

/// The scenes for drawing only what can be seen (the viewport overhaul,
/// milestone 3): objects at and past the view's edges and behind the
/// camera, mirrored and scaled placements, lines, dots and outlines that
/// reach into view from objects outside it, and meshes drawn in chunks.
/// First drawn by the renderer before it left anything out, so leaving
/// out must change no pixel.
fn culling_scenes(list: &mut Vec<(&'static str, Scene)>) {
    let edged = |m: Mat4| MeshDraw {
        edges: true,
        edge_color: [1.0, 1.0, 1.0, 0.7],
        ..plain(m)
    };
    let ball_at = |at: Vec3| Mat4::from_translation(at - Vec3::Z * 50.0);
    // A ball half in view at each edge, a cube across a corner, a ball
    // wholly past the left edge and a cube behind the camera.
    list.push((
        "at_the_edges",
        Scene {
            edge_width: 2.0,
            ..scene(vec![
                object(ball(), edged(ball_at(along([0.0, 80.0], 420.0)))),
                object(ball(), edged(ball_at(along([256.0, 80.0], 380.0)))),
                object(ball(), edged(ball_at(along([128.0, 0.0], 400.0)))),
                object(ball(), edged(ball_at(along([128.0, 160.0], 300.0)))),
                object(
                    cube(),
                    MeshDraw {
                        points: Some(([1.0, 0.8, 0.2, 1.0], 6.0)),
                        ..edged(Mat4::from_translation(along([256.0, 0.0], 520.0)))
                    },
                ),
                object(ball(), edged(ball_at(along([-200.0, 80.0], 400.0)))),
                object(
                    cube(),
                    edged(Mat4::from_translation(
                        camera().position - camera().forward() * 300.0,
                    )),
                ),
                object(cube(), plain(Mat4::IDENTITY)),
            ])
        },
    ));
    // Placements that mirror, stretch and turn their shapes, each across
    // an edge of the view.
    list.push(("mirrored_and_scaled", {
        let placed = |at: Vec3, turn: f32, scale: Vec3| {
            edged(
                Mat4::from_translation(at) * Mat4::from_rotation_z(turn) * Mat4::from_scale(scale),
            )
        };
        Scene {
            edge_width: 3.0,
            ..scene(vec![
                object(
                    rounded_cube(),
                    placed(along([4.0, 90.0], 380.0), 0.3, Vec3::new(-1.0, 1.0, 1.0)),
                ),
                object(
                    cube(),
                    placed(along([250.0, 70.0], 420.0), 0.6, Vec3::new(3.0, 0.3, 1.5)),
                ),
                object(
                    cube(),
                    placed(along([120.0, 6.0], 460.0), -0.4, Vec3::new(-2.0, 1.0, 0.5)),
                ),
                object(
                    ball(),
                    placed(along([128.0, 90.0], 300.0), 0.0, Vec3::splat(0.2)),
                ),
                object(
                    rounded_cube(),
                    placed(along([150.0, 158.0], 260.0), 1.0, Vec3::new(0.5, -1.5, 0.4)),
                ),
            ])
        }
    }));
    // A flat view, 3.75 cm a pixel, showing X from -480 to 480 and Z from
    // -200 to 400. Three cubes lie wholly outside it, two pixels past an
    // edge, and what is drawn round them reaches back in: edges 8 pixels
    // wide past the right edge, dots 12 pixels across past the left one,
    // and an outline 20 cm wide below the bottom.
    list.push(("reaching_into_a_flat_view", {
        let view = tools::Navigator::for_view(tools::ViewKind::Front);
        let pixel = 3.75;
        Scene {
            camera: *view.camera(),
            focus: view.pivot(),
            grid_plane: [Vec3::X, Vec3::Z],
            edge_width: 8.0,
            ..scene(vec![
                object(
                    cube(),
                    MeshDraw {
                        edge_color: [1.0, 1.0, 1.0, 1.0],
                        ..edged(Mat4::from_translation(Vec3::X * (530.0 + 2.0 * pixel)))
                    },
                ),
                object(
                    cube(),
                    MeshDraw {
                        points: Some(([1.0, 0.8, 0.2, 1.0], 12.0)),
                        ..plain(Mat4::from_translation(Vec3::X * -(530.0 + 2.0 * pixel)))
                    },
                ),
                Object {
                    outline: true,
                    ..object(
                        cube(),
                        MeshDraw {
                            outline: Some(([0.9, 0.3, 0.1, 1.0], 20.0)),
                            ..plain(Mat4::from_translation(Vec3::Z * -(300.0 + 2.0 * pixel)))
                        },
                    )
                },
                object(ball(), edged(Mat4::from_translation(Vec3::Z * 50.0))),
            ])
        }
    }));
    // Only the cube can be seen: a ball behind the camera and another far
    // to the left, both with edges and dots, draw nothing.
    list.push(("behind_the_camera", {
        let hidden = |at: Vec3| MeshDraw {
            points: Some(([1.0, 0.8, 0.2, 1.0], 6.0)),
            ..edged(ball_at(at))
        };
        scene(vec![
            object(cube(), plain(Mat4::IDENTITY)),
            object(
                ball(),
                hidden(camera().position - camera().forward() * 200.0),
            ),
            object(ball(), hidden(along([-900.0, 80.0], 400.0))),
        ])
    }));
    // A mesh of 200 000 triangles, whole in view, with cavity.
    list.push((
        "dense_whole",
        Scene {
            look: standard_look(),
            show_cavity: true,
            ..scene(vec![
                object(
                    dense_ball(),
                    plain(Mat4::from_translation(Vec3::new(65.0, 0.0, 0.0))),
                ),
                object(cube(), plain(Mat4::from_translation(Vec3::X * -60.0))),
            ])
        },
    ));
    // The same mesh far away, beside a cube close by: drawn from its
    // simplified copy (decision 0316), which must look as the picture
    // does, drawn in full.
    list.push((
        "far_heavy",
        Scene {
            look: standard_look(),
            show_cavity: true,
            ..scene(vec![
                object(
                    dense_ball(),
                    plain(Mat4::from_translation(
                        along([150.0, 62.0], 900.0) - Vec3::Z * 50.0,
                    )),
                ),
                object(cube(), plain(Mat4::from_translation(Vec3::X * -20.0))),
            ])
        },
    ));
    // The same mesh seen so close that most of it is outside the view,
    // its edges shown.
    list.push((
        "dense_close",
        Scene {
            camera: Camera::looking_at(Vec3::new(40.0, -62.0, 78.0), Vec3::new(12.0, -30.0, 62.0)),
            edge_width: 1.5,
            ..scene(vec![object(dense_ball(), edged(Mat4::IDENTITY))])
        },
    ));
    // A painted ball of three material slots, each with its own texture,
    // seen close: every slot's part must be drawn with its texture.
    list.push(("painted_slots", {
        let mut ball = mesh::Primitive::Sphere(mesh::SphereParams {
            radius: 50.0,
            sides: 96,
            rings: 48,
        })
        .mesh();
        let middle = |mesh: &mesh::Mesh, face: mesh::FaceId| {
            let own = mesh.face(face).unwrap();
            own.iter().map(|v| mesh.position(*v).unwrap()).sum::<Vec3>() / own.len() as f32
        };
        let centre = ball.bounds().unwrap().centre();
        // Slot 1 for the upper half's left, slot 2 for a band low down.
        for (slot, is) in [
            (1, (|at: Vec3| at.z > 0.0 && at.x < 0.0) as fn(Vec3) -> bool),
            (2, |at: Vec3| at.z < -20.0),
        ] {
            let all = ball.faces().map(|(f, _)| f);
            let faces: Vec<mesh::FaceId> = all.filter(|f| is(middle(&ball, *f) - centre)).collect();
            assert!(!faces.is_empty());
            mesh::material::set_material(&mut ball, &faces, slot);
        }
        let mut textures = [0u64; PALETTE_SIZE];
        textures[..3].copy_from_slice(&[1, 2, 3]);
        let surface = match painted(1, render::PaintPreview::Lit) {
            SurfaceDraw::Painted {
                preview,
                light,
                bump,
                glow,
                environment,
                exposure,
                cut_out,
                ..
            } => SurfaceDraw::Painted {
                textures,
                preview,
                light,
                bump,
                glow,
                environment,
                exposure,
                cut_out,
            },
            other => other,
        };
        Scene {
            textures: true,
            camera: Camera::looking_at(Vec3::new(60.0, -110.0, 90.0), Vec3::new(-10.0, 0.0, 45.0)),
            ..scene(vec![object(
                ball,
                MeshDraw {
                    surface,
                    palette: palette_of(&[[0.8, 0.8, 0.8], [0.3, 0.3, 0.3], [0.6, 0.5, 0.2]]),
                    ..plain(Mat4::from_translation(Vec3::Z * 50.0))
                },
            )])
        }
    }));
    // Two balls in one mesh at exactly the same place, the first red and
    // the second blue: where two triangles are at the same depth, the
    // one drawn first shows, so the order they are drawn in must stay.
    list.push(("doubled_faces", {
        let one = mesh::Primitive::Sphere(mesh::SphereParams {
            radius: 50.0,
            sides: 48,
            rings: 24,
        })
        .mesh();
        let mut both = mesh::Mesh::new();
        let mut colours = Vec::new();
        for colour in [[220, 50, 40, 255], [40, 70, 220, 255]] {
            let points: Vec<mesh::VertexId> = one
                .vertices()
                .map(|(_, p)| both.add_vertex(p).unwrap())
                .collect();
            let number: std::collections::HashMap<mesh::VertexId, usize> = one
                .vertices()
                .enumerate()
                .map(|(i, (v, _))| (v, i))
                .collect();
            for (_, corners) in one.faces() {
                let own: Vec<mesh::VertexId> = corners.iter().map(|v| points[number[v]]).collect();
                let face = both.add_face(&own).unwrap();
                colours.extend(own.iter().map(|v| (face, *v, colour)));
            }
        }
        mesh::colours::set_colours(&mut both, &colours);
        Scene {
            camera: Camera::looking_at(Vec3::new(60.0, -130.0, 100.0), Vec3::new(0.0, 0.0, 50.0)),
            ..scene(vec![object(
                both,
                MeshDraw {
                    surface: SurfaceDraw::VertexColours,
                    ..plain(Mat4::from_translation(Vec3::Z * 50.0))
                },
            )])
        }
    }));
    // These scenes' light meshes are cut into small chunks, as heavy
    // meshes are: the pictures were drawn from whole meshes, so chunks at
    // the view's edges, mirrored and scaled, of each material slot and of
    // triangles in the same place must be drawn just as those were.
    for (name, scene) in list.iter_mut() {
        let chunk_triangles = match *name {
            "at_the_edges" => 48,
            "mirrored_and_scaled" => 2,
            "reaching_into_a_flat_view" => 4,
            "painted_slots" => 300,
            "doubled_faces" => 100,
            _ => continue,
        };
        for object in &mut scene.objects {
            object.chunking = Chunking {
                from_triangles: 0,
                chunk_triangles,
            };
        }
    }
}

/// A small painted texture: a warm and a cool stripe with a dot. Key 1
/// is as it was first drawn; 2 has its red and green swapped and 3 its
/// red and blue, so each material slot's texture can be told apart.
fn paint_texture(key: u64) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let dot = (x - 32_i32).pow(2) + (y - 32_i32).pow(2) < 100;
            let [r, g, b, a]: [u8; 4] = if dot {
                [250, 240, 200, 255]
            } else if (x / 16 + y / 16) % 2 == 0 {
                [200, 70, 40, 255]
            } else {
                [40, 110, 190, 255]
            };
            rgba.extend_from_slice(&match key {
                2 => [g, r, b, a],
                3 => [b, g, r, a],
                _ => [r, g, b, a],
            });
        }
    }
    rgba
}

/// A stand-in for the numbered checker image: squares of two colours
/// with a lighter corner in each.
fn checker_image() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(128 * 128 * 4);
    for y in 0..128 {
        for x in 0..128 {
            let corner = x % 32 < 8 && y % 32 < 8;
            let pixel = if corner {
                [240, 240, 240, 255]
            } else if (x / 32 + y / 32) % 2 == 0 {
                [90, 120, 200, 255]
            } else {
                [200, 160, 90, 255]
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    rgba
}

/// Draws `scene` as the app would and reads the picture back, with what
/// the frame cost.
fn draw(gpu: &Gpu, scene: &Scene) -> (Vec<u8>, FrameStats) {
    draw_as(gpu, scene, true, false)
}

/// Draws `scene` the plain way: everything drawn wherever it is and
/// every mesh whole, never in chunks. The reference pictures are made
/// like this, so that leaving out what is out of view and drawing meshes
/// in chunks (decision 0316) are checked against a drawing without them.
fn draw_plain(gpu: &Gpu, scene: &Scene) -> (Vec<u8>, FrameStats) {
    draw_as(gpu, scene, false, true)
}

/// Draws `scene` with what is out of view left out (`cull`) or
/// everything drawn, its meshes cut as the scene says or all `whole`.
fn draw_as(gpu: &Gpu, scene: &Scene, cull: bool, whole: bool) -> (Vec<u8>, FrameStats) {
    let how = (scene.look.frame.finish, scene.samples);
    draw_finished(gpu, scene, cull, whole, how)
}

/// The same with the finer finish or without, and with `samples` samples
/// a pixel (decision 0316), whatever the scene says.
fn draw_finished(
    gpu: &Gpu,
    scene: &Scene,
    cull: bool,
    whole: bool,
    (finish, samples): (bool, u32),
) -> (Vec<u8>, FrameStats) {
    let mut renderer = ViewportRenderer::new(&gpu.device, GpuSupport::of(&gpu.adapter));
    let target = renderer.create_target_with(&gpu.device, SIZE, samples);
    if scene.textures {
        for key in 1..=3 {
            let rgba = paint_texture(key);
            renderer.set_paint_texture(&gpu.device, &gpu.queue, key, 64, &rgba);
        }
        renderer.set_paint_texture(&gpu.device, &gpu.queue, GLOWING, 64, &dark_paint());
        let glow = render::PaintMap::Glow;
        renderer.set_paint_map(&gpu.device, &gpu.queue, GLOWING, glow, 64, &glow_map());
        renderer.set_grid_image(&gpu.device, &gpu.queue, 128, &checker_image());
    }
    let mut draws = Vec::new();
    for (i, object) in scene.objects.iter().enumerate() {
        let key = i as u64 + 1;
        let chunking = if whole {
            Chunking::WHOLE
        } else {
            object.chunking
        };
        let mut geometry =
            MeshGeometry::shaded_in_chunks(&object.mesh, mesh::Hardness::Marked, chunking);
        if let Some(mask) = &object.mask {
            geometry.shade_points(&object.mesh, mask, None);
        }
        renderer.set_mesh(&gpu.device, key, &geometry);
        // A heavy mesh's simplified copy, as the app makes one once the
        // shape has stayed still (decision 0316).
        if !whole {
            let mesh = std::sync::Arc::new(object.mesh.clone());
            let copy = geometry.simplifying(&mesh).and_then(|job| job.run());
            if let (Some(copy), Some(version)) = (copy, renderer.mesh_version(key)) {
                assert!(renderer.set_simplified(&gpu.device, key, version, &geometry, &copy));
            }
        }
        if object.outline {
            renderer.set_outline(&gpu.device, key, &render::OutlineGeometry::of(&object.mesh));
        }
        draws.push(MeshDraw { key, ..object.draw });
    }
    renderer.set_draws(&gpu.device, &gpu.queue, 0, &draws);
    renderer.set_overlay(&gpu.device, &scene.overlay);
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    let params = FrameParams {
        view_projection: scene.camera.view_projection(size),
        camera_position: scene.camera.position,
        focus: scene.focus,
        sky_top: srgb(scene.look.top),
        sky_horizon: srgb(scene.look.horizon),
        ground: srgb(scene.look.bottom),
        fine_spacing: None,
        flat_height: scene.camera.ortho_height,
        grid_plane: scene.grid_plane,
        look: FrameLook {
            finish,
            ..scene.look.frame
        },
    };
    let setup = FrameSetup {
        show_faces: scene.show_faces,
        show_cavity: scene.show_cavity,
        soft_corners: scene.soft_corners,
        glow: scene.glow,
        show_grid: scene.show_grid,
        edge_width: scene.edge_width,
        selection_outline: scene.selection,
        rims: scene.rims,
        cull,
        ..FrameSetup::new(params)
    };
    let stats = renderer.render(&gpu.device, &gpu.queue, &target, &setup);
    (
        read_pixels(&gpu.device, &gpu.queue, &target).unwrap(),
        stats,
    )
}

/// What each scene's frame may cost at most (decision 0316: counted,
/// not timed): render passes, draw calls, triangles and draws over the
/// whole view. The grid's axes add 500 one-pixel lines to every scene
/// with the grid.
fn budget(name: &str) -> Option<(u32, u32, u64, u32)> {
    Some(match name {
        // The backdrop, the grid and the axes, in two passes.
        // (The axes' 500 pieces are two triangles each, not one-pixel
        // lines, where lines fade their own sides: the finer finish.)
        "empty" => (2, 3, 3, 2),
        // The cube's 12 triangles and the ball's 528.
        "classic" | "painted" | "checker" | "stretch" | "vertex_colours" => (2, 5, 543, 2),
        "standard_look" | "studio_look" | "dusk_look" | "white_standard" | "white_studio" => {
            (2, 5, 1_543, 2)
        }
        // Cavity: a third pass and one more draw over the view.
        "cavity" => (3, 6, 720, 3),
        "cavity_close" => (3, 6, 9_216, 3),
        "selection_outline" => (3, 6, 544, 3),
        // The ball close: cavity and the selection's outline over the
        // view; with its edges, the ball again behind them.
        "round_outline" => (3, 5, 1_532, 3),
        "round_outline_wires" => (4, 7, 3_164, 3),
        // Each edge two triangles. The surfaces are drawn again as the
        // depth their edges are hidden behind (decision 0318): a third
        // pass, two more draws and their 540 triangles again.
        "edges" | "flat_front" => (3, 9, 2211, 2),
        // No surfaces: nothing to draw again.
        "wireframe" => (2, 5, 1131, 2),
        // Each point two triangles; the ball's 528 again behind them.
        "points" => (3, 6, 1705, 2),
        // The cube's 12 again behind the overlay.
        "overlay" => (3, 9, 36, 2),
        // Every mark three times: its rim in two steps, and itself.
        "marks" => (4, 36, 2_800, 3),
        "matcaps" => (2, 6, 1587, 2),
        // The outline shell's 12 triangles.
        "outlines" => (2, 6, 1_555, 2),
        // Milestone 3's scenes, with what is out of view left out. Where
        // edges or dots are shown, the surfaces are drawn again behind
        // them (decision 0318): a third pass.
        "at_the_edges" => (3, 27, 8_203, 2),
        // Chunks of two triangles: many draws.
        "mirrored_and_scaled" => (3, 70, 3_365, 2),
        "reaching_into_a_flat_view" => (3, 10, 2_259, 2),
        // The backdrop, the grid and the cube, and the cube again behind
        // the lines: of the two balls out of view, nothing.
        "behind_the_camera" => (3, 5, 27, 2),
        "dense_whole" => (3, 6, 202_616, 3),
        // The ball from its simplified copy: a seventh of its 201 600
        // triangles, and the cube's 12.
        "far_heavy" => (3, 6, 30_100, 3),
        "dense_close" => (3, 9, 684_691, 2),
        "painted_slots" => (2, 9, 7_327, 2),
        "doubled_faces" => (2, 7, 3_239, 2),
        // The cube and the ball twice (the second time behind the lines),
        // the cube's edges, dots and overlay, the axes, and one draw for
        // cavity and the selection's outline.
        "smooth_lines" | "smooth_lines_off" => (4, 14, 2_165, 3),
        "smooth_wireframe" => (2, 5, 2_131, 2),
        // Four slabs and two balls, with cavity.
        "soft_classic_off" => (3, 10, 1_108, 3),
        "soft_standard_off" | "soft_studio_off" | "soft_dusk_off" => (3, 10, 2_108, 3),
        // Soft corners: three passes of one draw each in small images.
        "soft_classic" => (6, 13, 1_111, 6),
        "soft_standard" | "soft_studio" | "soft_dusk" | "soft_no_smoothing" | "soft_flat_view" => {
            (6, 13, 2_111, 6)
        }
        "more_matcaps" => (6, 10, 2_200, 6),
        "glow_realistic_off" | "glow_godot_off" => (2, 5, 1_543, 2),
        // What glows drawn alone (the cube and the ball again), nine
        // steps spreading it, and laying it on.
        "glow_realistic" | "glow_godot" => (13, 17, 2_093, 12),
        _ => return None,
    })
}

/// Whether the scenes asked for (`PICTURES`, a part of a name; all without)
/// have `name` among them.
fn wanted(name: &str) -> bool {
    std::env::var("PICTURES").map_or(true, |part| name.contains(&part))
}

/// Whether `stats` keep to `name`'s budget.
fn within_budget(name: &str, stats: &FrameStats) -> Result<(), String> {
    let Some((passes, draws, triangles, whole_view)) = budget(name) else {
        return Err(format!("{name}: no budget"));
    };
    let got = (
        stats.passes,
        stats.draws,
        stats.triangles,
        stats.whole_view_draws,
    );
    if got.0 > passes || got.1 > draws || got.2 > triangles || got.3 > whole_view {
        return Err(format!(
            "{name}: over budget: (passes, draws, triangles, whole-view draws) {got:?} against {:?}",
            (passes, draws, triangles, whole_view)
        ));
    }
    Ok(())
}

fn stored(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/pictures")
        .join(format!("{name}.png"))
}

fn failed_dir() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        PathBuf::from,
    );
    target.join("pictures-failed")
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

/// The pixels that differ, bright on black.
fn difference_image(got: &[u8], want: &[u8]) -> Vec<u8> {
    got.chunks(4)
        .zip(want.chunks(4))
        .flat_map(|(a, b)| {
            let off = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
            let v = if off > LEVELS { 255 } else { off * 40 };
            [v, v, v, 255]
        })
        .collect()
}

fn save(path: &Path, rgba: &[u8]) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    image::save_buffer(
        path,
        rgba,
        SIZE[0],
        SIZE[1],
        image::ExtendedColorType::Rgba8,
    )
    .unwrap();
}

#[test]
fn every_scene_looks_as_its_reference_picture() {
    let Some(gpu) = gpu() else { return };
    let bless = std::env::var_os("BLESS_PICTURES").is_some();
    let mut failures = Vec::new();
    let mut names = Vec::new();
    for (name, scene) in scenes() {
        names.push(name);
        if !wanted(name) {
            continue;
        }
        let (got, stats) = draw(&gpu, &scene);
        if let Err(why) = within_budget(name, &stats) {
            failures.push(why);
        }
        let path = stored(name);
        if bless {
            save(&path, &draw_plain(&gpu, &scene).0);
            continue;
        }
        let Ok(want) = image::open(&path) else {
            failures.push(format!(
                "{name}: no reference picture (bless with BLESS_PICTURES=1)"
            ));
            continue;
        };
        let want = want.to_rgba8();
        if want.dimensions() != (SIZE[0], SIZE[1]) {
            failures.push(format!("{name}: the reference picture is the wrong size"));
            continue;
        }
        let (share, most) = difference(&got, want.as_raw());
        // Shown with --nocapture.
        eprintln!(
            "{name}: {:.3}% of pixels off, at most {most} levels; {} passes, {} draws, {} \
             triangles, {} over the whole view; left out: {} objects, {} chunks, {} triangles; \
             {} from a simplified copy",
            share * 100.0,
            stats.passes,
            stats.draws,
            stats.triangles,
            stats.whole_view_draws,
            stats.culled_objects,
            stats.culled_chunks,
            stats.culled_triangles,
            stats.simplified_objects
        );
        if share > STRAY_SHARE {
            let dir = failed_dir();
            save(&dir.join(format!("{name}.png")), &got);
            save(
                &dir.join(format!("{name}-difference.png")),
                &difference_image(&got, want.as_raw()),
            );
            failures.push(format!(
                "{name}: {:.2}% of pixels differ (at most {most} levels); saved in {}",
                share * 100.0,
                dir.display()
            ));
        }
    }
    // Every stored picture belongs to a scene.
    if let Ok(entries) =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures"))
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "png")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && !names.contains(&stem)
            {
                failures.push(format!("{stem}.png belongs to no scene"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn leaving_out_what_is_out_of_view_changes_no_pixel() {
    // Every scene drawn twice, once with everything out of view left out
    // and once with everything drawn wherever it is: the same picture,
    // to the last bit (decision 0316).
    let Some(gpu) = gpu() else { return };
    let mut left_out = Vec::new();
    let mut simplified = Vec::new();
    for (name, scene) in scenes() {
        if !wanted(name) {
            continue;
        }
        let (kept, stats) = draw(&gpu, &scene);
        let (all, everything) = draw_as(&gpu, &scene, false, false);
        assert!(kept == all, "{name}: leaving out changed the picture");
        // The same with the finish turned round, whose lines reach further
        // or less far, and without several samples a pixel.
        let finish = scene.look.frame.finish;
        for how in [(!finish, scene.samples), (finish, 1), (!finish, 1)] {
            let (kept, _) = draw_finished(&gpu, &scene, true, false, how);
            let (all, _) = draw_finished(&gpu, &scene, false, false, how);
            assert!(kept == all, "{name}, {how:?}: leaving out changed it");
        }
        // And against the plain way, every mesh whole: the same but for
        // a level's rounding where see-through edges overlap and are
        // drawn in another order.
        let (plain, _) = draw_plain(&gpu, &scene);
        let (share, most) = difference(&kept, &plain);
        if stats.simplified_objects == 0 {
            assert!(most <= 1, "{name}: {most} levels from the plain drawing");
        } else {
            // A heavy mesh drawn from its simplified copy isn't the same
            // to the pixel, only to the eye: within the pictures'
            // tolerance (decision 0316).
            assert!(share <= STRAY_SHARE, "{name}: {share} of pixels differ");
            simplified.push(name);
        }
        assert_eq!(
            (
                everything.culled_objects,
                everything.culled_chunks,
                everything.culled_triangles
            ),
            (0, 0, 0),
            "{name}"
        );
        assert!(stats.triangles <= everything.triangles, "{name}");
        assert!(stats.draws <= everything.draws || stats.culled_chunks > 0);
        if stats.culled_triangles > 0 {
            left_out.push(name);
        }
    }
    if std::env::var_os("PICTURES").is_some() {
        return;
    }
    // The scenes made for it do leave something out; the others have
    // everything in view.
    for name in [
        "at_the_edges",
        "mirrored_and_scaled",
        "reaching_into_a_flat_view",
        "behind_the_camera",
        "dense_close",
        "painted_slots",
        "doubled_faces",
    ] {
        assert!(left_out.contains(&name), "{name} left nothing out");
    }
    // And only the far heavy shape is drawn from a simplified copy.
    assert_eq!(simplified, ["far_heavy"]);
}

#[test]
fn the_comparison_allows_a_little_drift_but_not_a_change() {
    let want = vec![100u8; 256 * 4];
    let mut got = want.clone();
    // Every pixel three levels off: allowed.
    for v in &mut got {
        *v += 3;
    }
    assert_eq!(difference(&got, &want), (0.0, 3));
    // One pixel in 256 far off: allowed (under half a percent).
    got[0] = 200;
    assert!(difference(&got, &want).0 <= STRAY_SHARE);
    // Two in 256: not.
    got[4] = 200;
    assert!(difference(&got, &want).0 > STRAY_SHARE);
}

#[test]
fn a_frame_over_its_budget_is_caught() {
    let mut stats = FrameStats {
        passes: 2,
        draws: 3,
        triangles: 3,
        whole_view_draws: 2,
        ..FrameStats::default()
    };
    assert!(within_budget("empty", &stats).is_ok());
    stats.whole_view_draws = 3;
    assert!(
        within_budget("empty", &stats).is_err(),
        "a pass over the view more"
    );
    stats.whole_view_draws = 2;
    stats.triangles = 4;
    assert!(within_budget("empty", &stats).is_err());
    assert!(within_budget("no such scene", &FrameStats::default()).is_err());
    // Every scene has a budget.
    for (name, _) in scenes() {
        assert!(budget(name).is_some(), "{name}");
    }
}
