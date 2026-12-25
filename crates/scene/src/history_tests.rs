//! Tests for the undo history's memory budget.

use crate::*;
use std::sync::Arc;

fn create_group(doc: &mut Document) {
    doc.execute(Command::Create(ObjectKind::Group)).unwrap();
}

/// A plain-mesh object as large as a standard sphere.
fn big_mesh() -> ObjectKind {
    ObjectKind::Mesh(Arc::new(PrimitiveKind::Sphere.standard().mesh()))
}

/// Checks the running total matches the steps kept.
fn check_total(doc: &Document) {
    assert_eq!(doc.history_memory(), doc.history().measured());
}

#[test]
fn the_standard_budget_is_two_gigabytes() {
    assert_eq!(
        HistoryLimit::STANDARD,
        HistoryLimit::Bytes(2 * 1024 * 1024 * 1024)
    );
    let doc = Document::new();
    assert_eq!(doc.history_limit(), HistoryLimit::STANDARD);
    assert_eq!(doc.history_memory(), 0);
    assert_eq!(doc.forgotten_steps(), 0);
}

#[test]
fn memory_grows_with_steps_and_moves_between_undo_and_redo() {
    let mut doc = Document::new();
    create_group(&mut doc);
    let one = doc.history_memory();
    assert!(one > 0);
    create_group(&mut doc);
    assert!(doc.history_memory() > one);
    let two = doc.history_memory();
    doc.undo().unwrap();
    assert_eq!(
        doc.history_memory(),
        two,
        "undone steps are still kept, for redo"
    );
    assert_eq!(doc.redo_steps(), 1);
    // A new change forgets what could be redone, and its memory.
    doc.execute(Command::Rename {
        id: doc.scene().children(None)[0],
        name: "X".into(),
    })
    .unwrap();
    assert_eq!(doc.redo_steps(), 0);
    check_total(&doc);
}

#[test]
fn over_budget_the_oldest_steps_are_forgotten() {
    let mut doc = Document::new();
    create_group(&mut doc);
    let per_step = doc.history_memory();
    doc.set_history_limit(HistoryLimit::Bytes(per_step * 5));
    for _ in 0..20 {
        create_group(&mut doc);
        assert!(doc.history_memory() <= per_step * 5 + per_step / 2);
        check_total(&doc);
    }
    assert!(
        doc.undo_steps() <= 5 && doc.undo_steps() >= 4,
        "{}",
        doc.undo_steps()
    );
    assert_eq!(doc.forgotten_steps(), 21 - doc.undo_steps());
    // Undoing everything kept leaves the groups whose steps were forgotten.
    let kept = doc.undo_steps();
    while doc.undo().is_some() {}
    assert_eq!(doc.scene().len(), 21 - kept);
    // And all of it can be redone.
    while doc.redo().is_some() {}
    assert_eq!(doc.scene().len(), 21);
}

#[test]
fn the_newest_step_is_kept_however_large() {
    let mut doc = Document::new();
    doc.set_history_limit(HistoryLimit::Bytes(1));
    create_group(&mut doc);
    doc.execute(Command::Create(big_mesh())).unwrap();
    assert_eq!(doc.undo_steps(), 1, "only the newest");
    assert!(doc.history_memory() > 1);
    assert_eq!(doc.undo_label(), Some("Create mesh"));
    doc.undo().unwrap();
    assert_eq!(doc.scene().len(), 1, "the mesh is gone, the group stays");
}

#[test]
fn unlimited_keeps_every_step() {
    let mut doc = Document::new();
    doc.set_history_limit(HistoryLimit::Unlimited);
    for _ in 0..200 {
        create_group(&mut doc);
    }
    assert_eq!(doc.undo_steps(), 200);
    assert_eq!(doc.forgotten_steps(), 0);
}

#[test]
fn a_lower_limit_forgets_at_once_and_a_higher_one_cannot_bring_steps_back() {
    let mut doc = Document::new();
    for _ in 0..10 {
        create_group(&mut doc);
    }
    let per_step = doc.history_memory() / 10;
    doc.set_history_limit(HistoryLimit::Bytes(per_step * 3));
    assert!(doc.undo_steps() <= 3);
    let forgotten = doc.forgotten_steps();
    assert_eq!(forgotten, 10 - doc.undo_steps());
    doc.set_history_limit(HistoryLimit::Unlimited);
    assert_eq!(doc.forgotten_steps(), forgotten);
    assert!(doc.undo_steps() <= 3);
    check_total(&doc);
}

