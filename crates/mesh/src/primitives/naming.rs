//! Naming a primitive's points for the edits on top of it
//! ([decision 0324](../../../../docs/decisions/0324-edits-keep-their-place.md)):
//! after where they are on the same primitive at its standard size, so no
//! change of size gives a point another name, and more sides or segments
//! keep the names of the points that stay.

use super::*;
use crate::Bounds;

/// Enough sides to touch a round shape's box on every side.
const ROUND: u32 = 64;

impl Primitive {
    /// The box of the shape at its sizes alone, whatever its numbers of
    /// sides, rings, steps and segments: a cylinder of six sides is
    /// narrower than one of seven, but both are set to one radius. What an
    /// edit's places are measured against, so they move only when the
    /// primitive is resized ([`crate::names::BaseBox`]).
    pub fn nominal_box(&self) -> Bounds {
        let mut plain = *self;
        match &mut plain {
            Self::Cube(p) => p.segments = [1; 3],
            Self::Plane(p) => p.segments = [1; 2],
            Self::Cylinder(p) => {
                (p.sides, p.height_segments, p.cap_segments) = (ROUND, 1, 1);
            }
            Self::Cone(p) => {
                (p.sides, p.height_segments, p.cap_segments) = (ROUND, 1, 1);
            }
            Self::Sphere(p) => (p.sides, p.rings) = (ROUND, ROUND / 2),
            Self::Disc(p) => (p.sides, p.ring_segments) = (ROUND, 1),
            Self::Tube(p) => (p.sides, p.height_segments) = (ROUND, 1),
            Self::Icosphere(p) => p.subdivisions = 2,
            Self::HexSphere(p) => p.subdivisions = 2,
            Self::Torus(p) => (p.sides, p.tube_sides) = (ROUND, ROUND / 2),
            Self::Capsule(p) => {
                (p.sides, p.cap_rings, p.height_segments) = (ROUND, 8, 1);
            }
            Self::Dome(p) => (p.sides, p.rings) = (ROUND, 8),
            Self::Elbow(p) => (p.sides, p.segments) = (ROUND / 2, ROUND),
            Self::Sector(p) => p.sides = ROUND,
            Self::Gear(p) => p.teeth = ROUND,
            // More rings go round the ones that are there.
            Self::HexGrid(p) => p.rings = 1,
            Self::Stairs(p) => p.steps = 1,
            Self::Arch(p) => p.segments = ROUND,
        }
        plain.shape().bounds().unwrap_or(Bounds {
            min: Vec3::ZERO,
            max: Vec3::ZERO,
        })
    }

