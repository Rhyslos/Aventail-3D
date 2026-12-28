//! Tests for version 126: version 125 with bevels whose ends are clean
//! (decision 0360).

use super::v125_tests::rich_document_v125;
use super::*;
use scene::{BevelOptions, BevelShape, Command, ObjectKind, Operation, Primitive};

/// Every recorded bevel of edges' settings in `doc`, in order.
fn bevels(doc: &Document) -> Vec<BevelOptions> {
    doc.scene()
        .walk()
        .iter()
        .flat_map(|(id, _)| doc.scene().object(*id).unwrap().stack.layers().to_vec())
        .flat_map(|layer| layer.entries.clone())
        .filter_map(|entry| match entry.operation.inner() {
            Operation::BevelEdges { shape, .. } => Some(shape.options),
            _ => None,
        })
        .collect()
}

/// Everything version 125 stores, and a box cut in two along its top with
/// one upright edge bevelled. The version 126 sample holds exactly this.
fn rich_document_v126() -> Document {
    let mut doc = rich_document_v125();
    let cube = mesh::CubeParams {
        segments: [2, 2, 1],
        ..Default::default()
    };
    doc.execute(Command::Create(ObjectKind::Primitive(Primitive::Cube(
        cube,
    ))))
    .unwrap();
    let id = doc.selection()[0];
    let shape = doc.scene().evaluated(id).unwrap().mesh;
    let operation = Operation::BevelEdges {
        edges: vec![shape.edges()[0], shape.edges()[5]],
        shape: BevelShape {
            width: 8.0,
            segments: 4,
            profile: 1.0,
            options: BevelOptions::default(),
        },
        stretch: glam::Vec3::ONE,
        anchors: None,
    };
    doc.execute(Command::Record { id, operation }).unwrap();
    doc
}

fn same(doc: &Document, back: &Document) {
    let (made, read) = (bevels(doc), bevels(back));
    assert_eq!(made, read);
    let clean = read.iter().filter(|o| o.clean_ends).count();
    assert_eq!(clean, 1, "the new one alone");
    assert!(read.iter().any(|o| o.improved && !o.clean_ends));
    assert!(read.iter().any(|o| !o.improved));
}

#[test]
fn bevels_with_clean_ends_survive_a_round_trip() {
    let doc = rich_document_v126();
    let bytes = to_bytes(&doc).unwrap();
    assert_eq!(bytes[4..8], FORMAT_VERSION.to_le_bytes());
    let back = from_bytes(&bytes).unwrap();
    same(&doc, &back);
    let last = doc.scene().walk().last().unwrap().0;
    assert_eq!(
        back.scene().evaluated(last).map(|e| e.mesh),
        doc.scene().evaluated(last).map(|e| e.mesh)
    );
}

const SAMPLE_V126: &[u8] = include_bytes!("../../tests/data/sample-v126.avtl");

#[test]
fn a_file_saved_by_format_version_126_opens_with_its_clean_bevel() {
    let back = from_bytes(SAMPLE_V126).expect("the version 126 sample opens");
    same(&rich_document_v126(), &back);
}

#[test]
fn bevels_in_a_version_125_file_keep_their_ends() {
    const SAMPLE_V125: &[u8] = include_bytes!("../../tests/data/sample-v125.avtl");
    let doc = from_bytes(SAMPLE_V125).unwrap();
    let made = bevels(&doc);
    assert!(!made.is_empty() && made.iter().all(|o| !o.clean_ends));
    // And saving it again keeps them so.
    let again = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(bevels(&again), made);
}

/// Writes the sample: `cargo test -p fileio write_the_v126 -- --ignored`.
#[test]
#[ignore = "writes the sample"]
fn write_the_v126_sample() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sample-v126.avtl");
    std::fs::write(path, to_bytes(&rich_document_v126()).unwrap()).unwrap();
}
