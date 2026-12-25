//! Objects stay where they are in the world when they are grouped, ungrouped
//! or dragged between groups (decision 0331).

use crate::{Command, Document, LiveMirror, ObjectId, ObjectKind, PrimitiveKind, Transform};
use glam::{Mat4, Vec3};

fn cube(doc: &mut Document, at: Transform) -> ObjectId {
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(id, at)])).unwrap();
    id
}

fn group(doc: &mut Document, ids: &[ObjectId], at: Transform) -> ObjectId {
    doc.execute(Command::Group(ids.to_vec())).unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(id, at)])).unwrap();
    id
}

fn turned(heading: f32, pitch: f32, bank: f32) -> Transform {
    Transform {
        position: Vec3::new(120.0, -35.0, 60.0),
        rotation: Vec3::new(heading, pitch, bank),
        ..Transform::default()
    }
}

fn scaled(mut at: Transform, scale: Vec3) -> Transform {
    at.scale = scale;
    at
}

/// How far any corner of the object's shape is from where it was.
fn moved(doc: &Document, id: ObjectId, was: &Mat4) -> f32 {
    let now = doc.scene().shape_matrix(id);
    let bounds = doc.scene().evaluated(id).unwrap().mesh.bounds().unwrap();
    (0..8)
        .map(|i| {
            let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
            let corner = Vec3::new(
                pick(1, bounds.min.x, bounds.max.x),
                pick(2, bounds.min.y, bounds.max.y),
                pick(4, bounds.min.z, bounds.max.z),
            );
            was.transform_point3(corner)
                .distance(now.transform_point3(corner))
        })
        .fold(0.0, f32::max)
}

#[test]
fn ungrouping_leaves_everything_where_it_is() {
    for at in [
        turned(0.0, 0.0, 0.0),
        turned(0.7, -0.3, 1.1),
        scaled(turned(0.7, -0.3, 1.1), Vec3::splat(2.5)),
        // Mirrored groups too.
        scaled(turned(0.7, -0.3, 1.1), Vec3::new(-1.0, 1.0, 1.0)),
        scaled(turned(0.2, 0.0, 0.0), Vec3::splat(-0.5)),
        // Stretched, with nothing turned in it.
        scaled(turned(0.7, -0.3, 1.1), Vec3::new(3.0, 0.5, 1.0)),
    ] {
        let mut doc = Document::new();
        let a = cube(&mut doc, Transform::default());
        let b = cube(
            &mut doc,
            Transform {
                position: Vec3::new(300.0, 10.0, -20.0),
                scale: Vec3::new(1.0, 2.0, 0.25),
                ..Transform::default()
            },
        );
        let holder = group(&mut doc, &[a, b], at);
        let before = [a, b].map(|id| doc.scene().shape_matrix(id));
        let scene = doc.scene().clone();
        doc.execute(Command::Ungroup(vec![holder])).unwrap();
        for (id, was) in [a, b].iter().zip(&before) {
            assert_eq!(doc.scene().parent(*id), None);
            assert!(moved(&doc, *id, was) < 0.01, "{at:?}");
        }
        // One step back, and everything is exactly as it was.
        assert!(doc.undo().is_some());
        assert_eq!(*doc.scene(), scene);
        assert!(doc.redo().is_some());
        for (id, was) in [a, b].iter().zip(&before) {
            assert!(moved(&doc, *id, was) < 0.01);
        }
    }
}

#[test]
fn dragging_between_groups_keeps_the_place_and_undoes_in_one_step() {
    let mut doc = Document::new();
    let a = cube(&mut doc, turned(0.4, 0.2, -0.9));
    let b = cube(&mut doc, turned(1.4, 0.0, 0.3));
    let first = group(
        &mut doc,
        &[a],
        scaled(turned(0.3, 0.1, 0.2), Vec3::splat(2.0)),
    );
    let second = group(
        &mut doc,
        &[b],
        scaled(turned(-1.0, 0.5, 0.0), Vec3::splat(0.4)),
    );
    let was = doc.scene().shape_matrix(a);
    let scene = doc.scene().clone();
    for parent in [Some(second), None, Some(first), Some(second)] {
        doc.execute(Command::Move {
            ids: vec![a],
            parent,
            index: 0,
        })
        .unwrap();
        assert_eq!(doc.scene().parent(a), parent);
        assert!(moved(&doc, a, &was) < 0.01, "{parent:?}");
    }
    for _ in 0..4 {
        assert!(doc.undo().is_some());
    }
    assert_eq!(*doc.scene(), scene);
}

