//! A renamed material keeps its paint (decision 0335).

use crate::*;

fn cube(doc: &mut Document) -> ObjectId {
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    doc.selection()[0]
}

fn called(names: &[&str]) -> Vec<Material> {
    let material = |name: &&str| Material {
        name: name.to_string(),
        ..Material::standard()
    };
    names.iter().map(material).collect()
}

fn give(doc: &mut Document, id: ObjectId, names: &[&str]) {
    let materials = called(names);
    doc.execute(Command::SetMaterials { id, materials })
        .unwrap();
}

fn paint_on(doc: &mut Document, material: &str, shade: u8) {
    let mut set = paint::TextureSet::new(64).unwrap();
    set.layers
        .push(paint::Layer::fill("Base", [shade, 0, 0, 255]));
    doc.execute(Command::SetTextureSet {
        material: material.into(),
        set: Some(set),
    })
    .unwrap();
}

/// The shade each painted material has.
fn painted(doc: &Document) -> Vec<(String, u8)> {
    let shade = |set: &paint::TextureSet| match set.layers[0].content {
        paint::Content::Fill([shade, ..]) => shade,
        _ => 0,
    };
    let sets = doc.scene().paint().sets();
    sets.map(|(name, set)| (name.to_string(), shade(set)))
        .collect()
}

fn rename(doc: &mut Document, id: ObjectId, slot: usize, name: &str) {
    doc.execute(Command::RenameMaterial {
        id,
        slot,
        name: name.into(),
    })
    .unwrap();
}

fn all(list: &[(&str, u8)]) -> Vec<(String, u8)> {
    list.iter().map(|(n, s)| (n.to_string(), *s)).collect()
}

#[test]
fn the_paint_goes_along_and_comes_back_in_one_step() {
    // The painter's review (R6): the model was bare after it.
    let mut doc = Document::new();
    let a = cube(&mut doc);
    paint_on(&mut doc, "Default", 7);
    let steps = doc.undo_steps();
    let told = doc.scene().material_rename(a, 0, " Wood ").unwrap();
    assert!(told.painted && !told.kept_by_others && !told.taken);
    rename(&mut doc, a, 0, " Wood ");
    assert_eq!(doc.scene().material_list(a)[0].name, "Wood");
    assert_eq!(painted(&doc), all(&[("Wood", 7)]));
    assert_eq!(doc.undo_steps(), steps + 1);
    assert_eq!(doc.undo_label(), Some("Rename a material"));
    doc.undo().unwrap();
    assert_eq!(doc.scene().material_list(a)[0].name, "Default");
    assert_eq!(painted(&doc), all(&[("Default", 7)]));
    doc.redo().unwrap();
    assert_eq!(painted(&doc), all(&[("Wood", 7)]));
    // The same name, or nothing there: no step.
    let steps = doc.undo_steps();
    rename(&mut doc, a, 0, "Wood");
    rename(&mut doc, a, 9, "Steel");
    assert_eq!(doc.undo_steps(), steps);
    let nameless = Command::RenameMaterial {
        id: a,
        slot: 0,
        name: "  ".into(),
    };
    assert_eq!(doc.execute(nameless), Err(SceneError::EmptyName));
    assert_eq!(painted(&doc), all(&[("Wood", 7)]));
}

#[test]
fn what_shares_the_paint_keeps_it_and_the_renamed_one_gets_a_copy() {
    // The manual's way to stop two objects sharing a painting.
    let mut doc = Document::new();
    let a = cube(&mut doc);
    paint_on(&mut doc, "Default", 7);
    doc.execute(Command::Duplicate {
        ids: vec![a],
        instances: false,
    })
    .unwrap();
    let copy = doc.selection()[0];
    assert_ne!(a, copy);
    assert!(
        doc.scene()
            .material_rename(copy, 0, "Mine")
            .unwrap()
            .kept_by_others
    );
    rename(&mut doc, copy, 0, "Mine");
    assert_eq!(painted(&doc), all(&[("Default", 7), ("Mine", 7)]));
    // An instance shows its original's: it isn't another user.
    doc.execute(Command::Duplicate {
        ids: vec![copy],
        instances: true,
    })
    .unwrap();
    rename(&mut doc, copy, 0, "Yours");
    assert_eq!(painted(&doc), all(&[("Default", 7), ("Yours", 7)]));
    // Two slots of one shape with one name.
    give(&mut doc, a, &["Default", "Default"]);
    rename(&mut doc, a, 1, "Other");
    assert_eq!(
        painted(&doc),
        all(&[("Default", 7), ("Other", 7), ("Yours", 7)])
    );
}

#[test]
fn a_name_that_is_painted_already_loses_neither_painting() {
    let mut doc = Document::new();
    let (a, b) = (cube(&mut doc), cube(&mut doc));
    give(&mut doc, a, &["Wood"]);
    give(&mut doc, b, &["Steel"]);
    paint_on(&mut doc, "Wood", 7);
    paint_on(&mut doc, "Steel", 9);
    let told = doc.scene().material_rename(a, 0, "Steel").unwrap();
    assert!(told.painted && told.taken);
    assert_eq!(told.shares_with, [b]);
    rename(&mut doc, a, 0, "Steel");
    assert_eq!(painted(&doc), all(&[("Steel", 9), ("Wood", 7)]));
    // Its old name brings its own paint back.
    rename(&mut doc, a, 0, "Wood");
    assert_eq!(painted(&doc), all(&[("Steel", 9), ("Wood", 7)]));
    assert_eq!(doc.scene().material_list(a)[0].name, "Wood");
    // Unpainted, onto a painted name and off it again: a copy.
    let c = cube(&mut doc);
    give(&mut doc, c, &["Plain"]);
    let told = doc.scene().material_rename(c, 0, "Steel").unwrap();
    assert!(!told.painted && told.taken);
    rename(&mut doc, c, 0, "Steel");
    rename(&mut doc, c, 0, "Own steel");
    assert_eq!(
        painted(&doc),
        all(&[("Own steel", 9), ("Steel", 9), ("Wood", 7)])
    );
}

#[test]
fn renamed_paint_saves_no_more_than_once_in_memory() {
    let mut doc = Document::new();
    let a = cube(&mut doc);
    paint_on(&mut doc, "Default", 7);
    let before = std::sync::Arc::clone(doc.scene().paint().set("Default").unwrap());
    rename(&mut doc, a, 0, "Wood");
    let after = doc.scene().paint().set("Wood").unwrap();
    assert!(
        std::sync::Arc::ptr_eq(&before, after),
        "the same, not a copy"
    );
}
