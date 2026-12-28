//! Tests for version 125: version 124 with decals (decision 0353).

use super::v120_tests::{same_versions, same_versions_from_another_computer, versions_sum};
use super::v124_tests::rich_document_v124;
use super::*;
use glam::{Vec2, Vec3};
use paint::{Decal, Image, Layer, Picture, TextureSet};
use scene::Command;
use scene::versions::painting;
use std::sync::Arc;

/// A picture whose pixels are the same on every computer.
fn crest() -> Picture {
    let pixels = (0..24 * 16u32).flat_map(|i| [i as u8, (i * 7) as u8, 90, (i / 2) as u8]);
    Picture::new(24, 16, pixels.collect()).unwrap()
}

/// (Numbers told exactly.)
fn decal(flat: bool) -> Decal {
    Decal {
        picture: crest(),
        object: 1,
        at: Vec3::new(12.5, -50.0, 40.25),
        normal: Vec3::NEG_Y,
        across: Vec3::X,
        half: Vec2::new(18.0, 12.5),
        scale: Vec3::new(1.0, -2.0, 0.5),
        flat,
    }
}

fn layer(name: &str, size: u32, flat: bool) -> Layer {
    let mut image = Image::new(size).unwrap();
    image.set_pixel(3, 5, [1, 2, 3, 200]);
    let mut layer = Layer::paint(name, image);
    layer.decal = Some(decal(flat));
    layer
}

/// Everything version 124 stores, with two decals of one picture, one of
/// them in a group. The version 125 sample holds exactly this.
pub(super) fn rich_document_v125() -> Document {
    let mut doc = rich_document_v124();
    let mut set = (*painted(&doc)).clone();
    let size = set.size;
    set.layers.push(layer("Crest", size, false));
    let inside = vec![layer("Sign", size, true)];
    set.layers.push(Layer::group("Signs", inside));
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

fn painted(doc: &Document) -> Arc<TextureSet> {
    Arc::clone(doc.scene().paint().set("Default").unwrap())
}

fn same(back: &Document) {
    let set = painted(back);
    let [.., crest, signs] = &set.layers[..] else {
        panic!("its layers");
    };
    assert_eq!(*crest, layer("Crest", set.size, false));
    let sign = &signs.children().unwrap()[0];
    assert_eq!(*sign, layer("Sign", set.size, true));
}

#[test]
fn decals_survive_a_round_trip_and_share_their_picture() {
    let doc = rich_document_v125();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(painted(&back), painted(&doc));
    same(&back);
    same_versions(&doc, &back);
    let again = from_bytes(&to_bytes(&back).unwrap()).unwrap();
    assert_eq!(painted(&again), painted(&doc));
    let stored = v43::ProjectV43::from_document(&doc);
    assert_eq!(stored.pictures.len(), 1, "once, however many show it");
    let plain = v43::ProjectV43::from_document(&rich_document_v124());
    assert!(plain.pictures.is_empty());
}

/// A version of the unwrap keeps its decals too, and their pictures, when
/// the painting now has none.
#[test]
fn a_version_of_the_unwrap_keeps_its_decals() {
    let mut bare = rich_document_v124();
    let mut versions = bare.scene().versions().to_vec();
    let last = versions.last_mut().unwrap();
    last.paint = vec![painting("Default", &painted(&rich_document_v125()))];
    bare.execute(Command::SetVersions(versions)).unwrap();
    let back = from_bytes(&to_bytes(&bare).unwrap()).unwrap();
    let kept = back.scene().versions().last().unwrap().paint[0].clone();
    let whole = kept.paint.whole().unwrap();
    let sign = &whole.layers.last().unwrap().children().unwrap()[0];
    assert_eq!(sign.decal, Some(decal(true)));
    same_versions(&bare, &back);
}

const SAMPLE_V125: &[u8] = include_bytes!("../../tests/data/sample-v125.avtl");

#[test]
fn a_file_saved_by_format_version_125_opens_with_its_decals() {
    let back = from_bytes(SAMPLE_V125).expect("the version 125 sample opens");
    same(&back);
    let doc = rich_document_v125();
    assert_eq!(painted(&back).layers.len(), painted(&doc).layers.len());
    same_versions_from_another_computer(&doc, &back);
    assert_eq!(versions_sum(&back), VERSIONS_SUM);
}

/// The sample's versions, their places and pixels as they were written (they
/// are version 122's).
const VERSIONS_SUM: u64 = 0x5e8c_1a9d_e244_6365;

#[test]
fn a_version_124_file_has_no_decals() {
    const SAMPLE_V124: &[u8] = include_bytes!("../../tests/data/sample-v124.avtl");
    let set = painted(&from_bytes(SAMPLE_V124).unwrap());
    let layers = set.listed(true);
    let bare = |path: &paint::LayerPath| set.layer(path).unwrap().decal.is_none();
    assert!(layers.iter().all(|(path, _)| bare(path)));
}

/// Writes the sample: `cargo test -p fileio write_the_v125 -- --ignored`.
#[test]
#[ignore = "writes the sample"]
#[allow(clippy::print_stdout)]
fn write_the_v125_sample() {
    let doc = rich_document_v125();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sample-v125.avtl");
    std::fs::write(path, to_bytes(&doc).unwrap()).unwrap();
    let back = from_bytes(&std::fs::read(path).unwrap()).unwrap();
    println!("VERSIONS_SUM: {:#018x}", versions_sum(&back));
}

/// The rich document as stored, with something wrong with it.
fn read(change: impl FnOnce(&mut v43::ProjectV43)) -> Result<Document, v1::Problem> {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v125());
    change(&mut stored);
    stored.into_document()
}

