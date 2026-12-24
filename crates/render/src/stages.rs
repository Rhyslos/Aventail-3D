//! A frame as a fixed list of stages (the viewport overhaul, decision
//! 0316): each says whether it has anything to draw this frame and
//! records its draws, and [`STAGES`] runs them in order. Consecutive
//! stages that draw into the same images share a render pass.

use crate::cull::InView;
use crate::frame::FrameSetup;
use crate::mesh_draw::MeshDraw;
use crate::paint_textures::PaintTextures;
use crate::pipelines::{PipelineKind, Pipelines};
use crate::renderer::{GpuBuffer, GpuMesh, GpuOutline, ViewportTarget};
use std::collections::HashMap;

/// What a frame cost, counted as it's recorded: tests check budgets on
/// it, since the software driver CI uses has no GPU timers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Render passes begun.
    pub passes: u32,
    /// Draw calls.
    pub draws: u32,
    /// Vertices sent through the vertex shaders.
    pub vertices: u64,
    /// Triangles drawn.
    pub triangles: u64,
    /// One-pixel lines drawn.
    pub lines: u64,
    /// Draws over the whole view (the backdrop, the grid, cavity, the
    /// selection's outline).
    pub whole_view_draws: u32,
    /// Pixels times samples those whole-view draws cover.
    pub whole_view_samples: u64,
    /// Bytes written to the GPU for this frame: its settings, and
    /// whatever was uploaded since the last frame (placements, meshes).
    pub uploaded_bytes: u64,
    /// Objects left out because nothing of what they show is in view
    /// (decision 0316).
    pub culled_objects: u32,
    /// Chunks of heavy meshes left out of surfaces partly in view.
    pub culled_chunks: u32,
    /// Surface triangles left out, of whole objects and of chunks.
    pub culled_triangles: u64,
}

impl FrameStats {
    /// A draw of `vertices` vertices, `instances` times, as triangles.
    fn triangles(&mut self, vertices: u32, instances: u32) {
        self.draws += 1;
        self.vertices += u64::from(vertices) * u64::from(instances);
        self.triangles += u64::from(vertices / 3) * u64::from(instances);
    }

    /// A draw of `vertices` vertices as one-pixel lines.
    fn lines(&mut self, vertices: u32) {
        self.draws += 1;
        self.vertices += u64::from(vertices);
        self.lines += u64::from(vertices / 2);
    }

    /// A draw over the whole of `target`.
    fn whole_view(&mut self, target: &ViewportTarget, vertices: u32) {
        self.triangles(vertices, 1);
        self.whole_view_draws += 1;
        let [w, h] = target.size();
        self.whole_view_samples += u64::from(w) * u64::from(h) * u64::from(target.samples());
    }
}

/// The overlay's buffers on the GPU.
#[derive(Debug, Default)]
pub(crate) struct OverlayBuffers {
    pub(crate) tints: Option<GpuBuffer>,
    pub(crate) sprites: Option<GpuBuffer>,
    pub(crate) on_top: Option<GpuBuffer>,
}

/// Everything a frame's stages read.
pub(crate) struct Frame<'a> {
    pub(crate) setup: &'a FrameSetup,
    pub(crate) pipelines: &'a Pipelines,
    pub(crate) frame_group: &'a wgpu::BindGroup,
    pub(crate) meshes: &'a HashMap<u64, GpuMesh>,
    pub(crate) outlines: &'a HashMap<u64, GpuOutline>,
    /// The view's objects, each with its placement's offset.
    pub(crate) draws: &'a [(MeshDraw, u32)],
    /// What of each of them is in view, in the same order.
    pub(crate) in_view: &'a [InView],
    /// The placements' bind group.
    pub(crate) placements: Option<&'a wgpu::BindGroup>,
    pub(crate) paint: &'a PaintTextures,
    pub(crate) axes: Option<&'a GpuBuffer>,
    pub(crate) overlay: &'a OverlayBuffers,
    pub(crate) target: &'a ViewportTarget,
}

/// What decides which stages draw, worked out once a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FrameFacts {
    pub(crate) show_faces: bool,
    pub(crate) show_cavity: bool,
    pub(crate) show_grid: bool,
    /// The look lays soft shadows on the ground.
    pub(crate) shadows: bool,
    /// An object with faces (or an outline shell) to draw, in view.
    pub(crate) faces: bool,
    /// A selected object with faces to draw, in view.
    pub(crate) selected_faces: bool,
    /// The selection's outline has a width.
    pub(crate) selection_outline: bool,
    /// An object with edges to draw, in view.
    pub(crate) edges: bool,
    /// An object showing every point, in view.
    pub(crate) points: bool,
    /// An object placed with edges or dots, in view or not.
    pub(crate) lines_placed: bool,
    /// Overlay tints, points or lines.
    pub(crate) overlay: bool,
    /// Overlay lines drawn over everything.
    pub(crate) on_top: bool,
}

