//! Texture sets in the scene (decision 0177): set, undone, redone,
//! refused, and their undo memory.

use crate::{Command, Document};
use paint::{Image, Layer, TextureSet};

fn set_with_pixel(size: u32, rgba: [u8; 4]) -> TextureSet {
    let mut image = Image::new(size).unwrap();
    image.set_pixel(0, 0, rgba);
    let mut set = TextureSet::new(size).unwrap();
    set.layers.push(Layer::paint("Paint", image));
    set
}

#[test]
fn a_texture_set_is_given_undone_and_redone() {
    let mut doc = Document::new();
    let set = set_with_pixel(64, [1, 2, 3, 255]);
    doc.execute(Command::SetTextureSet {
        material: "Wood".into(),
        set: Some(set.clone()),
    })
    .unwrap();
    assert_eq!(doc.scene().paint().set("Wood").map(|s| &**s), Some(&set));
    doc.undo().unwrap();
    assert!(doc.scene().paint().is_empty());
    doc.redo().unwrap();
    assert_eq!(doc.scene().paint().set("Wood").map(|s| &**s), Some(&set));
    // Taken away.
    doc.execute(Command::SetTextureSet {
        material: "Wood".into(),
        set: None,
    })
    .unwrap();
    assert!(doc.scene().paint().is_empty());
}

#[test]
fn the_same_set_again_is_no_step() {
    let mut doc = Document::new();
    let set = set_with_pixel(64, [1, 2, 3, 255]);
    let give = || Command::SetTextureSet {
        material: "Wood".into(),
        set: Some(set.clone()),
    };
    doc.execute(give()).unwrap();
    let revision = doc.revision();
    doc.execute(give()).unwrap();
    assert_eq!(doc.revision(), revision);
}

#[test]
fn unsound_sets_and_empty_names_are_refused() {
    let mut doc = Document::new();
    let mut set = set_with_pixel(64, [0; 4]);
    set.layers[0].opacity = f32::NAN;
    assert!(
        doc.execute(Command::SetTextureSet {
            material: "Wood".into(),
            set: Some(set),
        })
        .is_err()
    );
    assert!(
        doc.execute(Command::SetTextureSet {
            material: " ".into(),
            set: Some(set_with_pixel(64, [0; 4])),
        })
        .is_err()
    );
    assert!(doc.scene().paint().is_empty());
}

#[test]
fn undo_memory_counts_only_changed_tiles() {
    let set = set_with_pixel(512, [9; 4]);
    let mut changed = set.clone();
    changed.layers[0]
        .image_mut()
        .unwrap()
        .set_pixel(0, 0, [8; 4]);
    let share = |s: &TextureSet| Some(std::sync::Arc::new(s.clone()));
    let edit = crate::tree::Edit::SetTextureSet {
        material: "Wood".into(),
        before: share(&set),
        after: share(&changed),
    };
    let bytes = crate::memory::edit(&edit);
    // One tile each side, not the whole 512 × 512 image.
    assert!(bytes >= 2 * paint::TILE_BYTES, "{bytes}");
    assert!(bytes < 3 * paint::TILE_BYTES, "{bytes}");
}

#[test]
fn palettes_change_in_one_undo_step_and_bad_ones_are_refused() {
    use paint::palette::{MAX_PALETTES, Palette};
    let mut doc = Document::new();
    let palette = Palette {
        name: "Crate".into(),
        colours: vec![[227, 170, 102]],
    };
    doc.execute(Command::SetPalettes(vec![palette.clone()]))
        .unwrap();
    assert_eq!(doc.scene().paint().palettes(), [palette]);
    doc.undo().unwrap();
    assert!(doc.scene().paint().palettes().is_empty());
    doc.redo().unwrap();
    assert_eq!(doc.scene().paint().palettes().len(), 1);
    let too_many = vec![Palette::new("x"); MAX_PALETTES + 1];
    assert!(doc.execute(Command::SetPalettes(too_many)).is_err());
    let long = Palette::new("n".repeat(paint::palette::MAX_NAME + 1));
    assert!(doc.execute(Command::SetPalettes(vec![long])).is_err());
}

