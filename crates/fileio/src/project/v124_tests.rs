//! Tests for version 124: version 123 with how a stroke's dabs grew from it
//! (decision 0351).

use super::v120_tests::{same_versions, same_versions_from_another_computer, versions_sum};
use super::v123_tests::rich_document_v123;
use super::*;
use paint::{DabRecord, Form, Grow, Mask, Side, Sprout, StrokeRecord, TextureSet, Tip};
use scene::Command;
use sculpt::Alpha;
use std::sync::Arc;

fn form(side: Side) -> Form {
    Form {
        roundness: 0.75,
        grow: Some(Grow {
            side,
            lean: 62.5,
            over: 0.375,
        }),
        ..Form::default()
    }
}

/// A picture of the person's own: its pixels are the same on every computer.
fn own() -> Arc<Alpha> {
    let values = (0..24 * 40).map(|i| (i * 11 % 256) as u8).collect();
    Arc::new(Alpha::new(24, 40, values, "Fern").unwrap())
}

fn stroke(kind: paint::BrushKind, side: Side) -> Arc<StrokeRecord> {
    let dabs = Sprout::ALL.into_iter().enumerate().map(|(n, sprout)| {
        // (Numbers told exactly.)
        DabRecord {
            at: glam::Vec3::new(n as f32 * 4.0 - 10.0, -50.0, 60.0),
            toward: glam::Vec3::NEG_Y,
            radius: 4.0,
            strength: 1.0,
            way: glam::Vec3::X,
            mirrored: n == 2,
            lean: glam::Vec2::ZERO,
            sprout,
        }
    });
    Arc::new(StrokeRecord {
        kind,
        color: [70, 130, 60, 255],
        hardness: 1.0,
        flow: 1.0,
        through: false,
        dabs: dabs.collect(),
        fills: Vec::new(),
        figures: Vec::new(),
        tip: Tip::Picture,
        alignment: paint::Alignment::Wrap,
        laying: paint::Laying::Fine,
        grain: 0.0,
        seed: 24,
        locked: false,
        form: form(side),
        picture: Some(own()),
        repeats: false,
    })
}

/// Everything version 123 stores, with strokes that grew on a layer and on a
/// mask. The version 124 sample holds exactly this.
pub(super) fn rich_document_v124() -> Document {
    let mut doc = rich_document_v123();
    let mut set = (*painted(&doc)).clone();
    let laid = stroke(paint::BrushKind::Paint, Side::Both);
    set.layers[0].strokes.push(laid);
    let mut masked = paint::Layer::fill("Ivy", [9, 80, 7, 255]);
    let mut mask = Mask::new(set.size, false).unwrap();
    let erased = stroke(paint::BrushKind::Erase, Side::Right);
    mask.strokes.push(erased);
    masked.mask = Some(mask);
    set.layers.push(masked);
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
    let laid = set.layers[0].strokes.last().unwrap();
    assert_eq!(**laid, *stroke(paint::BrushKind::Paint, Side::Both));
    let mask = set.layers.last().unwrap().mask.as_ref().unwrap();
    let erased = stroke(paint::BrushKind::Erase, Side::Right);
    assert_eq!(*mask.strokes[0], *erased);
}

#[test]
fn growing_strokes_survive_a_round_trip() {
    let doc = rich_document_v124();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(painted(&back), painted(&doc));
    same(&back);
    same_versions(&doc, &back);
    let again = from_bytes(&to_bytes(&back).unwrap()).unwrap();
    assert_eq!(painted(&again), painted(&doc));
}

const SAMPLE_V124: &[u8] = include_bytes!("../../tests/data/sample-v124.avtl");

#[test]
fn a_file_saved_by_format_version_124_opens_with_its_leaves() {
    let back = from_bytes(SAMPLE_V124).expect("the version 124 sample opens");
    same(&back);
    let doc = rich_document_v124();
    assert_eq!(painted(&back).layers.len(), painted(&doc).layers.len());
    same_versions_from_another_computer(&doc, &back);
    assert_eq!(versions_sum(&back), VERSIONS_SUM);
}

