//! The render pipelines: one table says how each kind of geometry is
//! drawn ([`PipelineSpec`]), and [`Pipelines`] makes them all once per
//! device, to be shared by every renderer on it (the viewport overhaul,
//! decision 0316).

use crate::geometry::{LineVertex, Sprite};
use crate::mesh_draw::ObjectUniforms;
use crate::outline::OutlineVertex;
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, FACING_FORMAT, SHADER_SOURCE};
use crate::streams::{ColdVertex, HotVertex};
use std::cell::Cell;
use std::sync::{Arc, OnceLock};

/// The kinds of geometry the viewport draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PipelineKind {
    /// The background gradient, behind everything.
    Sky,
    /// The ground grid (and the soft shadows): see-through, hidden behind
    /// solids.
    Grid,
    /// See-through lines hidden behind solids: the axes.
    Lines,
    /// The axes as strips that fade their own sides (decision 0316),
    /// where lines do.
    AxisStrips,
    /// The overlay's see-through tinted triangles, laid on faces.
    Tints,
    /// The overlay's points and thick lines, a fixed size on screen.
    Sprites,
    /// The same, drawn over everything, never hidden: helpers that run
    /// through a shape (a deformer's axis, decision 0158).
    SpritesOnTop,
    /// An object's mesh, placed in the world: its faces.
    MeshFaces,
    /// The same, for depth only, into the one-pixel image used to find
    /// the point under the mouse (see `pick`): only the places are read.
    MeshPickDepth,
    /// An object's edges, as the GPU's own one-pixel lines: for a mesh
    /// too big to read as storage, or a GPU that can't read storage in
    /// vertex shaders (see `MeshWideLines`).
    MeshLines,
    /// An object's edges as strips a set width on screen (decision 0221),
    /// each edge two triangles worked out from its ends, read from the
    /// mesh's vertices and edges as storage.
    MeshWideLines,
    /// Every point of an object as a small dot.
    MeshPoints,
    /// An object's outline shell (decision 0201).
    MeshOutline,
    /// Cavity and over it the selection's outline (decision 0220): one
    /// triangle over what the objects cover, reading the facing image.
    ScreenEffects,
    /// Objects' faces again, as depth alone and pushed a little back:
    /// what edges, dots and the overlay are hidden behind, so they lie
    /// cleanly on the surfaces they belong to (decision 0318).
    MeshFacesBehindLines,
    /// Outline shells again, as depth alone, with those faces.
    MeshOutlineBehindLines,
    /// Objects' faces as depth alone, where they are: the surfaces' own
    /// depth again, beside kept surfaces whose depth was last pushed
    /// back for lines that have gone (decision 0316).
    MeshFacesDepth,
    /// Outline shells as depth alone, with those faces.
    MeshOutlineDepth,
}

/// What a pipeline's vertices are read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VertexInput {
    /// Nothing: the shader makes its corners from their numbers.
    None,
    /// [`LineVertex`] records.
    Line,
    /// The same, two at a time: a line an instance.
    LinePair,
    /// [`Sprite`] records, one a sprite.
    Sprite,
    /// A mesh's two streams side by side: [`HotVertex`] and
    /// [`ColdVertex`] records.
    Mesh,
    /// A mesh's places alone ([`HotVertex`] records): its one-pixel
    /// edges, and its faces when picking.
    MeshPlaces,
    /// [`HotVertex`] records, one a dot.
    MeshPoint,
    /// [`OutlineVertex`] records.
    Outline,
}

/// Which bind groups a pipeline reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// The frame's uniforms only.
    Frame,
    /// The frame's, then one object's placement and textures.
    Object,
    /// The same, then the mesh's vertices and edges as storage.
    WideEdges,
    /// The frame's, then the facing image (screen effects).
    Screen,
}

/// How a pipeline uses the depth image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Depth {
    /// None at all (screen effects, drawn in a pass without depth).
    None,
    /// Hidden behind what's nearer; writes nothing.
    Test,
    /// Hidden behind what's nearer, and hides what's behind.
    TestAndWrite,
    /// Drawn whatever is nearer; writes nothing.
    Always,
}

