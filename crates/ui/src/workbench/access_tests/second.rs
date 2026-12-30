//! The second look: the windows, settings and layers `places` doesn't open,
//! and words that are cut off, lie over each other or are too small, at
//! sizes a person with a larger interface has.

use super::super::id_clash_tests::settle;
use super::super::tests::{fresh, open_modifier};
use super::places::{ids, with_cube};
use super::tree::{FAULTS, Wrong, dump, faults, heard};
use super::{H, write_out};
use crate::palette::Mode;
use crate::panel::Panel;
use egui::{Key, Modifiers, Shape, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// The sizes looked at, in points: as it opens; a full HD window half the
/// screen wide at 125%; the smallest; and 1440 x 900 at 175% and 200%.
const SIZES: [[f32; 2]; 5] = [
    [1440.0, 900.0],
    [1152.0, 720.0],
    [960.0, 600.0],
    [823.0, 514.0],
    [720.0, 450.0],
];

/// Every place `places` leaves out, one after another.
pub(super) fn more(mut look: impl FnMut(&str, &mut H, Option<BTreeSet<u64>>)) {
    // Modifiers that need another object.
    let (mut h, shape, curve, plane) = super::super::wrap_tests::cube_curve_and_plane();
    super::super::wrap_tests::pick_in_order(&mut h, shape, curve);
    super::super::wrap_tests::click(&mut h, "Bend along curve");
    open_modifier(&mut h, shape, 0);
    h.run_steps(3);
    look("Modifier, Bend along curve, with its curve", &mut h, None);
    let (mut h, shape, _, _) = super::super::wrap_tests::cube_curve_and_plane();
    super::super::wrap_tests::pick_in_order(&mut h, shape, plane);
    super::super::wrap_tests::click(&mut h, "Shrinkwrap onto");
    open_modifier(&mut h, shape, 0);
    h.run_steps(3);
    look("Modifier, Shrinkwrap, with its target", &mut h, None);
    let (mut h, surface, shape) = super::super::scatter_tests::cube_and_sphere();
    super::super::wrap_tests::pick_in_order(&mut h, surface, shape);
    super::super::wrap_tests::click(&mut h, "Scatter onto surface");
    open_modifier(&mut h, surface, 0);
    settle(&mut h);
    look("Modifier, Scatter, with its shape", &mut h, None);

    // Curves: a line, a sweep, a lathe, and their points.
    let (mut h, _, curve, _) = super::super::wrap_tests::cube_curve_and_plane();
    h.state_mut()
        .workbench
        .document_mut()
        .set_selection([curve]);
    h.run_steps(4);
    look("Curve, a circle", &mut h, None);
    for (name, solid) in [
        ("sweep", scene::CurveSolid::Sweep(scene::Sweep::default())),
        ("lathe", scene::CurveSolid::Lathe(Default::default())),
    ] {
        let _ = h
            .state_mut()
            .workbench
            .document_mut()
            .execute(scene::Command::SetCurveSolid {
                ids: vec![curve],
                solid,
            });
        settle(&mut h);
        look(&format!("Curve, {name}"), &mut h, None);
    }
    h.state_mut().workbench.mode = Mode::Points;
    h.run_steps(4);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(4);
    look("Curve, its points", &mut h, None);

    // Collision, each way.
    for collision in [
        scene::Collision::Mesh,
        scene::Collision::Convex,
        scene::Collision::Parts,
        scene::Collision::Box,
    ] {
        let mut h = with_cube(Mode::Model);
        let id = h.state().workbench.document().scene().walk()[0].0;
        let _ = h
            .state_mut()
            .workbench
            .document_mut()
            .execute(scene::Command::SetCollision {
                ids: vec![id],
                collision,
            });
        settle(&mut h);
        look(&format!("Collision, {}", collision.name()), &mut h, None);
    }

    // A lattice cage chosen, and edges chosen (crease rows).
    let mut h = with_cube(Mode::Model);
    let id = h.state().workbench.document().scene().walk()[0].0;
    let _ = h
        .state_mut()
        .workbench
        .document_mut()
        .execute(scene::Command::AddLattice {
            ids: vec![id],
            divisions: [3, 3, 3],
        });
    settle(&mut h);
    look("Lattice cage chosen", &mut h, None);

    // Every kind of paint layer, each chosen in turn.
    let mut h = super::super::merge_tests::three_layers();
    let layers = every_layer();
    let mut set = paint::TextureSet::new(128).unwrap();
    set.layers = layers;
    let names: Vec<String> = set.layers.iter().map(|l| l.name.clone()).collect();
    let given = h
        .state_mut()
        .workbench
        .document_mut()
        .execute(scene::Command::SetTextureSet {
            material: "Default".into(),
            set: Some(set),
        });
    assert!(given.is_ok(), "{given:?}");
    settle(&mut h);
    for (i, name) in names.iter().enumerate() {
        h.state_mut()
            .workbench
            .paint_layers
            .choose("Default", vec![i], false);
        h.run_steps(4);
        look(&format!("Paint layer, {}", name), &mut h, None);
    }
    let before = ids(&h);
    if let Some(node) = h.query_all_by_label("···").next() {
        node.click_accesskit();
    }
    h.run_steps(4);
    look("Paint layers, ··· menu", &mut h, Some(before));

    // The questions `places` leaves out.
    let mut h = super::super::merge_tests::three_layers();
    let before = ids(&h);
    super::super::paint_layers_tests::press(&mut h, "Merge down");
    h.run_steps(4);
    look("Window, Merge down", &mut h, Some(before));

    let mut h = super::super::sculpt_tests::sculpting();
    super::super::sculpt_remesh_tests::voxel(&mut h, 0.1);
    let before = ids(&h);
    super::super::sculpt_remesh_tests::press_ctrl_r(&mut h);
    h.run_steps(4);
    look("Window, Remesh into a heavy shape", &mut h, Some(before));

    let mut h = super::super::modelling_tests::bevel_ready(
        Key::Num2,
        super::super::modelling_tests::top_right_edge,
    );
    h.state_mut()
        .workbench
        .set_tool(crate::transforming::Tool::Select);
    h.run_steps(2);
    let before = ids(&h);
    h.key_press(Key::Backspace);
    h.run_steps(4);
    look(
        "Window, Dissolve across a sharp corner",
        &mut h,
        Some(before),
    );

    let (mut h, _) = super::super::kept_paint_tests::painted_pair();
    super::super::unwrap_history::tests::unwrap(&mut h);
    let id = super::super::unwrap_history::tests::versions(&h)
        .last()
        .unwrap()
        .id;
    let before = ids(&h);
    super::super::unwrap_history::tests::w(&mut h).ask_to_go_back(id);
    h.run_steps(4);
    look("Window, Go back to this unwrap", &mut h, Some(before));

    let mut h = with_cube(Mode::Model);
    let before = ids(&h);
    h.state_mut().workbench.scripts.asking_key = Some(crate::script_commands::KeyAsk {
        key: crate::script_commands::CommandKey {
            file: "a.lsc".into(),
            command: Some("make".into()),
            project: false,
        },
        name: "Make a chair".into(),
        refused: Some("S is the Scale tool's key.".into()),
    });
    h.run_steps(4);
    look("Window, Give a key", &mut h, Some(before));

    // The project's scripts: the bar that stays.
    // (Made by the running app in the notes: `trust_bar` needs a project.)

    // Making a box of your own, the painting tools of a box.
    let mut h = super::super::material_mode_tests::page();
    h.state_mut().workbench.material().canvas.selected =
        [matgraph::BoxId(1), matgraph::BoxId(2)].into();
    h.run_steps(2);
    let before = ids(&h);
    {
        let bench = &mut h.state_mut().workbench;
        let doc = bench.document.clone();
        let mut note = None;
        bench.material().start_making(&doc, &mut note);
    }
    h.run_steps(4);
    look("Window, Make your own box", &mut h, Some(before));

    // Pop-ups the app opens itself.
    for (mode, label) in [
        (Mode::Model, "Shading"),
        (Mode::Model, "Navigation controls"),
        (Mode::Model, "Symmetry settings"),
        (Mode::Model, "Select tools"),
        (Mode::Paint, "Brush colour"),
        (Mode::Paint, "Brush"),
        (Mode::Sculpt, "Brush"),
    ] {
        let mut h = with_cube(mode);
        let before = ids(&h);
        let found = h
            .query_all_by_label_contains(label)
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button);
        if let Some(node) = found {
            node.click();
        }
        h.run_steps(5);
        look(
            &format!("Pop-up, {label} in {}", mode.name()),
            &mut h,
            Some(before),
        );
    }

    // Unwrap History beside the UVs.
    let (mut h, _) = super::super::kept_paint_tests::painted_pair();
    super::super::unwrap_history::tests::unwrap(&mut h);
    h.state_mut()
        .workbench
        .switch_layout(super::super::LayoutChoice::UvEdit);
    h.run_steps(4);
    look("UV Edit with two objects", &mut h, None);
}

