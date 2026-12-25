//! Tests for applying objects' placement (decision 0089): position,
//! rotation and scale go back to none while everything looks the same.

use crate::*;
use glam::{Mat4, Vec3};

/// A document with the standard cube placed by `transform`, and its id.
fn cube_placed(transform: Transform) -> (Document, ObjectId) {
    let mut doc = Document::new();
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(id, transform)]))
        .unwrap();
    (doc, id)
}

/// Every point of `id`'s shape, in the world, in order.
fn world_points(doc: &Document, id: ObjectId) -> Vec<Vec3> {
    let scene = doc.scene();
    let matrix = scene.shape_matrix(id);
    scene
        .evaluated(id)
        .unwrap()
        .mesh
        .vertices()
        .map(|(_, p)| matrix.transform_point3(p))
        .collect()
}

fn same_points(a: &[Vec3], b: &[Vec3]) {
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(b) {
        assert!(p.distance(*q) < 1e-2, "{p} {q}");
    }
}

fn stretched() -> Transform {
    Transform {
        position: Vec3::new(120.0, -30.0, 10.0),
        rotation: Vec3::new(0.6, 0.2, -0.3),
        scale: Vec3::new(2.0, 0.5, 1.5),
    }
}

#[test]
fn applying_rotation_and_scale_keeps_the_look_and_the_pivot() {
    let (mut doc, id) = cube_placed(stretched());
    let before = world_points(&doc, id);
    doc.execute(Command::ApplyTransforms {
        ids: vec![id],
        parts: ApplyParts::ROTATION_AND_SCALE,
    })
    .unwrap();
    assert_eq!(doc.undo_label(), Some("Apply rotation and scale"));
    let object = doc.scene().object(id).unwrap();
    assert_eq!(object.transform.rotation, Vec3::ZERO);
    assert_eq!(object.transform.scale, Vec3::ONE);
    assert_eq!(object.transform.position, stretched().position);
    same_points(&before, &world_points(&doc, id));
    // It is a primitive still, with the change recorded on top.
    assert!(matches!(object.kind, ObjectKind::Primitive(_)));
    assert!(matches!(
        *object.stack.layers()[0].entries.last().unwrap().operation,
        Operation::PlaceShape { .. }
    ));
    // No stretch left: new edits measure as they look.
    assert_eq!(stretch_of(doc.scene().shape_matrix(id)), Vec3::ONE);
    // One undo step takes it all back.
    doc.undo().unwrap();
    assert_eq!(doc.scene().object(id).unwrap().transform, stretched());
    assert!(
        doc.scene().object(id).unwrap().stack.layers().is_empty() || {
            doc.scene().object(id).unwrap().stack.layers()[0]
                .entries
                .is_empty()
        }
    );
    same_points(&before, &world_points(&doc, id));
}

#[test]
fn applying_everything_or_one_part_at_a_time() {
    for parts in [
        ApplyParts::ALL,
        ApplyParts {
            scale: true,
            ..ApplyParts::default()
        },
        ApplyParts {
            rotation: true,
            ..ApplyParts::default()
        },
        ApplyParts {
            position: true,
            ..ApplyParts::default()
        },
    ] {
        let (mut doc, id) = cube_placed(stretched());
        let before = world_points(&doc, id);
        doc.execute(Command::ApplyTransforms {
            ids: vec![id],
            parts,
        })
        .unwrap();
        let t = doc.scene().object(id).unwrap().transform;
        assert_eq!(t, parts.kept(stretched()), "{parts:?}");
        same_points(&before, &world_points(&doc, id));
    }
    assert_eq!(ApplyParts::ALL.name(), "position, rotation and scale");
    assert_eq!(ApplyParts::default().name(), "nothing");
}

