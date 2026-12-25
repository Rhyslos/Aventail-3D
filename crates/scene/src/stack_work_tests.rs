//! Tests for how much asking about an object's modifiers costs on the
//! interface thread: a source's modifiers are worked out by the job that
//! reads it, never while gathering it; a heavy job's work estimate is kept
//! while nothing changes; and an export's problems are only reported once
//! worked out.

use crate::*;
use glam::Vec3;
use std::sync::Arc;

pub(crate) fn create(doc: &mut Document, kind: PrimitiveKind) -> ObjectId {
    doc.execute(Command::Create(ObjectKind::Primitive(kind.standard())))
        .unwrap();
    doc.selection()[0]
}

fn add(doc: &mut Document, id: ObjectId, kind: ModifierKind) {
    doc.execute(Command::AddModifier {
        ids: vec![id],
        kind,
    })
    .unwrap();
}

pub(crate) fn subdivide(levels: u32) -> ModifierKind {
    ModifierKind::Subdivide(SubdivideOptions {
        levels,
        export_levels: levels,
        hard_edges_sharp: false,
    })
}

/// A cube shrink-wrapped onto a sphere smoothed by Subdivide: the cube and
/// the sphere.
fn cube_wrapped_onto_a_smoothed_sphere() -> (Document, ObjectId, ObjectId) {
    let mut doc = Document::new();
    let cube = create(&mut doc, PrimitiveKind::Cube);
    let sphere = create(&mut doc, PrimitiveKind::Sphere);
    add(&mut doc, sphere, subdivide(1));
    add(
        &mut doc,
        cube,
        ModifierKind::Shrinkwrap(ShrinkwrapSettings::of(sphere)),
    );
    (doc, cube, sphere)
}

pub(crate) fn state(scene: &Scene, id: ObjectId, purpose: Purpose) -> Option<StackState> {
    let input = scene.unmodified_shape(id).unwrap();
    scene.stack_state(id, purpose, input)
}

fn job(scene: &Scene, id: ObjectId) -> StackJob {
    match state(scene, id, Purpose::Viewport) {
        Some(StackState::Needed(job)) => job,
        other => panic!("{other:?}"),
    }
}

