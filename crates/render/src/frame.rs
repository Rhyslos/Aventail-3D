//! What the renderer needs to know each frame, and how it is laid out for
//! the GPU.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

/// Half the width of the drawn grid, in centimetres (100 m each way: far
/// more room than any game asset needs).
pub const GRID_HALF_EXTENT: f32 = 10_000.0;
/// Spacing of the three grid levels, in centimetres: 10 cm, 1 m and 10 m.
/// The finest level can also be drawn at 50 cm instead (see
/// [`FrameParams::fine_spacing`]).
pub const GRID_SPACINGS: [f32; 3] = [10.0, 100.0, 1000.0];
/// How strongly 50 cm lines are drawn: a little stronger than 10 cm ones,
/// as there are fewer of them.
pub const HALF_METRE_STRENGTH: f32 = 0.05;
/// How strongly each grid level is drawn (opacity of a white line, 0 to 1),
/// in the same order as [`GRID_SPACINGS`]. Kept low so the grid stays a
/// quiet guide rather than a pattern.
pub const GRID_STRENGTHS: [f32; 3] = [0.035, 0.075, 0.12];

/// Smallest distance around the focus point that the grid reaches, in
/// centimetres (18 m: even zoomed right in, the ground stretches well
/// beyond the object, so the view never feels closed in).
pub const GRID_MIN_REACH: f32 = 1800.0;
/// How far the grid reaches compared with the camera's distance from the
/// focus point: zooming out shows more of it.
pub const GRID_REACH_PER_DISTANCE: f32 = 2.0;

/// How many soft shadows a frame can lay on the ground.
pub const MAX_SHADOWS: usize = 16;

/// How the scene is lit and its grid and backdrop drawn (decision 0230:
/// the viewport looks). The standard is the look the viewport had before
/// looks could be chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameLook {
    /// Whether the backdrop has a horizon, sky above and ground below
    /// (`false`: one smooth gradient from top to bottom).
    pub horizon_line: bool,
    /// The grid's colour, sRGB 0 to 1.
    pub grid_colour: [f32; 3],
    /// How strongly the grid is drawn, times the standard (0 hides it).
    pub grid_strength: f32,
    /// How strong the key light is (from the front, above and left).
    pub main_light: f32,
    /// How strong the light from the camera is: bright fronts.
    pub camera_light: f32,
    /// How strong the key light's shine is on surfaces (0 for none).
    pub shine: f32,
    /// How warm the key light is and how cool the shade, 0 (neutral) to 1.
    pub warmth: f32,
    /// Soft shadows on the ground: each `[x, y, radius, strength]` in
    /// centimetres (strength 0 to 1), at most [`MAX_SHADOWS`].
    pub shadows: [[f32; 4]; MAX_SHADOWS],
    /// How many of `shadows` are used.
    pub shadow_count: usize,
    /// The finer finish of milestone 5 of the viewport overhaul (decision
    /// 0316): no steps in the backdrop's gradient, highlights that roll
    /// off gently to white, and edges and the overlay's lines smoothed by
    /// how much of each pixel they cover. Off, as standard here, draws
    /// exactly as before it (the Classic look).
    pub finish: bool,
}

impl Default for FrameLook {
    fn default() -> Self {
        Self {
            horizon_line: true,
            grid_colour: [1.0, 1.0, 1.0],
            grid_strength: 1.0,
            main_light: 0.5,
            camera_light: 0.12,
            shine: 0.0,
            warmth: 0.0,
            shadows: [[0.0; 4]; MAX_SHADOWS],
            shadow_count: 0,
            finish: false,
        }
    }
}

/// Everything that changes from frame to frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameParams {
    /// World-to-screen transform (depth 0 at near, 1 at far).
    pub view_projection: Mat4,
    /// Where the camera is.
    pub camera_position: Vec3,
    /// The point the camera looks at; the grid is drawn around it.
    pub focus: Vec3,
    /// The sky straight up, sRGB 0 to 1 (as colour pickers and the
    /// interface theme give them).
    pub sky_top: [f32; 3],
    /// The sky at the horizon, sRGB 0 to 1.
    pub sky_horizon: [f32; 3],
    /// The ground just below the horizon, sRGB 0 to 1.
    pub ground: [f32; 3],
    /// The spacing of the grid's finest lines in centimetres (10 cm, or
    /// 50 cm to cut each metre square into four), or `None` for only the
    /// 1 m and 10 m lines.
    pub fine_spacing: Option<f32>,
    /// For a flat (orthographic) view, the height it shows in centimetres;
    /// `None` for perspective. Flat views get a plain backdrop, axes drawn
    /// in full, and a grid sized to the view.
    pub flat_height: Option<f32>,
    /// The two directions the grid's plane spans: X and Y for the ground
    /// ([`GROUND_PLANE`]), or an upright plane facing a flat side view.
    pub grid_plane: [Vec3; 2],
    /// How the scene is lit and the backdrop and grid drawn.
    pub look: FrameLook,
}

