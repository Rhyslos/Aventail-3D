//! The settings read at the start: today's file moved over value by value
//! (decision 0363), and every way a file can be damaged costs only what is
//! damaged (decision 0362).

use super::*;

/// A file of the form before each setting was on its own, written by the
/// app of 29 December 2026 with every value the app keeps changed, an axis
/// locked and the player view on.
const ALL_CHANGED: &str = include_str!("settings_all_changed_form_1.json");
/// One of an app that was hardly used, written before the interface's size
/// was a setting.
const DECEMBER: &str = include_str!("settings_of_december_2026.json");

/// What [`ALL_CHANGED`] holds, by hand.
const EXPECTED: &[(&str, &str)] = &[
    ("colours.accent", "PetrolBlue"),
    ("colours.high_contrast", "true"),
    ("export.crisp", "true"),
    ("export.format", "Obj"),
    ("export.green_down", "true"),
    ("export.lod_chosen", "true"),
    ("export.lod_levels", "true"),
    ("export.merge", "false"),
    ("export.packing", "UnityMask"),
    ("export.padding", "24"),
    ("export.preset", "Some(Unity)"),
    ("export.print_units", "Inches"),
    ("export.textures", "Tga"),
    ("export.triangulate", "false"),
    ("export.units", "Centimetres"),
    ("export.up", "Z"),
    ("general.ask_before_dissolving", "false"),
    ("general.look_for_updates", "false"),
    ("general.open_in_new_tab", "false"),
    ("general.skipped_update", "Some(391)"),
    ("general.tabs_sleep", "After30Minutes"),
    ("general.units_of_new_projects", "Centimetres"),
    ("interface.layout_switch", "SmallTabs"),
    ("interface.paint_tools_left", "true"),
    ("interface.quad_menu", "false"),
    ("interface.size", "125"),
    ("interface.tab_placement", "OwnRow"),
    ("interface.tap_opens_tool_menu", "false"),
    ("interface.tool_menu_keys", "false"),
    ("interface.tool_menu_look", "Outlined"),
    ("keys.drawn_keyboard", "Some(Norwegian)"),
    ("mouse.alt_everywhere", "false"),
    ("mouse.around_cursor", "false"),
    ("mouse.invert_orbit", "true"),
    ("mouse.scheme", "MiddleOrbits"),
    ("mouse.show_pivot", "false"),
    ("moving.axes", "Object"),
    ("moving.texture_lock", "true"),
    ("saving.backup_copies", "8"),
    ("saving.backup_minutes", "12"),
    ("saving.backups", "false"),
    (
        "scripts.approvals",
        "[(script:Library(\"rope.rhai\"),asks:[ReadProject])]",
    ),
    (
        "scripts.keys",
        "[((file:\"rope.rhai\",command:None),(key:\"K\",ctrl:true,shift:true,alt:false))]",
    ),
    ("scripts.memory_limit", "512"),
    (
        "scripts.moments",
        "[(Library(\"rope.rhai\"),[Opened,Exporting])]",
    ),
    ("scripts.off", "[\"old.rhai\"]"),
    (
        "scripts.palette",
        "[(file:\"rope.rhai\",command:Some(\"Make a rope\"))]",
    ),
    ("scripts.time_limit", "90"),
    (
        "scripts.trusted",
        "[\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"]",
    ),
    (
        "scripts.values",
        "[((file:\"rope.rhai\",command:None),[(\"turns\",Int(7)),(\"name\",Text(\"a, (b)\"))])]",
    ),
    ("selecting.keys", "CtrlFlips"),
    ("selecting.leave_when_empty", "true"),
    ("selecting.visible_only", "false"),
    ("snapping.angle", "22.5"),
    ("snapping.ctrl_flips", "false"),
    ("snapping.edges", "false"),
    ("snapping.grid", "false"),
    ("snapping.kit_grid", "true"),
    ("snapping.on", "true"),
    ("snapping.points", "false"),
    ("snapping.polygons", "false"),
    ("snapping.scale", "0.25"),
    ("speed.smooth_outlines", "Four"),
    ("speed.steady_frames", "Always"),
    ("speed.undo_memory", "Mb512"),
    ("symmetry.axes", "(false,true,true)"),
    ("symmetry.offset", "(1.5,-2.0,30.25)"),
    ("symmetry.weld_distance", "0.5"),
    ("uvs.auto_steps.density", "false"),
    ("uvs.auto_steps.lightmap", "false"),
    ("uvs.auto_steps.pack", "false"),
    ("uvs.auto_steps.seams", "false"),
    ("uvs.auto_steps.straighten", "false"),
    ("uvs.auto_steps.unwrap", "false"),
    ("uvs.budget", "3.5"),
    ("uvs.budget_on", "true"),
    ("uvs.grain", "true"),
    ("uvs.lightmap_padding", "6"),
    ("uvs.lightmap_size", "1024"),
    ("uvs.live_unwrap", "false"),
    ("uvs.pack_quality", "Best"),
    ("uvs.pack_region", "Some((0.0,0.25,0.5,1.0))"),
    ("uvs.padding", "12"),
    ("uvs.per_material", "false"),
    ("uvs.per_object", "true"),
    ("uvs.piece_budget", "2.25"),
    ("uvs.piece_density", "Some(256.0)"),
    ("uvs.piece_grain", "2"),
    ("uvs.piece_group", "3"),
    ("uvs.piece_method", "Some(KeepSizes)"),
    ("uvs.piece_scale", "0.5"),
    ("uvs.piece_strips", "Some(false)"),
    ("uvs.player", "FirstPerson"),
    ("uvs.player_distance", "1.75"),
    ("uvs.player_texture", "true"),
    ("uvs.relax_steps", "90"),
    ("uvs.rotate", "false"),
    ("uvs.seam_balance", "0.75"),
    ("uvs.seam_corner_angle", "55.0"),
    ("uvs.seam_hard_edges", "false"),
    ("uvs.seam_hiding", "Behind"),
    ("uvs.stack", "true"),
    ("uvs.straighten_strips", "false"),
    ("uvs.strip_angle", "31.0"),
    ("uvs.udim_tiles", "4"),
    ("uvs.unwrap_method", "AngleBased"),
    ("uvs.wear_texture", "true"),
    ("view.bake_seams", "true"),
    ("view.checker_per_object", "true"),
    ("view.edges", "true"),
    ("view.four_views", "true"),
    ("view.mip_level", "3"),
    ("view.paint_grid", "true"),
    ("view.paint_preview", "Realistic"),
    ("view.player.distance", "12.5"),
    ("view.player.field_of_view", "75.0"),
    ("view.player.screen_height", "2160"),
    ("view.preview.exposure", "-1.25"),
    ("view.preview.light_turn", "45.5"),
    ("view.preview.surroundings", "Sunset"),
    ("view.reference.bottom", "true"),
    ("view.reference.hidden", "true"),
    ("view.reference.right", "false"),
    ("view.reference.width", "321.5"),
    ("view.shading", "Wireframe"),
    ("view.surface", "NumberedChecker"),
    ("viewport.cavity", "false"),
    ("viewport.collision", "true"),
    ("viewport.flat_from_dice", "true"),
    ("viewport.grid", "HalfMetre"),
    ("viewport.hard_edges", "false"),
    ("viewport.look", "Custom"),
    ("viewport.normals", "true"),
    ("viewport.own_look.bottom", "(7,8,9)"),
    ("viewport.own_look.camera_light", "0.35"),
    ("viewport.own_look.grid", "(10,11,12)"),
    ("viewport.own_look.grid_strength", "1.7"),
    ("viewport.own_look.horizon", "(4,5,6)"),
    ("viewport.own_look.horizon_line", "true"),
    ("viewport.own_look.main_light", "0.9"),
    ("viewport.own_look.shadows", "true"),
    ("viewport.own_look.shine", "0.6"),
    ("viewport.own_look.top", "(1,2,3)"),
    ("viewport.own_look.warmth", "0.45"),
    ("viewport.seams", "true"),
    ("viewport.soft_corners", "true"),
    ("viewport.triangles", "true"),
];

