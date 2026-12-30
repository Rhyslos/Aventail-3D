//! Leaving out what can't be seen (the viewport overhaul, milestone 3,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)).
//!
//! Before a frame is recorded, each object's box (and, for a heavy mesh,
//! each chunk's, see `chunks`) is tested against what the view shows: a
//! box wholly outside one side of the view sends nothing to the GPU. A
//! pick is tested the same way against the one pixel under the mouse.
//!
//! **Nothing in view may ever be left out**, so every test errs towards
//! drawing: a box is taken as far as what's drawn round it reaches (half
//! an edge's or a dot's width in pixels, an outline's width in the
//! world), a pixel further, and further still by more than the GPU's
//! arithmetic can differ from the processor's. A box that can't be
//! tested (a position that isn't a real number) is always drawn.

use crate::chunks::Chunk;
use crate::frame::FrameSetup;
use crate::mesh_draw::MeshDraw;
use crate::renderer::GpuMesh;
use glam::{Mat4, Vec4};
use mesh::Bounds;
use std::ops::Range;

/// How much the GPU's result for a vertex may differ from the
/// processor's, as a share of the sizes of the numbers added up for it:
/// about eighty times a 32-bit float's precision.
const ROUNDING: f32 = 1e-5;

/// What a frame (or a pick) shows: the transform from the world into it,
/// and how big a pixel is there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Volume {
    clip: Mat4,
    /// `clip` with every number made positive, for the rounding.
    sizes: Mat4,
    /// A pixel's width and height, where the view is 2 wide and 2 high.
    pixel: [f32; 2],
}

/// How far what is drawn reaches past the box of its vertices.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Reach {
    /// On screen, in pixels: half an edge's or a dot's width.
    pub(crate) pixels: f32,
    /// In the world, in centimetres: an outline's width.
    pub(crate) world: f32,
}

/// How much of a box a view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    /// None of it: wholly past one side of the view.
    Outside,
    /// Maybe some of it.
    Partly,
    /// All of it.
    Inside,
}

fn sizes_of(matrix: &Mat4) -> Mat4 {
    Mat4::from_cols(
        matrix.x_axis.abs(),
        matrix.y_axis.abs(),
        matrix.z_axis.abs(),
        matrix.w_axis.abs(),
    )
}

impl Volume {
    /// What a view drawn with `view_projection` into an image of `size`
    /// pixels shows.
    pub(crate) fn of_view(view_projection: Mat4, size: [u32; 2]) -> Self {
        Self {
            clip: view_projection,
            sizes: sizes_of(&view_projection),
            pixel: size.map(|s| 2.0 / s.max(1) as f32),
        }
    }

    /// What a pick's one-pixel image shows: `pick_matrix` is the camera
    /// narrowed to the pixel under the mouse (`pick::pick_matrix`).
    pub(crate) fn of_pixel(pick_matrix: Mat4) -> Self {
        Self {
            clip: pick_matrix,
            sizes: sizes_of(&pick_matrix),
            // The whole pixel is kept, though only its middle is read.
            pixel: [0.0; 2],
        }
    }

    /// How much of `bounds`, a box in a mesh's own space placed by
    /// `model`, can be seen, with what is drawn round it reaching
    /// `reach` further. Without a box, or with numbers that aren't real,
    /// it can't be told: [`Seen::Partly`].
    pub(crate) fn seen(&self, model: &Mat4, bounds: Option<Bounds>, reach: Reach) -> Seen {
        let Some(bounds) = bounds else {
            return Seen::Partly;
        };
        if !(reach.pixels.is_finite() && reach.world.is_finite()) {
            return Seen::Partly;
        }
        // What reaches out in the world is boxed there, upright.
        if reach.world != 0.0 {
            let corners = bounds.corners().map(|c| model.transform_point3(c));
            if corners.iter().any(|c| !c.is_finite()) {
                return Seen::Partly;
            }
            let Some(world) = Bounds::around(corners) else {
                return Seen::Partly;
            };
            // A little further than asked, for the rounding of the box.
            let grow = glam::Vec3::splat(reach.world.abs())
                + (world.min.abs().max(world.max.abs()) + reach.world.abs()) * ROUNDING;
            let grown = Bounds {
                min: world.min - grow,
                max: world.max + grow,
            };
            let on_screen = Reach {
                pixels: reach.pixels,
                world: 0.0,
            };
            return self.seen(&Mat4::IDENTITY, Some(grown), on_screen);
        }
        // The view's sides, a pixel further out than what is drawn
        // reaches: a vertex is snapped to a part of a pixel, and a line
        // is a pixel wide.
        let past = |pixel: f32| 1.0 + (reach.pixels.abs() + 1.0) * pixel;
        let (wide, high) = (past(self.pixel[0]), past(self.pixel[1]));
        let model_sizes = sizes_of(model);
        // Whether every corner is past each of the six sides.
        let mut outside = [true; 6];
        let mut inside = true;
        for corner in bounds.corners() {
            let at = self.clip * (*model * corner.extend(1.0));
            // How big the numbers added up for it are: the GPU's result
            // can differ from this one by a small share of them.
            let sizes: Vec4 = self.sizes * (model_sizes * corner.abs().extend(1.0));
            // Each side as a number that is negative past it.
            let sides = [
                (at.x + wide * at.w, sizes.x + wide * sizes.w),
                (wide * at.w - at.x, sizes.x + wide * sizes.w),
                (at.y + high * at.w, sizes.y + high * sizes.w),
                (high * at.w - at.y, sizes.y + high * sizes.w),
                (at.z, sizes.z),
                (at.w - at.z, sizes.w + sizes.z),
            ];
            for (i, (side, size)) in sides.into_iter().enumerate() {
                // A number that isn't real is never past a side.
                if side.is_nan() || side >= -size * ROUNDING {
                    outside[i] = false;
                }
                if side.is_nan() || side < 0.0 {
                    inside = false;
                }
            }
        }
        if outside.contains(&true) {
            Seen::Outside
        } else if inside {
            Seen::Inside
        } else {
            Seen::Partly
        }
    }
}

