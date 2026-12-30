//! Every menu opened and read as a person sees it: what is in it, how
//! deep, and (below) that the command search finds it and that the paths
//! the app's texts name exist (the December 2026 review, U13 and U14).

use super::tests::{State, main_menu};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use std::collections::BTreeSet;

/// One entry of a menu.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Entry {
    /// The menus it is in: ["UV", "Settings"].
    pub(super) path: Vec<String>,
    /// What it says, with its key when it shows one ("Undo Ctrl+Z").
    pub(super) label: String,
    /// Whether it opens a list of its own.
    pub(super) submenu: bool,
    /// Whether it is something to press or switch, not a heading or a tip.
    pub(super) pressed: bool,
}

type Tree = Harness<'static, State>;

/// Every named thing shown now: its number, role and name, and whether it
/// opens a list.
fn shown(harness: &Tree) -> Vec<(u64, Role, String, bool)> {
    harness
        .root()
        .children_recursive()
        .filter_map(|n| {
            let node = n.accesskit_node();
            let label = node.label().or_else(|| node.value())?;
            Some((
                u64::from(node.locate().0),
                node.role(),
                label.trim().to_string(),
                node.data().has_popup().is_some(),
            ))
        })
        .collect()
}

/// Reads the menu whose button is found by `open`, and every menu inside
/// it. Leaves everything closed.
pub(super) fn walk(harness: &mut Tree, name: &str, press: impl Fn(&Tree)) -> Vec<Entry> {
    let before: BTreeSet<u64> = shown(harness).into_iter().map(|n| n.0).collect();
    press(harness);
    harness.run_steps(4);
    let mut out = Vec::new();
    level(harness, &before, &[name.to_string()], &mut out);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    out
}

fn level(harness: &mut Tree, before: &BTreeSet<u64>, path: &[String], out: &mut Vec<Entry>) {
    let all = shown(harness);
    let here: BTreeSet<u64> = all.iter().map(|n| n.0).chain(before.clone()).collect();
    for (id, role, label, submenu) in all {
        if before.contains(&id) || label.is_empty() || role == Role::Menu {
            continue;
        }
        out.push(Entry {
            path: path.to_vec(),
            label: label.clone(),
            submenu,
            pressed: matches!(
                role,
                Role::Button
                    | Role::CheckBox
                    | Role::RadioButton
                    | Role::MenuItem
                    | Role::MenuItemCheckBox
                    | Role::MenuItemRadio
            ),
        });
        if submenu && path.len() < 5 {
            press_node(harness, id);
            harness.run_steps(4);
            let mut deeper = path.to_vec();
            deeper.push(label);
            level(harness, &here, &deeper, out);
            press_node(harness, id);
            harness.run_steps(4);
        }
    }
}

fn press_node(harness: &Tree, id: u64) {
    if let Some(node) = harness
        .root()
        .children_recursive()
        .find(|n| u64::from(n.accesskit_node().locate().0) == id)
    {
        node.click_accesskit();
    }
}

/// The menus of the menu bar, read with a shape chosen.
pub(super) fn menu_bar(harness: &mut Tree) -> Vec<Entry> {
    let mut out = Vec::new();
    for name in [
        "File", "Edit", "Create", "Modes", "Select", "Tools", "Mesh", "UV", "View", "Window",
        "Scripts", "Help",
    ] {
        out.extend(walk(harness, name, |h| {
            main_menu(h, name).click_accesskit()
        }));
    }
    out
}

/// The menu button called `name`, the `nth` from the top (the viewport and
/// the panels have menus with some of the menu bar's names).
fn panel_menu(harness: &mut Tree, name: &str, nth: usize) -> Vec<Entry> {
    walk(harness, name, |h| {
        let mut nodes: Vec<_> = h
            .root()
            .children_recursive()
            .filter(|n| {
                let node = n.accesskit_node();
                node.role() == Role::Button && node.label().as_deref() == Some(name)
            })
            .collect();
        nodes.sort_by(|a, b| {
            let (a, b) = (a.rect(), b.rect());
            (a.min.y.round(), a.min.x)
                .partial_cmp(&(b.min.y.round(), b.min.x))
                .unwrap()
        });
        assert!(nodes.len() > nth, "no menu {name} number {nth}");
        nodes[nth].click_accesskit();
    })
}