/// One layer of each kind there is.
fn every_layer() -> Vec<paint::Layer> {
    use paint::Layer;
    let side = 128;
    let pixels = || {
        let mut one = paint::TextureSet::new(side).unwrap();
        one.layers = vec![];
        paint::Image::new(side).unwrap()
    };
    let made = |name: &str, change: &dyn Fn(&mut Layer)| {
        let mut layer = Layer::paint(name, pixels());
        change(&mut layer);
        layer
    };
    let mut masked = Layer::fill("Fill with a mask", [90, 120, 60, 255]);
    masked.mask = paint::Mask::new(side, true);
    let mut hidden = Layer::fill("Hidden and clipped", [90, 120, 60, 255]);
    hidden.visible = false;
    hidden.clipped = true;
    vec![
        made("Painted", &|_| {}),
        masked,
        hidden,
        made("Gradient", &|l| l.gradient = Some(Default::default())),
        made("Light and shade", &|l| {
            l.lighting = Some(Default::default())
        }),
        made("Material", &|l| {
            l.material = Some(paint::MaterialFill::of(paint::MaterialKind::Metal))
        }),
        made("Seam blend", &|l| l.seam_blend = Some(Default::default())),
        Layer::change("Colour change", Default::default()),
        Layer::group(
            "Group with a layer in it",
            vec![Layer::fill("Inside", [10, 10, 10, 255])],
        ),
    ]
}