/// Everything one view's frame is drawn with: the camera, backdrop and
/// look ([`FrameParams`]) and every switch, in one place (the viewport
/// overhaul, decision 0316). Make one with [`FrameSetup::new`] and change
/// the switches that differ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSetup {
    /// The camera, backdrop and look.
    pub frame: FrameParams,
    /// Which view is drawn: the objects placed for it with
    /// [`crate::ViewportRenderer::set_draws`] are drawn.
    pub view: usize,
    /// Whether objects' faces are drawn. With them off only edges and
    /// points show, and every edge is seen through the shape: a wireframe
    /// (decision 0063). Picking still finds the faces.
    pub show_faces: bool,
    /// Whether ridges are brightened and creases darkened (cavity,
    /// [decision 0065](../../../docs/decisions/0065-cavity.md)).
    pub show_cavity: bool,
    /// Whether surfaces are softly darkened where they meet and in deep
    /// folds (soft corners, or ambient occlusion; decision 0316): worked
    /// out from the depth image at half the view's size. Off as standard.
    pub soft_corners: bool,
    /// Whether painted glow spills softly round itself in the painted
    /// Realistic and Godot previews, as engines show it (decision 0316).
    /// On as standard; nothing else ever glows. Off for comparing.
    pub glow: bool,
    /// Whether the grid and the ground's axis lines are drawn (decision
    /// 0223).
    pub show_grid: bool,
    /// How wide objects' edges are drawn, in pixels (decision 0221): kept
    /// between 1 and 8.
    pub edge_width: f32,
    /// The selected objects' outline ([`crate::MeshDraw::selected`],
    /// decision 0220): colour (linear) and width in pixels, kept between
    /// 0 and 8. A width of 0 draws none.
    pub selection_outline: ([f32; 3], f32),
    /// The dark rims round edges, dots and the selection's outline
    /// (decision 0372). None as standard.
    pub rims: Rims,
    /// Whether what the view doesn't show is left out (decision 0316):
    /// objects wholly outside it, and the chunks of a heavy mesh outside
    /// it. On as standard. Off draws everything wherever it is, which
    /// must give the same picture: for comparing, and for ruling this out
    /// when something seems to be missing.
    pub cull: bool,
    /// A heavy mesh that is small on screen is drawn from its simplified
    /// copy (decision 0316) where the copy's own edges would be under
    /// this many pixels apart, everywhere on it
    /// ([`crate::SIMPLIFIED_BELOW`], a pixel and a half, as standard):
    /// there the copy is as true a picture of the shape as the shape's
    /// own drawing. Never an object whose edges or dots are drawn or
    /// whose [`crate::MeshDraw::full_detail`] is set. `None` draws every
    /// mesh in full: for comparing.
    pub simplified_below: Option<f32>,
    /// Whether the surfaces may be kept between frames (decision 0316):
    /// a frame whose surfaces would come out exactly as the view's last
    /// puts those back and draws only the grid, edges, dots and overlay
    /// over them. The renderer checks what it was given, and draws the
    /// whole frame whenever anything the surfaces show has changed. On
    /// as standard. Off draws every frame whole: for comparing, and for
    /// a caller that knows of a change the renderer can't see.
    pub keep_surfaces: bool,
    /// Surfaces are only kept in a view that places at least this many
    /// surface triangles ([`crate::KEEP_FROM_TRIANGLES`], a million, as
    /// standard): lighter views draw quickly anyway, and a copy costs
    /// memory.
    pub keep_from_triangles: u64,
}

/// The dark rims round what is drawn over the model ([decision 0372](../../../docs/decisions/0372-marks-seen-on-any-model.md)):
/// how far each reaches past its line, in pixels, so that it stands out
/// whatever is behind it. The overlay's marks say their own
/// ([`crate::Mark::rim`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rims {
    /// Round objects' edges. They fade out where edges lie close together
    /// on screen, and an object whose edges all lie so close, or are very
    /// many in view, has none: they would make it dark, and cost as much
    /// as its edges.
    pub edges: f32,
    /// Round objects' dots, fading out likewise.
    pub dots: f32,
    /// Outside the selection's outline.
    pub outline: f32,
    /// How much of the light behind a rim is left, 0 (black) to 1.
    pub light_left: f32,
}

impl Rims {
    /// The widest a rim can be, in pixels.
    const WIDEST: f32 = 16.0;

    /// The same with every number in range.
    pub(crate) fn sane(self) -> Self {
        let width = |v: f32| finite_or(v, 0.0).clamp(0.0, Self::WIDEST);
        Self {
            edges: width(self.edges),
            dots: width(self.dots),
            outline: width(self.outline),
            light_left: finite_or(self.light_left, 0.0).clamp(0.0, 1.0),
        }
    }
}

impl FrameSetup {
    /// The standard switches for `frame`: view 0, faces and grid shown,
    /// no cavity or soft corners, edges one pixel wide, no selection outline, what is out
    /// of view left out, heavy meshes drawn simplified from afar, and
    /// heavy views' surfaces kept between frames.
    pub fn new(frame: FrameParams) -> Self {
        Self {
            frame,
            view: 0,
            show_faces: true,
            show_cavity: false,
            soft_corners: false,
            glow: true,
            show_grid: true,
            edge_width: 1.0,
            selection_outline: ([0.0; 3], 0.0),
            rims: Rims::default(),
            cull: true,
            simplified_below: Some(crate::SIMPLIFIED_BELOW),
            keep_surfaces: true,
            keep_from_triangles: crate::KEEP_FROM_TRIANGLES,
        }
    }

    /// The edge width, kept in range.
    pub(crate) fn edge_width(&self) -> f32 {
        if self.edge_width.is_finite() {
            self.edge_width.clamp(1.0, 8.0)
        } else {
            1.0
        }
    }

    /// The selection outline's width, kept in range.
    pub(crate) fn selection_width(&self) -> f32 {
        let width = self.selection_outline.1;
        if width.is_finite() {
            width.clamp(0.0, 8.0)
        } else {
            0.0
        }
    }
}

/// The ground's grid plane: X and Y.
pub const GROUND_PLANE: [Vec3; 2] = [Vec3::X, Vec3::Y];

