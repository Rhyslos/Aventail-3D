//! Reading the tree a screen reader gets.

use super::H;
use super::places::{self, Place};
use egui::accesskit::{Live, Role, Toggled};
use egui_kittest::kittest::NodeT;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// One thing in the tree, as AccessKit's Windows side passes it on.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Heard {
    pub(super) id: u64,
    pub(super) role: Role,
    /// What a reader says first. A label's name is its text.
    pub(super) name: String,
    pub(super) value: Option<String>,
    pub(super) number: Option<f64>,
    pub(super) range: Option<(f64, f64)>,
    pub(super) on: Option<Toggled>,
    pub(super) disabled: bool,
    pub(super) live: bool,
    /// What it is for, beyond its name.
    pub(super) description: Option<String>,
    /// The nearest thing round it that has a name.
    pub(super) inside: String,
    pub(super) depth: usize,
    pub(super) rect: egui::Rect,
}

impl Heard {
    /// Whether a person can do something with it.
    pub(super) fn is_control(&self) -> bool {
        matches!(
            self.role,
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::ComboBox
                | Role::Slider
                | Role::SpinButton
                | Role::TextInput
                | Role::MultilineTextInput
                | Role::Link
                | Role::ColorWell
                | Role::Tab
                | Role::Splitter
                | Role::Unknown
        )
    }

    /// Whether its name says nothing without looking at what is beside it:
    /// only signs, digits and units.
    fn says_nothing(&self) -> bool {
        const UNITS: [&str; 13] = [
            "cm", "m", "mm", "px", "in", "ft", "s", "x", "y", "z", "w", "h", "r",
        ];
        !self.name.is_empty()
            && self
                .name
                .split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .all(|w| UNITS.contains(&w.to_lowercase().as_str()))
    }
}

/// Everything in the tree, in the order a reader goes through it. What
/// AccessKit leaves out for a reader (plain containers, runs of text,
/// hidden things) is left out here.
pub(super) fn heard(harness: &H) -> Vec<Heard> {
    let mut out = Vec::new();
    let root = harness.root();
    walk(&root, "", 0, &mut out);
    out
}

fn walk(at: &egui_kittest::Node<'_>, inside: &str, depth: usize, out: &mut Vec<Heard>) {
    for child in at.children() {
        let node = child.accesskit_node();
        if node.is_hidden() {
            continue;
        }
        let role = node.role();
        if matches!(role, Role::GenericContainer | Role::TextRun) {
            walk(&child, inside, depth, out);
            continue;
        }
        let name = if node.label_comes_from_value() {
            node.value()
        } else {
            node.label()
        }
        .unwrap_or_default()
        .trim()
        .to_string();
        out.push(Heard {
            id: u64::from(node.locate().0),
            role,
            name: name.clone(),
            value: node.value().filter(|_| !node.label_comes_from_value()),
            number: node.numeric_value(),
            range: node.min_numeric_value().zip(node.max_numeric_value()),
            on: node.toggled(),
            disabled: node.is_disabled(),
            live: node.live() != Live::Off,
            description: node.description(),
            inside: inside.to_string(),
            depth,
            rect: child.rect(),
        });
        let within = if name.is_empty() || role == Role::Label {
            inside
        } else {
            &name
        };
        walk(&child, within, depth + 1, out);
    }
}

/// What is wrong with one thing in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fault {
    /// It has no name at all.
    NoName,
    /// Its kind isn't told.
    NoKind,
    /// It holds something, and doesn't say what.
    NoValue,
    /// Its name is only signs, digits and units.
    SaysNothing,
    /// Another of its kind here has the same name.
    SameName,
}

pub(super) const FAULTS: [Fault; 5] = [
    Fault::NoName,
    Fault::NoKind,
    Fault::NoValue,
    Fault::SaysNothing,
    Fault::SameName,
];

/// The faults of everything a person can use in `all`.
pub(super) fn faults(all: &[Heard]) -> Vec<(Fault, Heard)> {
    let mut out = Vec::new();
    let mut names: BTreeMap<(String, String), usize> = BTreeMap::new();
    for h in all.iter().filter(|h| h.is_control()) {
        *names
            .entry((format!("{:?}", h.role), h.name.clone()))
            .or_default() += 1;
    }
    for h in all.iter().filter(|h| h.is_control()) {
        let mut found = |fault| out.push((fault, h.clone()));
        if h.name.is_empty() {
            found(Fault::NoName);
        } else if h.says_nothing() {
            found(Fault::SaysNothing);
        }
        if h.role == Role::Unknown {
            found(Fault::NoKind);
        }
        let holds = matches!(h.role, Role::ComboBox | Role::Slider | Role::SpinButton);
        if holds && h.value.is_none() && h.number.is_none() {
            found(Fault::NoValue);
        }
        if !h.name.is_empty() && names[&(format!("{:?}", h.role), h.name.clone())] > 1 {
            found(Fault::SameName);
        }
    }
    out
}

/// The tree as lines to read.
pub(super) fn dump(all: &[Heard]) -> String {
    let mut out = String::new();
    for h in all {
        let _ = write!(
            out,
            "{}{:?} \"{}\"",
            "  ".repeat(h.depth),
            h.role,
            h.name.replace('\n', " / ")
        );
        if let Some(value) = &h.value {
            let _ = write!(out, " value=\"{}\"", value.replace('\n', " / "));
        }
        if let Some(number) = h.number {
            let _ = write!(out, " number={number}");
        }
        if let Some((least, most)) = h.range {
            let _ = write!(out, " range={least}..{most}");
        }
        if let Some(on) = h.on {
            let _ = write!(out, " on={on:?}");
        }
        if h.disabled {
            out.push_str(" greyed");
        }
        if h.live {
            out.push_str(" live");
        }
        if let Some(text) = &h.description {
            let _ = write!(out, " description=\"{text}\"");
        }
        let _ = writeln!(
            out,
            " @{:.0},{:.0} {:.0}x{:.0}",
            h.rect.min.x,
            h.rect.min.y,
            h.rect.width(),
            h.rect.height()
        );
    }
    out
}