impl Frame<'_> {
    /// The facts the stages decide by.
    pub(crate) fn facts(&self) -> FrameFacts {
        let mut facts = FrameFacts {
            show_faces: self.setup.show_faces,
            show_cavity: self.setup.show_cavity,
            show_grid: self.setup.show_grid,
            shadows: self.setup.frame.look.shadow_count > 0,
            selection_outline: self.setup.selection_width() > 0.0,
            overlay: self.overlay.tints.is_some() || self.overlay.sprites.is_some(),
            on_top: self.overlay.on_top.is_some(),
            ..FrameFacts::default()
        };
        // Only what is in view counts: a frame whose objects are all
        // out of view draws as an empty one.
        for ((draw, _), seen) in self.draws.iter().zip(self.in_view) {
            let Some(mesh) = self.meshes.get(&draw.key) else {
                continue;
            };
            if draw.faces && mesh.triangles.is_some() && !seen.faces.is_none() {
                facts.faces = true;
                facts.selected_faces |= draw.selected;
            }
            // An outline can reach into view from a surface outside it.
            facts.faces |= seen.outline;
            facts.edges |= draw.edges && mesh.edges.is_some() && !seen.edges.is_none();
            facts.points |= draw.points.is_some() && seen.points;
            facts.lines_placed |= (draw.edges && mesh.edges.is_some()) || draw.points.is_some();
        }
        facts
    }
}

/// Which images a stage draws into: stages of one kind share a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    /// Colour, facing and depth, cleared first.
    Scene,
    /// Colour alone, reading the facing image.
    ScreenEffects,
    /// Depth alone, cleared first: what the lines are hidden behind.
    LineDepth,
    /// Colour, hidden by depth; smoothed into the finished image at the
    /// end.
    Lines,
}

impl Pass {
    /// Every pass, in order.
    pub(crate) const ALL: [Self; 4] = [
        Self::Scene,
        Self::ScreenEffects,
        Self::LineDepth,
        Self::Lines,
    ];

    /// Whether the pass is begun even with nothing to draw: the first
    /// clears the images and the last finishes the picture.
    pub(crate) fn always(self) -> bool {
        matches!(self, Self::Scene | Self::Lines)
    }
}

/// One step of a frame.
pub(crate) trait Stage: Sync {
    /// Its name, for GPU debugging tools and tests.
    fn name(&self) -> &'static str;
    /// Which pass it draws in.
    fn pass(&self) -> Pass;
    /// Whether it has anything to draw this frame.
    fn enabled(&self, facts: &FrameFacts) -> bool;
    /// Records its draws.
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats);
}

/// The backdrop over the whole view.
pub(crate) struct Backdrop;
/// Objects' faces and outline shells (decision 0201).
pub(crate) struct Surfaces;
/// Cavity and the selection's outline, read from the facing image.
pub(crate) struct ScreenEffects;
/// The surfaces again as depth alone, pushed a little back, when edges,
/// dots or the overlay are to lie on them (decision 0318).
pub(crate) struct BehindLines;
/// The grid (and soft shadows), the axes and objects' edges.
pub(crate) struct Lines;
/// The overlay's tints, every point as a dot, and the overlay's points
/// and lines, all hidden behind surfaces in front.
pub(crate) struct Overlay;
/// Helpers that run through shapes, drawn over everything.
pub(crate) struct OnTop;

/// The stages, in drawing order.
pub(crate) const STAGES: [&dyn Stage; 7] = [
    &Backdrop,
    &Surfaces,
    &ScreenEffects,
    &BehindLines,
    &Lines,
    &Overlay,
    &OnTop,
];

/// Sets `kind`'s pipeline, if the GPU can run it.
fn use_pipeline(frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, kind: PipelineKind) -> bool {
    match frame.pipelines.get(kind) {
        Some(pipeline) => {
            pass.set_pipeline(pipeline);
            true
        }
        None => false,
    }
}