#[test]
fn a_lower_limit_forgets_far_redo_steps_after_old_undo_steps() {
    let mut doc = Document::new();
    for _ in 0..4 {
        create_group(&mut doc);
    }
    for _ in 0..3 {
        doc.undo().unwrap();
    }
    assert_eq!((doc.undo_steps(), doc.redo_steps()), (1, 3));
    doc.set_history_limit(HistoryLimit::Bytes(1));
    assert_eq!(doc.undo_steps(), 1, "the newest undo step stays");
    assert_eq!(doc.redo_steps(), 0);
    assert_eq!(doc.forgotten_steps(), 3);
    check_total(&doc);
}

#[test]
fn a_long_drag_stays_one_small_step() {
    let mut doc = Document::new();
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let id = doc.selection()[0];
    let before = doc.history_memory();
    let mut cube = mesh::CubeParams::default();
    let mut sizes = Vec::new();
    for frame in 0..100 {
        cube.size.x = 101.0 + frame as f32;
        doc.execute_merging(
            Command::SetPrimitive {
                ids: vec![id],
                primitive: Primitive::Cube(cube),
            },
            7,
        )
        .unwrap();
        sizes.push(doc.history_memory());
        check_total(&doc);
    }
    assert_eq!(doc.undo_steps(), 2);
    assert!(
        sizes.windows(2).all(|w| w[0] == w[1]),
        "no growth per frame"
    );
    assert!(sizes[0] > before);
}

#[test]
fn random_work_keeps_the_running_total_exact() {
    let mut doc = Document::new();
    let mut seed: u64 = 99;
    let mut next = |below: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % below
    };
    doc.set_history_limit(HistoryLimit::Bytes(20_000));
    for _ in 0..400 {
        match next(6) {
            0 => {
                doc.undo();
            }
            1 => {
                doc.redo();
            }
            2 => doc.execute(Command::Create(big_mesh())).unwrap(),
            3 => {
                let ids: Vec<ObjectId> = doc.scene().children(None).to_vec();
                if let Some(id) = ids.first() {
                    doc.execute(Command::Delete(vec![*id])).unwrap();
                }
            }
            4 => doc.set_history_limit(HistoryLimit::Bytes(next(200_000) as usize + 1)),
            _ => create_group(&mut doc),
        }
        check_total(&doc);
        if let HistoryLimit::Bytes(limit) = doc.history_limit()
            && doc.history_memory() > limit
        {
            assert_eq!(
                doc.undo_steps() + doc.redo_steps(),
                1,
                "only the newest step"
            );
        }
    }
}

#[test]
fn a_step_of_several_commands_is_taken_back_whole_when_one_is_refused() {
    let mut doc = Document::new();
    create_group(&mut doc);
    let group = doc.selection()[0];
    let steps = doc.undo_steps();
    let before = doc.scene().clone();
    let refused = doc.execute_all_labelled(
        [
            Command::Rename {
                id: group,
                name: "Renamed".into(),
            },
            Command::Rename {
                id: group,
                name: "   ".into(),
            },
        ],
        "Rename twice",
        1 << 60,
    );
    assert!(refused.is_err());
    assert_eq!(doc.scene(), &before, "nothing is left half done");
    assert_eq!(doc.undo_steps(), steps);
    assert_eq!(doc.undo_label(), Some("Create group"));
    // The first one refused: the step before isn't taken back.
    let refused = doc.execute_all_labelled(
        [Command::Rename {
            id: group,
            name: String::new(),
        }],
        "Rename",
        (1 << 60) + 1,
    );
    assert!(refused.is_err());
    assert_eq!(doc.undo_steps(), steps);
    // All done: one step.
    doc.execute_all_labelled(
        [
            Command::Rename {
                id: group,
                name: "A".into(),
            },
            Command::Rename {
                id: group,
                name: "B".into(),
            },
        ],
        "Rename twice",
        (1 << 60) + 2,
    )
    .unwrap();
    assert_eq!(doc.undo_steps(), steps + 1);
    assert_eq!(doc.undo_label(), Some("Rename twice"));
}