/// What a pipeline draws into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Targets {
    /// The colour image.
    Colour,
    /// The colour and facing images (the surfaces' pass).
    ColourAndFacing,
    /// Depth alone, single-sampled (picking).
    DepthOnly,
    /// Depth alone, with the view's samples: the depth that lines are
    /// hidden behind (decision 0318). Its fragment shader only leaves
    /// out what the surfaces' own leaves out.
    LineDepth,
}

/// How one kind of geometry is drawn: everything wgpu needs, in one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PipelineSpec {
    pub(crate) kind: PipelineKind,
    pub(crate) label: &'static str,
    pub(crate) vertex: &'static str,
    /// The fragment shader; none for depth only.
    pub(crate) fragment: Option<&'static str>,
    pub(crate) topology: wgpu::PrimitiveTopology,
    pub(crate) input: VertexInput,
    pub(crate) layout: Layout,
    /// Mixed over what's there by its alpha, or opaque.
    pub(crate) blend: bool,
    pub(crate) depth: Depth,
    /// Pushed back by this much (constant, slope) so what lies at the
    /// same depth draws cleanly on top. Never on the surfaces that are
    /// seen (decision 0318): both sides of a face are drawn, and a push
    /// that grows with the slope puts a face seen edge-on behind the
    /// back of the shape, which then shows through along the outline.
    pub(crate) bias: (i32, f32),
    pub(crate) targets: Targets,
    /// Built only when the GPU reads storage in vertex shaders.
    pub(crate) needs_vertex_storage: bool,
}

const TRIANGLES: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::TriangleList;
const LINES: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::LineList;

/// A pipeline drawn over the colour image, hidden behind solids.
const fn see_through(
    kind: PipelineKind,
    label: &'static str,
    vertex: &'static str,
    fragment: &'static str,
    input: VertexInput,
    layout: Layout,
) -> PipelineSpec {
    PipelineSpec {
        kind,
        label,
        vertex,
        fragment: Some(fragment),
        topology: TRIANGLES,
        input,
        layout,
        blend: true,
        depth: Depth::Test,
        bias: (0, 0.0),
        targets: Targets::Colour,
        needs_vertex_storage: false,
    }
}

