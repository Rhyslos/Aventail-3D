//! Every setting that has a row, whichever it is: these need no change when
//! one is added.

use super::held::tests::all_chosen;
use super::pages::{self, PageOf, SectionOf};
use super::rows::Row;
use super::this_project;
use crate::text::tr;
use config::Settings;
use std::collections::BTreeSet;

type Place = (&'static PageOf, &'static SectionOf, &'static dyn Row);

/// Every row, the project's own among them.
fn every() -> Vec<Place> {
    let project = this_project::PAGE.sections.iter();
    let project = project.flat_map(|s| s.rows.iter().map(move |r| (&this_project::PAGE, s, *r)));
    pages::rows().chain(project).collect()
}

#[test]
fn each_reads_well() {
    let mut names = BTreeSet::new();
    for (page, section, row) in every() {
        let (id, name) = (row.id(), row.name());
        assert!(names.insert(name), "{id}: {name} is used twice");
        assert!(
            name.starts_with(|c: char| c.is_uppercase()) && !name.ends_with('.'),
            "{id}: {name}"
        );
        // Something says what it does: under its name, when it is pointed
        // at, or its choices.
        let choices = row.choices().iter().any(|(_, help)| !help.is_empty());
        let told = !row.says().is_empty() || !row.tip().is_empty() || choices;
        let speaks_for_itself = [
            "Show hard edges",
            "Show seams",
            "Snap to points",
            "Snap to edges",
            "Snap to polygons",
            "Turns snap every",
            "Scaling snaps every",
            "Keyboard in the Keys window",
            "The sun turned",
            "Merge the shapes into one solid",
            "Numbered checker per object",
            "Backdrop at the top",
        ];
        assert!(
            told || speaks_for_itself.contains(&name) || section.name == "What Auto-unwrap does",
            "{id}: nothing says what it does"
        );
        // One line under the name, or two; whole sentences when pointed at.
        assert!(!row.says().ends_with('.'), "{id}: {}", row.says());
        assert!(row.says().len() <= 90, "{id}: too long: {}", row.says());
        if !row.tip().is_empty() {
            assert!(row.tip().len() > 25, "{id}: {}", row.tip());
        }
        assert!(
            !row.words().is_empty(),
            "{id}: no other words to find it by"
        );
        // Other programs are never named in what is shown (decision 0046).
        for text in [name, row.says(), row.tip(), page.name, section.name] {
            for other in ["Blender", "Maya", "Cinema", "3ds", "ZBrush", "Substance"] {
                assert!(!text.contains(other), "{id}: {text}");
            }
        }
    }
}

#[test]
fn no_page_is_empty_and_no_section_long() {
    for page in pages::all().chain([&this_project::PAGE]) {
        assert!(!page.sections.is_empty(), "{}", page.name);
        for section in page.sections {
            let shown = section.rows.iter().filter(|r| !r.rare()).count();
            // (A look of one's own is a whole of eleven, there only while
            // it is in use.)
            let most = if section.hides_when_off { 11 } else { 8 };
            assert!(shown <= most, "{}: {shown} rows", section.name);
            assert!(!section.rows.is_empty() || section.extra.is_some());
        }
    }
}

#[test]
fn each_standard_is_allowed_and_said() {
    for (_, _, row) in every() {
        let standard = row.standard();
        assert!(!standard.trim().is_empty(), "{}", row.id());
        // A choice's standard is one of its choices.
        let choices = row.choices();
        if choices.len() > 1 {
            assert!(
                choices.iter().any(|(name, _)| *name == standard),
                "{}: {standard}",
                row.id()
            );
        }
    }
}

#[test]
fn each_goes_back_alone_and_changes_nothing_else() {
    let all = all_chosen();
    for (_, _, row) in pages::rows() {
        assert!(all.is_changed(row.id()), "{}", row.id());
        let mut one = all.clone();
        one.put_back(row.id());
        assert!(!one.is_changed(row.id()));
        assert_eq!(row.value(&one), row.standard());
        let left: Vec<_> = one.texts().map(|(id, _)| id.to_string()).collect();
        assert_eq!(left.len(), all.texts().count() - 1);
        one.take(row.id(), &all);
        assert_eq!(one, all);
    }
}

#[test]
fn the_arrow_keys_reach_every_value_and_stay_within_it() {
    for (_, _, row) in every() {
        let id = row.id();
        let mut values = BTreeSet::new();
        let mut settings = Settings::default();
        for by in [1, -1, 10, -10] {
            for _ in 0..2200 {
                let before = settings.clone();
                row.step(&mut settings, by);
                values.insert(row.value(&settings));
                if settings == before {
                    break;
                }
            }
        }
        let choices = row.choices();
        if choices.len() > 1 {
            for (name, _) in choices {
                assert!(values.contains(&name), "{id}: {name} isn't reached");
            }
        }
        // There again after being kept: a step is a value like any other.
        let again: Settings = settings.texts().collect();
        assert_eq!(row.value(&again), row.value(&settings), "{id}");
        let colour = row.standard().starts_with('#');
        assert!(values.len() > 1 || colour, "{id}: the keys do nothing");
    }
}

#[test]
fn values_from_outside_the_sliders_are_stepped_not_jumped() {
    let size = &pages::interface::SIZE;
    let row = pages::rows().find(|(_, _, r)| r.id() == size.id).unwrap().2;
    let mut settings = Settings::default();
    settings.set(size, 300);
    row.step(&mut settings, 1);
    assert_eq!(settings.get(size), 300, "already beyond the slider");
    row.step(&mut settings, -1);
    assert_eq!(settings.get(size), 295);
    settings.set(size, 50);
    row.step(&mut settings, -1);
    assert_eq!(settings.get(size), 50);
    row.step(&mut settings, 1);
    assert_eq!(settings.get(size), 55);
    settings.set(size, 103);
    row.step(&mut settings, 1);
    assert_eq!(settings.get(size), 105, "the next step, not five more");
}

#[test]
fn numbers_read_well() {
    let row = |id: &str| {
        every()
            .into_iter()
            .find(|(_, _, r)| r.id() == id)
            .unwrap()
            .2
    };
    for (id, standard) in [
        ("snapping.scale", "10%"),
        ("snapping.angle", "15°"),
        ("scripts.time_limit", "10 s"),
        ("scripts.memory_limit", "256 MB"),
        ("saving.backup_minutes", "5 min"),
        ("project.kit_step", "1 m"),
        ("viewport.cavity", "On"),
    ] {
        assert_eq!(row(id).standard(), standard, "{id}");
    }
    let mut settings = Settings::default();
    settings.set(&pages::scripts::TIME_LIMIT, 120);
    assert_eq!(row("scripts.time_limit").value(&settings), tr("2 min"));
}

#[test]
fn the_projects_page_makes_one_command_for_what_changed() {
    let scene = scene::Scene::new();
    let before = this_project::of(&scene);
    assert!(this_project::commands(&before, &before).is_empty());
    for row in this_project::PAGE.sections.iter().flat_map(|s| s.rows) {
        let mut after = before.clone();
        row.step(&mut after, 1);
        if after == before {
            row.step(&mut after, -1);
        }
        assert_ne!(after, before, "{}", row.id());
        let commands = this_project::commands(&before, &after);
        assert_eq!(commands.len(), 1, "{}", row.id());
        let mut document = scene::Document::from_scene(scene.clone(), []);
        for command in commands {
            document.execute(command).unwrap();
        }
        assert_eq!(this_project::of(document.scene()), after, "{}", row.id());
    }
}

#[test]
fn everything_in_the_window_stands_out_in_every_accent() {
    use crate::theme::{self, Accent, contrast};
    use egui::Color32;
    // Words 4.5 to 1 against what is behind them, marks and frames 3 to 1.
    let greys = [theme::PANEL, theme::HEADER, theme::FIELD, theme::PALETTE];
    for ground in greys {
        for words in [theme::TEXT, theme::TEXT_STRONG, theme::TEXT_WEAK] {
            assert!(contrast(words, ground) >= 4.5, "{words:?} on {ground:?}");
        }
    }
    let quiet = super::window::group_heading_colour();
    assert!(contrast(quiet, theme::PANEL) >= 4.5, "the groups' names");
    for ground in [theme::PANEL, theme::FIELD, theme::PALETTE] {
        let outline = contrast(theme::OUTLINE, ground);
        assert!(outline >= 3.0, "an outline on {ground:?}: {outline}");
    }
    for accent in Accent::ALL {
        let name = accent.name();
        let accent = accent.colors();
        // The dot, the slider, the keyboard's frame, the field's border.
        for ground in greys {
            assert!(contrast(accent.light, ground) >= 3.0, "{name}: marks");
        }
        // A frame and a dot on a row that is lit, or the page chosen.
        assert!(contrast(accent.light, accent.soft) >= 3.0, "{name}: lit");
        // The numbers in the side list, and a word that is found.
        for ground in [theme::PANEL, theme::PALETTE, accent.soft] {
            assert!(contrast(accent.text, ground) >= 4.5, "{name}: numbers");
        }
        assert!(contrast(theme::TEXT_STRONG, accent.soft) >= 4.5, "{name}");
        let button = theme::behind_white(accent.fill);
        assert!(contrast(Color32::WHITE, button) >= 4.5, "{name}: Done");
    }
    // Only as much darker as it takes.
    let red = Accent::Red.colors().fill;
    assert_eq!(theme::behind_white(red), red, "the standard stays");
}

#[test]
fn the_ways_to_settings_told_in_the_manual_are_there() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // (Those in the app's own texts are `text_checks`' to look at.)
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(root.join("docs/manual")).unwrap() {
        texts.push(entry.unwrap().path());
    }
    let pages: Vec<&str> = pages::all()
        .map(|p| p.name)
        .chain([pages::PROJECT])
        .collect();
    let mut told = 0;
    for path in texts {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for way in ["Settings → ", "Settings… → "] {
            for (at, _) in text.match_indices(way) {
                // (UV → Settings is a menu, and Windows has settings too.)
                let before = &text[..at];
                if before.ends_with("UV → ") || before.ends_with("Windows ") {
                    continue;
                }
                let to = &text[at + way.len()..];
                let to = to.trim_start_matches(['*', '{', '}']);
                if to.is_empty() || to.starts_with('\n') {
                    continue;
                }
                let end = to.char_indices().nth(40).map_or(to.len(), |(i, _)| i);
                assert!(
                    pages.iter().any(|page| to.starts_with(page)),
                    "{}: {way}{}",
                    path.display(),
                    &to[..end]
                );
                told += 1;
            }
        }
    }
    assert!(told > 20, "{told}");
}
