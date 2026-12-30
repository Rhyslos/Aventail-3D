//! Drawing a viewport into an offscreen image on the GPU.
//!
//! Each viewport renders into its own [`ViewportTarget`] (colour and depth
//! images, with multisampling when the GPU supports it). The caller then
//! shows the finished colour image however it likes; the app hands it to
//! egui as a texture.

use crate::chunks::Chunk;
use crate::cull::{Area, InView, LeftOut, Part, Reach, Runs, Volume};
use crate::frame::{FrameSetup, FrameUniforms, GRID_HALF_EXTENT};
use crate::geometry::{Overlay, Sprite, ground_axes};
use crate::glow::GlowImages;
use crate::kept::{
    DepthKept, KeptImage, KeptSurfaces, SurfacePart, SurfacePlan, SurfacePrint, Watched,
};
use crate::leads::Placed;
use crate::mesh_draw::{MeshDraw, MeshGeometry, ObjectUniforms};
use crate::outline::OutlineGeometry;
use crate::paint_textures::PaintMap;
use crate::pick::{PickRequest, PickResult, Picker, pick_matrix};
use crate::pipelines::{GpuSupport, Pipelines};
use crate::simplified::Simplified;
use crate::soft::SoftImages;
use crate::stages::{Frame, FrameStats, MeshPart, OverlayBuffers, Pass, draw_mesh_parts};
use crate::streams::VertexUpdate;
use crate::upload::{self, Pieces};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Colour format the viewport renders in: 8-bit RGBA, sRGB-encoded, so
/// shaders work in linear colour and the GPU encodes on write.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Format of [`ViewportTarget::display_view`]: the same bytes, read as plain
/// RGBA without sRGB decoding. egui expects this for native textures; giving
/// it the sRGB view would decode the colours twice and darken the image.
pub const DISPLAY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Depth buffer format.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The depth where nothing is drawn: the far end (`frame::turned`).
pub(crate) const NOTHING_THERE: f32 = 0.0;
/// Format of the facing image: which way the surface at each pixel faces
/// across the screen, for cavity ([decision 0065](../../../docs/decisions/0065-cavity.md)),
/// in red and green, with two flags: [`FACING_SELECTED`] in blue and
/// [`FACING_SURFACE`] in alpha. Eight bits a channel are enough for cavity
/// (decision 0316), and half the bytes of half floats.
pub const FACING_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The facing image's channel that is 1 where a surface covers the whole
/// pixel (alpha). Smoothing averages it, so a pixel only partly covered
/// reads less than 1, and isn't taken for a surface.
pub const FACING_SURFACE: usize = 3;
/// The facing image's channel that is 1 where a selected object's surface
/// covers the whole pixel (blue), for the selection's outline (decision
/// 0220).
pub const FACING_SELECTED: usize = 2;
/// The viewport shaders, in WGSL.
pub const SHADER_SOURCE: &str = include_str!("viewport.wgsl");

/// Memory a renderer holds for what it draws (decision 0267, sleeping
/// tabs): on the graphics card, and in the computer's memory, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeldMemory {
    /// On the graphics card.
    pub gpu: u64,
    /// In the computer's memory.
    pub cpu: u64,
}

impl std::ops::Add for HeldMemory {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            gpu: self.gpu.saturating_add(other.gpu),
            cpu: self.cpu.saturating_add(other.cpu),
        }
    }
}

impl std::ops::AddAssign for HeldMemory {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

/// Picks the multisample count for smooth edges: 4 when the GPU supports it
/// for both colour and depth, otherwise 1 (no multisampling).
pub fn best_sample_count(adapter: &wgpu::Adapter) -> u32 {
    let supports = |format| {
        adapter
            .get_texture_format_features(format)
            .flags
            .sample_count_supported(4)
    };
    if supports(COLOR_FORMAT) && supports(FACING_FORMAT) && supports(DEPTH_FORMAT) {
        4
    } else {
        1
    }
}

/// GPU images one viewport draws into. Create with
/// [`ViewportRenderer::create_target`].
#[derive(Debug)]
pub struct ViewportTarget {
    size: [u32; 2],
    /// Samples per pixel of the multisampled images (1: none).
    samples: u32,
    /// Multisampled colour image (only when multisampling).
    msaa: Option<wgpu::Texture>,
    msaa_view: Option<wgpu::TextureView>,
    /// The finished, single-sample colour image.
    resolved: wgpu::Texture,
    resolved_view: wgpu::TextureView,
    display_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    /// Multisampled facing image (only when multisampling).
    facing_msaa_view: Option<wgpu::TextureView>,
    /// The finished facing image, which the screen effects read.
    facing_view: wgpu::TextureView,
    /// The screen effects' way to read it.
    screen_bind_group: wgpu::BindGroup,
    /// The surfaces kept between frames, while the view is heavy and
    /// still (decision 0316).
    kept: Mutex<KeptSurfaces>,
    /// The small images soft corners and glow are worked out in, while
    /// the view shows them (decision 0316).
    small: Mutex<SmallImages>,
}

/// The small images of a view's effects, each held only while it is on.
#[derive(Debug, Default)]
struct SmallImages {
    soft: Option<SoftImages>,
    glow: Option<GlowImages>,
}

impl ViewportTarget {
    /// Size in pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Samples per pixel it draws with (1: no smoothing).
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// The finished colour image for showing in egui: the same pixels,
    /// viewed as plain RGBA ([`DISPLAY_FORMAT`]).
    pub fn display_view(&self) -> &wgpu::TextureView {
        &self.display_view
    }

    /// The finished colour image as a texture (for copying).
    pub fn color_texture(&self) -> &wgpu::Texture {
        &self.resolved
    }

    /// About how many bytes its images take on the graphics card: the
    /// colour and facing images (4 bytes a pixel each), each multisampled
    /// too when smoothing, and the depth (4 a sample); the surfaces kept
    /// between frames, while it keeps any ([`Self::kept_bytes`]); and the
    /// small images of soft corners and glow, while it shows them
    /// ([`Self::small_bytes`]).
    pub fn memory_bytes(&self) -> u64 {
        let pixels = u64::from(self.size[0]) * u64::from(self.size[1]);
        let samples = u64::from(self.samples.max(1));
        let multisampled = if samples > 1 { samples } else { 0 };
        pixels * (4 + 4 + (4 + 4) * multisampled + 4 * samples)
            + self.kept_bytes()
            + self.small_bytes()
    }

    /// The bytes of the small images that soft corners (a byte and a half
    /// a pixel of the view) and glow (about four) are worked out in: held
    /// only while the view shows them.
    pub fn small_bytes(&self) -> u64 {
        self.small.lock().map_or(0, |small| {
            let soft = small.soft.as_ref().map(|_| SoftImages::bytes(self.size));
            let glow = small.glow.as_ref().map(|_| GlowImages::bytes(self.size));
            soft.unwrap_or(0) + glow.unwrap_or(0)
        })
    }

    /// The bytes of the surfaces kept between frames (decision 0316): a
    /// copy of the colour image at the view's samples (16 bytes a pixel
    /// with 4× smoothing), held only once a heavy view has come to rest;
    /// 0 otherwise.
    pub fn kept_bytes(&self) -> u64 {
        let held = self.kept.lock().is_ok_and(|kept| kept.image.is_some());
        if held { self.colour_bytes() } else { 0 }
    }