/// Every pipeline, in [`PipelineKind`] order: a new pipeline is one entry.
pub(crate) const SPECS: [PipelineSpec; 18] = [
    PipelineSpec {
        depth: Depth::Always,
        blend: false,
        targets: Targets::ColourAndFacing,
        ..see_through(
            PipelineKind::Sky,
            "sky pipeline",
            "sky_vs",
            "sky_fs",
            VertexInput::None,
            Layout::Frame,
        )
    },
    // The grid is pushed back further than faces, so a shape lying on the
    // ground (a plane, a disc) hides the grid under it.
    PipelineSpec {
        bias: (16, 6.0),
        ..see_through(
            PipelineKind::Grid,
            "grid pipeline",
            "grid_vs",
            "grid_fs",
            VertexInput::None,
            Layout::Frame,
        )
    },
    PipelineSpec {
        topology: LINES,
        ..see_through(
            PipelineKind::Lines,
            "line pipeline",
            "axis_vs",
            "line_fs",
            VertexInput::Line,
            Layout::Frame,
        )
    },
    see_through(
        PipelineKind::AxisStrips,
        "axis strip pipeline",
        "axis_strip_vs",
        "axis_strip_fs",
        VertexInput::LinePair,
        Layout::Frame,
    ),
    see_through(
        PipelineKind::Tints,
        "overlay tint pipeline",
        "line_vs",
        "line_fs",
        VertexInput::Line,
        Layout::Frame,
    ),
    see_through(
        PipelineKind::Sprites,
        "overlay sprite pipeline",
        "sprite_vs",
        "sprite_fs",
        VertexInput::Sprite,
        Layout::Frame,
    ),
    PipelineSpec {
        depth: Depth::Always,
        ..see_through(
            PipelineKind::SpritesOnTop,
            "overlay sprite on top pipeline",
            "sprite_vs",
            "sprite_fs",
            VertexInput::Sprite,
            Layout::Frame,
        )
    },
    // Faces are drawn exactly where they are (decision 0318): the push
    // that lets their own edges draw cleanly on top is
    // `MeshFacesBehindLines`'s, in a depth image of the lines' own.
    PipelineSpec {
        blend: false,
        depth: Depth::TestAndWrite,
        targets: Targets::ColourAndFacing,
        ..see_through(
            PipelineKind::MeshFaces,
            "object face pipeline",
            "mesh_face_vs",
            "mesh_face_fs",
            VertexInput::Mesh,
            Layout::Object,
        )
    },
    PipelineSpec {
        fragment: None,
        blend: false,
        depth: Depth::TestAndWrite,
        targets: Targets::DepthOnly,
        ..see_through(
            PipelineKind::MeshPickDepth,
            "object pick depth pipeline",
            "mesh_pick_vs",
            "mesh_face_fs",
            VertexInput::MeshPlaces,
            Layout::Object,
        )
    },
    PipelineSpec {
        topology: LINES,
        ..see_through(
            PipelineKind::MeshLines,
            "object edge pipeline",
            "mesh_line_vs",
            "line_fs",
            VertexInput::MeshPlaces,
            Layout::Object,
        )
    },
    PipelineSpec {
        needs_vertex_storage: true,
        ..see_through(
            PipelineKind::MeshWideLines,
            "object wide edge pipeline",
            "mesh_wide_line_vs",
            "mesh_edge_fs",
            VertexInput::None,
            Layout::WideEdges,
        )
    },
    see_through(
        PipelineKind::MeshPoints,
        "object point pipeline",
        "mesh_point_vs",
        "mesh_point_fs",
        VertexInput::MeshPoint,
        Layout::Object,
    ),
    PipelineSpec {
        blend: false,
        depth: Depth::TestAndWrite,
        targets: Targets::ColourAndFacing,
        ..see_through(
            PipelineKind::MeshOutline,
            "object outline pipeline",
            "outline_vs",
            "outline_fs",
            VertexInput::Outline,
            Layout::Object,
        )
    },
    PipelineSpec {
        depth: Depth::None,
        ..see_through(
            PipelineKind::ScreenEffects,
            "screen effects pipeline",
            "effects_vs",
            "effects_fs",
            VertexInput::None,
            Layout::Screen,
        )
    },
    // Faces pushed very slightly back, as depth alone, so their own
    // edges, at exactly the same depth, are drawn cleanly on top instead
    // of flickering, and a strip a few pixels wide isn't cut by the face
    // rising under it.
    PipelineSpec {
        blend: false,
        depth: Depth::TestAndWrite,
        bias: FACES_BEHIND_LINES,
        targets: Targets::LineDepth,
        ..see_through(
            PipelineKind::MeshFacesBehindLines,
            "object face depth pipeline",
            "mesh_face_vs",
            "mesh_depth_fs",
            VertexInput::Mesh,
            Layout::Object,
        )
    },
    PipelineSpec {
        blend: false,
        depth: Depth::TestAndWrite,
        targets: Targets::LineDepth,
        ..see_through(
            PipelineKind::MeshOutlineBehindLines,
            "object outline depth pipeline",
            "outline_vs",
            "outline_depth_fs",
            VertexInput::Outline,
            Layout::Object,
        )
    },
    // The same two without the push: the depth the surfaces' own pass
    // leaves, made again beside kept surfaces (decision 0316).
    PipelineSpec {
        blend: false,
        depth: Depth::TestAndWrite,
        targets: Targets::LineDepth,
        ..see_through(
            PipelineKind::MeshFacesDepth,
            "object face own depth pipeline",
            "mesh_face_vs",
            "mesh_depth_fs",
            VertexInput::Mesh,
            Layout::Object,
        )
    },
    PipelineSpec {
        blend: false,
        depth: Depth::TestAndWrite,
        targets: Targets::LineDepth,
        ..see_through(
            PipelineKind::MeshOutlineDepth,
            "object outline own depth pipeline",
            "outline_vs",
            "outline_depth_fs",
            VertexInput::Outline,
            Layout::Object,
        )
    },
];

