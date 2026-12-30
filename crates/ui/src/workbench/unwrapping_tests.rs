//! Tests for Unwrap, Relax and Straighten in the window, and unwrapping
//! live as seams change (decision 0099).

use super::modelling_tests::{H, note, press};
use super::tests::fresh;
use super::unwrapping::UvSettings;
use super::*;
use crate::commands::CommandId;
use egui_kittest::kittest::Queryable;
use scene::{EdgeKey, Element, ElementSelection, FaceId};

fn add(harness: &mut H, primitive: scene::Primitive) -> scene::ObjectId {
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(
        primitive,
    )))
    .unwrap();
    let id = *doc.selection().first().unwrap();
    harness.run();
    id
}

fn shape(harness: &H) -> std::sync::Arc<scene::Mesh> {
    let doc = harness.state().workbench.document();
    let id = *doc.selection().first().unwrap();
    doc.scene().evaluated(id).unwrap().mesh
}

/// The last edit recorded on the first selected object.
fn last_operation(harness: &H) -> Option<scene::Operation> {
    let doc = harness.state().workbench.document();
    let id = *doc.selection().first()?;
    let object = doc.scene().object(id)?;
    object
        .stack
        .layers()
        .last()?
        .entries
        .last()
        .map(|e| (*e.operation).clone())
}

fn plane(harness: &mut H) -> scene::ObjectId {
    add(
        harness,
        scene::Primitive::Plane(mesh::PlaneParams {
            segments: [2, 2],
            ..Default::default()
        }),
    )
}

fn run(harness: &mut H, command: CommandId) {
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .workbench
        .run_command(command, &ctx, &mut Vec::new());
    harness.run();
}

fn steps(harness: &H) -> usize {
    harness.state().workbench.document().undo_steps()
}

/// Whether every polygon side in the texture runs straight across or up.
fn lined_up(mesh: &scene::Mesh) -> bool {
    let uvs = mesh::uvs::Uvs::of(mesh).unwrap();
    mesh.faces().all(|(f, list)| {
        (0..list.len()).all(|k| {
            let a = uvs.corner(mesh, f, k).unwrap();
            let b = uvs.corner(mesh, f, (k + 1) % list.len()).unwrap();
            let d = b - a;
            d.x.abs() < 1e-4 || d.y.abs() < 1e-4
        })
    })
}

/// The edges across the middle of the 2 × 2 plane, along one direction.
fn middle_line(mesh: &scene::Mesh) -> Vec<EdgeKey> {
    let topology = mesh.topology();
    topology
        .edges()
        .filter(|e| topology.edge_uses(*e).len() == 2)
        .filter(|e| {
            let (a, b) = e.ends();
            let (p, q) = (mesh.position(a).unwrap(), mesh.position(b).unwrap());
            p.x.abs() < 1e-4 && q.x.abs() < 1e-4
        })
        .collect()
}

#[test]
fn unwrap_lays_a_turned_plane_straight_again_as_one_step() {
    let mut harness = fresh();
    let id = plane(&mut harness);
    let mesh = shape(&harness);
    let faces: Vec<FaceId> = mesh.faces().map(|(f, _)| f).collect();
    harness
        .state_mut()
        .workbench
        .document_mut()
        .execute(scene::Command::Record {
            id,
            operation: scene::Operation::TransformUvs {
                faces,
                points: Vec::new(),
                transform: glam::Affine2::from_angle(0.5),
                anchors: None,
            },
        })
        .unwrap();
    harness.run();
    assert!(!lined_up(&shape(&harness)));
    let before = steps(&harness);
    run(&mut harness, CommandId::Unwrap);
    assert_eq!(steps(&harness), before + 1);
    assert!(lined_up(&shape(&harness)));
    assert!(matches!(
        last_operation(&harness),
        Some(scene::Operation::Unwrap {
            options: scene::UnwrapOptions { strips: true, .. },
            ..
        })
    ));
    assert!(note(&harness).contains("Ctrl + Z"));
}

