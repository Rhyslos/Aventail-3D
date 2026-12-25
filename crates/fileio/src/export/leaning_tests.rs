//! A turned object inside an unevenly scaled one leans, which no glTF node
//! can hold (decision 0323): the December 2026 review found it written as a
//! matrix that isn't a place, a turn and a scale (its C19), which programs
//! that take it apart show as another shape.

use super::*;
use scene::{Command, ObjectKind, PrimitiveKind, Transform};

/// A cylinder turned inside a cube scaled by `scale`, itself turned.
pub(crate) fn inside(scale: Vec3) -> (Document, ObjectId) {
    let mut doc = Document::new();
    let mut add = |kind: PrimitiveKind| {
        doc.execute(Command::Create(ObjectKind::Primitive(kind.standard())))
            .unwrap();
        doc.selection()[0]
    };
    let (outer, inner) = (add(PrimitiveKind::Cube), add(PrimitiveKind::Cylinder));
    doc.execute(Command::Move {
        ids: vec![inner],
        parent: Some(outer),
        index: 0,
    })
    .unwrap();
    doc.execute(Command::SetTransforms(vec![
        (
            outer,
            Transform {
                scale,
                rotation: Vec3::new(0.2, 0.0, 0.1),
                position: Vec3::new(10.0, 0.0, 5.0),
            },
        ),
        (
            inner,
            Transform {
                rotation: Vec3::new(0.7, 0.3, 0.0),
                position: Vec3::new(0.0, 200.0, 0.0),
                scale: Vec3::new(1.0, 1.5, 1.0),
            },
        ),
    ]))
    .unwrap();
    (doc, inner)
}

/// Whether `m` is a place, a turn and a scale.
fn is_plain(m: Mat4) -> bool {
    let (scale, turn, place) = m.to_scale_rotation_translation();
    Mat4::from_scale_rotation_translation(scale, turn, place).abs_diff_eq(m, 1e-4)
}

#[test]
fn a_leaning_object_goes_out_on_a_plain_node_in_the_same_place() {
    for (scale, leans) in [
        (Vec3::ONE, false),
        (Vec3::splat(2.0), false),
        (Vec3::new(3.0, 1.0, 1.0), true),
        (Vec3::new(-3.0, 1.0, 0.5), true),
    ] {
        let (doc, inner) = inside(scale);
        let options = ExportFormat::Glb.options(&ExportOptions::default());
        let out = prepare(&doc, &options);
        let object = out.iter().find(|o| o.id == inner).unwrap();
        let placed = options.to_file() * doc.scene().world_matrix(inner);
        assert_eq!(!is_plain(placed), leans, "{scale}");
        assert!(is_plain(object.pivot), "{scale}: {}", object.pivot);
        // Its pivot stays where it is.
        let pivot = placed.transform_point3(Vec3::ZERO);
        assert!(object.pivot.w_axis.truncate().abs_diff_eq(pivot, 1e-4));
        // The same shape in the world, as the OBJ has it.
        let normals = object.pivot.inverse().transpose();
        assert_eq!(object.local.polygons.len(), object.world.polygons.len());
        for (a, b) in object.local.points.iter().zip(&object.world.points) {
            let a = object.pivot.transform_point3(*a);
            assert!(a.abs_diff_eq(*b, 1e-4), "{scale}: {a}, not {b}");
        }
        let flipped = object.pivot.determinant() < 0.0;
        assert_eq!(flipped, scale.x < 0.0, "mirrored as before");
        for (a, b) in object.local.polygons.iter().zip(&object.world.polygons) {
            let mean = |mesh: &ExportMesh, p: &ExportPolygon| {
                let normals = p.corners.iter();
                normals
                    .map(|c| mesh.normals[c.normal as usize])
                    .sum::<Vec3>()
            };
            let a = normals.transform_vector3(mean(&object.local, a));
            let b = mean(&object.world, b);
            assert!(a.normalize().dot(b.normalize()) > 0.999, "{scale}");
        }
    }
}

#[test]
fn odd_placements_are_left_alone() {
    for m in [
        Mat4::ZERO,
        Mat4::from_scale(Vec3::new(1.0, 0.0, 1.0)),
        Mat4::from_cols_array(&[f32::NAN; 16]),
    ] {
        let (node, lean) = without_lean(m);
        assert_eq!(lean, Mat4::IDENTITY);
        assert_eq!(node.to_string(), m.to_string());
    }
}
