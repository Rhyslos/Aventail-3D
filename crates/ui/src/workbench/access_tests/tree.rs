//! Reading the tree a screen reader gets.

use super::H;
use super::places::{self, Place};
use egui::accesskit::{Action, Live, Role, Toggled};
use egui_kittest::kittest::NodeT;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// One thing in the tree, as AccessKit's Windows side passes it on.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::workbench) struct Heard {
    pub(in crate::workbench) id: u64,
    pub(in crate::workbench) role: Role,
    /// What a reader says first. A label's name is its text.
    pub(in crate::workbench) name: String,
    pub(super) value: Option<String>,
    pub(super) number: Option<f64>,
    pub(super) range: Option<(f64, f64)>,
    pub(super) on: Option<Toggled>,
    /// Whether it is the chosen one of a list, a tree or a row of tabs.
    pub(super) chosen: Option<bool>,
    /// Which one it is of how many, as Windows says it: counted from 1, the
    /// number of all taken from the list round it.
    pub(super) place: Option<(usize, usize)>,
    /// How deep it is in a tree, from 1.
    pub(super) level: Option<usize>,
    /// Whether it can be pressed.
    pub(super) pressed: bool,
    pub(super) disabled: bool,
    pub(super) live: bool,
    /// What it is for, beyond its name.
    pub(super) description: Option<String>,
    /// The nearest thing round it that has a name.
    pub(super) inside: String,
    /// Which that is, and its kind.
    part: (u64, Role),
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
                | Role::MenuItem
                | Role::MenuItemCheckBox
                | Role::MenuItemRadio
                | Role::ListBoxOption
                | Role::TreeItem
                | Role::Canvas
        ) || (self.role == Role::Label && self.pressed)
    }

    /// Whether it holds other things and has to say which: a list, a bar, a
    /// panel, a window.
    fn is_part(&self) -> bool {
        matches!(
            self.role,
            Role::ListBox
                | Role::Tree
                | Role::Menu
                | Role::MenuBar
                | Role::Toolbar
                | Role::TabPanel
                | Role::Group
                | Role::RadioGroup
                | Role::Dialog
                | Role::AlertDialog
                | Role::Window
                | Role::Status
        )
    }

    /// What a control of its kind has to tell besides its name, if it
    /// doesn't.
    fn keeps_quiet(&self) -> bool {
        match self.role {
            Role::ComboBox | Role::ColorWell => self.value.is_none(),
            Role::Slider | Role::SpinButton => self.value.is_none() && self.number.is_none(),
            Role::CheckBox | Role::RadioButton | Role::MenuItemCheckBox | Role::MenuItemRadio => {
                self.on.is_none()
            }
            Role::Tab | Role::ListBoxOption | Role::TreeItem => {
                self.chosen.is_none() || self.place.is_none()
            }
            // What it shows, in a sentence.
            Role::Canvas => self.description.is_none(),
            _ => false,
        }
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
pub(in crate::workbench) fn heard<S>(harness: &egui_kittest::Harness<'_, S>) -> Vec<Heard> {
    let mut out = Vec::new();
    let root = harness.root();
    walk(&root, ("", (0, Role::Window), None), 0, &mut out);
    out
}

/// Goes through what is in `at`; `inside` is the part it is in, and how many
/// that says are in it.
fn walk(
    at: &egui_kittest::Node<'_>,
    (inside, part, count): (&str, (u64, Role), Option<usize>),
    depth: usize,
    out: &mut Vec<Heard>,
) {
    for child in at.children() {
        let node = child.accesskit_node();
        if node.is_hidden() {
            continue;
        }
        let role = node.role();
        if matches!(role, Role::GenericContainer | Role::TextRun) {
            walk(&child, (inside, part, count), depth, out);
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
            chosen: node.is_selected(),
            // (AccessKit's Windows side adds one, and asks the list.)
            place: node.position_in_set().map(|p| p + 1).zip(count),
            level: node.level(),
            pressed: node.data().supports_action(Action::Click),
            disabled: node.is_disabled(),
            live: node.live() != Live::Off,
            description: node.description(),
            inside: inside.to_string(),
            part,
            depth,
            rect: child.rect(),
        });
        let id = u64::from(node.locate().0);
        let (within, part) = if name.is_empty() || role == Role::Label {
            (inside, part)
        } else {
            (name.as_str(), (id, role))
        };
        let count = node.size_of_set().or(count);
        walk(&child, (within, part, count), depth + 1, out);
    }
}