fn file(text: &str) -> Values {
    Values(serde_json::from_str(text).unwrap())
}

/// What the app reads from `values`, and what it says.
fn read(values: &Values) -> (Remembered, Option<String>) {
    Remembered::read(Some(values), values.settings(), 1.0)
}

fn settings_from(values: &Values) -> Settings {
    read(values).0.settings
}

/// The app started with `values` and left at once: what it would save.
fn started_and_left(values: &Values) -> Values {
    let settings = settings_from(values);
    let bench = Workbench::new(crate::app_info(), None).with_kept_settings(settings);
    running::settings_of(&bench)
}

fn random(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed as usize
}

#[test]
fn a_file_from_before_is_moved_over_value_by_value() {
    let _one = crate::one_at_a_time();
    let old = file(ALL_CHANGED);
    assert!(old.settings().is_none());
    let (read_old, note) = read(&old);
    assert_eq!(note, None);
    let moved: Vec<_> = read_old.settings.texts().collect();
    for (moved, expected) in moved.iter().zip(EXPECTED) {
        assert_eq!(moved, expected);
    }
    assert_eq!(moved.len(), EXPECTED.len());
    // Used by the app, saved and read again, it is all there, in the new
    // form.
    let saved = started_and_left(&old);
    assert_eq!(settings_from(&saved), read_old.settings);
    assert_eq!(started_and_left(&saved), saved);
    for block in [blocks::VIEW, blocks::ACCENT, blocks::SCRIPTS] {
        assert!(!saved.0.contains_key(block), "{block}");
    }
    // Two traps are off at every start, as before (decision 0362).
    let view = InUse::of(&read_old.settings).view;
    assert_eq!(view.locked, [false; 3]);
    assert!(!view.player_view);
}