/// Every step taken back one by one and done again, each scene on the way
/// compared with how it was.
fn undoes_and_redoes(doc: &mut Document) {
    let mut scenes = vec![doc.scene().clone()];
    while doc.undo().is_some() {
        scenes.push(doc.scene().clone());
        check_total(doc);
    }
    for scene in scenes.iter().rev().skip(1) {
        doc.redo().unwrap();
        assert!(alike(doc.scene(), scene));
        check_total(doc);
    }
}

/// Whether two scenes hold the same objects, with the same settings and
/// edits, in the same tree (and not whether they give out the same next
/// id: undo never takes an id back).
fn alike(a: &Scene, b: &Scene) -> bool {
    let objects = |s: &Scene| {
        s.walk()
            .into_iter()
            .map(|(id, depth)| (id, depth, s.parent(id), s.object(id).cloned()))
            .collect::<Vec<_>>()
    };
    objects(a) == objects(b)
        && a.trim() == b.trim()
        && a.kit_grid() == b.kit_grid()
        && a.graphs() == b.graphs()
}

fn cube(doc: &mut Document) -> ObjectId {
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    doc.selection()[0]
}

fn lift(points: u32, by: f32) -> Operation {
    Operation::MovePoints {
        points: (0..points).map(VertexId::from_raw).collect(),
        offset: glam::Vec3::Z * by,
        anchors: None,
        keep_texture: false,
    }
}

/// One frame of a drag: what each frame `i` changes.
type Drag = Box<dyn Fn(usize) -> Vec<Command>>;

/// Every kind of value a slider or field changes frame by frame, on two
/// cubes, the first with a recorded edit and a modifier.
fn drags(id: ObjectId, other: ObjectId, graph: matgraph::GraphId) -> Vec<(&'static str, Drag)> {
    let one = |f: fn(ObjectId, usize) -> Command| -> Drag { Box::new(move |i| vec![f(id, i)]) };
    let replace = |id, i: usize| Command::ReplaceOperation {
        id,
        layer: 0,
        index: 0,
        operation: lift(3, 1.0 + i as f32),
    };
    vec![
        (
            "an edit's distance",
            one(move |id, i| Command::ReplaceOperation {
                id,
                layer: 0,
                index: 0,
                operation: lift(3, 1.0 + i as f32),
            }),
        ),
        (
            "two objects' edits",
            Box::new(move |i| vec![replace(id, i), replace(other, i)]),
        ),
        (
            "a name",
            one(|id, i| Command::Rename {
                id,
                name: format!("Name {i}"),
            }),
        ),
        (
            "a place",
            one(|id, i| Command::SetTransforms(vec![(id, at(i as f32))])),
        ),
        (
            "a primitive's size",
            one(|id, i| Command::SetPrimitive {
                ids: vec![id],
                primitive: Primitive::Cube(mesh::CubeParams {
                    size: glam::Vec3::splat(50.0 + i as f32),
                    ..Default::default()
                }),
            }),
        ),
        (
            "a material's colour",
            one(|id, i| Command::SetMaterials {
                id,
                materials: vec![Material {
                    color: [i as f32 / 200.0, 0.0, 0.0],
                    ..Material::standard()
                }],
            }),
        ),
        (
            "a modifier's thickness",
            one(|id, i| {
                let kind = ModifierKind::Shell(mesh::shell::ShellOptions {
                    thickness: 1.0 + i as f32,
                    ..Default::default()
                });
                Command::ChangeModifier {
                    id,
                    index: 0,
                    modifier: Modifier::new(kind),
                }
            }),
        ),
        (
            "smoothing",
            one(|id, i| Command::SetHardness {
                ids: vec![id],
                hardness: mesh::Hardness::ByAngle(10.0 + i as f32 / 2.0),
            }),
        ),
        (
            "a mirror's middle",
            one(|id, i| Command::SetMirror {
                ids: vec![id],
                mirror: Some(LiveMirror {
                    axes: [true, false, false],
                    centre: glam::Vec3::X * i as f32,
                    weld_distance: 0.1,
                    on_object: true,
                }),
            }),
        ),
        (
            "an outline's width",
            one(|id, i| Command::SetOutline {
                ids: vec![id],
                outline: Some(Outline {
                    width: 1.0 + i as f32 / 10.0,
                    ..Default::default()
                }),
            }),
        ),
        (
            "the kit grid",
            one(|_, i| {
                Command::SetKitGrid(KitGrid {
                    step: 10.0 + i as f32,
                    ..Default::default()
                })
            }),
        ),
        (
            "a trim row",
            one(|_, i| {
                Command::SetTrim(TrimSheet {
                    rows: vec![TrimRow {
                        name: "Row".into(),
                        bottom: 0.0,
                        top: 0.1 + i as f32 / 1000.0,
                    }],
                })
            }),
        ),
        (
            "a box moved on the graph canvas",
            Box::new(move |i| {
                vec![Command::EditGraph {
                    id: graph,
                    edit: matgraph::GraphEdit::MoveBoxes {
                        ids: vec![matgraph::BoxId(1)],
                        by: glam::Vec2::splat(1.0 + i as f32),
                    },
                }]
            }),
        ),
    ]
}

