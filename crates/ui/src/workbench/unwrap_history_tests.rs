//! Unwrap History in the window (decision 0346): versions kept by
//! themselves and by hand, looking at one, and going back with or without
//! the old painting, also once the model or its textures changed.

use super::*;
use crate::palette::Mode;
use crate::uv_editor::history::{
    GO_BACK, HISTORY_TITLE, KEEP_THIS, NOW, ON_TOP, SIDE_BY_SIDE, STOP_LOOKING,
};
use crate::workbench::kept_paint_tests::{WOOD, apart, look, painted_pair, set_of, spots};
use crate::workbench::modelling_tests::H;
use crate::workbench::tests::fresh;
use crate::workbench::unwrapping::UvTool;
use egui_kittest::kittest::{NodeT, Queryable};
use scene::{Grouping, UvLayout};

pub(in crate::workbench) fn w(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

pub(in crate::workbench) fn versions(harness: &H) -> Vec<UvVersion> {
    let doc = harness.state().workbench.document();
    doc.scene().versions().to_vec()
}

fn names(harness: &H) -> Vec<String> {
    versions(harness).into_iter().map(|v| v.name).collect()
}

fn layout(harness: &H, id: ObjectId) -> UvLayout {
    let doc = harness.state().workbench.document();
    UvLayout::of(&doc.scene().evaluated(id).unwrap().mesh).unwrap()
}

fn settle(harness: &mut H) {
    // (The panel's small pictures are made one a frame.)
    harness.run_steps(8);
}

pub(in crate::workbench) fn unwrap(harness: &mut H) {
    w(harness).run_uv_tool(UvTool::Unwrap);
    settle(harness);
}

fn pack(harness: &mut H) {
    w(harness).uv_settings.padding = 20;
    w(harness).run_pack();
    settle(harness);
}

fn said(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

/// Puts everything away, as another thread does by itself.
fn put_away(harness: &mut H) {
    let start = std::time::Instant::now();
    while !versions(harness).iter().all(UvVersion::is_put_away) {
        w(harness).put_versions_away();
        assert!(start.elapsed().as_secs() < 60);
        std::thread::yield_now();
    }
}

#[test]
fn a_big_change_keeps_how_it_was_in_its_own_step() {
    let (mut harness, [cube, cylinder]) = painted_pair();
    let painting = set_of(&harness);
    let was = layout(&harness, cylinder);
    assert_eq!(names(&harness), ["Before Pack"], "the pack before painting");
    assert!(versions(&harness)[0].paint.is_empty());
    let steps = w(&mut harness).document().undo_steps();
    // Only the cylinder is unwrapped; the cube shares its texture.
    w(&mut harness).document_mut().set_selection([cylinder]);
    unwrap(&mut harness);
    assert_eq!(names(&harness), ["Before Pack", "Before Unwrap"]);
    let version = versions(&harness).pop().unwrap();
    assert!(!version.by_hand && version.when.is_some());
    let ids: Vec<ObjectId> = version.objects.iter().map(|o| o.id).collect();
    assert_eq!(ids, [cube, cylinder]);
    let doc = w(&mut harness).document();
    let mesh = version.object(cylinder).unwrap().mesh(doc.scene()).unwrap();
    assert_eq!(UvLayout::of(&mesh).unwrap(), was);
    let kept = version.painting(WOOD).unwrap();
    assert_eq!(*kept.whole().unwrap(), *painting);
    assert_ne!(*set_of(&harness), *painting, "the paint moved");
    // One step to undo, the selection's beside it.
    assert_eq!(w(&mut harness).document().undo_steps(), steps + 2);
    w(&mut harness).document_mut().undo().unwrap();
    settle(&mut harness);
    assert_eq!(names(&harness), ["Before Pack"], "undone, it is how it was");
    assert_eq!(*set_of(&harness), *painting);
    w(&mut harness).document_mut().redo().unwrap();
    settle(&mut harness);
    assert_eq!(names(&harness), ["Before Pack", "Before Unwrap"]);
    // Put away meanwhile, all of it still fits.
    put_away(&mut harness);
    w(&mut harness).document_mut().undo().unwrap();
    w(&mut harness).document_mut().redo().unwrap();
    settle(&mut harness);
    let version = versions(&harness).pop().unwrap();
    assert_eq!(*version.painting(WOOD).unwrap().whole().unwrap(), *painting);
}

#[test]
fn only_big_changes_make_one() {
    let (mut harness, [cube, _]) = painted_pair();
    let count = versions(&harness).len();
    let faces: Vec<FaceId> = layout(&harness, cube)
        .faces
        .iter()
        .map(|(f, _)| *f)
        .collect();
    // Moved by hand, a corner pulled with a UV brush, a seam marked, a
    // point moved.
    let by = |x: f32| Operation::TransformUvs {
        faces: faces.clone(),
        points: Vec::new(),
        transform: glam::Affine2::from_translation(Vec2::new(x, 0.0)),
        anchors: None,
    };
    let record = |harness: &mut H, operation: Operation, key: Option<u64>| {
        let command = Command::Record {
            id: cube,
            operation,
        };
        w(harness)
            .document_mut()
            .execute_labelled(command, "Grab stroke", key)
            .unwrap();
        settle(harness);
    };
    for x in [0.01, 0.02, 0.03] {
        record(&mut harness, by(x), Some(9));
    }
    w(&mut harness).unwrap_history.pulling = Some(77);
    let mesh = w(&mut harness)
        .document()
        .scene()
        .evaluated(cube)
        .unwrap()
        .mesh;
    let corners = uv::pieces::corners_now(&mesh, &faces[..1]);
    let corners: Vec<_> = corners
        .into_iter()
        .map(|(f, v, uv)| (f, v, uv + 0.01))
        .collect();
    let set = Operation::SetUvs {
        corners: corners.clone(),
        anchors: None,
    };
    record(&mut harness, set.clone(), Some(77));
    let edge = mesh.topology().edges().next().unwrap();
    let seam = Operation::SetSeams {
        edges: vec![edge],
        seam: true,
        anchors: None,
    };
    record(&mut harness, seam, None);
    assert_eq!(versions(&harness).len(), count);
    // The same corners set by a tool are.
    let moved = corners.into_iter().map(|(f, v, uv)| (f, v, uv + 0.1));
    let command = Command::Record {
        id: cube,
        operation: Operation::SetUvs {
            corners: moved.collect(),
            anchors: None,
        },
    };
    w(&mut harness)
        .document_mut()
        .execute_labelled(command, "Stitch 4 edges", None)
        .unwrap();
    settle(&mut harness);
    assert_eq!(names(&harness).last().unwrap(), "Before Stitch");
    // One that changes nothing isn't.
    let count = versions(&harness).len();
    pack(&mut harness);
    pack(&mut harness);
    let packed = versions(&harness).len();
    pack(&mut harness);
    assert_eq!(versions(&harness).len(), packed, "packed the same again");
    assert!(packed > count);
}

#[test]
fn names_say_what_was_done() {
    for (step, name) in [
        ("Stitch 4 edges", "Stitch"),
        ("Cut along 1 edge", "Cut"),
        ("Copy UVs to 2 pieces", "Copy UVs"),
        ("Align left 3 pieces", "Align left"),
        ("Auto-unwrap", "Auto-unwrap"),
        ("12", "a change"),
        ("", "a change"),
    ] {
        assert_eq!(tool_name(step), name, "{step}");
    }
}

#[test]
fn a_whole_recipe_is_one_version_and_so_is_live_unwrapping() {
    let (mut harness, [cube, _]) = painted_pair();
    let count = versions(&harness).len();
    w(&mut harness).run_auto_unwrap();
    settle(&mut harness);
    assert_eq!(versions(&harness).len(), count + 1);
    assert_eq!(names(&harness).last().unwrap(), "Before Unwrap");
    // Seams marked one after the other, each unwrapping at once.
    let count = versions(&harness).len();
    w(&mut harness).uv_settings.live_unwrap = true;
    let mesh = w(&mut harness)
        .document()
        .scene()
        .evaluated(cube)
        .unwrap()
        .mesh;
    let edges: Vec<scene::EdgeKey> = mesh.topology().edges().step_by(7).take(4).collect();
    for edge in edges {
        let mesh = w(&mut harness)
            .document()
            .scene()
            .evaluated(cube)
            .unwrap()
            .mesh;
        let seam = !mesh::uvs::is_seam(&mesh, edge);
        let live = w(&mut harness).live_unwrap(&mesh, &[edge]).unwrap();
        let key = w(&mut harness).new_step_key();
        let marks = Operation::SetSeams {
            edges: vec![edge],
            seam,
            anchors: None,
        };
        w(&mut harness).record_each_in("Mark a seam", vec![(cube, marks), (cube, live)], key);
        settle(&mut harness);
    }
    assert_eq!(versions(&harness).len(), count + 1);
}

#[test]
fn going_back_with_todays_paint_or_the_old() {
    let (mut harness, [cube, cylinder]) = painted_pair();
    let places = spots(&harness);
    let was = [layout(&harness, cube), layout(&harness, cylinder)];
    let old = set_of(&harness);
    unwrap(&mut harness);
    // Painted over since: a red layer on everything.
    let mut set = (*set_of(&harness)).clone();
    let mut red = paint::Layer::fill("Red", [255, 0, 0, 255]);
    red.opacity = 0.6;
    set.layers.push(red);
    w(&mut harness)
        .document_mut()
        .execute(Command::SetTextureSet {
            material: WOOD.into(),
            set: Some(set),
        })
        .unwrap();
    settle(&mut harness);
    let today = look(&harness, &places);
    let painting = set_of(&harness);
    let id = versions(&harness).last().unwrap().id;
    let steps = w(&mut harness).document().undo_steps();
    // Only the unwrap: the model looks as it does today.
    w(&mut harness).go_back(id, Bring::OnlyUnwrap);
    settle(&mut harness);
    assert_eq!([layout(&harness, cube), layout(&harness, cylinder)], was);
    assert_eq!(set_of(&harness).layers.len(), old.layers.len() + 1);
    let (most, _) = apart(&today, &look(&harness, &places));
    assert!(most <= 12.0, "{most}");
    assert_eq!(names(&harness).last().unwrap(), "Before going back");
    let present = versions(&harness).pop().unwrap();
    assert_eq!(*present.painting(WOOD).unwrap().whole().unwrap(), *painting);
    assert_eq!(w(&mut harness).document().undo_steps(), steps + 1);
    w(&mut harness).document_mut().undo().unwrap();
    settle(&mut harness);
    assert_eq!(*set_of(&harness), *painting, "one undo takes it all back");
    assert_eq!(look(&harness, &places), today);
    // The old painting too: as it was then, texel for texel.
    put_away(&mut harness);
    w(&mut harness).go_back(id, Bring::Painting);
    settle(&mut harness);
    assert_eq!([layout(&harness, cube), layout(&harness, cylinder)], was);
    assert_eq!(*set_of(&harness), *old);
    assert!(
        said(&harness).contains("Back to “Before Unwrap”"),
        "{}",
        said(&harness)
    );
    assert_eq!(w(&mut harness).document().undo_steps(), steps + 1);
    // And from there back to the present.
    let present = versions(&harness).pop().unwrap().id;
    w(&mut harness).go_back(present, Bring::Painting);
    settle(&mut harness);
    assert_eq!(*set_of(&harness), *painting);
    assert_eq!(look(&harness, &places), today);
}

#[test]
fn the_question_asks_each_time_and_its_answers_do_what_they_say() {
    let (mut harness, [cube, _]) = painted_pair();
    let was = layout(&harness, cube);
    unwrap(&mut harness);
    let now = layout(&harness, cube);
    let id = versions(&harness).last().unwrap().id;
    let ask = |harness: &mut H| {
        w(harness).ask_to_go_back(id);
        harness.run_steps(3);
        assert!(harness.query_by_label(GO_BACK_TITLE).is_some());
        assert!(w(harness).question_open());
    };
    ask(&mut harness);
    harness.get_by_label("Cancel").click();
    settle(&mut harness);
    assert!(harness.query_by_label(GO_BACK_TITLE).is_none());
    assert_eq!(layout(&harness, cube), now);
    ask(&mut harness);
    harness.key_press(egui::Key::Escape);
    settle(&mut harness);
    assert!(harness.query_by_label(GO_BACK_TITLE).is_none());
    assert_eq!(layout(&harness, cube), now);
    ask(&mut harness);
    harness.get_by_label(AND_PAINTING).click();
    settle(&mut harness);
    assert_eq!(layout(&harness, cube), was);
    w(&mut harness).document_mut().undo().unwrap();
    settle(&mut harness);
    ask(&mut harness);
    harness.key_press(egui::Key::Enter);
    settle(&mut harness);
    assert_eq!(layout(&harness, cube), was);
    assert!(harness.query_by_label(GO_BACK_TITLE).is_none());
}

#[test]
fn without_any_paint_there_is_nothing_to_ask() {
    let mut harness = fresh();
    let cube = w(&mut harness).document().scene().walk()[0].0;
    w(&mut harness).document_mut().set_selection([cube]);
    let was = layout(&harness, cube);
    pack(&mut harness);
    assert_ne!(layout(&harness, cube), was);
    let id = versions(&harness)[0].id;
    w(&mut harness).ask_to_go_back(id);
    settle(&mut harness);
    assert!(harness.query_by_label(GO_BACK_TITLE).is_none());
    assert_eq!(layout(&harness, cube), was);
}

fn extrude(harness: &mut H, id: ObjectId, face: FaceId) {
    let operation = Operation::ExtrudePolygons {
        faces: vec![face],
        distance: 25.0,
        grouping: Grouping::Together,
        shape: scene::ExtrudeShape::EARLIER,
        stretch: glam::Vec3::ONE,
        anchors: None,
    };
    w(harness)
        .document_mut()
        .execute(Command::Record { id, operation })
        .unwrap();
    settle(harness);
}

/// Whether any two polygons of the objects lie over each other.
fn overlaps(harness: &H, ids: &[ObjectId]) -> usize {
    let scene = harness.state().workbench.document().scene();
    let meshes: Vec<Arc<Mesh>> = ids
        .iter()
        .map(|id| scene.evaluated(*id).unwrap().mesh)
        .collect();
    let mut pieces = Vec::new();
    for mesh in &meshes {
        for faces in mesh::uvs::islands(mesh) {
            pieces.push(uv::check::SheetPiece { mesh, faces });
        }
    }
    let report = uv::check::check_sheet(&pieces, 512, 0);
    report.overlapping.len() + report.stacked.len()
}

#[test]
fn a_model_edited_since_never_shows_paint_in_the_wrong_place() {
    let (mut harness, ids) = painted_pair();
    let [cube, _] = ids;
    let places = spots(&harness);
    let then = look(&harness, &places);
    unwrap(&mut harness);
    pack(&mut harness);
    let version = versions(&harness)[1].clone();
    assert_eq!(version.name, "Before Unwrap");
    let face = layout(&harness, cube).faces[0].0;
    extrude(&mut harness, cube, face);
    let fit = version.fit(w(&mut harness).document().scene());
    assert!(fit.new >= 4 && fit.gone >= 1, "{fit:?}");
    let today = look(&harness, &spots(&harness));
    let everywhere = spots(&harness);
    for bring in [Bring::OnlyUnwrap, Bring::Painting] {
        w(&mut harness).go_back(version.id, bring);
        settle(&mut harness);
        assert_eq!(
            overlaps(&harness, &ids),
            0,
            "{bring:?}: new pieces found room"
        );
        assert!(
            said(&harness).contains("changed since"),
            "{}",
            said(&harness)
        );
        match bring {
            // Every polygon, new ones too, looks as it does today.
            Bring::OnlyUnwrap => {
                let (most, _) = apart(&today, &look(&harness, &everywhere));
                assert!(most <= 16.0, "{most}");
            }
            // What was there then looks as it did; the polygons made since
            // take the paint nearest to them.
            Bring::Painting => {
                let mesh = w(&mut harness)
                    .document()
                    .scene()
                    .evaluated(cube)
                    .unwrap()
                    .mesh;
                let known = version.object(cube).unwrap();
                let known = known.mesh(w(&mut harness).document().scene()).unwrap();
                let same: BTreeSet<FaceId> = same_faces(&known, &mesh).collect();
                let surface = paint::PaintSurface::of(&mesh);
                let still = |(id, at): &(ObjectId, glam::Vec3)| {
                    *id != cube
                        || surface.closest(*at, &[0]).is_some_and(|(n, w)| {
                            let t = &surface.triangles()[n];
                            let there =
                                t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2];
                            same.contains(&FaceId::from_raw(t.face)) && there.distance(*at) < 0.01
                        })
                };
                let now = look(&harness, &places);
                let kept: Vec<usize> = (0..places.len()).filter(|i| still(&places[*i])).collect();
                assert!(kept.len() > places.len() / 2);
                for i in kept {
                    assert_eq!(now[i], then[i], "{:?}", places[i]);
                }
                let bare = look(&harness, &everywhere);
                assert!(bare.iter().all(|c| c[3] > 200.0), "no new polygon is bare");
            }
        }
        w(&mut harness).document_mut().undo().unwrap();
        settle(&mut harness);
    }
}

#[test]
fn what_came_to_the_texture_later_keeps_its_look() {
    let (mut harness, [cube, cylinder]) = painted_pair();
    // The version is of before the cylinder had the material.
    let mut stone = scene::Material::standard();
    stone.name = "Stone".into();
    let mut wood = stone.clone();
    wood.name = WOOD.into();
    let give = |harness: &mut H, material: &scene::Material| {
        w(harness)
            .document_mut()
            .execute(Command::SetMaterials {
                id: cylinder,
                materials: vec![material.clone()],
            })
            .unwrap();
        settle(harness);
    };
    give(&mut harness, &stone);
    w(&mut harness).document_mut().set_selection([cube]);
    pack(&mut harness);
    let version = versions(&harness).pop().unwrap();
    assert_eq!(version.objects.len(), 1);
    give(&mut harness, &wood);
    let all = spots(&harness);
    let of_it: Vec<_> = all.into_iter().filter(|(id, _)| *id == cylinder).collect();
    assert!(!of_it.is_empty());
    let before = set_of(&harness);
    w(&mut harness).ask_to_go_back(version.id);
    harness.run_steps(3);
    let name = name_of(w(&mut harness).document().scene(), cylinder);
    assert!(
        harness
            .query_by_label_contains(&format!("{name} came to this texture later"))
            .is_some()
    );
    harness.get_by_label(AND_PAINTING).click();
    settle(&mut harness);
    let scene = w(&mut harness).document().scene();
    let own = scene.material_list(cylinder)[0].name.clone();
    assert_ne!(own, WOOD);
    assert_eq!(
        **scene.paint().set(&own).unwrap(),
        *before,
        "today's painting"
    );
    assert_eq!(scene.material_list(cube)[0].name, WOOD);
    assert!(
        said(&harness).contains("came to this texture later"),
        "{}",
        said(&harness)
    );
    w(&mut harness).document_mut().undo().unwrap();
    settle(&mut harness);
    assert_eq!(
        w(&mut harness).document().scene().material_list(cylinder)[0].name,
        WOOD
    );
    assert_eq!(*set_of(&harness), *before);
}

#[test]
fn going_back_finds_a_renamed_material_and_another_texture_size() {
    let (mut harness, [cube, cylinder]) = painted_pair();
    let places = spots(&harness);
    let then = look(&harness, &places);
    unwrap(&mut harness);
    let id = versions(&harness).pop().unwrap().id;
    let mut texture = w(&mut harness).document().scene().texture();
    texture.size = 1024;
    w(&mut harness)
        .document_mut()
        .execute(Command::SetTexture(texture))
        .unwrap();
    settle(&mut harness);
    w(&mut harness).go_back(id, Bring::Painting);
    settle(&mut harness);
    let set = set_of(&harness);
    assert_eq!(set.size, 1024, "the project's size");
    let (most, _) = apart(&then, &look(&harness, &places));
    assert!(most <= 8.0, "{most}");
    // Another name for the material of both.
    for (object, name) in [(cube, "Oak"), (cylinder, "Oak")] {
        w(&mut harness).rename_material(object, 0, name);
    }
    settle(&mut harness);
    let version = versions(&harness).into_iter().find(|v| v.id == id).unwrap();
    assert!(
        material_now(
            w(&mut harness).document().scene(),
            &version,
            &version.paint[0].material
        )
        .is_some()
    );
    w(&mut harness).go_back(id, Bring::Painting);
    settle(&mut harness);
    assert!(!said(&harness).contains("Couldn't"), "{}", said(&harness));
}

#[test]
fn the_newest_ten_stay_and_those_kept_by_hand() {
    let (mut harness, _) = painted_pair();
    unwrap(&mut harness);
    let kept = versions(&harness)[1].id;
    w(&mut harness).keep_for_good(kept);
    settle(&mut harness);
    w(&mut harness).keep_now();
    settle(&mut harness);
    assert_eq!(versions(&harness).last().unwrap().name, "Version 2");
    let mine = versions(&harness).last().unwrap().id;
    for i in 0..13 {
        w(&mut harness).uv_settings.padding = 4 + (i % 2) * 40;
        w(&mut harness).run_pack();
        settle(&mut harness);
    }
    let list = versions(&harness);
    assert_eq!(
        list.iter().filter(|v| !v.by_hand).count(),
        scene::MAX_AUTOMATIC
    );
    assert!(
        [kept, mine]
            .iter()
            .all(|id| list.iter().any(|v| v.id == *id))
    );
    w(&mut harness).delete_versions("Delete", |v| !v.by_hand);
    assert_eq!(versions(&harness).len(), 2);
    w(&mut harness).document_mut().undo().unwrap();
    assert_eq!(versions(&harness).len(), list.len());
}

#[test]
fn settings_say_whether_and_how_many_are_kept_by_themselves() {
    use crate::settings::pages::uvs::{HISTORY_KEPT, HISTORY_ON};
    let (mut harness, _) = painted_pair();
    unwrap(&mut harness);
    let packed = |harness: &mut H, times: u32| {
        for i in 0..times {
            w(harness).uv_settings.padding = 4 + (i % 2) * 40;
            w(harness).run_pack();
            settle(harness);
        }
        versions(harness).iter().filter(|v| !v.by_hand).count()
    };
    w(&mut harness).change_setting(&HISTORY_KEPT, 2);
    assert_eq!(packed(&mut harness, 5), 2, "the two newest");
    // Off: none is made, and those there are stay.
    w(&mut harness).change_setting(&HISTORY_ON, false);
    let before = names(&harness);
    assert_eq!(packed(&mut harness, 3), 2);
    assert_eq!(names(&harness), before);
}

fn in_the_uv_editor() -> (H, [ObjectId; 2]) {
    let (mut harness, ids) = painted_pair();
    unwrap(&mut harness);
    w(&mut harness).switch_layout(crate::workbench::LayoutChoice::UvEdit);
    w(&mut harness).mode = Mode::Model;
    settle(&mut harness);
    harness.get_by_label(HISTORY_TITLE).click();
    settle(&mut harness);
    (harness, ids)
}

/// Clicks the row of the list called `name`.
fn click_row(harness: &mut H, name: &str) {
    harness.get_by_label_contains(&format!("{name}, ")).click();
    settle(harness);
}

#[test]
fn the_panel_looks_at_a_version_and_stops_and_changes_nothing() {
    let (mut harness, [cube, _]) = in_the_uv_editor();
    let revision = w(&mut harness).document().revision();
    let now = layout(&harness, cube);
    assert!(harness.get_by_label(GO_BACK).accesskit_node().is_disabled());
    // The rows lie one under the other.
    let rows: Vec<egui::Rect> = [NOW, "Before Unwrap", "Before Pack"]
        .map(|name| {
            let label = format!("{name}, ");
            let row = harness.get_by_label_contains(&label);
            row.rect()
        })
        .into();
    assert!(
        rows.windows(2).all(|r| r[0].bottom() <= r[1].top()),
        "{rows:?}"
    );
    click_row(&mut harness, "Before Unwrap");
    // They stay where they are when one is clicked.
    let last = harness.get_by_label_contains("Before Pack, ").rect();
    assert_eq!(last, rows[2]);
    let editor = |harness: &H| harness.state().workbench.uv_editor.history().clone();
    assert_eq!(
        editor(&harness).looking_at(),
        Some(versions(&harness)[1].id)
    );
    assert!(
        harness
            .query_by_label_contains("Only looking at “Before Unwrap”: nothing")
            .is_some()
    );
    let rect = harness.state().workbench.uv_editor.drawn().unwrap();
    // Which moved, and a piece lit in both by a click in the one now.
    fn comparing(harness: &H) -> &crate::uv_editor::comparing::Comparing {
        let history = harness.state().workbench.uv_editor.history();
        history.comparing().unwrap()
    }
    let (then, moved) = comparing(&harness).moved().unwrap();
    assert!(then > 0 && moved > 0, "{then} {moved}");
    assert_eq!(comparing(&harness).pictures(), (true, true));
    assert!(comparing(&harness).lit().is_none());
    for way in [SIDE_BY_SIDE, ON_TOP] {
        harness.get_by_label(way).click();
        settle(&mut harness);
        for n in 0..144 {
            let part = egui::vec2((n % 12) as f32 / 12.0, (n / 12) as f32 / 12.0);
            let at = rect.min + rect.size() * part;
            harness.hover_at(at);
            harness.run();
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            });
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            });
            harness.run();
            if comparing(&harness).lit().is_some() {
                break;
            }
        }
        let lit = comparing(&harness).lit().cloned().expect("a piece is lit");
        assert!(!lit.1.is_empty());
    }
    let doc = w(&mut harness).document();
    assert_eq!(doc.revision(), revision, "looking changes nothing");
    assert!(doc.elements(cube).is_none(), "and selects nothing");
    assert_eq!(layout(&harness, cube), now);
    harness
        .get_all_by_label(STOP_LOOKING)
        .next()
        .unwrap()
        .click();
    settle(&mut harness);
    assert_eq!(editor(&harness).looking_at(), None);
    // Now in the list ends it too, and so does closing the panel.
    click_row(&mut harness, "Before Pack");
    assert!(
        harness
            .query_by_label("This version has no painting.")
            .is_some()
    );
    click_row(&mut harness, NOW);
    assert_eq!(editor(&harness).looking_at(), None);
    click_row(&mut harness, "Before Pack");
    // (The panel says its name too.)
    harness
        .get_all_by_label(HISTORY_TITLE)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    settle(&mut harness);
    assert!(!w(&mut harness).uv_editor.only_looking());
}