#[test]
fn a_hardly_used_app_keeps_only_what_was_chosen() {
    let _one = crate::one_at_a_time();
    let (read, note) = read(&file(DECEMBER));
    assert_eq!(note, None);
    assert!(read.layout.is_some());
    let texts: Vec<_> = read.settings.texts().collect();
    assert_eq!(texts, [("viewport.grid", "TenCentimetres")]);
}

#[test]
fn an_older_grid_choice_and_interface_scale_are_taken_over() {
    let _one = crate::one_at_a_time();
    let mut old = file(DECEMBER);
    old.0.insert(blocks::VIEW.into(), "(fine_grid:true)".into());
    let (read, _) = Remembered::read(Some(&old), None, 1.5);
    let texts: Vec<_> = read.settings.texts().collect();
    assert_eq!(
        texts,
        [
            ("interface.size", "150"),
            ("viewport.grid", "TenCentimetres")
        ]
    );
    // A size chosen since is not replaced by the drawing library's, before
    // the move or after it.
    let (read, _) = Remembered::read(Some(&file(ALL_CHANGED)), None, 1.5);
    assert_eq!(ui::interface_size::of(&read.settings), 125);
    let (read, _) = Remembered::read(None, Some(Settings::default()), 1.5);
    assert_eq!(ui::interface_size::of(&read.settings), 100);
}

#[test]
fn nothing_kept_yet_is_the_standard_and_nothing_to_say() {
    let _one = crate::one_at_a_time();
    for storage in [None, Some(&Values::default() as &dyn eframe::Storage)] {
        let (read, note) = Remembered::read(storage, None, 1.0);
        assert_eq!(note, None);
        assert_eq!(read.settings, Settings::default());
    }
}

#[test]
fn one_unknown_word_costs_one_setting_and_is_said() {
    let _one = crate::one_at_a_time();
    // In a block, as the first round had it, and on its own.
    let mut block = file(ALL_CHANGED);
    let view = block.0.get_mut(blocks::VIEW).unwrap();
    *view = view.replace("tab_sleep:After30Minutes", "tab_sleep:OnFullMoon");
    let mut own = started_and_left(&file(ALL_CHANGED));
    own.0
        .insert("set.general.tabs_sleep".into(), "OnFullMoon".into());
    for (values, name) in [(&block, "tab sleep"), (&own, "Tabs sleep")] {
        let (read, note) = read(values);
        let note = note.unwrap();
        assert!(note.contains(name), "{note}");
        let now = InUse::of(&read.settings);
        assert_eq!(now.view.tab_sleep, ui::TabSleep::default());
        assert!(now.view.high_contrast, "the others are as they were");
        assert_eq!(now.accent, ui::theme::Accent::PetrolBlue);
    }
    // On its own it waits in the file for a version that knows it.
    assert_eq!(started_and_left(&own), own);
}