/// Converts one sRGB channel (0 to 1) to linear light, as the shaders work.
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The finest grid level's spacing and the strength of each level for the
/// shader (the fourth strength is unused). Without fine lines the finest
/// level is hidden; a spacing that isn't a usable number counts as none.
fn grid_levels(fine_spacing: Option<f32>) -> (f32, [f32; 4]) {
    let [minor, major, super_level] = GRID_STRENGTHS;
    match fine_spacing.filter(|s| s.is_finite() && *s > 0.0 && *s < GRID_SPACINGS[1]) {
        Some(spacing) => {
            let strength = if spacing >= 50.0 {
                HALF_METRE_STRENGTH
            } else {
                minor
            };
            (spacing, [strength, major, super_level, 0.0])
        }
        None => (GRID_SPACINGS[0], [0.0, major, super_level, 0.0]),
    }
}

/// `value`, or `fallback` when it isn't a usable number.
fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn linear(rgb: [f32; 3]) -> [f32; 4] {
    [
        srgb_to_linear(rgb[0]),
        srgb_to_linear(rgb[1]),
        srgb_to_linear(rgb[2]),
        1.0,
    ]
}

/// The frame data exactly as the shader's `Frame` struct expects it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct FrameUniforms {
    view_projection: [[f32; 4]; 4],
    inverse_view_projection: [[f32; 4]; 4],
    camera: [f32; 4],
    focus: [f32; 4],
    grid: [f32; 4],
    grid_strength: [f32; 4],
    grid_u: [f32; 4],
    grid_v: [f32; 4],
    view: [f32; 4],
    sky_top: [f32; 4],
    sky_horizon: [f32; 4],
    ground: [f32; 4],
    /// Which way is right and up on screen, in the world (unit; w unused):
    /// cavity reads surfaces' facing across the screen with them.
    screen_right: [f32; 4],
    screen_up: [f32; 4],
    /// The selection's outline (decision 0220): colour (rgb, linear) and
    /// width in pixels (w; 0 for none).
    selection: [f32; 4],
    /// x: how wide objects' edges are drawn, in pixels (decision 0221);
    /// y: how far past its width a strip's triangles reach, in pixels,
    /// to fade its own sides (0: it doesn't); z: 1 with cavity on.
    lines: [f32; 4],
    /// The look (decision 0230): x 1 with a horizon line, y the key
    /// light, z the camera light, w the shine.
    look: [f32; 4],
    /// The grid's colour (rgb, linear) and strength (w).
    grid_colour: [f32; 4],
    /// x: how many soft shadows are used; y: how warm the light is and
    /// how cool the shade (0 to 1); z: 1 for the finer finish.
    shadow_info: [f32; 4],
    /// The soft shadows on the ground: x, y, radius, strength.
    shadows: [[f32; 4]; MAX_SHADOWS],
    /// Soft corners: x and y turn a depth into a distance from the
    /// camera, z is a pixel's size in the world at a distance of one, w
    /// how far they reach in pixels (0: off).
    soft: [f32; 4],
    /// How far a level brings a face nearer (`leads`): x turns a distance
    /// into depth, y is the distance in the world at a distance of one
    /// (anywhere, in a flat view), z as much more as the numbers round.
    lead: [f32; 4],
    /// The dark rims ([`Rims`]): round objects' edges, round their dots
    /// and outside the selection's outline, in pixels; and how much of
    /// the light behind a rim is left.
    rims: [f32; 4],
}

/// `view_projection` with its depth turned round: 1 at the near end and 0
/// at the far one, instead of 0 and 1 (decision 0365).
///
/// Numbers are finest near 0, and nearly all of a perspective view's
/// depths lay near 1: 12 m away the depth image couldn't tell apart what
/// was a millimetre apart, and 100 m away what was 8 cm apart. Turned
/// round it tells a ten-millionth of the distance, everywhere.
///
/// `far` is the depth that becomes 0, for a flat view, whose depths are
/// spread evenly: the far end of what there is to draw ([`flat_far`]). 1
/// in a perspective view.
pub(crate) fn turned(view_projection: Mat4, far: f32) -> Mat4 {
    let turn = |column: Vec4| Vec4::new(column.x, column.y, column.w - column.z / far, column.w);
    Mat4::from_cols(
        turn(view_projection.x_axis),
        turn(view_projection.y_axis),
        turn(view_projection.z_axis),
        turn(view_projection.w_axis),
    )
}

/// How much further than everything placed a flat view draws, in
/// centimetres (or four times what it shows, if that is more), for what
/// isn't placed: guides, the grid, lines. The closer the end, the finer the
/// depths.
const FLAT_BEYOND: f32 = 1_000.0;

/// The depth (0 to 1, near to far) of the far end of what a flat view
/// shows: past the grid's plane and past `corners`, those of the boxes
/// round what is placed. 1, as far as the camera draws, when that can't
/// be told.
pub(crate) fn flat_far(params: &FrameParams, corners: impl IntoIterator<Item = Vec3>) -> f32 {
    let Some(height) = params.flat_height else {
        return 1.0;
    };
    let m = params.view_projection;
    let deeper = Vec3::new(m.x_axis.z, m.y_axis.z, m.z_axis.z);
    let depth = |p: Vec3| deeper.dot(p) + m.w_axis.z;
    let mut far = depth(params.focus).max(depth(Vec3::ZERO));
    for corner in corners {
        let here = depth(corner);
        if !here.is_finite() {
            return 1.0;
        }
        far = far.max(here);
    }
    let far = far + FLAT_BEYOND.max(height * 4.0) * deeper.length();
    if far.is_finite() { far.min(1.0) } else { 1.0 }
}

