//! The modifier stack ([decision 0142](../../../docs/decisions/0142-modifier-stack-and-remesh.md)):
//! each object has an ordered list of modifiers, non-destructive changes
//! worked out whenever its shape is shown or exported (remesh first; the
//! smoothing, decimate, deformers and generators of Phase 10 join it).
//!
//! An object's shape is worked out in this order:
//!
//! 1. its base and its recorded edits, layer by layer
//!    ([`Scene::evaluated`]: what the Points, Edges and Polygons modes
//!    edit and pick);
//! 2. its booleans (decision 0135);
//! 3. its live mirror (decision 0088);
//! 4. its modifiers, first to last, each taking the one before's result
//!    ([`Scene::final_shape`]).
//!
//! Each modifier has a kind with its settings ([`ModifierKind`]), an
//! on/off switch, and a *Show in viewport* switch: off, the viewport
//! skips it (for a heavy one while modelling) but exports and Bake into
//! shape still use it. What a modifier gives can differ between the
//! viewport and an export ([`Purpose`]): the smoothing modifier, for one,
//! has a level for each.
//!
//! The list changes only through commands ([`crate::Command::AddModifier`],
//! `ChangeModifier`, `RemoveModifier`, `MoveModifier`), so undo works. A
//! modifier that can't do its work (remesh on an open shape) passes its
//! input on unchanged, and says why ([`Scene::modifier_problems`]).
//!
//! To add a kind of modifier, see the recipe in decision 0142.

mod eval;
mod nothing_to_do;

pub use nothing_to_do::has_nothing_to_do;

pub use crate::array::ArraySettings;
pub use crate::displace::DisplaceSettings;
pub use crate::lattice::LatticeOptions;
use crate::object::{ObjectId, ObjectKind};
pub use crate::scatter::ScatterSettings;
use crate::tree::Scene;
pub use crate::wrap::{CurveBendSettings, ShrinkwrapSettings};
use glam::{Mat4, Vec3};
use mesh::Mesh;
use mesh::axis_deform::AxisDeformOptions;
use mesh::decimate::DecimateOptions;
use mesh::live_bevel::LiveBevelOptions;
use mesh::quadify::QuadifyOptions;
use mesh::remesh::RemeshOptions;
use mesh::shell::ShellOptions;
use mesh::struts::StrutsOptions;
use mesh::subdivide::SubdivideOptions;
use mesh::triangulate::TriangulateOptions;
use mesh::weighted_normals::WeightedNormalsOptions;
use mesh::weld_distance::WeldOptions;
use std::collections::BTreeSet;
use std::sync::Arc;
use words::{text, tr};

pub(crate) use eval::StackCache;
pub use eval::{MODIFIERS_IN_BACKGROUND_FROM, StackDone, StackJob, StackResult, StackState};

/// The most modifiers one object can have.
pub const MAX_MODIFIERS: usize = 32;

/// What a shape is worked out for: drawing in the viewport, an export
/// (and Bake into shape, which keeps what an export would get), or one of
/// the object's levels of detail (decision 0165).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Purpose {
    /// Drawn in the viewport: modifiers with *Show in viewport* off are
    /// skipped.
    Viewport,
    /// Exported or baked: every modifier that is on.
    Export,
    /// A level of detail (its place in [`crate::Lods::levels`], from 0 for
    /// Level 1): as for an export, with the level's own changes to the
    /// modifiers ([`crate::LodLevel::overrides`]). What a game gets for
    /// that level, so the viewport's preview and the Levels panel's
    /// triangle counts are of it too.
    Level(u8),
}

impl Purpose {
    /// Whether it is worked out as an export is (every modifier that is
    /// on, the export's levels of smoothing): an export or a level.
    pub fn is_export(self) -> bool {
        self != Self::Viewport
    }

    /// The purpose another object a modifier reads is worked out for: a
    /// level's changes are its own object's, so its sources are worked out
    /// as for an export.
    pub fn for_sources(self) -> Self {
        match self {
            Self::Level(_) => Self::Export,
            other => other,
        }
    }
}

/// A modifier's name within its object (decision 0165): given when it is
/// added, kept while it stays, whatever its place in the list. What a level
/// of detail's changes to it are kept by. 0 stands for "not given yet": the
/// scene gives one when the modifier goes into a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct ModifierId(pub u32);

/// `list` with every modifier named ([`ModifierId`]): each keeps the id it
/// has unless that is 0 or taken by one before it, which gets the next one
/// after the highest in the list. The same list always gets the same ids.
pub fn with_ids(mut list: Vec<Modifier>) -> Vec<Modifier> {
    let mut next = list.iter().map(|m| m.id.0).max().unwrap_or(0);
    let mut seen = std::collections::BTreeSet::new();
    for modifier in &mut list {
        if modifier.id.0 == 0 || !seen.insert(modifier.id) {
            next = next.saturating_add(1);
            modifier.id = ModifierId(next);
            seen.insert(modifier.id);
        }
    }
    list
}

/// The families modifiers are grouped in, on the modifiers palette and in
/// the Mesh menu's Modifiers submenu, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ModifierFamily {
    /// Make more shape: smoothing, array, shell, bevel, wireframe.
    Generate,
    /// Move points: bend, twist, lattice, displace.
    Deform,
    /// Tidy the polygons: remesh, decimate, weld, quadify.
    CleanUp,
    /// Ready a shape for a game: normals, LODs, collision, triangles.
    Game,
}