#[test]
fn out_and_in_a_hundred_times_wears_nothing_down() {
    let mut doc = Document::new();
    let a = cube(&mut doc, turned(0.4, 0.2, -0.9));
    let holder = group(
        &mut doc,
        &[a],
        scaled(turned(2.9, 1.5, 0.2), Vec3::splat(3.0)),
    );
    let was = doc.scene().shape_matrix(a);
    for _ in 0..100 {
        for parent in [None, Some(holder)] {
            doc.execute(Command::Move {
                ids: vec![a],
                parent,
                index: 0,
            })
            .unwrap();
        }
    }
    assert!(moved(&doc, a, &was) < 0.05, "{}", moved(&doc, a, &was));
}

#[test]
fn a_group_that_places_nothing_keeps_the_very_numbers() {
    let mut doc = Document::new();
    let at = scaled(turned(0.123, 0.456, 3.0), Vec3::new(1.1, -2.0, 0.3));
    let a = cube(&mut doc, at);
    let holder = group(&mut doc, &[a], Transform::default());
    assert_eq!(doc.scene().object(a).unwrap().transform, at);
    doc.execute(Command::Ungroup(vec![holder])).unwrap();
    assert_eq!(doc.scene().object(a).unwrap().transform, at);
}

#[test]
fn grouping_objects_of_different_groups_moves_none() {
    let mut doc = Document::new();
    let a = cube(&mut doc, Transform::default());
    let b = cube(&mut doc, turned(1.0, 0.0, 0.0));
    let _ = group(
        &mut doc,
        &[a],
        scaled(turned(0.5, 0.0, 0.4), Vec3::splat(2.0)),
    );
    let before = [a, b].map(|id| doc.scene().shape_matrix(id));
    // The new group goes in the first one's place, so `b` moves in.
    doc.execute(Command::Group(vec![a, b])).unwrap();
    for (id, was) in [a, b].iter().zip(&before) {
        assert!(moved(&doc, *id, was) < 0.01);
    }
}

#[test]
fn a_leaning_shape_is_put_as_near_as_can_be() {
    let mut doc = Document::new();
    let a = cube(&mut doc, turned(0.6, 0.0, 0.0));
    let holder = group(
        &mut doc,
        &[a],
        scaled(turned(0.4, 0.0, 0.0), Vec3::new(2.0, 1.0, 1.0)),
    );
    let place = doc.scene().world_matrix(a);
    doc.execute(Command::Ungroup(vec![holder])).unwrap();
    let object = doc.scene().object(a).unwrap().transform;
    // Its turning point hasn't moved.
    assert!(object.position.distance(place.w_axis.truncate()) < 1e-3);
    // No nudge of the turn or the scale comes nearer.
    let away = |t: &Transform| {
        let m = t.matrix();
        (0..3)
            .map(|i| (m.col(i) - place.col(i)).length_squared())
            .sum::<f32>()
    };
    let best = away(&object);
    assert!(best > 0.01, "it leaned");
    for axis in 0..3 {
        for step in [-0.02, 0.02] {
            let mut turned = object;
            turned.rotation[axis] += step;
            assert!(away(&turned) >= best - 1e-5);
            let mut sized = object;
            sized.scale[axis] += step;
            assert!(away(&sized) >= best - 1e-5);
        }
    }
}

