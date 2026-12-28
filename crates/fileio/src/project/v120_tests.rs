//! Tests for version 120: version 119 with Unwrap History (decision 0346):
//! versions of the unwrap, with the shape and the painting as they were.

use super::tests::snapshot;
use super::v119_tests::rich_document_v119;
use super::*;
use paint::{ChannelPart, Image, Layer, Mask, TextureSet};
use scene::versions::{next_id, painting};
use scene::{Command, KeptUnwrap, Operation, UvVersion};
use std::sync::Arc;

/// Paint unlike any other: `seed` says whose.
fn image(size: u32, seed: u32) -> Image {
    let mut out = Image::new(size).unwrap();
    for i in 0..size * size {
        if (i / 512 + seed).is_multiple_of(3) {
            let n = (i ^ seed.wrapping_mul(7919)).wrapping_mul(2_654_435_761) >> 24;
            out.set_pixel(
                i % size,
                i / size,
                [n as u8, seed as u8, (i % 251) as u8, 180],
            );
        }
    }
    out
}

/// Everything version 119 stores, and two versions more: one made by
/// itself of every object with UVs and the whole painting, with a layer in
/// a group, a mask, channels and strokes that only it still has; and one
/// kept by hand a change later. The version 120 sample holds exactly this.
pub(super) fn rich_document_v120() -> Document {
    let mut doc = rich_document_v119();
    let old: Vec<UvVersion> = doc.scene().versions().to_vec();
    let mut list = old;
    let ids: Vec<scene::ObjectId> = doc.scene().walk().into_iter().map(|(id, _)| id).collect();
    if list.is_empty() {
        let one = ids
            .iter()
            .copied()
            .find(|id| UvVersion::of(doc.scene(), &[*id], "x").is_some());
        list.push(snapshot(&doc, 1, &[one.unwrap()], "Cube only"));
    }
    let set = painted(&doc);
    let size = set.size;
    let mut then = (*set).clone();
    let mut inside = Layer::paint("Inside", image(size, 5));
    inside.strokes = vec![Arc::clone(&then.layers[0].strokes[0])];
    let mut gone = (*then.layers[0].strokes[0]).clone();
    gone.color = [7, 7, 7, 255];
    let mut top = Layer::paint("Gone since", image(size, 6));
    top.strokes = vec![Arc::new(gone), Arc::clone(&then.layers[0].strokes[1])];
    top.channels.roughness = Some(ChannelPart::Paint(image(size, 7)));
    top.mask = Some(Mask {
        image: image(size, 8),
        white: true,
        inverted: false,
        strokes: top.strokes.clone(),
        smart: None,
        touch: None,
    });
    let mut group = Layer::group("Group", vec![Layer::fill("Fill", [1, 2, 3, 255]), inside]);
    group.mask = top.mask.clone();
    then.layers.push(group);
    then.layers.push(top);
    assert!(then.is_valid());
    let mut version = UvVersion::of(doc.scene(), &ids, "Before Pack").unwrap();
    version.id = next_id(&list);
    version.by_hand = false;
    version.when = Some(1_766_800_000);
    version.objects[0].painted = version.objects.get(1).and_then(|o| match &o.unwrap {
        KeptUnwrap::Shape(shape) => Some(Arc::clone(shape)),
        KeptUnwrap::Layout(_) => None,
    });
    version.paint = vec![painting("Default", &Arc::new(then))];
    list.push(version);
    // A change of the unwrap later, the painting as it is now.
    let id = list[1].objects[0].id;
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let faces: Vec<scene::FaceId> = mesh.faces().map(|(f, _)| f).collect();
    doc.execute(Command::Record {
        id,
        operation: Operation::PackUvs {
            islands: vec![(faces, glam::Affine2::from_scale(glam::Vec2::splat(0.5)))],
            anchors: None,
        },
    })
    .unwrap();
    let mut later = UvVersion::of(doc.scene(), &ids, "Mine").unwrap();
    later.id = next_id(&list);
    later.when = Some(1_766_800_060);
    later.paint = vec![painting("Default", &painted(&doc))];
    list.push(later);
    doc.execute(Command::SetVersions(list)).unwrap();
    doc
}

fn painted(doc: &Document) -> Arc<TextureSet> {
    Arc::clone(doc.scene().paint().set("Default").unwrap())
}