/// A window with a cube chosen, in `mode`.
fn window(mode: crate::palette::Mode) -> Tree {
    let mut harness = super::tests::fresh();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    let workbench = &mut harness.state_mut().workbench;
    workbench.document_mut().set_selection([cube]);
    if mode == crate::palette::Mode::Uv {
        // With the UV Editor beside the viewport.
        workbench.switch_layout(super::LayoutChoice::UvEdit);
    } else {
        workbench.mode = mode;
    }
    harness.run();
    harness
}

/// Every menu of the app: the menu bar's, the viewport's, the UV Editor's
/// and the panels'.
fn every_menu() -> Vec<Entry> {
    use crate::palette::Mode;
    let mut harness = window(Mode::Model);
    let mut out = menu_bar(&mut harness);
    for (name, nth) in [
        ("View", 1),
        ("Cameras", 0),
        ("Display", 0),
        ("Options", 0),
        ("Panel", 0),
        ("Edit", 1),
        ("Units", 0),
        ("Edit", 2),
        ("View", 2),
        ("Object", 0),
    ] {
        out.extend(panel_menu(&mut harness, name, nth));
    }
    // Only while the painting shows.
    harness.state_mut().workbench.viewport.options_mut().surface =
        crate::viewport::Surface::Painted;
    harness.run();
    out.extend(panel_menu(&mut harness, "Display", 0));
    let mut harness = window(Mode::Sculpt);
    out.extend(panel_menu(&mut harness, "Sculpt", 0));
    // The material graph's own View menu.
    let mut harness = window(Mode::Material);
    let mut note = None;
    let workbench = &mut harness.state_mut().workbench;
    workbench
        .material
        .new_graph(&mut workbench.document, &mut note);
    harness.run_steps(4);
    out.extend(panel_menu(&mut harness, "View", 1));
    let mut harness = window(Mode::Uv);
    for (name, nth) in [
        ("Texture", 0),
        ("Trim", 0),
        ("Snap", 0),
        ("Pivot", 0),
        ("Exact", 0),
        ("View", 1),
        ("View", 2),
    ] {
        out.extend(panel_menu(&mut harness, name, nth));
    }
    out
}

/// A label without the key it shows: "Undo Ctrl+Z" is "Undo".
fn without_key(label: &str) -> &str {
    const KEYS: [&str; 6] = ["Delete", "Backspace", "Space", "Esc", "Escape", "Enter"];
    let label = label.trim_end_matches("(UV Editor)").trim();
    let Some((name, last)) = label.rsplit_once(' ') else {
        return label;
    };
    let one = last.chars().count() == 1 && last.chars().all(|c| c.is_ascii_uppercase());
    let digit = last.len() == 1 && last.chars().all(|c| c.is_ascii_digit());
    let function =
        last.len() > 1 && last.starts_with('F') && last[1..].chars().all(|c| c.is_ascii_digit());
    let held = last.contains('+') && last.len() > 2;
    let known = KEYS.contains(&last);
    let wheel = name.rsplit_once(' ').filter(|(_, w)| w.ends_with("+Wheel"));
    if let Some((name, _)) = wheel {
        return name;
    }
    // (An axis or a set's number is part of a name: "Lock X", "Set 1".)
    if held || known || function || ((one || digit) && !name.ends_with("Lock")) {
        name.trim()
    } else {
        label
    }
}

/// Where a path such as UV → Settings → Packing breaks off, if it does:
/// the steps before the last must each open a list, and the last (which
/// the rest of the sentence may follow) must be in it.
fn breaks_off(menus: &[Entry], chain: &[String]) -> Option<String> {
    let clean = |s: &str| {
        let s = s.replace("About Test App", "About");
        let s = s.trim().trim_matches(|c| "*….\"“”".contains(c)).trim();
        s.to_string()
    };
    // "Undo: Deselect all" names what it takes back.
    let name = |e: &Entry| {
        let label = without_key(&e.label);
        clean(match label.split_once(": ") {
            Some((first @ ("Undo" | "Redo"), _)) => first,
            _ => label,
        })
    };
    let steps: Vec<String> = chain.iter().map(|s| clean(s)).collect();
    for k in 1..steps.len() {
        let here = &steps[..k];
        let mut names = menus
            .iter()
            .filter(|e| e.path.iter().map(|p| clean(p)).eq(here.iter().cloned()))
            .map(name)
            .filter(|n| !n.is_empty());
        let last = k + 1 == steps.len();
        let begins = |long: &str, short: &str| {
            long.strip_prefix(short)
                .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric()))
        };
        let found = names.any(|n| {
            if last {
                // (A name with a comma in it, or the app's own in it, is
                // cut short where the path ends.)
                begins(&steps[k], &n) || (steps[k].chars().count() > 3 && begins(&n, &steps[k]))
            } else {
                steps[k] == n
            }
        });
        // An entry with "…" opens a window: the steps after it are in that.
        let window = menus.iter().any(|e| {
            e.path.iter().map(|p| clean(p)).eq(here.iter().cloned())
                && without_key(&e.label).ends_with('…')
                && name(e) == steps[k]
        });
        if window {
            return None;
        }
        if !found {
            return Some(format!("{} has no \"{}\"", here.join(" → "), steps[k]));
        }
    }
    None
}