/// Every place's tree, with what is wrong counted by place.
#[test]
#[ignore = "writes the trees and their faults, to look at (ACCESS_OUT)"]
fn the_tree_of_every_place() {
    let mut table = String::from("place\tthings\tcontrols");
    for fault in FAULTS {
        let _ = write!(table, "\t{fault:?}");
    }
    table.push('\n');
    let mut list = String::new();
    // Each fault once over all places: (kind, name, inside) is one thing.
    let mut once: BTreeMap<(Fault, String, String, String), Vec<String>> = BTreeMap::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    places::each(
        |Place {
             name,
             harness,
             new_only,
         }| {
            let mut all = heard(harness);
            if let Some(before) = new_only {
                all.retain(|h| !before.contains(&h.id));
            }
            super::write_out(&format!("tree/{name}.txt"), &dump(&all));
            let faults = faults(&all);
            let controls = all.iter().filter(|h| h.is_control()).count();
            let _ = write!(table, "{name}\t{}\t{controls}", all.len());
            for fault in FAULTS {
                let n = faults.iter().filter(|(f, _)| *f == fault).count();
                let _ = write!(table, "\t{n}");
            }
            table.push('\n');
            for h in &all {
                *kinds.entry(format!("{:?}", h.role)).or_default() += 1;
            }
            for (fault, h) in faults {
                let _ = writeln!(
                    list,
                    "{name}\t{fault:?}\t{:?}\t{}\t{}\t{:?}\t@{:.0},{:.0}",
                    h.role, h.name, h.inside, h.value, h.rect.min.x, h.rect.min.y
                );
                once.entry((fault, format!("{:?}", h.role), h.name, h.inside))
                    .or_default()
                    .push(name.to_string());
            }
        },
    );
    super::write_out("counts.tsv", &table);
    super::write_out("faults.tsv", &list);
    let mut text = String::new();
    for ((fault, role, name, inside), places) in once {
        let _ = writeln!(
            text,
            "{fault:?}\t{role}\t{name}\t{inside}\t{}\t{}",
            places.len(),
            places[0]
        );
    }
    super::write_out("faults-once.tsv", &text);
    super::write_out("kinds.txt", &format!("{kinds:#?}"));
}

/// The status bar's note changes when a command can't work, and a reader
/// has to be told (F-003).
#[test]
fn what_the_status_bar_says_is_announced() {
    let mut harness = super::super::tests::fresh();
    harness
        .state_mut()
        .workbench
        .set_note("Nothing selected".into());
    harness.run();
    let all = heard(&harness);
    let note = all
        .iter()
        .find(|h| h.name.contains("Nothing selected"))
        .expect("the note is in the tree");
    assert!(note.live, "{note:?}");
}

/// Every control in every place has a name and a kind, and says what it
/// holds.
#[test]
#[ignore = "F-132 to F-134: some have no name, kind or value yet"]
fn everything_has_a_name_a_kind_and_a_value() {
    let mut wrong = std::collections::BTreeSet::new();
    places::each(|Place { name, harness, .. }| {
        for (fault, h) in faults(&heard(harness)) {
            if matches!(fault, Fault::NoName | Fault::NoKind | Fault::NoValue) {
                wrong.insert(format!("{fault:?} {:?} \"{}\" ({name})", h.role, h.name));
            }
        }
    });
    assert!(wrong.is_empty(), "{} faults: {wrong:#?}", wrong.len());
}

/// A question tells that it is one, by its own title.
#[test]
fn a_question_is_a_dialog_with_a_name() {
    let mut harness = places::with_cube(crate::palette::Mode::Model);
    harness.state_mut().workbench.file.asking = Some(crate::project::Pending::Quit);
    harness.run_steps(5);
    let found = heard(&harness)
        .into_iter()
        .any(|h| matches!(h.role, Role::Dialog | Role::AlertDialog) && h.name.contains("Save"));
    assert!(found);
}

/// What the mouse rests on isn't news, and a mistake comes at once.
#[test]
fn news_is_told_politely_and_a_mistake_at_once() {
    let live = |harness: &H, words: &str| {
        let root = harness.root();
        root.children_recursive()
            .find(|n| {
                let node = n.accesskit_node();
                node.value().is_some_and(|v| v.contains(words)) && node.live() != Live::Off
            })
            .map(|n| n.accesskit_node().live())
    };
    let mut harness = places::with_cube(crate::palette::Mode::Model);
    harness.state_mut().workbench.set_note("Opened.".into());
    harness.run_steps(3);
    assert_eq!(live(&harness, "Opened."), Some(Live::Polite));
    harness
        .state_mut()
        .workbench
        .save_failed("the disk is full");
    harness.run_steps(3);
    assert_eq!(live(&harness, "the disk is full"), Some(Live::Assertive));
    // What is selected, as it changes, without what the mouse is over.
    let all = heard(&harness);
    assert!(
        all.iter()
            .filter(|h| h.live)
            .all(|h| !h.name.contains("Under the mouse"))
    );
    harness
        .state_mut()
        .workbench
        .document_mut()
        .set_selection([]);
    harness.run_steps(120);
    harness.state_mut().workbench.mode = crate::palette::Mode::Polygons;
    harness.run_steps(120);
    assert_eq!(live(&harness, "Polygons mode."), Some(Live::Polite));
}
