//! Connects the viewport renderer (the `render` crate) to the window's
//! wgpu device and to egui, so the panel can show the rendered image.

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use render::{
    FrameParams, FrameSetup, GpuSupport, Mark, MeshDraw, MeshGeometry, Overlay, PickRequest,
    Pipelines, Rims, ViewportRenderer as GpuRenderer, ViewportTarget,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use ui::{
    ComponentOverlay, OverlayStyle, PickAsk, PickReply, Picked, SceneDrawing, Shading, VIEW_COUNT,
    ViewportRenderer, ViewportView,
};
use words::{text, tr, trf};

/// Every point of an edited object in the Points mode: small light dots,
/// across in pixels.
const POINT_SIZE: f32 = 6.0;
/// Selected points: the largest dots, in the accent colour, so the
/// selection is the clearest thing in the view (decision 0126).
const SELECTED_POINT_SIZE: f32 = 11.0;
/// The point under the mouse: nearly as large, in a lighter accent.
const HOVERED_POINT_SIZE: f32 = 10.0;
/// Objects' edges (decision 0221), in points.
const EDGE_WIDTH: f32 = 1.0;

/// How many pixels make a point for `pixels_per_point` (decision 0221):
/// the screen's scale, at least 1 so nothing gets thinner than a pixel,
/// and kept in range.
fn points_scale(pixels_per_point: f32) -> f32 {
    if pixels_per_point.is_finite() {
        pixels_per_point.clamp(1.0, 4.0)
    } else {
        1.0
    }
}

/// The outline round selected objects (decision 0220), in points.
const SELECTION_OUTLINE: f32 = 2.0;
/// Selected edges: the thickest lines in the view.
const SELECTED_LINE_WIDTH: f32 = 4.5;
/// The edge under the mouse, or the polygon's outline.
const HOVERED_LINE_WIDTH: f32 = 4.0;
/// The border of the selected polygons (decision 0372): thinner than a
/// selected edge, as it stands for what lies inside it.
const SELECTED_BORDER_WIDTH: f32 = 2.0;
/// With High contrast on: the selection larger still (and every mark's
/// dark rim twice as wide, `ui::marks::rim`).
const CONTRAST_GROWTH: f32 = 1.5;
/// Light grey, linear space, for an edited object's points and edges.
const PLAIN_POINT: [f32; 4] = [0.85, 0.85, 0.85, 0.95];
const PLAIN_LINE: [f32; 4] = [0.9, 0.9, 0.9, 0.45];
/// A selected object's edges: the accent, nearly opaque.
const SELECTED_EDGE_ALPHA: f32 = 0.9;
/// How faint a selected object's dense wireframe may fade from afar: a
/// little of the accent stays, so the selection still shows.
const SELECTED_FAINTEST: f32 = 0.25;
/// How see-through the tint on selected and hovered polygons is.
const SELECTED_TINT: f32 = 0.45;
const HOVERED_TINT: f32 = 0.3;
/// With High contrast, selected polygons are tinted more strongly.
const CONTRAST_TINT: f32 = 0.6;
/// Plain edges in the Shaded with wires look: clear light lines on the
/// grey surface, linear space.
const WIRE_LINE: [f32; 4] = [0.95, 0.95, 0.97, 0.4];
/// Plain edges in the Wireframe look, with no surface behind them.
const WIREFRAME_LINE: [f32; 4] = [0.85, 0.86, 0.9, 0.75];
/// How faint a dense wireframe may fade in the Wireframe look: with no
/// surface, a heavy shape seen from afar would otherwise vanish.
const WIREFRAME_FAINTEST: f32 = 0.3;

/// Hard edges (Display → Show hard edges): light cyan, thinner than the
/// selection, so they never outshine it (decision 0126), linear space.
/// (No longer see-through: their dark rim would show in them.)
const HARD_LINE: [f32; 4] = [0.25, 0.75, 0.95, 0.9];
const HARD_LINE_WIDTH: f32 = 2.0;
/// Seams (Display → Show seams, and the UV mode): orange, as thick as hard
/// edges, drawn over them where both are, linear space.
const SEAM_LINE: [f32; 4] = [1.0, 0.36, 0.05, 0.95];
/// Display → Bake seams (decision 0249): seams on smooth edges, where a
/// normal-map bake shows a line, in red; hard edges with no seam, where
/// the bake smears, in yellow.
const BAKE_SEAM_LINE: [f32; 4] = [0.95, 0.12, 0.15, 0.95];
const BAKE_UNSPLIT_LINE: [f32; 4] = [1.0, 0.85, 0.1, 0.95];
/// The baker's cage (decision 0251): see-through cyan.
const CAGE_LINE: [f32; 4] = [0.1, 0.85, 0.95, 0.45];
/// Edges where seams are preferred, and where none may go (decision
/// 0111): the UV Editor's pale orange and blue.
const SEAM_PREFER_LINE: [f32; 4] = [1.0, 0.58, 0.1, 0.9];
const SEAM_NEVER_LINE: [f32; 4] = [0.07, 0.38, 1.0, 0.95];
/// Creased edges (decision 0143): magenta, as thick as hard edges.
const CREASE_LINE: [f32; 4] = [0.9, 0.1, 0.75, 0.9];
/// Edges with a bevel weight (decision 0149): lime green, as thick as
/// hard edges.
const BEVEL_WEIGHT_LINE: [f32; 4] = [0.45, 0.9, 0.08, 0.9];
/// Normals (Display → Show normals): light violet, thin.
const NORMAL_LINE: [f32; 4] = [0.6, 0.5, 1.0, 1.0];
const NORMAL_LINE_WIDTH: f32 = 1.5;
/// A curve's line (decision 0138): light, as thick as hard edges, linear
/// space; a selected curve's is the accent, a little thicker.
const CURVE_LINE: [f32; 4] = [0.88, 0.88, 0.92, 0.95];
const CURVE_LINE_WIDTH: f32 = 2.0;
const SELECTED_CURVE_WIDTH: f32 = 3.0;
/// A curve's handles and unselected points in the Points mode: grey,
/// thin lines and small dots.
const HANDLE_LINE: [f32; 4] = [0.62, 0.64, 0.7, 0.9];
const HANDLE_LINE_WIDTH: f32 = 1.25;
/// Collision shapes (decision 0151): warm yellow, thin, so they read as
/// a guide round the shape rather than part of it, linear space.
const COLLISION_LINE: [f32; 4] = [0.95, 0.75, 0.1, 0.9];
const COLLISION_LINE_WIDTH: f32 = 1.5;
/// A deformer's helper (decision 0158): light cyan, thin, so it reads as
/// a guide apart from collision shapes and the selection, linear space.
const HELPER_LINE: [f32; 4] = [0.2, 0.75, 0.95, 0.95];
const HELPER_LINE_WIDTH: f32 = 1.5;
/// The lines inside polygons where the export cuts them into triangles
/// (decision 0161): faint and thin, a little fainter than the shape's own
/// edges in the wire looks, so the polygons still read, linear space.
const TRIANGLE_LINE: [f32; 4] = [0.85, 0.87, 0.95, 0.3];
const TRIANGLE_LINE_WIDTH: f32 = 1.0;
/// How far towards white the hovered colour is from the accent, so what
/// is under the mouse stands out from what is selected.
const HOVER_LIFT: f32 = 0.45;

/// The order lines and points are drawn in: marks first, then what is
/// under the mouse, the selection last so it lies on top of everything
/// (decision 0126).
fn layer(style: OverlayStyle) -> u8 {
    match style {
        OverlayStyle::Curve
        | OverlayStyle::Handle
        | OverlayStyle::Collision
        | OverlayStyle::Helper
        | OverlayStyle::Triangle => 0,
        OverlayStyle::CurveSelected => 1,
        OverlayStyle::Normal | OverlayStyle::Cage => 0,
        OverlayStyle::SeamPrefer | OverlayStyle::SeamNever => 1,
        OverlayStyle::Hard | OverlayStyle::Crease | OverlayStyle::BevelWeight => 2,
        OverlayStyle::Seam | OverlayStyle::BakeSeam | OverlayStyle::BakeUnsplit => 3,
        OverlayStyle::SelectedBorder => 4,
        OverlayStyle::Hovered => 5,
        OverlayStyle::Selected => 6,
    }
}

/// The renderer's overlay for the interface's description of it: selected
/// elements in `accent` (linear colour), the hovered one lighter, the
/// selection drawn last and largest, and each with the dark rim
/// `ui::marks` says (decision 0372). With `contrast` (Settings → Interface
/// → High contrast), the selection is larger still, and rims wider.
#[cfg(test)]
fn overlay_geometry(overlay: &ComponentOverlay, accent: [f32; 3], contrast: bool) -> Overlay {
    overlay_geometry_at(overlay, accent, contrast, 1.0)
}

/// The same, its lines and points `scale` pixels a point wide (decision
/// 0221: the screen's scale), so they look the same on any screen.
fn overlay_geometry_at(
    overlay: &ComponentOverlay,
    accent: [f32; 3],
    contrast: bool,
    scale: f32,
) -> Overlay {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let [r, g, b] = accent;
    let lift = |c: f32| c + (1.0 - c) * HOVER_LIFT;
    let selected = [r, g, b, 1.0];
    let hovered = [lift(r), lift(g), lift(b), 1.0];
    let grow = if contrast { CONTRAST_GROWTH } else { 1.0 };
    let mark = |width: f32, color: [f32; 4]| Mark {
        width: width * scale,
        color,
        rim: ui::marks::rim(width, contrast) * scale,
    };
    let mut out = Overlay::default();
    for (triangle, style) in &overlay.tints {
        let color = match style {
            OverlayStyle::Hovered => [hovered[0], hovered[1], hovered[2], HOVERED_TINT],
            _ if contrast => [r, g, b, CONTRAST_TINT],
            _ => [r, g, b, SELECTED_TINT],
        };
        out.triangle(*triangle, color);
    }
    let mut lines: Vec<&([glam::Vec3; 2], OverlayStyle)> = overlay.lines.iter().collect();
    lines.sort_by_key(|(_, style)| layer(*style));
    for ([a, b2], style) in lines {
        let (width, color) = match style {
            OverlayStyle::Selected => (SELECTED_LINE_WIDTH * grow, selected),
            OverlayStyle::SelectedBorder => (SELECTED_BORDER_WIDTH * grow, selected),
            OverlayStyle::Hovered => (HOVERED_LINE_WIDTH * grow, hovered),
            OverlayStyle::Hard => (HARD_LINE_WIDTH, HARD_LINE),
            OverlayStyle::Seam => (HARD_LINE_WIDTH, SEAM_LINE),
            OverlayStyle::BakeSeam => (HARD_LINE_WIDTH * 1.5, BAKE_SEAM_LINE),
            OverlayStyle::Cage => (NORMAL_LINE_WIDTH, CAGE_LINE),
            OverlayStyle::BakeUnsplit => (HARD_LINE_WIDTH * 1.5, BAKE_UNSPLIT_LINE),
            OverlayStyle::SeamPrefer => (NORMAL_LINE_WIDTH, SEAM_PREFER_LINE),
            OverlayStyle::SeamNever => (HARD_LINE_WIDTH, SEAM_NEVER_LINE),
            OverlayStyle::Crease => (HARD_LINE_WIDTH, CREASE_LINE),
            OverlayStyle::BevelWeight => (HARD_LINE_WIDTH, BEVEL_WEIGHT_LINE),
            OverlayStyle::Normal => (NORMAL_LINE_WIDTH, NORMAL_LINE),
            OverlayStyle::Curve => (CURVE_LINE_WIDTH, CURVE_LINE),
            OverlayStyle::CurveSelected => (SELECTED_CURVE_WIDTH * grow, selected),
            OverlayStyle::Handle => (HANDLE_LINE_WIDTH, HANDLE_LINE),
            OverlayStyle::Collision => (COLLISION_LINE_WIDTH, COLLISION_LINE),
            OverlayStyle::Helper => (HELPER_LINE_WIDTH, HELPER_LINE),
            OverlayStyle::Triangle => (TRIANGLE_LINE_WIDTH, TRIANGLE_LINE),
        };
        let look = mark(width, color);
        // A deformer's helper runs through its shape: drawn over it
        // (decision 0158).
        if *style == OverlayStyle::Helper {
            out.stroke_on_top([*a, *b2], &look);
            continue;
        }
        out.stroke([*a, *b2], &look);
    }
    let mut points: Vec<&(glam::Vec3, OverlayStyle)> = overlay.points.iter().collect();
    points.sort_by_key(|(_, style)| layer(*style));
    for (at, style) in points {
        let (size, color) = match style {
            OverlayStyle::Selected | OverlayStyle::SelectedBorder => {
                (SELECTED_POINT_SIZE * grow, selected)
            }
            OverlayStyle::Hovered => (HOVERED_POINT_SIZE * grow, hovered),
            OverlayStyle::Hard => (POINT_SIZE, HARD_LINE),
            OverlayStyle::Seam => (POINT_SIZE, SEAM_LINE),
            OverlayStyle::BakeSeam => (POINT_SIZE, BAKE_SEAM_LINE),
            OverlayStyle::Cage => (POINT_SIZE, CAGE_LINE),
            OverlayStyle::BakeUnsplit => (POINT_SIZE, BAKE_UNSPLIT_LINE),
            OverlayStyle::SeamPrefer => (POINT_SIZE, SEAM_PREFER_LINE),
            OverlayStyle::SeamNever => (POINT_SIZE, SEAM_NEVER_LINE),
            OverlayStyle::Crease => (POINT_SIZE, CREASE_LINE),
            OverlayStyle::BevelWeight => (POINT_SIZE, BEVEL_WEIGHT_LINE),
            OverlayStyle::Normal => (POINT_SIZE, NORMAL_LINE),
            OverlayStyle::Curve | OverlayStyle::CurveSelected => (POINT_SIZE, CURVE_LINE),
            OverlayStyle::Handle => (POINT_SIZE, PLAIN_POINT),
            OverlayStyle::Collision => (POINT_SIZE, COLLISION_LINE),
            OverlayStyle::Helper => (POINT_SIZE, HELPER_LINE),
            OverlayStyle::Triangle => (POINT_SIZE, TRIANGLE_LINE),
        };
        out.dot(*at, &mark(size, color));
    }
    out
}

/// The dark rims round objects' edges and dots and the selection's outline
/// (decision 0372), at `scale` pixels a point.
fn rims(contrast: bool, scale: f32) -> Rims {
    let round = |width: f32| ui::marks::rim(width, contrast) * scale;
    Rims {
        edges: round(EDGE_WIDTH),
        dots: ui::marks::rim(EDGE_WIDTH, contrast) * scale,
        outline: round(SELECTION_OUTLINE),
        light_left: ui::marks::LIGHT_LEFT,
    }
}

/// How each object's mesh is drawn: where it is, its edges in the accent
/// when selected (plain while its elements are being edited) and clearer
/// in the wire looks, and every point shown in the Points mode.
#[cfg(test)]
fn mesh_draws(
    scene: &SceneDrawing,
    accent: [f32; 3],
    shading: Shading,
    edges: bool,
) -> Vec<MeshDraw> {
    mesh_draws_showing(
        scene,
        accent,
        (shading, edges),
        ui::Surface::Plain,
        (ui::PaintPreview::Lit, 0.0, ui::Environment::Studio, 0.0),
        &HashMap::new(),
        false,
    )
}

/// The same, with surfaces showing `surface` (decision 0102); each
/// object's texel density, for the stretch view, from its uploaded
/// geometry in `densities` (by key). With the Edges switch off (decision
/// 0220), surfaces are drawn without their edges and selected objects are
/// outlined instead.
fn mesh_draws_showing(
    scene: &SceneDrawing,
    accent: [f32; 3],
    (shading, edges): (Shading, bool),
    surface: ui::Surface,
    preview: (ui::PaintPreview, f32, ui::Environment, f32),
    densities: &HashMap<u64, f32>,
    checker_per_object: bool,
) -> Vec<MeshDraw> {
    let (preview, light_turn, environment, exposure) = preview;
    let paint_preview = match preview {
        ui::PaintPreview::Lit => render::PaintPreview::Lit,
        ui::PaintPreview::Unlit => render::PaintPreview::Unlit,
        ui::PaintPreview::Toon => render::PaintPreview::Toon,
        ui::PaintPreview::Godot => render::PaintPreview::Godot,
        ui::PaintPreview::Values => render::PaintPreview::Values,
        ui::PaintPreview::Squint => render::PaintPreview::Squint,
        ui::PaintPreview::GodotToon => render::PaintPreview::GodotToon,
        ui::PaintPreview::Realistic => render::PaintPreview::Realistic,
        ui::PaintPreview::Roughness => render::PaintPreview::Roughness,
        ui::PaintPreview::Metal => render::PaintPreview::Metal,
        ui::PaintPreview::Height => render::PaintPreview::Height,
        ui::PaintPreview::Glow => render::PaintPreview::Glow,
    };
    let [r, g, b] = accent;
    let (plain, edited_line, least) = match shading {
        Shading::Shaded => (WIRE_LINE, PLAIN_LINE, 0.0),
        Shading::Wireframe => (
            WIREFRAME_LINE,
            [PLAIN_LINE[0], PLAIN_LINE[1], PLAIN_LINE[2], 0.8],
            WIREFRAME_FAINTEST,
        ),
    };
    let edges = edges || !shading.shows_faces();
    scene
        .items
        .iter()
        .filter(|item| item.transform.is_finite())
        .map(|item| {
            // A curve's points are drawn over it (decision 0138): its
            // solid shows plainly selected.
            let edited = item.selected && scene.editing && item.curve.is_none();
            MeshDraw {
                key: item.id.get(),
                model: item.transform,
                // A cutter is all edges (decision 0135).
                edges: edges || item.outline,
                // A cutter is an outline only (decision 0135).
                faces: !item.outline,
                // The selection outlined round its surfaces (decision
                // 0220); an object being edited shows its parts instead.
                selected: item.selected && !edited && !item.outline && shading.shows_faces(),
                // What is selected or under the mouse in the Points,
                // Edges and Polygons modes is drawn on its surface: the
                // surface drawn must be the real one, however far away
                // (decision 0316).
                full_detail: item.selected && scene.editing,
                edge_color: if edited {
                    edited_line
                } else if item.selected {
                    [r, g, b, SELECTED_EDGE_ALPHA]
                } else if item.outline {
                    WIREFRAME_LINE
                } else {
                    plain
                },
                points: (edited && scene.points).then_some((PLAIN_POINT, POINT_SIZE)),
                faintest: if item.outline {
                    // An outline never fades away entirely: it is all
                    // there is of a cutter.
                    WIREFRAME_FAINTEST.max(least)
                } else if item.selected && !edited {
                    SELECTED_FAINTEST.max(least)
                } else {
                    least
                },
                palette: render::palette(&item.colors),
                surface: match surface {
                    ui::Surface::Plain => render::SurfaceDraw::Plain,
                    ui::Surface::Checker => render::SurfaceDraw::Checker {
                        squares: ui::checker_squares(scene.texture_size),
                    },
                    ui::Surface::Stretch | ui::Surface::StretchAngle | ui::Surface::StretchSize => {
                        render::SurfaceDraw::Stretch {
                            density: densities.get(&item.id.get()).copied().unwrap_or(0.0),
                            part: match surface {
                                ui::Surface::StretchAngle => 1,
                                ui::Surface::StretchSize => 2,
                                _ => 0,
                            },
                        }
                    }
                    // The picture goes where the numbered checker's image
                    // goes (decision 0244), unturned.
                    ui::Surface::Texture => render::SurfaceDraw::NumberedChecker { hue: 0.0 },
                    ui::Surface::NumberedChecker => render::SurfaceDraw::NumberedChecker {
                        hue: if checker_per_object {
                            ui::checker_hue(item.id.get())
                        } else {
                            0.0
                        },
                    },
                    ui::Surface::VertexColours => render::SurfaceDraw::VertexColours,
                    ui::Surface::Painted => {
                        let mut textures = [0u64; render::PALETTE_SIZE];
                        for (slot, key) in textures.iter_mut().zip(&item.textures) {
                            *slot = *key;
                        }
                        render::SurfaceDraw::Painted {
                            textures,
                            preview: paint_preview,
                            light: light_turn.to_radians(),
                            bump: paint::channel::HEIGHT_DEPTH,
                            glow: item.glow,
                            environment: environment.index(),
                            exposure,
                            cut_out: item.cut_out,
                        }
                    }
                },
                // Its cartoon outline (decision 0201).
                outline: item.toon_outline.map(|o| {
                    let [r, g, b] = o
                        .colour
                        .map(|c| render::srgb_to_linear(f32::from(c) / 255.0));
                    ([r, g, b, 1.0], o.width)
                }),
            }
        })
        .collect()
}

/// The tiles of `now` that aren't the very same as `before`'s (an image of
/// its size).
fn changed_tiles(before: &paint::Image, now: &paint::Image) -> Vec<usize> {
    let same = |(a, b): (&Option<paint::Tile>, &Option<paint::Tile>)| match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    before
        .tiles()
        .iter()
        .zip(now.tiles())
        .enumerate()
        .filter(|(_, pair)| !same(*pair))
        .map(|(index, _)| index)
        .collect()
}

/// The `width` × `height` pixels of a tile (rows of [`paint::TILE`]
/// pixels), transparent for a tile nobody painted.
fn tile_pixels(tile: Option<&Vec<u8>>, width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0u8; (width * height * 4) as usize];
    if let Some(tile) = tile {
        for row in 0..height as usize {
            let from = row * paint::TILE as usize * 4;
            let to = row * width as usize * 4;
            out[to..to + width as usize * 4]
                .copy_from_slice(&tile[from..from + width as usize * 4]);
        }
    }
    out
}