impl Stage for Backdrop {
    fn name(&self) -> &'static str {
        "backdrop"
    }
    fn pass(&self) -> Pass {
        Pass::Scene
    }
    fn enabled(&self, _: &FrameFacts) -> bool {
        true
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if use_pipeline(frame, pass, PipelineKind::Sky) {
            pass.draw(0..3, 0..1);
            stats.whole_view(frame.target, 3);
        }
    }
}

impl Stage for Surfaces {
    fn name(&self) -> &'static str {
        "surfaces"
    }
    fn pass(&self) -> Pass {
        Pass::Scene
    }
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.show_faces && facts.faces
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if use_pipeline(frame, pass, PipelineKind::MeshFaces) {
            draw_meshes(frame, pass, MeshPart::Faces, stats);
        }
        // Outlines round them (decision 0201).
        if use_pipeline(frame, pass, PipelineKind::MeshOutline) {
            draw_outline_shells(frame, pass, stats);
        }
    }
}

/// Draws every outline shell (decision 0201), with the pipeline set.
fn draw_outline_shells(frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
    let Some(placements) = frame.placements else {
        return;
    };
    for ((draw, offset), seen) in frame.draws.iter().zip(frame.in_view) {
        let Some(shell) = frame
            .outlines
            .get(&draw.key)
            .filter(|_| draw.faces && draw.outline.is_some_and(|(_, w)| w > 0.0))
            // Only shells that reach into view (decision 0316).
            .filter(|_| seen.outline)
        else {
            continue;
        };
        pass.set_bind_group(1, placements, &[*offset]);
        pass.set_vertex_buffer(0, shell.vertices.slice(..));
        pass.set_index_buffer(shell.triangles.buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..shell.triangles.count, 0, 0..1);
        stats.triangles(shell.triangles.count, 1);
    }
}

impl Stage for BehindLines {
    fn name(&self) -> &'static str {
        "depth behind lines"
    }
    fn pass(&self) -> Pass {
        Pass::LineDepth
    }
    // Surfaces are drawn exactly where they are, so that the back of a
    // shape never shows through along its outline. Edges, dots and the
    // overlay lie on those surfaces, at the same depth, and are a few
    // pixels wide: for them the surfaces are drawn once more, as depth
    // alone and pushed a little back. A frame without them (the grid and
    // the axes look after themselves) draws the surfaces once.
    fn enabled(&self, facts: &FrameFacts) -> bool {
        // (By the edges and dots placed, in view or not: the grid and
        // the axes are hidden behind this depth too, and must not change
        // as an object with edges comes into view.)
        facts.show_faces && facts.faces && (facts.lines_placed || facts.overlay)
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if use_pipeline(frame, pass, PipelineKind::MeshFacesBehindLines) {
            draw_meshes(frame, pass, MeshPart::Faces, stats);
        }
        if use_pipeline(frame, pass, PipelineKind::MeshOutlineBehindLines) {
            draw_outline_shells(frame, pass, stats);
        }
    }
}

impl Stage for ScreenEffects {
    fn name(&self) -> &'static str {
        "screen effects"
    }
    fn pass(&self) -> Pass {
        Pass::ScreenEffects
    }
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.show_faces
            && facts.faces
            && (facts.show_cavity || (facts.selection_outline && facts.selected_faces))
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        let facts = frame.facts();
        pass.set_bind_group(1, frame.target.screen_bind_group(), &[]);
        if facts.show_cavity && use_pipeline(frame, pass, PipelineKind::Cavity) {
            pass.draw(0..3, 0..1);
            stats.whole_view(frame.target, 3);
        }
        if facts.selection_outline
            && facts.selected_faces
            && use_pipeline(frame, pass, PipelineKind::SelectionOutline)
        {
            pass.draw(0..3, 0..1);
            stats.whole_view(frame.target, 3);
        }
    }
}

impl Stage for Lines {
    fn name(&self) -> &'static str {
        "lines"
    }
    fn pass(&self) -> Pass {
        Pass::Lines
    }
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.show_grid || facts.shadows || facts.edges
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        let setup = frame.setup;
        // The grid's square also lays the soft shadows (decision 0230).
        if (setup.show_grid || setup.frame.look.shadow_count > 0)
            && use_pipeline(frame, pass, PipelineKind::Grid)
        {
            pass.draw(0..6, 0..1);
            stats.whole_view(frame.target, 6);
        }
        if let Some(axes) = frame.axes.filter(|_| setup.show_grid)
            && use_pipeline(frame, pass, PipelineKind::Lines)
        {
            pass.set_vertex_buffer(0, axes.buffer.slice(..));
            pass.draw(0..axes.count, 0..1);
            stats.lines(axes.count);
        }
        if use_pipeline(frame, pass, PipelineKind::MeshWideLines) {
            draw_meshes(frame, pass, MeshPart::WideEdges, stats);
        }
        if use_pipeline(frame, pass, PipelineKind::MeshLines) {
            draw_meshes(frame, pass, MeshPart::Edges, stats);
        }
    }
}

