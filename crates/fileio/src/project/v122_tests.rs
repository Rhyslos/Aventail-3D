//! Tests for version 122: version 121 with how a stroke's dabs were shaped,
//! lay and varied, and the pictures its tip was (decision 0349).

use super::v120_tests::{same_versions, same_versions_from_another_computer, versions_sum};
use super::v121_tests::rich_document_v121;
use super::*;
use paint::{DabRecord, Form, Grain, Laying, Mask, StrokeRecord, TextureSet, Tip, Turns, Vary};
use scene::versions::{next_id, painting};
use scene::{Command, UvVersion};
use sculpt::Alpha;
use sculpt::alpha::{Made, made};
use std::sync::Arc;

/// A form that says something in every place.
fn form() -> Form {
    Form {
        roundness: 0.375,
        angle: -32.5,
        turns: Turns::Pen,
        vary: Vary::from_array([0.5, 0.25, 1.75, 0.125, 0.0625, 0.75, 1.0]),
        grain: Grain {
            coarse: 2.5,
            much: 0.875,
        },
        grow: None,
    }
}

/// A picture of the person's own.
fn own() -> Arc<Alpha> {
    let values = (0..35 * 20).map(|i| (i * 7 % 256) as u8).collect();
    Arc::new(Alpha::new(35, 20, values, "Møss").unwrap())
}

fn stroke(tip: Tip, form: Form, picture: Option<Arc<Alpha>>) -> Arc<StrokeRecord> {
    let dab = |x: f32| DabRecord {
        at: glam::Vec3::new(x, -50.0, 60.0),
        toward: glam::Vec3::NEG_Y,
        radius: 4.0,
        strength: 0.75,
        way: glam::Vec3::X,
        mirrored: false,
        lean: glam::Vec2::new(0.125, 0.5),
        sprout: paint::Sprout::None,
    };
    Arc::new(StrokeRecord {
        kind: paint::BrushKind::Paint,
        color: [120, 150, 70, 255],
        hardness: 1.0,
        flow: 0.75,
        through: false,
        dabs: vec![dab(-10.0), dab(-4.0)],
        fills: Vec::new(),
        figures: Vec::new(),
        tip,
        alignment: paint::Alignment::Wrap,
        laying: Laying::Fine,
        grain: 0.5,
        seed: 11,
        locked: false,
        form,
        picture,
        repeats: false,
    })
}

/// Everything version 121 stores, with formed strokes on a layer, on a mask
/// in a group and in a version of the unwrap: pictures made in code, one of
/// the person's own on several strokes, and a flat brush. The version 122
/// sample holds exactly this.
pub(super) fn rich_document_v122() -> Document {
    let mut doc = rich_document_v121();
    let mut set = (*painted(&doc)).clone();
    let own = own();
    let leaf = stroke(Tip::Picture, form(), Some(made(Made::Leaf)));
    let mine = |seed: u32| {
        let mut one = (*stroke(Tip::Picture, Form::default(), Some(Arc::clone(&own)))).clone();
        one.seed = seed;
        // (Kept only for brushes that mind it.)
        for dab in &mut one.dabs {
            dab.lean = glam::Vec2::ZERO;
        }
        Arc::new(one)
    };
    let flat = stroke(Tip::Square, form(), None);
    set.layers[0]
        .strokes
        .extend([leaf, mine(12), mine(13), flat]);
    let mut masked = paint::Layer::fill("Masked", [1, 2, 3, 255]);
    let mut mask = Mask::new(set.size, false).unwrap();
    mask.strokes.push(mine(14));
    masked.mask = Some(mask);
    set.layers.push(paint::Layer::group("Formed", vec![masked]));
    let put = |doc: &mut Document, set: TextureSet| {
        doc.execute(Command::SetTextureSet {
            material: "Default".into(),
            set: Some(set),
        })
        .unwrap();
    };
    // A version keeps strokes the layers no longer have.
    let mut before = set.clone();
    let rivet = stroke(Tip::Picture, form(), Some(made(Made::Rivet)));
    before.layers[0].strokes.push(rivet);
    let mut list = doc.scene().versions().to_vec();
    let ids: Vec<scene::ObjectId> = doc.scene().walk().into_iter().map(|(id, _)| id).collect();
    let mut version = UvVersion::of(doc.scene(), &ids, "With rivets").unwrap();
    version.id = next_id(&list);
    version.when = Some(1_766_900_120);
    version.paint = vec![painting("Default", &Arc::new(before))];
    list.push(version);
    doc.execute(Command::SetVersions(list)).unwrap();
    put(&mut doc, set);
    doc
}