/// From this many polygons a new shape's GPU geometry is worked out on
/// another thread, so the window keeps working
/// ([decision 0035](../../../docs/decisions/0035-heavy-meshes.md)).
const BACKGROUND_FROM: usize = 50_000;

/// How many pixels apart an object's edges appear in `view`, around its
/// middle: its average edge length seen from there. `None` when it can't
/// be told (the middle is behind the camera).
fn edge_spacing(view: &ViewportView, middle: glam::Vec3, length: f32) -> Option<f32> {
    let towards = (middle - view.camera_position).normalize_or_zero();
    let mut across = towards.cross(glam::Vec3::Z);
    if across.length() < 1e-3 {
        across = towards.cross(glam::Vec3::X);
    }
    let [w, h] = view.size_px.map(|v| v.max(1) as f32);
    let screen = |p: glam::Vec3| {
        let clip = view.view_projection * p.extend(1.0);
        (clip.w > 1e-5).then(|| glam::Vec2::new(clip.x / clip.w * w, clip.y / clip.w * h) * 0.5)
    };
    Some(screen(middle)?.distance(screen(middle + across.normalize_or_zero() * length)?))
}

/// Leaves out what would be too dense to see in `view`: every point of a
/// heavy shape seen from afar, and its edges unless it is selected (a
/// selected one keeps a faint tint). The shaders fade them out anyway;
/// leaving them out saves the graphics card drawing millions of
/// invisible dots and lines.
fn leave_out_dense(draws: &mut [MeshDraw], view: &ViewportView, meshes: &HashMap<u64, Uploaded>) {
    for (draw, item) in draws
        .iter_mut()
        .zip(view.scene.items.iter().filter(|i| i.transform.is_finite()))
    {
        let Some(uploaded) = meshes.get(&draw.key) else {
            continue;
        };
        let Some(bounds) = item.drawn.bounds() else {
            continue;
        };
        let scale = (draw.model.x_axis.truncate().length()
            + draw.model.y_axis.truncate().length()
            + draw.model.z_axis.truncate().length())
            / 3.0;
        let middle = draw.model.transform_point3(bounds.centre());
        let length = uploaded.geometry.edge_length * scale;
        let Some(spacing) = edge_spacing(view, middle, length) else {
            continue;
        };
        if spacing < POINTS_FADED_BELOW {
            draw.points = None;
        }
        if spacing < EDGES_FADED_BELOW && draw.faintest == 0.0 {
            draw.edges = false;
        }
    }
}