impl ModifierFamily {
    /// Every family, in order.
    pub const ALL: [Self; 4] = [Self::Generate, Self::Deform, Self::CleanUp, Self::Game];

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Generate => tr("Generate"),
            Self::Deform => tr("Deform"),
            Self::CleanUp => tr("Clean up"),
            Self::Game => tr("Game ready"),
        }
    }
}

/// A modifier's kind and its settings. Every kind is listed here; adding
/// one makes the compiler point at every place that needs it.
#[derive(Debug, Clone, PartialEq)]
pub enum ModifierKind {
    /// Voxel remesh (decision 0142): the shape rebuilt as an even surface
    /// of quads.
    Remesh(RemeshOptions),
    /// Subdivision smoothing (decision 0143): Catmull-Clark, with creases.
    Subdivide(SubdivideOptions),
    /// A lattice cage's bend (decision 0144): the shape's points moved
    /// through a cage object's box of points. The first deformer.
    Lattice(LatticeOptions),
    /// Decimation (decision 0145): fewer triangles with the shape, its
    /// seams, hard edges, material borders and open borders kept.
    Decimate(DecimateOptions),
    /// Copies of other shapes spread over the surface (decision 0146).
    Scatter(ScatterSettings),
    /// The shape bent along a curve object (decision 0147).
    BendAlongCurve(CurveBendSettings),
    /// The shape's points moved onto another shape's surface (decision
    /// 0147).
    Shrinkwrap(ShrinkwrapSettings),
    /// Shading normals where bigger polygons count for more (decision
    /// 0148): custom normals on every corner. Best last: any modifier
    /// after it drops them.
    WeightedNormals(WeightedNormalsOptions),
    /// A bevel worked out as the shape changes (decision 0149): the edges
    /// sharper than an angle, the hard ones or the marked ones, bevelled
    /// with the improved bevel. Best before smoothing and Weighted normals.
    LiveBevel(LiveBevelOptions),
    /// Pairs of triangles joined into quads (decision 0150), the
    /// squarest first. Best before Live bevel and Subdivide.
    Quadify(QuadifyOptions),
    /// Points closer together than a distance melted into one (decision
    /// 0152): cracks closed, split shapes joined. Best first.
    WeldByDistance(WeldOptions),
    /// Copies of the shape in a line, a grid or a ring (decision 0153),
    /// touching copies welded if asked.
    Array(ArraySettings),
    /// The surface given thickness (decision 0154): a copy behind it,
    /// facing the other way, and rims along its open borders.
    Shell(ShellOptions),
    /// The shape's points pushed in and out by a noise (decision 0157),
    /// along their normals or an axis, everywhere or round chosen points.
    Displace(DisplaceSettings),
    /// The shape bent, twisted or tapered along one of its axes (decision
    /// 0158): one kind with a choice, round a centre from the pivot,
    /// between limits along the axis.
    BendTwistTaper(AxisDeformOptions),
    /// Every edge turned into a bar of its own, with a joint at each
    /// point (decision 0159): a frame, a cage, a grille. Not the
    /// viewport's Wireframe look: real polygons.
    Struts(StrutsOptions),
    /// Every polygon (or every quad) cut into triangles (decision 0161),
    /// as the export cuts them or evened out. Keeps custom normals: the
    /// shading doesn't change.
    Triangulate(TriangulateOptions),
}

impl ModifierKind {
    /// One of each kind with its standard settings, in the order the
    /// palette and the menu list them.
    pub fn standard_kinds() -> Vec<Self> {
        vec![
            Self::Subdivide(SubdivideOptions::default()),
            Self::Array(ArraySettings::default()),
            Self::Shell(ShellOptions::default()),
            Self::Struts(StrutsOptions::default()),
            Self::LiveBevel(LiveBevelOptions::default()),
            Self::Scatter(ScatterSettings::default()),
            Self::Lattice(LatticeOptions::default()),
            Self::BendAlongCurve(CurveBendSettings::default()),
            Self::Shrinkwrap(ShrinkwrapSettings::default()),
            Self::Displace(DisplaceSettings::default()),
            Self::BendTwistTaper(AxisDeformOptions::default()),
            Self::Remesh(RemeshOptions::default()),
            Self::Decimate(DecimateOptions::default()),
            Self::Quadify(QuadifyOptions::default()),
            Self::WeldByDistance(WeldOptions::default()),
            Self::WeightedNormals(WeightedNormalsOptions::default()),
            Self::Triangulate(TriangulateOptions::default()),
        ]
    }