/// Checks `back` has the versions of `doc`, down to every texel.
pub(super) fn same_versions(doc: &Document, back: &Document) {
    let (a, b) = (doc.scene().versions(), back.scene().versions());
    assert_eq!(a, b);
    same_paintings(a, b);
}

fn same_paintings(a: &[UvVersion], b: &[UvVersion]) {
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.paint.len(), b.paint.len(), "{}", a.name);
        for (x, y) in a.paint.iter().zip(&b.paint) {
            assert_eq!(x.paint.whole().unwrap(), y.paint.whole().unwrap());
        }
    }
}

/// Checks the versions of a sample, whose shapes were worked out on the
/// computer that wrote it, against `doc`, worked out on this one:
/// everything but where the shapes' points and UVs lie, and the pixels. The
/// last bits of a sine can differ from one computer to the next, and a
/// whole unwrap with them; [`versions_sum`] is for those.
pub(super) fn same_versions_from_another_computer(doc: &Document, back: &Document) {
    let (a, b) = (doc.scene().versions(), back.scene().versions());
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        // A file's paintings come back packed, those of now aren't yet.
        let text = |v: &UvVersion| format!("{v:?}").replace("packed: false", "packed: true");
        assert_alike(&text(a), &text(b));
        for (x, y) in a.objects.iter().zip(&b.objects) {
            assert_eq!(x.shapes().count(), y.shapes().count(), "{}", a.name);
        }
        assert_eq!(a.paint.len(), b.paint.len(), "{}", a.name);
        for (x, y) in a.paint.iter().zip(&b.paint) {
            let packed = |p: &paint::KeptPaint| paint::kept::Packed::of(&p.whole().unwrap());
            let (x, y) = (packed(&x.paint), packed(&y.paint));
            assert_eq!(x.images.len(), y.images.len(), "{}", a.name);
            assert_alike(&format!("{:?}", x.bare), &format!("{:?}", y.bare));
        }
    }
}

