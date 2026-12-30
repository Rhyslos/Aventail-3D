//! Every value the app keeps, whichever it is: these need no change when a
//! setting is added.

use super::*;
use crate::script_commands::{CommandKey, SavedKey, SavedKeyName, SavedMoment, SavedValue};
use crate::script_sharing::{Approval, SavedAsk, ScriptId};
use crate::selecting::SelectKeys;
use crate::tool_menu::ToolMenuStyle;
use crate::transforming::{Axes, SnapSettings};
use crate::viewport::*;
use crate::workbench::{AutoSteps, PackQuality, PlayerChoice, SeamHiding, UnwrapWay};
use std::collections::BTreeSet;

/// Every value as something else than it comes. Each struct is written out
/// whole, so a field added to one doesn't compile until it is here, and
/// then [`nothing_the_app_keeps_is_forgotten`] asks for its line in the
/// pages.
pub(crate) fn all_changed() -> InUse {
    let command = CommandKey {
        file: "rope.rhai".into(),
        command: Some("Make a rope".into()),
        project: false,
    };
    let script = ScriptId::Library("rope.rhai".into());
    InUse {
        view: ViewOptions {
            grid_detail: GridDetail::TenCentimetres,
            legacy_fine_grid: false,
            navigation: tools::NavigationSettings {
                scheme: tools::Scheme::AltMouse,
                alt_everywhere: false,
                invert_orbit: true,
                around_cursor: false,
                show_pivot: false,
            },
            four_views: true,
            select_visible_only: false,
            select_keys: SelectKeys::CtrlFlips,
            snap: SnapSettings {
                on: true,
                ctrl_flips: false,
                grid: false,
                kit_grid: true,
                points: false,
                edges: false,
                polygons: false,
                angle: 30.0,
                scale: 0.3,
            },
            texture_lock: true,
            // Off at every start, so not kept.
            locked: [false; 3],
            axes: Axes::Object,
            hide_hard_edges: true,
            show_normals: true,
            show_collision: true,
            show_triangles: true,
            show_seams: true,
            show_bake_seams: true,
            checker_per_object: true,
            mip_level: 2,
            symmetry: Symmetry {
                axes: [false, true, false],
                offset: [0.1, 2.0, -3.5],
                weld_distance: 0.7,
            },
            dissolve_without_warning: true,
            shading: Shading::Wireframe,
            show_edges: true,
            paint_grid: true,
            surface: Surface::Stretch,
            paint_preview: PaintPreview::Toon,
            paint_tools_left: true,
            reference: crate::ReferencePlace {
                hidden: true,
                right: false,
                bottom: true,
                width: 200.0,
            },
            light_turn: 12.0,
            environment: Environment::Sky,
            exposure: 1.5,
            // Off at every start, so not kept.
            player_view: false,
            player: PlayerView {
                distance: 9.0,
                screen_height: 720,
                field_of_view: 90.0,
            },
            hide_cavity: true,
            soft_corners: true,
            keyboard: Some(crate::KeyboardLayout::German),
            flat_from_dice: true,
            high_contrast: true,
            check_for_updates: false,
            skipped_update: Some(7),
            leave_element_modes_when_empty: true,
            legacy_interface_size: None,
            steady_frames: SteadyFrames::Always,
            smoothing: Smoothing::Off,
            look: LookChoice::Custom,
            custom_look: SceneLook {
                top: [1, 2, 3],
                horizon: [4, 5, 6],
                bottom: [7, 8, 9],
                horizon_line: true,
                grid: [10, 11, 12],
                grid_strength: 1.1,
                main_light: 1.2,
                camera_light: 1.3,
                shine: 0.4,
                shadows: true,
                warmth: 0.5,
                finish: SceneLook::STANDARD.finish,
            },
            layout_switch: LayoutSwitch::SmallTabs,
            tab_placement: TabPlacement::OwnRow,
            open_in_new_tab: false,
            tab_sleep: TabSleep::Never,
        },
        accent: Accent::Olive,
        new_units: Units::Centimetres,
        undo_memory: UndoMemory::Unlimited,
        autosave: AutosaveSettings {
            on: false,
            minutes: 9,
            copies: 3,
        },
        tool_menu: ToolMenuSettings {
            style: ToolMenuStyle::List,
            show_keys: false,
            tap_to_open: false,
            quad_menu: false,
        },
        uv: UvSettings {
            live_unwrap: false,
            straighten_strips: false,
            padding: 3,
            rotate: false,
            stack: true,
            per_material: false,
            per_object: true,
            unwrap_method: UnwrapWay::KeepSizes,
            strip_angle: 11.0,
            seam_corner_angle: 44.0,
            seam_hard_edges: false,
            seam_balance: 0.9,
            seam_hiding: SeamHiding::Shortest,
            relax_steps: 5,
            pack_quality: PackQuality::Fast,
            budget_on: true,
            budget: 1.1,
            piece_budget: 1.2,
            piece_method: Some(UnwrapWay::Automatic),
            piece_strips: Some(true),
            piece_density: Some(64.0),
            grain: true,
            pack_region: Some([0.0, 0.0, 0.5, 0.5]),
            udim_tiles: 2,
            piece_group: 2,
            piece_grain: 3,
            piece_scale: 2.0,
            lightmap_size: 256,
            lightmap_padding: 2,
            auto_steps: AutoSteps {
                seams: false,
                unwrap: false,
                straighten: false,
                density: false,
                pack: false,
                lightmap: false,
            },
            player: PlayerChoice::TopDown,
            player_distance: 8.0,
            player_texture: true,
            wear_texture: true,
        },
        export: ExportSettings {
            preset: None,
            format: fileio::export::ExportFormat::Stl,
            units: fileio::export::FileUnits::Centimetres,
            up: fileio::export::UpAxis::Z,
            triangulate: false,
            lod_levels: true,
            lod_chosen: true,
            textures: fileio::export::textures::TextureFormat::Tga,
            padding: 4,
            packing: fileio::export::textures::ChannelPacking::Orm,
            green_down: true,
            crisp: true,
            print_units: fileio::stl::PrintUnits::Inches,
            merge: false,
        },
        scripts: ScriptSettings {
            time_seconds: 60,
            memory_mb: 512,
            palette: vec![command.clone()],
            keys: vec![(
                command.clone(),
                SavedKey {
                    key: SavedKeyName(egui::Key::K),
                    ctrl: true,
                    shift: true,
                    alt: false,
                },
            )],
            off: vec!["old.rhai".into()],
            values: vec![(command, vec![("a, (b)".into(), SavedValue::Int(7))])],
            approvals: vec![Approval {
                script: script.clone(),
                asks: vec![SavedAsk::ReadProject],
                folder: None,
            }],
            trusted: vec!["0".repeat(64)],
            moments: vec![(script, vec![SavedMoment::Opened])],
        },
        picture_shown: 0.8,
    }
}