    /// Its name, as the interface shows it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Remesh(_) => tr("Remesh"),
            Self::Subdivide(_) => tr("Subdivide"),
            Self::Lattice(_) => tr("Lattice"),
            Self::Decimate(_) => tr("Decimate"),
            Self::Scatter(_) => tr("Scatter"),
            Self::BendAlongCurve(_) => tr("Bend along curve"),
            Self::Shrinkwrap(_) => tr("Shrinkwrap"),
            Self::WeightedNormals(_) => tr("Weighted normals"),
            Self::LiveBevel(_) => tr("Live bevel"),
            Self::Quadify(_) => tr("Quadify"),
            Self::WeldByDistance(_) => tr("Weld by distance"),
            Self::Array(_) => tr("Array"),
            Self::Shell(_) => tr("Shell"),
            Self::Struts(_) => tr("Struts"),
            Self::Triangulate(_) => tr("Triangulate"),
            Self::Displace(_) => tr("Displace"),
            // Named by what it does now, so the list reads "Bend", "Twist".
            Self::BendTwistTaper(o) => o.kind.name(),
        }
    }

    /// What it does, in a sentence or two (the palette's and the menu's
    /// tooltip).
    pub fn description(&self) -> &'static str {
        match self {
            Self::Remesh(_) => tr(
                "Rebuild the shape as an even surface of square polygons, whatever its polygons \
                 were: for sculpted, joined or boolean-cut shapes. It needs a closed solid.",
            ),
            Self::Subdivide(_) => tr(
                "Smooth the shape by subdividing it: every polygon is split into four and the \
                 corners rounded off, level by level. Creased edges stay sharp.",
            ),
            Self::Lattice(_) => tr(
                "Put a cage of points round the selected shapes: move the cage's points (press 1) \
                 and the shapes inside bend, squash and swell smoothly with them.",
            ),
            Self::Decimate(_) => tr(
                "Lower the shape's polygon count while keeping its shape: flat areas lose the \
                 most. UV seams, hard edges, material borders and open borders stay. For game \
                 models and levels of detail.",
            ),
            Self::Scatter(_) => tr(
                "Spread copies of other shapes over a surface: rocks on the ground, rivets on a \
                 plate. Select the surface first, then Ctrl + click the shapes to scatter. They \
                 stay shapes of their own: edit one and every copy follows.",
            ),
            Self::BendAlongCurve(_) => tr(
                "Bend a shape along a curve: a rope, a rail, a vine. Select the shape first, then \
                 Ctrl + click the curve. The curve stays live: reshape it and the shape follows.",
            ),
            Self::Shrinkwrap(_) => tr(
                "Move a shape's points onto another shape's surface: a strap round a body, a \
                 decal sheet, a road on terrain. Select the shape first, then Ctrl + click the \
                 target.",
            ),
            Self::WeightedNormals(_) => tr(
                "Shade with bigger polygons counting for more, so a bevelled shape's big flat \
                 faces look flat and its bevels look round. Exported with the shape: best as the \
                 last modifier.",
            ),
            Self::LiveBevel(_) => tr(
                "Bevel the shape's sharp edges (or its hard or marked ones) and keep the bevel \
                 live: it follows the shape as you model. Best before Subdivide and Weighted \
                 normals.",
            ),
            Self::Quadify(_) => tr(
                "Join pairs of triangles into four-sided polygons, the squarest first, so a \
                 triangulated shape is easy to loop cut and smooth again. UV seams, hard edges \
                 and material borders stay.",
            ),
            Self::WeldByDistance(_) => tr(
                "Melt points closer together than a distance into one: close the cracks in a \
                 shape split along its seams, or join pieces placed edge to edge. The UVs stay \
                 as they were.",
            ),
            Self::Array(_) => tr(
                "Copy the shape in a line, a grid or a ring: fence posts, stairs, bolts round a \
                 wheel. The copies stay live: edit the shape and every copy follows.",
            ),
            Self::Shell(_) => tr(
                "Give a surface thickness: a sheet of metal, a cup's wall, a cloth's hem. Open \
                 borders get a rim joining the two sides.",
            ),
            Self::Struts(_) => tr(
                "Turn every edge into a bar of its own, with a joint at each point: a frame, a \
                 cage, a grille, scaffolding. Unlike the Wireframe look, which only draws the \
                 edges, these are real polygons that export.",
            ),
            Self::Displace(_) => tr(
                "Push the shape's points in and out by a noise: rough rock, lumpy ground, dented \
                 metal, cobbles. Smooth, ridged or cell-shaped bumps, everywhere or round chosen \
                 points. Best on a shape with plenty of points.",
            ),
            Self::BendTwistTaper(_) => tr(
                "Bend, twist or taper the shape along one of its axes, from its pivot: a curved \
                 horn, a twisted column, a tapered leg. Limits keep it to part of the shape. The \
                 shape needs points along the axis to bend smoothly.",
            ),
            Self::Triangulate(_) => tr(
                "Cut every polygon into triangles, as a game engine needs them, and keep that \
                 cut: the same one the export makes, or evened out. The shading stays as it was. \
                 Best as the last modifier.",
            ),
        }
    }

    /// Its family.
    pub fn family(&self) -> ModifierFamily {
        match self {
            Self::Remesh(_) => ModifierFamily::CleanUp,
            Self::Subdivide(_) => ModifierFamily::Generate,
            Self::Lattice(_) => ModifierFamily::Deform,
            Self::Decimate(_) => ModifierFamily::CleanUp,
            Self::Scatter(_) => ModifierFamily::Generate,
            Self::BendAlongCurve(_)
            | Self::Shrinkwrap(_)
            | Self::Displace(_)
            | Self::BendTwistTaper(_) => ModifierFamily::Deform,
            Self::WeightedNormals(_) | Self::Triangulate(_) => ModifierFamily::Game,
            Self::LiveBevel(_) | Self::Array(_) | Self::Shell(_) | Self::Struts(_) => {
                ModifierFamily::Generate
            }
            Self::Quadify(_) | Self::WeldByDistance(_) => ModifierFamily::CleanUp,
        }
    }

    /// Whether it gives an export something else than the viewport (the
    /// Subdivide modifier's two levels).
    pub fn differs_by_purpose(&self) -> bool {
        match self {
            Self::Remesh(_)
            | Self::Lattice(_)
            | Self::Decimate(_)
            | Self::Scatter(_)
            | Self::BendAlongCurve(_)
            | Self::Shrinkwrap(_)
            | Self::WeightedNormals(_)
            | Self::LiveBevel(_)
            | Self::Quadify(_)
            | Self::WeldByDistance(_)
            | Self::Array(_)
            | Self::Shell(_)
            | Self::Struts(_)
            | Self::Displace(_)
            | Self::BendTwistTaper(_)
            | Self::Triangulate(_) => false,
            Self::Subdivide(o) => {
                let o = o.clamped();
                o.levels != o.export_levels
            }
        }
    }

    /// Whether `other` is the same kind (whatever its settings).
    pub fn same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// Its settings brought within their limits (values that aren't real
    /// numbers become the standard ones).
    pub fn clamped(&self) -> Self {
        match self {
            Self::Remesh(options) => Self::Remesh(options.clamped()),
            Self::Subdivide(options) => Self::Subdivide(options.clamped()),
            Self::Lattice(options) => Self::Lattice(*options),
            Self::Decimate(options) => Self::Decimate(options.clamped()),
            Self::Scatter(settings) => Self::Scatter(settings.clamped()),
            Self::BendAlongCurve(settings) => Self::BendAlongCurve(settings.clamped()),
            Self::Shrinkwrap(settings) => Self::Shrinkwrap(settings.clamped()),
            Self::WeightedNormals(options) => Self::WeightedNormals(options.clamped()),
            Self::LiveBevel(options) => Self::LiveBevel(options.clamped()),
            Self::Quadify(options) => Self::Quadify(options.clamped()),
            Self::WeldByDistance(options) => Self::WeldByDistance(options.clamped()),
            Self::Array(settings) => Self::Array(settings.clamped()),
            Self::Shell(options) => Self::Shell(options.clamped()),
            Self::Struts(options) => Self::Struts(options.clamped()),
            Self::Displace(settings) => Self::Displace(settings.clamped()),
            Self::BendTwistTaper(options) => Self::BendTwistTaper(options.clamped()),
            Self::Triangulate(options) => Self::Triangulate(options.clamped()),
        }
    }

    /// The other objects it reads (a lattice's cage, the shapes a
    /// scatter spreads; later a curve to bend along). A modifier is
    /// changed or removed when one is deleted (see
    /// [`ModifierKind::without_sources`]).
    pub fn sources(&self) -> Vec<ObjectId> {
        match self {
            Self::Remesh(_)
            | Self::Subdivide(_)
            | Self::Decimate(_)
            | Self::WeightedNormals(_)
            | Self::LiveBevel(_)
            | Self::Quadify(_)
            | Self::WeldByDistance(_)
            | Self::Shell(_)
            | Self::Struts(_)
            | Self::Displace(_)
            | Self::BendTwistTaper(_)
            | Self::Triangulate(_) => Vec::new(),
            Self::Lattice(options) => vec![options.cage],
            Self::Scatter(settings) => settings.shapes.clone(),
            Self::BendAlongCurve(settings) => vec![settings.curve],
            Self::Shrinkwrap(settings) => vec![settings.target],
            Self::Array(settings) => settings.centre.into_iter().collect(),
        }
    }

    /// Whether it needs at least one source to make sense (a scatter with
    /// no shapes is refused, as a lattice with no cage is).
    pub fn needs_sources(&self) -> bool {
        matches!(
            self,
            Self::Lattice(_) | Self::Scatter(_) | Self::BendAlongCurve(_) | Self::Shrinkwrap(_)
        )
    }

    /// Whether it reads the object's own pivot ([`ModifierContext::pivot`]):
    /// Bend along curve measures across the curve from it; Bend, twist or
    /// taper works round it.
    pub fn reads_pivot(&self) -> bool {
        match self {
            Self::BendAlongCurve(_) | Self::BendTwistTaper(_) => true,
            Self::Array(settings) => settings.reads_pivot(),
            _ => false,
        }
    }

    /// The same modifier once the objects `going` are deleted, or `None`
    /// when it can't go on without them: a lattice loses its cage; a
    /// scatter loses those of its shapes, and goes with the last.
    pub fn without_sources(&self, going: &BTreeSet<ObjectId>) -> Option<Self> {
        match self {
            Self::Scatter(settings) => {
                let mut kept = settings.clone();
                kept.shapes.retain(|s| !going.contains(s));
                (!kept.shapes.is_empty()).then_some(Self::Scatter(kept))
            }
            // A ring whose centre object goes turns round the pivot again.
            Self::Array(settings) => Some(Self::Array(ArraySettings {
                centre: settings.centre.filter(|c| !going.contains(c)),
                ..*settings
            })),
            _ => (!self.sources().iter().any(|s| going.contains(s))).then(|| self.clone()),
        }
    }

    /// Whether an object of `kind` can be one of its sources: a lattice
    /// reads a cage, Bend along curve a curve, a scatter and Shrinkwrap
    /// shapes.
    pub fn takes_source(&self, kind: &ObjectKind) -> bool {
        match self {
            Self::Lattice(_) => matches!(kind, ObjectKind::Lattice(_)),
            Self::BendAlongCurve(_) => matches!(kind, ObjectKind::Curve(_)),
            // A ring's centre is read for where it stands only: any object.
            Self::Array(_) => true,
            Self::Remesh(_)
            | Self::Subdivide(_)
            | Self::Decimate(_)
            | Self::Scatter(_)
            | Self::Shrinkwrap(_)
            | Self::WeightedNormals(_)
            | Self::LiveBevel(_)
            | Self::Quadify(_)
            | Self::WeldByDistance(_)
            | Self::Shell(_)
            | Self::Struts(_)
            | Self::Displace(_)
            | Self::BendTwistTaper(_)
            | Self::Triangulate(_) => kind.has_shape(),
        }
    }

    /// The same modifier with each source renamed by `rename` (for copies
    /// made together with their sources).
    pub fn with_sources_renamed(&self, rename: impl Fn(ObjectId) -> ObjectId) -> Self {
        match self {
            Self::Remesh(_)
            | Self::Subdivide(_)
            | Self::Decimate(_)
            | Self::WeightedNormals(_)
            | Self::LiveBevel(_)
            | Self::Quadify(_)
            | Self::WeldByDistance(_)
            | Self::Shell(_)
            | Self::Struts(_)
            | Self::Displace(_)
            | Self::BendTwistTaper(_)
            | Self::Triangulate(_) => self.clone(),
            Self::Lattice(options) => Self::Lattice(LatticeOptions {
                cage: rename(options.cage),
            }),
            Self::Scatter(settings) => Self::Scatter(ScatterSettings {
                shapes: settings.shapes.iter().map(|s| rename(*s)).collect(),
                ..settings.clone()
            }),
            Self::BendAlongCurve(settings) => Self::BendAlongCurve(CurveBendSettings {
                curve: rename(settings.curve),
                ..*settings
            }),
            Self::Shrinkwrap(settings) => Self::Shrinkwrap(ShrinkwrapSettings {
                target: rename(settings.target),
                ..settings.clone()
            }),
            Self::Array(settings) => Self::Array(ArraySettings {
                centre: settings.centre.map(rename),
                ..*settings
            }),
        }
    }

    /// Roughly how much work it is on `input` for `purpose`, in polygons
    /// of a boolean's worth: from [`MODIFIERS_IN_BACKGROUND_FROM`], the
    /// viewport works it out on another thread.
    pub fn work(&self, input: &Mesh, purpose: Purpose) -> usize {
        match self {
            // About 40 grid points cost as much as one polygon in a boolean
            // (both about 20 ms for 5 000 in a release build), plus about
            // four triangles of the input (measuring each grid point's
            // distance to the surface: 2 million triangles take about 2 s).
            Self::Remesh(options) => {
                let voxels = mesh::remesh::voxel_count(input, options.voxel_size).unwrap_or(0);
                usize::try_from(voxels / 40)
                    .unwrap_or(usize::MAX)
                    .saturating_add(mesh::decimate::triangle_count(input) / 4)
            }
            // About 16 new polygons cost as much as one polygon in a
            // boolean (10 000 polygons at level 2 make 160 000 in about
            // 40 ms in a release build).
            Self::Subdivide(options) => {
                let levels = subdivide_levels(options, purpose);
                if levels == 0 {
                    0
                } else {
                    usize::try_from(mesh::subdivide::polygon_count(input, levels) / 16)
                        .unwrap_or(usize::MAX)
                }
            }
            Self::Lattice(_) => crate::lattice::lattice_work(input),
            // About one triangle of the input costs as much as one polygon
            // in a boolean (100 000 triangles take about half a second in
            // a release build, 5 000 polygons of a boolean 20 ms).
            Self::Decimate(options) => {
                let triangles = mesh::decimate::triangle_count(input);
                if options.target(triangles) >= triangles {
                    0
                } else {
                    triangles
                }
            }
            // Depends on its shapes' sizes: see `work_with`.
            Self::Scatter(settings) => crate::scatter::scatter_work(input, settings, &[]),
            Self::BendAlongCurve(_) => crate::wrap::bend_work(input),
            // Depends on its target's size: see `work_with`.
            Self::Shrinkwrap(_) => crate::wrap::shrinkwrap_work(input, &[]),
            // About 15 corners cost as much as one polygon in a boolean
            // (200 000 quads take about 0.2 s in a release build).
            Self::WeightedNormals(_) => input.face_layout().1.len() / 15,
            // About one bevelled edge costs as much as four polygons in a
            // boolean (20 000 edges take about 0.3 s in a release build),
            // plus finding them and copying the shape: about five polygons
            // of the input cost one (a million take about 0.8 s). Finding
            // the edges to count them takes as long as that, so a shape
            // heavy for its size alone isn't counted.
            Self::LiveBevel(options) => {
                let copying = input.face_count() / 5;
                if copying >= MODIFIERS_IN_BACKGROUND_FROM {
                    copying
                } else {
                    mesh::live_bevel::edge_estimate(input, options)
                        .saturating_mul(4)
                        .saturating_add(copying)
                }
            }
            // About two triangles cost as much as one polygon in a boolean
            // (50 000 triangles take about 0.12 s in a release build), plus
            // about seven polygons of any kind (looking at each: a million
            // quads take about 0.5 s with nothing to join).
            Self::Quadify(_) => mesh::quadify::triangle_count(input) / 2 + input.face_count() / 7,
            // About WELD_POINTS_PER_POLYGON points cost as much as one
            // polygon in a boolean (see its note for the timing).
            Self::WeldByDistance(_) => input.vertex_count() / WELD_POINTS_PER_POLYGON,
            Self::Array(settings) => crate::array::array_work(input, settings),
            // About four polygons made cost as much as one in a boolean
            // (10 000 polygons thickened in about 20 ms in a release build).
            Self::Shell(options) => mesh::shell::work(input, options),
            // About four polygons made cost as much as one in a boolean
            // (a sphere's 4 000 edges into 36 000 polygons in about 60 ms
            // in a release build).
            Self::Struts(options) => mesh::struts::work(input, options),
            // See `mesh::displace::work` for the timings.
            Self::Displace(settings) => settings.work(input),
            // About 20 points cost as much as one polygon in a boolean.
            Self::BendTwistTaper(_) => mesh::axis_deform::work(input),
            // About 20 corners cut cost as much as one polygon in a boolean
            // (100 000 quads cut in about 80 ms in a release build).
            Self::Triangulate(options) => mesh::triangulate::corners_to_cut(input, options) / 20,
        }
    }

    /// [`ModifierKind::work`], counting what its sources hold (a
    /// scatter's work grows with its shapes' polygons).
    pub fn work_with(&self, input: &Mesh, purpose: Purpose, sources: &[SourceShape]) -> usize {
        match self {
            Self::Scatter(settings) => crate::scatter::scatter_work(input, settings, sources),
            Self::Shrinkwrap(_) => crate::wrap::shrinkwrap_work(input, sources),
            _ => self.work(input, purpose),
        }
    }

    /// Its result on `input`, or why it can't be made (in plain words,
    /// starting with a small letter). `input` is in the object's own
    /// space, as are the sources in `context`.
    pub(crate) fn apply(&self, input: &Mesh, context: &ModifierContext) -> Result<Mesh, String> {
        match self {
            Self::Remesh(options) => {
                mesh::remesh::remesh(input, options).map_err(|why| why.to_string())
            }
            Self::Subdivide(options) => {
                // Hard edges count as fully creased only where they are what
                // the shading shows: on an object smoothed by angle every
                // corner sharper than the angle looks hard, which would keep
                // a whole low-polygon cage from rounding at all.
                let hard_sharp =
                    options.hard_edges_sharp && matches!(context.hardness, mesh::Hardness::Marked);
                mesh::subdivide::subdivide(
                    input,
                    subdivide_levels(options, context.purpose),
                    hard_sharp,
                )
                .map_err(|why| why.to_string())
            }
            Self::Lattice(options) => crate::lattice::apply_lattice(input, options, context),
            // The hard edges kept are those the object's shading shows
            // (marked, or sharper than its angle).
            Self::Decimate(options) => mesh::decimate::decimate(input, options, context.hardness)
                .map_err(|why| why.to_string()),
            Self::Scatter(settings) => crate::scatter::apply_scatter(input, settings, context),
            Self::BendAlongCurve(settings) => crate::wrap::apply_bend(input, settings, context),
            Self::Shrinkwrap(settings) => crate::wrap::apply_shrinkwrap(input, settings, context),
            // Hard edges kept are those the object's shading shows.
            Self::WeightedNormals(options) => Ok(mesh::weighted_normals::weighted_normals(
                input,
                options,
                context.hardness,
            )),
            // "Hard edges" are those the object's shading shows.
            Self::LiveBevel(options) => {
                mesh::live_bevel::live_bevel(input, options, context.hardness)
                    .map_err(|why| why.to_string())
            }
            // "Hard edges" are those the object's shading shows.
            Self::Quadify(options) => mesh::quadify::quadified(input, options, context.hardness)
                .map_err(|why| why.to_string()),
            Self::WeldByDistance(options) => {
                mesh::weld_distance::welded(input, options).map_err(|why| why.to_string())
            }
            Self::Array(settings) => crate::array::apply_array(input, settings, context),
            Self::Shell(options) => mesh::shell::shell(input, options, crate::MAX_SHAPE_POLYGONS)
                .map_err(|why| why.to_string()),
            Self::Struts(options) => {
                mesh::struts::struts(input, options, crate::MAX_SHAPE_POLYGONS)
                    .map_err(|why| why.to_string())
            }
            Self::Displace(settings) => crate::displace::apply_displace(input, settings, context),
            Self::BendTwistTaper(options) => {
                mesh::axis_deform::axis_deform(input, options, context.pivot)
                    .map_err(|why| why.to_string())
            }
            Self::Triangulate(options) => {
                mesh::triangulate::triangulated(input, options).map_err(|why| why.to_string())
            }
        }
    }

    /// Whether a new modifier of this kind goes before an `other` already
    /// in the list, rather than at the end: a Live bevel goes before
    /// smoothing (Subdivide) and Weighted normals, the recommended order
    /// (decision 0149); Quadify before those and Live bevel too, as
    /// bevelling and smoothing work best on quads (decision 0150); Weld by
    /// distance before every kind that reads how polygons join (Decimate,
    /// Quadify, Live bevel, Subdivide, Weighted normals, Shell), as a
    /// crack spoils each of them (decision 0152); a Shell before Live
    /// bevel, Subdivide and Weighted normals, so its rims are bevelled
    /// and smoothed with the rest and the normals are weighted last
    /// (decision 0154); Struts likewise, so the struts are bevelled and
    /// smoothed, and after a Weld by distance (a crack would give two
    /// struts along one edge) and Quadify (a triangulated shape would
    /// give a strut across each quad) (decision 0159); Displace and Bend, twist or
    /// taper before Weighted normals, which shades best last (decisions
    /// 0157 and 0158). Every other kind goes before a Triangulate, the
    /// finishing step that cuts the shape into the triangles a game gets
    /// (decision 0161), and every kind that changes the shape (all but
    /// Weighted normals and Triangulate) before Weighted normals, which a
    /// change of shape after it would drop: a Lattice or Scatter added
    /// after a game bevel goes above its Weighted normals. The person can
    /// move it afterwards.
    pub fn goes_before(&self, other: &Self) -> bool {
        if matches!(other, Self::Triangulate(_)) {
            return !matches!(self, Self::Triangulate(_));
        }
        if matches!(other, Self::WeightedNormals(_)) {
            return !matches!(self, Self::WeightedNormals(_) | Self::Triangulate(_));
        }
        match self {
            Self::LiveBevel(_) => {
                matches!(other, Self::Subdivide(_) | Self::WeightedNormals(_))
            }
            Self::Quadify(_) => matches!(
                other,
                Self::Subdivide(_)
                    | Self::WeightedNormals(_)
                    | Self::LiveBevel(_)
                    | Self::Struts(_)
            ),
            Self::WeldByDistance(_) => matches!(
                other,
                Self::Decimate(_)
                    | Self::Quadify(_)
                    | Self::LiveBevel(_)
                    | Self::Subdivide(_)
                    | Self::WeightedNormals(_)
                    | Self::Shell(_)
                    | Self::Struts(_)
            ),
            Self::Shell(_) | Self::Struts(_) => matches!(
                other,
                Self::LiveBevel(_) | Self::Subdivide(_) | Self::WeightedNormals(_)
            ),
            Self::Displace(_) | Self::BendTwistTaper(_) => {
                matches!(other, Self::WeightedNormals(_))
            }
            _ => false,
        }
    }

    /// Whether its result's custom normals ([`mesh::custom_normals`]) fit
    /// that result. Weighted normals makes them; every other kind changes
    /// the shape (or makes a new one), so the stack drops any custom
    /// normals from its result and the shading is worked out again
    /// (decision 0148). Triangulate only cuts polygons up, keeping each
    /// corner's values, so it carries them over (decision 0161).
    pub fn carries_custom_normals(&self) -> bool {
        matches!(self, Self::WeightedNormals(_) | Self::Triangulate(_))
    }

    /// Whether it leaves the shading as it was, carrying custom normals
    /// through rather than making them: Triangulate. Weighted normals
    /// before it still reach the final shape (decision 0161).
    pub fn keeps_shading(&self) -> bool {
        matches!(self, Self::Triangulate(_))
    }
}

