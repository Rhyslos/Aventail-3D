//! Surfaces kept between frames (the viewport overhaul, milestone 4,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)).
//!
//! Hovering over a point, an edge or a polygon changes only the overlay,
//! but the whole frame used to be drawn again: every surface triangle of
//! a heavy shape, for one highlighted polygon. So a view whose surfaces
//! are heavy keeps a copy of its colour image as it is after the
//! surfaces and the screen effects, with the depth image beside it; a
//! frame whose surfaces would come out the same puts the copy back and
//! draws only what lies over it (the grid, edges, dots and the overlay).
//!
//! **A kept picture must never be shown stale.** Whether surfaces "would
//! come out the same" isn't taken on trust: with the copy the renderer
//! keeps a [`SurfacePrint`] of everything the surfaces were drawn from,
//! and puts the copy back only for a frame whose print is equal.
//!
//! - What a frame is given ([`FrameSetup`], each [`MeshDraw`]) is taken
//!   apart field by field ([`SurfacePrint::of`], [`SurfacePart::of`]): a
//!   field added later doesn't compile until it is put on one side or
//!   the other.
//! - What the renderer holds (meshes, outline shells, painted textures,
//!   the numbered checker) is held in a [`Watched`], which can't be
//!   changed without its count of changes going up.
//!
//! **When a copy is made.** Not while the view moves: a frame is kept
//! only when the frame before it had the same print, so orbiting costs
//! nothing extra, and the first frame after the view comes to rest is
//! drawn whole once more, with the copy.
//!
//! **The depth beside it** is the surfaces' own, or, in a frame with
//! edges, dots or the overlay, the one pushed back for them (decision
//! 0318). A frame that needs the other one draws the surfaces again as
//! depth alone, which is cheaper than the whole frame; the copy stands.
//!
//! Some drivers have had trouble copying multisampled images, so a tiny
//! copy is tried first ([`CopyTrial`]); until it has come out right, and
//! for good if it comes out wrong, every frame is drawn whole.

use crate::frame::{FrameSetup, FrameUniforms};
use crate::mesh_draw::MeshDraw;
use crate::renderer::COLOR_FORMAT;
use std::sync::Mutex;

/// A view whose surfaces have at least this many triangles keeps them
/// between frames ([`FrameSetup::keep_from_triangles`]).
pub const KEEP_FROM_TRIANGLES: u64 = 1_000_000;

/// Something the surfaces are drawn from, with a count of its changes.
/// It can be read freely, but changed only through [`Self::change`],
/// which counts, or [`Self::change_unseen`], which says in its name that
/// what is drawn stays the same.
#[derive(Debug, Default)]
pub(crate) struct Watched<T> {
    inner: T,
    changes: u64,
}

impl<T> Watched<T> {
    pub(crate) fn new(inner: T) -> Self {
        Self { inner, changes: 0 }
    }

    /// To change it: kept surfaces drawn from it are not put back again.
    pub(crate) fn change(&mut self) -> &mut T {
        self.changes += 1;
        &mut self.inner
    }

    /// To change something about it that no surface shows (the boxes
    /// that what is in view is found by, how textures are bound).
    pub(crate) fn change_unseen(&mut self) -> &mut T {
        &mut self.inner
    }

    /// How many times it has changed.
    pub(crate) fn changes(&self) -> u64 {
        self.changes
    }
}

impl<T> std::ops::Deref for Watched<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner
    }
}

/// The part of one placed object that its surface shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SurfacePart {
    key: u64,
    model: glam::Mat4,
    faces: bool,
    palette: crate::Palette,
    surface: crate::SurfaceDraw,
    outline: Option<([f32; 4], f32)>,
    selected: bool,
    full_detail: bool,
    /// Whether it was drawn from its simplified copy.
    simplified: bool,
    /// Its level among the shapes it touches (`leads`).
    level: u8,
}

impl SurfacePart {
    /// What `draw`'s surface shows, drawn from its simplified copy or
    /// not. Its edges and dots are left out: they are drawn over the
    /// kept surfaces every frame.
    pub(crate) fn of(draw: &MeshDraw, simplified: bool) -> Self {
        // Every field named, so a new one can't be forgotten here.
        let MeshDraw {
            key,
            model,
            edge_color: _,
            edges: _,
            faces,
            points: _,
            faintest: _,
            palette,
            surface,
            outline,
            selected,
            full_detail,
        } = *draw;
        Self {
            key,
            model,
            faces,
            palette,
            surface,
            outline,
            selected,
            full_detail,
            simplified,
            level: 0,
        }
    }

    /// The same surface drawn at `level` (`leads`).
    pub(crate) fn at_level(self, level: u8) -> Self {
        Self { level, ..self }
    }
}

