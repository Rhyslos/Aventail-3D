//! The settings read at the start: every block there is, damaged in every
//! way, costs only what is damaged (decision 0362).

use super::*;

fn bench() -> Workbench {
    let view = ViewOptions {
        high_contrast: true,
        tab_sleep: ui::TabSleep::Never,
        ..ViewOptions::default()
    };
    Workbench::new(crate::app_info(), None)
        .with_recent_projects(vec!["/work/crate.avtl".into()])
        .with_used_colours(vec![[1, 2, 3]])
        .with_view_options(view)
        .with_accent(ui::theme::Accent::Slate)
}

/// Every value `Remembered` has, as it would be saved again.
fn again(read: &Remembered) -> [String; 7] {
    [
        ron::to_string(&read.view).unwrap(),
        ron::to_string(&read.uv).unwrap(),
        ron::to_string(&read.export).unwrap(),
        ron::to_string(&read.tool_menu).unwrap(),
        ron::to_string(&read.autosave).unwrap(),
        ron::to_string(&read.scripts).unwrap(),
        ron::to_string(&read.accent).unwrap(),
    ]
}

#[test]
fn one_unknown_word_costs_one_setting_and_is_said() {
    // It used to cost all some sixty of them, without a word.
    let _one = crate::one_at_a_time();
    let mut values = running::settings_of(&bench());
    let view = values.0.get_mut(VIEW_KEY).unwrap();
    assert!(view.contains("tab_sleep:Never"), "{view}");
    *view = view.replace("tab_sleep:Never", "tab_sleep:OnFullMoon");
    let (read, note) = Remembered::read(Some(&values));
    assert_eq!(read.view.tab_sleep, ui::TabSleep::default());
    assert!(read.view.high_contrast, "the others are as they were");
    let note = note.unwrap();
    assert!(note.contains("tab sleep"), "{note}");
    // What wasn't touched is there too.
    assert_eq!(read.accent, ui::theme::Accent::Slate);
}

#[test]
fn every_block_gives_up_only_the_value_that_is_wrong() {
    // Each value of each block in turn becomes a word nobody knows.
    let _one = crate::one_at_a_time();
    let values = running::settings_of(&bench());
    let (whole, _) = Remembered::read(Some(&values));
    let whole = again(&whole);
    let keys = [
        VIEW_KEY,
        UV_SETTINGS_KEY,
        EXPORT_KEY,
        TOOL_MENU_KEY,
        AUTOSAVE_KEY,
        SCRIPTS_KEY,
    ];
    for (at, key) in keys.into_iter().enumerate() {
        for (from, _) in values.0[key].match_indices([',', '(']) {
            let text = &values.0[key];
            let Some(colon) = text[from..].find(':').map(|c| from + c) else {
                continue;
            };
            let mut damaged = values.clone();
            let bad = format!("{}Zebra{}", &text[..=colon], &text[colon + 1..]);
            damaged.0.insert(key.into(), bad.clone());
            let (read, note) = Remembered::read(Some(&damaged));
            // Two values have a guard of their own, from before.
            let guarded = ["smoothing:Zebra", "preset:Zebra"];
            assert!(
                note.is_some() || guarded.iter().any(|g| bad.contains(g)),
                "{key}: {bad}"
            );
            let read = again(&read);
            for (n, (got, want)) in read.iter().zip(&whole).enumerate() {
                if n == at {
                    // The length says that the rest is there: standard
                    // values are as long as set ones, give or take.
                    assert!(got.len() + 200 > want.len(), "{key}: {bad}\n{got}");
                } else {
                    assert_eq!(got, want, "{key}");
                }
            }
        }
    }
}

#[test]
fn blocks_cut_doubled_or_random_never_stop_the_app_from_starting() {
    let _one = crate::one_at_a_time();
    let values = running::settings_of(&bench());
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for (key, text) in &values.0 {
        for _ in 0..40 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let mut at = seed as usize % (text.len() + 1);
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let noise: String = (0..12)
                .filter_map(|n| char::from_u32((seed >> (n * 5)) as u32 & 0x7f))
                .collect();
            for bad in [
                text[..at].to_string(),
                format!("{text}{}", &text[at..]),
                format!("{}{noise}{}", &text[..at], &text[at..]),
                noise.clone(),
            ] {
                let mut damaged = values.clone();
                damaged.0.insert(key.clone(), bad);
                let _ = Remembered::read(Some(&damaged));
            }
        }
    }
}

#[test]
fn nothing_kept_yet_is_the_standard_and_nothing_to_say() {
    let _one = crate::one_at_a_time();
    for storage in [None, Some(&Values::default() as &dyn eframe::Storage)] {
        let (read, note) = Remembered::read(storage);
        assert_eq!(note, None);
        assert_eq!(read.view, ViewOptions::default());
        // The size is then taken over from the drawing library's own.
        assert_eq!(read.view.interface_size, None);
    }
}

#[test]
fn a_real_file_of_december_2026_reads_whole() {
    // Written by the app itself, before the interface's size was in it.
    let _one = crate::one_at_a_time();
    let text = include_str!("settings_of_december_2026.json");
    let values = Values(serde_json::from_str(text).unwrap());
    let (read, note) = Remembered::read(Some(&values));
    assert_eq!(note, None);
    assert_eq!(read.view.interface_size, None);
    assert!(read.layout.is_some());
}