/// How many points Weld by distance goes through in the time a boolean
/// takes for one polygon, for [`ModifierKind::work`]: 90 000 points (most
/// of them welded) take about 70 ms in a release build, 5 000 polygons of
/// a boolean about 20 ms. So from about 25 000 points the viewport welds
/// on another thread.
const WELD_POINTS_PER_POLYGON: usize = 5;

/// The levels a Subdivide modifier uses for `purpose`.
pub fn subdivide_levels(options: &SubdivideOptions, purpose: Purpose) -> u32 {
    let options = options.clamped();
    match purpose {
        Purpose::Viewport => options.levels,
        Purpose::Export | Purpose::Level(_) => options.export_levels,
    }
}

/// What a modifier is worked out with besides its input.
#[derive(Debug, Clone)]
pub struct ModifierContext {
    /// What the shape is for.
    pub purpose: Purpose,
    /// How the object is smoothed (decision 0126): by angle, or by its
    /// marked hard edges. Modifiers that treat hard edges specially (the
    /// Subdivide modifier's *Hard edges stay sharp*) read the marks only
    /// when the object shades by them.
    pub hardness: mesh::Hardness,
    /// Its sources' final shapes, placed into the object's own space, in
    /// the order [`ModifierKind::sources`] lists them.
    pub sources: Vec<SourceShape>,
    /// The object's own pivot, in its shape's space, for the kinds that
    /// read it ([`ModifierKind::reads_pivot`]); the origin for the others.
    pub pivot: Vec3,
}

