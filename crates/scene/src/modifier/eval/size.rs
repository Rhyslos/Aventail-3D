//! About how many polygons a modifier makes, before it makes them: what
//! the modifiers after it have to work on, and whether there is memory for
//! them.

use crate::modifier::{ModifierKind, Purpose, SourceData, SourceShape, subdivide_levels};
use mesh::Mesh;

impl ModifierKind {
    /// [`Self::polygons_made`] as a modifier shown asks before it starts
    /// (for tests).
    #[cfg(test)]
    pub(crate) fn polygons_told(&self, input: &Mesh, sources: &[SourceShape]) -> usize {
        self.polygons_made(input, Purpose::Viewport, sources, true)
    }

    /// About how many polygons its result on `input` has, rather too many
    /// than too few. Quick, as it is asked for often; with `careful` it
    /// takes the time to count what a big shape's bevel would make.
    pub(super) fn polygons_made(
        &self,
        input: &Mesh,
        purpose: Purpose,
        sources: &[SourceShape],
        careful: bool,
    ) -> usize {
        let faces = input.face_count();
        let whole = |count: u64| usize::try_from(count).unwrap_or(usize::MAX);
        match self {
            // The quads of a surface round so many voxels: a cube of them
            // has the most, six sides of the two-thirds power.
            Self::Remesh(options) => {
                let voxels = mesh::remesh::voxel_count(input, options.voxel_size).unwrap_or(0);
                ((voxels as f64).powf(2.0 / 3.0) * 6.0) as usize
            }
            Self::Subdivide(options) => {
                let levels = subdivide_levels(options, purpose);
                match mesh::subdivide::polygon_count(input, levels) {
                    // Refused, and the shape passed on as it is.
                    count if count > mesh::subdivide::SubdivideOptions::MAX_POLYGONS => faces,
                    count => whole(count),
                }
            }
            Self::Decimate(options) => {
                let triangles = mesh::decimate::triangle_count(input);
                options.target(triangles).min(triangles)
            }
            Self::Scatter(settings) => {
                let sizes: Vec<usize> = sources
                    .iter()
                    .filter_map(|source| match &source.data {
                        SourceData::Shape(mesh) => Some(mesh.face_count()),
                        _ => None,
                    })
                    .collect();
                faces.saturating_add(mesh::scatter::polygons_added(
                    input,
                    &settings.options,
                    &sizes,
                ))
            }
            // Finding the edges of a big shape takes a while, so unless
            // asked to be careful, a tenth of them are taken to be
            // bevelled.
            Self::LiveBevel(options) if faces > COUNT_EDGES_BELOW && !careful => {
                let rows = options.clamped().segments as usize;
                faces.saturating_add((faces / 5).saturating_mul(rows))
            }
            Self::LiveBevel(options) => mesh::live_bevel::polygon_estimate(input, options),
            Self::Array(settings) => {
                let copies = settings.options.copies();
                if copies > mesh::array::ArrayOptions::MAX_COPIES {
                    faces
                } else {
                    whole(copies).max(1).saturating_mul(faces)
                }
            }
            Self::Shell(options) => whole(mesh::shell::polygon_count(input, options)).max(faces),
            Self::Struts(options) => whole(mesh::struts::polygon_count(input, options)).max(faces),
            Self::Triangulate(_) => mesh::decimate::triangle_count(input),
            Self::Lattice(_)
            | Self::BendAlongCurve(_)
            | Self::Shrinkwrap(_)
            | Self::WeightedNormals(_)
            | Self::Quadify(_)
            | Self::WeldByDistance(_)
            | Self::Displace(_)
            | Self::BendTwistTaper(_) => faces,
        }
    }
}

/// Up to this many polygons, a bevel's edges are always counted.
const COUNT_EDGES_BELOW: usize = 25_000;
