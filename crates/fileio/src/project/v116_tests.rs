//! Tests for version 116: where each edit's and modifier's elements were
//! (decision 0324).

use super::tests::assert_same;
use super::v115_tests::rich_document_v115;
use super::*;
use glam::Vec3;
use mesh::{Anchors, BaseBox, CubeParams, ElementKind};
use scene::{
    Command, DisplaceSettings, FaceId, Mesh, ModifierKind, ObjectId, ObjectKind, Operation,
    ScatterSettings, VertexId,
};

fn shape(doc: &Document, id: ObjectId) -> Mesh {
    (*doc.scene().evaluated(id).unwrap().mesh).clone()
}

fn cube(size: f32, segments: u32) -> scene::Primitive {
    scene::Primitive::Cube(CubeParams {
        size: Vec3::splat(size),
        segments: [segments; 3],
    })
}

fn on_faces(mesh: &Mesh, faces: &[FaceId]) -> Option<Anchors> {
    let corners: Vec<Vec<VertexId>> = faces
        .iter()
        .map(|f| mesh.face(*f).unwrap().to_vec())
        .collect();
    Anchors::record(mesh, ElementKind::Polygons, &corners)
}

/// The four polygons on the top (not walls with no height, which count as
/// facing up).
fn top(mesh: &Mesh) -> Vec<FaceId> {
    let up = |f: &FaceId| mesh.face_normal(*f).z > 0.99;
    mesh.faces().map(|(f, _)| f).filter(up).take(4).collect()
}

/// Everything version 115 stores, with a cube whose top is raised by
/// nothing (so points lie on one another), then painted, laid out, packed
/// and given a cage by hand, and two modifiers of chosen elements. The
/// version 116 sample holds exactly this.
pub(crate) fn rich_document_v116() -> Document {
    let mut doc = rich_document_v115();
    doc.execute(Command::Create(ObjectKind::Primitive(cube(5.0, 1))))
        .unwrap();
    let rock = doc.selection()[0];
    doc.execute(Command::Create(ObjectKind::Primitive(cube(100.0, 2))))
        .unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::Rename {
        id,
        name: "Version 116".into(),
    })
    .unwrap();
    let mut record = |make: &dyn Fn(&Mesh) -> Operation| {
        let operation = make(&shape(&doc, id));
        doc.execute(Command::Record { id, operation }).unwrap();
    };
    record(&|m| Operation::ExtrudePolygons {
        faces: top(m),
        distance: 0.0,
        grouping: scene::Grouping::Together,
        shape: scene::ExtrudeShape::default(),
        stretch: Vec3::ONE,
        anchors: on_faces(m, &top(m)),
    });
    // The walls, each with two pairs of points on one spot.
    record(&|m| {
        let faces: Vec<FaceId> = m.faces().map(|(f, _)| f).skip(24).collect();
        Operation::SetMaterial {
            anchors: on_faces(m, &faces),
            faces,
            slot: 0,
        }
    });
    record(&|m| Operation::PaintColours {
        corners: top(m)
            .iter()
            .flat_map(|f| {
                m.face(*f)
                    .unwrap()
                    .iter()
                    .map(|v| (*f, *v, [255, 9, 0, 255]))
            })
            .collect(),
        anchors: None,
    });
    record(&|m| Operation::SetUvs {
        corners: m
            .face(top(m)[0])
            .unwrap()
            .iter()
            .zip([0.1, 0.2, 0.3, 0.4])
            .map(|(v, x)| (top(m)[0], *v, glam::Vec2::new(x, 0.5)))
            .collect(),
        anchors: None,
    });
    record(&|m| Operation::PackUvs {
        islands: vec![(
            top(m)[1..].to_vec(),
            glam::Affine2::from_translation(glam::Vec2::new(0.25, 0.0)),
        )],
        anchors: None,
    });
    record(&|m| Operation::SetCagePush {
        points: vec![(m.face(top(m)[0]).unwrap()[0], 1.5)],
        anchors: None,
    });
    let mesh = shape(&doc, id);
    for kind in [
        ModifierKind::Displace(DisplaceSettings {
            points: mesh.face(top(&mesh)[0]).unwrap().to_vec(),
            ..Default::default()
        }),
        ModifierKind::Scatter(ScatterSettings {
            polygons: top(&mesh),
            ..ScatterSettings::of(vec![rock])
        }),
    ] {
        let ids = vec![id];
        doc.execute(Command::AddModifier { ids, kind }).unwrap();
    }
    doc
}

/// The object made for version 116.
fn own(doc: &Document) -> ObjectId {
    let named = |id: &ObjectId| doc.scene().object(*id).unwrap().name == "Version 116";
    let all = doc.scene().walk().into_iter().map(|(id, _)| id);
    all.into_iter().find(named).unwrap()
}