/// Another object a modifier reads.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceShape {
    /// The object.
    pub id: ObjectId,
    /// What the modifier reads of it, in its own space.
    pub data: SourceData,
    /// From its space into the space of the object with the modifier.
    pub matrix: Mat4,
    /// Where its pivot is, in the space of the object with the modifier
    /// (where a scatter's copies stand).
    pub pivot: Vec3,
    /// Its material slots as the object's: its slot `i` is the object's
    /// slot `materials[i]`, matched by name (the first where the object
    /// has none of that name), as a cutter's are.
    pub materials: Vec<u32>,
}

/// What a modifier reads of another object.
#[derive(Debug, Clone)]
pub enum SourceData {
    /// A shape's final shape.
    Shape(Arc<Mesh>),
    /// A lattice's cage (decision 0144).
    Cage(Arc<mesh::lattice::Lattice>),
    /// A curve's line, its points and handles (decision 0147), not its
    /// solid.
    Curve(Arc<mesh::curve::Curve>),
    /// Only where it stands ([`SourceShape::pivot`]): an array's centre
    /// (decision 0153), which may be any object.
    Place,
}

impl PartialEq for SourceData {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Shape(a), Self::Shape(b)) => Arc::ptr_eq(a, b) || **a == **b,
            (Self::Cage(a), Self::Cage(b)) => Arc::ptr_eq(a, b) || **a == **b,
            (Self::Curve(a), Self::Curve(b)) => Arc::ptr_eq(a, b) || **a == **b,
            (Self::Place, Self::Place) => true,
            _ => false,
        }
    }
}