impl Stage for Overlay {
    fn name(&self) -> &'static str {
        "overlay"
    }
    fn pass(&self) -> Pass {
        Pass::Lines
    }
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.overlay || facts.points
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if let Some(tints) = &frame.overlay.tints
            && use_pipeline(frame, pass, PipelineKind::Tints)
        {
            pass.set_vertex_buffer(0, tints.buffer.slice(..));
            pass.draw(0..tints.count, 0..1);
            stats.triangles(tints.count, 1);
        }
        if use_pipeline(frame, pass, PipelineKind::MeshPoints) {
            draw_meshes(frame, pass, MeshPart::Points, stats);
        }
        if let Some(sprites) = &frame.overlay.sprites
            && use_pipeline(frame, pass, PipelineKind::Sprites)
        {
            pass.set_vertex_buffer(0, sprites.buffer.slice(..));
            pass.draw(0..6, 0..sprites.count);
            stats.triangles(6, sprites.count);
        }
    }
}

impl Stage for OnTop {
    fn name(&self) -> &'static str {
        "on top"
    }
    fn pass(&self) -> Pass {
        Pass::Lines
    }
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.on_top
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if let Some(on_top) = &frame.overlay.on_top
            && use_pipeline(frame, pass, PipelineKind::SpritesOnTop)
        {
            pass.set_vertex_buffer(0, on_top.buffer.slice(..));
            pass.draw(0..6, 0..on_top.count);
            stats.triangles(6, on_top.count);
        }
    }
}

/// Which part of the object meshes to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MeshPart {
    Faces,
    /// Its faces' places alone, for finding what is under the mouse.
    FacePlaces,
    /// The edges of meshes held as storage, as strips (decision 0221).
    WideEdges,
    /// The edges of the others, as one-pixel lines.
    Edges,
    Points,
}

/// Draws every placed object mesh's `part`, with the pipeline set.
fn draw_meshes(
    frame: &Frame<'_>,
    pass: &mut wgpu::RenderPass<'_>,
    part: MeshPart,
    stats: &mut FrameStats,
) {
    let Some(placements) = frame.placements else {
        return;
    };
    draw_mesh_parts(
        frame.meshes,
        frame.draws,
        frame.in_view,
        placements,
        Some(frame.paint),
        pass,
        part,
        stats,
    );
}