fn at(x: f32) -> Transform {
    Transform {
        position: glam::Vec3::X * x,
        ..Transform::default()
    }
}

#[test]
fn a_long_drag_keeps_only_where_it_started_and_ended() {
    // Regression (P8 of the December 2026 review): ten seconds of dragging
    // an extrude's distance kept 600 of them, half a gigabyte.
    let mut start = Document::new();
    let ids = [cube(&mut start), cube(&mut start)];
    for id in ids {
        start
            .execute(Command::Record {
                id,
                operation: lift(3, 0.5),
            })
            .unwrap();
    }
    let shell = ModifierKind::Shell(Default::default());
    start
        .execute(Command::AddModifier {
            ids: vec![ids[0]],
            kind: shell,
        })
        .unwrap();
    let mut graph = matgraph::Graph::new("Moss");
    let add = matgraph::GraphEdit::AddBox {
        kind: "noise".into(),
        at: glam::Vec2::ZERO,
    };
    graph.apply(matgraph::Registry::standard(), &add).unwrap();
    start.execute(Command::AddGraph(graph)).unwrap();
    let graph = start.scene().graphs().iter().next().unwrap().0;
    for (what, drag) in drags(ids[0], ids[1], graph) {
        let mut doc = start.clone();
        let steps = doc.undo_steps();
        let before = doc.scene().clone();
        let mut short = 0;
        for i in 0..200 {
            for command in drag(i) {
                doc.execute_merging(command, 7).unwrap();
            }
            if i == 1 {
                short = doc.history().last_edits();
            }
        }
        assert_eq!(doc.undo_steps(), steps + 1, "{what}: one step");
        assert_eq!(doc.history().last_edits(), short, "{what}: no more edits");
        assert!(short <= 4, "{what}: {short} edits");
        check_total(&doc);
        let after = doc.scene().clone();
        doc.undo().unwrap();
        assert!(alike(doc.scene(), &before), "{what}: undone");
        doc.redo().unwrap();
        assert!(alike(doc.scene(), &after), "{what}: redone");
        undoes_and_redoes(&mut doc);
    }
}

#[test]
fn a_new_edit_dragged_on_is_only_that_edit() {
    let mut doc = Document::new();
    let id = cube(&mut doc);
    doc.execute_merging(
        Command::Record {
            id,
            operation: lift(4, 1.0),
        },
        9,
    )
    .unwrap();
    let first = doc.history().last_edits();
    for i in 0..50 {
        let operation = lift(4, 2.0 + i as f32);
        let command = Command::ReplaceOperation {
            id,
            layer: 0,
            index: 0,
            operation,
        };
        doc.execute_merging(command, 9).unwrap();
    }
    assert_eq!(doc.history().last_edits(), first);
    undoes_and_redoes(&mut doc);
}

