//! Unwrap History (decision 0346): keeping a version is one step to undo,
//! going back to one is recorded edits on its objects, modelling done since
//! is kept, and what is made by itself makes room.

use super::*;
use crate::{Command, Document, FaceId, Grouping, Material, PrimitiveKind};
use glam::{Affine2, Vec2, Vec3};
use paint::{Image, Layer};

fn with_a_cube() -> (Document, ObjectId) {
    let mut doc = Document::new();
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let id = doc.selection()[0];
    (doc, id)
}

fn layout_of(doc: &Document, id: ObjectId) -> UvLayout {
    UvLayout::of(&doc.scene().evaluated(id).unwrap().mesh).unwrap()
}

/// Moves every UV of `id`, as a hand edit.
fn move_uvs(doc: &mut Document, id: ObjectId) {
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let faces = mesh.faces().map(|(f, _)| f).collect();
    doc.execute(Command::Record {
        id,
        operation: Operation::TransformUvs {
            faces,
            points: Vec::new(),
            transform: Affine2::from_scale_angle_translation(Vec2::splat(0.5), 0.3, Vec2::X),
            anchors: None,
        },
    })
    .unwrap();
}

/// Keeps a version of `ids`, by hand.
fn keep(doc: &mut Document, ids: &[ObjectId], name: &str) {
    let mut version = UvVersion::of(doc.scene(), ids, name).unwrap();
    let mut list = doc.scene().versions().to_vec();
    version.id = next_id(&list);
    list.push(version);
    doc.execute(Command::SetVersions(list)).unwrap();
}

/// Goes back to version `index`, its unwrap alone.
fn go_back(doc: &mut Document, index: usize) -> Fit {
    let version = doc.scene().versions()[index].clone();
    let mut all = Fit::default();
    for object in &version.objects {
        let (operations, fit) = version.restore(doc.scene(), object.id);
        all = fit;
        for operation in operations {
            let id = object.id;
            doc.execute_labelled(Command::Record { id, operation }, "Go back", Some(77))
                .unwrap();
        }
    }
    all
}

fn layout_in(version: &UvVersion, scene: &Scene, id: ObjectId) -> UvLayout {
    let mesh = version.object(id).unwrap().mesh(scene).unwrap();
    UvLayout::of(&mesh).unwrap()
}

#[test]
fn going_back_puts_the_layout_back_as_one_step() {
    let (mut doc, id) = with_a_cube();
    let saved = layout_of(&doc, id);
    keep(&mut doc, &[id], "First");
    let steps = doc.undo_steps();
    go_back(&mut doc, 0);
    assert_eq!(doc.undo_steps(), steps, "it lies so already: nothing to do");
    move_uvs(&mut doc, id);
    let moved = layout_of(&doc, id);
    assert_ne!(moved, saved);
    let steps = doc.undo_steps();
    let fit = go_back(&mut doc, 0);
    assert_eq!((fit.known, fit.gone, fit.new), (6, 0, 0));
    assert_eq!(doc.undo_steps(), steps + 1);
    assert_eq!(layout_of(&doc, id), saved);
    doc.undo();
    assert_eq!(layout_of(&doc, id), moved);
    doc.redo();
    assert_eq!(layout_of(&doc, id), saved);
    // The version is still there, unchanged, put away or not.
    let version = doc.scene().versions()[0].clone();
    assert_eq!(layout_in(&version, doc.scene(), id), saved);
    version.put_away(&[]);
    assert!(version.is_put_away());
    assert_eq!(layout_in(&version, doc.scene(), id), saved);
    assert_eq!(doc.scene().versions()[0], version);
}

#[test]
fn keeping_and_deleting_are_steps_to_undo() {
    let (mut doc, id) = with_a_cube();
    keep(&mut doc, &[id], "A");
    keep(&mut doc, &[id], "B");
    let ids: Vec<u64> = doc.scene().versions().iter().map(|v| v.id).collect();
    assert_eq!(ids, [1, 2]);
    doc.undo();
    assert_eq!(doc.scene().versions().len(), 1);
    // Put away meanwhile, the history still fits.
    doc.scene().versions()[0].put_away(&[]);
    doc.redo();
    let mut list = doc.scene().versions().to_vec();
    list.remove(0);
    doc.execute(Command::SetVersions(list)).unwrap();
    assert_eq!(doc.scene().versions()[0].name, "B");
    doc.undo();
    assert_eq!(doc.scene().versions()[0].name, "A");
    let steps = doc.undo_steps();
    doc.execute(Command::SetVersions(doc.scene().versions().to_vec()))
        .unwrap();
    assert_eq!(doc.undo_steps(), steps, "the same again records nothing");
}