/// How far faces are pushed back in the depth that lines are hidden
/// behind: a few of the depth image's steps, and twice their slope a
/// pixel, so a strip reaches two pixels each side of its edge on a face
/// of any slope.
pub(crate) const FACES_BEHIND_LINES: (i32, f32) = (4, 2.0);

impl PipelineKind {
    /// Its entry in [`SPECS`].
    pub(crate) fn spec(self) -> &'static PipelineSpec {
        &SPECS[self as usize]
    }
}

impl PipelineSpec {
    /// Whether the spec makes sense, with a plain message saying what's
    /// wrong if not. `entry_points` are the shader's.
    pub(crate) fn check(&self, entry_points: &[&str]) -> Result<(), String> {
        let name = self.label;
        let fail = |why: &str| Err(format!("The {name} is set up wrongly: {why}."));
        if !entry_points.contains(&self.vertex) {
            return fail(&format!("the shader has no \"{}\"", self.vertex));
        }
        if let Some(fragment) = self.fragment
            && !entry_points.contains(&fragment)
        {
            return fail(&format!("the shader has no \"{fragment}\""));
        }
        match (self.targets, self.fragment) {
            (Targets::DepthOnly, Some(_)) => {
                return fail("drawing depth only, it can't have a fragment shader");
            }
            (Targets::DepthOnly, None) => {}
            (_, None) => return fail("drawing colour, it needs a fragment shader"),
            _ => {}
        }
        let depth_alone = matches!(self.targets, Targets::DepthOnly | Targets::LineDepth);
        if depth_alone && self.depth != Depth::TestAndWrite {
            return fail("drawing depth only, it must write depth");
        }
        // Both sides of a face are drawn, so a face pushed back by its
        // slope would let the back of its shape show through along the
        // shape's outline (decision 0318).
        if self.targets == Targets::ColourAndFacing && self.bias != (0, 0.0) {
            return fail("surfaces are drawn where they are: only the lines' depth is pushed back");
        }
        if (self.layout == Layout::Screen) != (self.depth == Depth::None) {
            return fail("screen effects, and only they, are drawn without depth");
        }
        if self.layout == Layout::Screen && self.targets != Targets::Colour {
            return fail("a screen effect reads the facing image, so it can only draw colour");
        }
        if self.targets == Targets::ColourAndFacing && self.blend {
            return fail("the facing image holds flags, which mustn't be blended");
        }
        if self.layout == Layout::WideEdges
            && (self.input != VertexInput::None || !self.needs_vertex_storage)
        {
            return fail("strips read their vertices from storage");
        }
        let per_object = matches!(
            self.input,
            VertexInput::Mesh
                | VertexInput::MeshPlaces
                | VertexInput::MeshPoint
                | VertexInput::Outline
        );
        if per_object && self.layout != Layout::Object {
            return fail("it draws an object's mesh, so it needs the object's placement");
        }
        Ok(())
    }
}

/// What the GPU can do that the renderer depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuSupport {
    /// The most samples per pixel it draws with, for smooth edges: 4, or
    /// 1 for none. An image can be asked for with fewer
    /// ([`crate::ViewportRenderer::create_target_with`]).
    pub sample_count: u32,
    /// Whether vertex shaders can read storage buffers (wgpu's
    /// `VERTEX_STORAGE`): edges are then drawn as strips a set width
    /// (decision 0221), otherwise as one-pixel lines.
    pub vertex_storage: bool,
}

impl GpuSupport {
    /// What `adapter` supports.
    pub fn of(adapter: &wgpu::Adapter) -> Self {
        Self {
            sample_count: crate::best_sample_count(adapter),
            vertex_storage: adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::VERTEX_STORAGE),
        }
    }
}

thread_local! {
    /// How many pipelines were made on this thread, for tests.
    static MADE: Cell<u64> = const { Cell::new(0) };
}