/// Everything kept about where the object's edits' and modifiers' elements
/// are, names and all, as text.
fn places(doc: &Document) -> Vec<String> {
    let object = doc.scene().object(own(doc)).unwrap();
    let edits = object.stack.layers().iter().flat_map(|l| &l.entries);
    let edits = edits.map(|e| format!("{:?}", e.operation.anchors()));
    let modifiers = object.modifiers.iter().map(|m| format!("{:?}", m.kind));
    edits.chain(modifiers).collect()
}

#[test]
fn places_survive_a_round_trip_names_and_all() {
    let doc = rich_document_v116();
    let bytes = to_bytes(&doc).unwrap();
    assert_eq!(bytes[4..8], FORMAT_VERSION.to_le_bytes());
    let back = from_bytes(&bytes).unwrap();
    assert_same(&doc, &back);
    let kept = places(&doc);
    assert_eq!(kept.len(), 8);
    for p in &kept {
        assert!(
            !p.contains("anchors: None") && !p.contains("names: None") && p != "None",
            "{p}"
        );
    }
    assert_eq!(places(&back), kept);
}

/// The same edits go to the same places before and after saving, once an
/// earlier one is switched off or the shape has other segments.
#[test]
fn edits_behave_the_same_after_opening() {
    let doc = rich_document_v116();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    let id = own(&doc);
    let first = doc.scene().object(id).unwrap().stack.layers()[0].entries[0].id;
    let changes = [
        Command::SetEditEnabled {
            id,
            edit: first,
            enabled: false,
        },
        Command::SetPrimitive {
            ids: vec![id],
            primitive: cube(150.0, 4),
        },
    ];
    for change in changes {
        let after = |doc: &Document| {
            let mut doc = doc.clone();
            doc.execute(change.clone()).unwrap();
            let warnings = doc.scene().evaluated(id).unwrap().warnings;
            (
                shape(&doc, id),
                warnings,
                doc.scene().exported_shape(id).unwrap(),
            )
        };
        let (a, b) = (after(&doc), after(&back));
        assert_eq!(a, b, "{change:?}");
        let painted = mesh::colours::has_colours(&a.0);
        assert!(painted, "{change:?}");
    }
}

fn model(doc: &Document) -> v43::ProjectV43 {
    v43::ProjectV43::from_document(doc)
}

#[test]
fn damaged_places_are_refused() {
    let doc = rich_document_v116();
    let good = model(&doc);
    assert!(good.clone().into_document().is_ok());
    type Harm = fn(&mut Vec<v116::EditV116>);
    fn first(list: &mut [v116::EditV116]) -> &mut v116::AnchorsV116 {
        list.iter_mut().find_map(|e| e.whole.as_mut()).unwrap()
    }
    fn more(list: &mut [v116::EditV116]) -> &mut v116::MoreV116 {
        list.iter_mut()
            .filter_map(|e| e.more.as_mut())
            .find(|m| m.corners.is_some() && m.faces.is_some())
            .unwrap()
    }
    let harms: [(&str, Harm); 14] = [
        ("twice", |l| {
            let one = l[0].clone();
            l.push(one);
        }),
        ("no such object", |l| l[0].object = 9_999),
        ("no such edit", |l| l[0].edit = 9_999),
        ("a corner past the points", |l| first(l).corners[0] = 9_999),
        ("ends that don't fit", |l| first(l).ends[0] = 1),
        ("an end past the corners", |l| {
            first(l).ends.push(u32::MAX);
        }),
        ("too few names", |l| {
            first(l).names.as_mut().unwrap().pop();
        }),
        ("a name of 0", |l| first(l).names.as_mut().unwrap()[0] = 0),
        ("a place that isn't one", |l| {
            first(l).points[0].1[1] = f32::NAN;
        }),
        ("a box that isn't one", |l| {
            first(l).bounds[0][0] = f32::INFINITY;
        }),
        ("too few polygons", |l| {
            first(l).faces.as_mut().unwrap().pop();
        }),
        ("a corner past them", |l| {
            more(l).corners.as_mut().unwrap()[0] = 9_999;
        }),
        ("more polygons than places", |l| {
            more(l).faces.as_mut().unwrap().push((1, 1));
        }),
        ("a primitive's box that isn't one", |l| {
            more(l).base = Some([[f32::NAN; 3]; 2]);
        }),
    ];
    for (what, harm) in harms {
        let mut bad = good.clone();
        harm(&mut bad.places);
        assert!(bad.into_document().is_err(), "{what}");
    }
    // Places for an edit that can't have them so.
    let mut bad = good.clone();
    let i = bad.places.iter().position(|e| e.whole.is_some()).unwrap();
    let whole = bad.places[i].whole.clone();
    let j = bad.places.iter().position(|e| e.more.is_some()).unwrap();
    bad.places[j].whole = whole;
    assert!(bad.into_document().is_err());
    let read = crate::limits::within(64, || {
        let bytes = v43::encode(&good).unwrap();
        v43::decode(&bytes)
    });
    assert!(read.is_err(), "within a small budget");
}