    /// The bytes of the colour image the surfaces are drawn into.
    fn colour_bytes(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1]) * 4 * u64::from(self.samples.max(1))
    }

    /// Tells the view that what its surfaces show has changed in a way
    /// the renderer might not see for itself: the surfaces kept between
    /// frames are no longer put back, and the next frame is drawn whole.
    /// (The renderer checks everything it is given, see `kept`; a caller
    /// that knows the picture changed says so as well.)
    pub fn surfaces_changed(&self) {
        if let Ok(mut kept) = self.kept.lock() {
            kept.shows = None;
        }
    }

    /// Copies the kept surfaces into the image the lines are drawn over;
    /// returns the bytes copied.
    pub(crate) fn put_back(&self, encoder: &mut wgpu::CommandEncoder, kept: &KeptImage) -> u64 {
        let to = self.msaa.as_ref().unwrap_or(&self.resolved);
        encoder.copy_texture_to_texture(
            kept.texture.as_image_copy(),
            to.as_image_copy(),
            wgpu::Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: 1,
            },
        );
        self.colour_bytes()
    }

    /// How the screen effects read its facing image.
    pub(crate) fn screen_bind_group(&self) -> &wgpu::BindGroup {
        &self.screen_bind_group
    }

    /// Begins `pass` into its images. With `kept` (a frame that keeps
    /// its surfaces or puts kept ones back, decision 0316), the surfaces
    /// and the screen effects are drawn into that image instead of the
    /// view's own, and the depth is left standing after the lines.
    pub(crate) fn begin<'e>(
        &self,
        encoder: &'e mut wgpu::CommandEncoder,
        pass: Pass,
        kept: Option<&KeptImage>,
    ) -> wgpu::RenderPass<'e> {
        // With multisampling, drawing goes into the multisampled images,
        // which are smoothed into the finished ones at the end.
        let own = self.msaa_view.as_ref().unwrap_or(&self.resolved_view);
        let color = match (pass, kept) {
            (Pass::Scene | Pass::ScreenEffects, Some(kept)) => &kept.view,
            _ => own,
        };
        fn colour<'a>(
            color: &'a wgpu::TextureView,
            load: wgpu::LoadOp<wgpu::Color>,
            resolve_target: Option<&'a wgpu::TextureView>,
        ) -> Option<wgpu::RenderPassColorAttachment<'a>> {
            Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations {
                    load,
                    store: if resolve_target.is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })
        }
        let depth = |load, store| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations { load, store }),
                stencil_ops: None,
            })
        };
        match pass {
            // The backdrop and the surfaces, which also record which way
            // they face at each pixel, for the screen effects.
            Pass::Scene => {
                let (facing, facing_resolve) = match &self.facing_msaa_view {
                    Some(msaa) => (msaa, Some(&self.facing_view)),
                    None => (&self.facing_view, None),
                };
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("viewport surfaces"),
                    color_attachments: &[
                        colour(color, wgpu::LoadOp::Clear(wgpu::Color::BLACK), None),
                        Some(wgpu::RenderPassColorAttachment {
                            view: facing,
                            depth_slice: None,
                            resolve_target: facing_resolve,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: if facing_resolve.is_some() {
                                    wgpu::StoreOp::Discard
                                } else {
                                    wgpu::StoreOp::Store
                                },
                            },
                        }),
                    ],
                    depth_stencil_attachment: depth(
                        wgpu::LoadOp::Clear(NOTHING_THERE),
                        wgpu::StoreOp::Store,
                    ),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
            }
            // Cavity and the selection's outline, on the surfaces only,
            // before anything is drawn over them.
            Pass::ScreenEffects => encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport screen effects"),
                color_attachments: &[colour(color, wgpu::LoadOp::Load, None)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }),
            // The depth that edges, dots and the overlay are hidden
            // behind: the surfaces again, pushed a little back (decision
            // 0318). The surfaces' own depth isn't needed any more.
            Pass::LineDepth => encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport depth behind lines"),
                color_attachments: &[],
                depth_stencil_attachment: depth(
                    wgpu::LoadOp::Clear(NOTHING_THERE),
                    wgpu::StoreOp::Store,
                ),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }),
            // Last the see-through grid, lines and overlay, hidden behind
            // the surfaces in front of them.
            Pass::Lines => {
                let smoothed = self.msaa_view.is_some().then_some(&self.resolved_view);
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("viewport lines"),
                    color_attachments: &[colour(color, wgpu::LoadOp::Load, smoothed)],
                    // Nothing in this pass writes depth: beside kept
                    // surfaces it stands for the next frame's lines.
                    depth_stencil_attachment: depth(
                        wgpu::LoadOp::Load,
                        if kept.is_some() {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    ),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
            }
        }
    }
}

/// One object's mesh on the GPU.
#[derive(Debug)]
pub(crate) struct GpuMesh {
    /// The vertices' places and shading directions (the hot stream,
    /// [`crate::HotVertex`]): bound as storage too for the edges' strips.
    pub(crate) hot: wgpu::Buffer,
    /// Their materials, UVs and colours (the cold stream,
    /// [`crate::ColdVertex`]), in the same order.
    pub(crate) cold: wgpu::Buffer,
    pub(crate) vertex_count: u32,
    pub(crate) triangles: Option<GpuIndices>,
    /// Each material slot's part of `triangles` (decision 0177).
    pub(crate) slot_ranges: Vec<(u32, Range<u32>)>,
    pub(crate) edges: Option<GpuIndices>,
    /// The hot stream and the edges bound as storage for drawing the
    /// edges as strips (decision 0221); `None` for a mesh too big for the
    /// GPU's storage limit, or a GPU that can't read storage in vertex
    /// shaders, drawn with one-pixel lines instead.
    pub(crate) wide_edges: Option<wgpu::BindGroup>,
    /// The box round every vertex, in the mesh's own space; `None` when
    /// it can't be boxed (it is then always drawn).
    pub(crate) bounds: Option<mesh::Bounds>,
    /// Its triangles and edges in chunks with their boxes (decision
    /// 0316): only those in view are drawn.
    pub(crate) chunks: Vec<Chunk>,
    /// The average edge length, in its own space.
    pub(crate) edge_length: f32,
    /// The highest layer of its polygons (`layers`).
    pub(crate) highest_layer: u8,
    /// Which shape this is: another number after every change to its
    /// vertices, so a simplified copy made from an earlier shape is
    /// never taken ([`ViewportRenderer::set_simplified`]).
    pub(crate) version: u64,
    /// Its simplified copy for drawing it from afar (decision 0316), if
    /// one was made from the shape it is now.
    pub(crate) simplified: Option<GpuSimplified>,
    /// Whether it is only a box where the shape is: the shape itself was
    /// more than the card can hold.
    pub(crate) stands_in: bool,
}

/// A heavy mesh's simplified copy on the GPU: vertices and triangles,
/// no edges.
#[derive(Debug)]
pub(crate) struct GpuSimplified {
    pub(crate) hot: wgpu::Buffer,
    pub(crate) cold: wgpu::Buffer,
    pub(crate) triangles: GpuIndices,
    pub(crate) slot_ranges: Vec<(u32, Range<u32>)>,
    pub(crate) bounds: Option<mesh::Bounds>,
    pub(crate) chunks: Vec<Chunk>,
    /// How far apart its edges are, about, in the mesh's own space.
    pub(crate) cell: f32,
}

impl GpuSimplified {
    fn bytes(&self) -> u64 {
        self.hot.size() + self.cold.size() + self.triangles.buffer.size()
    }
}

impl GpuMesh {
    /// Takes over the boxes `geometry`'s chunks have now, when it has
    /// the same chunks.
    fn take_boxes(&mut self, geometry: &MeshGeometry) {
        let chunks = geometry.chunks();
        if self.chunks.len() == chunks.list().len() {
            self.bounds = chunks.bounds();
            self.chunks.clone_from_slice(chunks.list());
        }
    }
}

/// An outline shell on the GPU (decision 0201).
#[derive(Debug)]
pub(crate) struct GpuOutline {
    pub(crate) vertices: wgpu::Buffer,
    pub(crate) triangles: GpuIndices,
}

/// Vertex numbers on the GPU, with how many there are.
#[derive(Debug)]
pub(crate) struct GpuIndices {
    pub(crate) buffer: wgpu::Buffer,
    pub(crate) count: u32,
}

impl GpuIndices {
    /// `data` on the graphics card; `None` for no numbers, or when the
    /// card can't have them.
    fn new(device: &wgpu::Device, label: &str, data: &[u32]) -> Option<Self> {
        Self::with_usage(device, label, data, wgpu::BufferUsages::INDEX)
    }

    fn with_usage(
        device: &wgpu::Device,
        label: &str,
        data: &[u32],
        usage: wgpu::BufferUsages,
    ) -> Option<Self> {
        let buffer = upload::buffer(device, label, bytemuck::cast_slice(data), usage)?;
        Some(Self {
            buffer,
            count: u32::try_from(data.len()).unwrap_or(u32::MAX),
        })
    }
}

/// Ranges of vertex streams on their way to the GPU: gathered into one
/// staging buffer and copied from it range by range, all in one
/// submission. One upload call a range (`Queue::write_buffer`) makes a
/// staging buffer for each, which for the hundreds of ranges a sculpting
/// dab changes costs more than the bytes themselves.
#[derive(Default)]
struct RangeUpload<'a> {
    /// The bytes of every range, one after the other.
    parts: Vec<&'a [u8]>,
    /// Each range's buffer and where it starts there, in bytes.
    places: Vec<(&'a wgpu::Buffer, u64)>,
}