fn painted(doc: &Document) -> Arc<TextureSet> {
    Arc::clone(doc.scene().paint().set("Default").unwrap())
}

fn same(doc: &Document, back: &Document) {
    assert_eq!(painted(back), painted(doc));
    let set = painted(back);
    let last = &set.layers[0].strokes[set.layers[0].strokes.len() - 4..];
    assert_eq!(last[0].form, form());
    assert_eq!(last[0].picture.as_ref().unwrap().made(), Some(Made::Leaf));
    assert_eq!(last[1].picture.as_ref().unwrap().name(), "Møss");
    // One picture for all the strokes painted with it, on masks too.
    let mask = set.layers.last().unwrap().children().unwrap()[0]
        .mask
        .as_ref()
        .unwrap();
    for other in [&last[2], &mask.strokes[0]] {
        let (a, b) = (last[1].picture.as_ref(), other.picture.as_ref());
        assert!(Arc::ptr_eq(a.unwrap(), b.unwrap()));
    }
    assert_eq!((last[3].tip, last[3].form), (Tip::Square, form()));
    assert_eq!(last[3].dabs[0].way, glam::Vec3::X);
    assert_eq!(last[3].dabs[0].lean, glam::Vec2::new(0.125, 0.5));
    let version = back.scene().versions().last().unwrap().paint[0].clone();
    let kept = version.paint.whole().unwrap();
    let rivet = kept.layers[0].strokes.last().unwrap();
    assert_eq!(rivet.picture.as_ref().unwrap().made(), Some(Made::Rivet));
}

#[test]
fn formed_strokes_and_their_pictures_survive_a_round_trip() {
    let doc = rich_document_v122();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    same(&doc, &back);
    same_versions(&doc, &back);
    let again = from_bytes(&to_bytes(&back).unwrap()).unwrap();
    same(&doc, &again);
}

const SAMPLE_V122: &[u8] = include_bytes!("../../tests/data/sample-v122.avtl");

#[test]
fn a_file_saved_by_format_version_122_opens_with_its_strokes() {
    let back = from_bytes(SAMPLE_V122).expect("the version 122 sample opens");
    let doc = rich_document_v122();
    // (A picture made in code is kept as it was painted with: a hair off on
    // another computer. Its name, size and place are the same.)
    let (now, was) = (painted(&back), painted(&doc));
    assert_eq!(now.layers.len(), was.layers.len());
    for (a, b) in now.layers[0].strokes.iter().zip(&was.layers[0].strokes) {
        assert_eq!((a.form, a.tip, &a.dabs), (b.form, b.tip, &b.dabs));
        let look = |s: &StrokeRecord| {
            let picture = s.picture.as_ref()?;
            Some((
                picture.name().to_string(),
                picture.width(),
                picture.height(),
            ))
        };
        assert_eq!(look(a), look(b));
    }
    let mine = now.layers[0].strokes.iter().rev().nth(1).unwrap();
    assert_eq!(mine.picture.as_deref(), Some(&*own()));
    same_versions_from_another_computer(&doc, &back);
    assert_eq!(versions_sum(&back), VERSIONS_SUM);
}

/// The sample's versions, their places and pixels as they were written.
const VERSIONS_SUM: u64 = 0x5e8c_1a9d_e244_6365;

