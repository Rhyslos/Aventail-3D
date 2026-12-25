//! How long working a shape out again takes when an early edit is changed
//! under many later ones, each of which looks for its elements again
//! (decision 0324). Run by hand:
//! `cargo test -p scene --release --test refind_speed -- --ignored --nocapture`.
#![allow(missing_docs, clippy::unwrap_used)]

use glam::Vec3;
use mesh::{Anchors, EdgeKey, ElementKind, FaceId, Mesh, VertexId};
use scene::*;
use std::time::Instant;

fn on_faces(mesh: &Mesh, faces: &[FaceId]) -> Option<Anchors> {
    let corners: Vec<Vec<VertexId>> = faces
        .iter()
        .map(|f| mesh.face(*f).unwrap().to_vec())
        .collect();
    Anchors::record(mesh, ElementKind::Polygons, &corners)
}

fn extrude(mesh: &Mesh, faces: Vec<FaceId>, distance: f32) -> Operation {
    Operation::ExtrudePolygons {
        anchors: on_faces(mesh, &faces),
        faces,
        distance,
        grouping: Grouping::Together,
        shape: ExtrudeShape::default(),
        stretch: Vec3::ONE,
    }
}

/// Later edit `i`: a material, a hard edge, a move or an extrude, each on a
/// polygon of its own.
fn later(mesh: &Mesh, i: usize, from: usize) -> Operation {
    let count = mesh.face_count();
    let face = mesh
        .faces()
        .map(|(f, _)| f)
        .nth(from + (i * 7919) % (count - from))
        .unwrap();
    let list = mesh.face(face).unwrap().to_vec();
    let anchors = on_faces(mesh, &[face]);
    match i % 4 {
        0 => Operation::SetMaterial {
            faces: vec![face],
            slot: 1 + (i % 5) as u32,
            anchors,
        },
        1 => Operation::SetHardEdges {
            edges: vec![EdgeKey::new(list[0], list[1])],
            hard: true,
            anchors: Anchors::record(mesh, ElementKind::Edges, &[vec![list[0], list[1]]]),
        },
        2 => Operation::MovePoints {
            points: list,
            offset: Vec3::splat(0.1),
            anchors,
            keep_texture: false,
        },
        _ => extrude(mesh, vec![face], 0.5),
    }
}

#[test]
#[ignore = "a timing, run by hand in release"]
fn changing_an_early_edit_under_many_later_ones() {
    println!("| Polygons | Later edits | Dragging the first | Switching it off | On again |");
    println!("|---|---|---|---|---|");
    for (sides, laters) in [(64, 10), (64, 100), (64, 400), (360, 10), (360, 100)] {
        let mut doc = Document::new();
        doc.execute(Command::Create(ObjectKind::Primitive(Primitive::Sphere(
            mesh::primitives::SphereParams {
                radius: 100.0,
                sides,
                rings: sides / 2,
            },
        ))))
        .unwrap();
        let id = doc.selection()[0];
        let shape = |doc: &Document| doc.scene().evaluated(id).unwrap().mesh;
        let base = shape(&doc);
        let patch: Vec<FaceId> = base.faces().map(|(f, _)| f).take(12).collect();
        let mut record = |operation| {
            doc.execute(Command::Record { id, operation }).unwrap();
            shape(&doc)
        };
        let mut now = record(extrude(&base, patch.clone(), 10.0));
        for i in 0..laters {
            let operation = later(&now, i, 12);
            now = record(operation);
        }
        let warned = |doc: &Document| {
            let warnings = doc.scene().evaluated(id).unwrap().warnings;
            warnings.iter().map(|w| w.missing).sum::<usize>()
        };
        let mut timed = |command: Command| {
            let start = Instant::now();
            doc.execute(command).unwrap();
            let _ = shape(&doc);
            (start.elapsed().as_secs_f64() * 1000.0, warned(&doc))
        };
        let mut drags: Vec<f64> = (0..5)
            .map(|k| {
                let operation = extrude(&base, patch.clone(), 11.0 + k as f32);
                timed(Command::ReplaceOperation {
                    id,
                    layer: 0,
                    index: 0,
                    operation,
                })
                .0
            })
            .collect();
        drags.sort_by(f64::total_cmp);
        let edit = EditId::from_raw(1);
        let enabled = |enabled| Command::SetEditEnabled { id, edit, enabled };
        let mut switches: Vec<((f64, usize), (f64, usize))> = (0..3)
            .map(|_| (timed(enabled(false)), timed(enabled(true))))
            .collect();
        switches.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let (off, on) = switches[1];
        println!(
            "| {} | {laters} | {:.1} ms | {:.1} ms ({} lost) | {:.1} ms ({} lost) |",
            base.face_count(),
            drags[2],
            off.0,
            off.1,
            on.0,
            on.1
        );
    }
}

/// A vertex colour stroke sends every corner painted so far on each frame.
#[test]
#[ignore = "a timing, run by hand in release"]
fn painting_vertex_colours() {
    println!("| Polygons | Painted | A frame of the stroke |");
    println!("|---|---|---|");
    for (sides, share) in [(64, 1), (360, 20), (360, 1), (1000, 100), (1000, 1)] {
        let mut doc = Document::new();
        doc.execute(Command::Create(ObjectKind::Primitive(Primitive::Sphere(
            mesh::primitives::SphereParams {
                radius: 100.0,
                sides,
                rings: sides / 2,
            },
        ))))
        .unwrap();
        let id = doc.selection()[0];
        let base = doc.scene().evaluated(id).unwrap().mesh;
        let painted = base.face_count() / share;
        let paint = |shade: u8| Operation::PaintColours {
            anchors: None,
            corners: base
                .faces()
                .take(painted)
                .flat_map(|(f, list)| list.iter().map(move |p| (f, *p, [shade, 0, 0, 255])))
                .collect(),
        };
        let key = 1u64 << 57;
        let mut send = |command| {
            doc.execute_labelled(command, "Paint", Some(key)).unwrap();
            let _ = doc.scene().evaluated(id);
        };
        send(Command::Record {
            id,
            operation: paint(1),
        });
        let mut frames: Vec<f64> = (2..9)
            .map(|shade| {
                let operation = paint(shade);
                let start = Instant::now();
                send(Command::ReplaceOperation {
                    id,
                    layer: 0,
                    index: 0,
                    operation,
                });
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        frames.sort_by(f64::total_cmp);
        println!(
            "| {} | {painted} | {:.1} ms |",
            base.face_count(),
            frames[3]
        );
    }
}