#[test]
fn bad_lists_are_refused() {
    let (mut doc, id) = with_a_cube();
    let good = UvVersion::of(doc.scene(), &[id], "Good").unwrap();
    let named = |name: &str| UvVersion {
        name: name.into(),
        ..good.clone()
    };
    let numbered = |n: usize, by_hand: bool| -> Vec<UvVersion> {
        (0..n as u64)
            .map(|id| UvVersion {
                id,
                by_hand,
                ..good.clone()
            })
            .collect()
    };
    let mut unreal = good.clone();
    let mut layout = layout_of(&doc, id);
    layout.faces[0].1[0] = Vec2::new(f32::INFINITY, 0.0);
    unreal.objects[0].unwrap = KeptUnwrap::Layout(Arc::new(layout));
    let set = Arc::new(TextureSet::new(16).unwrap());
    let mut twice = good.clone();
    twice.paint = vec![painting("M", &set), painting("M", &set)];
    for bad in [
        vec![named("")],
        vec![named("  ")],
        vec![named("A\nB")],
        vec![named(&"x".repeat(MAX_VERSION_NAME + 1))],
        vec![good.clone(), good.clone()],
        vec![unreal],
        vec![twice],
        numbered(MAX_KEPT_BY_HAND + 1, true),
        numbered(MAX_AUTOMATIC + 1, false),
    ] {
        assert!(!versions_are_valid(&bad));
        assert!(doc.execute(Command::SetVersions(bad)).is_err());
    }
    let mut most = numbered(MAX_KEPT_BY_HAND, true);
    most.extend(
        numbered(MAX_AUTOMATIC, false)
            .into_iter()
            .map(|v| UvVersion {
                id: v.id + 100,
                ..v
            }),
    );
    assert!(versions_are_valid(&most), "two may have the same name");
    assert!(versions_are_valid(&[]));
}

#[test]
fn names_are_made_to_fit() {
    assert_eq!(fit_name(" Packed\n"), "Packed");
    assert_eq!(fit_name("A\tB"), "A B");
    assert_eq!(fit_name("   "), "Version");
    let long = fit_name(&"é".repeat(200));
    assert!(name_is_valid(&long));
    assert_eq!(long.len(), MAX_VERSION_NAME);
}

#[test]
fn modelling_done_since_is_kept_and_counted() {
    let (mut doc, id) = with_a_cube();
    keep(&mut doc, &[id], "Before");
    let saved = layout_of(&doc, id);
    move_uvs(&mut doc, id);
    // An extrude makes new polygons the version doesn't know.
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let top: Vec<FaceId> = mesh.faces().map(|(f, _)| f).take(1).collect();
    doc.execute(Command::Record {
        id,
        operation: Operation::ExtrudePolygons {
            faces: top.clone(),
            distance: 20.0,
            grouping: Grouping::Together,
            shape: crate::ExtrudeShape::EARLIER,
            stretch: Vec3::ONE,
            anchors: None,
        },
    })
    .unwrap();
    let grown = doc.scene().evaluated(id).unwrap().mesh;
    let before = layout_of(&doc, id);
    let fit = go_back(&mut doc, 0);
    assert_eq!(fit.known + fit.gone, saved.polygon_count());
    assert_eq!(fit.known + fit.new, grown.face_count());
    assert!(fit.gone >= 1, "the pulled-up polygon has other points now");
    assert_eq!(doc.scene().versions()[0].fit(doc.scene()), fit);
    let after = layout_of(&doc, id);
    let known: Vec<FaceId> = doc.scene().versions()[0]
        .object(id)
        .and_then(|o| o.mesh(doc.scene()))
        .map(|then| same_faces(&then, &grown).collect())
        .unwrap();
    for (f, uvs) in &after.faces {
        let from = if known.contains(f) { &saved } else { &before };
        let (_, was) = from.faces.iter().find(|(g, _)| g == f).unwrap();
        assert_eq!(uvs, was, "{f:?}");
    }
}