/// The part of an image a screen effect is worked out for, in pixels:
/// from `low` up to but not including `high` (x, y).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) low: [u32; 2],
    pub(crate) high: [u32; 2],
}

impl Area {
    /// The whole of an image of `size` pixels.
    pub(crate) fn whole(size: [u32; 2]) -> Self {
        Self {
            low: [0; 2],
            high: size,
        }
    }

    /// How many pixels it has.
    pub(crate) fn pixels(&self) -> u64 {
        let across = |i: usize| u64::from(self.high[i].saturating_sub(self.low[i]));
        across(0) * across(1)
    }

    /// The smallest area holding both.
    pub(crate) fn with(self, other: Self) -> Self {
        Self {
            low: [0, 1].map(|i| self.low[i].min(other.low[i])),
            high: [0, 1].map(|i| self.high[i].max(other.high[i])),
        }
    }
}

impl Volume {
    /// The part of an image of `size` pixels that `bounds`, a box in a
    /// mesh's own space placed by `model`, can cover, `reach` pixels
    /// further out each way. The whole image when it can't be told: no
    /// box, a corner beside or behind the camera, numbers that aren't
    /// real.
    pub(crate) fn covers(
        &self,
        model: &Mat4,
        bounds: Option<Bounds>,
        size: [u32; 2],
        reach: f32,
    ) -> Area {
        let whole = Area::whole(size);
        let Some(bounds) = bounds else {
            return whole;
        };
        let model_sizes = sizes_of(model);
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        for corner in bounds.corners() {
            let at = self.clip * (*model * corner.extend(1.0));
            let sizes: Vec4 = self.sizes * (model_sizes * corner.abs().extend(1.0));
            // Only a corner well in front of the camera has a place on
            // screen.
            if !(at.is_finite() && sizes.is_finite() && at.w > sizes.w * 1e-3 && at.w > 0.0) {
                return whole;
            }
            for (i, (place, extent)) in [(at.x, sizes.x), (-at.y, sizes.y)].into_iter().enumerate()
            {
                let half = size[i] as f32 * 0.5;
                let place = place / at.w;
                // What the GPU's arithmetic can differ by, and the reach.
                let off = (extent + place.abs() * sizes.w) * ROUNDING / at.w * half + reach;
                let pixel = (place + 1.0) * half;
                low[i] = low[i].min(pixel - off);
                high[i] = high[i].max(pixel + off);
            }
        }
        // Kept inside the image (a number too big becomes its end).
        let at = |i: usize, v: f32| (v.max(0.0) as u32).min(size[i]);
        Area {
            low: [0, 1].map(|i| at(i, low[i].floor())),
            high: [0, 1].map(|i| at(i, high[i].ceil())),
        }
    }
}

/// Which parts of a list (triangles or edges, in vertex numbers) are
/// drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Runs {
    /// None of it.
    #[default]
    None,
    /// All of it, in one draw.
    All,
    /// These parts, in order: chunks in view, neighbours joined.
    Some(Vec<Range<u32>>),
}

impl Runs {
    /// Whether nothing is drawn.
    pub(crate) fn is_none(&self) -> bool {
        *self == Self::None
    }