/// The shader, its bind group layouts and every pipeline, made once per
/// device and shared (an [`Arc`], [`crate::ViewportRenderer::sharing`]) by
/// every renderer on it: the views of every scene tab and the Material
/// mode's previews.
///
/// A pipeline draws into images of one number of samples a pixel only, so
/// there is a set of them for each (`PipelineSet`), made the first time
/// an image with that many is drawn and kept: the Smoothing setting can
/// change while the app runs, each frame drawing with the set its own
/// image needs, and nothing else a renderer holds depends on it.
#[derive(Debug)]
pub struct Pipelines {
    sample_count: u32,
    shader: wgpu::ShaderModule,
    layouts: PipelineLayouts,
    vertex_storage: bool,
    pub(crate) frame_layout: wgpu::BindGroupLayout,
    pub(crate) object_layout: wgpu::BindGroupLayout,
    /// How a mesh's vertices and edges are bound for its strips.
    pub(crate) edge_layout: wgpu::BindGroupLayout,
    /// How the screen effects read a target's facing image.
    pub(crate) screen_layout: wgpu::BindGroupLayout,
    /// The sets for one sample a pixel and for several.
    sets: [OnceLock<PipelineSet>; 2],
    /// Finding what is under the mouse draws into an image of its own,
    /// always with one sample.
    pick: wgpu::RenderPipeline,
    /// Bytes between objects' placements in a uniform buffer (the GPU's
    /// alignment for them).
    pub(crate) object_stride: u64,
    /// Whether this GPU copies an image of one sample a pixel, and of
    /// several, faithfully, each tried once: surfaces are only kept
    /// between frames if it does (decision 0316).
    copies: [crate::kept::CopyTrial; 2],
}

/// The pipeline layouts, by [`Layout`].
#[derive(Debug)]
struct PipelineLayouts {
    frame: wgpu::PipelineLayout,
    object: wgpu::PipelineLayout,
    wide: wgpu::PipelineLayout,
    screen: wgpu::PipelineLayout,
}

impl PipelineLayouts {
    fn get(&self, layout: Layout) -> &wgpu::PipelineLayout {
        match layout {
            Layout::Frame => &self.frame,
            Layout::Object => &self.object,
            Layout::WideEdges => &self.wide,
            Layout::Screen => &self.screen,
        }
    }
}

/// Every pipeline for images of one number of samples a pixel.
#[derive(Debug)]
pub(crate) struct PipelineSet {
    /// By [`PipelineKind`]; `None` where the GPU can't run it, and for
    /// picking, which isn't drawn into a view's images.
    pipelines: Vec<Option<wgpu::RenderPipeline>>,
}

impl PipelineSet {
    /// The pipeline for `kind`, if the GPU can run it.
    pub(crate) fn get(&self, kind: PipelineKind) -> Option<&wgpu::RenderPipeline> {
        self.pipelines.get(kind as usize).and_then(Option::as_ref)
    }
}