#[test]
fn a_flattened_group_keeps_the_numbers_and_never_fails() {
    for scale in [Vec3::ZERO, Vec3::new(1.0, 1.0, 0.0), Vec3::splat(1e-20)] {
        let mut doc = Document::new();
        let a = cube(&mut doc, turned(0.6, 0.1, 0.0));
        let inside = doc.scene().object(a).unwrap().transform;
        let holder = group(&mut doc, &[a], Transform::default());
        doc.execute(Command::SetTransforms(vec![(
            holder,
            scaled(turned(0.1, 0.0, 0.0), scale),
        )]))
        .unwrap();
        doc.execute(Command::Ungroup(vec![holder])).unwrap();
        assert_eq!(doc.scene().object(a).unwrap().transform, inside);
        assert!(doc.scene().shape_matrix(a).is_finite());
    }
}

#[test]
fn mirrors_and_instances_stay_with_their_shapes() {
    let mut doc = Document::new();
    let a = cube(&mut doc, turned(0.6, 0.1, 0.0));
    for (on_object, axes) in [(true, [true, false, false]), (false, [false, true, false])] {
        doc.execute(Command::SetMirror {
            ids: vec![a],
            mirror: Some(LiveMirror {
                axes,
                centre: Vec3::new(10.0, -5.0, 0.0),
                weld_distance: 0.1,
                on_object,
            }),
        })
        .unwrap();
        doc.execute(Command::Duplicate {
            ids: vec![a],
            instances: true,
        })
        .unwrap();
        let instance = doc.selection()[0];
        let holder = group(
            &mut doc,
            &[a, instance],
            scaled(turned(0.9, 0.3, 0.0), Vec3::splat(1.5)),
        );
        let places = |doc: &Document| {
            let mut out = Vec::new();
            for id in [a, instance] {
                let place = doc.scene().shape_matrix(id);
                out.push(place);
                out.extend(doc.scene().mirror_copies(id).iter().map(|c| place * *c));
            }
            out
        };
        let before = places(&doc);
        assert!(before.len() > 2, "a mirrored half");
        doc.execute(Command::Ungroup(vec![holder])).unwrap();
        for (was, now) in before.iter().zip(places(&doc)) {
            for corner in [Vec3::ZERO, Vec3::splat(50.0), Vec3::new(-50.0, 50.0, 100.0)] {
                let (p, q) = (was.transform_point3(corner), now.transform_point3(corner));
                assert!(p.distance(q) < 0.02, "{p} {q}");
            }
        }
        // The original taken out alone: the instance doesn't move either.
        doc.execute(Command::Delete(vec![instance])).unwrap();
    }
}

#[test]
fn random_groups_never_move_a_shape_that_does_not_lean() {
    // The same numbers every time.
    let mut seed = 0x1234_5678_u32;
    let mut next = |low: f32, high: f32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * (seed >> 8) as f32 / 16_777_215.0
    };
    for _ in 0..300 {
        let mut any = |stretch: bool| {
            let size = next(0.2, 4.0);
            Transform {
                position: Vec3::new(
                    next(-900.0, 900.0),
                    next(-900.0, 900.0),
                    next(-900.0, 900.0),
                ),
                rotation: Vec3::new(next(-3.1, 3.1), next(-3.1, 3.1), next(-3.1, 3.1)),
                scale: if stretch {
                    Vec3::new(next(0.2, 4.0), next(-4.0, -0.2), next(0.2, 4.0))
                } else {
                    Vec3::splat(size)
                },
            }
        };
        // A stretched shape in evenly sized groups, three deep.
        let (shape, inner, outer) = (any(true), any(false), any(false));
        let mut doc = Document::new();
        let a = cube(&mut doc, shape);
        let first = group(&mut doc, &[a], inner);
        let second = group(&mut doc, &[first], outer);
        let was = doc.scene().shape_matrix(a);
        doc.execute(Command::Ungroup(vec![second])).unwrap();
        doc.execute(Command::Ungroup(vec![first])).unwrap();
        assert_eq!(doc.scene().parent(a), None);
        assert!(moved(&doc, a, &was) < 0.1, "{shape:?} {inner:?} {outer:?}");
    }
}