/// What is wrong with the words on screen now.
#[derive(Default)]
pub(super) struct Words {
    /// Cut at a side, by its clip or the window.
    pub(super) cut: BTreeSet<String>,
    /// The same, with where the whole of each would be, and its clip.
    pub(super) cut_at: Vec<(String, egui::Rect, egui::Rect)>,
    /// Shortened with "…".
    short: BTreeSet<String>,
    /// Two texts over each other.
    over: BTreeSet<String>,
    /// The same, with where they meet.
    pub(super) over_at: Vec<(String, egui::Rect)>,
    /// The size of every text under 12 points.
    small: BTreeMap<String, String>,
}

pub(super) fn words(h: &H, size: [f32; 2]) -> Words {
    let mut out = Words::default();
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    let mut flat: Vec<(egui::Rect, Shape)> = Vec::new();
    fn walk(clip: egui::Rect, shape: &Shape, flat: &mut Vec<(egui::Rect, Shape)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| walk(clip, s, flat)),
            other => flat.push((clip, other.clone())),
        }
    }
    for clipped in &h.output().shapes {
        walk(clipped.clip_rect, &clipped.shape, &mut flat);
    }
    let mut seen: Vec<(usize, egui::Rect, String)> = Vec::new();
    for (i, (clip, shape)) in flat.iter().enumerate() {
        let Shape::Text(text) = shape else { continue };
        let said = text.galley.text().replace('\n', " / ");
        if said.trim().is_empty() {
            continue;
        }
        let whole = text.galley.mesh_bounds.translate(text.pos.to_vec2());
        let shown = whole.intersect(*clip).intersect(window);
        if shown.width() < 1.0 || shown.height() < 3.0 {
            // Scrolled away, or wholly beside the window.
            if !window.intersects(whole)
                && clip.height() > 1.0
                && window.y_range().contains(whole.center().y)
            {
                let line = format!("beside the window: {said}");
                out.cut_at.push((line.clone(), whole, *clip));
                out.cut.insert(line);
            }
            continue;
        }
        if whole.width() - shown.width() > 2.0 {
            let line = format!("{said} ({:.0} of {:.0} wide)", shown.width(), whole.width());
            out.cut_at.push((line.clone(), whole, *clip));
            out.cut.insert(line);
        }
        if text.galley.elided {
            out.short.insert(said.clone());
        }
        for section in &text.galley.job.sections {
            let size = section.format.font_id.size;
            if size < 11.95 {
                out.small
                    .entry(format!("{size:.1}"))
                    .or_insert_with(|| said.chars().take(40).collect());
            }
        }
        // (Line by line: words that wrap may begin beside something.)
        for row in &text.galley.rows {
            let line = row.rect_without_leading_space();
            let line = line.translate(text.pos.to_vec2()).intersect(shown);
            seen.push((i, line, said.clone()));
        }
    }
    for (a, (i, one, said)) in seen.iter().enumerate() {
        for (j, two, other) in &seen[a + 1..] {
            let both = one.intersect(*two);
            if both.width() < 4.0 || both.height() < 4.0 || said == other {
                continue;
            }
            // Something solid drawn between them hides the first.
            let hidden = flat[*i..*j].iter().any(|(clip, s)| {
                matches!(s, Shape::Rect(r) if r.fill.a() > 200
                    && r.rect.intersect(*clip).expand(1.0).contains_rect(both))
            });
            if !hidden {
                let line = format!("{said} | {other}");
                out.over_at.push((line.clone(), both));
                out.over.insert(line);
            }
        }
    }
    out
}

