//! A frame as a fixed list of stages (the viewport overhaul, decision
//! 0316): each says whether it has anything to draw this frame and
//! records its draws, and [`STAGES`] runs them in order. Consecutive
//! stages that draw into the same images share a render pass.

use crate::cull::{Area, InView};
use crate::frame::FrameSetup;
use crate::glow::GlowImages;
use crate::kept::{KeptImage, SurfacePlan};
use crate::mesh_draw::MeshDraw;
use crate::paint_textures::PaintTextures;
use crate::pipelines::{PipelineKind, PipelineSet};
use crate::renderer::{GpuMesh, GpuOutline, ViewportTarget};
use crate::soft::SoftImages;
use crate::upload::Pieces;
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
    /// Draws over the whole view (the backdrop, the grid) or over all of
    /// it that objects cover (the screen effects), and over the small
    /// images that soft corners and glow are worked out in.
    pub whole_view_draws: u32,
    /// Pixels times samples those draws cover.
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
    /// Triangles of objects' surfaces sent (their faces and outline
    /// shells), each time they are sent: twice in a frame that draws
    /// them again as the depth behind its lines (decision 0318), and
    /// none in a frame that puts kept surfaces back.
    pub surface_triangles: u64,
    /// Objects whose surface was drawn from the simplified copy of a
    /// heavy mesh seen from afar (decision 0316).
    pub simplified_objects: u32,
    /// The frame put back the surfaces kept from the view's earlier
    /// frames instead of drawing them (decision 0316).
    pub surfaces_put_back: bool,
    /// The frame kept a copy of its surfaces for the frames after it.
    pub surfaces_kept: bool,
    /// Bytes of images copied on the GPU: surfaces kept or put back.
    pub copied_bytes: u64,
}

impl FrameStats {
    /// A draw of `vertices` vertices, `instances` times, as triangles.
    fn triangles(&mut self, vertices: u32, instances: u32) {
        self.draws += 1;
        self.vertices += u64::from(vertices) * u64::from(instances);
        self.triangles += u64::from(vertices / 3) * u64::from(instances);
    }

    /// A draw of `vertices` vertices of an object's surface.
    fn surface(&mut self, vertices: u32) {
        self.triangles(vertices, 1);
        self.surface_triangles += u64::from(vertices / 3);
    }

    /// A draw of `vertices` vertices as one-pixel lines.
    fn lines(&mut self, vertices: u32) {
        self.draws += 1;
        self.vertices += u64::from(vertices);
        self.lines += u64::from(vertices / 2);
    }

    /// A draw over the whole of `target`.
    fn whole_view(&mut self, target: &ViewportTarget, vertices: u32) {
        self.view_part(target, vertices, Area::whole(target.size()));
    }

    /// A draw over `area` of a small image of one sample a pixel.
    pub(crate) fn small_view(&mut self, area: Area) {
        self.triangles(3, 1);
        self.whole_view_draws += 1;
        self.whole_view_samples += area.pixels();
    }

    /// A draw over `area` of `target`.
    fn view_part(&mut self, target: &ViewportTarget, vertices: u32, area: Area) {
        self.triangles(vertices, 1);
        self.whole_view_draws += 1;
        self.whole_view_samples += area.pixels() * u64::from(target.samples());
    }
}

/// The overlay's buffers on the GPU.
#[derive(Debug, Default)]
pub(crate) struct OverlayBuffers {
    pub(crate) tints: Pieces,
    pub(crate) lines: Pieces,
    pub(crate) dots: Pieces,
    pub(crate) on_top: Pieces,
    /// Whether any of its points or lines has a rim.
    pub(crate) rims: bool,
}

impl OverlayBuffers {
    /// The bytes it takes on the graphics card.
    pub(crate) fn bytes(&self) -> u64 {
        self.tints.bytes() + self.lines.bytes() + self.dots.bytes() + self.on_top.bytes()
    }

    /// Whether some of it isn't there: the card had no room for it.
    pub(crate) fn cut_short(&self) -> bool {
        self.tints.cut_short || self.lines.cut_short || self.dots.cut_short || self.on_top.cut_short
    }
}

