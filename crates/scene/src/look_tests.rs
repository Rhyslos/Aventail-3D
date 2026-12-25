//! Tests for what becomes a shape of its own keeping the look it had
//! (C6 and C13 of the December 2026 review).

use crate::*;
use mesh::Hardness;

fn material(name: &str) -> Material {
    Material {
        name: name.into(),
        color: [0.5, 0.25, 0.125],
    }
}

/// A cube whose sides are "Painted wood" but the top, "Brass", shaded by
/// its marks, with an outline.
fn painted(doc: &mut Document) -> ObjectId {
    let kind = ObjectKind::Primitive(PrimitiveKind::Cube.standard());
    doc.execute(Command::Create(kind)).unwrap();
    let id = doc.selection()[0];
    dress(doc, id);
    let shape = doc.scene().evaluated(id).unwrap().mesh;
    doc.execute(Command::Record {
        id,
        operation: Operation::SetMaterial {
            faces: top(&shape),
            slot: 1,
            anchors: None,
        },
    })
    .unwrap();
    id
}

fn dress(doc: &mut Document, id: ObjectId) {
    doc.execute(Command::SetMaterials {
        id,
        materials: vec![material("Painted wood"), material("Brass")],
    })
    .unwrap();
    doc.execute(Command::SetHardness {
        ids: vec![id],
        hardness: Hardness::Marked,
    })
    .unwrap();
}

fn top(mesh: &Mesh) -> Vec<FaceId> {
    let up = |f: &FaceId| mesh.face_normal(*f).z > 0.99;
    mesh.faces().map(|(f, _)| f).filter(up).collect()
}

/// What `id` shows on its top, and its smoothing as its own.
fn look(doc: &Document, id: ObjectId) -> (String, Hardness) {
    let object = doc.scene().object(id).unwrap();
    assert!(!matches!(object.kind, ObjectKind::Instance(_)));
    let shape = doc.scene().evaluated(id).unwrap().mesh;
    let slot = mesh::material::slot_of(&shape, top(&shape)[0]);
    let name = object.material_list()[slot as usize].name.clone();
    (name, object.hardness)
}

fn brass() -> (String, Hardness) {
    ("Brass".into(), Hardness::Marked)
}

#[test]
fn a_piece_split_off_looks_as_it_did() {
    let mut doc = Document::new();
    let id = painted(&mut doc);
    let outline = Some(Outline::default());
    let ids = vec![id];
    doc.execute(Command::SetOutline { ids, outline }).unwrap();
    let shape = doc.scene().evaluated(id).unwrap().mesh;
    let before = doc.scene().clone();
    doc.execute(Command::SplitOff {
        id,
        faces: top(&shape),
        anchors: None,
    })
    .unwrap();
    let piece = doc.selection()[0];
    assert_ne!(piece, id);
    assert_eq!(look(&doc, piece), brass());
    assert_eq!(doc.scene().object(piece).unwrap().outline, outline);
    doc.undo().unwrap();
    assert!(!doc.scene().contains(piece));
    assert_eq!(doc.scene().object(id), before.object(id));
}

/// An instance made while the original was plain, the original dressed
/// since.
fn with_instance() -> (Document, ObjectId, ObjectId) {
    let mut doc = Document::new();
    let kind = ObjectKind::Primitive(PrimitiveKind::Cube.standard());
    doc.execute(Command::Create(kind)).unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::Duplicate {
        ids: vec![id],
        instances: true,
    })
    .unwrap();
    let copy = doc.selection()[0];
    dress(&mut doc, id);
    let shape = doc.scene().evaluated(id).unwrap().mesh;
    doc.execute(Command::Record {
        id,
        operation: Operation::SetMaterial {
            faces: top(&shape),
            slot: 1,
            anchors: None,
        },
    })
    .unwrap();
    (doc, id, copy)
}

#[test]
fn an_instance_keeps_its_look_however_it_becomes_a_shape() {
    let (start, id, copy) = with_instance();
    let after = |command: Command| {
        let mut doc = start.clone();
        doc.execute(command).unwrap();
        let made = doc.clone();
        doc.undo().unwrap();
        assert_eq!(doc.scene().object(copy), start.scene().object(copy));
        made
    };
    // Baked.
    assert_eq!(
        look(&after(Command::MakeEditable(vec![copy])), copy),
        brass()
    );
    // Its original deleted.
    assert_eq!(look(&after(Command::Delete(vec![id])), copy), brass());
    // Joined into, and joined onto another.
    // (The first in the Objects panel keeps the result.)
    let plane = Command::Create(ObjectKind::Primitive(PrimitiveKind::Plane.standard()));
    let mut below = start.clone();
    below.execute(plane).unwrap();
    let plane = below.selection()[0];
    let mut above = below.clone();
    let order = above.scene().children(None).to_vec();
    let last = order.len();
    let first = order.iter().position(|o| *o == copy) < order.iter().position(|o| *o == plane);
    let onto = if first { &mut below } else { &mut above };
    onto.execute(Command::Move {
        ids: vec![plane],
        parent: None,
        index: if first { 0 } else { last },
    })
    .unwrap();
    for mut doc in [below, above] {
        doc.execute(Command::Join(vec![copy, plane])).unwrap();
        let kept = doc.selection()[0];
        let object = doc.scene().object(kept).unwrap();
        assert!(object.materials.iter().any(|m| m.name == "Brass"));
        if kept == copy {
            assert_eq!(object.hardness, Hardness::Marked);
        }
    }
    // Pasted alone into another project.
    let clip = Clipping::capture(start.scene(), &[copy]).unwrap();
    let mut other = Document::new();
    other
        .execute(Command::Paste(std::sync::Arc::new(clip)))
        .unwrap();
    assert_eq!(look(&other, other.selection()[0]), brass());
}

/// With a modifier on the original, baking takes its whole final shape, and
/// the look with it.
#[test]
fn an_instance_of_a_shape_with_modifiers_keeps_its_look() {
    let (mut doc, id, copy) = with_instance();
    let options = mesh::subdivide::SubdivideOptions::default();
    doc.execute(Command::AddModifier {
        ids: vec![id],
        kind: ModifierKind::Subdivide(options),
    })
    .unwrap();
    for command in [Command::MakeEditable(vec![copy]), Command::Delete(vec![id])] {
        let mut doc = doc.clone();
        doc.execute(command).unwrap();
        let object = doc.scene().object(copy).unwrap();
        assert_eq!(object.materials.len(), 2);
        assert_eq!(object.hardness, Hardness::Marked);
    }
}