#[test]
fn every_menu_path_in_the_apps_texts_and_the_manual_exists() {
    use crate::text_checks::{CRATES_WITH_TEXT, chains, literals, sources_of};
    let menus = every_menu();
    let known: BTreeSet<&str> = menus.iter().map(|e| e.path[0].as_str()).collect();
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut texts: Vec<(String, String)> = Vec::new();
    for name in CRATES_WITH_TEXT {
        for (path, code) in sources_of(&crates.join(name)) {
            for text in literals(&code) {
                texts.push((path.display().to_string(), text));
            }
        }
    }
    let in_the_app = texts.len();
    let manual = crates.join("../docs/manual");
    for file in std::fs::read_dir(manual).unwrap().flatten() {
        let path = file.path();
        if path.extension().is_some_and(|e| e == "md") {
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                // Bold marks are dropped, so "**UV → Pack** does" reads on.
                texts.push((path.display().to_string(), line.replace("**", "")));
            }
        }
    }
    let mut checked = [0, 0];
    let mut broken = Vec::new();
    for (n, (path, text)) in texts.iter().enumerate() {
        for chain in chains(text) {
            // (Unity's own window, and the copy named after a cube.)
            let elsewhere = ["Package Manager", "Paste cube settings"];
            if !known.contains(chain[0].as_str())
                || chain
                    .iter()
                    .any(|s| s.contains('{') || elsewhere.iter().any(|e| s.trim().starts_with(e)))
            {
                continue;
            }
            checked[usize::from(n >= in_the_app)] += 1;
            if let Some(why) = breaks_off(&menus, &chain) {
                broken.push(format!("{}: {why}", path.rsplit('/').next().unwrap()));
            }
        }
    }
    assert!(
        checked[0] > 40 && checked[1] > 200,
        "only {checked:?} paths found: the reader is off"
    );
    assert!(
        broken.is_empty(),
        "{} paths lead nowhere:\n{}",
        broken.len(),
        broken.join("\n")
    );
}

/// Every menu with things chosen, so that no list is greyed out: a shape
/// with its materials, copied, in a project saved before.
fn menus_to_find() -> (Tree, Vec<Entry>) {
    let harness = window(crate::palette::Mode::Model);
    (harness, every_menu())
}