/// One modifier on an object.
#[derive(Debug, Clone, PartialEq)]
pub struct Modifier {
    /// Its name within its object (decision 0165).
    pub id: ModifierId,
    /// What it does, with its settings.
    pub kind: ModifierKind,
    /// Whether it does anything: off, the shape is as if it weren't there.
    pub on: bool,
    /// Whether the viewport shows it (when on). Off, the viewport skips it
    /// while exports and Bake into shape still use it.
    pub in_viewport: bool,
}

impl Modifier {
    /// A new modifier of `kind` (settings brought within limits), on and
    /// shown, with no id yet (the scene gives one, [`with_ids`]).
    pub fn new(kind: ModifierKind) -> Self {
        Self {
            id: ModifierId::default(),
            kind: kind.clamped(),
            on: true,
            in_viewport: true,
        }
    }

    /// Whether it is worked out for `purpose`.
    pub fn applies(&self, purpose: Purpose) -> bool {
        self.on && (purpose.is_export() || self.in_viewport)
    }
}

/// Why an object's modifiers can't be set up, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierRefusal {
    /// A group has no shape to change.
    NotAShape,
    /// An instance shows its original's shape, modifiers and all.
    Instance,
    /// More than [`MAX_MODIFIERS`].
    TooMany,
    /// A source isn't a shape in the scene, is the object itself, or
    /// already depends on it.
    BadSource,
    /// A modifier that reads other objects names none (a scatter with no
    /// shapes).
    NoSource,
    /// The place given isn't in the list.
    NoSuchModifier,
    /// A change gave a modifier another kind.
    OtherKind,
}

