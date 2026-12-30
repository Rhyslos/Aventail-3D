//! Glow round painted glow (bloom; the viewport overhaul, milestone 6,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)):
//! in the painted Realistic and Godot previews, light that a surface
//! gives off spills softly round it, as an engine shows it.
//!
//! What surfaces give off is drawn alone into an image half the view's
//! width and height, hidden behind what is in front of it. That is halved
//! again and again, then each half is added back to the one before it, so
//! the glow is bright close by and fades over a long way. Last it is laid
//! over the picture. The shader's part is in `viewport.wgsl`, "glow".
//!
//! Only a frame that shows a surface with a painted glow map in one of
//! those previews draws any of it, and a view has the images only then.

use crate::cull::Area;
use crate::pipelines::{PipelineKind, Pipelines};
use crate::renderer::DEPTH_FORMAT;
use crate::soft::{begin_small, half, small_image};
use crate::stages::{Frame, FrameStats, MeshPart, draw_meshes, use_pipeline};

/// The glow images' format: light can be far brighter than white.
pub(crate) const GLOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The most images: half the view's size down to a sixty-fourth.
const MOST_LEVELS: usize = 6;

/// One image of the glow, and how the next step reads it.
#[derive(Debug)]
struct Level {
    size: [u32; 2],
    view: wgpu::TextureView,
    read: wgpu::BindGroup,
}

/// The images of one view's glow, each half the size of the one before.
#[derive(Debug)]
pub(crate) struct GlowImages {
    levels: Vec<Level>,
    /// The first image's depth: what hides the glow behind it.
    depth: wgpu::TextureView,
}

/// The sizes of the glow's images for a view of `size` pixels: always at
/// least two, and none after one of a single pixel.
fn level_sizes(size: [u32; 2]) -> Vec<[u32; 2]> {
    let mut sizes = vec![half(size), half(half(size))];
    while sizes.len() < MOST_LEVELS {
        let next = half(sizes[sizes.len() - 1]);
        if sizes[sizes.len() - 1] == next {
            break;
        }
        sizes.push(next);
    }
    sizes
}

impl GlowImages {
    pub(crate) fn new(device: &wgpu::Device, pipelines: &Pipelines, size: [u32; 2]) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glow sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let levels = level_sizes(size)
            .into_iter()
            .map(|size| {
                let view = small_image(device, "glow", size, GLOW_FORMAT);
                let read = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("glow bind group"),
                    layout: &pipelines.glow_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                });
                Level { size, view, read }
            })
            .collect();
        let depth = small_image(device, "glow depth", half(size), DEPTH_FORMAT);
        Self { levels, depth }
    }

    /// The bytes they take for a view of `size` pixels.
    pub(crate) fn bytes(size: [u32; 2]) -> u64 {
        let pixels = |[width, height]: [u32; 2]| u64::from(width) * u64::from(height);
        let light: u64 = level_sizes(size).into_iter().map(pixels).sum();
        light * 8 + pixels(half(size)) * 4
    }

    /// The finished glow, spread, for laying over the picture.
    pub(crate) fn finished(&self) -> Option<&wgpu::BindGroup> {
        self.levels.get(1).map(|level| &level.read)
    }

    /// Records what the frame's surfaces give off, and its spreading.
    pub(crate) fn record(
        &self,
        frame: &Frame<'_>,
        encoder: &mut wgpu::CommandEncoder,
        stats: &mut FrameStats,
    ) {
        let Some(first) = self.levels.first() else {
            return;
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("what glows"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &first.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(crate::renderer::NOTHING_THERE),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            stats.passes += 1;
            pass.set_bind_group(0, frame.frame_group, &[]);
            if use_pipeline(frame, &mut pass, PipelineKind::GlowSource) {
                draw_meshes(frame, &mut pass, MeshPart::Faces, stats);
            }
        }
        let count = self.levels.len();
        // Smaller and smaller, then each added back to the one before it.
        // The first is left as it is: what glows is in the picture itself.
        let down = (1..count).map(|i| (PipelineKind::GlowHalve, i - 1, i));
        let up = (1..count - 1)
            .rev()
            .map(|i| (PipelineKind::GlowWiden, i + 1, i));
        for (kind, from, into) in down.chain(up) {
            let load = if kind == PipelineKind::GlowWiden {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::BLACK)
            };
            let (from, into) = (&self.levels[from], &self.levels[into]);
            let mut pass = begin_small(encoder, "glow spreading", &into.view, load);
            stats.passes += 1;
            pass.set_bind_group(0, frame.frame_group, &[]);
            if use_pipeline(frame, &mut pass, kind) {
                pass.set_bind_group(1, &from.read, &[]);
                pass.draw(0..3, 0..1);
                stats.small_view(Area::whole(into.size));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_images_halve_down_to_a_sixty_fourth_or_a_single_pixel() {
        assert_eq!(
            level_sizes([1280, 800]),
            [
                [640, 400],
                [320, 200],
                [160, 100],
                [80, 50],
                [40, 25],
                [20, 13]
            ]
        );
        assert_eq!(level_sizes([1, 1]), [[1, 1], [1, 1]]);
        assert_eq!(level_sizes([5, 2]), [[3, 1], [2, 1], [1, 1]]);
        // About four bytes a pixel of the view.
        assert_eq!(GlowImages::bytes([1280, 800]), 3_754_080);
    }
}