impl<'a> RangeUpload<'a> {
    /// Adds `ranges` of `stream`, held on the GPU in `buffer`. Ranges
    /// past the stream's end are passed over.
    fn add<T: bytemuck::Pod>(
        &mut self,
        buffer: &'a wgpu::Buffer,
        stream: &'a [T],
        ranges: &[Range<usize>],
    ) {
        let stride = std::mem::size_of::<T>() as u64;
        for range in ranges {
            let Some(part) = stream.get(range.clone()).filter(|p| !p.is_empty()) else {
                continue;
            };
            self.parts.push(bytemuck::cast_slice(part));
            self.places.push((buffer, range.start as u64 * stride));
        }
    }

    /// Sends everything added; returns the bytes uploaded.
    fn send(self, device: &wgpu::Device, queue: &wgpu::Queue) -> u64 {
        let total: u64 = self.parts.iter().map(|p| p.len() as u64).sum();
        // A single range: the queue's own staging does as well.
        if let ([part], [(buffer, at)]) = (self.parts.as_slice(), self.places.as_slice()) {
            queue.write_buffer(buffer, *at, part);
            return total;
        }
        if total == 0 {
            return 0;
        }
        let through_the_queue = |parts: &[&[u8]]| {
            for (part, (buffer, at)) in parts.iter().zip(&self.places) {
                queue.write_buffer(buffer, *at, part);
            }
            total
        };
        // More than one buffer may hold (never seen: hundreds of
        // megabytes of ranges): each range through the queue.
        if total > device.limits().max_buffer_size {
            return through_the_queue(&self.parts);
        }
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vertex ranges on their way"),
            size: total,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        // A buffer made mapped can always be written; were it ever not,
        // each range goes through the queue instead.
        let Ok(mut mapped) = staging.get_mapped_range_mut(..) else {
            return through_the_queue(&self.parts);
        };
        let mut at = 0;
        for part in &self.parts {
            mapped.slice(at..at + part.len()).copy_from_slice(part);
            at += part.len();
        }
        drop(mapped);
        staging.unmap();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vertex ranges"),
        });
        let mut from = 0;
        for (part, (buffer, at)) in self.parts.iter().zip(&self.places) {
            let size = part.len() as u64;
            encoder.copy_buffer_to_buffer(&staging, from, buffer, *at, size);
            from += size;
        }
        queue.submit([encoder.finish()]);
        total
    }
}

/// How many objects each view can place on `device`, each taking `stride`
/// bytes of the one buffer they share: a power of two, so that the four
/// views' parts together never ask for more than the card allows.
fn objects_a_view(device: &wgpu::Device, stride: u64) -> usize {
    let all = device.limits().max_buffer_size / stride.max(1);
    let each = usize::try_from(all / 4).unwrap_or(usize::MAX).max(1);
    1 << each.ilog2()
}

/// The box drawn in place of a shape the card can't hold, round `bounds`
/// (a small one at the middle when even those aren't known).
fn stand_in(bounds: Option<mesh::Bounds>) -> MeshGeometry {
    let (low, high) = bounds.map_or((glam::Vec3::splat(-1.0), glam::Vec3::ONE), |b| {
        (b.min, b.max)
    });
    let corner = |i: usize| {
        let pick = |bit: usize, low: f32, high: f32| if i & bit == 0 { low } else { high };
        glam::Vec3::new(
            pick(1, low.x, high.x),
            pick(2, low.y, high.y),
            pick(4, low.z, high.z),
        )
    };
    const SIDES: [[u32; 4]; 6] = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let sides = SIDES.map(|side| Some(side.map(mesh::VertexId::from_raw).to_vec()));
    let shape = mesh::Mesh::from_slots((0..8).map(|i| Some(corner(i))).collect(), sides.into(), []);
    shape.map_or_else(
        |_| MeshGeometry::default(),
        |shape| MeshGeometry::shaded(&shape, mesh::Hardness::ByAngle(30.0)),
    )
}

/// Whether a buffer of `bytes` can be bound as storage on `device`.
fn fits_storage(device: &wgpu::Device, bytes: u64) -> bool {
    let limits = device.limits();
    bytes > 0 && bytes <= limits.max_storage_buffer_binding_size && bytes <= limits.max_buffer_size
}

/// One view's objects (decision 0316: placements kept per view): where
/// its part of the placements buffer starts and how many it has room
/// for, in objects, and what was last written there.
#[derive(Debug, Default)]
struct ViewDraws {
    start: usize,
    room: usize,
    /// Each object with its placement's offset in the buffer.
    draws: Vec<(MeshDraw, u32)>,
    /// Each object's box in the world, and its level among those it
    /// touches (`leads`): worked out again when a box changes.
    placed: Vec<Option<Placed>>,
    levels: Vec<u8>,
    bytes: Vec<u8>,
}

/// Every view's objects: each one's placement in one uniform buffer, read
/// at its own offset.
#[derive(Debug)]
struct Placements {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// How many objects fit.
    capacity: usize,
    views: BTreeMap<usize, ViewDraws>,
}

/// Everything needed to draw viewports on one GPU device.
#[derive(Debug)]
pub struct ViewportRenderer {
    pipelines: Arc<Pipelines>,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    picker: Picker,
    axes: Pieces,
    overlay: OverlayBuffers,
    /// Outline shells by mesh key (decision 0201). (Watched, like the
    /// meshes, the painted textures and the checker image: surfaces
    /// kept between frames are only put back while none of them has
    /// changed, decision 0316.)
    outlines: Watched<HashMap<u64, GpuOutline>>,
    /// The numbered checker image (decision 0107) and how it is read.
    grid_view: Watched<wgpu::TextureView>,
    /// The bytes the numbered checker image takes, with its smaller
    /// copies.
    grid_bytes: u64,
    grid_sampler: wgpu::Sampler,
    meshes: Watched<HashMap<u64, GpuMesh>>,
    /// The number the next new or changed mesh gets ([`GpuMesh::version`]).
    next_version: u64,
    placements: Option<Placements>,
    /// The painted textures (decision 0177).
    paint: Watched<crate::paint_textures::PaintTextures>,
    /// Bytes uploaded since the last frame, for its [`FrameStats`].
    uploaded: AtomicU64,
    /// What the last pick drew.
    last_pick: Mutex<FrameStats>,
}

impl ViewportRenderer {
    /// A renderer for what `support` says the GPU can do, with its own
    /// shaders and pipelines and the fixed geometry. Another renderer on
    /// the same device should share them instead ([`Self::sharing`]).
    pub fn new(device: &wgpu::Device, support: GpuSupport) -> Self {
        Self::sharing(device, Pipelines::new(device, support))
    }

    /// A renderer drawing with `pipelines`, made on the same device: it
    /// builds no shaders or pipelines of its own (every scene tab's views
    /// and the Material mode's previews share one set).
    pub fn sharing(device: &wgpu::Device, pipelines: Arc<Pipelines>) -> Self {
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame uniforms"),
            size: std::mem::size_of::<FrameUniforms>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame bind group"),
            layout: &pipelines.frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let grid_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("numbered checker sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            picker: Picker::new(device, &pipelines.frame_layout),
            pipelines,
            // Until an image is given: a black stand-in.
            grid_view: Watched::new(grid_texture(device, None, 1, &[0; 4])),
            grid_bytes: 4,
            grid_sampler,
            uniform_buffer,
            bind_group,
            axes: Pieces::new(device, "ground axes", &ground_axes(GRID_HALF_EXTENT), 2),
            overlay: OverlayBuffers::default(),
            outlines: Watched::default(),
            meshes: Watched::default(),
            next_version: 1,
            placements: None,
            paint: Watched::new(crate::paint_textures::PaintTextures::new(device, None)),
            uploaded: AtomicU64::new(0),
            last_pick: Mutex::new(FrameStats::default()),
        }
    }

    /// The shaders and pipelines it draws with, to share with another
    /// renderer on the same device ([`Self::sharing`]).
    pub fn pipelines(&self) -> Arc<Pipelines> {
        Arc::clone(&self.pipelines)
    }

