//! Polygon meshes: the data structure, topology queries and modelling
//! operations.
//!
//! Layer 0 (geometry). Knows nothing about scenes, files, the GPU or UI.
//! See this crate's README for its purpose and limits.

pub mod anchors;
pub mod array;
pub mod attributes;
pub mod axis_deform;
pub mod bake;
pub mod bevel;
pub mod bevel_weight;
pub mod bounds;
pub mod builder;
pub mod bvh;
pub mod cage;
pub mod check;
pub mod cleanup;
pub mod colours;
pub mod convex_parts;
pub mod crease;
pub mod curve;
pub mod custom_normals;
pub mod decimate;
pub mod deform;
pub mod displace;
mod edge_weights;
pub mod edit;
pub mod extrude;
pub mod groove;
pub mod hardness;
pub mod hull;
pub mod join;
pub mod kept;
pub mod lattice;
pub mod live_bevel;
pub mod loopcut;
pub mod material;
pub mod mirror;
pub mod names;
pub mod parallel;
pub mod parts;
pub mod polygon;
pub mod primitives;
pub mod quadify;
pub mod remesh;
pub mod samples;
pub mod scatter;
pub mod selection;
pub mod shading;
pub mod sharing;
pub mod shell;
pub mod shrinkwrap;
pub mod slide;
pub mod slit;
pub mod stretch;
pub mod struts;
pub mod subdivide;
pub mod symmetry;
pub mod topology;
pub mod triangulate;
pub mod uv_intents;
pub mod uv_sets;
pub mod uvs;
pub mod watch;
pub mod weighted_normals;
pub mod weld_distance;

pub use anchors::{AnchorShape, Anchors, Refound};
pub use attributes::{
    AttributeElement, AttributeError, AttributeKind, AttributeValues, Domain, Value,
};
pub use bounds::Bounds;
pub use builder::{Builder, CornerFrom, PointFrom};
pub use check::MeshReport;
pub use names::BaseBox;
pub use polygon::{EdgeKey, FaceId, Mesh, MeshError, VertexId};
pub use primitives::{
    ArchParams, CapsuleParams, ConeParams, CubeParams, CylinderParams, DiscParams, DomeParams,
    ElbowParams, GearParams, HexGridParams, HexSphereParams, IcosphereParams, MAX_GRID_STEP,
    MIN_GRID_STEP, PlaneParams, Primitive, PrimitiveKind, SectorParams, SphereParams, StairsParams,
    TorusParams, TubeParams, is_grid_step,
};
pub use selection::{Combine, Element, ElementKind, ElementSelection};
pub use shading::{
    Hardness, ShadedTriangle, angle_hardness_changed, corner_normal_list, corner_normals,
    corner_shading, corner_shading_with, group_normals_at, group_normals_each,
    moving_changes_hardness, reshade_moved, reshade_moved_in_parts, shaded_triangles,
    shading_reach, smooth_groups, smooth_groups_with,
};
pub use topology::{EdgeUse, Topology};
pub use triangulate::{face_triangles, triangulate};
