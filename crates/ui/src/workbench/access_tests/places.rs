//! Every place in the app that can be opened without a real window, one
//! after another, each with as much in it as possible.

use super::super::id_clash_tests::rich_cube;
use super::super::menu_lists::MenuList;
use super::super::tests::{empty, fresh, main_menu, open_modifier};
use super::super::{LayoutChoice, Workbench};
use super::{H, tree};
use crate::palette::Mode;
use crate::panel::Panel;
use crate::transforming::Tool;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::BTreeSet;

/// A place now open.
pub(super) struct Place<'h> {
    pub(super) name: &'h str,
    pub(super) harness: &'h mut H,
    /// What was there before it opened, for what opens over the window: only
    /// the rest is this place's.
    pub(super) new_only: Option<BTreeSet<u64>>,
}

/// Something that opens over the window: its name and how.
type Open = (&'static str, fn(&mut Workbench));

/// The windows and questions opened by the workbench's own state.
pub(super) const WINDOWS: [Open; 20] = [
    ("Settings", |w| w.open_settings()),
    ("Export", |w| w.exporting.open = true),
    ("Bake maps", |w| w.baker.open = true),
    ("Check for baking", |w| w.baking.open = true),
    ("Keys", |w| w.shortcuts.open = true),
    ("About", |w| w.about_open = true),
    (super::super::REPORT_ENTRY, Workbench::start_report),
    ("Script manager", |w| w.scripts.manager.open = true),
    ("Why does this look wrong", |w| w.look_wrong.open = true),
    ("Command search", |w| w.search.open()),
    ("Save changes", |w| {
        w.file.asking = Some(crate::project::Pending::Quit);
    }),
    ("The file has changed", |w| {
        w.file.changed = Some("/work/chair.avtl".into());
    }),
    ("A new version is ready", |w| {
        w.offer_update(super::super::UpdateOffer {
            build: 12,
            notes_url: "https://example.com".into(),
        });
        w.nothing_was_touched_for_a_minute();
    }),
    ("Recover unsaved work", |w| {
        w.offer_recovery(vec![crate::RecoveryOffer {
            folder: "/b/1".into(),
            project: Some("/work/chair.avtl".into()),
            held: None,
            copies: vec![crate::RecoveryCopy {
                path: "/b/1/copy-1.avtl".into(),
                saved: std::time::SystemTime::now(),
            }],
            left_out: false,
        }]);
    }),
    ("Type a path", |w| {
        w.file_window_missing(super::super::FilePurpose::OpenProject, None);
    }),
    ("Align", |w| {
        let first = w.document().scene().walk()[0].0;
        w.document_mut()
            .execute(scene::Command::Create(scene::ObjectKind::Primitive(
                scene::PrimitiveKind::Sphere.standard(),
            )))
            .unwrap();
        w.open_align(first);
    }),
    ("Auto-unwrap report", |w| {
        w.auto_report = Some(super::super::auto_unwrap::AutoReport {
            steps: Vec::new(),
            open: true,
        });
    }),
    ("A painted name", |w| {
        w.material_name_taken = Some(super::super::material_renaming::TakenName {
            id: w.document().scene().walk()[0].0,
            slot: 0,
            name: "Wood".into(),
            free: "Wood 2".into(),
            just_asked: true,
        });
    }),
    ("A script asks for files", |w| {
        w.scripts.asking_access = Some(crate::script_sharing::AccessAsk {
            script: crate::script_sharing::ScriptId::Library("a.lsc".into()),
            name: "A script".into(),
            asks: Vec::new(),
            folder: None,
            then: crate::script_sharing::Then::Nothing,
        });
    }),
    ("Sculpt under modifiers", |w| {
        let id = w.document().scene().walk()[0].0;
        w.sculpting.asking = Some(id);
        w.mode = Mode::Sculpt;
    }),
];

/// Everything in the tree now, to tell what a place adds.
pub(super) fn ids(harness: &H) -> BTreeSet<u64> {
    tree::heard(harness).into_iter().map(|h| h.id).collect()
}

/// A window with a cube chosen, in `mode`.
pub(in crate::workbench) fn with_cube(mode: Mode) -> H {
    let mut harness = fresh();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    let workbench = &mut harness.state_mut().workbench;
    workbench.document_mut().set_selection([cube]);
    match mode {
        Mode::Uv => workbench.switch_layout(LayoutChoice::UvEdit),
        Mode::Paint => workbench.switch_layout(LayoutChoice::Paint),
        Mode::Sculpt => workbench.switch_layout(LayoutChoice::Sculpt),
        _ => workbench.mode = mode,
    }
    harness.run_steps(6);
    harness
}

/// Opens every closed section, so what is folded away is seen too.
fn unfold(harness: &mut H) {
    harness
        .ctx
        .memory_mut(|m| m.set_everything_is_visible(true));
    harness.run_steps(3);
    // The rows stay open once drawn so; pop-ups close again.
    harness
        .ctx
        .memory_mut(|m| m.set_everything_is_visible(false));
}

/// Calls `look` at every place in turn.
pub(super) fn each(mut look: impl FnMut(Place<'_>)) {
    let mut at = |name: &str, harness: &mut H, new_only: Option<BTreeSet<u64>>| {
        look(Place {
            name,
            harness,
            new_only,
        });
    };
    let mut harness = empty();
    at("Start, nothing made", &mut harness, None);

    // The modes, with a shape and everything a shape can have.
    let mut harness = fresh();
    let id = rich_cube(&mut harness);
    at("Model, a shape with everything", &mut harness, None);
    unfold(&mut harness);
    at("Model, every section open", &mut harness, None);
    let modifiers = harness.state().workbench.document().scene().modifiers(id);
    for index in 0..modifiers.len() {
        let kind = harness.state().workbench.document().scene().modifiers(id)[index]
            .kind
            .name();
        open_modifier(&mut harness, id, index);
        harness.run_steps(2);
        at(&format!("Modifier, {kind}"), &mut harness, None);
    }
    for panel in [
        Panel::EditLayers,
        Panel::Levels,
        Panel::UvSettings,
        Panel::Scripts,
    ] {
        crate::layout::show_tab(&mut harness.state_mut().workbench.dock, panel);
        harness.run_steps(3);
        at(&format!("Panel, {}", panel.title()), &mut harness, None);
    }
    for mode in [Mode::Object, Mode::Points, Mode::Edges, Mode::Polygons] {
        let mut harness = with_cube(mode);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        harness.run_steps(3);
        at(&format!("Mode, {}", mode.name()), &mut harness, None);
        if mode == Mode::Object {
            continue;
        }
        for tool in [
            Tool::Extrude,
            Tool::Inset,
            Tool::Bevel,
            Tool::Groove,
            Tool::LoopCut,
            Tool::Slit,
            Tool::Bridge,
            Tool::Weld,
        ] {
            harness.state_mut().workbench.set_tool(tool);
            harness.run_steps(2);
            at(
                &format!("Tool, {} in {}", tool.name(), mode.name()),
                &mut harness,
                None,
            );
        }
    }

    // The other layouts.
    let mut harness = with_cube(Mode::Uv);
    at("UV Edit", &mut harness, None);
    crate::layout::show_tab(&mut harness.state_mut().workbench.dock, Panel::UvSettings);
    unfold(&mut harness);
    at("UV Edit, every section open", &mut harness, None);
    let mut harness = with_cube(Mode::Paint);
    at("Paint, no layers", &mut harness, None);
    for name in ["+ Fill", "+ Layer"] {
        if let Some(button) = harness.query_by_label(name) {
            button.click_accesskit();
        }
        harness.run_steps(4);
    }
    at("Paint, two layers", &mut harness, None);
    unfold(&mut harness);
    at("Paint, every section open", &mut harness, None);
    for (tab, name) in [
        (crate::colour_shelf::ShelfTab::Tips, "Tips"),
        (crate::colour_shelf::ShelfTab::Colours, "Colours"),
        (crate::colour_shelf::ShelfTab::Materials, "Materials"),
        (crate::colour_shelf::ShelfTab::SmartMasks, "Smart masks"),
        (crate::colour_shelf::ShelfTab::Stencils, "Stencils"),
    ] {
        harness.state_mut().workbench.shelf_tab = tab;
        harness.run_steps(3);
        at(&format!("Shelf, {name}"), &mut harness, None);
    }
    let mut harness = with_cube(Mode::Sculpt);
    at("Sculpt", &mut harness, None);
    unfold(&mut harness);
    at("Sculpt, every section open", &mut harness, None);

    // The Material mode: the graph, each box's settings, its canvases.
    let mut harness = super::super::material_mode_tests::page();
    at("Material graph", &mut harness, None);
    for number in 1..=5 {
        harness
            .state_mut()
            .workbench
            .material()
            .canvas
            .selected
            .clear();
        harness
            .state_mut()
            .workbench
            .material()
            .canvas
            .selected
            .insert(matgraph::BoxId(number));
        harness.run_steps(3);
        at(&format!("Material box {number}"), &mut harness, None);
    }
    let before = ids(&harness);
    harness.state_mut().workbench.material().starters_open = true;
    harness.run_steps(4);
    at("Starter graphs", &mut harness, Some(before));
    harness.state_mut().workbench.material().starters_open = false;
    harness.run_steps(3);
    let before = ids(&harness);
    if let Some(button) = harness.query_by_label("Library") {
        button.click_accesskit();
    }
    harness.run_steps(6);
    at("Library", &mut harness, Some(before));
    let mut harness = super::super::material_shape_tests::canvas_page();
    at("Shape canvas", &mut harness, None);
    let mut harness = super::super::box_painting_tests::view_page();
    at("Painting a box", &mut harness, None);

    // Windows, questions and what floats over the window.
    for (name, open) in WINDOWS {
        let mut harness = with_cube(Mode::Model);
        let before = ids(&harness);
        open(&mut harness.state_mut().workbench);
        harness.run_steps(5);
        at(&format!("Window, {name}"), &mut harness, Some(before));
    }
    let mut harness = with_cube(Mode::Model);
    let before = ids(&harness);
    harness.key_press(Key::B);
    harness.run_steps(3);
    at("Shape list", &mut harness, Some(before));
    let mut harness = with_cube(Mode::Polygons);
    let before = ids(&harness);
    harness.key_press(Key::E);
    harness.run_steps(3);
    at("Tool menu", &mut harness, Some(before));
    let mut harness = with_cube(Mode::Uv);
    for list in MenuList::ALL {
        let before = ids(&harness);
        harness.state_mut().workbench.open_menu_list(list);
        harness.run_steps(3);
        at(
            &format!("List, {}", list.info().name.replace('/', " ")),
            &mut harness,
            Some(before),
        );
        harness.key_press(Key::Escape);
        harness.run_steps(3);
    }

    // The menus a right click opens on a row.
    for (mode, row) in [
        (Mode::Model, "Cube"),
        (Mode::Paint, "Brush Soft round"),
        (Mode::Paint, "Layer Fill"),
    ] {
        let mut harness = with_cube(mode);
        if row == "Layer Fill" {
            if let Some(button) = harness.query_by_label("+ Fill") {
                button.click_accesskit();
            }
            harness.run_steps(4);
        }
        let before = ids(&harness);
        if let Some(node) = harness.query_all_by_label(row).next() {
            node.click_secondary();
        }
        harness.run_steps(4);
        at(&format!("Right click on {row}"), &mut harness, Some(before));
    }

    // The menus of the menu bar, each list inside opened in turn.
    let mut harness = with_cube(Mode::Model);
    for name in [
        "File", "Edit", "Create", "Modes", "Select", "Tools", "Mesh", "UV", "View", "Window",
        "Scripts", "Help",
    ] {
        let before = ids(&harness);
        main_menu(&harness, name).click_accesskit();
        harness.run_steps(4);
        let lists: Vec<u64> = tree::heard(&harness)
            .into_iter()
            .filter(|h| h.role == Role::Button && h.name.ends_with('⏵'))
            .map(|h| h.id)
            .collect();
        at(&format!("Menu, {name}"), &mut harness, Some(before.clone()));
        for id in lists {
            press(&harness, id);
            harness.run_steps(4);
            let label = tree::heard(&harness)
                .into_iter()
                .find(|h| h.id == id)
                .map_or_else(String::new, |h| h.name);
            let label = label.trim_end_matches('⏵').trim().replace('/', " ");
            at(
                &format!("Menu, {name}, {label}"),
                &mut harness,
                Some(before.clone()),
            );
            press(&harness, id);
            harness.run_steps(4);
        }
        harness.key_press(Key::Escape);
        harness.run_steps(4);
    }
}

/// Presses the thing `id`, as a screen reader's own command does.
pub(super) fn press(harness: &H, id: u64) {
    if let Some(node) = harness
        .root()
        .children_recursive()
        .find(|n| u64::from(n.accesskit_node().locate().0) == id)
    {
        node.click_accesskit();
    }
}