#[test]
fn marking_seams_unwraps_the_pieces_around_them_live() {
    for live in [true, false] {
        let mut harness = fresh();
        harness.state_mut().workbench.uv_settings.live_unwrap = live;
        let id = plane(&mut harness);
        press(&mut harness, Modifiers::NONE, Key::Num2);
        let line: Vec<Element> = middle_line(&shape(&harness))
            .into_iter()
            .map(Element::Edge)
            .collect();
        assert_eq!(line.len(), 2);
        harness
            .state_mut()
            .workbench
            .document_mut()
            .select_elements([(id, ElementSelection::of(line))], "Select", None);
        harness.run();
        assert_eq!(mesh::uvs::islands(&shape(&harness)).len(), 1);
        let before = steps(&harness);
        run(&mut harness, CommandId::MarkSeam);
        assert_eq!(steps(&harness), before + 1, "one step, seams and unwrap");
        // The plane is in two pieces now; live, they were laid flat again
        // (a flat piece comes back just where it was).
        let mesh = shape(&harness);
        let seams: std::collections::BTreeSet<EdgeKey> =
            mesh::uvs::seams(&mesh).into_iter().collect();
        assert_eq!(uv::seams::pieces(&mesh, &seams).len(), 2);
        let unwrapped = matches!(
            last_operation(&harness),
            Some(scene::Operation::Unwrap { .. })
        );
        assert_eq!(unwrapped, live, "live {live}");
    }
}

#[test]
fn relax_and_straighten_work_on_the_selected_polygons() {
    let mut harness = fresh();
    let id = plane(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Num3);
    let first = shape(&harness).faces().next().unwrap().0;
    harness
        .state_mut()
        .workbench
        .document_mut()
        .select_elements(
            [(id, ElementSelection::of([Element::Polygon(first)]))],
            "Select",
            None,
        );
    harness.run();
    run(&mut harness, CommandId::Relax);
    match last_operation(&harness) {
        Some(scene::Operation::RelaxUvs { faces, .. }) => assert_eq!(faces, vec![first]),
        other => panic!("{other:?}"),
    }
    run(&mut harness, CommandId::Straighten);
    assert!(matches!(
        last_operation(&harness),
        Some(scene::Operation::StraightenUvs { .. })
    ));
    // A ball has triangles: Straighten says what it skips.
    let mut harness = fresh();
    add(&mut harness, scene::Primitive::Sphere(Default::default()));
    run(&mut harness, CommandId::Straighten);
    assert!(
        note(&harness).contains("Only pieces made of quads"),
        "{}",
        note(&harness)
    );
}

#[test]
fn nothing_selected_says_so() {
    let mut harness = fresh();
    harness
        .state_mut()
        .workbench
        .document_mut()
        .clear_selection();
    harness.run();
    let before = steps(&harness);
    run(&mut harness, CommandId::Unwrap);
    assert_eq!(steps(&harness), before);
    assert!(note(&harness).contains("select the objects"));
}

#[test]
fn the_uv_menu_has_the_tools_and_remembered_switches() {
    let mut harness = fresh();
    plane(&mut harness);
    super::tests::uv_group(&mut harness, super::UV_LAY_OUT_MENU);
    for label in ["Unwrap", "Relax", "Straighten"] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
    harness.key_press(egui::Key::Escape);
    harness.run();
    // The switches are in UV → Settings → Unwrapping (decision 0110).
    super::tests::uv_group(&mut harness, super::UV_SETTINGS_MENU);
    harness
        .get_by_label_contains(super::automation::UNWRAP_SETTINGS_LABEL)
        .hover();
    harness.run();
    for label in [
        super::unwrapping::LIVE_UNWRAP_LABEL,
        super::unwrapping::STRAIGHT_STRIPS_LABEL,
    ] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
    harness
        .get_by_label(super::unwrapping::LIVE_UNWRAP_LABEL)
        .click();
    harness.run();
    let settings = harness.state().workbench.uv_settings();
    assert!(!settings.live_unwrap);
    assert!(settings.straighten_strips);
    // Remembered settings come back.
    let back = Workbench::new(super::tests::info(), None).with_uv_settings(UvSettings {
        live_unwrap: false,
        straighten_strips: false,
        ..UvSettings::default()
    });
    assert!(!back.uv_settings().straighten_strips);
}

// ------------------------------------------------ the space between pieces ---

#[test]
fn the_standard_gap_is_what_the_export_paints_and_a_chosen_one_stays() {
    use crate::settings::pages::uvs::PADDING;
    assert_eq!(PADDING.standard, 16);
    assert_eq!(PADDING.standard, fileio::export::textures::STANDARD_PADDING);
    assert_eq!(crate::UvSettings::default().padding, 16);
    // Someone who chose keeps it; someone who never did gets the standard.
    let chosen: config::Settings = [("uvs.padding", "8")].into_iter().collect();
    assert_eq!(crate::InUse::of(&chosen).uv.padding, 8);
    let never = config::Settings::default();
    assert_eq!(crate::InUse::of(&never).uv.padding, 16);
    // A file from before each setting was on its own has every value, chosen
    // or not: 8 was the standard then.
    let from_blocks = |padding| {
        let mut places = crate::InUse::default();
        places.uv.padding = padding;
        crate::settings_in(places)
    };
    assert!(!from_blocks(8).is_changed(PADDING.id));
    assert_eq!(from_blocks(4).get(&PADDING), 4);
}