fn picture(h: &mut H, name: &str) {
    let Some(folder) = std::env::var_os("ACCESS_OUT") else {
        return;
    };
    let file = std::path::PathBuf::from(folder).join(format!("{name}.png"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    match h.render() {
        Ok(image) => image.save(file).unwrap(),
        Err(why) => eprintln!("{name}: {why}"),
    }
}

/// Looks at one place at every size, and writes down what it finds.
fn sizes(h: &mut H, name: &str, table: &mut String, pictures: &[usize]) {
    crate::theme::apply(&h.ctx);
    for (i, size) in SIZES.iter().enumerate() {
        h.set_size(vec2(size[0], size[1]));
        h.run_steps(3);
        let found = words(h, *size);
        for (kind, list) in [
            ("cut", &found.cut),
            ("short", &found.short),
            ("over", &found.over),
        ] {
            for line in list {
                let _ = writeln!(table, "{name}\t{}x{}\t{kind}\t{line}", size[0], size[1]);
            }
        }
        if i == 0 {
            for (points, said) in &found.small {
                let _ = writeln!(
                    table,
                    "{name}\t{}x{}\tsmall {points}\t{said}",
                    size[0], size[1]
                );
            }
        }
        if pictures.contains(&i) {
            picture(h, &format!("pictures/{name} {}", size[0]));
        }
    }
    h.set_size(vec2(SIZES[0][0], SIZES[0][1]));
    h.run_steps(2);
}

#[test]
#[ignore = "writes what else there is, to look at (ACCESS_OUT)"]
fn the_places_left_out() {
    let mut list = String::new();
    let mut table = String::new();
    more(|name, h, new_only| {
        let mut all = heard(h);
        if let Some(before) = &new_only {
            all.retain(|x| !before.contains(&x.id));
        }
        write_out(&format!("tree/{name}.txt"), &dump(&all));
        let wrong = faults(&all);
        for fault in FAULTS {
            for (_, x) in wrong.iter().filter(|(f, _)| *f == fault) {
                let _ = writeln!(
                    list,
                    "{name}\t{fault:?}\t{:?}\t{}\t{}",
                    x.role, x.name, x.inside
                );
            }
        }
        sizes(h, name, &mut table, &[0, 2, 4]);
    });
    write_out("faults.tsv", &list);
    write_out("words.tsv", &table);
}

/// What `places` leaves out has names, kinds, values and reasons too.
#[test]
fn the_rest_has_a_name_a_kind_and_a_value() {
    let mut wrong = Wrong::default();
    more(|name, h, _| wrong.look(name, h));
    wrong.none();
}

/// So has all that holds more once something is in it: a scripts library,
/// a drawing, a reference picture, several projects.
#[test]
fn what_holds_more_has_a_name_a_kind_and_a_value() {
    use crate::text::tr;
    let mut wrong = Wrong::default();

    // Every page of the settings.
    let mut h = with_cube(Mode::Model);
    let pages = crate::settings::pages::all().map(|p| p.page);
    let pages: Vec<_> = pages
        .chain([crate::settings::pages::Page::Project])
        .collect();
    for page in pages {
        h.state_mut().workbench.settings.open_page(page);
        h.run_steps(4);
        wrong.look(&format!("Settings, {page:?}"), &h);
    }

    // The bar that stays, and a problem to report.
    let mut h = with_cube(Mode::Model);
    h.state_mut().workbench.save_failed("the disk is full");
    h.run_steps(3);
    wrong.look("The bar at the top", &h);
    h.state_mut().workbench.start_report();
    h.run_steps(4);
    wrong.look("Window, Report a problem", &h);

    // Scripts: some in the library, one open in the editor.
    let files = [("cubes.lsc", "print(1);"), ("tables.lsc", "print(2);")];
    let (mut h, folder) = super::super::script_commands_tests::with_library("names", &files);
    crate::layout::show_tab(&mut h.state_mut().workbench.dock, Panel::Scripts);
    h.run_steps(4);
    wrong.look("Scripts, a library", &h);
    h.state_mut().workbench.scripts.manager.open = true;
    h.run_steps(4);
    wrong.look("Scripts, the manager", &h);
    h.state_mut().workbench.scripts.manager.open = false;
    if let Some(edit) = h.query_all_by_label(tr("Edit")).last() {
        edit.click_accesskit();
    }
    h.run_steps(4);
    wrong.look("Scripts, one being edited", &h);
    let _ = std::fs::remove_dir_all(folder);

    // A drawing with a chosen piece.
    let mut h = super::super::material_shape_tests::canvas_page();
    super::super::material_shape_tests::with_square(&mut h);
    let piece = super::super::material_shape_tests::drawing(&h).pieces()[0].id;
    super::super::material_shape_tests::shape(&mut h).selected = [piece].into();
    h.run_steps(4);
    wrong.look("Shape canvas, a piece chosen", &h);

    // The painter: each tool, each with every section open, and a picture
    // to paint by.
    let mut h = super::super::reference_tests::with_reference();
    for tool in crate::paint_tools::PaintToolButton::ALL {
        let bench = &mut h.state_mut().workbench;
        let mut hands = bench.paint_hands();
        tool.choose(&mut bench.attributes.brush, &mut hands);
        bench.set_paint_hands(hands);
        h.run_steps(3);
        wrong.look(&format!("Painting, {tool:?}"), &h);
    }

    // The sculpting brushes.
    let mut h = with_cube(Mode::Sculpt);
    for brush in sculpt::BrushKind::ALL {
        h.state_mut().workbench.attributes.sculpt.brush = brush;
        h.run_steps(2);
        wrong.look(&format!("Sculpting, {}", brush.name()), &h);
    }

    // Four views, and every kind of shape.
    let mut h = with_cube(Mode::Model);
    h.state_mut().workbench.viewport.options_mut().four_views = true;
    h.run_steps(3);
    wrong.look("Four views", &h);
    h.state_mut().workbench.viewport.options_mut().four_views = false;
    for kind in scene::PrimitiveKind::ALL {
        let bench = &mut h.state_mut().workbench;
        let made = scene::Command::Create(scene::ObjectKind::Primitive(kind.standard()));
        bench.document_mut().execute(made).unwrap();
        h.run_steps(3);
        wrong.look(&format!("Shape, {kind:?}"), &h);
    }

    // A trim sheet with rows, and Unwrap History beside the UVs.
    let mut h = with_cube(Mode::Uv);
    let bench = &mut h.state_mut().workbench;
    let sheet = scene::TrimSheet::even(4);
    bench
        .document_mut()
        .execute(scene::Command::SetTrim(sheet))
        .unwrap();
    bench.uv_editor.open_history(true);
    h.run_steps(4);
    wrong.look("UV Edit, a trim sheet and the history", &h);
    let list = super::super::menu_lists::MenuList::ALL;
    let trim = list.into_iter().find(|l| l.info().name == tr("Trim sheet"));
    h.state_mut().workbench.open_menu_list(trim.unwrap());
    h.run_steps(4);
    wrong.look("List, Trim sheet with rows", &h);

    // Several projects.
    let mut h = crate::scene_tabs::tests::harness();
    crate::scene_tabs::tests::new_tab(&mut h);
    h.run_steps(3);
    wrong.look("Two projects", &h);
    wrong.none();
}

/// Every kind of box: each setting has the name of its row.
#[test]
fn every_box_has_a_name_a_kind_and_a_value() {
    let mut wrong = Wrong::default();
    boxes(|kind, h| {
        h.run_steps(1);
        wrong.look(&format!("Material box, {kind}"), h);
    });
    wrong.none();
}

/// A panel, a window or a pop-up that comes later is walked through as well:
/// each file that makes a window stands here, with where it is opened.
#[test]
fn no_window_is_left_out() {
    const OPENED: [&str; 28] = [
        // `places::WINDOWS` and the lists of `places::each`.
        "autosave.rs",
        "workbench.rs",
        "material/library.rs",
        "material/starters.rs",
        "workbench/material_renaming.rs",
        "workbench/path_entry.rs",
        "workbench/baker.rs",
        "workbench/updating.rs",
        "workbench/aligning.rs",
        "workbench/files.rs",
        "workbench/exporting/window.rs",
        "workbench/sculpting.rs",
        "workbench/script_manager.rs",
        "workbench/baking.rs",
        "workbench/menu_lists.rs",
        "workbench/look_wrong.rs",
        "workbench/script_sharing.rs",
        "workbench/auto_unwrap.rs",
        // `more`.
        "paint_layers/merging.rs",
        "material/own_boxes.rs",
        "workbench/unwrap_history.rs",
        "workbench/sculpt_remeshing.rs",
        "workbench/cleaning.rs",
        // Here above.
        "workbench/reporting.rs",
        // Before the app itself is there, or while it closes: built from the
        // same parts, with nothing but buttons.
        "splash.rs",
        "scene_tabs/quitting.rs",
        // The shared parts themselves.
        "dialog.rs",
        "settings/restoring.rs",
    ];
    let mut found = Vec::new();
    for (path, text) in crate::text_checks::sources() {
        let path = path.to_string_lossy().replace('\\', "/");
        let known = OPENED
            .iter()
            .any(|file| path.ends_with(&format!("src/{file}")));
        // (This file isn't one of them, though it speaks of it.)
        if text.contains("Dialog::new(") && !known && !path.contains("access_tests") {
            found.push(path);
        }
    }
    assert!(
        found.is_empty(),
        "open these windows in access_tests, so that what is in them is checked too: {found:?}"
    );
}

/// Shows every kind of box in the material graph, its settings in
/// Attributes.
fn boxes(mut look: impl FnMut(&str, &mut H)) {
    use matgraph::{BoxId, GraphEdit, Registry};
    let kinds: Vec<String> = Registry::standard()
        .iter()
        .map(|b| b.info().id.to_string())
        .collect();
    let mut h = super::super::material_mode_tests::page();
    for kind in &kinds {
        let mut graph = matgraph::Graph::new("One");
        let edit = GraphEdit::AddBox {
            kind: kind.as_str().into(),
            at: glam::Vec2::ZERO,
        };
        if graph.apply(Registry::standard(), &edit).is_err() {
            continue;
        }
        let bench = &mut h.state_mut().workbench;
        bench
            .document_mut()
            .execute(scene::Command::AddGraph(graph))
            .unwrap();
        let id = bench.document().scene().graphs().iter().last().unwrap().0;
        bench.material().show_graph(Some(id));
        bench.material().canvas.selected = [BoxId(1)].into();
        h.run_steps(3);
        look(kind, &mut h);
        h.state_mut().workbench.document_mut().undo();
        h.run_steps(2);
    }
}

#[test]
#[ignore = "writes every box's settings, to look at (ACCESS_OUT)"]
fn the_settings_of_every_box() {
    let mut list = String::new();
    let mut table = String::new();
    let mut n = 0;
    boxes(|kind, h| {
        let all = heard(h);
        write_out(&format!("boxes/{kind}.txt"), &dump(&all));
        for (fault, x) in faults(&all) {
            if x.rect.min.x > 900.0 {
                let _ = writeln!(
                    list,
                    "{kind}\t{fault:?}\t{:?}\t{}\t{}",
                    x.role, x.name, x.inside
                );
            }
        }
        for size in [[1440.0_f32, 900.0_f32], [960.0, 600.0]] {
            h.set_size(vec2(size[0], size[1]));
            h.run_steps(2);
            let found = words(h, size);
            for (what, lines) in [("cut", &found.cut), ("over", &found.over)] {
                for line in lines {
                    let _ = writeln!(table, "{kind}\t{}\t{what}\t{line}", size[0]);
                }
            }
        }
        h.set_size(vec2(1440.0, 900.0));
        h.run_steps(2);
        if n % 9 == 0 {
            picture(h, &format!("pictures/box {kind}"));
        }
        n += 1;
    });
    write_out("box-faults.tsv", &list);
    write_out("box-words.tsv", &table);
}

/// Every icon with its name, at the size it is drawn on the palette and
/// four times as large.
#[test]
#[ignore = "draws every icon, to look at (ACCESS_OUT)"]
fn every_icon() {
    let mut h = egui_kittest::Harness::builder()
        .with_size([1500.0, 1500.0])
        .build_ui(|ui| {
            crate::theme::apply(ui.ctx());
            let painter = ui.painter().clone();
            for (i, icon) in crate::icons::ALL.iter().enumerate() {
                let at = egui::pos2((i % 15) as f32 * 100.0 + 8.0, (i / 15) as f32 * 122.0 + 6.0);
                crate::icons::paint(
                    &painter,
                    egui::Rect::from_min_size(at, vec2(20.0, 20.0)),
                    *icon,
                    crate::theme::TEXT,
                );
                crate::icons::paint(
                    &painter,
                    egui::Rect::from_min_size(at + vec2(24.0, 0.0), vec2(60.0, 60.0)),
                    *icon,
                    crate::theme::TEXT,
                );
                painter.text(
                    at + vec2(0.0, 66.0),
                    egui::Align2::LEFT_TOP,
                    format!("{icon:?}").replace("SculptBrush", "Sculpt"),
                    egui::FontId::proportional(11.0),
                    crate::theme::TEXT_WEAK,
                );
            }
        });
    h.run();
    if let Some(folder) = std::env::var_os("ACCESS_OUT") {
        let file = std::path::PathBuf::from(folder).join("icons.png");
        h.render().unwrap().save(file).unwrap();
    }
}

/// Where the panels not in the first pictures end up when they are shown.
#[test]
#[ignore = "writes the Levels panel's words (ACCESS_OUT)"]
fn levels_with_levels() {
    let mut h = fresh();
    super::super::id_clash_tests::rich_cube(&mut h);
    crate::layout::show_tab(&mut h.state_mut().workbench.dock, Panel::Levels);
    let mut table = String::new();
    sizes(&mut h, "Levels", &mut table, &[0, 2, 4]);
    write_out("levels.tsv", &table);
}