#[test]
fn a_change_brings_paint_with_it_in_one_step() {
    // Decision 0189: what follows a change joins its step.
    let mut doc = Document::new();
    doc.execute(Command::Create(crate::ObjectKind::Group))
        .unwrap();
    let made = doc.changes_made();
    let steps = doc.undo_steps();
    doc.execute_with_last(Command::SetTextureSet {
        material: "Wood".into(),
        set: Some(set_with_pixel(64, [9, 9, 9, 255])),
    })
    .unwrap();
    assert_eq!(doc.undo_steps(), steps, "joined the group's step");
    assert_eq!(doc.changes_made(), made, "not a change of its own");
    doc.undo().unwrap();
    assert!(doc.scene().paint().is_empty());
    assert!(doc.scene().walk().is_empty(), "both undone");
    doc.redo().unwrap();
    assert!(doc.scene().paint().set("Wood").is_some());
    assert_eq!(doc.changes_made(), made, "undo and redo aren't changes");
    // With nothing to join (a project just opened), no step: the person
    // did nothing to take back.
    let mut empty = Document::new();
    empty
        .execute_with_last(Command::SetTextureSet {
            material: "Wood".into(),
            set: Some(set_with_pixel(64, [9, 9, 9, 255])),
        })
        .unwrap();
    assert!(empty.scene().paint().set("Wood").is_some());
    assert_eq!(empty.undo_steps(), 0);
}

/// Sets "Wood" to a set whose first pixel is `shade`, as `how` says.
fn wood(shade: u8) -> Command {
    Command::SetTextureSet {
        material: "Wood".into(),
        set: Some(set_with_pixel(64, [shade, 0, 0, 255])),
    }
}

/// The shade of "Wood"'s first pixel; 0 with no such set.
fn shade(doc: &Document) -> u8 {
    let set = doc.scene().paint().set("Wood");
    set.map_or(0, |s| s.layers[0].image().unwrap().pixel(0, 0)[0])
}

#[test]
fn a_result_landing_after_an_undo_leaves_redo_whole() {
    // The December 2026 review: the redo list was recorded on the paint
    // from before the result, so Redo did nothing, for good.
    let mut doc = Document::new();
    for s in [1, 2, 3, 4] {
        doc.execute(wood(s)).unwrap();
    }
    doc.undo().unwrap();
    doc.undo().unwrap();
    doc.execute_with_last(wood(20)).unwrap();
    assert_eq!((doc.undo_steps(), doc.redo_steps()), (2, 2));
    // Forwards, with another result in between, and all the way back.
    assert!(doc.redo().is_some());
    assert_eq!(shade(&doc), 3);
    doc.execute_with_last(wood(30)).unwrap();
    assert!(doc.redo().is_some());
    assert_eq!(shade(&doc), 4);
    for expected in [30, 20, 1, 0] {
        assert!(doc.undo().is_some());
        assert_eq!(shade(&doc), expected);
    }
    // And forwards again.
    for expected in [1, 20, 30, 4] {
        assert!(doc.redo().is_some());
        assert_eq!(shade(&doc), expected);
    }
    assert_eq!(doc.history_memory(), doc.history().measured());
}

#[test]
fn a_result_landing_with_everything_undone_keeps_the_redo_list() {
    let mut doc = Document::new().with_paint({
        let mut paint = paint::PaintStore::default();
        paint.put(
            "Wood",
            Some(std::sync::Arc::new(set_with_pixel(64, [1, 0, 0, 255]))),
        );
        paint
    });
    doc.execute(wood(2)).unwrap();
    doc.undo().unwrap();
    doc.execute_with_last(wood(10)).unwrap();
    assert_eq!((doc.undo_steps(), doc.redo_steps()), (0, 1));
    assert!(doc.redo().is_some());
    assert_eq!(shade(&doc), 2);
    assert!(doc.undo().is_some());
    assert_eq!(shade(&doc), 10);
    // New work forgets the redo list, as ever.
    doc.execute(wood(5)).unwrap();
    assert_eq!((doc.undo_steps(), doc.redo_steps()), (1, 0));
    assert!(doc.undo().is_some());
    assert_eq!(shade(&doc), 10);
}

#[test]
fn undo_and_redo_stay_exact_whatever_lands_in_between() {
    // Random strokes, results, undos and redos: every undo is taken back
    // exactly by a redo, and neither ever refuses.
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut doc = Document::new();
    doc.execute(wood(1)).unwrap();
    for _ in 0..2000 {
        let s = 1 + random(250) as u8;
        match random(6) {
            0 => doc.execute(wood(s)).unwrap(),
            1 | 2 if doc.scene().paint().set("Wood").is_some() => {
                doc.execute_with_last(wood(s)).unwrap();
            }
            3 if doc.undo_steps() > 0 => {
                let before = shade(&doc);
                assert!(doc.undo().is_some());
                assert!(doc.redo().is_some());
                assert_eq!(shade(&doc), before);
            }
            4 => assert_eq!(doc.undo_steps() > 0, doc.undo().is_some()),
            5 => assert_eq!(doc.redo_steps() > 0, doc.redo().is_some()),
            _ => {}
        }
        assert_eq!(doc.history_memory(), doc.history().measured());
    }
}