    /// Calls `each` with every part drawn of a list `count` long.
    pub(crate) fn each(&self, count: u32, mut each: impl FnMut(Range<u32>)) {
        match self {
            Self::None => {}
            Self::All => each(0..count),
            Self::Some(runs) => {
                for run in runs {
                    let run = run.start.min(count)..run.end.min(count);
                    if run.start < run.end {
                        each(run);
                    }
                }
            }
        }
    }

    /// How much of a list `count` long is drawn.
    pub(crate) fn len(&self, count: u32) -> u32 {
        let mut total = 0;
        self.each(count, |run| total += run.end - run.start);
        total
    }
}

/// What was left out of a frame, counted for its
/// [`FrameStats`](crate::FrameStats).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LeftOut {
    /// Objects with nothing of what they show in view.
    pub(crate) objects: u32,
    /// Chunks of surfaces partly in view.
    pub(crate) chunks: u32,
    /// Surface triangles, of whole objects and of chunks.
    pub(crate) triangles: u64,
}

/// Which of a chunk's two lists is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Triangles,
    Edges,
}

impl Part {
    fn of(self, chunk: &Chunk) -> &Range<u32> {
        match self {
            Self::Triangles => &chunk.triangles,
            Self::Edges => &chunk.edges,
        }
    }
}

/// The chunks' parts (their triangles or their edges, as `part` says)
/// that `volume` shows of a mesh placed by `model`, and how many chunks
/// with something to draw were left out of a mesh partly in view.
pub(crate) fn runs(
    volume: &Volume,
    model: &Mat4,
    bounds: Option<Bounds>,
    chunks: &[Chunk],
    part: Part,
    reach: Reach,
) -> (Runs, u32) {
    match volume.seen(model, bounds, reach) {
        Seen::Outside => return (Runs::None, 0),
        Seen::Inside => return (Runs::All, 0),
        Seen::Partly if chunks.len() <= 1 => return (Runs::All, 0),
        Seen::Partly => {}
    }
    let mut runs: Vec<Range<u32>> = Vec::new();
    let mut left_out = 0;
    for chunk in chunks {
        let range = part.of(chunk);
        if range.start >= range.end {
            continue;
        }
        if volume.seen(model, chunk.bounds, reach) == Seen::Outside {
            left_out += 1;
            continue;
        }
        match runs.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => runs.push(range.clone()),
        }
    }
    if left_out == 0 {
        (Runs::All, 0)
    } else if runs.is_empty() {
        (Runs::None, left_out)
    } else {
        (Runs::Some(runs), left_out)
    }
}

/// What of one placed object a frame draws.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct InView {
    /// Its surface's triangles.
    pub(crate) faces: Runs,
    /// Its edges.
    pub(crate) edges: Runs,
    /// Whether those edges have dark rims ([`edge_rims`]).
    pub(crate) edge_rims: bool,
    /// Every point as a dot.
    pub(crate) points: bool,
    /// Its outline shell (decision 0201).
    pub(crate) outline: bool,
    /// Whether its surface is drawn from the mesh's simplified copy
    /// (decision 0316): `faces` are then runs of that copy's triangles.
    pub(crate) simplified: bool,
}

/// Whether a frame drawn with `setup` into an image of `size` pixels
/// draws `draw`'s surface from `mesh`'s simplified copy (decision 0316):
/// only when there is one, nothing is drawn on the surface (edges, dots,
/// an outline shell, or what the overlay shows of an object being worked
/// on), and the copy's own edges (the cells of the grid it was merged
/// on) would be under [`FrameSetup::simplified_below`] pixels apart
/// everywhere on it.
pub(crate) fn from_afar(
    setup: &FrameSetup,
    size: [u32; 2],
    draw: &MeshDraw,
    mesh: &GpuMesh,
    has_shell: bool,
) -> bool {
    let Some(below) = setup.simplified_below.filter(|below| below.is_finite()) else {
        return false;
    };
    let plain = setup.show_faces
        && draw.faces
        && !draw.full_detail
        && !draw.edges
        && draw.points.is_none()
        && !(has_shell && draw.outline.is_some());
    let (Some(copy), Some(bounds)) = (mesh.simplified.as_ref().filter(|_| plain), mesh.bounds)
    else {
        return false;
    };
    let view = &setup.frame.view_projection;
    crate::simplified::spacing_on_screen(view, size, &draw.model, bounds, copy.cell)
        .is_some_and(|spacing| spacing < below)
}

