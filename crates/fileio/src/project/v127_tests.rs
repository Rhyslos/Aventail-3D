//! Tests for version 127: version 126 with touched-up smart masks, textures
//! that tile and a reference picture (decisions 0355 to 0357).

use super::v120_tests::{same_versions, same_versions_from_another_computer, versions_sum};
use super::v125_tests::rich_document_v125;
use super::*;
use paint::{Image, Layer, Mask, Picture, Reference, SmartKind, SmartMask, TextureSet};
use scene::Command;
use scene::versions::painting;
use std::sync::Arc;

/// A picture whose pixels are the same on every computer.
fn concept() -> Reference {
    let pixels = (0..20 * 12u32).flat_map(|i| [(i * 3) as u8, 40, i as u8, 255]);
    let picture = Picture::new(20, 12, pixels.collect()).unwrap();
    Reference::new("Concept.png", &picture)
}

/// A fill shown through a smart mask with two touch-ups, one half as strong.
fn touched(size: u32) -> Layer {
    let mut mask = Mask::new(size, false).unwrap();
    mask.smart = Some(SmartMask::of(SmartKind::Edges));
    let mut made = Image::new(size).unwrap();
    for i in 0..60 {
        made.set_pixel(i, 7, [200, 200, 200, 255]);
    }
    mask.set_made(made);
    let mut painting = mask.painting();
    painting.set_pixel(3, 7, [0, 0, 0, 255]);
    painting.set_pixel(4, 7, [0, 0, 0, 128]);
    painting.set_pixel(70, 90, [255; 4]);
    mask.set_painting(painting);
    let mut layer = Layer::fill("Edges", [230, 220, 200, 255]);
    layer.mask = Some(mask);
    layer
}

/// Everything version 125 stores, with a touched-up smart mask, a reference
/// picture and a texture that tiles, its last stroke painted on it so. The
/// version 127 sample holds exactly this.
fn rich_document_v127() -> Document {
    let mut doc = rich_document_v125();
    let mut set = (*painted(&doc)).clone();
    let size = set.size;
    set.layers.push(touched(size));
    set.repeats = true;
    let paths: Vec<_> = set.listed(true).into_iter().map(|(p, _)| p).collect();
    let with_strokes = (paths.iter()).find(|p| !set.layer(p).unwrap().strokes.is_empty());
    let layer = set.layer_mut(&with_strokes.unwrap().clone()).unwrap();
    let last = Arc::make_mut(layer.strokes.last_mut().unwrap());
    last.repeats = true;
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc.execute(Command::SetReference(Some(concept()))).unwrap();
    doc
}

fn painted(doc: &Document) -> Arc<TextureSet> {
    Arc::clone(doc.scene().paint().set("Default").unwrap())
}

/// How many strokes of `layers`, and of those in them, were painted on a
/// texture that tiles.
fn repeating(layers: &[Layer]) -> usize {
    layers
        .iter()
        .map(|l| {
            let own = l.strokes.iter().filter(|s| s.repeats).count();
            own + l.children().map_or(0, |c| repeating(c))
        })
        .sum()
}

fn same(back: &Document) {
    let set = painted(back);
    assert_eq!(*set.layers.last().unwrap(), touched(set.size));
    assert!(set.repeats);
    assert_eq!(repeating(&set.layers), 1);
    assert_eq!(back.scene().paint().reference(), Some(&concept()));
}

#[test]
fn all_three_survive_a_round_trip() {
    let doc = rich_document_v127();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(painted(&back), painted(&doc));
    same(&back);
    same_versions(&doc, &back);
    // The two halves of the mask are apart: made again, the touch-ups stay.
    let mut layer = painted(&back).layers.last().unwrap().clone();
    let mask = layer.mask.as_mut().unwrap();
    mask.set_made(Image::new(painted(&back).size).unwrap());
    assert_eq!(mask.image.pixel(70, 90), [255; 4]);
    assert_eq!(mask.image.pixel(9, 7), [0; 4]);
}

/// A version of the unwrap keeps the touch-ups and that its texture tiled.
#[test]
fn a_version_of_the_unwrap_keeps_them_too() {
    let mut bare = rich_document_v125();
    let mut versions = bare.scene().versions().to_vec();
    let set = painted(&rich_document_v127());
    versions.last_mut().unwrap().paint = vec![painting("Default", &set)];
    bare.execute(Command::SetVersions(versions)).unwrap();
    let back = from_bytes(&to_bytes(&bare).unwrap()).unwrap();
    let kept = back.scene().versions().last().unwrap().paint[0].clone();
    let whole = kept.paint.whole().unwrap();
    assert!(whole.repeats);
    assert_eq!(*whole.layers.last().unwrap(), touched(whole.size));
    same_versions(&bare, &back);
}

/// A project with nothing painted keeps its reference picture.
#[test]
fn a_reference_picture_alone_is_saved() {
    let mut doc = Document::default();
    doc.execute(Command::SetReference(Some(concept()))).unwrap();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(back.scene().paint().reference(), Some(&concept()));
    doc.execute(Command::SetReference(None)).unwrap();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert!(back.scene().paint().is_empty());
}