/// Below this many pixels apart, the shader has faded every point out.
const POINTS_FADED_BELOW: f32 = 2.0;
/// Below this many pixels apart, the shader has faded plain edges out.
const EDGES_FADED_BELOW: f32 = 1.5;

/// An object's mesh as last uploaded.
struct Uploaded {
    mesh: Arc<mesh::Mesh>,
    geometry: MeshGeometry,
    /// The mask shown in its vertices (decision 0310).
    mask: Option<Arc<[u8]>>,
    /// A shape whose points moved since its shading was last worked out
    /// (decisions 0313 and 0372): the shape it was worked out for, and when the
    /// points last moved. Once they have stayed still a moment, whether
    /// any edge turned sharp or soft is checked once, instead of every
    /// frame of a stroke.
    unchecked: Option<(Arc<mesh::Mesh>, Instant)>,
    /// When its vertices last changed (a new shape, moved points, a
    /// mask): its simplified copy is made once it has stayed still a
    /// moment.
    changed: Instant,
    /// Its simplified copy for drawing it from afar (decision 0316).
    simpler: Simpler,
}

/// Where a heavy shape's simplified copy stands (decision 0316). The
/// renderer lets go of a copy the moment the shape's vertices change,
/// and takes one only for the shape it was made from, so nothing here
/// can make a stale copy show: this only decides when to make one.
enum Simpler {
    /// None for the shape as it is now: one is made once the shape has
    /// stayed still for [`SHADING_SETTLES`].
    Wanted,
    /// Being made on another thread, from the shape the renderer held
    /// under this number.
    Making(u64, std::thread::JoinHandle<Option<render::Simplified>>),
    /// On the graphics card; or there is nothing to gain from one (a
    /// light shape, or one that keeps most of its triangles).
    Settled,
}

impl Uploaded {
    /// A shape just uploaded.
    fn new(mesh: Arc<mesh::Mesh>, geometry: MeshGeometry, mask: Option<Arc<[u8]>>) -> Self {
        let simpler = if geometry.triangle_count() >= render::SIMPLIFY_FROM_TRIANGLES {
            Simpler::Wanted
        } else {
            Simpler::Settled
        };
        Self {
            mesh,
            geometry,
            mask,
            unchecked: None,
            changed: Instant::now(),
            simpler,
        }
    }

    /// Its vertices changed: a simplified copy of what it was is gone
    /// from the renderer, and one of what it is now is wanted once it
    /// stays still. (One still being made is refused when it arrives.)
    fn touched(&mut self) {
        self.changed = Instant::now();
        let heavy = self.geometry.triangle_count() >= render::SIMPLIFY_FROM_TRIANGLES;
        if heavy && matches!(self.simpler, Simpler::Settled) {
            self.simpler = Simpler::Wanted;
        }
    }
}

/// How long a heavy shape's points must stay still before its shading by
/// angle is checked (decision 0313).
const SHADING_SETTLES: Duration = Duration::from_millis(300);

/// Brings the mask shown in `old`'s vertices up to date with `mask`
/// (decision 0310), uploading only the vertices of points whose value
/// changed. Returns `false` when the mask went away: the geometry is then
/// built afresh, so its vertex colours come back as painted.
fn shade_mask(
    old: &mut Uploaded,
    mask: &Option<Arc<[u8]>>,
    renderer: &mut render::ViewportRenderer,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    key: u64,
) -> bool {
    match (&old.mask, mask) {
        (None, None) => true,
        (Some(a), Some(b)) if Arc::ptr_eq(a, b) => true,
        (_, None) => false,
        (before, Some(now)) => {
            let changed: Vec<mesh::VertexId> = match before {
                Some(before) if before.len() == now.len() => before
                    .iter()
                    .zip(now.iter())
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                    .map(|(i, _)| mesh::VertexId::from_raw(i as u32))
                    .collect(),
                _ => (0..now.len())
                    .map(|i| mesh::VertexId::from_raw(i as u32))
                    .collect(),
            };
            let update = old.geometry.shade_points(&old.mesh, now, Some(&changed));
            renderer.update_mesh(device, queue, key, &old.geometry, &update);
            old.mask = Some(Arc::clone(now));
            old.touched();
            true
        }
    }
}

/// The image one view is drawn into, and the egui texture showing it.
struct SlotImage {
    target: ViewportTarget,
    /// The size last asked for (the target may be clamped smaller).
    requested_size: [u32; 2],
    texture: egui::TextureId,
}

/// Draws the viewport with the same GPU device the window uses: one image
/// per view, so the four-view layout can show them side by side.
pub struct GpuViewport {
    state: RenderState,
    renderer: GpuRenderer,
    /// Whether the computer draws without a graphics card (Mesa's or
    /// Windows' own software driver): Smoothing's Automatic is then Off.
    software: bool,
    images: [Option<SlotImage>; VIEW_COUNT],
    /// The version of the scene drawing, the selection colour and the
    /// shading's hardness the renderer's placements were made for, if any.
    uploaded: Option<(u64, [f32; 3])>,
    /// Each object's mesh on the GPU.
    meshes: HashMap<u64, Uploaded>,
    /// Heavy shapes' geometry being worked out in the background.
    preparing: HashMap<u64, (Arc<mesh::Mesh>, std::thread::JoinHandle<MeshGeometry>)>,
    /// Shapes whose geometry couldn't be worked out, as something went
    /// wrong: not tried again until they change.
    given_up: HashMap<u64, (Arc<mesh::Mesh>, scene::ObjectId)>,
    /// The shape each outlined object's shell was made from (decision
    /// 0201).
    outlined: HashMap<u64, Arc<mesh::Mesh>>,
    /// Shapes too big for the card, with something simpler in their place,
    /// and those whose outline shell was.
    stood_in_for: Vec<scene::ObjectId>,
    without_outline: Vec<scene::ObjectId>,
    /// The same for the overlay.
    uploaded_overlay: Option<(u64, [f32; 3], bool, u32)>,
    /// The colours the numbered checker image on the GPU was made in, if
    /// it has been made (decision 0107).
    grid_for: Option<[[u8; 3]; 2]>,
    /// The texture picture (as a pointer) and mip level uploaded there
    /// instead (decision 0244).
    picture_for: Option<(usize, u32)>,
    /// Each painted texture as last uploaded, by key (decision 0177): a
    /// new image's tiles that are the same tiles are left alone.
    painted: HashMap<(u64, render::PaintMap), paint::Image>,
    /// What each view slot last drew: asked for the same picture again
    /// (nothing changed between frames), it is shown again rather than
    /// drawn anew (decision 0231: the Paint page asks for a frame at the
    /// screen's pace).
    last: [Option<ViewportView>; VIEW_COUNT],
    /// The Material mode's preview (decision 0260): a renderer of its own
    /// on the same device, made when first asked for, so its shape and
    /// textures never replace the views' on the graphics card. The second
    /// draws the material compared with it (decision 0291), so the two
    /// never upload over each other.
    preview: [Option<Box<GpuViewport>>; 2],
}

impl GpuViewport {
    /// Sets up viewport rendering on the window's GPU device. The shaders
    /// and pipelines are made once for the device and shared by every
    /// tab's views and the Material mode's previews (decision 0316).
    pub fn new(state: &RenderState) -> Self {
        let pipelines = shared(&state.renderer, || {
            Pipelines::new(&state.device, GpuSupport::of(&state.adapter))
        });
        let renderer = GpuRenderer::sharing(&state.device, pipelines);
        Self {
            renderer,
            software: draws_in_software(&state.adapter.get_info()),
            state: state.clone(),
            images: std::array::from_fn(|_| None),
            uploaded: None,
            meshes: HashMap::new(),
            preparing: HashMap::new(),
            given_up: HashMap::new(),
            outlined: HashMap::new(),
            stood_in_for: Vec::new(),
            without_outline: Vec::new(),
            uploaded_overlay: None,
            grid_for: None,
            picture_for: None,
            painted: HashMap::new(),
            last: Default::default(),
            preview: [None, None],
        }
    }

