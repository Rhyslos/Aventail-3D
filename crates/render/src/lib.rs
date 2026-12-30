//! The viewport renderer.
//!
//! Draws each viewport with wgpu into its own offscreen image: a calm
//! backdrop with a horizon, a finite ground grid on the X–Y plane (Z is
//! up) with the X, Y and Z axes, and shapes with soft studio shading and faint edges.
//! Each object's mesh is kept on the GPU in its own space ([`MeshGeometry`],
//! [`ViewportRenderer::set_mesh`]) and placed in the world as it is drawn
//! ([`MeshDraw`]).
//!
//! A frame is a fixed list of stages (backdrop, surfaces, screen effects,
//! lines, overlay, on top), drawn with pipelines made once per device from
//! one table and shared ([`Pipelines`]); see the viewport overhaul,
//! decision 0316.
//!
//! This crate knows nothing about egui or windows: it receives a
//! [`FrameSetup`] (camera matrices, background colours, switches) and
//! produces an image in a [`ViewportTarget`], with what it cost
//! ([`FrameStats`]).

mod chunks;
mod cull;
mod frame;
mod geometry;
mod glow;
mod kept;
mod layers;
mod leads;
mod matcaps;
mod mesh_draw;
mod outline;
mod paint_textures;
mod pick;
mod pipelines;
mod readback;
mod renderer;
mod simplified;
mod soft;
mod stages;
mod streams;
mod trouble;
mod upload;

pub use chunks::{Chunk, Chunking, Chunks};
pub use frame::{
    FrameLook, FrameParams, FrameSetup, GRID_HALF_EXTENT, GRID_MIN_REACH, GRID_REACH_PER_DISTANCE,
    GRID_SPACINGS, GRID_STRENGTHS, GROUND_PLANE, HALF_METRE_STRENGTH, MAX_SHADOWS, Rims,
    srgb_to_linear,
};
pub use geometry::{
    AXIS_SEGMENT, EDGE_COLOR, LineVertex, Mark, Overlay, Sprite, X_AXIS_COLOR, Y_AXIS_COLOR,
    Z_AXIS_COLOR, Z_AXIS_HEIGHT, ground_axes,
};
pub use kept::KEEP_FROM_TRIANGLES;
pub use matcaps::MATCAPS;
pub use mesh_draw::{
    LAYERS_AT_ONCE, MeshDraw, MeshGeometry, MeshVertex, PALETTE_SIZE, PaintPreview, Palette,
    SurfaceDraw, palette,
};
pub use outline::{OutlineGeometry, OutlineVertex};
pub use paint_textures::PaintMap;
pub use pick::{PickRequest, PickResult};
pub use pipelines::{GpuSupport, Pipelines};
pub use readback::read_pixels;
pub use renderer::{
    COLOR_FORMAT, DEPTH_FORMAT, DISPLAY_FORMAT, FACING_FORMAT, FACING_SELECTED, FACING_SURFACE,
    HeldMemory, SHADER_SOURCE, ViewportRenderer, ViewportTarget, best_sample_count,
};
pub use simplified::{SIMPLIFIED_BELOW, SIMPLIFY_FROM_TRIANGLES, Simplified, Simplifying};
pub use stages::FrameStats;
pub use streams::{ColdVertex, HotVertex, VertexUpdate};
pub use trouble::Trouble;

#[cfg(test)]
mod shader_tests {
    use super::SHADER_SOURCE;
    use wgpu::naga;

    /// Parses and validates the WGSL with the same compiler wgpu uses, so
    /// shader mistakes fail the tests even on machines without a GPU.
    #[test]
    fn shader_is_valid() {
        let module = naga::front::wgsl::parse_str(SHADER_SOURCE)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER_SOURCE)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER_SOURCE)));
    }

    #[test]
    fn lines_and_dots_never_discard() {
        // Decision 0316, milestone 6: one `discard` in the shader of a
        // heavy shape's edges made them a fifth slower on the software
        // driver, and its dots two thirds. A pixel they cover nothing of
        // is drawn with nothing of their colour instead.
        for name in [
            "sprite_fs",
            "axis_strip_fs",
            "mesh_edge_fs",
            "mesh_point_fs",
        ] {
            let from = SHADER_SOURCE.find(&format!("fn {name}(")).unwrap();
            let body = &SHADER_SOURCE[from..];
            let body = &body[..body.find("\n}").unwrap()];
            assert!(!body.contains("discard"), "{name} discards");
        }
    }

    #[test]
    fn shader_has_the_expected_entry_points() {
        let module = naga::front::wgsl::parse_str(SHADER_SOURCE).unwrap();
        let mut names: Vec<_> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "axis_strip_fs",
                "axis_strip_vs",
                "axis_vs",
                "effects_fs",
                "effects_soft_fs",
                "effects_soft_one_fs",
                "effects_vs",
                "glow_halve_fs",
                "glow_over_fs",
                "glow_source_fs",
                "glow_vs",
                "glow_widen_fs",
                "grid_fs",
                "grid_vs",
                "line_fs",
                "line_vs",
                "mesh_depth_fs",
                "mesh_edge_fs",
                "mesh_face_fs",
                "mesh_face_vs",
                "mesh_line_vs",
                "mesh_pick_vs",
                "mesh_point_fs",
                "mesh_point_vs",
                "mesh_unled_vs",
                "mesh_wide_line_vs",
                "mesh_wide_rim_vs",
                "outline_depth_fs",
                "outline_fs",
                "outline_unled_vs",
                "outline_vs",
                "rim_fs",
                "rim_laid_fs",
                "sky_fs",
                "sky_vs",
                "soft_blur_fs",
                "soft_gather_fs",
                "soft_places_fs",
                "soft_places_one_fs",
                "sprite_fs",
                "sprite_rim_vs",
                "sprite_vs"
            ]
        );
    }
}