/// What is wrong with one thing in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fault {
    /// It has no name at all.
    NoName,
    /// Its kind isn't told, or it is told as plain text and can be pressed.
    NoKind,
    /// It holds something, is on or off, or is one of several, and doesn't
    /// say what, whether or which.
    NoValue,
    /// It is greyed out and doesn't say why.
    NoReason,
    /// Its name is only signs, digits and units.
    SaysNothing,
    /// Another of its kind in the same part has the same name.
    SameName,
}

pub(super) const FAULTS: [Fault; 6] = [
    Fault::NoName,
    Fault::NoKind,
    Fault::NoValue,
    Fault::NoReason,
    Fault::SaysNothing,
    Fault::SameName,
];

/// The faults of everything a person can use in `all`.
pub(super) fn faults(all: &[Heard]) -> Vec<(Fault, Heard)> {
    let mut out = Vec::new();
    let mut names: BTreeMap<(String, String, u64), usize> = BTreeMap::new();
    let key = |h: &Heard| (format!("{:?}", h.role), h.name.clone(), h.part.0);
    for h in all.iter().filter(|h| h.is_control()) {
        *names.entry(key(h)).or_default() += 1;
    }
    // (A choice is read with the name of its group: "Smooth outlines, 4×".)
    let grouped = |h: &Heard| h.part.1 == Role::RadioGroup;
    for h in all.iter().filter(|h| h.is_part() && h.name.is_empty()) {
        out.push((Fault::NoName, h.clone()));
    }
    for h in all.iter().filter(|h| h.is_control()) {
        let mut found = |fault| out.push((fault, h.clone()));
        if h.name.is_empty() {
            found(Fault::NoName);
        } else if h.says_nothing() && !(h.role == Role::RadioButton && grouped(h)) {
            found(Fault::SaysNothing);
        }
        if matches!(h.role, Role::Unknown | Role::Label) {
            found(Fault::NoKind);
        }
        if h.keeps_quiet() {
            found(Fault::NoValue);
        }
        if h.disabled && h.description.is_none() {
            found(Fault::NoReason);
        }
        // (Rows have the names people gave them, and say where they stand.)
        if !h.name.is_empty() && h.place.is_none() && names[&key(h)] > 1 {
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
        if let Some(chosen) = h.chosen {
            let _ = write!(out, " chosen={chosen}");
        }
        if let Some((at, count)) = h.place {
            let _ = write!(out, " {at} of {count}");
        }
        if let Some(level) = h.level {
            let _ = write!(out, " level={level}");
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
        .find(|h| h.inside == "Status bar" && h.name.contains("Nothing selected"))
        .expect("the note is in the tree");
    assert!(note.live, "{note:?}");
}

/// Every control in every place has a name and a kind, and says what it
/// holds.
#[test]
fn everything_has_a_name_a_kind_and_a_value() {
    let mut wrong = Wrong::default();
    places::each(|Place { name, harness, .. }| wrong.look(name, harness));
    wrong.none();
}

/// What is wrong over many places: each fault once, with the first place it
/// was found in.
#[derive(Default)]
pub(super) struct Wrong(BTreeMap<String, String>);

impl Wrong {
    /// Looks at all of `harness`, now showing the place `name`.
    pub(super) fn look<S>(&mut self, name: &str, harness: &egui_kittest::Harness<'_, S>) {
        for (fault, h) in faults(&heard(harness)) {
            let what = format!("{fault:?}: {:?} \"{}\" in \"{}\"", h.role, h.name, h.inside);
            let holds = h.value.map(|v| format!(" ({v})")).unwrap_or_default();
            let at = format!("{name}, at {:.0}, {:.0}", h.rect.min.x, h.rect.min.y);
            self.0.entry(format!("{what}{holds}")).or_insert(at);
        }
        for (what, at) in super::stops::faults(harness) {
            self.0.entry(what).or_insert(format!("{name}, at {at}"));
        }
    }

    /// Fails with every fault and its place, if there is one. CONTRIBUTING.md
    /// ("Every control says what it is") has what to do about each.
    pub(super) fn none(self) {
        let list: Vec<String> = (self.0.iter())
            .map(|(what, place)| format!("{what}: {place}"))
            .collect();
        super::write_out("wrong.txt", &list.join("\n"));
        assert!(
            list.is_empty(),
            "{} controls don't say what they are (CONTRIBUTING.md, Every control says what it \
             is):\n{}",
            list.len(),
            list.join("\n")
        );
    }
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
