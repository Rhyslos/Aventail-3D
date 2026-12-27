//! Tests for version 119: version 118 with layers whose see-through part is
//! locked, strokes painted on them (decision 0342), and the later blend
//! modes (decision 0343).

use super::v118_tests::rich_document_v118;
use super::*;
use paint::{Blend, Layer, StrokeRecord, TextureSet};
use std::sync::Arc;

/// Everything version 118 stores, with the first layer locked and a stroke
/// painted on it since, and a layer mixed in each of the later modes. The
/// version 119 sample holds exactly this.
pub(super) fn rich_document_v119() -> Document {
    let mut doc = rich_document_v118();
    let mut set = painted(&doc);
    let last = (**set.layers[0].strokes.last().unwrap()).clone();
    set.layers[0].locked = true;
    set.layers[0].strokes.push(Arc::new(StrokeRecord {
        locked: true,
        seed: 8,
        ..last
    }));
    for (n, blend) in LATER.into_iter().enumerate() {
        let mut layer = Layer::fill(format!("Later {n}"), [n as u8 * 40, 90, 200, 255]);
        layer.blend = blend;
        set.layers.push(layer);
    }
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

const LATER: [Blend; 4] = [
    Blend::SoftLight,
    Blend::Darken,
    Blend::Lighten,
    Blend::ColourDodge,
];

fn painted(doc: &Document) -> TextureSet {
    (**doc.scene().paint().set("Default").unwrap()).clone()
}

#[test]
fn locks_and_later_modes_survive_a_round_trip() {
    let doc = rich_document_v119();
    let back = painted(&from_bytes(&to_bytes(&doc).unwrap()).unwrap());
    assert_eq!(back, painted(&doc));
    assert!(back.layers[0].locked && !back.layers[1].locked);
    assert!(back.layers[0].strokes.last().unwrap().locked);
    assert!(!back.layers[0].strokes[0].locked);
    let modes: Vec<Blend> = back.layers.iter().rev().take(4).map(|l| l.blend).collect();
    assert_eq!(modes, LATER.into_iter().rev().collect::<Vec<_>>());
}

const SAMPLE_V119: &[u8] = include_bytes!("../../tests/data/sample-v119.avtl");

#[test]
fn a_file_saved_by_format_version_119_opens_with_its_layers() {
    let doc = from_bytes(SAMPLE_V119).expect("the version 119 sample opens");
    assert_eq!(painted(&doc), painted(&rich_document_v119()));
}

#[test]
fn a_version_118_file_opens_with_nothing_locked() {
    const SAMPLE_V118: &[u8] = include_bytes!("../../tests/data/sample-v118.avtl");
    let set = painted(&from_bytes(SAMPLE_V118).unwrap());
    let all = set.listed(true);
    assert!(all.iter().all(|(p, _)| !set.layer(p).unwrap().locked));
    assert!(set.layers[0].strokes.iter().all(|s| !s.locked));
}

#[test]
fn a_mode_no_version_knows_is_refused_and_says_so() {
    let mut bad = v43::ProjectV43::from_document(&rich_document_v119());
    if let Some(p) = bad.paint.as_mut() {
        p.sets[0].layers[0].blend = 12;
    }
    let why = bad.into_document().unwrap_err().to_string();
    assert!(why.contains("mixing paint layers"), "{why}");
}