#[test]
fn the_whole_texture_stays_in_sight_beside_the_panel() {
    let (mut harness, _) = in_the_uv_editor();
    let square = |harness: &H| {
        let editor = &harness.state().workbench.uv_editor;
        let rect = editor.drawn().unwrap();
        let corner = |uv: Vec2| editor.to_screen(rect, uv);
        (
            rect,
            egui::Rect::from_two_pos(corner(Vec2::ZERO), corner(Vec2::ONE)),
        )
    };
    let (rect, whole) = square(&harness);
    assert!(rect.contains_rect(whole), "{rect:?} {whole:?}");
    w(&mut harness).uv_editor.open_history(false);
    settle(&mut harness);
    let (wide, larger) = square(&harness);
    assert!(wide.contains_rect(larger) && wide.width() > rect.width());
    // A view of just a part stays where it is.
    w(&mut harness).uv_editor.look_at(Vec2::splat(0.2), 5000.0);
    settle(&mut harness);
    w(&mut harness).uv_editor.open_history(true);
    settle(&mut harness);
    let (_, near) = square(&harness);
    assert!((near.width() - 5000.0).abs() < 1.0, "{near:?}");
}

#[test]
fn the_panel_keeps_names_and_deletes() {
    let (mut harness, _) = in_the_uv_editor();
    harness.get_by_label(KEEP_THIS).click();
    settle(&mut harness);
    let mine = versions(&harness).pop().unwrap();
    assert!(mine.by_hand && !mine.paint.is_empty());
    click_row(&mut harness, "Before Unwrap");
    harness.get_by_label(KEEP_THIS).click();
    settle(&mut harness);
    assert!(versions(&harness)[1].by_hand);
    assert!(
        harness
            .get_by_label(KEEP_THIS)
            .accesskit_node()
            .is_disabled()
    );
    w(&mut harness)
        .uv_editor
        .history_mut()
        .ask(HistoryAsk::Rename(mine.id, "Good one ".into()));
    settle(&mut harness);
    assert_eq!(versions(&harness).pop().unwrap().name, "Good one ");
    w(&mut harness)
        .uv_editor
        .history_mut()
        .ask(HistoryAsk::Rename(mine.id, " ".into()));
    settle(&mut harness);
    assert_eq!(versions(&harness).pop().unwrap().name, "Good one ");
    // Deleting the one looked at stops the looking.
    let looked_at = versions(&harness)[1].id;
    w(&mut harness)
        .uv_editor
        .history_mut()
        .ask(HistoryAsk::Delete(looked_at));
    settle(&mut harness);
    assert!(versions(&harness).iter().all(|v| v.id != looked_at));
    assert!(!w(&mut harness).uv_editor.only_looking());
}