/// The settings of [`all_changed`], and those kept in the settings alone.
pub(crate) fn all_chosen() -> Settings {
    let mut settings = settings_in(all_changed());
    settings.set(&pages::interface::SIZE, 110);
    settings.set(&pages::interface::SETTINGS_PAGE, pages::Page::Mouse);
    settings.set(
        &pages::interface::SETTINGS_PLACE,
        Some([10.0, 20.0, 700.0, 500.0]),
    );
    let opened = ["Mouse/Moving the view".to_string()].into();
    settings.set(&pages::interface::SETTINGS_OPENED, opened);
    settings.set(&pages::uvs::HISTORY_ON, false);
    settings.set(&pages::uvs::HISTORY_KEPT, 3);
    settings.set(&pages::painting::DECAL_SIZE, 0.5);
    settings
}

#[test]
fn the_standards_are_what_the_app_comes_with() {
    // The proof that keeping each on its own changes nothing.
    assert_eq!(InUse::of(&Settings::default()), InUse::default());
    assert_eq!(settings_in(InUse::default()), Settings::default());
}

#[test]
fn nothing_the_app_keeps_is_forgotten() {
    let settings = all_chosen();
    let chosen: BTreeSet<&str> = settings.texts().map(|(id, _)| id).collect();
    for held in all() {
        assert!(chosen.contains(held.id()), "{} isn't changed", held.id());
    }
    assert_eq!(chosen.len(), all().count());
    let again: Settings = settings.texts().collect();
    assert_eq!(InUse::of(&again), all_changed());
}