/// The sample's versions, their places and pixels as they were written (they
/// are version 122's).
const VERSIONS_SUM: u64 = 0x5e8c_1a9d_e244_6365;

#[test]
fn a_version_123_files_strokes_lie_as_they_did() {
    const SAMPLE_V123: &[u8] = include_bytes!("../../tests/data/sample-v123.avtl");
    let set = painted(&from_bytes(SAMPLE_V123).unwrap());
    let strokes = &set.layers[0].strokes;
    assert!(strokes.iter().any(|s| s.tip == Tip::Picture));
    for stroke in strokes {
        assert!(stroke.form.grow.is_none());
        assert!(stroke.dabs.iter().all(|d| d.sprout == Sprout::None));
    }
}

/// Writes the sample: `cargo test -p fileio write_the_v124 -- --ignored`.
#[test]
#[ignore = "writes the sample"]
#[allow(clippy::print_stdout)]
fn write_the_v124_sample() {
    let doc = rich_document_v124();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sample-v124.avtl");
    std::fs::write(path, to_bytes(&doc).unwrap()).unwrap();
    let back = from_bytes(&std::fs::read(path).unwrap()).unwrap();
    println!("VERSIONS_SUM: {:#018x}", versions_sum(&back));
}

/// The rich document as stored, with something wrong with its last stroke.
fn read(change: impl FnOnce(&mut v65::StrokeV65)) -> Result<Document, v1::Problem> {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v124());
    change(last(&mut stored));
    stored.into_document()
}

fn last(stored: &mut v43::ProjectV43) -> &mut v65::StrokeV65 {
    let strokes = &mut stored.paint.as_mut().unwrap().sets[0].layers[0].strokes;
    let at = strokes.len() - 1;
    &mut strokes[at]
}

#[test]
fn damaged_growth_is_refused() {
    assert!(read(|_| {}).is_ok());
    fn grow(stroke: &mut v65::StrokeV65) -> &mut v124::BrushGrow {
        let form = stroke.form.as_mut().unwrap();
        form.form.grow.as_mut().unwrap()
    }
    let bad: [fn(&mut v65::StrokeV65); 7] = [
        |s| s.sprouts[1] = 5,
        |s| s.sprouts.truncate(2),
        |s| s.sprouts = vec![1; 100_000].into(),
        |s| grow(s).side = 3,
        |s| grow(s).lean = f32::NAN,
        |s| grow(s).lean = 91.0,
        |s| grow(s).over = -0.25,
    ];
    for (i, damage) in bad.into_iter().enumerate() {
        assert!(read(damage).is_err(), "{i}");
    }
    // Nothing said of the dabs: they lie on the stroke.
    let plain = read(|s| s.sprouts = Vec::new().into()).unwrap();
    let set = painted(&plain);
    let laid = set.layers[0].strokes.last().unwrap();
    assert!(laid.dabs.iter().all(|d| d.sprout == Sprout::None));
}

/// Changed bytes in a stored stroke that grew are read or refused, never a
/// panic, and what is read can be painted again.
#[test]
fn fuzz_changed_bytes_open_or_are_refused_and_can_be_painted() {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v124());
    let tips = v122::tips_from(stored.tips.clone()).unwrap();
    let mut good = Vec::new();
    ciborium::into_writer(last(&mut stored), &mut good).unwrap();
    let mut n = 12u32;
    let mut next = move |most: usize| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as usize % most
    };
    let surface = paint::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let shape = paint::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let mut opened = 0;
    for _ in 0..3000 {
        let mut bytes = good.clone();
        for _ in 0..1 + next(3) {
            let at = next(bytes.len());
            bytes[at] = next(256) as u8;
        }
        let read: Result<v65::StrokeV65, _> =
            crate::limits::within(8 << 20, || ciborium::from_reader(bytes.as_slice()));
        let Ok(stroke) = read else { continue };
        let Ok(strokes) = v65::strokes_from(vec![stroke].into(), &tips) else {
            continue;
        };
        opened += 1;
        if opened % 10 == 0 {
            let _ = paint::resize::repaint(&strokes, 64, &shape);
        }
    }
    assert!(opened > 50, "{opened}");
}