#[test]
fn a_shape_made_anew_has_nothing_to_go_back_to() {
    let (mut doc, id) = with_a_cube();
    keep(&mut doc, &[id], "Cube");
    let sphere = PrimitiveKind::Sphere.standard().mesh();
    let version = doc.scene().versions()[0].clone();
    let (_, fit) = version.objects[0].fitting(&sphere).unwrap();
    assert!(fit.known < 6 && fit.new > 0);
    // Gone altogether.
    doc.execute(Command::Delete(vec![id])).unwrap();
    assert_eq!(version.fit(doc.scene()).objects_gone, 1);
    assert!(version.restore(doc.scene(), id).0.is_empty());
    assert!(
        version
            .restore(doc.scene(), ObjectId::from_raw(99))
            .0
            .is_empty()
    );
}

#[test]
fn instances_have_no_unwrap_of_their_own() {
    let (mut doc, id) = with_a_cube();
    doc.execute(Command::Duplicate {
        ids: vec![id],
        instances: true,
    })
    .unwrap();
    let instance = doc.selection()[0];
    let version = UvVersion::of(doc.scene(), &[id, instance], "Both").unwrap();
    assert_eq!(version.objects.len(), 1);
    assert!(UvVersion::of(doc.scene(), &[instance], "Only").is_none());
}

#[test]
fn a_version_from_before_unwrap_history_goes_back_by_its_layout() {
    let (mut doc, id) = with_a_cube();
    let saved = layout_of(&doc, id);
    let mut old = UvVersion::of(doc.scene(), &[id], "Snapshot 1").unwrap();
    old.id = 1;
    old.objects[0].unwrap = KeptUnwrap::Layout(Arc::new(saved.clone()));
    doc.execute(Command::SetVersions(vec![old.clone()]))
        .unwrap();
    move_uvs(&mut doc, id);
    assert_eq!(layout_in(&old, doc.scene(), id), saved, "seen on the shape");
    let fit = go_back(&mut doc, 0);
    assert_eq!((fit.known, fit.gone, fit.new), (6, 0, 0));
    assert_eq!(layout_of(&doc, id), saved);
    assert!(old.is_put_away() && old.memory_size() > 0);
}

#[test]
fn going_back_makes_the_uv_set_it_was_the_active_one() {
    let (mut doc, id) = with_a_cube();
    keep(&mut doc, &[id], "On UVMap");
    let saved = layout_of(&doc, id);
    for change in [
        SetChange::Add("Second".into()),
        SetChange::MakeActive("Second".into()),
    ] {
        let operation = Operation::UvSet { change };
        doc.execute(Command::Record { id, operation }).unwrap();
    }
    move_uvs(&mut doc, id);
    let second = layout_of(&doc, id);
    let active = |doc: &Document| active_name(&doc.scene().evaluated(id).unwrap().mesh);
    assert_eq!(active(&doc), "Second");
    go_back(&mut doc, 0);
    assert_eq!(active(&doc), mesh::uv_sets::STANDARD_NAME);
    assert_eq!(layout_of(&doc, id), saved);
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let kept = mesh::uv_sets::values(&mesh, "Second").unwrap();
    let was: Vec<Vec2> = second
        .faces
        .iter()
        .flat_map(|(_, uvs)| uvs.clone())
        .collect();
    assert_eq!(kept, was, "the other set is as it was");
}

fn painted_set(colour: u8) -> Arc<TextureSet> {
    let mut set = TextureSet::new(256).unwrap();
    let mut image = Image::new(256).unwrap();
    for i in 0..65536u32 {
        let noise = (i.wrapping_mul(2_654_435_761) >> 24) as u8;
        image.set_pixel(i % 256, i / 256, [colour, noise, noise ^ 77, 255]);
    }
    set.layers.push(Layer::paint("Paint", image));
    Arc::new(set)
}