#[test]
fn a_strokes_frames_are_one_change_keeping_no_tiles_between() {
    // Every frame of a stroke sets the texture set under one key: the step
    // keeps the set from before the stroke and after it, not each frame's.
    let mut doc = Document::new();
    for shade in 1..=5u8 {
        doc.execute_merging(
            Command::SetTextureSet {
                material: "Wood".into(),
                set: Some(set_with_pixel(64, [shade, 0, 0, 255])),
            },
            7,
        )
        .unwrap();
    }
    assert_eq!(doc.undo_steps(), 1);
    let one = doc.history_memory();
    assert!(one < 3 * paint::TILE_BYTES, "{one}");
    doc.undo().unwrap();
    assert!(doc.scene().paint().is_empty());
    doc.redo().unwrap();
    let set = doc.scene().paint().set("Wood").unwrap();
    assert_eq!(set.layers[0].image().unwrap().pixel(0, 0), [5, 0, 0, 255]);
}

/// Creates a standard `kind` and returns its id.
fn create(doc: &mut Document, kind: crate::PrimitiveKind) -> crate::ObjectId {
    doc.execute(Command::Create(crate::ObjectKind::Primitive(
        kind.standard(),
    )))
    .unwrap();
    doc.selection()[0]
}

#[test]
fn a_new_shape_starts_clean_when_the_standard_material_holds_paint() {
    // Decision 0232: the project lead painted a cube, deleted it, made a
    // sphere and saw the cube's paint on it.
    let mut doc = Document::new();
    let standard = crate::Material::standard().name;
    let cube = create(&mut doc, crate::PrimitiveKind::Cube);
    assert!(doc.scene().object(cube).unwrap().materials.is_empty());
    doc.execute(Command::SetTextureSet {
        material: standard.clone(),
        set: Some(set_with_pixel(64, [255, 0, 0, 255])),
    })
    .unwrap();
    doc.execute(Command::Delete(vec![cube])).unwrap();
    let sphere = create(&mut doc, crate::PrimitiveKind::Sphere);
    let name = doc.scene().object(sphere).unwrap().name.clone();
    let materials = doc.scene().material_list(sphere);
    assert_eq!(materials.len(), 1);
    assert_eq!(materials[0].name, name, "named after it");
    assert_eq!(materials[0].color, crate::Material::standard().color);
    assert!(doc.scene().paint().set(&name).is_none(), "no paint on it");
    // Another one gets a name of its own too.
    let second = create(&mut doc, crate::PrimitiveKind::Sphere);
    let other = doc.scene().material_list(second)[0].name.clone();
    assert_ne!(other, name);
    // Undo takes the shape away with its material.
    doc.undo().unwrap();
    assert!(doc.scene().object(second).is_none());
}

#[test]
fn with_no_paint_on_the_standard_material_new_shapes_keep_it() {
    let mut doc = Document::new();
    let a = create(&mut doc, crate::PrimitiveKind::Cube);
    let b = create(&mut doc, crate::PrimitiveKind::Sphere);
    for id in [a, b] {
        assert_eq!(
            doc.scene().material_list(id)[0].name,
            crate::Material::standard().name
        );
    }
}

#[test]
fn a_material_name_is_never_one_in_use() {
    let mut doc = Document::new();
    let standard = crate::Material::standard().name;
    assert_ne!(doc.scene().unused_material_name(&standard), standard);
    doc.execute(Command::SetTextureSet {
        material: "Sphere".into(),
        set: Some(set_with_pixel(64, [1, 1, 1, 255])),
    })
    .unwrap();
    assert_eq!(doc.scene().unused_material_name("Sphere"), "Sphere 2");
    assert_eq!(doc.scene().unused_material_name("Cone"), "Cone");
}

#[test]
fn the_graphs_follow_the_palettes_through_undo_and_opening() {
    use paint::palette::Palette;
    let mut doc = Document::new();
    let palette = Palette {
        name: "Game".into(),
        colours: vec![[10, 20, 30]],
    };
    doc.execute(Command::SetPalettes(vec![palette.clone()]))
        .unwrap();
    let seen = |doc: &Document| doc.scene().graphs().registry().palettes().len();
    assert_eq!(seen(&doc), 1);
    assert_eq!(
        doc.scene()
            .graphs()
            .registry()
            .palettes()
            .find("Game")
            .unwrap()
            .colours,
        palette.colours
    );
    doc.undo().unwrap();
    assert_eq!(seen(&doc), 0);
    doc.redo().unwrap();
    assert_eq!(seen(&doc), 1);
    // A project being opened: paint and graphs in either order.
    let mut store = paint::PaintStore::default();
    store.set_palettes(vec![palette]);
    let a = crate::Scene::new()
        .with_paint(store.clone())
        .with_graphs(matgraph::GraphStore::new());
    let b = crate::Scene::new()
        .with_graphs(matgraph::GraphStore::new())
        .with_paint(store);
    assert_eq!(a.graphs().registry().palettes().len(), 1);
    assert_eq!(b.graphs().registry().palettes().len(), 1);
}