impl Pipelines {
    /// Makes the shader and the pipelines' layouts on `device`; the
    /// pipelines follow when they are first drawn with. A broken entry in
    /// the table stops a debug build with a plain message.
    pub fn new(device: &wgpu::Device, support: GpuSupport) -> Arc<Self> {
        let sample_count = if support.sample_count == 4 { 4 } else { 1 };
        // The adapter may allow storage in vertex shaders while the device
        // was asked for lower limits.
        let vertex_storage =
            support.vertex_storage && device.limits().max_storage_buffers_per_shader_stage >= 2;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viewport shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_SOURCE.into()),
        });
        if cfg!(debug_assertions) {
            let entry_points = shader_entry_points();
            let names: Vec<&str> = entry_points.iter().map(String::as_str).collect();
            for spec in &SPECS {
                let checked = spec.check(&names);
                debug_assert!(checked.is_ok(), "{}", checked.err().unwrap_or_default());
            }
        }
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let object_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<ObjectUniforms>() as u64,
                        ),
                    },
                    count: None,
                },
                // The numbered checker, or a painted surface's colour.
                texture_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // A painted surface's roughness and metal, and its glow
                // (decision 0207).
                texture_entry(3),
                texture_entry(4),
            ],
        });
        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen effects layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        // A mesh's vertices and edges, read as storage by the edges'
        // strips (decision 0221).
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let edge_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh edges layout"),
            entries: &[storage(0), storage(1)],
        });
        let pipeline_layout = |label, groups: &[&wgpu::BindGroupLayout]| {
            let groups: Vec<Option<&wgpu::BindGroupLayout>> =
                groups.iter().copied().map(Some).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let frame_only = pipeline_layout("viewport layout", &[&frame_layout]);
        let object = pipeline_layout("object layout", &[&frame_layout, &object_layout]);
        let wide = pipeline_layout(
            "wide edge layout",
            &[&frame_layout, &object_layout, &edge_layout],
        );
        let screen = pipeline_layout("screen effects layout", &[&frame_layout, &screen_layout]);
        let layouts = PipelineLayouts {
            frame: frame_only,
            object,
            wide,
            screen,
        };
        let pick = PipelineKind::MeshPickDepth.spec();
        let pick = build(device, layouts.get(pick.layout), &shader, 1, pick);
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(1);
        let size = std::mem::size_of::<ObjectUniforms>() as u64;
        Arc::new(Self {
            sample_count,
            shader,
            layouts,
            vertex_storage,
            frame_layout,
            object_layout,
            edge_layout,
            screen_layout,
            sets: Default::default(),
            pick,
            object_stride: size.div_ceil(alignment) * alignment,
            copies: Default::default(),
        })
    }

    /// The samples a pixel an image gets when `wanted` are asked for:
    /// as many as the GPU draws with, or 1.
    pub fn samples(&self, wanted: u32) -> u32 {
        if wanted > 1 { self.sample_count } else { 1 }
    }

    /// The pipelines for images of `samples` samples a pixel, made now if
    /// none were drawn before.
    pub(crate) fn set(&self, device: &wgpu::Device, samples: u32) -> &PipelineSet {
        self.sets[usize::from(samples > 1)].get_or_init(|| PipelineSet {
            pipelines: SPECS
                .iter()
                .map(|spec| {
                    let left_out = spec.targets == Targets::DepthOnly
                        || (spec.needs_vertex_storage && !self.vertex_storage);
                    (!left_out).then(|| {
                        let layout = self.layouts.get(spec.layout);
                        build(device, layout, &self.shader, samples, spec)
                    })
                })
                .collect(),
        })
    }

    /// The pipeline that finds what is under the mouse.
    pub(crate) fn pick(&self) -> &wgpu::RenderPipeline {
        &self.pick
    }

    /// Whether surfaces of a view with `samples` samples a pixel can be
    /// kept between frames on this GPU: whether
    /// a copy of such an image came out right. The first call
    /// sends a tiny trial copy to the GPU and answers no; later calls
    /// look whether it is back, without waiting unless `wait` (tests).
    /// Until it is, and for good if it came out wrong, every frame is
    /// drawn whole.
    pub(crate) fn keeps_surfaces(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        samples: u32,
        wait: bool,
    ) -> bool {
        self.copies[usize::from(samples > 1)].works(device, queue, samples, wait)
    }

    /// Never keeps surfaces between frames from now on, as on a GPU
    /// whose trial copy came out wrong: every frame is drawn whole. For
    /// tests, and for ruling keeping out when a picture looks stale.
    pub fn never_keep_surfaces(&self) {
        for trial in &self.copies {
            trial.distrust();
        }
    }

    /// The most samples per pixel it draws with.
    pub fn sample_count(&self) -> u32 {
        self.sample_count
    }

    /// Whether edges are drawn as strips (the GPU reads storage in vertex
    /// shaders); otherwise as one-pixel lines.
    pub fn vertex_storage(&self) -> bool {
        self.vertex_storage
    }

    /// How many pipelines have been made on this thread so far: making a
    /// renderer that shares [`Pipelines`] adds none.
    pub fn made_on_this_thread() -> u64 {
        MADE.with(Cell::get)
    }
}

/// The names of the shader's entry points.
pub(crate) fn shader_entry_points() -> Vec<String> {
    wgpu::naga::front::wgsl::parse_str(SHADER_SOURCE)
        .map(|module| module.entry_points.iter().map(|e| e.name.clone()).collect())
        .unwrap_or_default()
}