/// Everything a frame's stages read.
pub(crate) struct Frame<'a> {
    pub(crate) setup: &'a FrameSetup,
    /// The pipelines for its image's samples.
    pub(crate) pipelines: &'a PipelineSet,
    pub(crate) frame_group: &'a wgpu::BindGroup,
    pub(crate) meshes: &'a HashMap<u64, GpuMesh>,
    pub(crate) outlines: &'a HashMap<u64, GpuOutline>,
    /// The view's objects, each with its placement's offset.
    pub(crate) draws: &'a [(MeshDraw, u32)],
    /// What of each of them is in view, in the same order.
    pub(crate) in_view: &'a [InView],
    /// The part of the image the screen effects can change anything in.
    pub(crate) effects: Area,
    /// How far past their width strips reach to fade their own sides;
    /// 0 where they don't.
    pub(crate) fringe: f32,
    /// The placements' bind group.
    pub(crate) placements: Option<&'a wgpu::BindGroup>,
    pub(crate) paint: &'a PaintTextures,
    pub(crate) axes: &'a Pieces,
    pub(crate) overlay: &'a OverlayBuffers,
    pub(crate) target: &'a ViewportTarget,
    /// Whether the surfaces are drawn, kept or put back (decision 0316).
    pub(crate) plan: SurfacePlan,
    /// The view's kept image, in a frame that keeps or puts back.
    pub(crate) kept: Option<&'a KeptImage>,
    /// Soft corners' small images, in a frame that draws them.
    pub(crate) soft: Option<&'a SoftImages>,
    /// The glow's, in a frame that draws it.
    pub(crate) glow: Option<&'a GlowImages>,
}

/// What decides which stages draw, worked out once a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FrameFacts {
    pub(crate) show_faces: bool,
    pub(crate) show_cavity: bool,
    /// Soft corners are on.
    pub(crate) soft_corners: bool,
    /// A surface in view has a painted glow, shown in a preview that
    /// spreads it.
    pub(crate) glows: bool,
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
    /// The surfaces are put back from the view's kept image, not drawn
    /// (decision 0316).
    pub(crate) put_back: bool,
    /// The depth kept beside them isn't the one this frame needs: the
    /// surfaces are drawn again as depth alone.
    pub(crate) depth_again: bool,
}

impl FrameFacts {
    /// Whether surfaces show at all.
    fn surfaces(&self) -> bool {
        self.show_faces && self.faces
    }

    /// Whether soft corners are worked out this frame: not beside kept
    /// surfaces, which hold them already.
    pub(crate) fn draws_soft_corners(&self) -> bool {
        self.soft_corners && self.surfaces() && !self.put_back
    }

    /// Whether glow is, likewise.
    pub(crate) fn draws_glow(&self) -> bool {
        self.glows && self.surfaces() && !self.put_back
    }

    /// Whether something lies on the surfaces that needs them pushed
    /// back in the depth image: edges, dots or the overlay (decision
    /// 0318). By the edges and dots placed, in view or not: the grid and
    /// the axes are hidden behind that depth too, and mustn't change as
    /// an object with edges comes into view.
    pub(crate) fn lines_on_surfaces(&self) -> bool {
        self.surfaces() && (self.lines_placed || self.overlay)
    }
}

impl Frame<'_> {
    /// The facts the stages decide by.
    pub(crate) fn facts(&self) -> FrameFacts {
        let mut facts = FrameFacts {
            show_faces: self.setup.show_faces,
            show_cavity: self.setup.show_cavity,
            soft_corners: self.setup.soft_corners,
            show_grid: self.setup.show_grid,
            shadows: self.setup.frame.look.shadow_count > 0,
            selection_outline: self.setup.selection_width() > 0.0,
            overlay: !(self.overlay.tints.is_empty()
                && self.overlay.lines.is_empty()
                && self.overlay.dots.is_empty()),
            on_top: !self.overlay.on_top.is_empty(),
            put_back: self.plan.puts_back(),
            depth_again: matches!(self.plan, SurfacePlan::PutBack { depth_again: true }),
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
                facts.glows |= self.setup.glow && self.glows(draw, mesh);
            }
            // An outline can reach into view from a surface outside it.
            facts.faces |= seen.outline;
            facts.edges |= draw.edges && mesh.edges.is_some() && !seen.edges.is_none();
            facts.points |= draw.points.is_some() && seen.points;
            facts.lines_placed |= (draw.edges && mesh.edges.is_some()) || draw.points.is_some();
        }
        facts
    }

    /// Whether `draw`'s surface gives off light that spreads: painted, in
    /// the Realistic or a Godot preview, with a glow map on it.
    fn glows(&self, draw: &MeshDraw, mesh: &GpuMesh) -> bool {
        let crate::SurfaceDraw::Painted {
            textures,
            preview,
            glow,
            ..
        } = draw.surface
        else {
            return false;
        };
        preview.spreads_glow()
            && glow > 0.0
            && mesh.slot_ranges.iter().any(|(slot, _)| {
                let key = textures.get(*slot as usize).copied().unwrap_or(0);
                self.paint.has(key, crate::PaintMap::Glow)
            })
    }
}

