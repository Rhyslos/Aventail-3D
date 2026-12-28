//! Tests for version 118: version 117 with strokes whose edges are smoothed
//! to the texel, and what they go by (decision 0337).

use super::v117_tests::rich_document_v117;
use super::*;
use paint::{DabRecord, Laying, StrokeRecord, Tip};
use std::sync::Arc;

/// Everything version 117 stores, with a dry brush stroke laid the new way
/// by a pen that leant over. The version 118 sample holds exactly this.
pub(super) fn rich_document_v118() -> Document {
    let mut doc = rich_document_v117();
    let mut set = (**doc.scene().paint().set("Default").unwrap()).clone();
    let first = (*set.layers[0].strokes[0]).clone();
    let dab = |x: f32, lean: f32| DabRecord {
        at: glam::Vec3::new(x, -50.0, 60.0),
        toward: glam::Vec3::NEG_Y,
        radius: 4.0,
        strength: 0.75,
        way: glam::Vec3::X,
        mirrored: false,
        lean: glam::Vec2::new(0.125, lean),
        sprout: paint::Sprout::None,
    };
    set.layers[0].strokes.push(Arc::new(StrokeRecord {
        dabs: vec![dab(-10.0, 0.5), dab(-9.0, 0.625)],
        fills: Vec::new(),
        figures: Vec::new(),
        tip: Tip::DryBrush,
        alignment: paint::Alignment::Wrap,
        laying: Laying::Fine,
        grain: 0.5,
        seed: 7,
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
fn what_a_stroke_goes_by_survives_a_round_trip() {
    let doc = rich_document_v118();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(strokes(&back), strokes(&doc));
    let last = strokes(&back).pop().unwrap();
    assert_eq!((last.laying, last.grain, last.seed), (Laying::Fine, 0.5, 7));
    assert_eq!(last.dabs[1].lean.y, 0.625);
}

const SAMPLE_V118: &[u8] = include_bytes!("../../tests/data/sample-v118.avtl");

#[test]
fn a_file_saved_by_format_version_118_opens_with_its_strokes() {
    let doc = from_bytes(SAMPLE_V118).expect("the version 118 sample opens");
    assert_eq!(strokes(&doc), strokes(&rich_document_v118()));
}

#[test]
fn strokes_in_a_version_117_file_stay_as_they_were_painted() {
    const SAMPLE_V117: &[u8] = include_bytes!("../../tests/data/sample-v117.avtl");
    let all = strokes(&from_bytes(SAMPLE_V117).unwrap());
    assert!(!all.is_empty());
    assert!(all.iter().all(|s| s.laying != Laying::Fine));
    assert!(all.iter().all(|s| s.grain == 0.0 && s.seed == 0));
}

#[test]
fn damaged_strokes_are_refused() {
    let good = v43::ProjectV43::from_document(&rich_document_v118());
    let changed = |change: fn(&mut v118::FineV118)| {
        let mut bad = good.clone();
        if let Some(p) = bad.paint.as_mut() {
            let strokes = &mut p.sets[0].layers[0].strokes;
            let last = strokes.len() - 1;
            change(strokes[last].fine.as_mut().unwrap());
        }
        bad.into_document()
    };
    assert!(changed(|_| {}).is_ok());
    assert!(changed(|f| f.leans = f.leans.iter().take(1).copied().collect()).is_err());
    assert!(changed(|f| f.leans[0][1] = f32::NAN).is_err());
    assert!(changed(|f| f.leans[0][1] = 40.0).is_err());
    assert!(changed(|f| f.grain = -1.0).is_err());
    assert!(changed(|f| f.grain = f32::INFINITY).is_err());
}