#[test]
fn children_stay_put_and_moved_pivots_are_kept_in_the_shape() {
    let (mut doc, parent) = cube_placed(stretched());
    // A child sphere, placed in the parent.
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Sphere.standard(),
    )))
    .unwrap();
    let child = doc.selection()[0];
    doc.execute(Command::Move {
        ids: vec![child],
        parent: Some(parent),
        index: 0,
    })
    .unwrap();
    // At the parent's own place and turn, so that it doesn't lean.
    doc.execute(Command::SetTransforms(vec![(child, Transform::default())]))
        .unwrap();
    // The parent's pivot moved off its shape (decision 0068).
    doc.execute(Command::MovePivots(vec![(
        parent,
        Transform {
            position: stretched().position + Vec3::new(40.0, 0.0, 0.0),
            ..stretched()
        },
    )]))
    .unwrap();
    let (shape_before, child_before) = (world_points(&doc, parent), world_points(&doc, child));
    doc.execute(Command::ApplyTransforms {
        ids: vec![parent],
        parts: ApplyParts::ROTATION_AND_SCALE,
    })
    .unwrap();
    same_points(&shape_before, &world_points(&doc, parent));
    same_points(&child_before, &world_points(&doc, child));
    assert_eq!(
        doc.scene().object(parent).unwrap().offset,
        Transform::default()
    );
    // Both selected: the parent first, then the child; still in place.
    doc.execute(Command::ApplyTransforms {
        ids: vec![child, parent],
        parts: ApplyParts::ALL,
    })
    .unwrap();
    same_points(&shape_before, &world_points(&doc, parent));
    same_points(&child_before, &world_points(&doc, child));
    assert_eq!(
        doc.scene().world_matrix(child),
        Mat4::IDENTITY,
        "the child applied too"
    );
}

#[test]
fn a_mirrored_scale_still_faces_out_and_instances_and_groups_are_handled() {
    let (mut doc, id) = cube_placed(Transform {
        scale: Vec3::new(-1.0, 1.0, 1.0),
        ..Transform::default()
    });
    doc.execute(Command::ApplyTransforms {
        ids: vec![id],
        parts: ApplyParts::ALL,
    })
    .unwrap();
    let shape = doc.scene().evaluated(id).unwrap().mesh;
    assert!(mesh::cleanup::faces_facing_wrong(&shape).is_empty());
    // An instance is left alone; its original applies.
    let (mut doc, id) = cube_placed(stretched());
    doc.execute(Command::Duplicate {
        ids: vec![id],
        instances: true,
    })
    .unwrap();
    let instance = doc.selection()[0];
    doc.execute(Command::ApplyTransforms {
        ids: vec![instance],
        parts: ApplyParts::ALL,
    })
    .unwrap();
    assert_eq!(doc.scene().object(instance).unwrap().transform, stretched());
    // Nothing to apply: nothing recorded.
    let (mut doc, id) = cube_placed(Transform::default());
    let steps = doc.undo_steps();
    doc.execute(Command::ApplyTransforms {
        ids: vec![id],
        parts: ApplyParts::ALL,
    })
    .unwrap();
    assert_eq!(doc.undo_steps(), steps);
    // A squashed-flat object can't be applied into a usable shape.
    let (mut doc, id) = cube_placed(Transform {
        scale: Vec3::new(1.0, 0.0, 1.0),
        ..Transform::default()
    });
    assert!(
        doc.execute(Command::ApplyTransforms {
            ids: vec![id],
            parts: ApplyParts::ALL,
        })
        .is_err()
    );
    // A group's children stay put.
    let (mut doc, cube) = cube_placed(Transform::default());
    doc.execute(Command::Create(ObjectKind::Group)).unwrap();
    let group = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(group, stretched())]))
        .unwrap();
    doc.execute(Command::Move {
        ids: vec![cube],
        parent: Some(group),
        index: 0,
    })
    .unwrap();
    doc.execute(Command::SetTransforms(vec![(cube, Transform::default())]))
        .unwrap();
    let before = world_points(&doc, cube);
    doc.execute(Command::ApplyTransforms {
        ids: vec![group],
        parts: ApplyParts::ALL,
    })
    .unwrap();
    same_points(&before, &world_points(&doc, cube));
}

/// Every point of `id`'s final shape (mirror and modifiers in), in the
/// world, for the viewport and for an export, sorted.
fn seen(doc: &Document, id: ObjectId) -> [Vec<Vec3>; 2] {
    let scene = doc.scene();
    let matrix = scene.shape_matrix(id);
    [Purpose::Viewport, Purpose::Export].map(|purpose| {
        let result = scene.final_result(id, purpose).unwrap();
        assert!(result.problems.is_empty(), "{:?}", result.problems);
        let points = result
            .mesh
            .vertices()
            .map(|(_, p)| matrix.transform_point3(p));
        points.collect()
    })
}

