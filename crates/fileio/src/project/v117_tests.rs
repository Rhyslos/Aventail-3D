//! Tests for version 117: version 116 with how each stroke was worked out
//! and which way it went (decision 0333).

use super::v116_tests::rich_document_v116;
use super::*;
use paint::{DabRecord, Laying, StrokeRecord, Tip};
use std::sync::Arc;

/// Everything version 116 stores, with a bristle stroke laid along the
/// surface, its second dab mirror painting's. The version 117 sample
/// holds exactly this.
pub(super) fn rich_document_v117() -> Document {
    let mut doc = rich_document_v116();
    let mut set = (**doc.scene().paint().set("Default").unwrap()).clone();
    let first = (*set.layers[0].strokes[0]).clone();
    let dab = |x: f32, mirrored: bool| DabRecord {
        at: glam::Vec3::new(x, -50.0, 40.0),
        toward: glam::Vec3::NEG_Y,
        radius: 3.0,
        strength: 0.5,
        way: glam::Vec3::new(if mirrored { -0.6 } else { 0.6 }, 0.0, 0.8),
        mirrored,
        lean: glam::Vec2::ZERO,
        sprout: paint::Sprout::None,
    };
    set.layers[0].strokes.push(Arc::new(StrokeRecord {
        dabs: vec![dab(10.0, false), dab(-10.0, true)],
        fills: Vec::new(),
        figures: Vec::new(),
        tip: Tip::Bristle,
        alignment: paint::Alignment::Wrap,
        laying: Laying::Along,
        ..first
    }));
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

fn strokes(doc: &Document) -> Vec<Arc<StrokeRecord>> {
    doc.scene().paint().set("Default").unwrap().layers[0]
        .strokes
        .clone()
}

#[test]
fn each_strokes_way_survives_a_round_trip() {
    let doc = rich_document_v117();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(strokes(&back), strokes(&doc));
    // A round dab looks the same whichever way it goes: not stored.
    let mut set = (**doc.scene().paint().set("Default").unwrap()).clone();
    let last = set.layers[0].strokes.pop().unwrap();
    set.layers[0].strokes.push(Arc::new(StrokeRecord {
        tip: Tip::Round,
        ..(*last).clone()
    }));
    let mut doc = doc;
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    let round = strokes(&back).pop().unwrap();
    assert!(round.dabs.iter().all(|d| d.way == glam::Vec3::ZERO));
    assert_eq!(round.dabs[0].at, last.dabs[0].at);
    assert_eq!(round.laying, Laying::Along);
}

const SAMPLE_V117: &[u8] = include_bytes!("../../tests/data/sample-v117.avtl");

#[test]
fn a_file_saved_by_format_version_117_opens_with_its_strokes() {
    let doc = from_bytes(SAMPLE_V117).expect("the version 117 sample opens");
    assert_eq!(strokes(&doc), strokes(&rich_document_v117()));
}

#[test]
fn strokes_in_a_version_116_file_stay_as_they_were_painted() {
    const SAMPLE_V116: &[u8] = include_bytes!("../../tests/data/sample-v116.avtl");
    let doc = from_bytes(SAMPLE_V116).unwrap();
    let all = strokes(&doc);
    assert!(!all.is_empty());
    assert!(all.iter().all(|s| s.laying == Laying::Straight));
    assert!(
        all.iter()
            .flat_map(|s| &s.dabs)
            .all(|d| d.way == glam::Vec3::ZERO && !d.mirrored)
    );
}

#[test]
fn damaged_ways_are_refused() {
    let good = v43::ProjectV43::from_document(&rich_document_v117());
    let changed = |change: fn(&mut v65::StrokeV65)| {
        let mut bad = good.clone();
        if let Some(p) = bad.paint.as_mut() {
            let strokes = &mut p.sets[0].layers[0].strokes;
            let last = strokes.len() - 1;
            change(&mut strokes[last]);
        }
        bad.into_document()
    };
    assert!(changed(|_| {}).is_ok());
    assert!(changed(|s| s.laying = 9).is_err());
    assert!(changed(|s| s.ways = s.ways.iter().take(1).copied().collect()).is_err());
    assert!(changed(|s| s.ways[0].0[1] = f32::NAN).is_err());
}