/// Everything a frame's surfaces are drawn from. Two frames with equal
/// prints draw the same surfaces and screen effects, to the last pixel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SurfacePrint {
    /// How often the meshes, the outline shells, the painted textures
    /// and the numbered checker had changed.
    changes: [u64; 4],
    /// What the shaders read of the frame: the camera, the image's size,
    /// the backdrop, the look and its lights. (The grid's and the edges'
    /// settings are in here too, which only costs a frame drawn whole
    /// when they change.)
    uniforms: FrameUniforms,
    view: usize,
    show_faces: bool,
    show_cavity: bool,
    soft_corners: bool,
    glow: bool,
    cull: bool,
    simplified_below: Option<f32>,
    /// Each placed object's surface, in order.
    parts: Vec<SurfacePart>,
}

impl SurfacePrint {
    /// The print of a frame drawn with `setup` and `uniforms`, of
    /// objects whose surfaces are `parts`, from what had changed
    /// `changes` times.
    pub(crate) fn of(
        setup: &FrameSetup,
        uniforms: FrameUniforms,
        changes: [u64; 4],
        parts: Vec<SurfacePart>,
    ) -> Self {
        // Every field named, so a new one can't be forgotten here. The
        // camera, backdrop, look, grid, edge width and outline reach the
        // shaders through `uniforms`, compared whole.
        let FrameSetup {
            frame: _,
            view,
            show_faces,
            show_cavity,
            soft_corners,
            glow,
            show_grid: _,
            edge_width: _,
            selection_outline: _,
            rims: _,
            cull,
            simplified_below,
            keep_surfaces: _,
            keep_from_triangles: _,
        } = *setup;
        Self {
            changes,
            uniforms,
            view,
            show_faces,
            show_cavity,
            soft_corners,
            glow,
            cull,
            simplified_below,
            parts,
        }
    }
}

/// Which depth is beside the kept surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DepthKept {
    /// The surfaces' own, exactly where they are.
    Own,
    /// The surfaces pushed a little back, for what lies on them
    /// (decision 0318).
    BehindLines,
}

/// The copy of a view's colour image as it is after the surfaces and
/// the screen effects: with as many samples a pixel as the view draws
/// with.
#[derive(Debug)]
pub(crate) struct KeptImage {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
}

impl KeptImage {
    pub(crate) fn new(device: &wgpu::Device, size: [u32; 2], samples: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport surfaces kept"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples.max(1),
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }
}

/// What a view keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct KeptSurfaces {
    /// The image, once the view has been heavy and still.
    pub(crate) image: Option<KeptImage>,
    /// What the image shows and the depth beside it, while it is good.
    pub(crate) shows: Option<(SurfacePrint, DepthKept)>,
    /// The last frame's print, kept or not.
    pub(crate) last: Option<SurfacePrint>,
}

/// What a frame does about its surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfacePlan {
    /// Draws them, as every frame did.
    Draw,
    /// Draws them into the kept image and copies that to the view's.
    DrawAndKeep,
    /// Puts the kept image back and draws none; `depth_again` when the
    /// depth beside it isn't the one this frame needs.
    PutBack { depth_again: bool },
}

impl SurfacePlan {
    /// Whether the kept image is used at all this frame.
    pub(crate) fn uses_kept(self) -> bool {
        self != Self::Draw
    }

    pub(crate) fn puts_back(self) -> bool {
        matches!(self, Self::PutBack { .. })
    }
}

impl KeptSurfaces {
    /// What the frame with `print` does, needing depth `needs`, and
    /// notes what the view will hold afterwards. `print` is `None` for
    /// a frame that may not keep (a light view, keeping turned off, a
    /// GPU that can't copy): everything kept is then let go of.
    pub(crate) fn plan(&mut self, print: Option<SurfacePrint>, needs: DepthKept) -> SurfacePlan {
        let has_image = self.image.is_some();
        self.plan_with_image(print, needs, has_image)
    }

    /// [`Self::plan`], with whether the kept image is there said by the
    /// caller (tests have no GPU to make one on).
    pub(crate) fn plan_with_image(
        &mut self,
        print: Option<SurfacePrint>,
        needs: DepthKept,
        has_image: bool,
    ) -> SurfacePlan {
        let Some(print) = print else {
            *self = Self::default();
            return SurfacePlan::Draw;
        };
        if let Some((shown, depth)) = &mut self.shows
            && *shown == print
            && has_image
        {
            let depth_again = *depth != needs;
            *depth = needs;
            self.last = Some(print);
            return SurfacePlan::PutBack { depth_again };
        }
        // Something changed: what is kept is no longer what the view
        // shows.
        self.shows = None;
        if self.last.as_ref() == Some(&print) {
            // The same surfaces twice running: the view is at rest.
            self.shows = Some((print, needs));
            return SurfacePlan::DrawAndKeep;
        }
        self.last = Some(print);
        SurfacePlan::Draw
    }
}

/// Whether the GPU copies a multisampled image faithfully, found out by
/// trying it once on a tiny one: some drivers have got it wrong.
#[derive(Debug, Default)]
pub(crate) struct CopyTrial {
    state: Mutex<Trial>,
}

