//! How much memory a polygon takes while modifiers make it, for the room
//! a modifier is given (`src/room.rs`). Run by hand on Linux:
//! `cargo test --release -p scene --test polygon_memory -- --ignored --nocapture`.

#![allow(clippy::unwrap_used, clippy::print_stdout)]

use glam::Vec3;
use scene::{
    ArrayOptions, ArraySettings, Command, Document, ModifierKind, ObjectKind, PrimitiveKind,
};

/// A line of `/proc/self/status` that gives a size, in bytes.
fn status(what: &str) -> u64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|l| l.starts_with(what)).unwrap();
    let kb: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kb * 1024
}

#[test]
#[ignore = "measures memory; needs Linux"]
fn memory_a_polygon_takes() {
    let row = |offset: Vec3| {
        ModifierKind::Array(ArraySettings {
            options: ArrayOptions {
                count: 300,
                offset,
                relative: false,
                ..ArrayOptions::default()
            },
            centre: None,
        })
    };
    let before = status("VmRSS:");
    let mut doc = Document::new();
    let cylinder = ObjectKind::Primitive(PrimitiveKind::Cylinder.standard());
    doc.execute(Command::Create(cylinder)).unwrap();
    let id = doc.selection()[0];
    for offset in [Vec3::X * 120.0, Vec3::Y * 120.0] {
        let add = Command::AddModifier {
            ids: vec![id],
            kind: row(offset),
        };
        doc.execute(add).unwrap();
    }
    let shape = doc.scene().shown_shape(id).unwrap();
    let polygons = shape.face_count() as u64;
    println!(
        "{polygons} polygons: {} bytes each at the most, {} once made",
        (status("VmHWM:") - before) / polygons,
        (status("VmRSS:") - before) / polygons,
    );
}