#[test]
fn a_version_121_files_strokes_are_plain() {
    const SAMPLE_V121: &[u8] = include_bytes!("../../tests/data/sample-v121.avtl");
    let set = painted(&from_bytes(SAMPLE_V121).unwrap());
    assert!(!set.layers[0].strokes.is_empty());
    for stroke in &set.layers[0].strokes {
        assert_eq!(stroke.form, Form::default());
        assert!(stroke.picture.is_none());
    }
}

/// The rich document as stored, with something wrong with it.
fn read(change: impl FnOnce(&mut v43::ProjectV43)) -> Result<Document, v1::Problem> {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v122());
    change(&mut stored);
    stored.into_document()
}

/// The last picture stroke on the first layer, as stored.
fn last(stored: &mut v43::ProjectV43) -> &mut v65::StrokeV65 {
    let strokes = &mut stored.paint.as_mut().unwrap().sets[0].layers[0].strokes;
    let at = strokes.len() - 2;
    &mut strokes[at]
}

#[test]
fn damaged_forms_and_pictures_are_refused() {
    assert!(read(|_| {}).is_ok());

    // Numbers out of range, a way no version knows, a missing picture.
    let bad: [fn(&mut v122::StrokeFormV122); 7] = [
        |f| f.form.roundness = 0.0,
        |f| f.form.angle = f32::NAN,
        |f| f.form.turns = 3,
        |f| f.form.vary[2] = 2.5,
        |f| f.form.vary[6] = -0.1,
        |f| f.form.grain[0] = 40.0,
        |f| f.picture = Some(1),
    ];
    for damage in bad {
        let done = read(|p| damage(last(p).form.as_mut().unwrap()));
        assert!(done.is_err());
    }
    // A picture on a brush whose tip is none.
    assert!(read(|p| last(p).tip = Tip::Round.index()).is_err());

    // Pictures of a wrong or impossible size, or that don't unpack.
    let bad: [fn(&mut v122::TipV122); 6] = [
        |t| t.width += 1,
        |t| t.height = 0,
        |t| (t.width, t.height) = (100_000, 100_000),
        |t| (t.width, t.height) = (1025, 1),
        |t| t.packed.0.truncate(3),
        |t| t.packed.0 = zstd::bulk::compress(&vec![0; 256 * 256], 3).unwrap(),
    ];
    for damage in bad {
        assert!(read(|p| damage(&mut p.tips[0])).is_err());
    }
    // One that unpacks to far more than it says ends at what it says.
    let bomb = zstd::bulk::compress(&vec![7; 64 << 20], 3).unwrap();
    assert!(bomb.len() < 100_000);
    assert!(read(move |p| p.tips[0].packed.0 = bomb).is_err());
}

/// Changed bytes in the stored strokes and pictures are read or refused,
/// never a panic.
#[test]
fn fuzz_changed_bytes_open_or_are_refused() {
    let mut stored = v43::ProjectV43::from_document(&rich_document_v122());
    let stroke = last(&mut stored).clone();
    let tips = stored.tips.clone();
    let mut good = Vec::new();
    ciborium::into_writer(&(stroke, tips), &mut good).unwrap();
    let mut n = 5u32;
    let mut next = move |most: usize| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 8) as usize % most
    };
    let mut opened = 0;
    for _ in 0..3000 {
        let mut bytes = good.clone();
        for _ in 0..1 + next(3) {
            // (Mostly the start, where the settings are.)
            let most = if next(2) == 0 { 700 } else { bytes.len() };
            let at = next(most.min(bytes.len()));
            bytes[at] = next(256) as u8;
        }
        type Stored = (v65::StrokeV65, crate::limits::Bounded<v122::TipV122>);
        let read: Result<Stored, _> =
            crate::limits::within(8 << 20, || ciborium::from_reader(bytes.as_slice()));
        let Ok((stroke, tips)) = read else { continue };
        let Ok(tips) = crate::limits::within(8 << 20, || v122::tips_from(tips)) else {
            continue;
        };
        opened += usize::from(v65::strokes_from(vec![stroke].into(), &tips).is_ok());
    }
    assert!(opened > 50, "{opened}");
}