#[test]
fn a_drag_back_to_its_start_is_kept_or_not_as_ever() {
    let mut doc = Document::new();
    let id = cube(&mut doc);
    let steps = doc.undo_steps();
    // A place dragged away and back: nothing to undo.
    for x in [5.0, 9.0, 0.0] {
        doc.execute_merging(Command::SetTransforms(vec![(id, at(x))]), 1)
            .unwrap();
    }
    assert_eq!(doc.undo_steps(), steps);
    // A colour: a step, as it always was.
    let materials = |red| Command::SetMaterials {
        id,
        materials: vec![Material {
            color: [red, 0.0, 0.0],
            ..Material::standard()
        }],
    };
    doc.execute(materials(0.1)).unwrap();
    for red in [0.5, 0.9, 0.1] {
        doc.execute_merging(materials(red), 2).unwrap();
    }
    assert_eq!(doc.undo_steps(), steps + 2);
    undoes_and_redoes(&mut doc);
}

/// Commands picked at random, many of them of the same things, as parts
/// of a few long merged steps: every step undoes and redoes to exactly
/// the scene each command left, whatever came between.
#[test]
fn any_mix_of_merged_commands_undoes_and_redoes_exactly() {
    let mut seed = 0x51f1_5eed_u32;
    let mut random = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % below
    };
    for round in 0..60 {
        let mut doc = Document::new();
        cube(&mut doc);
        cube(&mut doc);
        let mut kept = vec![doc.scene().clone()];
        let mut done = 0;
        for step in 0..6 {
            let steps = doc.undo_steps();
            for _ in 0..30 {
                let ids: Vec<ObjectId> = doc.scene().walk().iter().map(|w| w.0).collect();
                if ids.is_empty() {
                    let group = Command::Create(ObjectKind::Group);
                    doc.execute_merging(group, 100 + step).unwrap();
                    continue;
                }
                let id = ids[random(ids.len())];
                let value = random(20) as f32;
                let layers = doc.scene().object(id).unwrap().stack.layers();
                let layer = random(layers.len().max(1));
                let count = layers.get(layer).map_or(0, |l| l.entries.len());
                let index = random(count.max(1));
                let edit = layers
                    .get(layer)
                    .and_then(|l| Some(l.entries.get(index)?.id));
                let command = match (random(17), edit) {
                    (0..=2, Some(_)) => Command::ReplaceOperation {
                        id,
                        layer,
                        index,
                        operation: lift(1 + random(4) as u32, value),
                    },
                    (3, Some(edit)) => Command::DeleteEdit { id, edit },
                    (4, Some(edit)) => Command::SetEditEnabled {
                        id,
                        edit,
                        enabled: random(2) == 0,
                    },
                    (5, Some(edit)) if random(3) == 0 => Command::Freeze { id, edit },
                    (6 | 7, _) => Command::Record {
                        id,
                        operation: lift(3, value),
                    },
                    (8, _) => Command::SetTransforms(vec![(id, at(value))]),
                    (9, _) => Command::Rename {
                        id,
                        name: format!("N{value}"),
                    },
                    (10, _) => Command::SetMaterials {
                        id,
                        materials: vec![Material {
                            color: [value / 20.0, 0.0, 0.0],
                            ..Material::standard()
                        }],
                    },
                    (11, _) => Command::Duplicate {
                        ids: vec![id],
                        instances: random(2) == 0,
                    },
                    (12, _) if random(2) == 0 => Command::Delete(vec![id]),
                    (13, _) => Command::Group(vec![id]),
                    (14, _) => Command::AddLayer(vec![id]),
                    (15, _) => Command::MakeEditable(vec![id]),
                    _ => Command::SetVisible {
                        ids: vec![id],
                        visible: random(2) == 0,
                    },
                };
                // Refused ones (an edit on a group, say) change nothing.
                done += usize::from(doc.execute_merging(command, 100 + step).is_ok());
                check_total(&doc);
            }
            if doc.undo_steps() > steps {
                kept.push(doc.scene().clone());
            } else {
                *kept.last_mut().unwrap() = doc.scene().clone();
            }
        }
        for scene in kept.iter().rev().skip(1) {
            doc.undo().unwrap();
            assert!(alike(doc.scene(), scene), "round {round}: undone");
            check_total(&doc);
        }
        for scene in kept.iter().skip(1) {
            doc.redo().unwrap();
            assert!(alike(doc.scene(), scene), "round {round}: redone");
            check_total(&doc);
        }
        assert!(done > 50, "{done}");
    }
}