/// Draws `part` of each of `draws`' meshes, as much of it as `in_view`
/// says is in view, placed by `placements`, each painted slot with its
/// textures when `paint` is given. Picking uses it too.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_mesh_parts(
    meshes: &HashMap<u64, GpuMesh>,
    draws: &[(MeshDraw, u32)],
    in_view: &[InView],
    placements: &wgpu::BindGroup,
    paint: Option<&PaintTextures>,
    pass: &mut wgpu::RenderPass<'_>,
    part: MeshPart,
    stats: &mut FrameStats,
) {
    for ((draw, offset), seen) in draws.iter().zip(in_view) {
        let Some(mesh) = meshes.get(&draw.key) else {
            continue;
        };
        match part {
            MeshPart::Faces | MeshPart::FacePlaces => {
                let Some(triangles) = mesh.triangles.as_ref().filter(|_| draw.faces) else {
                    continue;
                };
                if seen.faces.is_none() {
                    continue;
                }
                pass.set_bind_group(1, placements, &[*offset]);
                pass.set_vertex_buffer(0, mesh.hot.slice(..));
                if part == MeshPart::Faces {
                    pass.set_vertex_buffer(1, mesh.cold.slice(..));
                }
                pass.set_index_buffer(triangles.buffer.slice(..), wgpu::IndexFormat::Uint32);
                match (draw.surface, paint) {
                    // Each slot's part with its own texture (decision 0177).
                    (crate::SurfaceDraw::Painted { textures, .. }, Some(paint))
                        if !mesh.slot_ranges.is_empty() =>
                    {
                        for (slot, range) in &mesh.slot_ranges {
                            let key = textures.get(*slot as usize).copied().unwrap_or(0);
                            if let Some(group) = paint.group(key) {
                                pass.set_bind_group(1, group, &[*offset]);
                            }
                            // What is in view of the slot's part.
                            seen.faces.each(triangles.count, |run| {
                                let run = run.start.max(range.start)..run.end.min(range.end);
                                if run.start < run.end {
                                    stats.triangles(run.end - run.start, 1);
                                    pass.draw_indexed(run, 0, 0..1);
                                }
                            });
                        }
                    }
                    _ => seen.faces.each(triangles.count, |run| {
                        stats.triangles(run.end - run.start, 1);
                        pass.draw_indexed(run, 0, 0..1);
                    }),
                }
            }
            MeshPart::WideEdges => {
                if let (Some(edges), Some(bound)) = (
                    mesh.edges.as_ref().filter(|_| draw.edges),
                    mesh.wide_edges.as_ref(),
                ) && !seen.edges.is_none()
                {
                    pass.set_bind_group(1, placements, &[*offset]);
                    pass.set_bind_group(2, bound, &[]);
                    // One instance an edge: a chunk's edges are a run of
                    // instances.
                    seen.edges.each(edges.count, |run| {
                        let run = run.start / 2..run.end / 2;
                        stats.triangles(6, run.end - run.start);
                        pass.draw(0..6, run);
                    });
                }
            }
            MeshPart::Edges => {
                if let Some(edges) = mesh
                    .edges
                    .as_ref()
                    .filter(|_| draw.edges && mesh.wide_edges.is_none())
                    .filter(|_| !seen.edges.is_none())
                {
                    pass.set_bind_group(1, placements, &[*offset]);
                    pass.set_vertex_buffer(0, mesh.hot.slice(..));
                    pass.set_index_buffer(edges.buffer.slice(..), wgpu::IndexFormat::Uint32);
                    seen.edges.each(edges.count, |run| {
                        stats.lines(run.end - run.start);
                        pass.draw_indexed(run, 0, 0..1);
                    });
                }
            }
            MeshPart::Points => {
                if draw.points.is_some() && seen.points {
                    pass.set_bind_group(1, placements, &[*offset]);
                    pass.set_vertex_buffer(0, mesh.hot.slice(..));
                    pass.draw(0..6, 0..mesh.vertex_count);
                    stats.triangles(6, mesh.vertex_count);
                }
            }
        }
    }
}