    /// Brings the painted textures on the GPU up to date (decision 0177):
    /// a new texture, or one whose size changed, whole; otherwise only the
    /// tiles that changed.
    fn upload_painted(&mut self, textures: &[ui::PaintedTexture]) {
        use render::PaintMap;
        // Each texture's maps: its colour, and its realism channels'
        // surface and glow while it has them (decision 0207).
        let mut wanted: Vec<((u64, PaintMap), &paint::Image)> = Vec::new();
        for texture in textures {
            wanted.push(((texture.key, PaintMap::Colour), &texture.image));
            if let Some(maps) = &texture.realism {
                wanted.push(((texture.key, PaintMap::Surface), &maps.surface));
                wanted.push(((texture.key, PaintMap::Glow), &maps.glow));
            }
        }
        let device = &self.state.device;
        self.painted
            .retain(|place, _| wanted.iter().any(|(p, _)| p == place));
        for map in [PaintMap::Colour, PaintMap::Surface, PaintMap::Glow] {
            for key in self.renderer.paint_map_keys(map) {
                if !self.painted.contains_key(&(key, map)) {
                    self.renderer.remove_paint_map(device, key, map);
                }
            }
        }
        for ((key, map), image) in wanted {
            let queue = &self.state.queue;
            let mut changed = true;
            let last = self.painted.get(&(key, map));
            match last
                .filter(|last| last.size() == image.size())
                .map(|last| changed_tiles(last, image))
            {
                // (Most of it: quicker as a whole.)
                Some(tiles) if tiles.len() * 2 <= image.tile_count() => {
                    changed = !tiles.is_empty();
                    for index in tiles {
                        let (x, y, width, height) = image.tile_area(index);
                        let pixels = tile_pixels(image.tile(index).map(|t| &**t), width, height);
                        self.renderer
                            .update_paint_map(queue, key, map, x, y, width, height, &pixels);
                    }
                }
                _ => self.renderer.set_paint_map(
                    &self.state.device,
                    queue,
                    key,
                    map,
                    image.size(),
                    &image.to_rgba(),
                ),
            }
            // Kept only when something changed: copying the tile list of
            // every map each frame added up with large textures (a review
            // found it).
            if changed {
                self.painted.insert((key, map), image.clone());
            }
        }
    }

    /// Brings the objects' meshes on the GPU up to date with `scene`: a
    /// mesh that is the same isn't touched, one whose points only moved is
    /// updated around them, anything else is uploaded whole. A heavy new
    /// shape is worked out on another thread; until it is ready its
    /// object shows its previous shape, if it had one.
    fn upload_meshes(&mut self, scene: &SceneDrawing) {
        let device = &self.state.device;
        let queue = &self.state.queue;
        let mut keys = Vec::with_capacity(scene.items.len());
        for item in &scene.items {
            let key = item.id.get();
            keys.push(key);
            if let Some((mesh, _)) = self.given_up.get(&key) {
                if Arc::ptr_eq(mesh, &item.drawn) {
                    continue;
                }
                self.given_up.remove(&key);
            }
            // Each object's own smoothing (decision 0126).
            let hardness = item.hardness;
            let waiting = self
                .preparing
                .get(&key)
                .is_some_and(|(mesh, _)| Arc::ptr_eq(mesh, &item.drawn));
            // Shading with another hardness (the object's smoothing changed)
            // is built afresh.
            let same = |old: &Uploaded| old.geometry.hardness() == hardness;
            let heavy = item.drawn.face_count() >= BACKGROUND_FROM;
            // A background rebuild of the shape shown now that has finished
            // is swapped in below.
            let ready = waiting
                && self
                    .preparing
                    .get(&key)
                    .is_some_and(|(_, handle)| handle.is_finished());
            match self.meshes.get_mut(&key) {
                Some(old) if !ready && same(old) && Arc::ptr_eq(&old.mesh, &item.drawn) => {
                    if shade_mask(old, &item.mask, &mut self.renderer, (device, queue), key) {
                        // Shown unchanged again after a sculpting stroke:
                        // the boxes its dabs left a little too big are
                        // fitted again (decision 0316), so no more than
                        // what is in view is drawn.
                        if old.geometry.settle_boxes() {
                            self.renderer.update_boxes(key, &old.geometry);
                        }
                        // A heavy shape still a moment after its points
                        // last moved: its shading by angle checked once,
                        // and worked out afresh in the background if an
                        // edge turned sharp or soft.
                        if let Some((base, since)) = &old.unchecked
                            && since.elapsed() >= SHADING_SETTLES
                        {
                            let follows =
                                item.drawn.moved_since(base).is_some_and(|m| {
                                    old.geometry.can_follow(base, &item.drawn, &m)
                                }) && old.geometry.layers_still_right(&item.drawn);
                            old.unchecked = None;
                            if !follows && !heavy {
                                // Light enough to build afresh at once,
                                // on the next frame.
                                self.meshes.remove(&key);
                                continue;
                            }
                            let idle = self
                                .preparing
                                .get(&key)
                                .is_none_or(|(_, handle)| handle.is_finished());
                            if !follows && idle {
                                let mesh = Arc::clone(&item.drawn);
                                let handle = std::thread::spawn(move || {
                                    MeshGeometry::shaded(&mesh, hardness)
                                });
                                self.preparing
                                    .insert(key, (Arc::clone(&item.drawn), handle));
                            }
                        }
                        continue;
                    }
                    // The mask went: built afresh below.
                }
                Some(old)
                    if !ready
                        && same(old)
                        && !waiting
                        && let Some(moved) = item.drawn.moved_since(&old.mesh) =>
                {
                    // Shaded by angle, a move can turn edges sharp or soft.
                    // A light shape is then built afresh at once; a heavy
                    // one follows the move with the shading it had, and is
                    // checked once its points stay still (decision 0313),
                    // then rebuilt in the background if it must be
                    // (decision 0066): not every frame of a stroke.
                    let follows = heavy || old.geometry.can_follow(&old.mesh, &item.drawn, &moved);
                    if follows {
                        let update = old.geometry.moved(&item.drawn, &moved);
                        self.renderer
                            .update_mesh(device, queue, key, &old.geometry, &update);
                        if !update.is_empty() {
                            old.touched();
                        }
                        // (A light one is checked with every move too, but
                        // not for faces that began to be shaded softly.)
                        let base = old
                            .unchecked
                            .take()
                            .map_or_else(|| Arc::clone(&old.mesh), |(base, _)| base);
                        old.unchecked = Some((base, Instant::now()));
                        old.mesh = Arc::clone(&item.drawn);
                        // The same shape again, as when a stroke ends:
                        // the boxes its dabs left a little too big are
                        // fitted again (decision 0316).
                        if moved.is_empty() && old.geometry.settle_boxes() {
                            self.renderer.update_boxes(key, &old.geometry);
                        }
                        if !shade_mask(old, &item.mask, &mut self.renderer, (device, queue), key) {
                            // The mask went: built afresh on the next frame.
                            self.meshes.remove(&key);
                        }
                        continue;
                    }
                }
                _ => {}
            }
            let finished = self
                .preparing
                .get(&key)
                .is_some_and(|(_, handle)| handle.is_finished());
            let geometry = if item.drawn.face_count() < BACKGROUND_FROM {
                Some(MeshGeometry::shaded(&item.drawn, hardness))
            } else if waiting && finished {
                let made = self
                    .preparing
                    .remove(&key)
                    .and_then(|(_, handle)| handle.join().ok());
                if made.is_none() {
                    self.given_up
                        .insert(key, (Arc::clone(&item.drawn), item.id));
                }
                made
            } else {
                // A newer shape waits until the one being worked out is
                // done, so changes in quick succession don't pile up work.
                if !self.preparing.contains_key(&key) || finished {
                    let mesh = Arc::clone(&item.drawn);
                    let handle = std::thread::spawn(move || MeshGeometry::shaded(&mesh, hardness));
                    self.preparing
                        .insert(key, (Arc::clone(&item.drawn), handle));
                }
                None
            };
            if let Some(mut geometry) = geometry {
                // A heavy shape built in the background was built for the
                // shape shown then: its mask is shown now, below.
                if let Some(mask) = &item.mask {
                    geometry.shade_points(&item.drawn, mask, None);
                }
                self.renderer.set_mesh(device, key, &geometry);
                geometry.forget_indices();
                self.meshes.insert(
                    key,
                    Uploaded::new(Arc::clone(&item.drawn), geometry, item.mask.clone()),
                );
            }
        }
        self.meshes.retain(|key, _| keys.contains(key));
        self.preparing.retain(|key, _| keys.contains(key));
        self.given_up.retain(|key, _| keys.contains(key));
        self.renderer.keep_meshes(&keys);
        // Outline shells (decision 0201): made again when the shape
        // changes, dropped when the outline goes.
        for item in &scene.items {
            let key = item.id.get();
            if item.toon_outline.is_none() {
                if self.outlined.remove(&key).is_some() {
                    self.renderer.remove_outline(key);
                }
                continue;
            }
            if self
                .outlined
                .get(&key)
                .is_some_and(|m| Arc::ptr_eq(m, &item.drawn))
            {
                continue;
            }
            let shell = render::OutlineGeometry::of(&item.drawn);
            self.without_outline.retain(|left_out| *left_out != item.id);
            if !self.renderer.set_outline(device, key, &shell) {
                self.without_outline.push(item.id);
            }
            self.outlined.insert(key, Arc::clone(&item.drawn));
        }
        self.outlined.retain(|key, _| keys.contains(key));
        self.without_outline
            .retain(|id| self.outlined.contains_key(&id.get()));
        let shown = scene.items.iter().map(|item| item.id);
        self.stood_in_for = shown
            .filter(|id| self.renderer.stands_in(id.get()))
            .collect();
    }

    /// Moves the heavy shapes' simplified copies along (decision 0316),
    /// without waiting for anything: a copy that another thread has
    /// finished goes to the renderer, which takes it only if the shape
    /// is still the one it was made from; and a heavy shape that has
    /// stayed still a moment without a copy has one started, one shape
    /// at a time.
    fn simplify_heavy_shapes(&mut self) {
        let device = &self.state.device;
        let mut making = false;
        for (key, uploaded) in &mut self.meshes {
            if let Simpler::Making(_, handle) = &uploaded.simpler
                && handle.is_finished()
                && let Simpler::Making(version, handle) =
                    std::mem::replace(&mut uploaded.simpler, Simpler::Settled)
            {
                // Nothing to gain from a copy (or its thread failed):
                // settled, until the shape changes.
                let geometry = &uploaded.geometry;
                if let Ok(Some(copy)) = handle.join()
                    && !self
                        .renderer
                        .set_simplified(device, *key, version, geometry, &copy)
                {
                    // Made from a shape that has changed since.
                    uploaded.simpler = Simpler::Wanted;
                }
            }
            making |= matches!(uploaded.simpler, Simpler::Making(..));
        }
        if making {
            return;
        }
        let ready = |uploaded: &&mut Uploaded| {
            matches!(uploaded.simpler, Simpler::Wanted)
                && uploaded.changed.elapsed() >= SHADING_SETTLES
        };
        let mut keys: Vec<u64> = self.meshes.keys().copied().collect();
        keys.sort_unstable();
        for key in keys {
            let Some(uploaded) = self.meshes.get_mut(&key).filter(ready) else {
                continue;
            };
            let job = uploaded.geometry.simplifying(&uploaded.mesh);
            match (job, self.renderer.mesh_version(key)) {
                (Some(job), Some(version)) => {
                    let handle = std::thread::spawn(move || job.run());
                    uploaded.simpler = Simpler::Making(version, handle);
                    return;
                }
                _ => uploaded.simpler = Simpler::Settled,
            }
        }
    }

    /// A short description of the GPU, for the status bar.
    pub fn describe(&self) -> String {
        let info = self.state.adapter.get_info();
        trf!(
            "Graphics: {} ({})",
            info.name,
            format!("{:?}", info.backend)
        )
    }