#[test]
fn keeping_needs_an_object_with_uvs_and_room() {
    let mut harness = fresh();
    w(&mut harness).document_mut().clear_selection();
    w(&mut harness).keep_now();
    assert!(versions(&harness).is_empty());
    assert!(said(&harness).contains("Select an object"));
    let cube = w(&mut harness).document().scene().walk()[0].0;
    w(&mut harness).document_mut().set_selection([cube]);
    for _ in 0..MAX_KEPT_BY_HAND + 2 {
        w(&mut harness).keep_now();
    }
    assert_eq!(versions(&harness).len(), MAX_KEPT_BY_HAND);
    assert!(
        said(&harness).contains("delete one first"),
        "{}",
        said(&harness)
    );
}

#[test]
fn a_bake_that_no_longer_fits_says_so_and_is_made_again_in_one_click() {
    let (mut harness, _) = painted_pair();
    w(&mut harness).mode = Mode::Paint;
    settle(&mut harness);
    w(&mut harness).paint_layers.bakes.quality = crate::paint_layers::bakes::BakeQuality::Draft;
    w(&mut harness).paint_layers.bakes.asked = true;
    let bake = |harness: &mut H| {
        let start = std::time::Instant::now();
        harness.step();
        while w(harness).bakes.busy() {
            assert!(start.elapsed().as_secs() < 300);
            std::thread::sleep(Duration::from_millis(5));
            harness.step();
        }
        settle(harness);
    };
    bake(&mut harness);
    assert!(w(&mut harness).paint_layers.stale_bakes.is_none());
    unwrap(&mut harness);
    let words = w(&mut harness).paint_layers.stale_bakes.clone().unwrap();
    assert!(words.contains("no longer fit"), "{words}");
    harness
        .get_by_label(crate::uv_editor::history::BAKE_AGAIN)
        .click();
    harness.step();
    bake(&mut harness);
    assert!(w(&mut harness).paint_layers.stale_bakes.is_none());
}

#[test]
fn a_damaged_painting_leaves_everything_as_it_is() {
    let (mut harness, [cube, _]) = painted_pair();
    unwrap(&mut harness);
    put_away(&mut harness);
    let mut list = versions(&harness);
    let version = list.last_mut().unwrap();
    let id = version.id;
    let mut packed = (*version.paint[0].paint.if_packed().unwrap()).clone();
    packed.images[0][0].1 = Arc::new(vec![1, 2, 3]);
    version.paint[0].paint = Arc::new(paint::KeptPaint::from_packed(packed).unwrap());
    w(&mut harness)
        .document_mut()
        .execute(Command::SetVersions(list))
        .unwrap();
    settle(&mut harness);
    let (now, painting) = (layout(&harness, cube), set_of(&harness));
    w(&mut harness).go_back(id, Bring::Painting);
    settle(&mut harness);
    assert!(said(&harness).contains("damaged"), "{}", said(&harness));
    assert_eq!(layout(&harness, cube), now);
    assert_eq!(*set_of(&harness), *painting);
    assert!(w(&mut harness).unwrap_history.going_back.is_none());
}