/// Records every enabled stage of `frame` into `encoder`, each pass
/// begun only when it has something to draw (or must clear or finish
/// the picture).
pub(crate) fn record_frame(frame: &Frame<'_>, encoder: &mut wgpu::CommandEncoder) -> FrameStats {
    let mut stats = FrameStats::default();
    let facts = frame.facts();
    let target = frame.target;
    for kind in Pass::ALL {
        let stages: Vec<&dyn Stage> = STAGES
            .iter()
            .copied()
            .filter(|s| s.pass() == kind && s.enabled(&facts))
            .collect();
        if stages.is_empty() && !kind.always() {
            continue;
        }
        let mut pass = target.begin(encoder, kind);
        stats.passes += 1;
        pass.set_bind_group(0, frame.frame_group, &[]);
        for stage in stages {
            // Named for GPU debugging tools.
            pass.insert_debug_marker(stage.name());
            stage.record(frame, &mut pass, &mut stats);
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every combination of the facts, from the bits of a number.
    fn every_combination() -> impl Iterator<Item = FrameFacts> {
        (0u32..1 << 12).map(|bits| {
            let on = |i: u32| bits & (1 << i) != 0;
            FrameFacts {
                show_faces: on(0),
                show_cavity: on(1),
                show_grid: on(2),
                shadows: on(3),
                faces: on(4),
                selected_faces: on(5),
                selection_outline: on(6),
                edges: on(7),
                points: on(8),
                overlay: on(9),
                on_top: on(10),
                lines_placed: on(11),
            }
        })
    }

    fn enabled(facts: &FrameFacts) -> Vec<&'static str> {
        STAGES
            .iter()
            .filter(|s| s.enabled(facts))
            .map(|s| s.name())
            .collect()
    }

    #[test]
    fn the_stages_run_in_drawing_order_and_their_passes_never_go_back() {
        let names: Vec<&str> = STAGES.iter().map(|s| s.name()).collect();
        assert_eq!(
            names,
            [
                "backdrop",
                "surfaces",
                "screen effects",
                "depth behind lines",
                "lines",
                "overlay",
                "on top"
            ]
        );
        let order = |pass: Pass| Pass::ALL.iter().position(|p| *p == pass);
        for pair in STAGES.windows(2) {
            assert!(order(pair[0].pass()) <= order(pair[1].pass()));
        }
    }

    #[test]
    fn each_stage_draws_exactly_when_it_has_something_to_draw() {
        for facts in every_combination() {
            let on = enabled(&facts);
            let has = |name| on.contains(&name);
            assert!(has("backdrop"), "{facts:?}");
            let surfaces = facts.show_faces && facts.faces;
            assert_eq!(has("surfaces"), surfaces, "{facts:?}");
            // Cavity and the outline only on surfaces that are drawn.
            let outline = facts.selection_outline && facts.selected_faces;
            assert_eq!(
                has("screen effects"),
                surfaces && (facts.show_cavity || outline),
                "{facts:?}"
            );
            // The surfaces again, pushed back, only for what lies on
            // them: edges, dots and the overlay.
            assert_eq!(
                has("depth behind lines"),
                surfaces && (facts.lines_placed || facts.overlay),
                "{facts:?}"
            );
            assert_eq!(
                has("lines"),
                facts.show_grid || facts.shadows || facts.edges,
                "{facts:?}"
            );
            assert_eq!(has("overlay"), facts.overlay || facts.points, "{facts:?}");
            assert_eq!(has("on top"), facts.on_top, "{facts:?}");
        }
    }

    #[test]
    fn an_empty_scene_draws_only_the_backdrop_and_the_grid() {
        let empty = FrameFacts {
            show_faces: true,
            show_grid: true,
            ..FrameFacts::default()
        };
        assert_eq!(enabled(&empty), ["backdrop", "lines"]);
        // With cavity and an outline asked for, still nothing over the
        // view: there are no surfaces.
        let asked = FrameFacts {
            show_cavity: true,
            selection_outline: true,
            ..empty
        };
        assert_eq!(enabled(&asked), ["backdrop", "lines"]);
        // Without the grid, the backdrop alone.
        assert_eq!(
            enabled(&FrameFacts {
                show_grid: false,
                ..empty
            }),
            ["backdrop"]
        );
    }

    #[test]
    fn a_scene_of_only_cutters_draws_their_edges_and_no_surfaces() {
        // A cutter is drawn as edges only (decision 0135).
        let cutters = FrameFacts {
            show_faces: true,
            show_cavity: true,
            edges: true,
            ..FrameFacts::default()
        };
        assert_eq!(enabled(&cutters), ["backdrop", "lines"]);
    }

    #[test]
    fn the_first_and_last_passes_are_always_begun() {
        assert!(Pass::Scene.always());
        assert!(!Pass::ScreenEffects.always());
        assert!(!Pass::LineDepth.always());
        assert!(Pass::Lines.always());
    }

    #[test]
    fn surfaces_are_drawn_again_behind_lines_only_when_something_lies_on_them() {
        // A shaded scene with the grid: once.
        let plain = FrameFacts {
            show_faces: true,
            show_grid: true,
            shadows: true,
            faces: true,
            selected_faces: true,
            selection_outline: true,
            show_cavity: true,
            on_top: true,
            ..FrameFacts::default()
        };
        assert!(!enabled(&plain).contains(&"depth behind lines"));
        // With edges, dots or the overlay: again, pushed back.
        for with in [
            FrameFacts {
                edges: true,
                lines_placed: true,
                ..plain
            },
            FrameFacts {
                points: true,
                lines_placed: true,
                ..plain
            },
            FrameFacts {
                overlay: true,
                ..plain
            },
            // Edges or dots placed but out of view just now (decision
            // 0316): still, so that the depth the grid and axes are
            // hidden behind doesn't change as they come into view.
            FrameFacts {
                show_grid: true,
                lines_placed: true,
                ..plain
            },
        ] {
            let on = enabled(&with);
            let at = |name| on.iter().position(|n| *n == name);
            assert!(at("depth behind lines").is_some(), "{with:?}");
            // After the screen effects, which read the surfaces' own
            // picture, and before anything drawn over them.
            assert!(at("screen effects") < at("depth behind lines"));
            assert!(at("depth behind lines") < at("lines").or(at("overlay")));
        }
        // A wireframe has no surfaces to push back.
        let wires = FrameFacts {
            show_faces: false,
            edges: true,
            lines_placed: true,
            ..plain
        };
        // Nor has a frame whose surfaces are all out of view.
        let away = FrameFacts {
            faces: false,
            lines_placed: true,
            ..plain
        };
        assert!(!enabled(&away).contains(&"depth behind lines"));
        assert!(!enabled(&wires).contains(&"depth behind lines"));
    }
}