    /// Makes sure view `slot` has an image of the requested size with
    /// `samples` samples a pixel (as many of them as the GPU draws with),
    /// registered with egui. Returns `None` for a slot outside the four
    /// views.
    ///
    /// The surfaces a heavy view keeps between frames are part of its
    /// image (decision 0316), so a new one, after the Smoothing setting
    /// changed, starts with none.
    fn prepare_image(&mut self, slot: usize, size: [u32; 2], samples: u32) -> Option<()> {
        let samples = self.renderer.samples(samples);
        let existing = self.images.get(slot)?;
        if existing
            .as_ref()
            .is_some_and(|image| image.requested_size == size && image.target.samples() == samples)
        {
            return Some(());
        }
        let device = &self.state.device;
        let target = self.renderer.create_target_with(device, size, samples);
        // Whether this GPU copies such images faithfully is tried once,
        // now, so that a heavy view can keep its surfaces between frames
        // from the first time it rests (decision 0316).
        self.renderer
            .try_keeping_surfaces(device, &self.state.queue, samples);
        let mut egui_renderer = self.state.renderer.write();
        let texture = match existing {
            Some(image) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(
                    device,
                    target.display_view(),
                    wgpu::FilterMode::Nearest,
                    image.texture,
                );
                image.texture
            }
            None => egui_renderer.register_native_texture(
                device,
                target.display_view(),
                wgpu::FilterMode::Nearest,
            ),
        };
        drop(egui_renderer);
        *self.images.get_mut(slot)? = Some(SlotImage {
            target,
            requested_size: size,
            texture,
        });
        Some(())
    }
}

/// The most the app asks a graphics card for in one buffer: what DirectX
/// 12 allows, and enough for a shape of thirty million polygons.
const LARGEST_BUFFER: u64 = i32::MAX as u64;

/// How the window's device is asked for: as eframe does, but with buffers
/// as big as the card allows (`limits_for`). eframe asks for wgpu's
/// standard 256 MB, which a shape of eleven million polygons goes over;
/// most cards allow 2 GB. What still doesn't fit is drawn simpler.
pub fn wanted() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut options = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
        let standard = Arc::clone(&setup.device_descriptor);
        setup.device_descriptor = Arc::new(move |adapter| {
            let mut device = standard(adapter);
            device.required_limits = limits_for(device.required_limits, &adapter.limits());
            device
        });
    }
    options
}

/// `asked` with the largest buffer the card `allows`, up to
/// [`LARGEST_BUFFER`]. Never more than it allows, as the window wouldn't
/// open then.
fn limits_for(asked: wgpu::Limits, allows: &wgpu::Limits) -> wgpu::Limits {
    let largest = allows.max_buffer_size.min(LARGEST_BUFFER);
    wgpu::Limits {
        max_buffer_size: largest.max(asked.max_buffer_size),
        ..asked
    }
}

/// The graphics card and its driver, for a report of a problem.
pub fn card_in_words(info: &wgpu::AdapterInfo) -> String {
    let driver = format!("{} {}", info.driver, info.driver_info);
    format!("{} ({:?}, {})", info.name, info.backend, driver.trim())
}

/// Whether an adapter draws on the processor, without a graphics card:
/// Mesa's lavapipe, or Windows' own software driver (which Windows uses
/// without a graphics driver, and many virtual machines have).
fn draws_in_software(info: &wgpu::AdapterInfo) -> bool {
    info.device_type == wgpu::DeviceType::Cpu
}

/// What each window's GPU shares between renderers, by the window's
/// render state (one per window, so one per device), while anything uses
/// it.
type SharedBy<P> = Vec<(Weak<dyn std::any::Any + Send + Sync>, Weak<P>)>;
static SHARED: Mutex<SharedBy<Pipelines>> = Mutex::new(Vec::new());

/// The pipelines shared on the GPU that `key` (a window's render state)
/// belongs to (decision 0316): those already made for it while a renderer
/// still uses them, otherwise `make`'s. So every tab's views and the
/// Material mode's previews build the shaders and pipelines once.
fn shared<K: std::any::Any + Send + Sync>(
    key: &Arc<K>,
    make: impl FnOnce() -> Arc<Pipelines>,
) -> Arc<Pipelines> {
    shared_in(&SHARED, key, make)
}

/// What `cache` holds for `key`, or `make`'s, kept there while both are
/// in use.
fn shared_in<K: std::any::Any + Send + Sync, P>(
    cache: &Mutex<SharedBy<P>>,
    key: &Arc<K>,
    make: impl FnOnce() -> Arc<P>,
) -> Arc<P> {
    let mut all = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    all.retain(|(owner, pipelines)| owner.strong_count() > 0 && pipelines.strong_count() > 0);
    let owner: Weak<dyn std::any::Any + Send + Sync> = Arc::downgrade(key) as _;
    if let Some(pipelines) = all
        .iter()
        .find(|(o, _)| Weak::ptr_eq(o, &owner))
        .and_then(|(_, p)| p.upgrade())
    {
        return pipelines;
    }
    let pipelines = make();
    all.push((owner, Arc::downgrade(&pipelines)));
    pipelines
}

impl Drop for GpuViewport {
    /// A closed tab's views (decision 0266): their images are taken off
    /// egui's list, so the GPU memory behind them can go with the rest of
    /// the tab's meshes and textures.
    fn drop(&mut self) {
        let mut egui_renderer = self.state.renderer.write();
        for image in self.images.iter_mut().filter_map(Option::take) {
            egui_renderer.free_texture(&image.texture);
        }
    }
}

/// The renderer's look for `view` (decision 0230): its lights and grid,
/// and with Soft shadows a shadow on the ground under each object that
/// stands on it or floats a little above it.
fn frame_look(view: &ViewportView) -> render::FrameLook {
    let look = &view.look;
    let mut frame = render::FrameLook {
        horizon_line: look.horizon_line,
        grid_colour: look.grid_colour(),
        grid_strength: look.grid_strength,
        main_light: look.main_light,
        camera_light: look.camera_light,
        shine: look.shine,
        warmth: look.warmth,
        finish: look.finish,
        ..render::FrameLook::default()
    };
    if look.shadows && view.flat_height.is_none() {
        let shadows = ground_shadows(&view.scene);
        frame.shadow_count = shadows.len();
        for (slot, shadow) in frame.shadows.iter_mut().zip(shadows) {
            *slot = shadow;
        }
    }
    frame
}

/// The soft shadows of `scene`'s objects on the ground, strongest first,
/// at most [`render::MAX_SHADOWS`]: each `[x, y, radius, strength]`
/// under the object's box, fading as it rises off the ground.
fn ground_shadows(scene: &SceneDrawing) -> Vec<[f32; 4]> {
    let mut shadows: Vec<[f32; 4]> = scene
        .items
        .iter()
        .filter(|item| !item.outline && item.transform.is_finite())
        .filter_map(|item| {
            let bounds = item.drawn.bounds()?;
            let (mut low, mut high) = (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN));
            for i in 0..8 {
                let corner = glam::Vec3::new(
                    if i & 1 == 0 {
                        bounds.min.x
                    } else {
                        bounds.max.x
                    },
                    if i & 2 == 0 {
                        bounds.min.y
                    } else {
                        bounds.max.y
                    },
                    if i & 4 == 0 {
                        bounds.min.z
                    } else {
                        bounds.max.z
                    },
                );
                let world = item.transform.transform_point3(corner);
                low = low.min(world);
                high = high.max(world);
            }
            shadow_of(low, high)
        })
        .collect();
    shadows.sort_by(|a, b| b[3].total_cmp(&a[3]));
    shadows.truncate(render::MAX_SHADOWS);
    shadows
}

/// The shadow of a box from `low` to `high` in the world, if it casts
/// one: none below the ground, nor far above it.
fn shadow_of(low: glam::Vec3, high: glam::Vec3) -> Option<[f32; 4]> {
    if !(low.is_finite() && high.is_finite()) || high.z < 0.0 {
        return None;
    }
    let size = high - low;
    // Wider than the box, so it shows round it; nudged away from the key
    // light (from the front, above and left) the taller the object.
    let radius = 0.5 * size.x.max(size.y) * 1.7;
    if radius < 0.5 {
        return None;
    }
    let lift = low.z.max(0.0);
    let reach = radius * 2.0 + 50.0;
    let strength = 0.7 * (1.0 - (lift / reach).clamp(0.0, 1.0));
    (strength > 0.02).then(|| {
        let centre = (low + high) * 0.5;
        let nudge = size.z.min(radius * 2.0) * 0.15;
        [centre.x + nudge, centre.y + nudge * 1.15, radius, strength]
    })
}

