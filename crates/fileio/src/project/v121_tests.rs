//! Tests for version 121: version 120 with Colour change layers (decision
//! 0348).

use super::v120_tests::{
    rich_document_v120, same_versions, same_versions_from_another_computer, versions_sum,
};
use super::*;
use paint::{ColourChange, ColourSwap, Content, Layer, Mask, TextureSet};
use scene::versions::{next_id, painting};
use scene::{Command, UvVersion};
use std::sync::Arc;

/// Settings that say something in every place.
fn settings() -> ColourChange {
    let standard = ColourChange::default();
    ColourChange {
        hue: -35.5,
        saturation: 0.25,
        lightness: -0.125,
        contrast: 0.5,
        warmth: 0.75,
        shadows: -1.0,
        highlights: 1.0,
        swaps: vec![
            ColourSwap {
                from: [200, 55, 50],
                to: [50, 90, 180],
            },
            ColourSwap {
                from: [1, 2, 3],
                to: [4, 5, 6],
            },
        ],
        near: 0.6,
        run_on: true,
        run: standard.run.with_stop_added().unwrap(),
    }
}

/// Everything version 120 stores, with Colour change layers in the painting:
/// one clipped with a mask, and one in a group; and a version of the unwrap
/// that has them too. The version 121 sample holds exactly this.
pub(super) fn rich_document_v121() -> Document {
    let mut doc = rich_document_v120();
    let mut set = (*painted(&doc)).clone();
    let mut warmer = Layer::change("Warmer", settings());
    warmer.clipped = true;
    warmer.opacity = 0.5;
    let mut mask = Mask::new(set.size, true).unwrap();
    mask.image.set_pixel(7, 9, [0, 0, 0, 255]);
    warmer.mask = Some(mask);
    let inside = Layer::change("In a group", ColourChange::default());
    set.layers.insert(1, warmer);
    set.layers.push(Layer::group(
        "Changed",
        vec![Layer::fill("Fill", [9, 8, 7, 255]), inside],
    ));
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    let mut list = doc.scene().versions().to_vec();
    let ids: Vec<scene::ObjectId> = doc.scene().walk().into_iter().map(|(id, _)| id).collect();
    let mut version = UvVersion::of(doc.scene(), &ids, "With changes").unwrap();
    version.id = next_id(&list);
    version.when = Some(1_766_800_120);
    version.paint = vec![painting("Default", &painted(&doc))];
    list.push(version);
    doc.execute(Command::SetVersions(list)).unwrap();
    doc
}

fn painted(doc: &Document) -> Arc<TextureSet> {
    Arc::clone(doc.scene().paint().set("Default").unwrap())
}

/// Checks the painting of `back` is that of `doc`, to the last texel and
/// setting.
fn same_painting(doc: &Document, back: &Document) {
    assert_eq!(painted(back), painted(doc));
    let set = painted(back);
    assert_eq!(set.layers[1].colour_change(), Some(&settings()));
    assert_eq!(
        set.layers[1].mask.as_ref().unwrap().image.pixel(7, 9)[3],
        255
    );
    let last = back.scene().versions().last().unwrap().paint[0].clone();
    let last = last.paint.whole().unwrap();
    assert_eq!(last.layers[1].colour_change(), Some(&settings()));
}

#[test]
fn colour_changes_survive_a_round_trip_in_the_painting_and_in_versions() {
    let doc = rich_document_v121();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    same_painting(&doc, &back);
    same_versions(&doc, &back);
    // Again, from what was opened.
    let again = from_bytes(&to_bytes(&back).unwrap()).unwrap();
    same_painting(&doc, &again);
    same_versions(&doc, &again);
}

const SAMPLE_V121: &[u8] = include_bytes!("../../tests/data/sample-v121.avtl");

#[test]
fn a_file_saved_by_format_version_121_opens_with_its_colour_changes() {
    let back = from_bytes(SAMPLE_V121).expect("the version 121 sample opens");
    let doc = rich_document_v121();
    same_painting(&doc, &back);
    same_versions_from_another_computer(&doc, &back);
    // Places and pixels as the computer that wrote it had them.
    // (The document made anew here has the same.)
    assert_eq!(versions_sum(&back), 0x5f71_68f5_230c_4214);
}

#[test]
fn a_version_120_file_opens_with_no_colour_changes() {
    const SAMPLE_V120: &[u8] = include_bytes!("../../tests/data/sample-v120.avtl");
    let set = painted(&from_bytes(SAMPLE_V120).unwrap());
    let all = set.listed(true);
    assert!(
        all.iter()
            .all(|(p, _)| set.layer(p).unwrap().colour_change().is_none())
    );
}

/// A layer as stored, with something wrong with it.
fn read(change: impl FnOnce(&mut v64::LayerV64)) -> Result<Layer, v1::Problem> {
    let mut stored = v64::layer_of(&Layer::change("Change", settings()));
    change(&mut stored);
    v64::layer_from(stored, (64, &v122::Tips::default()), 0)
}

#[test]
fn a_damaged_colour_change_is_refused() {
    let fine = read(|_| {}).unwrap();
    assert!(matches!(&fine.content, Content::Change(c) if *c.settings() == settings()));
    assert!(read(|l| l.fill = Some([1; 4])).is_err());
    assert!(read(|l| l.children = Some(Vec::new().into())).is_err());
    assert!(
        read(|l| {
            let mut image = paint::Image::new(64).unwrap();
            image.set_pixel(0, 0, [255; 4]);
            l.tiles = v64::tiles_of(&image);
        })
        .is_err()
    );
    let bad: [fn(&mut v121::ColourChangeV121); 5] = [
        |c| c.hue = f32::NAN,
        |c| c.contrast = 1.5,
        |c| c.near = -0.1,
        |c| c.swaps = vec![([0; 3], [1; 3]); 5].into(),
        |c| c.run.stops = Vec::new().into(),
    ];
    for damage in bad {
        let read = read(|l| damage(l.change.as_mut().unwrap()));
        assert!(read.is_err());
    }
}

/// Changed bytes in the sample open or are refused, never a panic.
#[test]
fn fuzz_changed_bytes_open_or_are_refused() {
    let layer = v64::layer_of(&Layer::change("Change", settings()));
    let mut good = Vec::new();
    ciborium::into_writer(&layer, &mut good).unwrap();
    let mut n = 9u32;
    let mut next = move |most: usize| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as usize % most
    };
    let mut opened = 0;
    for _ in 0..4000 {
        let mut bytes = good.clone();
        for _ in 0..1 + next(3) {
            let at = next(bytes.len());
            bytes[at] = next(256) as u8;
        }
        let stored: Result<v64::LayerV64, _> = ciborium::from_reader(bytes.as_slice());
        if let Ok(layer) = stored.map_err(|_| ()).and_then(|s| {
            // (A layer that isn't sound is refused with its set.)
            v64::layer_from(s, (64, &v122::Tips::default()), 0).map_err(|_| ())
        }) {
            opened += usize::from(layer.is_valid());
        }
    }
    assert!(opened > 100, "{opened}");
}