#[test]
fn gathering_a_source_never_works_out_its_modifiers() {
    let (doc, cube, sphere) = cube_wrapped_onto_a_smoothed_sphere();
    let scene = doc.scene();
    let sphere_work = job(scene, sphere).work();
    let cube_job = job(scene, cube);
    // The sphere's Subdivide is still to do: asking about the cube didn't
    // do it, and the cube's job counts it.
    assert!(matches!(
        state(scene, sphere, Purpose::Viewport),
        Some(StackState::Needed(_))
    ));
    assert!(cube_job.work() >= sphere_work);
    // Running the cube's job works the sphere out on the way, and both are
    // kept.
    let done = cube_job.run();
    let wrapped = done.result().mesh;
    scene.store_stack(done);
    assert!(matches!(
        state(scene, sphere, Purpose::Viewport),
        Some(StackState::Ready(_))
    ));
    match state(scene, cube, Purpose::Viewport) {
        Some(StackState::Ready(result)) => assert!(Arc::ptr_eq(&result.mesh, &wrapped)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_source_worked_out_by_the_reader_gives_the_same_shape() {
    // Worked out the old way, the sphere first.
    let (doc, cube, sphere) = cube_wrapped_onto_a_smoothed_sphere();
    let scene = doc.scene();
    scene.shown_shape(sphere).unwrap();
    let expected = scene.shown_shape(cube).unwrap();
    // And by the cube's job, the sphere inside it.
    let (doc, cube, _) = cube_wrapped_onto_a_smoothed_sphere();
    let scene = doc.scene();
    let wrapped = scene.shown_shape(cube).unwrap();
    assert_eq!(*wrapped, *expected);
    // And for an export.
    assert_eq!(
        *scene.exported_shape(cube).unwrap(),
        *doc.scene().exported_shape(cube).unwrap()
    );
}

#[test]
fn an_instance_of_a_reader_works_its_source_out_in_the_originals_space() {
    let (mut doc, cube, _) = cube_wrapped_onto_a_smoothed_sphere();
    doc.execute(Command::Duplicate {
        ids: vec![cube],
        instances: true,
    })
    .unwrap();
    let instance = doc.selection()[0];
    doc.execute(Command::SetTransforms(vec![(
        instance,
        Transform {
            position: Vec3::new(500.0, 0.0, 0.0),
            ..Transform::default()
        },
    )]))
    .unwrap();
    let scene = doc.scene();
    // The instance first, so its job works the sphere out.
    let done = job(scene, instance).run();
    let shown = done.result().mesh;
    scene.store_stack(done);
    assert_eq!(*shown, *scene.shown_shape(cube).unwrap());
}

#[test]
fn a_heavy_jobs_estimate_is_kept_while_nothing_changes() {
    let mut doc = Document::new();
    let ball = Arc::new(mesh::samples::heavy_ball(40_000, 100.0));
    doc.execute(Command::Create(ObjectKind::Mesh(Arc::clone(&ball))))
        .unwrap();
    let id = doc.selection()[0];
    add(&mut doc, id, subdivide(1));
    let scene = doc.scene();
    let first = job(scene, id).work();
    assert!(first >= MODIFIERS_IN_BACKGROUND_FROM);
    assert_eq!(scene.stacks.estimates_kept(), 1);
    // Asked again (as every frame does while it is worked out elsewhere):
    // the same, from what was kept.
    assert_eq!(job(scene, id).work(), first);
    assert_eq!(scene.stacks.estimates_kept(), 1);
    // Worked out and kept: the estimate goes.
    scene.store_stack(job(scene, id).run());
    assert_eq!(scene.stacks.estimates_kept(), 0);
    // A changed setting is a new estimate.
    let mut changed = scene.modifiers(id)[0].clone();
    changed.kind = subdivide(2);
    doc.execute(Command::ChangeModifier {
        id,
        index: 0,
        modifier: changed,
    })
    .unwrap();
    let scene = doc.scene();
    assert!(job(scene, id).work() > first);
}

#[test]
fn an_exports_problems_are_only_those_worked_out() {
    // Remesh, not shown in the viewport, can't remesh an open plane.
    let mut doc = Document::new();
    let plane = create(&mut doc, PrimitiveKind::Plane);
    add(
        &mut doc,
        plane,
        ModifierKind::Remesh(RemeshOptions::default()),
    );
    let mut hidden = doc.scene().modifiers(plane)[0].clone();
    hidden.in_viewport = false;
    doc.execute(Command::ChangeModifier {
        id: plane,
        index: 0,
        modifier: hidden,
    })
    .unwrap();
    let scene = doc.scene();
    // Asking doesn't work the export out.
    assert!(scene.modifier_problems(plane).is_empty());
    assert!(matches!(
        state(scene, plane, Purpose::Export),
        Some(StackState::Needed(_))
    ));
    // The light job to do elsewhere; once it's in, the problem shows.
    let job = scene.export_problems_job(plane).expect("light work to do");
    assert_eq!(job.purpose(), Purpose::Export);
    scene.store_stack(job.run());
    let problems = scene.modifier_problems(plane);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].0, 0);
    // Nothing more to do.
    assert!(scene.export_problems_job(plane).is_none());
}

#[test]
fn an_object_shown_as_exported_needs_no_export_job() {
    let mut doc = Document::new();
    let cube = create(&mut doc, PrimitiveKind::Cube);
    add(
        &mut doc,
        cube,
        ModifierKind::Triangulate(Default::default()),
    );
    assert!(doc.scene().export_problems_job(cube).is_none());
}

#[test]
fn estimates_count_what_remesh_and_quadify_really_do() {
    // A million-polygon shape remeshed coarsely still measures every
    // triangle: about 2 s, not the few grid points' worth.
    let ball = mesh::samples::heavy_ball(100_000, 100.0);
    let coarse = ModifierKind::Remesh(RemeshOptions {
        voxel_size: 50.0,
        smooth: 0,
    });
    assert!(coarse.work(&ball, Purpose::Viewport) >= MODIFIERS_IN_BACKGROUND_FROM);
    // Quadify looks at every polygon, not only the few triangles to join
    // (the ball is quads, but for its poles).
    let quadify = ModifierKind::Quadify(Default::default());
    assert!(mesh::quadify::triangle_count(&ball) / 2 < MODIFIERS_IN_BACKGROUND_FROM);
    assert!(quadify.work(&ball, Purpose::Viewport) >= MODIFIERS_IN_BACKGROUND_FROM);
    // A Live bevel heavy for its size alone doesn't look for its edges.
    let bevel = ModifierKind::LiveBevel(Default::default());
    assert_eq!(bevel.work(&ball, Purpose::Viewport), ball.face_count() / 5);
    // Scatter reads its whole surface to find where copies go, however
    // few they are.
    let scatter = ModifierKind::Scatter(ScatterSettings::of(Vec::new()));
    assert!(scatter.work(&ball, Purpose::Viewport) >= MODIFIERS_IN_BACKGROUND_FROM);
    // A small one does, and stays light.
    let cube = PrimitiveKind::Cube.standard().mesh();
    assert!(bevel.work(&cube, Purpose::Viewport) < MODIFIERS_IN_BACKGROUND_FROM);
    assert!(coarse.work(&cube, Purpose::Viewport) < MODIFIERS_IN_BACKGROUND_FROM);
}

/// An array of `count` copies in a row along X or Y.
fn array(count: u32, across: bool) -> ModifierKind {
    let offset = if across { Vec3::Y } else { Vec3::X };
    ModifierKind::Array(ArraySettings {
        options: ArrayOptions {
            count,
            offset: offset * 120.0,
            relative: false,
            ..ArrayOptions::default()
        },
        centre: None,
    })
}

/// A cylinder with `kinds` on it, one after another.
fn stacked(kinds: &[ModifierKind]) -> (Document, ObjectId) {
    let mut doc = Document::new();
    let id = create(&mut doc, PrimitiveKind::Cylinder);
    for kind in kinds {
        add(&mut doc, id, kind.clone());
    }
    (doc, id)
}

#[test]
fn a_modifiers_work_is_told_from_what_the_one_before_it_makes() {
    // S10: each was estimated on the shape before the stack, so these
    // counted as light and froze the window on every frame of a drag.
    let bevel = ModifierKind::LiveBevel(LiveBevelOptions::default());
    let decimate = ModifierKind::Decimate(DecimateOptions::default());
    let struts = ModifierKind::Struts(StrutsOptions::default());
    let heavy = [
        ("array, bevel", vec![array(300, false), bevel.clone()]),
        ("array, subdivide", vec![array(300, false), subdivide(2)]),
        ("subdivide, decimate", vec![subdivide(5), decimate.clone()]),
        (
            "a grid of arrays",
            vec![array(300, false), array(300, true)],
        ),
        ("struts of struts", vec![struts.clone(), struts]),
    ];
    for (name, kinds) in &heavy {
        let (doc, id) = stacked(kinds);
        let work = job(doc.scene(), id).work();
        assert!(work >= MODIFIERS_IN_BACKGROUND_FROM, "{name}: {work}");
    }
    // Alone, and after one that makes the shape smaller, they stay light.
    let light = [
        vec![array(300, false)],
        vec![bevel],
        vec![decimate, array(20, false)],
    ];
    for kinds in &light {
        let (doc, id) = stacked(kinds);
        let work = job(doc.scene(), id).work();
        assert!(work < MODIFIERS_IN_BACKGROUND_FROM, "{kinds:?}: {work}");
    }
}

#[test]
fn a_level_of_detail_counts_its_stack_the_same_way() {
    let (mut doc, id) = stacked(&[array(300, false), array(100, true)]);
    let lods = Lods {
        on: true,
        preview: 1,
        ..Lods::default()
    };
    doc.execute(Command::SetLods {
        ids: vec![id],
        lods,
    })
    .unwrap();
    let Some(LodState::Needed(job)) = doc.scene().lod_state(id) else {
        panic!("levels to make");
    };
    assert!(job.work() >= LODS_IN_BACKGROUND_FROM);
}

#[test]
fn how_many_polygons_a_modifier_makes_is_told_about_right() {
    use crate::modifier::SourceShape;
    let shell = ModifierKind::Shell(ShellOptions::default());
    let struts = ModifierKind::Struts(StrutsOptions::default());
    let bevel = |segments: u32| {
        ModifierKind::LiveBevel(LiveBevelOptions {
            segments,
            ..LiveBevelOptions::default()
        })
    };
    let remesh = ModifierKind::Remesh(RemeshOptions {
        voxel_size: 10.0,
        ..RemeshOptions::default()
    });
    let kinds = [
        (array(40, false), 1.0..1.01),
        (subdivide(3), 1.0..1.01),
        (shell, 1.0..1.01),
        (struts, 0.9..1.2),
        (bevel(1), 0.8..2.0),
        (bevel(12), 0.8..3.0),
        (remesh, 0.9..3.0),
        (
            ModifierKind::Triangulate(TriangulateOptions::default()),
            1.0..2.0,
        ),
        (ModifierKind::Decimate(DecimateOptions::default()), 0.5..1.6),
    ];
    for shape in [PrimitiveKind::Cube, PrimitiveKind::Cylinder] {
        for (kind, right) in &kinds {
            let mut doc = Document::new();
            let id = create(&mut doc, shape);
            let input = doc.scene().unmodified_shape(id).unwrap();
            let none: &[SourceShape] = &[];
            let told = kind.polygons_told(&input, none);
            add(&mut doc, id, kind.clone());
            let made = doc.scene().shown_shape(id).unwrap().face_count();
            let ratio = told as f64 / made as f64;
            assert!(
                right.contains(&ratio),
                "{shape:?} {kind:?}: {told} for {made}"
            );
        }
    }
}

#[test]
fn a_stack_there_is_no_memory_for_is_refused_and_the_rest_goes_on() {
    // S10: a thousand arrays of a thousand cylinders make 18 million
    // polygons, under the limit of 30 million; making them took all the
    // memory and ended the app.
    use crate::room::tests::PRETEND;
    PRETEND.set(Some(3 << 30));
    let (doc, id) = stacked(&[array(1000, false), array(1000, true), subdivide(1)]);
    let found = doc.scene().final_result(id, Purpose::Viewport).unwrap();
    let [(place, why)] = found.problems.as_slice() else {
        panic!("{:?}", found.problems);
    };
    assert_eq!(*place, 1, "the second array");
    assert!(why.starts_with("the result would have about 18000000 polygons"));
    assert!(why.contains("memory free"), "{why}");
    // What came before it is still there, and what comes after works on
    // that.
    let one_row = doc.scene().unmodified_shape(id).unwrap().face_count() * 1000;
    assert!(found.mesh.face_count() > one_row * 3);
    // The same project where there is room for it: nothing in it changed.
    PRETEND.set(None);
    let again = doc.clone();
    let Some(StackState::Needed(job)) = state(again.scene(), id, Purpose::Viewport) else {
        panic!("worked out anew");
    };
    assert!(job.work() > MODIFIERS_IN_BACKGROUND_FROM);
}

#[test]
fn a_single_modifier_too_big_for_the_memory_is_refused_as_well() {
    use crate::room::tests::PRETEND;
    PRETEND.set(Some(1 << 30));
    let (doc, id) = stacked(&[ModifierKind::Array(ArraySettings {
        options: ArrayOptions {
            layout: ArrayLayout::Grid,
            counts: [400, 200, 1],
            ..ArrayOptions::default()
        },
        centre: None,
    })]);
    let found = doc.scene().final_result(id, Purpose::Export).unwrap();
    assert_eq!(found.problems.len(), 1, "{:?}", found.problems);
    PRETEND.set(None);
}