impl GpuViewport {
    /// Draws `view`'s picture into its slot's image. `surfaces_stand`
    /// says that nothing the surfaces show has changed since the slot's
    /// last picture ([`ViewportView::same_surfaces`]): the renderer may
    /// then put back the surfaces it kept (decision 0316).
    fn draw(
        &mut self,
        view: &ViewportView,
        surfaces_stand: bool,
    ) -> Result<egui::TextureId, String> {
        let params = FrameParams {
            view_projection: view.view_projection,
            camera_position: view.camera_position,
            focus: view.focus,
            sky_top: view.sky_top,
            sky_horizon: view.sky_horizon,
            ground: view.ground,
            fine_spacing: view.grid_detail.fine_spacing(),
            flat_height: view.flat_height,
            grid_plane: view.grid_plane,
            look: frame_look(view),
        };
        let wanted = (view.scene.version, view.selection_color);
        if self.uploaded != Some(wanted) || !self.preparing.is_empty() {
            self.upload_meshes(&view.scene);
            self.uploaded = Some(wanted);
        }
        // Placed for each view, as what is too dense to see depends on
        // how close the view is.
        let accent = view.selection_color.map(render::srgb_to_linear);
        let densities: HashMap<u64, f32> = self
            .meshes
            .iter()
            .map(|(key, uploaded)| (*key, uploaded.geometry.uv_density))
            .collect();
        // The numbered checker is made when first shown, and again when
        // the accent colour changes.
        // The texture picture, at its mip level, in the same place.
        if view.surface == ui::Surface::Texture
            && let Some(picture) = &view.picture
        {
            let wanted = (Arc::as_ptr(picture) as usize, view.mip_level);
            if self.picture_for != Some(wanted) {
                let (size, rgba) = picture.mip(view.mip_level);
                self.renderer
                    .set_grid_image(&self.state.device, &self.state.queue, size, &rgba);
                self.picture_for = Some(wanted);
                self.grid_for = None;
            }
        }
        // The Texture picture surface with no picture chosen shows the
        // numbered checker.
        let checker = view.surface == ui::Surface::NumberedChecker
            || (view.surface == ui::Surface::Texture && view.picture.is_none());
        if checker && self.grid_for != Some(view.grid_colors) {
            self.picture_for = None;
            let image = ui::grid_image(view.grid_colors);
            self.renderer.set_grid_image(
                &self.state.device,
                &self.state.queue,
                ui::GRID_IMAGE_SIZE as u32,
                &image,
            );
            self.grid_for = Some(view.grid_colors);
        }
        if view.surface == ui::Surface::Painted {
            self.upload_painted(&view.scene.textures);
        }
        let mut draws = mesh_draws_showing(
            &view.scene,
            accent,
            (view.shading, view.show_edges),
            view.surface,
            (
                view.paint_preview,
                view.light_turn,
                view.environment,
                view.exposure,
            ),
            &densities,
            view.checker_per_object,
        );
        if !view.outline_selection {
            for draw in &mut draws {
                draw.selected = false;
            }
        }
        // Sculpt mode's matcap on every surface (decision 0304), the
        // sculpted object's mask darker (decision 0310).
        if let Some(look) = view.matcap {
            let masked: Vec<u64> = view
                .scene
                .items
                .iter()
                .filter(|i| i.mask.is_some())
                .map(|i| i.id.get())
                .collect();
            for draw in &mut draws {
                draw.surface = render::SurfaceDraw::Matcap {
                    look,
                    masked: masked.contains(&draw.key),
                };
            }
        }
        // Lines and points are sized in points (decision 0221): as many
        // pixels as the screen's scale makes a point.
        let scale = points_scale(view.pixels_per_point);
        // The selection's outline (decision 0220): the accent, wider
        // with High contrast.
        let width = SELECTION_OUTLINE
            * scale
            * if view.high_contrast {
                CONTRAST_GROWTH
            } else {
                1.0
            };
        // Every switch of this view's frame in one place (decision 0316).
        let setup = FrameSetup {
            view: view.slot,
            show_faces: view.shading.shows_faces(),
            show_cavity: view.cavity,
            soft_corners: view.soft_corners,
            show_grid: view.show_grid,
            edge_width: EDGE_WIDTH * scale,
            selection_outline: (accent, width),
            rims: rims(view.high_contrast, scale),
            ..FrameSetup::new(params)
        };
        for draw in &mut draws {
            if let Some((_, size)) = &mut draw.points {
                *size *= scale;
            }
        }
        leave_out_dense(&mut draws, view, &self.meshes);
        self.renderer
            .set_draws(&self.state.device, &self.state.queue, view.slot, &draws);
        let wanted = (
            view.overlay.version,
            view.selection_color,
            view.high_contrast,
            scale.to_bits(),
        );
        if self.uploaded_overlay != Some(wanted) {
            let accent = view.selection_color.map(render::srgb_to_linear);
            let overlay = overlay_geometry_at(&view.overlay, accent, view.high_contrast, scale);
            self.renderer.set_overlay(&self.state.device, &overlay);
            self.uploaded_overlay = Some(wanted);
        }
        const FAILED: &str = text!("the viewport image could not be created");
        let samples = view.smoothing.samples(self.software);
        self.prepare_image(view.slot, view.size_px, samples)
            .ok_or_else(|| tr(FAILED))?;
        let image = self
            .images
            .get(view.slot)
            .and_then(Option::as_ref)
            .ok_or_else(|| tr(FAILED))?;
        // The renderer checks for itself that kept surfaces are still
        // what the frame would draw. This is the second lock on the same
        // door: if the view asks for anything else than it did, what is
        // kept is thrown out, whatever the renderer makes of it.
        if !surfaces_stand {
            image.target.surfaces_changed();
        }
        // Each render writes its own settings and submits its own work,
        // and each view keeps its own placements, so drawing several views
        // in one frame keeps them apart.
        self.renderer
            .render(&self.state.device, &self.state.queue, &image.target, &setup);
        Ok(image.texture)
    }
}

impl ViewportRenderer for GpuViewport {
    fn render(&mut self, view: &ViewportView) -> Result<egui::TextureId, String> {
        self.simplify_heavy_shapes();
        // The same picture as last time, with no heavy shape on its way:
        // show it again.
        let ready = self.preparing.is_empty();
        let last = self.last.get(view.slot).and_then(Option::as_ref);
        let image = self.images.get(view.slot).and_then(Option::as_ref);
        let image = image.filter(|image| image.requested_size == view.size_px);
        if ready
            && let Some(image) = image
            && last.is_some_and(|last| last.same_picture(view))
        {
            return Ok(image.texture);
        }
        // The same surfaces, with only what lies over them changed (a
        // point, edge or polygon under the mouse or selected): they are
        // put back from the last frame and not drawn again.
        let surfaces_stand =
            ready && image.is_some() && last.is_some_and(|last| last.same_surfaces(view));
        let texture = self.draw(view, surfaces_stand)?;
        if let Some(slot) = self.last.get_mut(view.slot) {
            *slot = Some(view.clone());
        }
        Ok(texture)
    }

    fn render_preview(&mut self, view: &ViewportView) -> Result<egui::TextureId, String> {
        let state = &self.state;
        let preview =
            self.preview[view.slot.min(1)].get_or_insert_with(|| Box::new(GpuViewport::new(state)));
        // Always its first image: the preview is one picture.
        let view = ViewportView {
            slot: 0,
            ..view.clone()
        };
        preview.render(&view)
    }

    fn preparing(&self) -> bool {
        !self.preparing.is_empty()
    }

    fn too_big(&self) -> ui::TooBig {
        ui::TooBig {
            shapes: self.stood_in_for.clone(),
            outlines: self.without_outline.clone(),
            marks: self.renderer.overlay_cut_short(),
            faulty: self.given_up.values().map(|(_, id)| *id).collect(),
        }
    }

    fn working_quietly(&self) -> bool {
        // A heavy shape's simplified copy waited for or being made.
        let quiet = |u: &Uploaded| !matches!(u.simpler, Simpler::Settled);
        self.meshes.values().any(quiet)
    }

    /// Its tab goes to sleep (decision 0267): the meshes, outline shells,
    /// painted textures and checker image on the GPU, the views' images
    /// (taken off egui's list) and the preview's are let go of, and
    /// shapes being worked out in the background are left to finish and
    /// thrown away. The shaders and pipelines stay (made again they would
    /// cost a tenth of a second on waking), so the first frame awake only
    /// uploads the scene again.
    fn sleep(&mut self) -> ui::MemoryFreed {
        let held = self.renderer.scene_memory();
        let mut freed = ui::MemoryFreed {
            gpu: held.gpu,
            cpu: held.cpu,
        };
        {
            let mut egui_renderer = self.state.renderer.write();
            for image in self.images.iter_mut().filter_map(Option::take) {
                freed.gpu += image.target.memory_bytes();
                egui_renderer.free_texture(&image.texture);
            }
        }
        self.renderer.forget_scene(&self.state.device);
        self.uploaded = None;
        self.meshes.clear();
        self.preparing.clear();
        self.given_up.clear();
        self.outlined.clear();
        self.stood_in_for.clear();
        self.without_outline.clear();
        self.uploaded_overlay = None;
        self.grid_for = None;
        self.picture_for = None;
        self.painted.clear();
        self.last = Default::default();
        for preview in self.preview.iter_mut().flatten() {
            freed = freed + preview.sleep();
        }
        freed
    }

    fn pick(&mut self, ask: Option<PickAsk>) -> PickReply {
        let device = &self.state.device;
        let answer = self.renderer.poll_pick(device).map(|r| Picked {
            pixel: r.pixel,
            point: r.point,
        });
        if let Some(ask) = ask
            && !self.renderer.is_picking()
        {
            self.renderer.request_pick(
                device,
                &self.state.queue,
                PickRequest {
                    view_projection: ask.view_projection,
                    pixel: ask.pixel,
                    size: ask.size_px,
                    view: ask.slot,
                },
            );
        }
        PickReply {
            answer,
            waiting: self.renderer.is_picking(),
        }
    }
}

#[cfg(test)]
mod smoothing_tests;

#[cfg(test)]
mod tests {

    #[test]
    fn the_largest_buffer_asked_for_is_what_the_card_allows() {
        // S5: eframe's 256 MB crashed the app on heavy shapes.
        let asked = wgpu::Limits::default();
        let with = |bytes: u64| wgpu::Limits {
            max_buffer_size: bytes,
            ..wgpu::Limits::default()
        };
        let got = |allows: u64| limits_for(asked.clone(), &with(allows)).max_buffer_size;
        // DirectX 12, and Vulkan drivers that name no end.
        assert_eq!(got(i32::MAX as u64), i32::MAX as u64);
        assert_eq!(got(1 << 52), i32::MAX as u64);
        assert_eq!(got(1 << 30), 1 << 30);
        assert_eq!(got(256 << 20), 256 << 20);
        // Nothing else is asked for that eframe didn't ask for.
        let all = limits_for(asked.clone(), &with(1 << 40));
        assert_eq!(
            wgpu::Limits {
                max_buffer_size: asked.max_buffer_size,
                ..all
            },
            asked
        );
    }

