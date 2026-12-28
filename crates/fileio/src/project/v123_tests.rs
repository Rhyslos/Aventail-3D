//! Tests for version 123: version 122 with the clean shapes a stroke laid
//! (decision 0350).

use super::v120_tests::{same_versions, same_versions_from_another_computer, versions_sum};
use super::v122_tests::rich_document_v122;
use super::*;
use glam::{Mat4, Vec2, Vec3};
use paint::set::FigureRecord;
use paint::{Figure, FigureKind, Mask, StrokeRecord, TextureSet, Tip, View};
use scene::Command;
use std::sync::Arc;

fn view() -> View {
    // (Numbers told exactly, so they are the same on every computer.)
    let mut sees = [0.0; 16];
    for (i, v) in sees.iter_mut().enumerate() {
        *v = i as f32 * 0.25 - 1.5;
    }
    View {
        view_projection: Mat4::from_cols_array(&sees),
        size: Vec2::new(1024.0, 640.0),
        eye: Vec3::new(120.0, -340.5, 96.25),
        forward: Vec3::Y,
        flat: false,
    }
}

fn figures() -> Vec<FigureRecord> {
    let plank = Figure {
        kind: FigureKind::Rectangle,
        centre: Vec2::new(400.5, 300.25),
        half: Vec2::new(24.0, 180.0),
        turn: 0.5,
        corner: 0.25,
        soft: 0.125,
        copies: 7,
        step: Vec2::new(55.0, -1.5),
    };
    let corners = vec![
        Vec2::new(-1.0, 1.0),
        Vec2::new(0.0, -1.0),
        Vec2::new(1.0, 0.5),
        Vec2::new(0.25, 0.75),
    ];
    let badge = Figure {
        kind: FigureKind::Polygon(Arc::new(corners)),
        centre: Vec2::new(0.5, 0.25),
        half: Vec2::new(0.125, 0.0625),
        ..Figure::default()
    };
    let ring = Figure {
        kind: FigureKind::Ellipse,
        ..plank.clone()
    };
    vec![
        FigureRecord {
            figure: plank,
            view: Some(view()),
        },
        FigureRecord {
            figure: ring,
            view: Some(View {
                flat: true,
                ..view()
            }),
        },
        FigureRecord {
            figure: badge,
            view: None,
        },
    ]
}

fn stroke(kind: paint::BrushKind) -> Arc<StrokeRecord> {
    Arc::new(StrokeRecord {
        kind,
        color: [96, 64, 32, 255],
        hardness: 0.75,
        flow: 1.0,
        through: false,
        dabs: Vec::new(),
        fills: Vec::new(),
        figures: figures(),
        tip: Tip::Round,
        alignment: paint::Alignment::Wrap,
        laying: paint::Laying::Fine,
        grain: 0.0,
        seed: 21,
        locked: false,
        form: paint::Form::default(),
        picture: None,
        repeats: false,
    })
}

/// Everything version 122 stores, with shapes laid on a layer and on a mask.
/// The version 123 sample holds exactly this.
pub(super) fn rich_document_v123() -> Document {
    let mut doc = rich_document_v122();
    let mut set = (*painted(&doc)).clone();
    set.layers[0].strokes.push(stroke(paint::BrushKind::Paint));
    let mut masked = paint::Layer::fill("Badge", [9, 8, 7, 255]);
    let mut mask = Mask::new(set.size, false).unwrap();
    mask.strokes.push(stroke(paint::BrushKind::Erase));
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
    assert_eq!(**laid, *stroke(paint::BrushKind::Paint));
    let mask = set.layers.last().unwrap().mask.as_ref().unwrap();
    assert_eq!(*mask.strokes[0], *stroke(paint::BrushKind::Erase));
}

#[test]
fn laid_shapes_survive_a_round_trip() {
    let doc = rich_document_v123();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(painted(&back), painted(&doc));
    same(&back);
    same_versions(&doc, &back);
    let again = from_bytes(&to_bytes(&back).unwrap()).unwrap();
    assert_eq!(painted(&again), painted(&doc));
}