#[test]
fn every_block_gives_up_only_the_value_that_is_wrong() {
    // Each value of each block in turn becomes a word nobody knows.
    let _one = crate::one_at_a_time();
    let values = file(ALL_CHANGED);
    let blocks = [
        blocks::VIEW,
        blocks::UV,
        blocks::EXPORT,
        blocks::TOOL_MENU,
        blocks::AUTOSAVE,
        blocks::SCRIPTS,
    ];
    for key in blocks {
        let text = &values.0[key];
        for (from, _) in text.match_indices([',', '(']) {
            let Some(colon) = text[from..].find(':').map(|c| from + c) else {
                continue;
            };
            let bad = format!("{}Zebra{}", &text[..=colon], &text[colon + 1..]);
            let mut damaged = values.clone();
            damaged.0.insert(key.into(), bad.clone());
            let (read, note) = read(&damaged);
            assert!(note.is_some(), "{bad}");
            let kept: Vec<_> = read.settings.texts().collect();
            // The most in one value are the eleven of one's own look.
            assert!(kept.len() + 11 >= EXPECTED.len(), "{key}: {bad}");
            for (id, text) in kept {
                let whole = EXPECTED.iter().find(|(e, _)| *e == id);
                assert!(
                    whole.is_some_and(|(_, e)| *e == text) || key == blocks::SCRIPTS,
                    "{id} is {text}: {bad}"
                );
            }
        }
    }
}

#[test]
fn blocks_cut_doubled_or_random_never_stop_the_app_from_starting() {
    let _one = crate::one_at_a_time();
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    for values in [file(ALL_CHANGED), started_and_left(&file(ALL_CHANGED))] {
        for (key, text) in &values.0 {
            for _ in 0..10 {
                let mut at = random(&mut seed) % (text.len() + 1);
                while !text.is_char_boundary(at) {
                    at -= 1;
                }
                let noise = noise(&mut seed);
                for bad in [
                    text[..at].to_string(),
                    format!("{text}{}", &text[at..]),
                    format!("{}{noise}{}", &text[..at], &text[at..]),
                    noise.clone(),
                ] {
                    let mut damaged = values.clone();
                    damaged.0.insert(key.clone(), bad);
                    let _ = read(&damaged);
                }
            }
        }
    }
}

fn noise(seed: &mut u64) -> String {
    let letters = "()[]{},:.\"'\\-+0123456789eEaNfinSomeTrue \u{0}\u{e6}\u{1F993}";
    let letters: Vec<char> = letters.chars().collect();
    (0..random(seed) % 14)
        .map(|_| letters[random(seed) % letters.len()])
        .collect()
}

#[test]
fn a_thousand_random_files_start_the_app_and_lose_nothing_in_them() {
    let _one = crate::one_at_a_time();
    let mut seed = 0x2545_f491_4f6c_dd1d;
    for round in 0..1000 {
        let mut values = Values::default();
        values.0.insert("settings_form".into(), "2".into());
        for _ in 0..random(&mut seed) % 40 {
            let (id, text) = EXPECTED[random(&mut seed) % EXPECTED.len()];
            let text = match random(&mut seed) % 4 {
                0 => text.to_string(),
                1 => EXPECTED[random(&mut seed) % EXPECTED.len()].1.to_string(),
                2 => noise(&mut seed),
                _ => format!("{}", random(&mut seed) as i64),
            };
            let id = match random(&mut seed) % 9 {
                0 => format!("{id}{}", noise(&mut seed)),
                _ => id.to_string(),
            };
            values.0.insert(format!("set.{id}"), text);
        }
        let read = settings_from(&values);
        let before: Vec<_> = read.texts().collect();
        assert_eq!(before.len(), values.0.len() - 1);
        // A whole app for some of them: it takes longer.
        if round % 20 == 0 {
            let bench = Workbench::new(crate::app_info(), None).with_kept_settings(read.clone());
            let after = bench.kept_settings();
            // Lists for scripts are checked for what can't be at the start;
            // the rest is as it was, and so is what can't be read.
            let plain = |s: &Settings| -> Vec<(String, String)> {
                let texts = s.texts().filter(|(id, _)| !id.starts_with("scripts."));
                texts.map(|(i, t)| (i.into(), t.into())).collect()
            };
            assert_eq!(plain(&after), plain(&read), "round {round}");
        } else {
            let _ = InUse::of(&read);
        }
    }
}

/// How long reading the settings takes at the start, for one who changed
/// everything and one who changed one thing, from an older file and from
/// one of today. Run by hand: `--ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn how_long_reading_takes() {
    let _one = crate::one_at_a_time();
    for (who, text) in [("all changed", ALL_CHANGED), ("one changed", DECEMBER)] {
        let old = file(text);
        let new = started_and_left(&old);
        for (form, values) in [("in blocks", &old), ("each on its own", &new)] {
            let start = Instant::now();
            for _ in 0..200 {
                std::hint::black_box(InUse::of(&settings_from(values)));
            }
            println!("{who}, {form}: {:?}", start.elapsed() / 200);
        }
    }
}