    fn count_upload(&self, bytes: u64) {
        self.uploaded.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Uploads an object's mesh under `key`, replacing any mesh it had.
    /// It is drawn where [`Self::set_draws`] places it. A mesh the
    /// graphics card can't hold has a box drawn in its place
    /// ([`Self::stands_in`]).
    pub fn set_mesh(&mut self, device: &wgpu::Device, key: u64, geometry: &MeshGeometry) {
        if geometry.hot.is_empty() {
            if self.meshes.contains_key(&key) {
                self.meshes.change().remove(&key);
            }
            return;
        }
        let version = self.next_version;
        self.next_version += 1;
        let mesh = self.on_the_card(device, geometry, version).or_else(|| {
            // Too big for the card (or its memory is full): a box stands
            // where the shape is.
            let stand_in = stand_in(geometry.chunks().bounds());
            let mut mesh = self.on_the_card(device, &stand_in, version)?;
            mesh.stands_in = true;
            Some(mesh)
        });
        let meshes = self.meshes.change();
        match mesh {
            Some(mesh) => meshes.insert(key, mesh),
            // No room even for a box: nothing is drawn.
            None => meshes.remove(&key),
        };
    }

    /// `geometry` on the graphics card, if the card can have all of it.
    fn on_the_card(
        &self,
        device: &wgpu::Device,
        geometry: &MeshGeometry,
        version: u64,
    ) -> Option<GpuMesh> {
        // The hot stream is read as storage too, for the edges' strips
        // (decision 0221), when the GPU can bind it and the edges whole
        // and reads storage in vertex shaders.
        let hot: &[u8] = bytemuck::cast_slice(&geometry.hot);
        let cold: &[u8] = bytemuck::cast_slice(&geometry.cold);
        let edge_bytes = std::mem::size_of_val(geometry.edges.as_slice()) as u64;
        let triangle_bytes = std::mem::size_of_val(geometry.triangles.as_slice()) as u64;
        // Asked of all of them first, so that nothing is uploaded for a
        // shape whose last list doesn't fit.
        let sizes = [
            hot.len() as u64,
            cold.len() as u64,
            edge_bytes,
            triangle_bytes,
        ];
        if !sizes.iter().all(|bytes| upload::fits(device, *bytes)) {
            return None;
        }
        let wide = self.pipelines.vertex_storage()
            && fits_storage(device, hot.len() as u64)
            && fits_storage(device, edge_bytes);
        let storage = if wide {
            wgpu::BufferUsages::STORAGE
        } else {
            wgpu::BufferUsages::empty()
        };
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let hot = upload::buffer(
            device,
            "object vertices: places and shading",
            hot,
            usage | storage,
        )?;
        let cold = upload::buffer(
            device,
            "object vertices: materials, UVs and colours",
            cold,
            usage,
        )?;
        let edges = GpuIndices::with_usage(
            device,
            "object edges",
            &geometry.edges,
            wgpu::BufferUsages::INDEX | storage,
        );
        let triangles = GpuIndices::new(device, "object triangles", &geometry.triangles);
        // A list that isn't empty but isn't there didn't fit either.
        if (edges.is_none() && edge_bytes > 0) || (triangles.is_none() && triangle_bytes > 0) {
            return None;
        }
        let wide_edges = edges.as_ref().filter(|_| wide).map(|edges| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mesh edges"),
                layout: &self.pipelines.edge_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: hot.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: edges.buffer.as_entire_binding(),
                    },
                ],
            })
        });
        self.count_upload(sizes.iter().sum());
        Some(GpuMesh {
            hot,
            cold,
            vertex_count: u32::try_from(geometry.hot.len()).unwrap_or(u32::MAX),
            edge_length: geometry.edge_length,
            triangles,
            slot_ranges: geometry.slot_ranges.clone(),
            edges,
            wide_edges,
            bounds: geometry.chunks().bounds(),
            highest_layer: geometry.highest_layer(),
            chunks: geometry.chunks().list().to_vec(),
            version,
            simplified: None,
            stands_in: false,
        })
    }

    /// Whether the mesh under `key` was too big for the graphics card, so
    /// that something else is drawn in its place: a box round it, and its
    /// simplified copy once it has one.
    pub fn stands_in(&self, key: u64) -> bool {
        self.meshes.get(&key).is_some_and(|mesh| mesh.stands_in)
    }

    /// Which shape the mesh under `key` is now: another number after
    /// every upload and every change to its vertices. Ask before making
    /// its simplified copy, and hand the number in with the copy
    /// ([`Self::set_simplified`]). `None` without a mesh there.
    pub fn mesh_version(&self, key: u64) -> Option<u64> {
        self.meshes.get(&key).map(|mesh| mesh.version)
    }

    /// Gives the mesh under `key` its simplified copy for drawing it
    /// from afar (decision 0316), made from the shape it was at
    /// `version` ([`Self::mesh_version`]); `geometry` is that shape's,
    /// as uploaded: each of the copy's vertices is one of its vertices,
    /// and takes its shading direction, material, UV and colour from it
    /// here. If the mesh has changed since, the copy is stale: it is
    /// refused, and `false` returned.
    pub fn set_simplified(
        &mut self,
        device: &wgpu::Device,
        key: u64,
        version: u64,
        geometry: &MeshGeometry,
        copy: &Simplified,
    ) -> bool {
        let same = |mesh: &GpuMesh| {
            mesh.version == version
                && (mesh.stands_in || mesh.vertex_count as usize == geometry.hot.len())
        };
        if !self.meshes.get(&key).is_some_and(same) || copy.triangles.is_empty() {
            return false;
        }
        let Some((hot, cold)) = copy.vertices(geometry) else {
            return false;
        };
        let hot_count = hot.len();
        let buffer = |label, contents: &[u8]| {
            upload::buffer(device, label, contents, wgpu::BufferUsages::VERTEX)
        };
        // A card with no room for it goes on drawing the full shape: the
        // copy counts as taken, so that it isn't made again and again.
        let (Some(triangles), Some(hot), Some(cold)) = (
            GpuIndices::new(device, "simplified triangles", &copy.triangles),
            buffer(
                "simplified vertices: places and shading",
                bytemuck::cast_slice(&hot),
            ),
            buffer(
                "simplified vertices: materials, UVs and colours",
                bytemuck::cast_slice(&cold),
            ),
        ) else {
            return true;
        };
        let simplified = GpuSimplified {
            hot,
            cold,
            triangles,
            slot_ranges: copy.slot_ranges.clone(),
            bounds: copy.chunks().bounds(),
            chunks: copy.chunks().list().to_vec(),
            cell: copy.cell,
        };
        // In place of a shape the card can't hold: the copy shows it
        // better than a box.
        if self.stands_in(key) {
            self.count_upload(simplified.bytes());
            let mesh = GpuMesh {
                hot: simplified.hot,
                cold: simplified.cold,
                vertex_count: u32::try_from(hot_count).unwrap_or(u32::MAX),
                triangles: Some(simplified.triangles),
                slot_ranges: simplified.slot_ranges,
                edges: None,
                wide_edges: None,
                bounds: simplified.bounds,
                chunks: simplified.chunks,
                edge_length: geometry.edge_length,
                highest_layer: geometry.highest_layer(),
                version,
                simplified: None,
                stands_in: true,
            };
            self.meshes.change().insert(key, mesh);
            return true;
        }
        self.count_upload(simplified.bytes());
        // Whether a frame draws the copy or the full shape is part of
        // what its kept surfaces were drawn from, so a first copy
        // arriving needn't count as a change; another copy in its place
        // does.
        let replaces = self
            .meshes
            .get(&key)
            .is_some_and(|m| m.simplified.is_some());
        let meshes = if replaces {
            self.meshes.change()
        } else {
            self.meshes.change_unseen()
        };
        if let Some(mesh) = meshes.get_mut(&key) {
            mesh.simplified = Some(simplified);
        }
        true
    }

    /// Whether the mesh under `key` has a simplified copy.
    pub fn has_simplified(&self, key: u64) -> bool {
        self.meshes
            .get(&key)
            .is_some_and(|m| m.simplified.is_some())
    }

    /// The bytes the simplified copies take on the graphics card.
    pub fn simplified_bytes(&self) -> u64 {
        let copies = self.meshes.values().filter_map(|m| m.simplified.as_ref());
        copies.map(GpuSimplified::bytes).sum()
    }

    /// Uploads only the ranges of an object's vertices in `update`, after
    /// [`MeshGeometry::moved`] (the hot stream) or
    /// [`MeshGeometry::shade_points`] (the cold one), and takes over the
    /// boxes of its chunks, which follow moved points. Does nothing if
    /// the mesh under `key` has a different number of vertices (upload
    /// it whole instead).
    pub fn update_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        geometry: &MeshGeometry,
        update: &VertexUpdate,
    ) {
        if !update.hot.is_empty() && self.stands_in(key) {
            // The box follows the shape it stands for.
            self.set_mesh(device, key, geometry);
            return;
        }
        let same_size =
            |mesh: &GpuMesh| mesh.vertex_count as usize == geometry.hot.len() && !mesh.stands_in;
        if update.is_empty() || !self.meshes.get(&key).is_some_and(same_size) {
            return;
        }
        let version = self.next_version;
        self.next_version += 1;
        let Some(mesh) = self.meshes.change().get_mut(&key) else {
            return;
        };
        // Another shape now: a simplified copy of the one it was is
        // stale, and goes at once (decision 0316). The full shape is
        // drawn until a new one is made.
        mesh.version = version;
        mesh.simplified = None;
        // Moved points move the boxes what is in view is found by.
        if !update.hot.is_empty() {
            mesh.take_boxes(geometry);
        }
        let mut upload = RangeUpload::default();
        upload.add(&mesh.hot, &geometry.hot, &update.hot);
        upload.add(&mesh.cold, &geometry.cold, &update.cold);
        let written = upload.send(device, queue);
        self.count_upload(written);
    }

    /// Takes over the boxes of the chunks of the mesh under `key` from
    /// `geometry`, which it was uploaded from: after
    /// [`MeshGeometry::settle_boxes`] fitted them again. Nothing is
    /// uploaded: the boxes are only used to find what is in view.
    pub fn update_boxes(&mut self, key: u64, geometry: &MeshGeometry) {
        // Unseen: a tighter box leaves out more of what is out of view,
        // and changes no pixel.
        if let Some(mesh) = self.meshes.change_unseen().get_mut(&key)
            && mesh.vertex_count as usize == geometry.hot.len()
            && !mesh.stands_in
        {
            mesh.take_boxes(geometry);
        }
    }

    /// Uploads the outline shell of the mesh under `key` (decision 0201),
    /// replacing any it had: draws of that mesh with an outline use it.
    /// An empty shell removes it, and so does one the graphics card can't
    /// hold: the shape is then drawn without its outline, and `false`
    /// returned.
    pub fn set_outline(
        &mut self,
        device: &wgpu::Device,
        key: u64,
        shell: &OutlineGeometry,
    ) -> bool {
        let vertices: &[u8] = bytemuck::cast_slice(&shell.vertices);
        let (Some(triangles), Some(vertices)) = (
            GpuIndices::new(device, "outline triangles", &shell.triangles),
            upload::buffer(
                device,
                "outline vertices",
                vertices,
                wgpu::BufferUsages::VERTEX,
            ),
        ) else {
            self.remove_outline(key);
            return shell.triangles.is_empty();
        };
        self.count_upload(vertices.size() + triangles.buffer.size());
        self.outlines.change().insert(
            key,
            GpuOutline {
                vertices,
                triangles,
            },
        );
        true
    }

    /// Forgets the outline shell under `key`.
    pub fn remove_outline(&mut self, key: u64) {
        if self.outlines.contains_key(&key) {
            self.outlines.change().remove(&key);
        }
    }

    /// The keys of the outline shells held, in order.
    pub fn outline_keys(&self) -> Vec<u64> {
        let mut keys: Vec<u64> = self.outlines.keys().copied().collect();
        keys.sort_unstable();
        keys
    }

    /// Forgets every object mesh except those under `keys`.
    pub fn keep_meshes(&mut self, keys: &[u64]) {
        // Called every time the scene is uploaded, mostly with nothing
        // to forget: only a mesh that goes counts as a change.
        if self.outlines.keys().any(|key| !keys.contains(key)) {
            self.outlines.change().retain(|key, _| keys.contains(key));
        }
        if self.meshes.keys().any(|key| !keys.contains(key)) {
            self.meshes.change().retain(|key, _| keys.contains(key));
        }
    }

    /// How many object meshes are on the GPU.
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    /// The memory held for the scene drawn (decision 0267): the objects'
    /// meshes and outline shells, their placements, the painted textures
    /// and the numbered checker image. Not the shaders and pipelines,
    /// which are small, kept and shared.
    pub fn scene_memory(&self) -> HeldMemory {
        let mut gpu: u64 = 0;
        for mesh in self.meshes.values() {
            gpu += mesh.hot.size() + mesh.cold.size();
            gpu += mesh.triangles.as_ref().map_or(0, |t| t.buffer.size());
            gpu += mesh.edges.as_ref().map_or(0, |e| e.buffer.size());
            gpu += mesh.simplified.as_ref().map_or(0, GpuSimplified::bytes);
        }
        for outline in self.outlines.values() {
            gpu += outline.vertices.size() + outline.triangles.buffer.size();
        }
        gpu += self.placements.as_ref().map_or(0, |p| p.buffer.size());
        gpu += self.grid_bytes;
        let cpu = self.placements.as_ref().map_or(0, |p| {
            p.views
                .values()
                .map(|v| v.bytes.capacity() as u64)
                .sum::<u64>()
        });
        HeldMemory { gpu, cpu } + self.paint.memory()
    }

    /// Lets go of everything held for the scene drawn (decision 0267, a
    /// tab put to sleep): the objects' meshes and outline shells, their
    /// placements, the overlay, the painted textures and the numbered
    /// checker image. The shaders and pipelines stay, so drawing again
    /// only needs the scene uploaded again.
    pub fn forget_scene(&mut self, device: &wgpu::Device) {
        self.meshes.change().clear();
        self.outlines.change().clear();
        self.placements = None;
        self.overlay = OverlayBuffers::default();
        *self.paint.change() = crate::paint_textures::PaintTextures::new(device, None);
        *self.grid_view.change() = grid_texture(device, None, 1, &[0; 4]);
        self.grid_bytes = 4;
    }

    /// The bind group of the objects' placements in `buffer`, with the
    /// numbered checker image.
    fn placements_bind_group(
        &self,
        device: &wgpu::Device,
        buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        object_bind_group(
            device,
            &self.pipelines.object_layout,
            buffer,
            [&self.grid_view; 3],
            &self.grid_sampler,
            self.pipelines.matcaps.view(),
        )
    }

    /// The numbered checker image (decision 0107): `size` pixels square,
    /// four bytes a pixel (sRGB), its first row the top of the texture
    /// square. Smaller copies for far away are made from it.
    pub fn set_grid_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: u32,
        rgba: &[u8],
    ) {
        if size == 0 || rgba.len() != (size as usize).pow(2) * 4 {
            return;
        }
        *self.grid_view.change() = grid_texture(device, Some(queue), size, rgba);
        // The smaller copies add about a third.
        self.grid_bytes = rgba.len() as u64 * 4 / 3;
        self.count_upload(self.grid_bytes);
        if let Some(placements) = &self.placements {
            let bind_group = self.placements_bind_group(device, &placements.buffer);
            if let Some(placements) = &mut self.placements {
                placements.bind_group = bind_group;
            }
        }
    }

    /// Which object meshes view `view` draws from now on, where, and how
    /// ([`FrameSetup::view`]). Each view keeps its own, so the views of a
    /// tab never overwrite each other's; what is the same as last time
    /// isn't uploaded again.
    pub fn set_draws(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: usize,
        draws: &[MeshDraw],
    ) {
        // The matcaps' pictures are drawn when the first is shown.
        if draws
            .iter()
            .any(|draw| matches!(draw.surface, crate::SurfaceDraw::Matcap { .. }))
        {
            self.count_upload(self.pipelines.matcaps.send(queue));
        }
        let stride = self.pipelines.object_stride as usize;
        // What the card's largest buffer has room for: a hundred thousand
        // objects and more, on any card.
        let room = objects_a_view(device, self.pipelines.object_stride);
        let draws = &draws[..draws.len().min(room)];
        // Shapes that touch are drawn a hair apart, so that where their
        // faces lie in one plane the same one always shows.
        let placed: Vec<Option<Placed>> = draws
            .iter()
            .map(|draw| {
                let mesh = self.meshes.get(&draw.key).filter(|_| draw.faces)?;
                Some(
                    Placed::new(&draw.model, mesh.bounds, draw.selected)?
                        .with_layers(mesh.highest_layer),
                )
            })
            .collect();
        let before = self.placements.as_ref().and_then(|p| p.views.get(&view));
        let levels = match before.filter(|v| v.placed == placed) {
            Some(before) => before.levels.clone(),
            None => crate::leads::levels(&placed),
        };
        let mut bytes = vec![0u8; stride * draws.len()];
        for (i, draw) in draws.iter().enumerate() {
            let edge_length = self.meshes.get(&draw.key).map_or(0.0, |m| m.edge_length);
            let level = levels.get(i).copied().unwrap_or(0);
            let uniforms = ObjectUniforms::new(draw, edge_length).at_level(level);
            let raw = bytemuck::bytes_of(&uniforms);
            bytes[i * stride..i * stride + raw.len()].copy_from_slice(raw);
        }
        let needed = draws.len().max(1);
        let fits = self
            .placements
            .as_ref()
            .and_then(|p| p.views.get(&view))
            .is_some_and(|v| v.room >= needed);
        if !fits {
            self.lay_out_placements(device, view, needed);
        }
        let Some(placements) = self.placements.as_mut() else {
            return;
        };
        let rewrite_all = !fits;
        let mut written = 0;
        if let Some(mine) = placements.views.get_mut(&view) {
            let start = mine.start;
            mine.draws = draws
                .iter()
                .enumerate()
                .map(|(i, draw)| (*draw, ((start + i) * stride) as u32))
                .collect();
            if mine.bytes != bytes && !bytes.is_empty() && !rewrite_all {
                queue.write_buffer(&placements.buffer, (start * stride) as u64, &bytes);
                written += bytes.len() as u64;
            }
            mine.placed = placed;
            mine.levels = levels;
            mine.bytes = bytes;
        }
        if rewrite_all {
            for other in placements.views.values() {
                if !other.bytes.is_empty() {
                    queue.write_buffer(
                        &placements.buffer,
                        (other.start * stride) as u64,
                        &other.bytes,
                    );
                    written += other.bytes.len() as u64;
                }
            }
        }
        self.count_upload(written);
    }

    /// Gives `view` room for `needed` objects: every view's part of the
    /// placements buffer is laid out again, and the buffer made bigger if
    /// they no longer fit. Each view's offsets are worked out again; the
    /// caller writes every view's placements.
    fn lay_out_placements(&mut self, device: &wgpu::Device, view: usize, needed: usize) {
        let stride = self.pipelines.object_stride as usize;
        let mut views = self
            .placements
            .take()
            .map(|p| (p.views, Some((p.buffer, p.bind_group, p.capacity))))
            .unwrap_or_default();
        views.0.entry(view).or_default().room = needed.next_power_of_two();
        let mut start = 0;
        for draws in views.0.values_mut() {
            draws.start = start;
            draws.room = draws.room.max(1);
            for (i, (_, offset)) in draws.draws.iter_mut().enumerate() {
                *offset = ((start + i) * stride) as u32;
            }
            start += draws.room;
        }
        let (buffer, bind_group, capacity) = match views.1 {
            Some((buffer, group, capacity)) if capacity >= start => (buffer, group, capacity),
            _ => {
                let capacity = start.next_power_of_two();
                let size = self.pipelines.object_stride * capacity as u64;
                let made = upload::quietly(device, || {
                    upload::fits(device, size).then(|| {
                        device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("object placements"),
                            size,
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        })
                    })
                });
                // No room: nothing is placed, and nothing drawn, until a
                // smaller scene is.
                let Some(buffer) = made.flatten() else {
                    return;
                };
                let group = self.placements_bind_group(device, &buffer);
                self.placements = Some(Placements {
                    buffer,
                    bind_group: group,
                    capacity,
                    views: views.0,
                });
                self.bind_paint(device, true);
                return;
            }
        };
        self.placements = Some(Placements {
            buffer,
            bind_group,
            capacity,
            views: views.0,
        });
    }

    /// Sets painted texture `key` (decision 0177) to `rgba`: `size`
    /// pixels square, four bytes a pixel (sRGB), its first row the top of
    /// the texture square. Draws whose surface is
    /// [`crate::SurfaceDraw::Painted`] name it by `key` (not 0).
    pub fn set_paint_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        size: u32,
        rgba: &[u8],
    ) {
        self.set_paint_map(device, queue, key, PaintMap::Colour, size, rgba);
    }

    /// Sets map `map` of painted texture `key` (decision 0207) to `rgba`,
    /// as [`Self::set_paint_texture`] does the colour: the surface map
    /// holds roughness in red and metal in green (linear, alpha 255 where
    /// painted), the glow map the light given off (sRGB).
    pub fn set_paint_map(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        map: PaintMap,
        size: u32,
        rgba: &[u8],
    ) {
        self.paint.change().set(device, queue, key, map, size, rgba);
        self.count_upload(rgba.len() as u64);
        self.bind_paint(device, false);
    }

    /// Replaces an area of map `map` of painted texture `key`, as
    /// [`Self::update_paint_texture`] does the colour.
    #[allow(clippy::too_many_arguments)]
    pub fn update_paint_map(
        &mut self,
        queue: &wgpu::Queue,
        key: u64,
        map: PaintMap,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.paint
            .change()
            .update(queue, key, map, x, y, width, height, rgba);
        self.count_upload(rgba.len() as u64);
    }

    /// Forgets map `map` of painted texture `key` (the surface or glow;
    /// the colour forgets them all).
    pub fn remove_paint_map(&mut self, device: &wgpu::Device, key: u64, map: PaintMap) {
        self.paint.change().remove(key, map);
        self.bind_paint(device, false);
    }

    /// The painted textures uploaded holding map `map`, by key.
    pub fn paint_map_keys(&self, map: PaintMap) -> Vec<u64> {
        self.paint.keys(map)
    }

    /// Replaces an area of painted texture `key`: from column `x`, row
    /// `y`, `width` × `height` pixels of `rgba`. Ignored if it doesn't
    /// fit.
    #[allow(clippy::too_many_arguments)]
    pub fn update_paint_texture(
        &mut self,
        queue: &wgpu::Queue,
        key: u64,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.update_paint_map(queue, key, PaintMap::Colour, x, y, width, height, rgba);
    }

    /// Forgets painted texture `key`, with its other maps.
    pub fn remove_paint_texture(&mut self, key: u64) {
        self.paint.change().remove(key, PaintMap::Colour);
    }

    /// The painted textures uploaded, by key.
    pub fn paint_texture_keys(&self) -> Vec<u64> {
        self.paint.keys(PaintMap::Colour)
    }

    /// Makes the painted textures' bind groups with the placements
    /// buffer (all of them again with `again`).
    fn bind_paint(&mut self, device: &wgpu::Device, again: bool) {
        let Some(placements) = &self.placements else {
            return;
        };
        let (layout, sampler, buffer, matcaps) = (
            &self.pipelines.object_layout,
            &self.grid_sampler,
            &placements.buffer,
            self.pipelines.matcaps.view(),
        );
        // Unseen: the same textures, bound again.
        self.paint.change_unseen().bind(again, |views| {
            object_bind_group(device, layout, buffer, views, sampler, matcaps)
        });
    }

    /// Replaces the overlay drawn over the shape (the Points, Edges and
    /// Polygons modes' points, lines and tints). An empty overlay draws
    /// nothing. One too big for a single buffer is held in several.
    pub fn set_overlay(&mut self, device: &wgpu::Device, overlay: &Overlay) {
        let (dots, lines): (Vec<Sprite>, Vec<Sprite>) = overlay
            .sprites
            .iter()
            .partition(|sprite| sprite.a == sprite.b);
        self.overlay = OverlayBuffers {
            tints: Pieces::new(device, "overlay tints", &overlay.tints, 3),
            lines: Pieces::new(device, "overlay lines", &lines, 1),
            dots: Pieces::new(device, "overlay dots", &dots, 1),
            on_top: Pieces::new(device, "overlay on top", &overlay.on_top, 1),
            rims: overlay
                .sprites
                .iter()
                .chain(&overlay.on_top)
                .any(|sprite| sprite.rim > 0.0),
        };
        self.count_upload(self.overlay.bytes());
    }

    /// Whether the graphics card had no room for all of the overlay, so
    /// that some of what is selected or marked isn't shown.
    pub fn overlay_cut_short(&self) -> bool {
        self.overlay.cut_short()
    }

    /// Asks what is under a pixel, without waiting: the answer arrives
    /// through [`Self::poll_pick`] on a later frame. Returns `false` (and
    /// does nothing) while an earlier question is still waiting, or for a
    /// request that makes no sense. The faces of the objects placed for
    /// the request's view are looked at ([`PickRequest::view`]), always
    /// in full, never a simplified copy, and of those only the objects
    /// (and chunks of heavy ones) that the pixel's line of sight crosses
    /// are drawn (decision 0316).
    pub fn request_pick(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        request: PickRequest,
    ) -> bool {
        let view = request.view;
        let placed = self
            .placements
            .as_ref()
            .and_then(|p| Some((&p.bind_group, p.views.get(&view)?)));
        let (meshes, pipeline): (&HashMap<u64, GpuMesh>, _) = (&self.meshes, self.pipelines.pick());
        // What the one pixel shows: everything else is left out.
        let volume = pick_matrix(&request).map(Volume::of_pixel);
        let stats = &self.last_pick;
        let draw = |pass: &mut wgpu::RenderPass<'_>| {
            if let (Some((group, view)), Some(volume)) = (placed, volume) {
                let in_view: Vec<InView> = view
                    .draws
                    .iter()
                    .map(|(draw, _)| InView {
                        faces: meshes
                            .get(&draw.key)
                            .filter(|mesh| draw.faces && mesh.triangles.is_some())
                            .map_or(Runs::None, |mesh| {
                                let (model, chunks) = (&draw.model, &mesh.chunks);
                                let (part, reach) = (Part::Triangles, Reach::default());
                                crate::cull::runs(&volume, model, mesh.bounds, chunks, part, reach)
                                    .0
                            }),
                        ..InView::default()
                    })
                    .collect();
                pass.set_pipeline(pipeline);
                let mut drawn = FrameStats::default();
                draw_mesh_parts(
                    meshes,
                    &view.draws,
                    &in_view,
                    group,
                    None,
                    pass,
                    MeshPart::FacePlaces,
                    &mut drawn,
                );
                if let Ok(mut stats) = stats.lock() {
                    *stats = drawn;
                }
            }
        };
        self.picker.request(device, queue, &draw, request)
    }

    /// What the last [`Self::request_pick`] drew: its draws, vertices and
    /// triangles (the other counts stay 0).
    pub fn last_pick_stats(&self) -> FrameStats {
        self.last_pick
            .lock()
            .map(|stats| *stats)
            .unwrap_or_default()
    }

    /// The answer to the last [`Self::request_pick`], if the GPU has
    /// finished. Never waits.
    pub fn poll_pick(&mut self, device: &wgpu::Device) -> Option<PickResult> {
        self.picker.poll(device, false)
    }

    /// Whether a pick question is still waiting for its answer.
    pub fn is_picking(&self) -> bool {
        self.picker.is_busy()
    }

    /// Asks what is under a pixel and waits for the answer. For tests and
    /// tools; the interface uses [`Self::request_pick`] so it never waits.
    pub fn pick_now(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        request: PickRequest,
    ) -> Option<PickResult> {
        // Finish any question already in flight first.
        let _ = self.picker.poll(device, true);
        if !self.request_pick(device, queue, request) {
            return None;
        }
        self.picker.poll(device, true)
    }

    /// The most samples a pixel it draws with on this GPU (4, or 1).
    pub fn sample_count(&self) -> u32 {
        self.pipelines.sample_count()
    }

    /// The samples a pixel an image gets when `wanted` are asked for: as
    /// many as this GPU draws with, or 1.
    pub fn samples(&self, wanted: u32) -> u32 {
        self.pipelines.samples(wanted)
    }

    /// Creates images to draw a viewport of `size` pixels into, with as
    /// many samples a pixel as this GPU draws with. Sizes are clamped to
    /// at least 1×1 and at most the GPU's largest image.
    pub fn create_target(&self, device: &wgpu::Device, size: [u32; 2]) -> ViewportTarget {
        self.create_target_with(device, size, self.sample_count())
    }

    /// The same with `samples` samples a pixel: 1 for no smoothing by
    /// samples; more get as many as this GPU draws with. Images of either
    /// kind can be drawn into by the same renderer, in any order.
    pub fn create_target_with(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        samples: u32,
    ) -> ViewportTarget {
        let max = device.limits().max_texture_dimension_2d.max(1);
        let size = [size[0].clamp(1, max), size[1].clamp(1, max)];
        let samples = self.pipelines.samples(samples);
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = |label, format, usage, samples, view_formats: &[wgpu::TextureFormat]| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        // The image the lines are drawn over takes copies, so that
        // surfaces kept between frames can be put back into it (decision
        // 0316): the multisampled one when smoothing, else the finished
        // one.
        let (plain_copies, smoothed_copies) = if samples > 1 {
            (wgpu::TextureUsages::empty(), wgpu::TextureUsages::COPY_DST)
        } else {
            (wgpu::TextureUsages::COPY_DST, wgpu::TextureUsages::empty())
        };
        let resolved = texture(
            "viewport colour",
            COLOR_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | plain_copies,
            1,
            &[DISPLAY_FORMAT],
        );
        let msaa = (samples > 1).then(|| {
            texture(
                "viewport colour (multisampled)",
                COLOR_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT | smoothed_copies,
                samples,
                &[],
            )
        });
        let msaa_view = msaa
            .as_ref()
            .map(|msaa| msaa.create_view(&wgpu::TextureViewDescriptor::default()));
        // Read by soft corners (decision 0316).
        let depth_view = texture(
            "viewport depth",
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            samples,
            &[],
        )
        .create_view(&wgpu::TextureViewDescriptor::default());
        let resolved_view = resolved.create_view(&wgpu::TextureViewDescriptor::default());
        let facing_view = texture(
            "viewport facing",
            FACING_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            1,
            &[],
        )
        .create_view(&wgpu::TextureViewDescriptor::default());
        let facing_msaa_view = (samples > 1).then(|| {
            texture(
                "viewport facing (multisampled)",
                FACING_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
                samples,
                &[],
            )
            .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let screen_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen effects bind group"),
            layout: &self.pipelines.screen_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&facing_view),
            }],
        });
        let display_view = resolved.create_view(&wgpu::TextureViewDescriptor {
            label: Some("viewport display view"),
            format: Some(DISPLAY_FORMAT),
            ..Default::default()
        });
        ViewportTarget {
            size,
            samples,
            msaa,
            msaa_view,
            resolved,
            resolved_view,
            display_view,
            depth_view,
            facing_msaa_view,
            facing_view,
            screen_bind_group,
            kept: Mutex::new(KeptSurfaces::default()),
            small: Mutex::new(SmallImages::default()),
        }
    }

    /// Starts finding out whether surfaces of views with `samples` samples
    /// a pixel can be kept between frames on this GPU (decision 0316), if
    /// that isn't known yet, without waiting: a tiny trial copy is sent to
    /// the GPU, and frames are drawn whole until it is back and right.
    /// Drawing a heavy view does this by itself; asking early has the
    /// answer ready.
    pub fn try_keeping_surfaces(&self, device: &wgpu::Device, queue: &wgpu::Queue, samples: u32) {
        let samples = self.pipelines.samples(samples);
        self.pipelines.keeps_surfaces(device, queue, samples, false);
    }

    /// Whether surfaces of views with `samples` samples a pixel can be
    /// kept between frames on this GPU (decision 0316), finding out first
    /// if it isn't known yet: a tiny trial copy is sent to the GPU and
    /// waited for. For tests and tools; drawing never waits (it draws
    /// whole frames until the trial is back).
    pub fn keeps_surfaces_now(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        samples: u32,
    ) -> bool {
        let samples = self.pipelines.samples(samples);
        self.pipelines.keeps_surfaces(device, queue, samples, true)
    }

    /// Draws one frame of view `setup.view` into `target` and submits it
    /// to the GPU, stage by stage ([`crate::FrameSetup`]). Returns what it
    /// cost.
    ///
    /// A heavy view at rest keeps its surfaces (decision 0316): when
    /// everything they are drawn from is as it was for the frame before,
    /// they are put back from the copy kept in `target` and only what
    /// lies over them is drawn ([`FrameStats::surfaces_put_back`]).
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &ViewportTarget,
        setup: &FrameSetup,
    ) -> FrameStats {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("viewport frame"),
        });
        let placements = self.placements.as_ref();
        let view = placements.and_then(|p| p.views.get(&setup.view));
        let draws = view.map_or(&[][..], |v| v.draws.as_slice());
        let levels = view.map_or(&[][..], |v| v.levels.as_slice());
        // With nothing selected there is no outline to look for.
        let mut setup = *setup;
        if !draws.iter().any(|(draw, _)| draw.selected && draw.faces) {
            setup.selection_outline.1 = 0.0;
        }
        let setup = &setup;
        let uniforms = FrameUniforms::for_setup(setup, target.size, target.samples)
            .with_flat_far(setup, self.flat_far(setup, draws));
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        // Only what the view shows is drawn (decision 0316): each
        // object's box, and each chunk's of a heavy mesh, is tested
        // against it first. A heavy mesh seen from afar is drawn from
        // its simplified copy.
        let volume = setup
            .cull
            .then(|| Volume::of_view(setup.frame.view_projection, target.size));
        let mut left_out = LeftOut::default();
        let in_view: Vec<InView> = draws
            .iter()
            .map(|(draw, _)| {
                self.meshes
                    .get(&draw.key)
                    .map_or_else(InView::default, |mesh| {
                        let has_shell = self.outlines.contains_key(&draw.key);
                        let (volume, size) = (volume.as_ref(), target.size);
                        crate::cull::in_view(
                            volume,
                            setup,
                            size,
                            draw,
                            mesh,
                            has_shell,
                            &mut left_out,
                        )
                    })
            })
            .collect();
        // Whether the view's surfaces are heavy enough to keep between
        // frames, and the GPU copies images faithfully.
        let placed: u64 = draws
            .iter()
            .filter(|(draw, _)| setup.show_faces && draw.faces)
            .filter_map(|(draw, _)| self.meshes.get(&draw.key)?.triangles.as_ref())
            .map(|triangles| u64::from(triangles.count / 3))
            .sum();
        let may_keep = setup.keep_surfaces
            && placed >= setup.keep_from_triangles
            && self
                .pipelines
                .keeps_surfaces(device, queue, target.samples, false);
        let print = may_keep.then(|| {
            let parts = draws.iter().zip(&in_view);
            SurfacePrint::of(
                setup,
                uniforms,
                [
                    self.meshes.changes(),
                    self.outlines.changes(),
                    self.paint.changes(),
                    self.grid_view.changes(),
                ],
                parts
                    .enumerate()
                    .map(|(i, ((draw, _), seen))| {
                        SurfacePart::of(draw, seen.simplified)
                            .at_level(levels.get(i).copied().unwrap_or(0))
                    })
                    .collect(),
            )
        });
        let effects = self.effects_area(setup, target.size, volume.as_ref(), draws, &in_view);
        let mut frame = Frame {
            setup,
            pipelines: self.pipelines.set(device, target.samples),
            frame_group: &self.bind_group,
            meshes: &self.meshes,
            outlines: &self.outlines,
            draws,
            in_view: &in_view,
            effects,
            fringe: crate::frame::strip_fringe(setup.frame.look.finish, target.samples),
            placements: placements.map(|p| &p.bind_group),
            paint: &self.paint,
            axes: &self.axes,
            overlay: &self.overlay,
            target,
            plan: SurfacePlan::Draw,
            kept: None,
            soft: None,
            glow: None,
        };
        // The depth the frame's lines are hidden behind.
        let needs = if frame.facts().lines_on_surfaces() {
            DepthKept::BehindLines
        } else {
            DepthKept::Own
        };
        // A poisoned lock (a panic while drawing) keeps nothing.
        let mut kept = target.kept.lock().ok();
        if let Some(kept) = kept.as_deref_mut() {
            frame.plan = kept.plan(print, needs);
            if frame.plan.uses_kept() {
                let samples = target.samples;
                frame.kept = Some(
                    kept.image
                        .get_or_insert_with(|| KeptImage::new(device, target.size, samples)),
                );
            }
        }
        // Soft corners' and glow's small images, made when first shown and
        // let go of when no longer (a frame that puts kept surfaces back
        // needs neither, and leaves them).
        let mut small = target.small.lock().ok();
        if let Some(small) = small.as_deref_mut()
            && !frame.plan.puts_back()
        {
            let facts = frame.facts();
            if !facts.draws_soft_corners() {
                small.soft = None;
            } else if small.soft.is_none() {
                small.soft = Some(SoftImages::new(
                    device,
                    &self.pipelines,
                    target.size,
                    target.samples,
                    &target.facing_view,
                    &target.depth_view,
                ));
            }
            if !facts.draws_glow() {
                small.glow = None;
            } else if small.glow.is_none() {
                small.glow = Some(GlowImages::new(device, &self.pipelines, target.size));
            }
            frame.soft = small.soft.as_ref();
            frame.glow = small.glow.as_ref();
        }
        let mut stats = crate::stages::record_frame(&frame, &mut encoder);
        queue.submit([encoder.finish()]);
        stats.surfaces_put_back = frame.plan.puts_back();
        stats.surfaces_kept = frame.plan == SurfacePlan::DrawAndKeep;
        stats.simplified_objects = in_view
            .iter()
            .filter(|seen| seen.simplified && !seen.faces.is_none())
            .count() as u32;
        stats.culled_objects = left_out.objects;
        stats.culled_chunks = left_out.chunks;
        stats.culled_triangles = left_out.triangles;
        stats.uploaded_bytes =
            std::mem::size_of::<FrameUniforms>() as u64 + self.uploaded.swap(0, Ordering::Relaxed);
        stats
    }

    /// Where a flat view's depth ends: past everything placed for it
    /// ([`crate::frame::flat_far`]).
    fn flat_far(&self, setup: &FrameSetup, draws: &[(MeshDraw, u32)]) -> f32 {
        if setup.frame.flat_height.is_none() {
            return 1.0;
        }
        let corners = draws.iter().flat_map(|(draw, _)| {
            // One without a mesh isn't drawn; one without a box could be
            // anywhere. (An outline's shell is well within what is drawn
            // beyond them.)
            let mesh = self.meshes.get(&draw.key);
            mesh.into_iter()
                .flat_map(|mesh| mesh.bounds.map_or([glam::Vec3::NAN; 8], |b| b.corners()))
                .map(|corner| draw.model.transform_point3(corner))
        });
        crate::frame::flat_far(&setup.frame, corners)
    }

    /// The part of an image of `size` pixels that the screen effects can
    /// change anything in: round the boxes of the surfaces in view, as
    /// far out as the selection's outline and its rim reach. Without cavity or soft
    /// corners only the selected ones count. The whole image without a `volume` to
    /// test against ([`FrameSetup::cull`] off).
    fn effects_area(
        &self,
        setup: &FrameSetup,
        size: [u32; 2],
        volume: Option<&Volume>,
        draws: &[(MeshDraw, u32)],
        in_view: &[InView],
    ) -> Area {
        let Some(volume) = volume else {
            return Area::whole(size);
        };
        // Two pixels more: a pixel the surface's edge runs through, and
        // the one that rounding may put it in.
        let reach = (setup.selection_width() + setup.rims.sane().outline).ceil() + 2.0;
        let areas = draws
            .iter()
            .zip(in_view)
            .filter(|((draw, _), seen)| {
                let all = setup.show_cavity || setup.soft_corners;
                !seen.faces.is_none() && (all || draw.selected)
            })
            .filter_map(|((draw, _), _)| Some((draw, self.meshes.get(&draw.key)?)))
            .map(|(draw, mesh)| volume.covers(&draw.model, mesh.bounds, size, reach));
        areas.reduce(Area::with).unwrap_or(Area {
            low: [0; 2],
            high: [0; 2],
        })
    }
}