impl std::fmt::Display for ModifierRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let why = match self {
            Self::NotAShape => text!("a group has no shape: select shapes"),
            Self::Instance => text!(
                "it's an instance: give its original the modifier, or bake it into a shape first"
            ),
            Self::TooMany => text!("a shape can have at most 32 modifiers"),
            Self::BadSource => text!(
                "a modifier reads a shape that isn't there, is the shape itself, or already uses it"
            ),
            Self::NoSource => text!("a modifier that reads other shapes names none"),
            Self::NoSuchModifier => text!("that modifier isn't there"),
            Self::OtherKind => text!("a modifier can't change into another kind"),
        };
        f.write_str(tr(why))
    }
}

impl std::error::Error for ModifierRefusal {}

impl Scene {
    /// The object's modifiers, first to last (empty for none, or an
    /// unknown id).
    pub fn modifiers(&self, id: ObjectId) -> &[Modifier] {
        self.object(id).map_or(&[], |o| o.modifiers.as_slice())
    }

    /// The object whose modifiers `id`'s shape gets: its own, or an
    /// instance's original's.
    pub fn modifier_owner(&self, id: ObjectId) -> ObjectId {
        match self.object(id).map(|o| &o.kind) {
            Some(ObjectKind::Instance(source)) => *source,
            _ => id,
        }
    }