/// How far any point of either is from the nearest of the other.
fn apart(a: &[Vec3], b: &[Vec3]) -> f32 {
    let furthest = |a: &[Vec3], b: &[Vec3]| {
        let nearest = |p: &Vec3| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min);
        a.iter().map(nearest).fold(0.0, f32::max)
    };
    furthest(a, b).max(furthest(b, a))
}

/// How far any point of `id`'s final shape in one document is from its
/// surface in the other, either way round.
fn surfaces_apart(one: &Document, other: &Document, id: ObjectId) -> f32 {
    let far = |a: &Document, b: &Document| {
        let shape = b.scene().exported_shape(id).unwrap();
        let tree = mesh::bvh::TriangleTree::of_mesh(&shape, b.scene().shape_matrix(id));
        let [_, points] = seen(a, id);
        let off = points.iter().map(|p| tree.nearest(*p).unwrap().distance);
        off.fold(0.0, f32::max)
    };
    far(one, other).max(far(other, one))
}

/// Half a cube, from x = 0 to 50.
fn half_cube() -> ObjectKind {
    let mut mesh = Primitive::Cube(mesh::CubeParams {
        segments: [2, 2, 2],
        ..Default::default()
    })
    .mesh();
    let left: Vec<FaceId> = mesh
        .faces()
        .filter(|(_, list)| {
            let x = |v: &VertexId| mesh.position(*v).unwrap().x;
            list.iter().map(x).sum::<f32>() < -1.0
        })
        .map(|(f, _)| f)
        .collect();
    mesh.delete_faces(&left);
    ObjectKind::Mesh(std::sync::Arc::new(mesh))
}

fn parts(position: bool, rotation: bool, scale: bool) -> ApplyParts {
    ApplyParts {
        position,
        rotation,
        scale,
    }
}

/// C12 of the December 2026 review: half a cube with symmetry, applied. It
/// looks the same, or it is refused.
#[test]
fn a_live_mirror_comes_along_or_applying_is_refused() {
    let quarter = std::f32::consts::FRAC_PI_2;
    let turned = |x: f32| Vec3::new(x, 0.0, 0.0);
    for (transform, parts, kept) in [
        (stretched(), parts(true, false, false), true),
        (stretched(), parts(false, true, true), false),
        (stretched(), parts(false, true, false), false),
        (
            Transform {
                rotation: Vec3::ZERO,
                ..stretched()
            },
            parts(true, true, true),
            true,
        ),
        (
            // A quarter turn: the X mirror becomes a Y mirror.
            Transform {
                rotation: turned(quarter),
                ..stretched()
            },
            parts(false, true, true),
            true,
        ),
        (
            Transform {
                scale: Vec3::new(-1.0, 1.0, 1.0),
                ..Default::default()
            },
            parts(false, false, true),
            true,
        ),
    ] {
        for (centre, on_object) in [
            (Vec3::ZERO, true),
            (Vec3::new(-5.0, 0.0, 0.0), true),
            (Vec3::ZERO, false),
        ] {
            let mut doc = Document::new();
            doc.execute(Command::Create(half_cube())).unwrap();
            let id = doc.selection()[0];
            doc.execute(Command::SetMirror {
                ids: vec![id],
                mirror: Some(LiveMirror {
                    centre,
                    on_object,
                    ..LiveMirror::across_x()
                }),
            })
            .unwrap();
            doc.execute(Command::SetTransforms(vec![(id, transform)]))
                .unwrap();
            let before = seen(&doc, id);
            let scene = doc.scene().clone();
            let ids = vec![id];
            let done = doc.execute(Command::ApplyTransforms { ids, parts });
            // A mirror in the world stays where it is, whatever applies.
            if kept || !on_object {
                done.unwrap();
                let now = seen(&doc, id);
                for (a, b) in before.iter().zip(&now) {
                    assert_eq!(a.len(), b.len(), "{transform:?} {parts:?}");
                    assert!(apart(a, b) < 0.02, "{transform:?} {parts:?}");
                }
                doc.undo().unwrap();
            } else {
                let why = done.unwrap_err().to_string();
                assert!(why.contains("live mirror"), "{why}");
            }
            assert_eq!(doc.scene(), &scene, "undone, or nothing changed");
        }
    }
}