const SAMPLE_V123: &[u8] = include_bytes!("../../tests/data/sample-v123.avtl");

#[test]
fn a_file_saved_by_format_version_123_opens_with_its_shapes() {
    let back = from_bytes(SAMPLE_V123).expect("the version 123 sample opens");
    same(&back);
    let doc = rich_document_v123();
    assert_eq!(painted(&back).layers.len(), painted(&doc).layers.len());
    same_versions_from_another_computer(&doc, &back);
    assert_eq!(versions_sum(&back), VERSIONS_SUM);
}

/// The sample's versions, their places and pixels as they were written (they
/// are version 122's).
const VERSIONS_SUM: u64 = 0x5e8c_1a9d_e244_6365;

#[test]
fn a_version_122_files_strokes_laid_no_shapes() {
    const SAMPLE_V122: &[u8] = include_bytes!("../../tests/data/sample-v122.avtl");
    let set = painted(&from_bytes(SAMPLE_V122).unwrap());
    assert!(!set.layers[0].strokes.is_empty());
    assert!(set.layers[0].strokes.iter().all(|s| s.figures.is_empty()));
}

/// Writes the sample: `cargo test -p fileio write_the_v123 -- --ignored`.
#[test]
#[ignore = "writes the sample"]
#[allow(clippy::print_stdout)]
fn write_the_v123_sample() {
    let doc = rich_document_v123();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sample-v123.avtl");
    std::fs::write(path, to_bytes(&doc).unwrap()).unwrap();
    let back = from_bytes(&std::fs::read(path).unwrap()).unwrap();
    println!("VERSIONS_SUM: {:#018x}", versions_sum(&back));
}

/// The rich document as stored, with something wrong with its shapes.
fn read(change: impl FnOnce(&mut v65::StrokeV65)) -> Result<Document, v1::Problem> {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v123());
    change(last(&mut stored));
    stored.into_document()
}

fn last(stored: &mut v43::ProjectV43) -> &mut v65::StrokeV65 {
    let strokes = &mut stored.paint.as_mut().unwrap().sets[0].layers[0].strokes;
    let at = strokes.len() - 1;
    &mut strokes[at]
}

#[test]
fn damaged_shapes_are_refused() {
    assert!(read(|_| {}).is_ok());
    let bad: [fn(&mut v123::FigureV123); 12] = [
        |f| f.kind = 3,
        |f| f.kind = 2,
        |f| f.centre[0] = f32::NAN,
        |f| f.half[1] = -4.0,
        |f| f.half[0] = 1e30,
        |f| f.turn = f32::INFINITY,
        |f| f.corner = 1.5,
        |f| f.soft = -0.5,
        |f| f.copies = 0,
        |f| f.copies = u32::MAX,
        |f| f.view.as_mut().unwrap().forward = [0.0; 3],
        |f| f.view.as_mut().unwrap().size = [1e9, 1e9],
    ];
    for (i, damage) in bad.into_iter().enumerate() {
        assert!(read(|s| damage(&mut s.figures[0])).is_err(), "{i}");
    }
    let bad: [fn(&mut v123::FigureV123); 3] = [
        |f| f.corners.truncate(2),
        |f| f.corners[0] = [7.0, 0.0],
        |f| f.corners = vec![[0.0; 2]; 100_000].into(),
    ];
    for damage in bad {
        assert!(read(|s| damage(&mut s.figures[2])).is_err());
    }
}

/// Changed bytes in a stored stroke with shapes are read or refused, never a
/// panic, and what is read can be laid again.
#[test]
fn fuzz_changed_bytes_open_or_are_refused_and_can_be_laid() {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v123());
    let mut good = Vec::new();
    ciborium::into_writer(last(&mut stored), &mut good).unwrap();
    let mut n = 9u32;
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
        let Ok(strokes) = v65::strokes_from(vec![stroke].into(), &v122::Tips::default()) else {
            continue;
        };
        opened += 1;
        if opened % 10 == 0 {
            let _ = paint::resize::repaint(&strokes, 64, &shape);
        }
    }
    assert!(opened > 50, "{opened}");
}