    /// Whether `modifiers` would make sense on `id`: a shape, not an
    /// instance, at most [`MAX_MODIFIERS`], every source a shape in the
    /// scene other than `id` that doesn't depend on it.
    pub fn check_modifiers(
        &self,
        id: ObjectId,
        modifiers: &[Modifier],
    ) -> Result<(), ModifierRefusal> {
        if modifiers.is_empty() {
            return Ok(());
        }
        let object = self.object(id).ok_or(ModifierRefusal::NotAShape)?;
        match object.kind {
            // A group, or a lattice's cage (decision 0144).
            _ if !object.kind.has_shape() => return Err(ModifierRefusal::NotAShape),
            ObjectKind::Instance(_) => return Err(ModifierRefusal::Instance),
            _ => {}
        }
        if modifiers.len() > MAX_MODIFIERS {
            return Err(ModifierRefusal::TooMany);
        }
        if modifiers
            .iter()
            .any(|m| m.kind.needs_sources() && m.kind.sources().is_empty())
        {
            return Err(ModifierRefusal::NoSource);
        }
        for (kind, source) in modifiers
            .iter()
            .flat_map(|m| m.kind.sources().into_iter().map(move |s| (&m.kind, s)))
        {
            let usable = source != id
                && self
                    .object(source)
                    .is_some_and(|o| kind.takes_source(&o.kind))
                && !self.shape_uses(source, id);
            if !usable {
                return Err(ModifierRefusal::BadSource);
            }
        }
        Ok(())
    }

    /// The same scene with object `id`'s modifiers set, for a project
    /// being opened (not a step to undo: use the modifier commands).
    /// Settings are brought within limits; modifiers that don't make
    /// sense ([`Scene::check_modifiers`]) are refused.
    pub fn with_modifiers(
        mut self,
        id: ObjectId,
        modifiers: Vec<Modifier>,
    ) -> Result<Self, ModifierRefusal> {
        let modifiers: Vec<Modifier> = with_ids(
            modifiers
                .into_iter()
                .map(|m| Modifier {
                    kind: m.kind.clamped(),
                    ..m
                })
                .collect(),
        );
        self.check_modifiers(id, &modifiers)?;
        if let Some(object) = self.object_mut(id) {
            object.modifiers = modifiers;
        }
        Ok(self)
    }

    /// Whether any of the object's modifiers (an instance's original's)
    /// is worked out for `purpose`.
    pub fn has_modifiers_for(&self, id: ObjectId, purpose: Purpose) -> bool {
        self.modifiers(self.modifier_owner(id))
            .iter()
            .any(|m| m.applies(purpose))
    }
}