/// A modifier of every kind that reads no cage, doing something to a cube,
/// some in more than one way.
fn every_kind(target: ObjectId, curve: ObjectId) -> Vec<ModifierKind> {
    use mesh::array::{ArrayLayout, ArrayOptions};
    use mesh::axis_deform::{AxisDeformKind, AxisDeformOptions};
    let mut wrap = ShrinkwrapSettings::of(target);
    // Small: a point nearest an edge of the target goes out along the
    // facing of either side of it, by chance.
    wrap.options.offset = 0.1;
    let array = |layout, relative| {
        ModifierKind::Array(ArraySettings {
            options: ArrayOptions {
                layout,
                relative,
                offset: Vec3::new(if relative { 1.5 } else { 130.0 }, 0.0, 0.0),
                spacing: Vec3::splat(if relative { 1.5 } else { 130.0 }),
                counts: [2, 2, 1],
                count: 3,
                radius: 90.0,
                ..Default::default()
            },
            centre: None,
        })
    };
    let bend = |kind| {
        ModifierKind::BendTwistTaper(AxisDeformOptions {
            kind,
            centre: Vec3::new(0.0, 0.0, 20.0),
            ..Default::default()
        })
    };
    let mut scatter = ScatterSettings::of(vec![target]);
    scatter.options.count = 5;
    vec![
        ModifierKind::Remesh(RemeshOptions {
            voxel_size: 9.0,
            smooth: 1,
        }),
        ModifierKind::Subdivide(Default::default()),
        ModifierKind::Decimate(DecimateOptions {
            ratio: 0.6,
            ..Default::default()
        }),
        ModifierKind::Scatter(scatter),
        ModifierKind::BendAlongCurve(CurveBendSettings::of(curve)),
        ModifierKind::Shrinkwrap(wrap),
        ModifierKind::WeightedNormals(Default::default()),
        ModifierKind::LiveBevel(mesh::live_bevel::LiveBevelOptions {
            width: 4.0,
            segments: 2,
            ..Default::default()
        }),
        ModifierKind::Shell(Default::default()),
        ModifierKind::Displace(Default::default()),
        ModifierKind::Struts(Default::default()),
        ModifierKind::Triangulate(Default::default()),
        array(ArrayLayout::Line, false),
        array(ArrayLayout::Line, true),
        array(ArrayLayout::Grid, false),
        array(ArrayLayout::Radial, false),
        bend(AxisDeformKind::Bend),
        bend(AxisDeformKind::Twist),
        bend(AxisDeformKind::Taper),
    ]
}