    /// The same primitive at the size new ones have, with its own numbers
    /// of sides, rings, steps and segments: point for point the same shape,
    /// whatever its sizes are set to.
    fn at_standard_size(&self) -> Self {
        // A radius of 0 (a cone's tip, no hole) is a shape of its own, and
        // so is a whole turn.
        let or_none = |set: f32, standard: f32| if set > 0.0 { standard } else { 0.0 };
        let turn = |set: f32, standard: f32| if set >= 360.0 { 360.0 } else { standard };
        let mut p = self.clamped();
        match (&mut p, self.kind().standard()) {
            (Self::Cube(p), Self::Cube(d)) => p.size = d.size,
            (Self::Plane(p), Self::Plane(d)) => (p.width, p.depth) = (d.width, d.depth),
            (Self::Cylinder(p), Self::Cylinder(d)) => {
                (p.radius, p.height) = (d.radius, d.height);
            }
            (Self::Sphere(p), Self::Sphere(d)) => p.radius = d.radius,
            (Self::Disc(p), Self::Disc(d)) => {
                p.radius = d.radius;
                p.inner_radius = or_none(p.inner_radius, d.radius / 2.0);
            }
            (Self::Tube(p), Self::Tube(d)) => {
                (p.outer_radius, p.inner_radius) = (d.outer_radius, d.inner_radius);
                p.height = d.height;
            }
            (Self::Cone(p), Self::Cone(d)) => {
                p.bottom_radius = or_none(p.bottom_radius, d.bottom_radius);
                p.top_radius = or_none(p.top_radius, d.bottom_radius / 2.0);
                p.height = d.height;
            }
            (Self::Icosphere(p), Self::Icosphere(d)) => p.radius = d.radius,
            (Self::HexSphere(p), Self::HexSphere(d)) => p.radius = d.radius,
            (Self::Torus(p), Self::Torus(d)) => {
                (p.radius, p.tube_radius) = (d.radius, d.tube_radius);
            }
            (Self::Capsule(p), Self::Capsule(d)) => {
                (p.radius, p.height) = (d.radius, d.height);
            }
            (Self::Dome(p), Self::Dome(d)) => p.radius = d.radius,
            (Self::Elbow(p), Self::Elbow(d)) => {
                (p.bend_radius, p.pipe_radius) = (d.bend_radius, d.pipe_radius);
                p.inner_radius = or_none(p.inner_radius, d.pipe_radius / 2.0);
                p.angle = turn(p.angle, d.angle);
            }
            (Self::Sector(p), Self::Sector(d)) => {
                (p.radius, p.height) = (d.radius, d.height);
                p.inner_radius = or_none(p.inner_radius, d.radius / 2.0);
                p.angle = turn(p.angle, d.angle);
            }
            (Self::Gear(p), Self::Gear(d)) => {
                (p.radius, p.tooth_depth) = (d.radius, d.tooth_depth);
                p.height = d.height;
                p.hole_radius = or_none(p.hole_radius, d.hole_radius);
            }
            (Self::HexGrid(p), Self::HexGrid(d)) => p.size = d.size,
            (Self::Stairs(p), Self::Stairs(d)) => {
                (p.width, p.height, p.depth) = (d.width, d.height, d.depth);
            }
            (Self::Arch(p), Self::Arch(d)) => {
                (p.width, p.thickness, p.depth) = (d.width, d.thickness, d.depth);
                p.leg_height = or_none(p.leg_height, d.leg_height);
            }
            // Not reached: both are the same kind.
            _ => {}
        }
        p
    }

    /// The shape with its points and polygons named for the edits on top of
    /// it ([`crate::names`]).
    pub fn named_mesh(&self) -> Mesh {
        let mut mesh = self.mesh();
        let standard = self.at_standard_size();
        let shape = standard.shape();
        if shape.structure_fingerprint() == mesh.structure_fingerprint() {
            mesh.name_base_after(&shape, standard.nominal_box());
        } else {
            let own = mesh.clone();
            mesh.name_base_after(&own, self.nominal_box());
        }
        mesh.set_base_box(self.nominal_box());
        mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn names(mesh: &Mesh) -> Vec<u64> {
        mesh.vertices()
            .map(|(v, _)| mesh.trusted_point_name(v).unwrap())
            .collect()
    }

    #[test]
    fn every_primitive_names_its_points_apart_and_alike_at_any_size() {
        for p in Primitive::all() {
            let mesh = p.named_mesh();
            assert_eq!(mesh, p.mesh(), "{}: named, not changed", p.name());
            let own = names(&mesh);
            assert_eq!(
                own.iter().collect::<BTreeSet<_>>().len(),
                own.len(),
                "{}",
                p.name()
            );
            // The standard shape is point for point the shape itself.
            assert_eq!(
                p.at_standard_size().shape().structure_fingerprint(),
                p.shape().structure_fingerprint(),
                "{}",
                p.name()
            );
        }
        let torus = |radius, tube_radius| {
            Primitive::Torus(TorusParams {
                radius,
                tube_radius,
                ..Default::default()
            })
            .named_mesh()
        };
        assert_eq!(names(&torus(40.0, 10.0)), names(&torus(90.0, 11.0)));
    }

    #[test]
    fn more_sides_keep_the_names_of_the_points_that_stay() {
        let cylinder = |sides, radius| {
            Primitive::Cylinder(CylinderParams {
                sides,
                radius,
                ..Default::default()
            })
        };
        let few: BTreeSet<u64> = names(&cylinder(5, 50.0).named_mesh()).into_iter().collect();
        let many: BTreeSet<u64> = names(&cylinder(10, 70.0).named_mesh())
            .into_iter()
            .collect();
        assert!(few.is_subset(&many));
        // The box doesn't change with the sides.
        assert_eq!(
            cylinder(5, 50.0).nominal_box(),
            cylinder(12, 50.0).nominal_box()
        );
    }
}