/// Which way is right and up on screen, in the world, for a view: the
/// view-projection's first two rows, made unit length.
fn screen_axes(view_projection: Mat4) -> (Vec3, Vec3) {
    let row = |i: usize| {
        Vec3::new(
            view_projection.x_axis[i],
            view_projection.y_axis[i],
            view_projection.z_axis[i],
        )
        .normalize_or_zero()
    };
    (row(0), row(1))
}

impl FrameUniforms {
    pub(crate) fn new(params: &FrameParams) -> Self {
        let [_, major, super_level] = GRID_SPACINGS;
        let (minor, strengths) = grid_levels(params.fine_spacing);
        let p = params.camera_position;
        let f = params.focus;
        let reach = match params.flat_height {
            Some(height) => flat_grid_reach(height),
            None => grid_reach(p.distance(f)),
        };
        let [u, v] = usable_plane(params.grid_plane);
        let inverse = params.view_projection.inverse();
        let inverse = if inverse.is_finite() {
            inverse
        } else {
            Mat4::IDENTITY
        };
        Self {
            view_projection: turned(params.view_projection, 1.0).to_cols_array_2d(),
            inverse_view_projection: inverse.to_cols_array_2d(),
            camera: [p.x, p.y, p.z, 1.0],
            focus: [f.x, f.y, f.z, reach],
            grid: [minor, major, super_level, GRID_HALF_EXTENT],
            grid_strength: strengths,
            grid_u: [u.x, u.y, u.z, 0.0],
            grid_v: [v.x, v.y, v.z, 0.0],
            view: [
                if params.flat_height.is_some() {
                    1.0
                } else {
                    0.0
                },
                0.0,
                0.0,
                0.0,
            ],
            sky_top: linear(params.sky_top),
            sky_horizon: linear(params.sky_horizon),
            ground: linear(params.ground),
            screen_right: {
                let r = screen_axes(params.view_projection).0;
                [r.x, r.y, r.z, 0.0]
            },
            screen_up: {
                let u = screen_axes(params.view_projection).1;
                [u.x, u.y, u.z, 0.0]
            },
            selection: [0.0; 4],
            lines: [1.0, 0.0, 0.0, 0.0],
            look: [
                if params.look.horizon_line { 1.0 } else { 0.0 },
                finite_or(params.look.main_light, 0.5).clamp(0.0, 2.0),
                finite_or(params.look.camera_light, 0.12).clamp(0.0, 2.0),
                finite_or(params.look.shine, 0.0).clamp(0.0, 1.0),
            ],
            grid_colour: {
                let [r, g, b, _] = linear(params.look.grid_colour);
                [
                    r,
                    g,
                    b,
                    finite_or(params.look.grid_strength, 1.0).clamp(0.0, 4.0),
                ]
            },
            shadow_info: [
                params.look.shadow_count.min(MAX_SHADOWS) as f32,
                finite_or(params.look.warmth, 0.0).clamp(0.0, 1.0),
                if params.look.finish { 1.0 } else { 0.0 },
                0.0,
            ],
            shadows: params.look.shadows.map(|s| {
                if s.iter().all(|v| v.is_finite()) && s[2] > 0.0 {
                    [s[0], s[1], s[2], s[3].clamp(0.0, 1.0)]
                } else {
                    [0.0; 4]
                }
            }),
            soft: [0.0; 4],
            lead: [0.0; 4],
            rims: [0.0; 4],
        }
    }

    /// The uniforms for a view drawn with `setup` into an image of `size`
    /// pixels with `samples` samples each.
    pub(crate) fn for_setup(setup: &FrameSetup, size: [u32; 2], samples: u32) -> Self {
        let [r, g, b] = setup.selection_outline.0;
        let rims = setup.rims.sane();
        let frame = Self {
            rims: [rims.edges, rims.dots, rims.outline, rims.light_left],
            ..Self::new(&setup.frame)
        };
        frame
            .with_image(size, samples)
            .with_selection([r, g, b, setup.selection_width()])
            .with_edge_width(setup.edge_width())
            .with_fringe(strip_fringe(setup.frame.look.finish, samples))
            .with_cavity(setup.show_cavity)
            .with_soft_corners(setup, size)
            .with_leads(setup, size)
            .with_grid_shown(setup.show_grid)
    }

    /// The same uniforms with strips reaching `fringe` pixels past their
    /// width to fade their own sides (0: they don't).
    fn with_fringe(mut self, fringe: f32) -> Self {
        self.lines[1] = fringe;
        self
    }

    /// The same uniforms with cavity on or off.
    fn with_cavity(mut self, shown: bool) -> Self {
        self.lines[2] = if shown { 1.0 } else { 0.0 };
        self
    }

    /// The same uniforms with soft corners on or off, for an image of
    /// `size` pixels.
    fn with_soft_corners(mut self, setup: &FrameSetup, size: [u32; 2]) -> Self {
        let flat = setup.frame.flat_height.is_some();
        self.soft = if setup.soft_corners {
            let [x, y, pixel, reach] = soft_terms(setup.frame.view_projection, flat, size);
            // For the depth as it is drawn, turned round.
            [if flat { x } else { 1.0 - x }, -y, pixel, reach]
        } else {
            [0.0; 4]
        };
        self
    }

    /// The same uniforms with what the shader works out how far a level
    /// brings a face nearer with (`leads`), for an image of `size` pixels.
    fn with_leads(mut self, setup: &FrameSetup, size: [u32; 2]) -> Self {
        let flat = setup.frame.flat_height.is_some();
        let [_, y, pixel, _] = soft_terms(setup.frame.view_projection, flat, size);
        let depth = if flat { 1.0 / y } else { y };
        // Places are worked out in numbers this size: a few of their
        // steps.
        let eye = setup.frame.camera_position.abs().max_element();
        let rounding = eye * 4e-7;
        let lead = [
            depth.abs(),
            crate::leads::LEAD_PIXELS * pixel,
            rounding,
            0.0,
        ];
        let usable = y != 0.0 && lead.iter().all(|v| v.is_finite());
        self.lead = if usable { lead } else { [0.0; 4] };
        self
    }