#[derive(Debug, Default)]
enum Trial {
    #[default]
    Untried,
    /// Sent to the GPU; the answer is read once it is back.
    Waiting {
        buffer: wgpu::Buffer,
        ready: std::sync::Arc<Mutex<Option<bool>>>,
    },
    Works,
    Fails,
}

/// The trial image's size.
const TRIAL_SIZE: u32 = 8;
const TRIAL_ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// Whether the bytes read back from the trial are the picture copied:
/// red everywhere. A copy that took only some of a pixel's samples comes
/// back mixed with the blue that was there.
pub(crate) fn trial_came_out_right(rows: &[u8]) -> bool {
    let mut pixels = 0;
    for row in rows.chunks(TRIAL_ROW as usize).take(TRIAL_SIZE as usize) {
        for pixel in row.chunks(4).take(TRIAL_SIZE as usize) {
            if pixel != [255, 0, 0, 255] {
                return false;
            }
            pixels += 1;
        }
    }
    pixels == TRIAL_SIZE * TRIAL_SIZE
}

impl CopyTrial {
    /// Whether copies are known to work. The first call sends the trial
    /// to the GPU and answers `false`; later calls look whether it is
    /// back, without waiting (or waiting, with `wait`: for tests).
    pub(crate) fn works(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        samples: u32,
        wait: bool,
    ) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if matches!(*state, Trial::Untried) {
            *state = Self::send(device, queue, samples);
        }
        if let Trial::Waiting { buffer, ready } = &*state {
            let poll = if wait {
                wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                }
            } else {
                wgpu::PollType::Poll
            };
            let _ = device.poll(poll);
            let Some(mapped) = ready.lock().ok().and_then(|slot| *slot) else {
                return false;
            };
            let right = mapped
                && buffer
                    .slice(..)
                    .get_mapped_range()
                    .is_ok_and(|bytes| trial_came_out_right(&bytes));
            buffer.unmap();
            *state = if right { Trial::Works } else { Trial::Fails };
        }
        matches!(*state, Trial::Works)
    }

    /// Counts copies as failing from now on: every frame is drawn whole.
    pub(crate) fn distrust(&self) {
        if let Ok(mut state) = self.state.lock() {
            *state = Trial::Fails;
        }
    }

    /// Clears an image to red and another to blue, copies the first
    /// over the second, and reads the second back (smoothed into a plain
    /// image first when multisampled).
    fn send(device: &wgpu::Device, queue: &wgpu::Queue, samples: u32) -> Trial {
        let samples = samples.max(1);
        let image = |label, samples, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: TRIAL_SIZE,
                    height: TRIAL_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR_FORMAT,
                usage,
                view_formats: &[],
            })
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let (from, to) = (wgpu::TextureUsages::COPY_SRC, wgpu::TextureUsages::COPY_DST);
        let first = image("copy trial: from", samples, attachment | from);
        let second = image("copy trial: to", samples, attachment | from | to);
        let plain = (samples > 1).then(|| image("copy trial: smoothed", 1, attachment | from));
        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let (first_view, second_view) = (view(&first), view(&second));
        let plain_view = plain.as_ref().map(view);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("copy trial readback"),
            size: u64::from(TRIAL_ROW) * u64::from(TRIAL_SIZE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("copy trial"),
        });
        let pass = |encoder: &mut wgpu::CommandEncoder,
                    view: &wgpu::TextureView,
                    load: wgpu::LoadOp<wgpu::Color>,
                    resolve_target: Option<&wgpu::TextureView>| {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("copy trial"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        };
        pass(
            &mut encoder,
            &first_view,
            wgpu::LoadOp::Clear(wgpu::Color::RED),
            None,
        );
        pass(
            &mut encoder,
            &second_view,
            wgpu::LoadOp::Clear(wgpu::Color::BLUE),
            None,
        );
        let whole = wgpu::Extent3d {
            width: TRIAL_SIZE,
            height: TRIAL_SIZE,
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_texture(first.as_image_copy(), second.as_image_copy(), whole);
        if let Some(plain_view) = &plain_view {
            pass(
                &mut encoder,
                &second_view,
                wgpu::LoadOp::Load,
                Some(plain_view),
            );
        }
        encoder.copy_texture_to_buffer(
            plain.as_ref().unwrap_or(&second).as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(TRIAL_ROW),
                    rows_per_image: Some(TRIAL_SIZE),
                },
            },
            whole,
        );
        queue.submit([encoder.finish()]);
        let ready = std::sync::Arc::new(Mutex::new(None));
        let flag = std::sync::Arc::clone(&ready);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if let Ok(mut slot) = flag.lock() {
                    *slot = Some(result.is_ok());
                }
            });
        Trial::Waiting { buffer, ready }
    }
}

#[cfg(test)]
mod tests;
