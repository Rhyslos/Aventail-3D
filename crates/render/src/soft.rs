//! Soft corners' small images (the viewport overhaul, milestone 6,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)):
//! where surfaces meet and in deep folds they are shaded a little, worked
//! out from the view's depth at half its width and height. The shader
//! (`viewport.wgsl`, "soft corners") says how; this holds the images it
//! works in and records the three draws that fill them, after the
//! surfaces and before the screen effects, which lay the result on.
//!
//! A view has them only while its Soft corners switch is on.

use crate::cull::Area;
use crate::pipelines::{PipelineKind, Pipelines};
use crate::stages::{Frame, FrameStats, use_pipeline};

/// The small images' depths: the view's own, every other pixel.
pub(crate) const PLACES_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The small images' shade, 0 to 1.
pub(crate) const SHARES_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The three small images of one view, and how each step reads them.
#[derive(Debug)]
pub(crate) struct SoftImages {
    size: [u32; 2],
    places: wgpu::TextureView,
    gathered: wgpu::TextureView,
    blurred: wgpu::TextureView,
    /// The view's depth, for taking the places from it.
    from_depth: wgpu::BindGroup,
    /// The facing image and the places.
    from_places: wgpu::BindGroup,
    /// The same with what was gathered.
    from_gathered: wgpu::BindGroup,
    /// The facing image, the places, the finished shade and the view's
    /// depth: for the screen effects.
    finished: wgpu::BindGroup,
}

/// Half of `size`, rounded up.
pub(crate) fn half([width, height]: [u32; 2]) -> [u32; 2] {
    [width.div_ceil(2).max(1), height.div_ceil(2).max(1)]
}

impl SoftImages {
    /// The images for a view of `size` pixels with `samples` samples
    /// each, reading its `facing` image and its `depth`.
    pub(crate) fn new(
        device: &wgpu::Device,
        pipelines: &Pipelines,
        size: [u32; 2],
        samples: u32,
        facing: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> Self {
        let size = half(size);
        let image = |label, format| small_image(device, label, size, format);
        let places = image("soft corners: places", PLACES_FORMAT);
        let gathered = image("soft corners: gathered", SHARES_FORMAT);
        let blurred = image("soft corners: finished", SHARES_FORMAT);
        let group = |views: [&wgpu::TextureView; 3], depth: Option<&wgpu::TextureView>| {
            let layout = match depth {
                Some(_) => pipelines.soft_depth_layout(samples),
                None => &pipelines.soft_layout,
            };
            let entries: Vec<wgpu::BindGroupEntry<'_>> = views
                .into_iter()
                .chain(depth)
                .zip(0..)
                .map(|(view, binding)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("soft corners bind group"),
                layout,
                entries: &entries,
            })
        };
        // A step can't be handed the image it draws into, so what it
        // doesn't read is given as an image it does.
        Self {
            from_depth: group([facing; 3], Some(depth)),
            from_places: group([facing, &places, &places], None),
            from_gathered: group([facing, &places, &gathered], None),
            finished: group([facing, &places, &blurred], Some(depth)),
            size,
            places,
            gathered,
            blurred,
        }
    }

    /// The bytes they take for a view of `size` pixels: a depth of 4 and
    /// two shades of 1 for every four of its pixels.
    pub(crate) fn bytes(size: [u32; 2]) -> u64 {
        let [width, height] = half(size);
        u64::from(width) * u64::from(height) * 6
    }

    /// How the screen effects read them.
    pub(crate) fn finished(&self) -> &wgpu::BindGroup {
        &self.finished
    }

    /// Records the three steps for the surfaces just drawn, over the part
    /// of the view that they cover (`frame.effects`).
    pub(crate) fn record(
        &self,
        frame: &Frame<'_>,
        encoder: &mut wgpu::CommandEncoder,
        stats: &mut FrameStats,
    ) {
        let area = half_area(frame.effects, self.size);
        if area.pixels() == 0 {
            return;
        }
        // Outside the area nothing was drawn: the depth's 1, "nothing
        // there", and no shade.
        let nothing = wgpu::Color::WHITE;
        let steps = [
            (
                PipelineKind::SoftPlaces,
                &self.places,
                &self.from_depth,
                nothing,
            ),
            (
                PipelineKind::SoftGather,
                &self.gathered,
                &self.from_places,
                wgpu::Color::BLACK,
            ),
            (
                PipelineKind::SoftBlur,
                &self.blurred,
                &self.from_gathered,
                wgpu::Color::BLACK,
            ),
        ];
        for (kind, into, from, clear) in steps {
            let mut pass = begin_small(encoder, "soft corners", into, wgpu::LoadOp::Clear(clear));
            stats.passes += 1;
            pass.set_bind_group(0, frame.frame_group, &[]);
            if use_pipeline(frame, &mut pass, kind) {
                pass.set_bind_group(1, from, &[]);
                let [x, y] = area.low;
                pass.set_scissor_rect(x, y, area.high[0] - x, area.high[1] - y);
                pass.draw(0..3, 0..1);
                stats.small_view(area);
            }
        }
    }
}

/// The part of the half-size images, `size` pixels, that shading `area`
/// of the view reads: its pixels' own and the ones beside them.
fn half_area(area: Area, size: [u32; 2]) -> Area {
    if area.pixels() == 0 {
        return Area {
            low: [0; 2],
            high: [0; 2],
        };
    }
    Area {
        low: area.low.map(|v| (v / 2).saturating_sub(1)),
        high: [0, 1].map(|i| (area.high[i].div_ceil(2) + 1).min(size[i])),
    }
}

/// An image of `size` pixels, one sample each, to draw into and read.
pub(crate) fn small_image(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Begins a pass drawing colour alone into the small image `into`.
pub(crate) fn begin_small<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    into: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: into,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_round_up_and_are_never_nothing() {
        assert_eq!(half([1280, 800]), [640, 400]);
        assert_eq!(half([1281, 1]), [641, 1]);
        assert_eq!(half([0, 0]), [1, 1]);
        assert_eq!(SoftImages::bytes([1280, 800]), 1_536_000);
    }

    #[test]
    fn the_small_area_holds_every_pixel_the_views_area_reads() {
        // Pixel p reads the small pixels p / 2 and the next one along.
        for size in [[1, 1], [2, 3], [37, 20], [64, 64]] {
            for low in [0, 1, 5, 17] {
                for across in [1, 2, 9, 40] {
                    let area = Area {
                        low: [0, 1].map(|i| low.min(size[i] - 1)),
                        high: [0, 1].map(|i| (low + across).min(size[i]).max(1)),
                    };
                    let small = half_area(area, half(size));
                    for i in 0..2 {
                        for p in area.low[i]..area.high[i] {
                            let last = (p / 2 + 1).min(half(size)[i] - 1);
                            assert!(small.low[i] <= p / 2 && last < small.high[i]);
                        }
                        assert!(small.high[i] <= half(size)[i]);
                    }
                }
            }
        }
        let none = Area {
            low: [0; 2],
            high: [0; 2],
        };
        assert_eq!(half_area(none, [10, 10]).pixels(), 0);
    }
}