/// Whether `draw`'s edges, `count` of them in view, get dark rims in an
/// image of `size` pixels (decision 0372). Not where they lie so close
/// together everywhere that the shader fades their rims out (`rim_fade`),
/// nor where there are so many that they nearly do: then only the cost
/// would be left, which on a heavy shape is as much as its edges'.
fn edge_rims(
    setup: &FrameSetup,
    size: [u32; 2],
    draw: &MeshDraw,
    mesh: &GpuMesh,
    count: u32,
) -> bool {
    let rims = setup.rims.sane();
    let room = u64::from(size[0]) * u64::from(size[1]) / PIXELS_AN_EDGE;
    if rims.edges <= 0.0 || u64::from(count) > room {
        return false;
    }
    let Some(bounds) = mesh.bounds else {
        return true;
    };
    let wide = 2.0 * rims.edges.max(rims.dots) + setup.edge_width();
    let view = &setup.frame.view_projection;
    crate::simplified::spacing_on_screen(view, size, &draw.model, bounds, mesh.edge_length)
        .is_none_or(|spacing| spacing > 2.0 * wide)
}

/// The fewest pixels of the view for each edge that has a rim: with edges
/// ten pixels apart, front and back, their rims are a fifth as strong as
/// they get.
const PIXELS_AN_EDGE: u64 = 25;

/// What a frame drawn with `setup` into an image of `size` pixels draws
/// of `draw`'s `mesh` (with an outline shell or not), leaving out what
/// `volume` doesn't show; without a volume, everything the object shows.
/// Counts what is left out.
pub(crate) fn in_view(
    volume: Option<&Volume>,
    setup: &FrameSetup,
    size: [u32; 2],
    draw: &MeshDraw,
    mesh: &GpuMesh,
    has_shell: bool,
    left_out: &mut LeftOut,
) -> InView {
    // From afar, the surface is the simplified copy's: its triangles,
    // its chunks and its box.
    let simplified = mesh
        .simplified
        .as_ref()
        .filter(|_| from_afar(setup, size, draw, mesh, has_shell));
    let (triangles, bounds, chunks) = match simplified {
        Some(copy) => (copy.triangles.count, copy.bounds, &copy.chunks),
        None => (
            mesh.triangles.as_ref().map_or(0, |t| t.count),
            mesh.bounds,
            &mesh.chunks,
        ),
    };
    let wants_faces = setup.show_faces && draw.faces && triangles > 0;
    let wants_edges = draw.edges && mesh.edges.is_some();
    let outline = draw.outline.filter(|(_, width)| *width > 0.0);
    let wants_outline = setup.show_faces && draw.faces && has_shell && outline.is_some();
    let edge_count = mesh.edges.as_ref().map_or(0, |edges| edges.count / 2);
    let Some(volume) = volume else {
        let all = |wanted: bool| if wanted { Runs::All } else { Runs::None };
        return InView {
            faces: all(wants_faces),
            edges: all(wants_edges),
            edge_rims: wants_edges && edge_rims(setup, size, draw, mesh, edge_count),
            points: draw.points.is_some(),
            outline: wants_outline,
            simplified: simplified.is_some() && wants_faces,
        };
    };
    let rims = setup.rims.sane();
    let on_screen = |pixels: f32| Reach { pixels, world: 0.0 };
    let whole = |reach: Reach| volume.seen(&draw.model, mesh.bounds, reach) != Seen::Outside;
    let mut seen = InView {
        simplified: simplified.is_some() && wants_faces,
        ..InView::default()
    };
    if wants_faces {
        let (faces, chunks) = runs(
            volume,
            &draw.model,
            bounds,
            chunks,
            Part::Triangles,
            Reach::default(),
        );
        left_out.chunks += chunks;
        left_out.triangles += u64::from((triangles - faces.len(triangles)) / 3);
        seen.faces = faces;
    }
    if wants_edges {
        // A strip reaches half its width to each side, and with the finer
        // finish its fringe past that (without samples it has half a
        // pixel's, well within the pixel every box is taken further); the
        // GPU's own lines are a pixel wide.
        let fringe = crate::frame::strip_fringe(setup.frame.look.finish, 4);
        let reach = on_screen((setup.edge_width() * 0.5 + rims.edges + fringe).max(1.0));
        seen.edges = runs(
            volume,
            &draw.model,
            mesh.bounds,
            &mesh.chunks,
            Part::Edges,
            reach,
        )
        .0;
        let count = seen.edges.len(edge_count * 2) / 2;
        seen.edge_rims = !seen.edges.is_none() && edge_rims(setup, size, draw, mesh, count);
    }
    if let Some((_, size)) = draw.points {
        seen.points = whole(on_screen(size * 0.5 + rims.dots));
    }
    if let Some((_, width)) = outline.filter(|_| wants_outline) {
        seen.outline = whole(Reach {
            pixels: 0.0,
            world: width,
        });
    }
    let wanted = wants_faces || wants_edges || draw.points.is_some() || wants_outline;
    let nothing = seen.faces.is_none() && seen.edges.is_none() && !seen.points && !seen.outline;
    if wanted && nothing {
        left_out.objects += 1;
    }
    seen
}

#[cfg(test)]
mod tests;