const SAMPLE_V127: &[u8] = include_bytes!("../../tests/data/sample-v127.avtl");

#[test]
fn a_file_saved_by_format_version_126_opens_with_them() {
    let back = from_bytes(SAMPLE_V127).expect("the version 127 sample opens");
    same(&back);
    let doc = rich_document_v127();
    assert_eq!(painted(&back).layers.len(), painted(&doc).layers.len());
    same_versions_from_another_computer(&doc, &back);
    assert_eq!(versions_sum(&back), VERSIONS_SUM);
}

/// The sample's versions, as they were written (they are version 122's).
const VERSIONS_SUM: u64 = 0x5e8c_1a9d_e244_6365;

#[test]
fn a_version_125_file_has_none_of_them() {
    const SAMPLE_V125: &[u8] = include_bytes!("../../tests/data/sample-v125.avtl");
    let back = from_bytes(SAMPLE_V125).unwrap();
    let set = painted(&back);
    assert!(!set.repeats && repeating(&set.layers) == 0);
    assert_eq!(back.scene().paint().reference(), None);
    let touch = |path: &paint::LayerPath| {
        let mask = set.layer(path).unwrap().mask.as_ref();
        mask.is_some_and(|m| m.touch.is_some())
    };
    assert!(!set.listed(true).iter().any(|(path, _)| touch(path)));
}

/// Writes the sample: `cargo test -p fileio write_the_v127 -- --ignored`.
#[test]
#[ignore = "writes the sample"]
#[allow(clippy::print_stdout)]
fn write_the_v127_sample() {
    let doc = rich_document_v127();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sample-v127.avtl");
    std::fs::write(path, to_bytes(&doc).unwrap()).unwrap();
    let back = from_bytes(&std::fs::read(path).unwrap()).unwrap();
    println!("VERSIONS_SUM: {:#018x}", versions_sum(&back));
}

/// The rich document as stored, with something wrong with it.
fn read(change: impl FnOnce(&mut v43::ProjectV43)) -> Result<Document, v1::Problem> {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v127());
    change(&mut stored);
    stored.into_document()
}

fn reference(project: &mut v43::ProjectV43) -> &mut v127::ReferenceV127 {
    let paint = project.paint.as_mut().unwrap();
    paint.reference.as_mut().unwrap()
}

fn mask(project: &mut v43::ProjectV43) -> &mut v67::MaskV67 {
    let layers = &mut project.paint.as_mut().unwrap().sets[0].layers;
    let last = layers.len() - 1;
    layers[last].mask.as_mut().unwrap()
}

#[test]
fn damage_is_refused() {
    assert!(read(|_| {}).is_ok());
    let bad: [fn(&mut v43::ProjectV43); 6] = [
        |p| reference(p).picture.width = 0,
        |p| reference(p).picture.height = 13,
        |p| reference(p).picture.width = u32::MAX,
        |p| reference(p).name = "x".repeat(5000),
        |p| reference(p).picture.packed.0.truncate(9),
        |p| {
            let tiles = mask(p).touch.as_mut().unwrap();
            tiles[0].index = u32::MAX;
        },
    ];
    for (i, damage) in bad.into_iter().enumerate() {
        assert!(read(damage).is_err(), "{i}");
    }
    // Touch-ups on a mask that isn't a smart one mean nothing.
    let back = read(|p| mask(p).smart = None).unwrap();
    let set = painted(&back);
    assert!(
        set.layers
            .last()
            .unwrap()
            .mask
            .as_ref()
            .unwrap()
            .touch
            .is_none()
    );
}

/// Changed bytes in a stored reference picture and mask are read or
/// refused, never a panic.
#[test]
fn fuzz_changed_bytes_open_or_are_refused() {
    let mut project = v43::ProjectV43::from_document(&rich_document_v127());
    let mut good = Vec::new();
    let stored = (reference(&mut project).clone(), mask(&mut project).clone());
    ciborium::into_writer(&stored, &mut good).unwrap();
    let mut n = 27u32;
    let mut next = move |most: usize| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as usize % most
    };
    let (mut opened, mut refused) = (0, 0);
    for _ in 0..3000 {
        let mut bytes = good.clone();
        for _ in 0..1 + next(12) {
            let at = next(bytes.len());
            bytes[at] = next(256) as u8;
        }
        let read: Result<(v127::ReferenceV127, v67::MaskV67), _> =
            crate::limits::within(64 << 20, || ciborium::from_reader(bytes.as_slice()));
        let Ok((reference, mask)) = read else {
            refused += 1;
            continue;
        };
        let reference = v127::reference_from(reference);
        let mask = v67::mask_from(mask, 128, &v122::Tips::default());
        match (reference, mask) {
            (Ok(reference), Ok(mask)) => {
                opened += 1;
                assert!(reference.is_valid());
                assert_eq!(mask.image.size(), 128);
            }
            _ => refused += 1,
        }
    }
    assert!(opened > 50 && refused > 50, "{opened} {refused}");
}