/// One number for all the shapes and pictures of `doc`'s versions, down to
/// the last bit of every point, UV and pixel: a file read right gives the
/// same on every computer.
pub(super) fn versions_sum(doc: &Document) -> u64 {
    let mut sum = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |n: u32| {
        for byte in n.to_le_bytes() {
            sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let versions = doc.scene().versions();
    for shape in versions
        .iter()
        .flat_map(|v| &v.objects)
        .flat_map(|o| o.shapes())
    {
        let mesh = shape.mesh().unwrap();
        for (id, at) in mesh.vertices() {
            add(id.get());
            at.to_array().iter().for_each(|x| add(x.to_bits()));
        }
        let layout = scene::UvLayout::of(&mesh).unwrap();
        for ((id, corners), (_, uvs)) in mesh.faces().zip(&layout.faces) {
            add(id.get());
            corners.iter().for_each(|v| add(v.get()));
            uvs.iter().for_each(|uv| {
                add(uv.x.to_bits());
                add(uv.y.to_bits());
            });
        }
        for edge in &layout.seams {
            let (a, b) = edge.ends();
            add(a.get());
            add(b.get());
        }
    }
    for paint in versions.iter().flat_map(|v| &v.paint) {
        let packed = paint::kept::Packed::of(&paint.paint.whole().unwrap());
        for (at, tile) in packed.images.iter().flatten() {
            add(*at);
            // Unpacked, so another way of packing gives the same number.
            let pixels = zstd::bulk::decompress(tile, 1 << 20).unwrap_or_else(|_| tile.to_vec());
            for pixel in pixels.as_chunks::<4>().0 {
                add(u32::from_le_bytes(*pixel));
            }
        }
    }
    sum
}

/// Checks two texts are the same but for the last digits of their numbers.
fn assert_alike(a: &str, b: &str) {
    let parts = |text: &str| -> Vec<String> {
        let part = |c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
        text.split_inclusive(part).map(str::to_string).collect()
    };
    let (a, b) = (parts(a), parts(b));
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        let number = |t: &str| {
            let end = t.trim_end_matches([',', ')', ']', ' ', '}']);
            end.contains('.').then(|| end.parse::<f64>().ok()).flatten()
        };
        let near = number(x)
            .zip(number(y))
            .is_some_and(|(x, y)| (x - y).abs() <= 1e-5 * x.abs().max(1.0));
        assert!(near || x == y, "{x} is not {y}");
    }
}

#[test]
fn texts_that_differ_in_the_last_digit_are_alike() {
    assert_alike("Vec2(0.5136894, 1.0) id: 3", "Vec2(0.5136896, 1.0) id: 3");
    for other in ["Vec2(0.5146894, 1.0) id: 3", "Vec2(0.5136894, 1.0) id: 4"] {
        let differs = std::panic::catch_unwind(|| {
            assert_alike("Vec2(0.5136894, 1.0) id: 3", other);
        });
        assert!(differs.is_err(), "{other}");
    }
}

#[test]
fn versions_survive_a_round_trip() {
    let doc = rich_document_v120();
    assert!(doc.scene().versions().len() >= 3);
    let bytes = to_bytes(&doc).unwrap();
    let back = from_bytes(&bytes).unwrap();
    same_versions(&doc, &back);
    assert_eq!(painted(&back), painted(&doc), "the paint of now too");
    // Opened, the paintings stay packed; and it saves again.
    let packed = |doc: &Document| doc.scene().versions().iter().all(UvVersion::is_put_away);
    assert!(packed(&back));
    same_versions(&doc, &from_bytes(&to_bytes(&back).unwrap()).unwrap());
    // Shapes and strokes that are the same are shared again.
    let forms = |v: &UvVersion| -> Vec<_> {
        v.objects
            .iter()
            .flat_map(scene::KeptObject::shapes)
            .map(|s| Arc::clone(&s.if_flat().unwrap().form))
            .collect()
    };
    let list = back.scene().versions();
    let (a, b) = (forms(&list[list.len() - 2]), forms(&list[list.len() - 1]));
    assert!(b.iter().all(|f| a.iter().any(|g| Arc::ptr_eq(f, g))));
    let last = list.last().unwrap().paint[0].paint.whole().unwrap();
    assert!(Arc::ptr_eq(
        &last.layers[0].strokes[0],
        &painted(&back).layers[0].strokes[0]
    ));
}

#[test]
fn a_version_of_what_is_there_costs_next_to_nothing() {
    let mut doc = rich_document_v119();
    doc.execute(Command::SetVersions(Vec::new())).unwrap();
    let mut set = (*painted(&doc)).clone();
    set.layers.push(Layer::paint("Noise", image(set.size, 3)));
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    let without = to_bytes(&doc).unwrap().len();
    let ids: Vec<scene::ObjectId> = doc.scene().walk().into_iter().map(|(id, _)| id).collect();
    let list: Vec<UvVersion> = (1..=10)
        .map(|id| {
            let mut v = UvVersion::of(doc.scene(), &ids, "Same").unwrap();
            v.id = id;
            v.paint = vec![painting("Default", &painted(&doc))];
            v
        })
        .collect();
    let shapes = {
        let mut one = doc.clone();
        let mut bare = list[0].clone();
        bare.paint.clear();
        one.execute(Command::SetVersions(vec![bare])).unwrap();
        to_bytes(&one).unwrap().len() - without
    };
    doc.execute(Command::SetVersions(list)).unwrap();
    let with = to_bytes(&doc).unwrap().len();
    assert!(
        with - without < shapes * 3 + 30_000,
        "{} more, {shapes} for the shapes",
        with - without
    );
}

const SAMPLE_V120: &[u8] = include_bytes!("../../tests/data/sample-v120.avtl");

#[test]
fn a_file_saved_by_format_version_120_opens_with_its_versions() {
    let doc = from_bytes(SAMPLE_V120).expect("the version 120 sample opens");
    same_versions_from_another_computer(&rich_document_v120(), &doc);
    // As the computer that wrote it had them.
    assert_eq!(versions_sum(&doc), 0x59d2_7f55_6c08_fad5);
}

#[test]
fn a_version_119_file_opens_with_its_snapshots_as_versions() {
    const SAMPLE_V119: &[u8] = include_bytes!("../../tests/data/sample-v119.avtl");
    let doc = from_bytes(SAMPLE_V119).unwrap();
    for version in doc.scene().versions() {
        assert!(version.by_hand && version.when.is_none());
        assert!(version.paint.is_empty() && !version.objects.is_empty());
    }
}

/// The current model of `doc` with its history changed, read.
fn changed(
    doc: &Document,
    change: impl FnOnce(&mut v120::HistoryV120),
) -> Result<Document, v1::Problem> {
    let (mut history, kept) = v120::history_of(doc, 3).unwrap();
    change(&mut history);
    let mut bare = doc.clone();
    bare.execute(Command::SetVersions(Vec::new())).unwrap();
    v120::with_history(bare, Some(history), 3, &kept, &v122::Tips::default())
}

#[test]
fn a_damaged_history_is_refused_in_plain_words() {
    use super::v64::TilePixels;
    let doc = rich_document_v120();
    let back = changed(&doc, |_| {}).unwrap();
    same_versions(&doc, &back);
    let n = std::cell::Cell::new(0);
    let refused = |change: &dyn Fn(&mut v120::HistoryV120)| {
        let mut changed_it = String::new();
        let read = changed(&doc, |h| {
            let before = h.clone();
            change(h);
            changed_it = format!("something else than before: {}", before != *h);
        });
        n.set(n.get() + 1);
        assert!(read.is_err(), "damage {}, {changed_it}", n.get());
    };
    refused(&|h| h.shapes[0].form = 99_999);
    refused(&|h| {
        h.shapes[0].uvs.0.pop();
    });
    refused(&|h| h.shapes[0].uvs.0.truncate(8));
    refused(&|h| h.shapes[0].uvs.0[..4].copy_from_slice(&f32::NAN.to_le_bytes()));
    refused(&|h| h.shapes[0].seams.0 = vec![0; 4]);
    refused(&|h| {
        h.forms[0].points.0.pop();
    });
    // A point far away in the numbers, asking for gigabytes.
    refused(&|h| {
        let n = h.forms[0].point_ids.0.len();
        h.forms[0].point_ids.0[n - 4..].copy_from_slice(&3_000_000_000u32.to_le_bytes());
    });
    refused(&|h| h.versions[0].name = "\n".into());
    refused(&|h| h.versions[1].id = h.versions[0].id);
    refused(&|h| h.versions.last_mut().unwrap().objects[0].shape = None);
    refused(&|h| h.versions.last_mut().unwrap().objects[0].shape = Some(99_999));
    refused(&|h| h.versions.last_mut().unwrap().objects[0].painted = Some(99_999));
    refused(&|h| h.versions.last_mut().unwrap().paint[0].1 = 99_999);
    refused(&|h| h.paintings[0].size = 7);
    refused(&|h| h.paintings[0].strokes.truncate(1));
    refused(&|h| h.paintings[0].strokes[0] = vec![99_999].into());
    refused(&|h| h.paintings[0].layers.last_mut().unwrap().tiles[0].index = 99_999);
    refused(&|h| {
        h.paintings[0].layers.last_mut().unwrap().tiles[0].pixels = TilePixels::Stored(2);
    });
    refused(&|h| {
        h.paintings[0].layers.last_mut().unwrap().tiles[0].pixels = TilePixels::Stored(99_999);
    });
}

#[test]
fn flipped_bytes_in_a_history_never_crash_the_reader() {
    let mut doc = rich_document_v120();
    // Small enough to go through many times.
    let mut list = doc.scene().versions().to_vec();
    list.truncate(2);
    doc.execute(Command::SetVersions(list)).unwrap();
    let (history, kept) = v120::history_of(&doc, 0).unwrap();
    let mut good = Vec::new();
    ciborium::into_writer(&history, &mut good).unwrap();
    let mut bare = doc.clone();
    bare.execute(Command::SetVersions(Vec::new())).unwrap();
    let mut state = 120u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 20) as usize
    };
    for round in 0..100 {
        let mut bytes = good.clone();
        for _ in 0..next() % 4 + 1 {
            let at = next() % bytes.len();
            bytes[at] = next() as u8;
        }
        if round % 5 == 0 {
            bytes.truncate(next() % bytes.len());
        }
        let read = crate::limits::within_budget(|| {
            ciborium::from_reader::<v120::HistoryV120, _>(bytes.as_slice())
        });
        let Ok(history) = read else {
            continue;
        };
        let mut kept = kept.clone();
        if let Some(tile) = kept.first_mut() {
            *tile = Arc::new(vec![next() as u8; next() % 200 + 1]);
        }
        let Ok(doc) = v120::with_history(
            bare.clone(),
            Some(history),
            0,
            &kept,
            &v122::Tips::default(),
        ) else {
            continue;
        };
        // What opened can be looked at, whatever is in it.
        for version in doc.scene().versions() {
            let _ = version.fit(doc.scene());
            for object in &version.objects {
                let _ = object.mesh(doc.scene());
                let _ = object.painted_mesh(doc.scene());
            }
            for painting in &version.paint {
                let _ = painting.paint.whole();
            }
        }
    }
}