#[test]
fn the_oldest_made_by_themselves_make_room() {
    let (doc, id) = with_a_cube();
    let version = |id_: u64, by_hand: bool, colour: Option<u8>| {
        let mut v = UvVersion::of(doc.scene(), &[id], "V").unwrap();
        v.id = id_;
        v.by_hand = by_hand;
        v.paint = colour
            .map(|c| painting("M", &painted_set(c)))
            .into_iter()
            .collect();
        v
    };
    let ids = |list: &[UvVersion]| list.iter().map(|v| v.id).collect::<Vec<_>>();
    let mut list: Vec<UvVersion> = (0..14).map(|i| version(i, i % 7 == 0, None)).collect();
    make_room(&mut list, usize::MAX, MAX_AUTOMATIC);
    assert_eq!(ids(&list), [0, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
    assert!(versions_are_valid(&list));
    // By what they weigh.
    let mut list: Vec<UvVersion> = (0..4)
        .map(|i| version(i, i == 1, Some(i as u8 * 50)))
        .collect();
    for i in 0..4 {
        let (before, now) = list.split_at(i);
        now[0].put_away(before);
    }
    let each = bytes_taken(&list) / 4;
    assert!(each > 20_000, "{each}");
    let mut two = list.clone();
    make_room(&mut two, each * 5 / 2, MAX_AUTOMATIC);
    assert_eq!(ids(&two), [1, 2, 3], "the one kept by hand doesn't count");
    let mut few = list.clone();
    make_room(&mut few, usize::MAX, 2);
    assert_eq!(
        ids(&few),
        [1, 2, 3],
        "two of them, and the one kept by hand"
    );
    make_room(&mut few, usize::MAX, 0);
    assert_eq!(ids(&few), [1, 3], "never less than the newest");
    make_room(&mut list, 10, MAX_AUTOMATIC);
    assert_eq!(ids(&list), [1, 3], "the newest stays whatever it takes");
    make_room(&mut list, 0, MAX_AUTOMATIC);
    assert_eq!(ids(&list), [1, 3]);
    let mut none = Vec::new();
    make_room(&mut none, 0, MAX_AUTOMATIC);
    // The same painting twice takes its room once.
    let same = painting("M", &painted_set(1));
    let mut pair = vec![version(1, false, None), version(2, false, None)];
    pair.iter_mut().for_each(|v| v.paint = vec![same.clone()]);
    pair[0].put_away(&[]);
    pair[1].put_away(&pair[..1]);
    assert!(bytes_taken(&pair) < bytes_taken(&pair[..1]) * 11 / 10);
}

#[test]
fn paintings_follow_their_material_to_a_new_name() {
    let (mut doc, id) = with_a_cube();
    let mut wood = Material::standard();
    wood.name = "Wood".into();
    doc.execute(Command::SetMaterials {
        id,
        materials: vec![wood],
    })
    .unwrap();
    let set = painted_set(9);
    doc.execute(Command::SetTextureSet {
        material: "Wood".into(),
        set: Some((*set).clone()),
    })
    .unwrap();
    let mut version = UvVersion::of(doc.scene(), &[id], "Wooden").unwrap();
    version.id = 1;
    version.paint.push(painting("Wood", &set));
    assert_eq!(version.objects[0].slots("Wood"), [0]);
    doc.execute(Command::SetVersions(vec![version.clone()]))
        .unwrap();
    let rename = |doc: &mut Document, name: &str| {
        doc.execute(Command::RenameMaterial {
            id,
            slot: 0,
            name: name.into(),
        })
        .unwrap();
    };
    rename(&mut doc, "Oak");
    let now = &doc.scene().versions()[0];
    assert!(now.painting("Oak").is_some() && now.painting("Wood").is_none());
    assert_eq!(now.objects[0].slots("Oak"), [0]);
    doc.undo();
    assert_eq!(doc.scene().versions()[0], version);
    // One that has a painting of the new name already stays.
    let other = version.with_material_renamed("Stone", "Wood");
    assert_eq!(other, version);
}

#[test]
fn what_a_step_recorded_is_told() {
    let (mut doc, id) = with_a_cube();
    let start = doc.last_step();
    assert_eq!(doc.recorded_after(start).count(), 0);
    move_uvs(&mut doc, id);
    let middle = doc.last_step();
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let faces: Vec<FaceId> = mesh.faces().map(|(f, _)| f).collect();
    let pack = |by: f32| Operation::PackUvs {
        islands: vec![(faces.clone(), Affine2::from_scale(Vec2::splat(by)))],
        anchors: None,
    };
    let command = Command::Record {
        id,
        operation: pack(0.5),
    };
    doc.execute_labelled(command, "Pack 6 pieces", Some(5))
        .unwrap();
    let told: Vec<_> = doc.recorded_after(start).collect();
    assert_eq!(told.len(), 2);
    assert_eq!(big_change(&told[0].operation), None, "moved by hand");
    assert_eq!(big_change(&told[1].operation), Some("Pack"));
    assert_eq!((told[1].step, told[1].key), ("Pack 6 pieces", Some(5)));
    assert!(told.iter().all(|r| r.id == id && !r.again));
    assert_eq!(doc.recorded_after(middle).count(), 1);
    let last = doc.last_step();
    assert_eq!(doc.recorded_after(last).count(), 0);
    assert_eq!(doc.recorded_after(None).count(), 1, "the last alone");
}