    /// The same uniforms with a flat view's depth ending at `far`
    /// ([`flat_far`]).
    pub(crate) fn with_flat_far(mut self, setup: &FrameSetup, far: f32) -> Self {
        let m = setup.frame.view_projection;
        if setup.frame.flat_height.is_none() || far.is_nan() || far <= 0.0 {
            return self;
        }
        self.view_projection = turned(m, far).to_cols_array_2d();
        // Depths are that much further apart.
        self.soft[1] *= far;
        self.lead[0] /= far;
        // Their steps are a share of the way to the far end.
        let deeper = Vec3::new(m.x_axis.z, m.y_axis.z, m.z_axis.z);
        let focus = deeper.dot(setup.frame.focus) + m.w_axis.z;
        let beyond = (far - focus).max(0.0) / deeper.length();
        if beyond.is_finite() {
            self.lead[2] += beyond * 1e-6;
        }
        self
    }

    /// The same uniforms with the grid's lines hidden unless `shown` (the
    /// grid's pass may still lay the soft shadows).
    fn with_grid_shown(mut self, shown: bool) -> Self {
        if !shown {
            self.grid_colour[3] = 0.0;
        }
        self
    }

    /// The same uniforms with objects' edges `width` pixels wide.
    fn with_edge_width(mut self, width: f32) -> Self {
        self.lines[0] = width;
        self
    }

    /// The same uniforms with the selection outlined in `outline` (rgb
    /// linear, width in pixels).
    fn with_selection(mut self, outline: [f32; 4]) -> Self {
        self.selection = outline;
        self
    }

    /// The same uniforms for an image of `size` pixels with `samples`
    /// samples each: the overlay draws points and thick lines a fixed
    /// number of pixels wide.
    fn with_image(mut self, size: [u32; 2], samples: u32) -> Self {
        self.view[1] = size[0].max(1) as f32;
        self.view[2] = size[1].max(1) as f32;
        self.view[3] = samples.max(1) as f32;
        self
    }
}

/// How far past its own width a strip's triangles reach, in pixels, so
/// that every pixel the line touches is drawn, with all its samples, and
/// can be given the share of it the line covers (decision 0316). Half a
/// pixel is as far as a touched pixel's middle can be; the four samples
/// lie up to 0.4 of a pixel further. 0 where strips don't fade their own
/// sides: without the finer finish the image's samples smooth them alone,
/// as before it, but an image without several samples has nothing else.
pub(crate) fn strip_fringe(finish: bool, samples: u32) -> f32 {
    if samples <= 1 {
        0.5
    } else if finish {
        MOST_FRINGE
    } else {
        0.0
    }
}

/// The furthest a strip's triangles reach past its width, in pixels.
pub(crate) const MOST_FRINGE: f32 = 0.9;

/// How far soft corners reach, as a share of the view's height: the same
/// on screen however far away the shapes are, so a coin and a castle
/// both get theirs, and a bigger window shows the same picture bigger.
const SOFT_REACH: f32 = 0.08;
/// The least and the most they reach, in pixels: a view a few pixels high
/// still has neighbours to look at, and a huge one doesn't look all over
/// its images for them.
const SOFT_REACH_LIMITS: (f32, f32) = (6.0, 160.0);

/// What the shader works soft corners out with, for a view of `size`
/// pixels: `[x, y, pixel, reach]`. A depth `z` lies `y / (z - x)` from
/// the camera, along its line of sight, in a perspective view, and
/// `z * y` in a `flat` one; a pixel is `pixel` wide in the world at a
/// distance of one (anywhere, in a flat view). All 0, which draws none,
/// for a camera whose numbers aren't usable.
fn soft_terms(view_projection: Mat4, flat: bool, size: [u32; 2]) -> [f32; 4] {
    let row = |i: usize| {
        let m = view_projection;
        (
            Vec3::new(m.x_axis[i], m.y_axis[i], m.z_axis[i]),
            m.w_axis[i],
        )
    };
    let (up, _) = row(1);
    let (deeper, from) = row(2);
    let (away, start) = row(3);
    let (x, y) = if flat {
        (0.0, 1.0 / deeper.length())
    } else {
        // The depth is `x + y / distance`: the matrix's third row is `x`
        // times its fourth, and `y` more in the last column.
        let x = deeper.dot(away) / away.length_squared();
        (x, from - x * start)
    };
    let height = size[1].max(1) as f32;
    let pixel = 2.0 / (height * up.length());
    let (least, most) = SOFT_REACH_LIMITS;
    let reach = (height * SOFT_REACH).clamp(least, most);
    let usable = [x, y, pixel].iter().all(|v| v.is_finite()) && y != 0.0;
    if usable {
        [x, y, pixel, reach]
    } else {
        [0.0; 4]
    }
}

/// How far around the focus point a flat view's grid reaches, for a view
/// showing `height` centimetres: past the view's edges, so a flat view's
/// grid looks endless.
pub(crate) fn flat_grid_reach(height: f32) -> f32 {
    let reach = height * 2.0;
    if reach.is_finite() {
        reach.clamp(GRID_MIN_REACH, GRID_HALF_EXTENT)
    } else {
        GRID_MIN_REACH
    }
}