/// The object layout's entry for a texture at `binding`.
fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// Builds one pipeline from its spec.
fn build(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    sample_count: u32,
    spec: &PipelineSpec,
) -> wgpu::RenderPipeline {
    MADE.with(|made| made.set(made.get() + 1));
    let buffers: &[Option<wgpu::VertexBufferLayout<'static>>] = match spec.input {
        VertexInput::None => &[],
        VertexInput::Line => &[Some(LineVertex::LAYOUT)],
        VertexInput::LinePair => &[Some(LineVertex::PAIR_LAYOUT)],
        VertexInput::Sprite => &[Some(Sprite::LAYOUT)],
        VertexInput::Mesh => &[Some(HotVertex::LAYOUT), Some(ColdVertex::LAYOUT)],
        VertexInput::MeshPlaces => &[Some(HotVertex::PLACE_LAYOUT)],
        VertexInput::MeshPoint => &[Some(HotVertex::POINT_LAYOUT)],
        VertexInput::Outline => &[Some(OutlineVertex::LAYOUT)],
    };
    let colour = Some(wgpu::ColorTargetState {
        format: COLOR_FORMAT,
        blend: spec.blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let colour_only = [colour.clone()];
    let with_facing = [
        colour,
        Some(wgpu::ColorTargetState {
            format: FACING_FORMAT,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        }),
    ];
    let depth_stencil = match spec.depth {
        Depth::None => None,
        depth => Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth == Depth::TestAndWrite),
            depth_compare: Some(if depth == Depth::Always {
                wgpu::CompareFunction::Always
            } else {
                wgpu::CompareFunction::LessEqual
            }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: spec.bias.0,
                slope_scale: spec.bias.1,
                clamp: 0.0,
            },
        }),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(spec.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(spec.vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: spec.topology,
            // Both sides of every face are drawn: flat and open shapes (a
            // plane, a cylinder without ends) must show from behind too.
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil,
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: spec.fragment.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: match spec.targets {
                Targets::ColourAndFacing => &with_facing,
                // Depth alone: the shader only decides what is left out.
                Targets::LineDepth | Targets::DepthOnly => &[],
                Targets::Colour => &colour_only,
            },
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        shader_entry_points()
    }

    #[test]
    fn the_table_is_in_kind_order_and_every_entry_is_sound() {
        let entry_points = names();
        let names: Vec<&str> = entry_points.iter().map(String::as_str).collect();
        for (i, spec) in SPECS.iter().enumerate() {
            assert_eq!(spec.kind as usize, i, "{}", spec.label);
            assert_eq!(spec.kind.spec(), spec);
            spec.check(&names).unwrap();
        }
    }

    #[test]
    fn a_broken_spec_is_refused_with_a_plain_message() {
        let entry_points = names();
        let names: Vec<&str> = entry_points.iter().map(String::as_str).collect();
        let faces = *PipelineKind::MeshFaces.spec();
        let broken = [
            PipelineSpec {
                vertex: "no_such_vs",
                ..faces
            },
            PipelineSpec {
                fragment: None,
                ..faces
            },
            PipelineSpec {
                blend: true,
                ..faces
            },
            PipelineSpec {
                layout: Layout::Frame,
                ..faces
            },
            PipelineSpec {
                depth: Depth::None,
                ..faces
            },
            PipelineSpec {
                targets: Targets::ColourAndFacing,
                ..*PipelineKind::ScreenEffects.spec()
            },
            PipelineSpec {
                fragment: Some("mesh_face_fs"),
                ..*PipelineKind::MeshPickDepth.spec()
            },
            PipelineSpec {
                needs_vertex_storage: false,
                ..*PipelineKind::MeshWideLines.spec()
            },
        ];
        for spec in broken {
            let why = spec.check(&names).unwrap_err();
            assert!(
                why.starts_with("The ") && why.contains("is set up wrongly: "),
                "{why}"
            );
            assert!(why.ends_with('.'), "{why}");
        }
    }

    #[test]
    fn only_the_strips_need_storage_in_vertex_shaders() {
        let needing: Vec<PipelineKind> = SPECS
            .iter()
            .filter(|s| s.needs_vertex_storage)
            .map(|s| s.kind)
            .collect();
        assert_eq!(needing, [PipelineKind::MeshWideLines]);
    }
}