    #[test]
    fn renderers_of_one_window_share_its_pipelines() {
        // Decision 0316: a Material preview or a new tab makes no
        // pipelines when the window's already has them.
        use std::sync::{Arc, Mutex};
        let cache = Mutex::new(Vec::new());
        let window = Arc::new("the window's render state");
        let other = Arc::new("another window's");
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Arc::new(made.get())
        };
        let view = shared_in(&cache, &window, make);
        let preview = shared_in(&cache, &window, make);
        assert!(Arc::ptr_eq(&view, &preview));
        assert_eq!(made.get(), 1, "the preview made none");
        let elsewhere = shared_in(&cache, &other, make);
        assert!(!Arc::ptr_eq(&view, &elsewhere), "each window its own");
        // Once nothing uses them they go, and are made again when asked.
        drop((view, preview));
        let again = shared_in(&cache, &window, make);
        assert_eq!((made.get(), *again), (3, 3));
        // A closed window's entry goes too.
        drop((other, elsewhere));
        let _ = shared_in(&cache, &window, make);
        assert_eq!(cache.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_box_on_the_ground_casts_a_shadow_that_fades_as_it_rises() {
        use glam::Vec3;
        let on = shadow_of(Vec3::new(-50.0, -50.0, 0.0), Vec3::new(50.0, 50.0, 100.0)).unwrap();
        assert!(on[0] > 0.0 && on[1] > 0.0, "away from the light");
        assert!(on[2] > 50.0 && on[3] > 0.5);
        let up = shadow_of(Vec3::new(-50.0, -50.0, 100.0), Vec3::new(50.0, 50.0, 200.0)).unwrap();
        assert!(up[3] < on[3], "fainter off the ground");
        assert!(
            shadow_of(
                Vec3::new(-50.0, -50.0, 900.0),
                Vec3::new(50.0, 50.0, 1000.0)
            )
            .is_none()
        );
        // Below the ground, empty or broken: none.
        assert!(
            shadow_of(
                Vec3::new(-50.0, -50.0, -200.0),
                Vec3::new(50.0, 50.0, -100.0)
            )
            .is_none()
        );
        assert!(shadow_of(Vec3::ZERO, Vec3::ZERO).is_none());
        assert!(shadow_of(Vec3::splat(f32::NAN), Vec3::ONE).is_none());
    }
    use super::*;
    use glam::Vec3;

    #[test]
    fn the_material_preview_is_drawn_as_a_painted_surface_in_its_look() {
        // What the Material mode's preview asks for (decision 0260): one
        // shape, every material slot showing the preview's texture, in
        // the look chosen, with no outline or edges.
        let key = 99;
        let cube = Arc::new(mesh::PrimitiveKind::Cube.standard().mesh());
        let item = ui::DrawItem {
            id: scene::ObjectId::from_raw(u64::MAX - 2),
            mesh: Arc::clone(&cube),
            shown: Arc::clone(&cube),
            drawn: cube,
            transform: glam::Mat4::IDENTITY,
            selected: false,
            colors: Vec::new(),
            textures: vec![key; mesh::material::MAX_SLOTS as usize],
            glow: 0.0,
            hardness: mesh::Hardness::default(),
            outline: false,
            toon_outline: None,
            cut_out: false,
            curve: None,
            cage: None,
            mask: None,
        };
        let scene = SceneDrawing {
            version: 1,
            items: vec![item],
            ..SceneDrawing::default()
        };
        let draws = mesh_draws_showing(
            &scene,
            [1.0; 3],
            (Shading::Shaded, false),
            ui::Surface::Painted,
            (ui::PaintPreview::Toon, 0.0, ui::Environment::Studio, 0.0),
            &HashMap::new(),
            false,
        );
        assert_eq!(draws.len(), 1);
        assert!(!draws[0].edges && !draws[0].selected && draws[0].outline.is_none());
        match draws[0].surface {
            render::SurfaceDraw::Painted {
                textures, preview, ..
            } => {
                assert!(textures.iter().all(|t| *t == key), "every slot");
                assert_eq!(preview, render::PaintPreview::Toon);
            }
            other => panic!("painted, not {other:?}"),
        }
    }

    #[test]
    fn the_overlay_turns_into_points_lines_and_tints() {
        let overlay = ComponentOverlay {
            version: 1,
            points: vec![
                (Vec3::Y, OverlayStyle::Selected),
                (Vec3::X, OverlayStyle::Hovered),
            ],
            lines: vec![([Vec3::ZERO, Vec3::Y], OverlayStyle::Selected)],
            tints: vec![([Vec3::ZERO, Vec3::X, Vec3::Y], OverlayStyle::Selected)],
        };
        let geometry = overlay_geometry(&overlay, [1.0, 0.0, 0.0], false);
        // One line and two points; one tinted triangle.
        assert_eq!(geometry.sprites.len(), 3);
        assert_eq!(geometry.tints.len(), 3);
        assert!(
            geometry
                .tints
                .iter()
                .all(|v| v.color == [1.0, 0.0, 0.0, SELECTED_TINT])
        );
        // The hovered point comes before the selected one: the selection
        // is drawn last, on top.
        let hovered = &geometry.sprites[1];
        assert_eq!(hovered.width, HOVERED_POINT_SIZE);
        // Lighter than the accent, so it stands out from the selection.
        assert!(hovered.color[0] == 1.0 && hovered.color[1] > 0.3);
        let selected = &geometry.sprites[2];
        assert_eq!(selected.width, SELECTED_POINT_SIZE);
        assert_eq!(selected.color, [1.0, 0.0, 0.0, 1.0]);
        assert!(overlay_geometry(&ComponentOverlay::default(), [1.0; 3], false).is_empty());
    }

    #[test]
    fn helpers_are_drawn_on_top() {
        // Decision 0158: a deformer's axis runs through its shape.
        let overlay = ComponentOverlay {
            version: 1,
            points: Vec::new(),
            lines: vec![
                ([Vec3::ZERO, Vec3::Z], OverlayStyle::Helper),
                ([Vec3::ZERO, Vec3::X], OverlayStyle::Selected),
            ],
            tints: Vec::new(),
        };
        let geometry = overlay_geometry(&overlay, [1.0, 0.0, 0.0], false);
        assert_eq!(geometry.sprites.len(), 1);
        assert_eq!(geometry.on_top.len(), 1);
        assert_eq!(geometry.on_top[0].color, HELPER_LINE);
        assert_eq!(geometry.on_top[0].width, HELPER_LINE_WIDTH);
    }

    #[test]
    fn curves_are_drawn_as_overlay_lines_under_the_selection() {
        // Decision 0138: a curve's line (the accent when selected), its
        // handles and its points, beneath what is selected or hovered.
        let overlay = ComponentOverlay {
            version: 1,
            points: vec![
                (Vec3::Y, OverlayStyle::Selected),
                (Vec3::X, OverlayStyle::Handle),
            ],
            lines: vec![
                ([Vec3::ZERO, Vec3::X], OverlayStyle::Curve),
                ([Vec3::X, Vec3::Y], OverlayStyle::CurveSelected),
                ([Vec3::Y, Vec3::Z], OverlayStyle::Handle),
            ],
            tints: Vec::new(),
        };
        let geometry = overlay_geometry(&overlay, [1.0, 0.0, 0.0], false);
        assert_eq!(geometry.sprites.len(), 5);
        let colors: Vec<[f32; 4]> = geometry.sprites.iter().map(|s| s.color).collect();
        assert!(colors.contains(&CURVE_LINE));
        assert!(colors.contains(&HANDLE_LINE));
        // The selected curve's line is the accent, thicker than an
        // unselected one, and the selected point lies on top of all.
        assert!(
            geometry
                .sprites
                .iter()
                .any(|s| s.color == [1.0, 0.0, 0.0, 1.0] && s.width == SELECTED_CURVE_WIDTH)
        );
        const { assert!(SELECTED_CURVE_WIDTH > CURVE_LINE_WIDTH) };
        let last = geometry.sprites.last().unwrap();
        assert_eq!(last.width, SELECTED_POINT_SIZE);
    }

    #[test]
    fn the_selection_outshines_hard_edges_and_seams_and_lies_on_top() {
        // The review's finding: a selected edge looked thinner and duller
        // than the hard edges and seams around it.
        let overlay = ComponentOverlay {
            version: 1,
            points: Vec::new(),
            lines: vec![
                ([Vec3::ZERO, Vec3::X], OverlayStyle::Selected),
                ([Vec3::ZERO, Vec3::Y], OverlayStyle::Hard),
                ([Vec3::ZERO, Vec3::Z], OverlayStyle::Seam),
                ([Vec3::X, Vec3::Y], OverlayStyle::Hovered),
            ],
            tints: Vec::new(),
        };
        let geometry = overlay_geometry(&overlay, [0.2, 0.5, 1.0], false);
        let widths: Vec<f32> = geometry.sprites.iter().map(|s| s.width).collect();
        let last = geometry.sprites.last().unwrap();
        assert_eq!(
            last.width, SELECTED_LINE_WIDTH,
            "the selection is drawn last"
        );
        assert!(widths.iter().all(|w| *w <= SELECTED_LINE_WIDTH));
        const { assert!(SELECTED_LINE_WIDTH > HARD_LINE_WIDTH * 2.0) };
        // Marks are see-through.
        const { assert!(HARD_LINE[3] < 1.0 && SEAM_LINE[3] < 1.0) };
    }

    #[test]
    fn every_mark_has_a_dark_rim_and_high_contrast_doubles_it() {
        // Decision 0372.
        let styles = [
            OverlayStyle::Hovered,
            OverlayStyle::Selected,
            OverlayStyle::SelectedBorder,
            OverlayStyle::Hard,
            OverlayStyle::Seam,
            OverlayStyle::BakeSeam,
            OverlayStyle::BakeUnsplit,
            OverlayStyle::Cage,
            OverlayStyle::SeamPrefer,
            OverlayStyle::SeamNever,
            OverlayStyle::Crease,
            OverlayStyle::BevelWeight,
            OverlayStyle::Normal,
            OverlayStyle::Curve,
            OverlayStyle::CurveSelected,
            OverlayStyle::Handle,
            OverlayStyle::Collision,
            OverlayStyle::Helper,
            OverlayStyle::Triangle,
        ];
        let overlay = ComponentOverlay {
            version: 1,
            points: styles.map(|s| (Vec3::Y, s)).to_vec(),
            lines: styles.map(|s| ([Vec3::ZERO, Vec3::X], s)).to_vec(),
            tints: vec![([Vec3::ZERO, Vec3::X, Vec3::Y], OverlayStyle::Selected)],
        };
        let red = [0.783, 0.171, 0.147];
        let plain = overlay_geometry(&overlay, red, false);
        let contrast = overlay_geometry(&overlay, red, true);
        let all = |o: &Overlay| -> Vec<render::Sprite> {
            o.sprites.iter().chain(&o.on_top).copied().collect()
        };
        let (plain_marks, contrast_marks) = (all(&plain), all(&contrast));
        assert_eq!(plain_marks.len(), styles.len() * 2);
        for (a, b) in plain_marks.iter().zip(&contrast_marks) {
            assert!((1.0..=1.5).contains(&a.rim), "{a:?}");
            assert!((b.rim - a.rim * 2.0).abs() < 1e-6);
            assert!(b.width >= a.width);
        }
        // The selection is larger still, its tint stronger.
        let widest = |marks: &[render::Sprite]| marks.iter().fold(0.0, |w: f32, s| w.max(s.width));
        assert!(widest(&contrast_marks) > widest(&plain_marks));
        assert!(contrast.tints.iter().all(|v| v.color[3] == CONTRAST_TINT));
        // Rims grow with the screen's scale, as marks do.
        let twice = all(&overlay_geometry_at(&overlay, red, false, 2.0));
        assert!(
            twice
                .iter()
                .zip(&plain_marks)
                .all(|(a, b)| a.rim == b.rim * 2.0)
        );
        // So do those round edges, dots and the outline.
        let (one, two, high) = (rims(false, 1.0), rims(false, 2.0), rims(true, 1.0));
        for (one, two, high) in [
            (one.edges, two.edges, high.edges),
            (one.dots, two.dots, high.dots),
            (one.outline, two.outline, high.outline),
        ] {
            assert!(one >= 1.0 && two == one * 2.0 && high == one * 2.0);
        }
    }

    fn item(id: u64, selected: bool) -> ui::DrawItem {
        ui::DrawItem {
            id: scene::ObjectId::from_raw(id),
            mesh: Arc::new(mesh::PrimitiveKind::Cube.standard().mesh()),
            shown: Arc::new(mesh::PrimitiveKind::Cube.standard().mesh()),
            drawn: Arc::new(mesh::PrimitiveKind::Cube.standard().mesh()),
            transform: glam::Mat4::from_translation(Vec3::X * id as f32),
            selected,
            colors: Vec::new(),
            textures: Vec::new(),
            glow: 1.0,
            hardness: mesh::Hardness::Marked,
            outline: false,
            toon_outline: None,
            cut_out: false,
            curve: None,
            cage: None,
            mask: None,
        }
    }

    #[test]
    fn objects_are_drawn_where_they_are_with_their_edges_coloured() {
        let scene = |editing, points| SceneDrawing {
            version: 1,
            items: vec![item(1, true), item(2, false)],
            editing,
            points,
            mirrors: Vec::new(),
            texture_size: 2048,
            textures: Vec::new(),
        };
        let draws = mesh_draws(&scene(false, false), [1.0, 0.0, 0.0], Shading::Shaded, true);
        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0].key, 1);
        assert_eq!(draws[0].model.w_axis.x, 1.0);
        assert_eq!(draws[0].edge_color, [1.0, 0.0, 0.0, SELECTED_EDGE_ALPHA]);
        assert_eq!(draws[1].edge_color, WIRE_LINE);
        assert!(draws.iter().all(|d| d.points.is_none() && !d.full_detail));
        // The selected object is outlined, the other not.
        assert!(draws[0].selected && !draws[1].selected);
        // Edited: plain edges, and points in the Points mode; not
        // outlined, its parts show instead.
        let draws = mesh_draws(&scene(true, true), [1.0, 0.0, 0.0], Shading::Shaded, true);
        // An object whose points, edges or polygons are worked on is
        // drawn in full however far away (decision 0316); the others may
        // be drawn from a simplified copy.
        assert!(draws[0].full_detail && !draws[1].full_detail);
        assert!(!draws[0].selected);
        assert_eq!(draws[0].edge_color, PLAIN_LINE);
        assert_eq!(draws[0].points, Some((PLAIN_POINT, POINT_SIZE)));
        assert_eq!(draws[1].points, None, "only the edited object");
        // A broken placement isn't drawn.
        let mut broken = scene(false, false);
        broken.items[1].transform = glam::Mat4::from_scale(Vec3::NAN);
        assert_eq!(
            mesh_draws(&broken, [1.0; 3], Shading::Shaded, true).len(),
            1
        );
    }

    #[test]
    fn lines_and_points_are_sized_in_points() {
        // Decision 0221: on a screen at 200%, twice the pixels.
        let mut overlay = ComponentOverlay::default();
        overlay
            .lines
            .push(([Vec3::ZERO, Vec3::X], OverlayStyle::Selected));
        overlay.points.push((Vec3::ZERO, OverlayStyle::Selected));
        let at = |scale| overlay_geometry_at(&overlay, [1.0, 0.0, 0.0], false, scale);
        let widths = |o: &Overlay| o.sprites.iter().map(|s| s.width).collect::<Vec<_>>();
        let one = widths(&at(1.0));
        let two = widths(&at(2.0));
        assert_eq!(one.len(), two.len());
        assert!(
            one.iter()
                .zip(&two)
                .all(|(a, b)| (b - a * 2.0).abs() < 1e-4)
        );
        // Nonsense draws as at 1.
        assert_eq!(widths(&at(f32::NAN)), one);
        assert_eq!(widths(&at(-3.0)), one);
        // The screen's scale is kept to a sensible range.
        assert_eq!(points_scale(2.0), 2.0);
        assert_eq!(points_scale(0.25), 1.0, "never thinner than a pixel");
        assert_eq!(points_scale(50.0), 4.0);
        assert_eq!(points_scale(f32::INFINITY), 1.0);
    }

    #[test]
    fn with_the_edges_switch_off_no_edges_are_drawn_but_the_selection_is_outlined() {
        // Decision 0220.
        let mut cutter = item(3, false);
        cutter.outline = true;
        let scene = SceneDrawing {
            version: 1,
            items: vec![item(1, true), item(2, false), cutter],
            editing: false,
            points: false,
            mirrors: Vec::new(),
            texture_size: 2048,
            textures: Vec::new(),
        };
        let draws = mesh_draws(&scene, [1.0, 0.0, 0.0], Shading::Shaded, false);
        assert!(!draws[0].edges && !draws[1].edges, "no edges on surfaces");
        assert!(draws[0].selected && !draws[1].selected);
        // A cutter is only its edges: they stay.
        assert!(draws[2].edges && !draws[2].faces);
        // Wireframe is all edges, whatever the switch; nothing to outline.
        let wire = mesh_draws(&scene, [1.0, 0.0, 0.0], Shading::Wireframe, false);
        assert!(wire.iter().all(|d| d.edges && !d.selected));
    }

    #[test]
    fn the_wire_looks_draw_edges_clearly() {
        let scene = SceneDrawing {
            version: 1,
            items: vec![item(1, true), item(2, false)],
            editing: false,
            points: false,
            mirrors: Vec::new(),
            texture_size: 2048,
            textures: Vec::new(),
        };
        let wires = mesh_draws(&scene, [1.0, 0.0, 0.0], Shading::Shaded, true);
        assert_eq!(wires[1].edge_color, WIRE_LINE);
        const {
            assert!(
                WIRE_LINE[3] > render::EDGE_COLOR[3] * 2.0,
                "clearly stronger"
            )
        };
        assert_eq!(wires[0].edge_color, [1.0, 0.0, 0.0, SELECTED_EDGE_ALPHA]);
        let wireframe = mesh_draws(&scene, [1.0, 0.0, 0.0], Shading::Wireframe, true);
        assert_eq!(wireframe[1].edge_color, WIREFRAME_LINE);
        // With no surface, even a heavy shape keeps a faint outline.
        assert!(wireframe.iter().all(|d| d.faintest >= WIREFRAME_FAINTEST));
        assert!(!Shading::Wireframe.shows_faces() && Shading::Shaded.shows_faces());
    }

    /// A view of `scene` from `distance` centimetres in front of the
    /// origin, 800 × 600 pixels.
    pub(super) fn view_from(distance: f32, scene: SceneDrawing) -> ViewportView {
        let camera =
            tools::Camera::looking_at(Vec3::new(0.0, -distance, 100.0), Vec3::new(0.0, 0.0, 100.0));
        ViewportView {
            slot: 0,
            size_px: [800, 600],
            view_projection: camera.view_projection(glam::Vec2::new(800.0, 600.0)),
            camera_position: camera.position,
            focus: Vec3::ZERO,
            flat_height: None,
            grid_plane: render::GROUND_PLANE,
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            grid_detail: ui::GridDetail::default(),
            scene: Arc::new(scene),
            selection_color: [1.0; 3],
            grid_colors: [[200, 60, 60], [60, 60, 200]],
            overlay: Arc::new(ComponentOverlay::default()),
            shading: Shading::default(),
            show_edges: true,
            show_grid: true,
            pixels_per_point: 1.0,
            cavity: true,
            soft_corners: false,
            surface: ui::Surface::Plain,
            matcap: None,
            paint_preview: ui::PaintPreview::Lit,
            light_turn: 0.0,
            environment: ui::Environment::Studio,
            exposure: 0.0,
            high_contrast: false,
            smoothing: ui::Smoothing::Automatic,
            look: ui::SceneLook::CLASSIC,
            outline_selection: true,
            checker_per_object: false,
            picture: None,
            mip_level: 0,
        }
    }

    #[test]
    fn only_heavy_shapes_wait_for_a_simplified_copy_and_a_change_asks_for_a_new_one() {
        // Decision 0316: a copy for drawing from afar is made for a shape
        // of 200 000 triangles or more, once it has stayed still, and
        // again after every change to its vertices.
        let light = Arc::new(mesh::PrimitiveKind::Sphere.standard().mesh());
        let mut small = Uploaded::new(Arc::clone(&light), MeshGeometry::new(&light), None);
        assert!(matches!(small.simpler, Simpler::Settled), "too light");
        small.touched();
        assert!(matches!(small.simpler, Simpler::Settled), "still too light");
        let heavy = Arc::new(mesh::samples::heavy_ball(101_250, 100.0));
        let geometry = MeshGeometry::new(&heavy);
        assert!(geometry.triangle_count() >= render::SIMPLIFY_FROM_TRIANGLES);
        let mut big = Uploaded::new(Arc::clone(&heavy), geometry, None);
        assert!(matches!(big.simpler, Simpler::Wanted));
        // Not before it has stayed still a moment.
        assert!(big.changed.elapsed() < SHADING_SETTLES);
        // Its copy on the graphics card (or nothing to gain): settled,
        // until its vertices change.
        big.simpler = Simpler::Settled;
        let before = big.changed;
        std::thread::sleep(Duration::from_millis(2));
        big.touched();
        assert!(matches!(big.simpler, Simpler::Wanted));
        assert!(big.changed > before, "it must stay still again first");
        // One being made is left to finish: the renderer refuses it if
        // the shape changed meanwhile, and another is made then.
        let job = big.geometry.simplifying(&big.mesh).unwrap();
        big.simpler = Simpler::Making(7, std::thread::spawn(move || job.run()));
        big.touched();
        let Simpler::Making(version, handle) = big.simpler else {
            panic!("still being made");
        };
        assert_eq!(version, 7);
        let copy = handle.join().unwrap().unwrap();
        assert!(copy.triangle_count() * 4 < big.geometry.triangle_count());
    }

    #[test]
    fn dense_points_and_edges_are_left_out_from_afar() {
        let ball = Arc::new(mesh::samples::heavy_ball(40_000, 100.0));
        let scene = |selected| SceneDrawing {
            version: 1,
            items: vec![ui::DrawItem {
                id: scene::ObjectId::from_raw(1),
                mesh: Arc::clone(&ball),
                shown: Arc::clone(&ball),
                drawn: Arc::clone(&ball),
                transform: glam::Mat4::IDENTITY,
                selected,
                colors: Vec::new(),
                textures: Vec::new(),
                glow: 1.0,
                hardness: mesh::Hardness::Marked,
                outline: false,
                toon_outline: None,
                cut_out: false,
                curve: None,
                cage: None,
                mask: None,
            }],
            editing: true,
            points: true,
            mirrors: Vec::new(),
            texture_size: 2048,
            textures: Vec::new(),
        };
        let mut meshes = HashMap::new();
        meshes.insert(
            1,
            Uploaded::new(Arc::clone(&ball), MeshGeometry::new(&ball), None),
        );
        let draws = |distance, selected| {
            let view = view_from(distance, scene(selected));
            let mut draws = mesh_draws(&view.scene, [1.0, 0.0, 0.0], Shading::Shaded, true);
            leave_out_dense(&mut draws, &view, &meshes);
            draws[0]
        };
        // From afar, the edited ball's points and edges are too dense.
        let far = draws(2_000.0, true);
        assert!(far.points.is_none() && !far.edges);
        // Close up, they show.
        let near = draws(150.0, true);
        assert!(near.points.is_some() && near.edges);
        // A selected ball being looked at (not edited) keeps its edges
        // for the faint tint.
        let view = view_from(
            2_000.0,
            SceneDrawing {
                editing: false,
                ..scene(true)
            },
        );
        let mut tinted = mesh_draws(&view.scene, [1.0, 0.0, 0.0], Shading::Shaded, true);
        leave_out_dense(&mut tinted, &view, &meshes);
        assert!(tinted[0].edges && tinted[0].faintest > 0.0);
        // The spacing grows as the view comes closer.
        let spacing =
            |d| edge_spacing(&view_from(d, scene(false)), Vec3::new(0.0, 0.0, 100.0), 1.0).unwrap();
        assert!(spacing(200.0) > spacing(2_000.0) * 5.0);
    }
}