#[test]
fn each_has_an_id_and_a_name_of_its_own() {
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for held in all() {
        let id = held.id();
        assert!(ids.insert(id), "{id} is used twice");
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._".contains(c);
        assert!(id.contains('.') && id.chars().all(plain), "{id}");
        assert!(held.name().len() > 2, "{id} has no name");
        if held.in_window() {
            assert!(names.insert(held.name()), "{} is used twice", held.name());
        }
    }
    assert_eq!(name_to_tell("speed.undo_memory"), Some("Undo memory"));
    assert_eq!(name_to_tell("scripts.keys"), Some("Scripts"));
    assert_eq!(name_to_tell("export.preset"), None, "changes all the time");
    assert_eq!(name_to_tell("nothing.like_it"), None);
}

#[test]
fn each_that_cannot_be_read_costs_only_itself_and_stays() {
    let whole = all_chosen();
    for held in all() {
        for bad in ["Zebra", "", "((", "\u{1F993}"] {
            let texts = whole.texts();
            let damaged: Settings = texts
                .map(|(id, text)| (id, if id == held.id() { bad } else { text }))
                .collect();
            assert_eq!(unreadable(&damaged), [held.name()], "{}", held.id());
            // Used and kept again, the others are as they were, and the
            // bad one waits for a version that knows it.
            let places = InUse::of(&damaged);
            let mut again = damaged.clone();
            take(&mut again, &places);
            assert_eq!(again, damaged, "{}", held.id());
        }
    }
    assert!(unreadable(&whole).is_empty());
}

/// The source of the pages, without the tests.
fn sources(folder: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && !path.to_string_lossy().ends_with("tests.rs")
        {
            out.push((path.clone(), std::fs::read_to_string(&path).unwrap()));
        }
    }
}

#[test]
fn every_setting_described_is_listed_and_does_something() {
    let mut files = Vec::new();
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    sources(&src, &mut files);
    let (pages, rest): (Vec<_>, Vec<_>) = files
        .into_iter()
        .partition(|(path, _)| path.parent().is_some_and(|p| p.ends_with("pages")));
    let listed: String = pages.iter().map(|(_, text)| text.as_str()).collect();
    let mut described = 0;
    for (path, text) in &pages {
        let path = path.display();
        let plain = text.lines().filter(|l| l.contains(": Setting<"));
        let plain = plain.filter_map(|l| l.trim().strip_prefix("pub(crate) const "));
        let own_look = text.lines().filter_map(|l| {
            let (name, rest) = l.trim().split_once(": ")?;
            rest.contains("\"viewport.own_look.").then_some(name)
        });
        for name in plain.filter_map(|l| l.split(':').next()).chain(own_look) {
            if name.starts_with('$') {
                continue;
            }
            described += 1;
            let has = |kind: &str| {
                listed.match_indices(kind).any(|(at, _)| {
                    let inside = listed[at + kind.len()..].trim_start();
                    let path = inside.split([',', ')']).next().unwrap_or_default();
                    path.trim().rsplit("::").next() == Some(name)
                })
            };
            let kinds = ["at!(", "flipped!(", "own!(", "quiet!("];
            assert!(kinds.iter().any(|k| has(k)), "{path}: {name} isn't listed");
            if has("own!(") {
                let read = |t: &String| {
                    t.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .any(|word| word == name)
                };
                assert!(
                    rest.iter().any(|(_, t)| read(t)),
                    "{path}: nothing reads {name}"
                );
            }
        }
    }
    // The quiet three, and the skipped version, which has a button.
    let rows = pages::rows().count();
    assert_eq!(described, rows + 3 + 1);
}