/// A modifier whose places are damaged goes by numbers, as before.
#[test]
fn a_modifier_with_damaged_places_still_opens() {
    let doc = rich_document_v116();
    let id = own(&doc);
    let mut bad = model(&doc);
    for m in &mut bad
        .modifiers
        .iter_mut()
        .find(|m| m.id == id.get())
        .unwrap()
        .list
        .0
    {
        if let v43::KindV43::Scatter { places, .. } = &mut m.kind {
            places.as_mut().unwrap().corners[0] = 9_999;
        }
    }
    let back = bad.into_document().unwrap();
    let ModifierKind::Scatter(s) = &back.scene().modifiers(id)[1].kind else {
        panic!("scatter")
    };
    assert!(s.anchors.is_none() && s.polygons.len() == 4);
}

#[test]
fn flipped_bytes_in_a_file_with_places_never_crash_the_reader() {
    let mut state = 116u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state >> 20
    };
    // The scene itself, unpacked, so what is flipped is read.
    let doc = {
        let full = rich_document_v116();
        let id = own(&full);
        let mut small = Document::new();
        let object = full.scene().object(id).unwrap();
        small.execute(Command::Create(object.kind.clone())).unwrap();
        let id = small.selection()[0];
        for entry in object.stack.layers().iter().flat_map(|l| &l.entries) {
            let operation = (*entry.operation).clone();
            small.execute(Command::Record { id, operation }).unwrap();
        }
        small
    };
    let full = v43::encode(&model(&doc)).unwrap();
    for _ in 0..400 {
        let mut bytes = full.clone();
        for _ in 0..(next() % 3 + 1) {
            let at = (next() as usize) % bytes.len();
            bytes[at] ^= 1 << (next() % 8);
        }
        let read = crate::limits::within_budget(|| v43::decode(&bytes));
        if let Ok(Ok(mut doc)) = read.map(v43::ProjectV43::into_document) {
            for (id, _) in doc.scene().walk() {
                let _ = doc.scene().evaluated(id);
                let primitive = cube(80.0, 3);
                let ids = vec![id];
                let _ = doc.execute(Command::SetPrimitive { ids, primitive });
                let _ = doc.scene().evaluated(id);
            }
        }
    }
}

const SAMPLE_V116: &[u8] = include_bytes!("../../tests/data/sample-v116.avtl");

#[test]
fn a_file_saved_by_format_version_116_opens_with_its_places() {
    let doc = from_bytes(SAMPLE_V116).expect("the version 116 sample opens");
    assert_same(&rich_document_v116(), &doc);
    let sized = doc.scene().object(own(&doc)).unwrap().stack.layers()[0].entries[0]
        .operation
        .anchors()
        .unwrap()
        .base;
    assert!(matches!(sized, Some(BaseBox::Sized(_))));
}

/// An older file's edits have no names of polygons and no primitive's box,
/// and those that never kept places go by number.
#[test]
fn version_115_files_open_with_the_places_they_have() {
    const SAMPLE_V115: &[u8] = include_bytes!("../../tests/data/sample-v115.avtl");
    let doc = from_bytes(SAMPLE_V115).unwrap();
    let mut anchored = 0;
    for (id, _) in doc.scene().walk() {
        let layers = doc.scene().object(id).unwrap().stack.layers().iter();
        for entry in layers.flat_map(|l| &l.entries) {
            if let Some(a) = entry.operation.anchors() {
                assert!(a.base.is_none() && a.faces.is_none());
                anchored += 1;
            }
        }
    }
    assert!(anchored > 10);
}

/// Found by the December 2026 review's random run ("a mirror is stored for
/// an object without a shape"): a curve with a live mirror couldn't be
/// saved, as the part of the file with mirrors is read before curves are
/// given back.
#[test]
fn a_curve_with_a_live_mirror_is_saved_and_opened() {
    let mut doc = Document::new();
    let shape = scene::CurveShape::Ready(mesh::curve::ready::ReadyCurve::Circle { radius: 20.0 });
    let curve = scene::CurveObject::line(shape);
    doc.execute(Command::Create(ObjectKind::Curve(curve)))
        .unwrap();
    let id = doc.selection()[0];
    let mirror = scene::LiveMirror::on_object_x();
    let set = |ids, mirror| Command::SetMirror { ids, mirror };
    doc.execute(set(vec![id], Some(mirror))).unwrap();
    let back = from_bytes(&to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(back.scene().object(id).unwrap().mirror, Some(mirror));
    // A group still can't have one: the file is damaged.
    let mut bad = Document::new();
    bad.execute(Command::Create(ObjectKind::Group)).unwrap();
    let group = bad.selection()[0];
    bad.execute(set(vec![group], Some(mirror))).unwrap();
    assert_eq!(bad.scene().object(group).unwrap().mirror, None);
    let mut model = model(&doc);
    let curves = &mut model.project.curves;
    assert_eq!(curves.len(), 1);
    curves.clear();
    let opened = model.into_document().unwrap();
    assert!(opened.check_opened().is_err());
}