/// The grid plane's two directions, made unit length; the ground's if
/// they are broken or point the same way.
fn usable_plane([u, v]: [Vec3; 2]) -> [Vec3; 2] {
    let (u, v) = (u.normalize_or_zero(), v.normalize_or_zero());
    if u == Vec3::ZERO || v == Vec3::ZERO || u.cross(v).length() < 1e-3 {
        GROUND_PLANE
    } else {
        [u, v]
    }
}

/// How far around the focus point the grid reaches before it has faded
/// out, for a camera `distance` away from it.
pub(crate) fn grid_reach(distance: f32) -> f32 {
    let reach = distance * GRID_REACH_PER_DISTANCE;
    if reach.is_finite() {
        reach.clamp(GRID_MIN_REACH, GRID_HALF_EXTENT)
    } else {
        GRID_MIN_REACH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_match_the_shader_layout() {
        // Two mat4x4<f32>, twenty vec4<f32> and sixteen shadows, no
        // padding.
        assert_eq!(std::mem::size_of::<FrameUniforms>(), 704);
        assert_eq!(std::mem::size_of::<FrameUniforms>() % 16, 0);
    }

    #[test]
    fn depth_runs_from_one_at_the_near_end_to_nothing_at_the_far_one() {
        let view = glam::Vec2::new(1280.0, 800.0);
        let eye = Vec3::new(0.0, -500.0, 100.0);
        let camera = tools::Camera::looking_at(eye, Vec3::new(0.0, 0.0, 100.0));
        let depth = |m: Mat4, far: f32, away: f32| {
            let clip = turned(m, far) * (eye + Vec3::Y * away).extend(1.0);
            clip.z / clip.w
        };
        let m = camera.view_projection(view);
        assert!((depth(m, 1.0, tools::camera::NEAR_PLANE) - 1.0).abs() < 1e-4);
        assert!(depth(m, 1.0, tools::camera::FAR_PLANE).abs() < 1e-6);
        // A tenth of a millimetre can be told apart at 100 m, which the
        // camera's own depth can't.
        assert!(depth(m, 1.0, 10_000.0) > depth(m, 1.0, 10_000.01));
        let flat = tools::Camera {
            ortho_height: Some(300.0),
            ..camera
        };
        let m = flat.view_projection(view);
        let params = FrameParams {
            view_projection: m,
            camera_position: eye,
            focus: Vec3::new(0.0, 0.0, 100.0),
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            fine_spacing: None,
            flat_height: Some(300.0),
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        };
        // Past the furthest corner, and what is in front stays in front.
        let far = flat_far(&params, [Vec3::new(0.0, 700.0, 0.0)]);
        assert!(far < 0.01);
        assert!((depth(m, far, tools::camera::NEAR_PLANE) - 1.0).abs() < 1e-4);
        for (near, beyond) in [(100.0, 100.1), (1200.0, 1200.01), (1200.0, 2100.0)] {
            assert!(depth(m, far, near) > depth(m, far, beyond));
            assert!(depth(m, far, beyond) > 0.0);
        }
        // What can't be told leaves the camera's own end.
        assert_eq!(flat_far(&params, [Vec3::NAN]), 1.0);
        let upright = FrameParams {
            flat_height: None,
            ..params
        };
        assert_eq!(flat_far(&upright, [Vec3::ZERO]), 1.0);
        let broken = FrameParams {
            view_projection: Mat4::NAN,
            ..params
        };
        assert_eq!(flat_far(&broken, [Vec3::ZERO]), 1.0);
    }

    #[test]
    fn the_screen_axes_point_right_and_up() {
        let camera = tools::Camera::looking_at(Vec3::new(0.0, -500.0, 0.0), Vec3::ZERO);
        let (right, up) = screen_axes(camera.view_projection(glam::Vec2::new(1600.0, 900.0)));
        assert!(right.distance(Vec3::X) < 1e-4, "{right}");
        assert!(up.distance(Vec3::Z) < 1e-4, "{up}");
    }

    #[test]
    fn grid_levels_grow_tenfold() {
        let [a, b, c] = GRID_SPACINGS;
        assert_eq!(b, a * 10.0);
        assert_eq!(c, b * 10.0);
        assert!(c < GRID_HALF_EXTENT);
    }

    #[test]
    fn srgb_conversion_matches_known_values() {
        assert_eq!(srgb_to_linear(0.0), 0.0);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
        // Mid grey in sRGB is about 21% light.
        assert!((srgb_to_linear(0.5) - 0.214).abs() < 0.001);
        assert_eq!(srgb_to_linear(-3.0), 0.0);
        assert!((srgb_to_linear(9.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn uniforms_carry_the_camera_and_sky() {
        let u = FrameUniforms::new(&FrameParams {
            view_projection: Mat4::IDENTITY,
            camera_position: Vec3::new(1.0, 2.0, 3.0),
            focus: Vec3::new(1.0, 2.0, 1003.0),
            sky_top: [1.0, 0.5, 0.0],
            sky_horizon: [0.0, 0.0, 0.0],
            ground: [0.5, 0.5, 0.5],
            fine_spacing: Some(10.0),
            flat_height: None,
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        });
        assert_eq!(u.camera, [1.0, 2.0, 3.0, 1.0]);
        assert_eq!(u.focus[..3], [1.0, 2.0, 1003.0]);
        assert_eq!(u.focus[3], grid_reach(1000.0));
        assert_eq!(u.inverse_view_projection, Mat4::IDENTITY.to_cols_array_2d());
        assert!((u.ground[0] - 0.214).abs() < 0.001);
        assert_eq!(u.grid[3], GRID_HALF_EXTENT);
        assert_eq!(u.sky_top[0], 1.0);
        assert!((u.sky_top[1] - 0.214).abs() < 0.001);
        let turned = turned(Mat4::IDENTITY, 1.0);
        assert_eq!(u.view_projection, turned.to_cols_array_2d());
        assert_eq!(u.grid_strength[0], GRID_STRENGTHS[0]);
    }

    #[test]
    fn the_finest_level_can_be_off_half_metres_or_ten_centimetres() {
        let [minor, major, super_level] = GRID_STRENGTHS;
        assert_eq!(grid_levels(None), (10.0, [0.0, major, super_level, 0.0]));
        assert_eq!(
            grid_levels(Some(10.0)),
            (10.0, [minor, major, super_level, 0.0])
        );
        assert_eq!(
            grid_levels(Some(50.0)),
            (50.0, [HALF_METRE_STRENGTH, major, super_level, 0.0])
        );
        for broken in [0.0, -5.0, f32::NAN, 100.0, 5000.0] {
            assert_eq!(grid_levels(Some(broken)).1[0], 0.0, "{broken}");
        }
    }

    #[test]
    fn the_grid_reaches_farther_when_zoomed_out() {
        assert_eq!(grid_reach(0.0), GRID_MIN_REACH);
        assert!(grid_reach(5000.0) > grid_reach(1500.0));
        assert_eq!(grid_reach(1e9), GRID_HALF_EXTENT);
        assert_eq!(grid_reach(f32::NAN), GRID_MIN_REACH);
    }

    #[test]
    fn a_broken_matrix_still_gives_usable_uniforms() {
        let u = FrameUniforms::new(&FrameParams {
            view_projection: Mat4::ZERO,
            camera_position: Vec3::ZERO,
            focus: Vec3::ZERO,
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            fine_spacing: None,
            flat_height: None,
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        });
        assert!(
            u.inverse_view_projection
                .iter()
                .flatten()
                .all(|v| v.is_finite())
        );
    }

    #[test]
    fn flat_views_get_their_own_grid_plane_and_reach() {
        let u = FrameUniforms::new(&FrameParams {
            view_projection: Mat4::IDENTITY,
            camera_position: Vec3::new(0.0, -50_000.0, 0.0),
            focus: Vec3::ZERO,
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            fine_spacing: None,
            flat_height: Some(1500.0),
            grid_plane: [Vec3::X, Vec3::Z * 3.0],
            look: FrameLook::default(),
        });
        assert_eq!(u.view[0], 1.0, "flat");
        assert_eq!(u.grid_v[..3], [0.0, 0.0, 1.0], "made unit length");
        assert_eq!(
            u.focus[3],
            flat_grid_reach(1500.0),
            "sized to the view, not the standoff"
        );
    }

    #[test]
    fn a_broken_grid_plane_falls_back_to_the_ground() {
        assert_eq!(usable_plane([Vec3::ZERO, Vec3::Z]), GROUND_PLANE);
        assert_eq!(usable_plane([Vec3::X, Vec3::X * 2.0]), GROUND_PLANE);
        assert_eq!(usable_plane([Vec3::NAN, Vec3::Y]), GROUND_PLANE);
        assert_eq!(usable_plane([Vec3::Y, Vec3::Z]), [Vec3::Y, Vec3::Z]);
    }

    #[test]
    fn a_setups_switches_reach_the_shader_in_range() {
        let params = FrameParams {
            view_projection: Mat4::IDENTITY,
            camera_position: Vec3::ZERO,
            focus: Vec3::ZERO,
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            fine_spacing: None,
            flat_height: None,
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        };
        let standard = FrameUniforms::for_setup(&FrameSetup::new(params), [640, 400], 4);
        assert_eq!(standard.lines[0], 1.0);
        assert_eq!(standard.selection, [0.0; 4]);
        assert_eq!(standard.grid_colour[3], 1.0);
        assert_eq!(standard.view[1..3], [640.0, 400.0]);
        let wild = FrameSetup {
            edge_width: f32::NAN,
            selection_outline: ([1.0, 0.5, 0.0], 99.0),
            show_grid: false,
            ..FrameSetup::new(params)
        };
        let u = FrameUniforms::for_setup(&wild, [0, 0], 4);
        assert_eq!(u.lines[0], 1.0);
        assert_eq!(u.selection, [1.0, 0.5, 0.0, 8.0]);
        assert_eq!(u.grid_colour[3], 0.0);
        assert_eq!(u.view[1..3], [1.0, 1.0], "never a zero-sized image");
        let thick = FrameSetup {
            edge_width: 30.0,
            selection_outline: ([0.0; 3], -2.0),
            ..FrameSetup::new(params)
        };
        let u = FrameUniforms::for_setup(&thick, [1, 1], 4);
        assert_eq!((u.lines[0], u.selection[3]), (8.0, 0.0));
    }

    #[test]
    fn lines_fade_their_own_sides_except_in_classic_with_samples() {
        // Decision 0316: Classic at 4× is drawn exactly as before the
        // finer finish; without samples there is nothing else to smooth
        // a line.
        assert_eq!(strip_fringe(false, 4), 0.0);
        assert_eq!(strip_fringe(false, 1), 0.5);
        assert_eq!(strip_fringe(true, 1), 0.5);
        assert_eq!(strip_fringe(true, 4), MOST_FRINGE);
        // Enough for every sample of a pixel the line touches: they lie
        // up to 3/8 and 1/8 of a pixel off its middle.
        assert!(MOST_FRINGE > 0.5 + 0.375f32.hypot(0.125));
        let mut setup = FrameSetup::new(FrameParams {
            view_projection: Mat4::IDENTITY,
            camera_position: Vec3::ZERO,
            focus: Vec3::ZERO,
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            fine_spacing: None,
            flat_height: None,
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        });
        let u = FrameUniforms::for_setup(&setup, [640, 400], 4);
        assert_eq!((u.lines[1], u.lines[2], u.shadow_info[2]), (0.0, 0.0, 0.0));
        assert_eq!(u.view[3], 4.0);
        setup.frame.look.finish = true;
        setup.show_cavity = true;
        let u = FrameUniforms::for_setup(&setup, [640, 400], 1);
        assert_eq!((u.lines[1], u.lines[2], u.shadow_info[2]), (0.5, 1.0, 1.0));
        assert_eq!(u.view[3], 1.0);
    }

    #[test]
    fn soft_corners_find_distances_and_sizes_again_from_the_camera() {
        let size = [1280, 800];
        let view = glam::Vec2::new(1280.0, 800.0);
        let perspective =
            tools::Camera::looking_at(Vec3::new(300.0, -400.0, 250.0), Vec3::new(10.0, 0.0, 50.0));
        let flat = tools::Camera {
            ortho_height: Some(300.0),
            ..perspective
        };
        for camera in [perspective, flat] {
            let is_flat = camera.ortho_height.is_some();
            let m = camera.view_projection(view);
            let [x, y, pixel, reach] = soft_terms(m, is_flat, size);
            assert_eq!(reach, 800.0 * SOFT_REACH);
            for point in [Vec3::ZERO, Vec3::new(50.0, 20.0, 90.0)] {
                let clip = m * point.extend(1.0);
                let z = clip.z / clip.w;
                let found = if is_flat { z * y } else { y / (z - x) };
                let truly = (point - camera.position).dot(camera.forward());
                // In a flat view from its near plane, a centimetre on.
                let near = if is_flat {
                    tools::camera::NEAR_PLANE
                } else {
                    0.0
                };
                assert!(
                    (found + near - truly).abs() < truly.abs() * 1e-3,
                    "{found} {truly}"
                );
                // A step of a pixel's size to the side is a pixel.
                let across = camera.forward().cross(Vec3::Z).normalize();
                let step = pixel * if is_flat { 1.0 } else { truly };
                let beside = m * (point + across * step).extend(1.0);
                let moved = (beside.x / beside.w - clip.x / clip.w) * 640.0;
                assert!((moved - 1.0).abs() < 0.01, "{moved}");
            }
        }
        // The reach goes with the view's height, within limits.
        let reach = |h: u32| soft_terms(perspective.view_projection(view), false, [1280, h])[3];
        assert_eq!((reach(1), reach(100_000)), SOFT_REACH_LIMITS);
        assert!(reach(1600) > reach(800));
        // A camera that isn't one draws none.
        for broken in [Mat4::ZERO, Mat4::NAN] {
            assert_eq!(soft_terms(broken, false, size), [0.0; 4]);
            assert_eq!(soft_terms(broken, true, size), [0.0; 4]);
        }
        // Off, as standard, nothing of it reaches the shader.
        let params = FrameParams {
            view_projection: perspective.view_projection(view),
            camera_position: perspective.position,
            focus: Vec3::ZERO,
            sky_top: [0.0; 3],
            sky_horizon: [0.0; 3],
            ground: [0.0; 3],
            fine_spacing: None,
            flat_height: None,
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        };
        let mut setup = FrameSetup::new(params);
        assert_eq!(FrameUniforms::for_setup(&setup, size, 4).soft, [0.0; 4]);
        setup.soft_corners = true;
        assert!(FrameUniforms::for_setup(&setup, size, 4).soft[3] > 0.0);
    }

    #[test]
    fn coarser_grid_levels_are_stronger() {
        let [a, b, c] = GRID_STRENGTHS;
        assert!(0.0 < a && a < b && b < c && c < 0.5, "a quiet grid");
    }

    #[test]
    fn the_look_reaches_the_shader_in_range() {
        let base = FrameParams {
            view_projection: Mat4::IDENTITY,
            camera_position: Vec3::new(0.0, -500.0, 300.0),
            focus: Vec3::ZERO,
            sky_top: [0.5; 3],
            sky_horizon: [0.4; 3],
            ground: [0.3; 3],
            fine_spacing: None,
            flat_height: None,
            grid_plane: GROUND_PLANE,
            look: FrameLook::default(),
        };
        let standard = FrameUniforms::new(&base);
        assert_eq!(standard.look, [1.0, 0.5, 0.12, 0.0]);
        assert_eq!(standard.grid_colour, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(standard.shadow_info[0], 0.0);
        let mut look = FrameLook {
            horizon_line: false,
            main_light: f32::NAN,
            camera_light: 9.0,
            shine: -1.0,
            grid_strength: f32::INFINITY,
            shadow_count: 99,
            ..FrameLook::default()
        };
        look.shadows[0] = [1.0, 2.0, 30.0, 4.0];
        look.shadows[1] = [f32::NAN, 0.0, 30.0, 0.5];
        let u = FrameUniforms::new(&FrameParams { look, ..base });
        assert_eq!(u.look, [0.0, 0.5, 2.0, 0.0]);
        assert_eq!(u.grid_colour[3], 1.0);
        assert_eq!(u.shadow_info[0], MAX_SHADOWS as f32);
        assert_eq!(u.shadows[0], [1.0, 2.0, 30.0, 1.0]);
        assert_eq!(u.shadows[1], [0.0; 4], "a broken shadow is left out");
        assert_eq!(u.with_grid_shown(false).grid_colour[3], 0.0);
    }
}