#[test]
fn small_textures_with_many_pieces_arent_mostly_gaps() {
    use super::unwrapping::gap_for;
    assert_eq!(gap_for(16, 300, 2048, 1), 16);
    assert_eq!(gap_for(16, 6, 256, 1), 16, "a cube's sides have room");
    assert_eq!(gap_for(16, 100, 256, 1), 8);
    assert_eq!(gap_for(16, 100, 512, 1), 16);
    assert_eq!(gap_for(16, 300, 512, 1), 8);
    assert_eq!(gap_for(16, 300, 512, 4), 16, "four tiles have room");
    // What a person chose is what they get.
    for chosen in [0, 1, 8, 15, 17, 256] {
        assert_eq!(gap_for(chosen, 10_000, 256, 1), chosen);
    }
    // Packed for real: never worse than it was, and the pieces keep a fair
    // share of the texture.
    let side = 0.05;
    let square = |i: usize| {
        let at = glam::Vec2::new((i % 20) as f32, (i / 20) as f32) * 0.06;
        let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
        uv::pack::Piece {
            polygons: vec![corners.map(|(x, y)| at + glam::Vec2::new(x, y)).to_vec()],
        }
    };
    let filled = |count: usize, size: u32, gap: u32| {
        let pieces: Vec<_> = (0..count).map(square).collect();
        let options = uv::pack::PackOptions {
            padding: gap as f32 / size as f32,
            cells: crate::workbench::PackQuality::Standard.cells(size, gap),
            ..Default::default()
        };
        let moves = uv::pack::pack(&pieces, &options).expect("they fit");
        let scale = moves[0].matrix2.determinant().abs();
        scale * side * side * count as f32
    };
    for (count, size) in [(28, 256), (100, 256), (110, 512), (300, 512)] {
        let gap = gap_for(16, count, size, 1);
        let share = filled(count, size, gap);
        assert!(share > 0.2, "{count} on {size}, {gap} px: {share}");
        if gap == 8 {
            assert_eq!(share, filled(count, size, 8), "as before");
        }
    }
}

#[test]
fn an_older_project_keeps_its_uvs_whatever_the_gap_is_now() {
    // A cube packed 8 px apart and saved then, opened with the new
    // standard: nothing lays it out again, and marking a seam with Unwrap
    // as seams change on moves only the pieces beside it, as it did.
    let uvs = |h: &H| {
        let doc = h.state().workbench.document();
        let id = doc.scene().children(None)[0];
        let mesh = doc.scene().evaluated(id).unwrap().mesh;
        mesh::uvs::UvLayout::of(&mesh).expect("UVs")
    };
    let with = |padding: u32| {
        let kept: config::Settings = [("uvs.padding", padding.to_string())].into_iter().collect();
        let bench = super::tests::with_a_cube(Workbench::new(super::tests::info(), None));
        let mut harness = super::tests::harness_for(bench.with_kept_settings(kept));
        harness.run();
        harness
    };
    let mut before = with(8);
    let id = before.state().workbench.document().scene().children(None)[0];
    let doc = before.state_mut().workbench.document_mut();
    doc.select_objects([id], None);
    before.state_mut().workbench.pack_here();
    before.run();
    let packed = uvs(&before);
    let bytes = fileio::project::to_bytes(before.state().workbench.document()).expect("saved");
    let mut marked = Vec::new();
    for padding in [8, 16] {
        let opened = fileio::project::from_bytes(&bytes).expect("opened");
        let mut harness = with(padding);
        assert!(harness.state().workbench.uv_settings.live_unwrap);
        harness
            .state_mut()
            .workbench
            .opened(opened, std::path::PathBuf::from("/old.avtl"));
        harness.run_steps(8);
        assert_eq!(uvs(&harness), packed, "opened with {padding}");
        // Nor does the check for baking tell it off.
        let problems = harness.state_mut().workbench.bake_problems();
        let close = |p: &super::baking::Problem| format!("{:?}", p.kind).starts_with("TooClose");
        assert!(!problems.iter().any(close), "{padding}");
        // The same seam, with either gap: the same UVs.
        let bench = &mut harness.state_mut().workbench;
        let mesh = bench.document().scene().evaluated(id).unwrap().mesh;
        let edge = mesh.topology().edges().next().expect("an edge");
        let op = bench.live_unwrap(&mesh, &[edge]).expect("it unwraps");
        let command = scene::Command::Record { id, operation: op };
        bench.document_mut().execute(command).unwrap();
        harness.run_steps(4);
        marked.push(uvs(&harness));
    }
    assert_eq!(marked[0], marked[1], "Unwrap as seams change minds no gap");
}