/// A bind group of the objects' placements in `buffer` with the textures
/// `views` (the colour or numbered checker, the surface and the glow),
/// read through `sampler`, and the `matcaps`' pictures.
fn object_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    views: [&wgpu::TextureView; 3],
    sampler: &wgpu::Sampler,
    matcaps: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let [view, surface, glow] = views;
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("object placements"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ObjectUniforms>() as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(surface),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(glow),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(matcaps),
            },
        ],
    })
}

/// A texture of `size` square holding `rgba` (sRGB), with every smaller
/// copy down to one pixel (each the average of four pixels of the one
/// before); written through `queue`, or left black without one (the
/// stand-in until an image is given).
fn grid_texture(
    device: &wgpu::Device,
    queue: Option<&wgpu::Queue>,
    size: u32,
    rgba: &[u8],
) -> wgpu::TextureView {
    // Larger than the card's largest image: its smaller copy.
    let most = device.limits().max_texture_dimension_2d.max(1);
    if size > most {
        let half = halved(rgba, size as usize);
        return grid_texture(device, queue, (size / 2).max(1), &half);
    }
    let levels = 32 - size.leading_zeros();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("numbered checker"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    if let Some(queue) = queue {
        let mut level = rgba.to_vec();
        let mut side = size;
        for mip in 0..levels {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &level,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
            if side == 1 {
                break;
            }
            level = halved(&level, side as usize);
            side /= 2;
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// An image of `side` square at half the size: each pixel the average of
/// four.
fn halved(rgba: &[u8], side: usize) -> Vec<u8> {
    let half = (side / 2).max(1);
    let mut out = vec![0u8; half * half * 4];
    for y in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |xx: usize, yy: usize| {
                    u32::from(rgba[((yy.min(side - 1)) * side + xx.min(side - 1)) * 4 + c])
                };
                let sum = at(2 * x, 2 * y)
                    + at(2 * x + 1, 2 * y)
                    + at(2 * x, 2 * y + 1)
                    + at(2 * x + 1, 2 * y + 1);
                out[(y * half + x) * 4 + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    out
}