/// Which images a stage draws into: stages of one kind share a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    /// Colour, facing and depth, cleared first.
    Scene,
    /// Colour alone, reading the facing image.
    ScreenEffects,
    /// Depth alone, cleared first: what the lines are hidden behind, or
    /// the surfaces' own depth again beside kept surfaces.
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
    /// clears the images (unless kept surfaces are put back in their
    /// place) and the last finishes the picture.
    pub(crate) fn always(self, facts: &FrameFacts) -> bool {
        match self {
            Self::Scene => !facts.put_back,
            Self::Lines => true,
            Self::ScreenEffects | Self::LineDepth => false,
        }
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
/// Cavity and the selection's outline, read from the facing image and laid
/// on in one draw, over the part of the view that objects cover.
pub(crate) struct ScreenEffects;
/// The spread glow of painted surfaces, laid over the picture (`glow`).
pub(crate) struct GlowOver;
/// The surfaces again as depth alone, pushed a little back, when edges,
/// dots or the overlay are to lie on them (decision 0318).
pub(crate) struct BehindLines;
/// The surfaces again as depth alone, where they are: beside kept
/// surfaces whose depth was last pushed back for lines that are gone
/// now (decision 0316).
pub(crate) struct OwnDepth;
/// The grid (and soft shadows), the axes and objects' edges.
pub(crate) struct Lines;
/// The overlay's tints and lines, every point as a dot, and the overlay's points
/// and lines, all hidden behind surfaces in front.
pub(crate) struct Overlay;
/// Helpers that run through shapes, drawn over everything.
pub(crate) struct OnTop;

/// The stages, in drawing order.
pub(crate) const STAGES: [&dyn Stage; 9] = [
    &Backdrop,
    &Surfaces,
    &ScreenEffects,
    &GlowOver,
    &BehindLines,
    &OwnDepth,
    &Lines,
    &Overlay,
    &OnTop,
];

/// Sets `kind`'s pipeline, if the GPU can run it.
pub(crate) fn use_pipeline(
    frame: &Frame<'_>,
    pass: &mut wgpu::RenderPass<'_>,
    kind: PipelineKind,
) -> bool {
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
    fn enabled(&self, facts: &FrameFacts) -> bool {
        !facts.put_back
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
        !facts.put_back && facts.surfaces()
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
        stats.surface(shell.triangles.count);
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
        // Beside kept surfaces the depth stands, unless it is the
        // surfaces' own from a frame without lines.
        facts.lines_on_surfaces() && (!facts.put_back || facts.depth_again)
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

impl Stage for OwnDepth {
    fn name(&self) -> &'static str {
        "own depth again"
    }
    fn pass(&self) -> Pass {
        Pass::LineDepth
    }
    // Kept surfaces whose depth was pushed back for edges, dots or the
    // overlay, in a frame that has none of them any more: the grid and
    // the axes are hidden behind the surfaces where they are, so those
    // are drawn again as depth alone, unpushed. Still far less than the
    // whole frame.
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.put_back && facts.depth_again && facts.surfaces() && !facts.lines_on_surfaces()
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if use_pipeline(frame, pass, PipelineKind::MeshFacesDepth) {
            draw_meshes(frame, pass, MeshPart::Faces, stats);
        }
        if use_pipeline(frame, pass, PipelineKind::MeshOutlineDepth) {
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
        !facts.put_back
            && facts.surfaces()
            && (facts.show_cavity
                || facts.soft_corners
                || (facts.selection_outline && facts.selected_faces))
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        let area = frame.effects;
        // Soft corners' shade is laid on in the same draw, which then
        // reads the depth image as well.
        let (kind, images) = match frame.soft {
            Some(soft) => (PipelineKind::ScreenEffectsSoft, soft.finished()),
            None => (
                PipelineKind::ScreenEffects,
                frame.target.screen_bind_group(),
            ),
        };
        if area.pixels() == 0 || !use_pipeline(frame, pass, kind) {
            return;
        }
        // Which of the others are on is in the frame's uniforms.
        pass.set_bind_group(1, images, &[]);
        let [x, y] = area.low;
        pass.set_scissor_rect(x, y, area.high[0] - x, area.high[1] - y);
        pass.draw(0..3, 0..1);
        stats.view_part(frame.target, 3, area);
    }
}

impl Stage for GlowOver {
    fn name(&self) -> &'static str {
        "glow"
    }
    fn pass(&self) -> Pass {
        Pass::ScreenEffects
    }
    fn enabled(&self, facts: &FrameFacts) -> bool {
        facts.draws_glow()
    }
    fn record(&self, frame: &Frame<'_>, pass: &mut wgpu::RenderPass<'_>, stats: &mut FrameStats) {
        if let Some(spread) = frame.glow.and_then(GlowImages::finished)
            && use_pipeline(frame, pass, PipelineKind::GlowOver)
        {
            // Over all of the view: glow reaches past what gives it off.
            let [width, height] = frame.target.size();
            pass.set_scissor_rect(0, 0, width, height);
            pass.set_bind_group(1, spread, &[]);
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
        // The axes: strips where lines fade their own sides, otherwise
        // the GPU's own lines, a pixel wide either way.
        for axes in frame.axes.list.iter().filter(|_| setup.show_grid) {
            pass.set_vertex_buffer(0, axes.buffer.slice(..));
            if frame.fringe > 0.0 {
                if use_pipeline(frame, pass, PipelineKind::AxisStrips) {
                    pass.draw(0..6, 0..axes.count / 2);
                    stats.triangles(6, axes.count / 2);
                }
            } else if use_pipeline(frame, pass, PipelineKind::Lines) {
                pass.draw(0..axes.count, 0..1);
                stats.lines(axes.count);
            }
        }
        // Every edge's rim under every edge, so none cuts into another.
        if frame.in_view.iter().any(|seen| seen.edge_rims) {
            for kind in [PipelineKind::EdgeRims, PipelineKind::EdgeRimsLaid] {
                if use_pipeline(frame, pass, kind) {
                    draw_meshes(frame, pass, MeshPart::EdgeRims, stats);
                }
            }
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
        let tints = &frame.overlay.tints;
        if !tints.is_empty() && use_pipeline(frame, pass, PipelineKind::Tints) {
            for piece in &tints.list {
                pass.set_vertex_buffer(0, piece.buffer.slice(..));
                pass.draw(0..piece.count, 0..1);
                stats.triangles(piece.count, 1);
            }
        }
        // The shape's own dots lie on the lines' rims, but under the
        // lines, as ever: a point stays in sight on a seam, and so does
        // the seam.
        let rims = |pass: &mut wgpu::RenderPass<'_>, of: &Pieces, stats: &mut FrameStats| {
            if frame.overlay.rims {
                for kind in [PipelineKind::SpriteRims, PipelineKind::SpriteRimsLaid] {
                    draw_sprites(frame, pass, kind, of, stats);
                }
            }
        };
        let (lines, dots) = (&frame.overlay.lines, &frame.overlay.dots);
        rims(pass, lines, stats);
        if use_pipeline(frame, pass, PipelineKind::MeshPoints) {
            draw_meshes(frame, pass, MeshPart::Points, stats);
        }
        draw_sprites(frame, pass, PipelineKind::Sprites, lines, stats);
        rims(pass, dots, stats);
        draw_sprites(frame, pass, PipelineKind::Sprites, dots, stats);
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
        let on_top = &frame.overlay.on_top;
        if frame.overlay.rims {
            for kind in [
                PipelineKind::SpriteRimsOnTop,
                PipelineKind::SpriteRimsOnTopLaid,
            ] {
                draw_sprites(frame, pass, kind, on_top, stats);
            }
        }
        draw_sprites(frame, pass, PipelineKind::SpritesOnTop, on_top, stats);
    }
}

/// Draws the overlay's `sprites`, or their rims, as `kind` does.
fn draw_sprites(
    frame: &Frame<'_>,
    pass: &mut wgpu::RenderPass<'_>,
    kind: PipelineKind,
    sprites: &Pieces,
    stats: &mut FrameStats,
) {
    if sprites.is_empty() || !use_pipeline(frame, pass, kind) {
        return;
    }
    for piece in &sprites.list {
        pass.set_vertex_buffer(0, piece.buffer.slice(..));
        pass.draw(0..6, 0..piece.count);
        stats.triangles(6, piece.count);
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
    /// The rims round those edges, where they have any.
    EdgeRims,
    /// The edges of the others, as one-pixel lines.
    Edges,
    Points,
}

/// Draws every placed object mesh's `part`, with the pipeline set.
pub(crate) fn draw_meshes(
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
                // From afar, the simplified copy's vertices and
                // triangles (decision 0316).
                let copy = mesh.simplified.as_ref().filter(|_| seen.simplified);
                let (hot, cold, triangles, slot_ranges) = match copy {
                    Some(copy) => (
                        &copy.hot,
                        &copy.cold,
                        Some(&copy.triangles),
                        &copy.slot_ranges,
                    ),
                    None => (
                        &mesh.hot,
                        &mesh.cold,
                        mesh.triangles.as_ref(),
                        &mesh.slot_ranges,
                    ),
                };
                let Some(triangles) = triangles.filter(|_| draw.faces) else {
                    continue;
                };
                if seen.faces.is_none() {
                    continue;
                }
                pass.set_bind_group(1, placements, &[*offset]);
                pass.set_vertex_buffer(0, hot.slice(..));
                if part == MeshPart::Faces {
                    pass.set_vertex_buffer(1, cold.slice(..));
                }
                pass.set_index_buffer(triangles.buffer.slice(..), wgpu::IndexFormat::Uint32);
                match (draw.surface, paint) {
                    // Each slot's part with its own texture (decision 0177).
                    (crate::SurfaceDraw::Painted { textures, .. }, Some(paint))
                        if !slot_ranges.is_empty() =>
                    {
                        for (slot, range) in slot_ranges {
                            let key = textures.get(*slot as usize).copied().unwrap_or(0);
                            if let Some(group) = paint.group(key) {
                                pass.set_bind_group(1, group, &[*offset]);
                            }
                            // What is in view of the slot's part.
                            seen.faces.each(triangles.count, |run| {
                                let run = run.start.max(range.start)..run.end.min(range.end);
                                if run.start < run.end {
                                    stats.surface(run.end - run.start);
                                    pass.draw_indexed(run, 0, 0..1);
                                }
                            });
                        }
                    }
                    _ => seen.faces.each(triangles.count, |run| {
                        stats.surface(run.end - run.start);
                        pass.draw_indexed(run, 0, 0..1);
                    }),
                }
            }
            MeshPart::WideEdges | MeshPart::EdgeRims => {
                if let (Some(edges), Some(bound)) = (
                    mesh.edges.as_ref().filter(|_| draw.edges),
                    mesh.wide_edges.as_ref(),
                ) && !seen.edges.is_none()
                    && (part == MeshPart::WideEdges || seen.edge_rims)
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
        if stages.is_empty() && !kind.always(&facts) {
            continue;
        }
        // What the screen effects read besides the surfaces' own images:
        // worked out now, in small images of their own.
        if kind == Pass::ScreenEffects {
            if let Some(soft) = frame.soft {
                soft.record(frame, encoder, &mut stats);
            }
            if let Some(glow) = frame.glow {
                glow.record(frame, encoder, &mut stats);
            }
        }
        // The kept surfaces go under the lines: just drawn into the
        // kept image, or still there from an earlier frame.
        if kind == Pass::Lines
            && let Some(kept) = frame.kept
        {
            stats.copied_bytes += target.put_back(encoder, kept);
        }
        let mut pass = target.begin(encoder, kind, frame.kept);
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
        (0u32..1 << 16).map(|bits| {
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
                put_back: on(12),
                depth_again: on(13),
                soft_corners: on(14),
                glows: on(15),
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
                "glow",
                "depth behind lines",
                "own depth again",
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
            // Kept surfaces put back: no backdrop, surfaces or screen
            // effects are drawn (decision 0316).
            let drawn = !facts.put_back;
            assert_eq!(has("backdrop"), drawn, "{facts:?}");
            let surfaces = facts.show_faces && facts.faces;
            assert_eq!(has("surfaces"), drawn && surfaces, "{facts:?}");
            // Cavity, soft corners and the outline only on surfaces that
            // are drawn, and glow only from them.
            let outline = facts.selection_outline && facts.selected_faces;
            let effects = facts.show_cavity || facts.soft_corners || outline;
            assert_eq!(
                has("screen effects"),
                drawn && surfaces && effects,
                "{facts:?}"
            );
            assert_eq!(has("glow"), drawn && surfaces && facts.glows, "{facts:?}");
            // Their small images are worked out exactly when they are laid
            // on.
            assert_eq!(
                facts.draws_soft_corners(),
                has("screen effects") && facts.soft_corners
            );
            assert_eq!(facts.draws_glow(), has("glow"));
            // The surfaces again, pushed back, only for what lies on
            // them: edges, dots and the overlay. Beside kept surfaces,
            // only if the depth kept is the other one.
            let lines = surfaces && (facts.lines_placed || facts.overlay);
            let depth = drawn || facts.depth_again;
            assert_eq!(has("depth behind lines"), lines && depth, "{facts:?}");
            // And unpushed again, only beside kept surfaces whose depth
            // was pushed for lines that are gone.
            assert_eq!(
                has("own depth again"),
                facts.put_back && facts.depth_again && surfaces && !lines,
                "{facts:?}"
            );
            // Never both depths in one frame.
            assert!(!(has("depth behind lines") && has("own depth again")));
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
            soft_corners: true,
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
        let drawn = FrameFacts::default();
        assert!(Pass::Scene.always(&drawn));
        assert!(!Pass::ScreenEffects.always(&drawn));
        assert!(!Pass::LineDepth.always(&drawn));
        assert!(Pass::Lines.always(&drawn));
        // With kept surfaces put back, the first pass would clear them:
        // it isn't begun at all. The last still finishes the picture.
        let put_back = FrameFacts {
            put_back: true,
            ..drawn
        };
        assert!(!Pass::Scene.always(&put_back));
        assert!(Pass::Lines.always(&put_back));
    }

    #[test]
    fn a_frame_over_kept_surfaces_draws_only_what_lies_on_them() {
        // Decision 0316: hovering a polygon of a heavy shape. Cavity,
        // the outline and the surfaces are in the kept picture.
        let hover = FrameFacts {
            show_faces: true,
            show_cavity: true,
            soft_corners: true,
            glows: true,
            show_grid: true,
            faces: true,
            selected_faces: true,
            selection_outline: true,
            edges: true,
            lines_placed: true,
            overlay: true,
            put_back: true,
            ..FrameFacts::default()
        };
        assert_eq!(enabled(&hover), ["lines", "overlay"]);
        // The first highlight on a shape without edges: the depth kept
        // is the surfaces' own, so they are drawn once more as depth,
        // pushed back.
        let first = FrameFacts {
            edges: false,
            lines_placed: false,
            depth_again: true,
            ..hover
        };
        assert_eq!(enabled(&first), ["depth behind lines", "lines", "overlay"]);
        // The highlight gone again: the surfaces' own depth again.
        let gone = FrameFacts {
            overlay: false,
            ..first
        };
        assert_eq!(enabled(&gone), ["own depth again", "lines"]);
        // No surfaces in view: no depth to draw again, whatever is said.
        let empty = FrameFacts {
            faces: false,
            ..gone
        };
        assert_eq!(enabled(&empty), ["lines"]);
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