fn stored(project: &mut v43::ProjectV43) -> &mut v125::DecalV125 {
    let layers = &mut project.paint.as_mut().unwrap().sets[0].layers;
    let at = layers.len() - 2;
    layers[at].decal.as_mut().unwrap()
}

#[test]
fn damaged_decals_are_refused() {
    assert!(read(|_| {}).is_ok());
    let bad: [fn(&mut v43::ProjectV43); 12] = [
        |p| stored(p).picture ^= 1,
        |p| stored(p).half[0] = f32::NAN,
        |p| stored(p).half[1] = 0.0,
        |p| stored(p).at[2] = f32::INFINITY,
        |p| stored(p).normal = [0.0; 3],
        |p| stored(p).across = [9.0, 0.0, 0.0],
        |p| stored(p).scale[1] = 0.0,
        |p| p.pictures = Vec::new().into(),
        |p| p.pictures[0].width = 0,
        |p| p.pictures[0].height = 17,
        // Far too big: refused before anything is unpacked.
        |p| (p.pictures[0].width, p.pictures[0].height) = (u32::MAX, u32::MAX),
        |p| {
            let packed = &mut p.pictures[0].packed.0;
            packed.truncate(packed.len() / 2);
        },
    ];
    for (i, damage) in bad.into_iter().enumerate() {
        assert!(read(damage).is_err(), "{i}");
    }
}

/// Changed bytes in a stored decal and its picture are read or refused,
/// never a panic, and what is read can be laid on a shape.
#[test]
fn fuzz_changed_bytes_open_or_are_refused_and_can_be_laid() {
    let mut project = v43::ProjectV43::from_document(&rich_document_v125());
    let mut good = Vec::new();
    let picture = project.pictures[0].clone();
    ciborium::into_writer(&(*stored(&mut project), picture), &mut good).unwrap();
    let mut n = 25u32;
    let mut next = move |most: usize| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as usize % most
    };
    let surface = paint::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let mut opened = 0;
    for _ in 0..3000 {
        let mut bytes = good.clone();
        for _ in 0..1 + next(3) {
            let at = next(bytes.len());
            bytes[at] = next(256) as u8;
        }
        let read: Result<(v125::DecalV125, v125::PictureV125), _> =
            crate::limits::within(8 << 20, || ciborium::from_reader(bytes.as_slice()));
        let Ok((mut decal, picture)) = read else {
            continue;
        };
        let Ok(pictures) = v125::pictures_from(vec![picture].into()) else {
            continue;
        };
        // (Its picture is another now, if its pixels changed.)
        decal.picture = *pictures.keys().next().unwrap();
        let Ok(decal) = v125::decal_from(decal, &pictures) else {
            continue;
        };
        opened += 1;
        if opened % 10 == 0 {
            let _ = paint::decal_image(&decal, &surface, &[0], 64);
        }
    }
    assert!(opened > 50, "{opened}");
}