/// Every kind of modifier through every kind of placement: applied, the
/// final shape is the same; or it is refused, by name.
#[test]
fn modifiers_look_the_same_after_applying_or_are_named() {
    let place = |position, rotation, scale| Transform {
        position,
        rotation,
        scale,
    };
    let (still, none) = (Vec3::ZERO, Vec3::ZERO);
    let turn = Vec3::new(0.6, 0.2, -0.3);
    let far = Vec3::new(120.0, -30.0, 10.0);
    let all = parts(true, true, true);
    let changes = [
        ("moved", place(far, none, Vec3::ONE), all),
        ("turned", place(still, turn, Vec3::ONE), all),
        ("doubled", place(still, none, Vec3::splat(2.0)), all),
        (
            "doubled and turned",
            place(far, turn, Vec3::splat(2.0)),
            parts(false, true, true),
        ),
        (
            "stretched",
            place(still, none, Vec3::new(2.0, 1.0, 0.5)),
            all,
        ),
        (
            "mirrored",
            place(still, none, Vec3::new(-1.0, 1.0, 1.0)),
            all,
        ),
    ];
    let mut kept = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for (name, transform, parts) in changes {
        let mut start = Document::new();
        let cube = Primitive::Cube(mesh::CubeParams {
            size: Vec3::new(100.0, 60.0, 80.0),
            segments: [3, 2, 4],
        });
        start
            .execute(Command::Create(ObjectKind::Primitive(cube)))
            .unwrap();
        let id = start.selection()[0];
        // What the modifiers read, standing in the world.
        let mut add = |kind: ObjectKind, at: Vec3| {
            start.execute(Command::Create(kind)).unwrap();
            let made = start.selection()[0];
            let transform = Transform {
                position: at,
                ..Default::default()
            };
            start
                .execute(Command::SetTransforms(vec![(made, transform)]))
                .unwrap();
            made
        };
        let ball = PrimitiveKind::Sphere.standard();
        let target = add(ObjectKind::Primitive(ball), Vec3::new(5.0, 9.0, 0.0));
        let line = mesh::curve::Curve::corners(
            &[
                Vec3::ZERO,
                Vec3::new(200.0, 0.0, 0.0),
                Vec3::new(300.0, 90.0, 0.0),
            ],
            false,
        );
        let curve = add(
            ObjectKind::Curve(CurveObject::line(CurveShape::Points(line.unwrap()))),
            Vec3::ZERO,
        );
        let kinds = every_kind(target, curve);
        for kind in kinds {
            let mut doc = start.clone();
            let ids = vec![id];
            doc.execute(Command::AddModifier {
                ids: ids.clone(),
                kind: kind.clone(),
            })
            .unwrap();
            doc.execute(Command::SetTransforms(vec![(id, transform)]))
                .unwrap();
            let what = format!("{} {name}", kind.name());
            let before = seen(&doc, id);
            let scene = doc.scene().clone();
            let old = doc.clone();
            match doc.execute(Command::ApplyTransforms { ids, parts }) {
                Ok(_) if matches!(kind, ModifierKind::Decimate(_)) => {
                    // Which of two edges just as flat goes first is chance:
                    // the same surface, with other points on its flat parts.
                    let off = surfaces_apart(&old, &doc, id);
                    assert!(off < 0.05, "{what}: {off} cm");
                    kept.entry(name).or_default().push(kind.name());
                }
                Ok(_) => {
                    for (a, b) in before.iter().zip(&seen(&doc, id)) {
                        assert_eq!(a.len(), b.len(), "{what}");
                        let off = apart(a, b);
                        assert!(off < 0.1, "{what}: {off} cm");
                    }
                    kept.entry(name).or_default().push(kind.name());
                }
                Err(why) => {
                    let why = why.to_string();
                    assert!(why.contains(kind.name()), "{what}: {why}");
                    assert_eq!(doc.scene(), &scene, "{what}");
                }
            }
        }
    }
    // The promise is kept wherever it can be, not just refused.
    for (change, most) in [
        ("moved", 13),
        ("turned", 8),
        ("doubled", 16),
        ("stretched", 1),
    ] {
        let n = kept.get(change).map_or(0, Vec::len);
        assert!(n >= most, "{change}: {:?}", kept.get(change));
    }
}

/// Instances of an applied shape stay as they are, or it is refused.
#[test]
fn instances_of_an_applied_shape_stay_as_they_are() {
    let even = Transform {
        scale: Vec3::splat(1.5),
        ..stretched()
    };
    for (transform, kept) in [(even, true), (stretched(), false)] {
        let (mut doc, id) = cube_placed(transform);
        doc.execute(Command::Duplicate {
            ids: vec![id],
            instances: true,
        })
        .unwrap();
        let copy = doc.selection()[0];
        let aside = Transform {
            rotation: Vec3::new(0.0, 1.0, 0.0),
            ..Default::default()
        };
        doc.execute(Command::SetTransforms(vec![(copy, aside)]))
            .unwrap();
        let before = world_points(&doc, copy);
        let done = doc.execute(Command::ApplyTransforms {
            ids: vec![id],
            parts: ApplyParts::ROTATION_AND_SCALE,
        });
        if kept {
            done.unwrap();
        } else {
            assert!(done.unwrap_err().to_string().contains("instances"));
        }
        same_points(&before, &world_points(&doc, copy));
    }
}