#[test]
fn every_menu_entry_is_found_by_the_search() {
    use crate::command_search::{SearchAction, matches};
    // Not commands: a list's own headings and values, found by the list
    // they are in; and the search itself.
    const LEFT_OUT: [&str; 6] = [
        "Search for a command",
        "Loop and ring: double-click",
        "No rows yet",
        "The app's: ",
        // What a project happens to have: a UV set, a material.
        "UVMap",
        "Default",
    ];
    let (harness, menus) = menus_to_find();
    let entries = harness.state().workbench.search_entries(&harness.ctx);
    let plain = |s: &str| {
        s.to_lowercase()
            .trim_end_matches(['…', '.'])
            .trim()
            .to_string()
    };
    let mut missing = BTreeSet::new();
    let mut looked = 0;
    for entry in menus.iter().filter(|e| e.pressed) {
        let label = without_key(&entry.label).trim();
        // "Undo: Deselect all" names what it takes back.
        let label = label.split_once(": ").map_or(label, |(first, _)| {
            if first == "Undo" || first == "Redo" {
                first
            } else {
                label
            }
        });
        if label.chars().filter(|c| c.is_alphabetic()).count() < 2
            || entry.submenu
            || LEFT_OUT.iter().any(|l| label.starts_with(l))
            || label.ends_with("even rows")
        {
            continue;
        }
        looked += 1;
        let found = matches(&entries, label);
        let place = entry.path.join(" → ");
        let here = found.iter().any(|e| {
            let named = plain(&e.name).contains(&plain(label))
                || plain(&e.name).trim_end_matches(" mode") == plain(label);
            let in_its_list = matches!(e.action, SearchAction::List(_))
                && (place.ends_with(&e.name) || format!("{} → {}", e.place, e.name) == place);
            named || in_its_list || e.words.to_lowercase().contains(&plain(label))
        });
        if !here {
            missing.insert(format!("{place} → {label}"));
        }
    }
    assert!(looked > 300, "only {looked} entries read");
    assert!(
        missing.is_empty(),
        "{} menu entries the search doesn't find:\n{}",
        missing.len(),
        missing.into_iter().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn the_search_says_where_each_command_really_is() {
    let (harness, menus) = menus_to_find();
    let entries = harness.state().workbench.search_entries(&harness.ctx);
    let roots: BTreeSet<&str> = menus.iter().map(|e| e.path[0].as_str()).collect();
    let mut wrong = Vec::new();
    for entry in &entries {
        let steps: Vec<String> = entry.place.split(" → ").map(str::to_string).collect();
        // (Attributes, the menu bar and the Paint layers aren't menus.)
        if !roots.contains(steps[0].as_str()) || steps[0] == "Material" {
            continue;
        }
        let mut chain = steps;
        chain.push(entry.name.clone());
        if let Some(why) = breaks_off(&menus, &chain) {
            wrong.push(why);
        }
    }
    assert!(wrong.is_empty(), "wrong places:\n{}", wrong.join("\n"));
}

#[test]
fn the_words_people_try_find_what_they_mean() {
    // What the December 2026 review typed and found nothing, or the wrong
    // thing, for.
    use crate::command_search::matches;
    let harness = window(crate::palette::Mode::Model);
    let entries = harness.state().workbench.search_entries(&harness.ctx);
    for (typed, wanted) in [
        ("auto-unwrap", "Auto-unwrap the selection"),
        ("checker", "Checker"),
        ("recipe", "Auto-unwrap"),
        ("lightmap", "Make lightmap UVs"),
        ("export kit", "Export kit…"),
        ("snapshot", "Unwrap History"),
        ("reset", "Reset panel layout"),
        ("layout", "Paint layout"),
        ("tab", "New"),
        ("bake", "Bake…"),
        ("boolean", "Subtract"),
        ("wireframe", "Wireframe"),
        ("starter graphs", "Starter graphs"),
        ("library", "Library"),
        ("padding", "Packing"),
        ("udim", "Packing"),
        ("knife", "Slit"),
        ("ambient occlusion", "Soft corners"),
    ] {
        let found: Vec<String> = matches(&entries, typed)
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert!(
            found.iter().any(|n| n == wanted),
            "{typed:?} finds {found:?}, not {wanted}"
        );
    }
}

#[test]
fn every_list_opens_as_a_window_and_esc_closes_it() {
    use super::menu_lists::MenuList;
    let mut harness = window(crate::palette::Mode::Uv);
    for list in MenuList::ALL {
        harness.state_mut().workbench.open_menu_list(list);
        harness.run_steps(3);
        let help = list.info().help;
        assert!(
            shown(&harness).iter().any(|(_, _, l, _)| l.contains(help)),
            "{list:?} shows no window"
        );
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert!(
            harness.state().workbench.menu_list.is_none(),
            "Esc didn't close {list:?}"
        );
        assert!(
            !harness.state().workbench.document().selection().is_empty(),
            "Esc went through {list:?}"
        );
    }
    // An entry that would close its menu closes the window.
    harness
        .state_mut()
        .workbench
        .open_menu_list(MenuList::ApplyTransforms);
    harness.run_steps(3);
    let everything = shown(&harness)
        .into_iter()
        .find(|(_, role, l, _)| {
            matches!(role, Role::Button | Role::MenuItem) && l.contains("osition")
        })
        .expect("Apply transforms' choices");
    press_node(&harness, everything.0);
    harness.run_steps(3);
    assert!(harness.state().workbench.menu_list.is_none());
}

#[test]
#[ignore = "prints the menus, to look at"]
fn print_the_menus() {
    let mut harness = super::tests::fresh();
    drop(menu_bar(&mut harness));
    for e in every_menu() {
        println!(
            "{}{} {} {}",
            "    ".repeat(e.path.len()),
            if e.submenu {
                ">"
            } else if e.pressed {
                "-"
            } else {
                "."
            },
            e.label,
            e.path.join("/")
        );
    }
}
