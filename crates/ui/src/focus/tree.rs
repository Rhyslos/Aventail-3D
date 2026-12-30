//! The last look at what screen readers are given, once a frame is drawn
//! ([`finish`], called by the keeper; [decision 0369](../../../../docs/decisions/0369-every-control-says-what-it-is.md)).
//!
//! A control says itself what it is, with its `widget_info` and what
//! [`super::telling`] has. Here stands what is the same for all of them, or
//! what only the toolkit's own parts leave open, so that no panel has to
//! think of it: lists are named by the button that opened them, what is in
//! a menu is a menu entry, a greyed-out control says why if what is round it
//! does, and the parts of the window come in the order they are read.
//!
//! A control without a name gets the words of the label straight before it on
//! its own line, as somebody reads it who sees it ([`by_the_label_before`]).
//! Beyond that nothing here gives a name to a control that has none: a test
//! walks through the app and fails on it (`workbench::access_tests`).

use crate::text::tr;
use egui::Id;
use egui::accesskit::{Action, HasPopup, Node, NodeId, Role, Toggled, TreeUpdate};
use std::collections::{HashMap, HashSet};

/// What was noted for the last look while the frame was drawn.
#[derive(Debug, Default)]
pub(super) struct Notes {
    /// Why controls are greyed out: the control's own reason, or that of all
    /// in a part.
    pub(super) reasons: HashMap<NodeId, String>,
    /// What is read last of all beside it.
    pub(super) last: Vec<NodeId>,
    /// Rows laid out from the right, read from the left.
    pub(super) backwards: Vec<NodeId>,
    /// The dock: its own lines and handles say nothing.
    pub(super) docks: Vec<NodeId>,
    /// Lists with a name of their own, and what opens each.
    pub(super) openers: Vec<(Id, Id)>,
    /// Lists open now, and what opened each.
    pub(super) opened: Vec<(NodeId, NodeId)>,
    /// The whole of each thing that floats, as the toolkit makes it.
    pub(super) floating: HashSet<NodeId>,
}

/// Beyond this a number has no end: a reader would say "0 to 1.8 times ten to
/// the 308".
const NO_END: f64 = 1.0e9;

/// The longest text above a control that is its name, and not a sentence.
const LABEL: usize = 40;

/// The sign the toolkit puts behind the name of an entry that opens a list.
const OPENS: char = '⏵';

/// The tree of one frame, to look things up in.
struct Tree<'t> {
    nodes: &'t mut Vec<(NodeId, Node)>,
    at: HashMap<NodeId, usize>,
    parent: HashMap<NodeId, NodeId>,
}

impl<'t> Tree<'t> {
    fn new(nodes: &'t mut Vec<(NodeId, Node)>) -> Self {
        let at = nodes.iter().enumerate().map(|(i, (id, _))| (*id, i));
        let at = at.collect();
        let mut parent = HashMap::new();
        for (id, node) in nodes.iter() {
            for child in node.children() {
                parent.insert(*child, *id);
            }
        }
        Self { nodes, at, parent }
    }

    fn get(&self, id: NodeId) -> Option<&Node> {
        let (_, node) = self.nodes.get(*self.at.get(&id)?)?;
        Some(node)
    }

    fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        let (_, node) = self.nodes.get_mut(*self.at.get(&id)?)?;
        Some(node)
    }

    /// `id` and what it is in, from the inside out.
    fn up(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        std::iter::successors(Some(id), |id| self.parent.get(id).copied())
    }

    /// All in `id`, in reading order, without what is in anything `stop`
    /// says.
    fn inside(&self, id: NodeId, stop: impl Fn(NodeId) -> bool) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut open: Vec<NodeId> = self.children(id).rev().collect();
        while let Some(id) = open.pop() {
            out.push(id);
            if !stop(id) {
                open.extend(self.children(id).rev());
            }
        }
        out
    }

    fn children(&self, id: NodeId) -> impl DoubleEndedIterator<Item = NodeId> + '_ {
        let children = self.get(id).map_or(&[][..], Node::children);
        children.iter().copied()
    }

    /// What `id` is called: by its own words, or those of its label.
    fn name(&self, id: NodeId) -> Option<String> {
        let node = self.get(id)?;
        let own = |node: &Node| match node.role() {
            Role::Label => node.value().map(str::to_string),
            _ => node.label().map(str::to_string),
        };
        let by_label = || {
            let labels = node.labelled_by().iter();
            labels.filter_map(|id| self.get(*id)).find_map(own)
        };
        own(node).or_else(by_label).filter(|n| !n.trim().is_empty())
    }

    /// Whether `id` has neither a name nor a kind.
    fn blank(&self, id: NodeId) -> bool {
        self.get(id).is_some_and(|n| n.role() == Role::Unknown) && self.name(id).is_none()
    }

    /// The label straight before `id` on its line, or straight above it as in
    /// a narrow panel, with nothing but a slider of the same name between
    /// them.
    fn label_before(&self, id: NodeId) -> Option<NodeId> {
        let number = self.get(id)?.role() == Role::SpinButton;
        let line = self.get(id)?.bounds()?;
        let mut at = id;
        let mut slider_passed = false;
        loop {
            let before = self.before(at)?;
            let node = self.get(before)?;
            let there = node.bounds()?;
            // Side by side: they share half of the lower one's height.
            let shared = line.y1.min(there.y1) - line.y0.max(there.y0);
            let least = (line.y1 - line.y0).min(there.y1 - there.y0);
            let beside = shared >= 0.5 * least;
            let gap = line.y0 - there.y1;
            let short = |id| self.name(id).is_some_and(|n| n.chars().count() <= LABEL);
            let above = (-1.0..=8.0).contains(&gap) && short(before);
            if !beside && !above {
                return None;
            }
            match node.role() {
                Role::Label | Role::Heading => return self.name(before).map(|_| before),
                Role::CheckBox | Role::RadioButton if beside => return Some(before),
                Role::Slider if number && !slider_passed => {
                    slider_passed = true;
                    at = before;
                }
                _ => return None,
            }
        }
    }

    fn is_text(&self, id: NodeId) -> bool {
        let role = self.get(id).map(Node::role);
        matches!(role, Some(Role::Label | Role::Heading))
    }

    /// What `id` is called behind the tick (or the round mark) `tick`:
    /// "Radial: how much".
    fn behind_a_tick(&self, id: NodeId, tick: NodeId) -> Option<String> {
        let name = self.name(tick).or_else(|| {
            let label = self.label_before(tick).filter(|id| self.is_text(*id))?;
            self.name(label)
        })?;
        let number = matches!(self.get(id)?.role(), Role::SpinButton | Role::Slider);
        Some(if number {
            crate::trf!("{}: how much", name)
        } else {
            crate::trf!("{}: which", name)
        })
    }

    /// What is read straight before `id` in the same part, whatever the two
    /// are laid out in.
    fn before(&self, id: NodeId) -> Option<NodeId> {
        let plain = |id: NodeId| {
            self.get(id)
                .is_some_and(|n| n.role() == Role::GenericContainer)
        };
        let mut at = id;
        loop {
            let parent = *self.parent.get(&at)?;
            let before = self.children(parent).take_while(|c| *c != at);
            let last = before
                .filter_map(|c| match plain(c) {
                    true => self
                        .inside(c, |id| !plain(id))
                        .into_iter()
                        .rfind(|id| !plain(*id)),
                    false => Some(c),
                })
                .last();
            match last {
                Some(last) => return Some(last),
                None if plain(parent) => at = parent,
                None => return None,
            }
        }
    }

    /// Leaves `id` out for a reader; what is in it stays.
    fn leave_out(&mut self, id: NodeId) {
        if let Some(node) = self.get_mut(id) {
            node.set_role(Role::GenericContainer);
        }
    }
}

/// Goes over all of `update`, with what was noted this frame.
pub(super) fn finish(update: &mut TreeUpdate, notes: &Notes) {
    let root = update.tree.as_ref().map(|t| t.root);
    let mut tree = Tree::new(&mut update.nodes);
    if let Some(root) = root.and_then(|id| tree.get_mut(id)) {
        // The app's words are English until another package is made for them.
        root.set_language("en");
    }
    for (_, node) in tree.nodes.iter_mut() {
        links(node);
    }
    decoration(&mut tree, notes);
    for at in 0..tree.nodes.len() {
        let Some((_, node)) = tree.nodes.get_mut(at) else {
            continue;
        };
        // (Its text can be marked with the mouse: that is no press.)
        if node.role() == Role::Label && !node.supports_action(Action::Focus) {
            node.remove_action(Action::Click);
        }
        no_far_ends(node);
        lists_behind(node);
    }
    places(&mut tree);
    by_the_label_before(&mut tree);
    reasons(&mut tree, notes);
    for (list, by) in &notes.opened {
        opened(&mut tree, *list, *by);
    }
    sets(&mut tree);
    places(&mut tree);
    order(&mut tree, notes);
}

/// Every part is somewhere on the screen: a group that didn't say where is
/// where the things in it are. One with nothing in it is nothing.
fn places(tree: &mut Tree<'_>) {
    let without: Vec<NodeId> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() != Role::GenericContainer && n.bounds().is_none())
        .map(|(id, _)| *id)
        .collect();
    let root = without
        .iter()
        .copied()
        .find(|id| !tree.parent.contains_key(id));
    for id in without.into_iter().filter(|id| Some(*id) != root) {
        let inside = tree.inside(id, |_| false);
        let all = inside.iter().filter_map(|id| tree.get(*id)?.bounds());
        match all.reduce(|a, b| a.union(b)) {
            Some(whole) => {
                if let Some(node) = tree.get_mut(id) {
                    node.set_bounds(whole);
                }
            }
            None => tree.leave_out(id),
        }
    }
}

/// A link whose words can be marked is told by the toolkit as plain words
/// without words: it keeps its name, and is a link again.
fn links(node: &mut Node) {
    let words = node.label().is_some_and(|l| !l.trim().is_empty());
    if node.role() == Role::Label && node.supports_action(Action::Focus) && words {
        node.set_role(Role::Link);
        node.clear_value();
    }
}

/// The toolkit's own lines, handles and scroll bars: nothing a reader can
/// use, or that isn't there otherwise.
fn decoration(tree: &mut Tree<'_>, notes: &Notes) {
    let mut out: Vec<NodeId> = Vec::new();
    for (id, node) in tree.nodes.iter() {
        let bare = match node.role() {
            // A window's edges, to pull.
            Role::Splitter => tree.name(*id).is_none(),
            // The ground of what floats, and what is only there to be
            // dragged (a list is, with a finger).
            Role::Unknown => {
                let used = [Action::Focus, Action::Click];
                let used = used.into_iter().any(|a| node.supports_action(a));
                (notes.floating.contains(id) || !used) && tree.name(*id).is_none()
            }
            // A label with nothing in it keeps a place.
            Role::Label => tree.name(*id).is_none(),
            _ => false,
        };
        if bare {
            out.push(*id);
        }
    }
    for (_, node) in tree.nodes.iter_mut() {
        // (There for whoever draws and measures, not for a reader.)
        if node.role() == Role::ScrollBar {
            node.set_hidden();
        }
    }
    for dock in &notes.docks {
        // (A panel is a place with a name: what is blank in it is a fault.)
        let inside = tree.inside(*dock, |id| {
            tree.get(id).is_some_and(|n| n.role() == Role::TabPanel)
        });
        out.extend(inside.into_iter().filter(|id| tree.blank(*id)));
    }
    for id in out {
        tree.leave_out(id);
    }
}

/// A number without an end has none for a reader either.
fn no_far_ends(node: &mut Node) {
    if node.min_numeric_value().is_some_and(|v| v <= -NO_END) {
        node.clear_min_numeric_value();
    }
    if node.max_numeric_value().is_some_and(|v| v >= NO_END) {
        node.clear_max_numeric_value();
    }
}

/// An entry with an arrow behind it opens a list: said in the way a reader
/// knows, not as a sign.
fn lists_behind(node: &mut Node) {
    let Some(name) = node.label().and_then(|l| l.trim_end().strip_suffix(OPENS)) else {
        return;
    };
    let name = name.trim_end().to_string();
    node.set_label(name);
    node.set_has_popup(HasPopup::Menu);
    super::telling::set_open(node, false);
}

/// What a control is that can take the name of a label.
fn takes_a_name(role: Role) -> bool {
    matches!(
        role,
        Role::SpinButton
            | Role::Slider
            | Role::ComboBox
            | Role::CheckBox
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::ColorWell
            | Role::RadioGroup
    )
}

/// Names each control that has no name by the label straight before it on
/// the same line: "Distance", then a field. A slider's number has the
/// slider's name; a field behind a tick is how much of what is ticked. An
/// empty text field that says in grey what goes in it is called that.
fn by_the_label_before(tree: &mut Tree<'_>) {
    let nameless: Vec<NodeId> = tree
        .nodes
        .iter()
        .filter(|(id, n)| takes_a_name(n.role()) && tree.name(*id).is_none())
        .map(|(id, _)| *id)
        .collect();
    // (All first: a slider's number looks for the slider's label.)
    let named: Vec<(NodeId, Named)> = nameless
        .into_iter()
        .filter_map(|id| {
            let hint = tree.get(id)?.placeholder().map(str::to_string);
            let named = match (tree.label_before(id), hint) {
                (Some(label), _) if tree.is_text(label) => Named::By(label),
                (Some(tick), _) => Named::As(tree.behind_a_tick(id, tick)?),
                (None, Some(hint)) => Named::As(hint),
                (None, None) => return None,
            };
            Some((id, named))
        })
        .collect();
    for (id, named) in named {
        if let Some(node) = tree.get_mut(id) {
            node.clear_label();
            match named {
                Named::By(label) => node.set_labelled_by(vec![label]),
                Named::As(name) => node.set_label(name),
            }
        }
    }
}

/// Where a control without a name gets one.
enum Named {
    /// From this label.
    By(NodeId),
    /// These words.
    As(String),
}

/// A greyed-out control says why: its own reason, or that of what it is in.
fn reasons(tree: &mut Tree<'_>, notes: &Notes) {
    if notes.reasons.is_empty() {
        return;
    }
    let greyed: Vec<NodeId> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.is_disabled() && n.role() != Role::GenericContainer)
        .map(|(id, _)| *id)
        .collect();
    for id in greyed {
        let why = tree.up(id).find_map(|id| notes.reasons.get(&id)).cloned();
        if let (Some(why), Some(node)) = (why, tree.get_mut(id)) {
            node.set_description(why);
        }
    }
}

/// `list` is open, opened by `by`: it has that one's name, what is in it is
/// told as entries, and `by` says that it is open.
fn opened(tree: &mut Tree<'_>, list: NodeId, by: NodeId) {
    let name = tree.name(by);
    // (Not the button's name alone: that is there already.)
    let name = |whole: Role| {
        let name = name.as_deref()?;
        let name = keys_in(name).map_or(name, |keys| name.trim_end_matches(&keys).trim_end());
        Some(match whole {
            Role::Menu => crate::trf!("{} menu", name),
            Role::ListBox => crate::trf!("Choices for {}", name),
            _ => crate::trf!("Settings of {}", name),
        })
    };
    let from_box = tree.get(by).is_some_and(|n| n.role() == Role::ComboBox);
    let entries = tree.inside(list, |_| false);
    // Whoever opened it is outside it.
    if entries.contains(&by) {
        return;
    }
    let is = |id: &NodeId, roles: &[Role]| tree.get(*id).is_some_and(|n| roles.contains(&n.role()));
    let more = [
        Role::SpinButton,
        Role::Slider,
        Role::TextInput,
        Role::MultilineTextInput,
        Role::ComboBox,
        Role::ColorWell,
        Role::Canvas,
        Role::Unknown,
    ];
    let settings = entries.iter().any(|id| is(id, &more));
    let whole = match (settings, from_box) {
        (true, _) => Role::Group,
        (false, true) => Role::ListBox,
        (false, false) => Role::Menu,
    };
    for id in &entries {
        let Some(node) = tree.get_mut(*id) else {
            continue;
        };
        match whole {
            Role::Menu => menu_entry(node),
            Role::ListBox => list_entry(node),
            _ => {}
        }
    }
    if tree.get(by).is_some_and(|n| n.role() == Role::ColorWell) {
        toolkits_colours(tree, &entries);
    }
    if let Some(node) = tree.get_mut(list) {
        node.set_role(whole);
        if let Some(name) = name(whole) {
            node.set_label(name);
        }
    }
    if let Some(node) = tree.get_mut(by) {
        if whole == Role::Menu {
            node.set_has_popup(HasPopup::Menu);
        }
        super::telling::set_open(node, true);
    }
}

/// The toolkit's own list for a colour: its numbers have a letter before
/// them, one button is a picture, and the grounds to drag in do what the
/// numbers do.
fn toolkits_colours(tree: &mut Tree<'_>, entries: &[NodeId]) {
    for id in entries {
        if tree.blank(*id) {
            tree.leave_out(*id);
            continue;
        }
        let Some(node) = tree.get_mut(*id) else {
            continue;
        };
        if node.role() == Role::Button && node.label() == Some("📋") {
            node.set_label(tr("Copy the colour's numbers"));
        }
        let nameless = node.label().is_none_or(str::is_empty);
        if node.role() != Role::SpinButton || !nameless {
            continue;
        }
        let name = match node.value().and_then(|v| v.split_whitespace().next()) {
            Some("R") => tr("Red"),
            Some("G") => tr("Green"),
            Some("B") => tr("Blue"),
            Some("A") => tr("See-through"),
            Some("H") => tr("Hue"),
            Some("S") => tr("Saturation"),
            Some("V") => tr("Lightness"),
            _ => continue,
        };
        node.set_label(name);
    }
}

fn menu_entry(node: &mut Node) {
    let role = match (node.role(), node.toggled()) {
        (Role::Button, None) => Role::MenuItem,
        (Role::Button, Some(_)) | (Role::CheckBox, _) => Role::MenuItemCheckBox,
        (Role::RadioButton, _) => Role::MenuItemRadio,
        _ => return,
    };
    node.set_role(role);
    if let Some(keys) = keys_in(node.label().unwrap_or_default()) {
        node.set_keyboard_shortcut(keys);
    }
}

/// The keys that stand behind a menu entry's name. (They stay in the name as
/// well: AccessKit doesn't hand its field for keys on to Windows yet.)
pub(super) fn keys_in(name: &str) -> Option<String> {
    let (_, last) = name.trim_end().rsplit_once(' ')?;
    let chord = last.split_once('+').is_some_and(|(first, rest)| {
        matches!(first, "Ctrl" | "Alt" | "Shift" | "Cmd" | "Option") && !rest.is_empty()
    });
    let single = || {
        egui::Key::from_name(last).is_some() && last.starts_with(|c: char| c.is_ascii_uppercase())
    };
    (chord || single()).then(|| last.to_string())
}

fn list_entry(node: &mut Node) {
    if !matches!(node.role(), Role::Button | Role::RadioButton) {
        return;
    }
    let chosen = node.toggled() == Some(Toggled::True);
    node.set_role(Role::ListBoxOption);
    node.clear_toggled();
    node.set_selected(chosen);
}

/// Tabs beside each other are a row of tabs, and every list knows how many
/// there are in it. (Windows is told the number by the list, not the row.)
fn sets(tree: &mut Tree<'_>) {
    let mut sizes: HashMap<NodeId, usize> = HashMap::new();
    let mut entries: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    let mut rows_of_tabs = HashSet::new();
    let all: Vec<NodeId> = tree.nodes.iter().map(|(id, _)| *id).collect();
    for id in all {
        let Some(node) = tree.get(id) else { continue };
        let (role, size) = (node.role(), node.size_of_set());
        let numbered = node.position_in_set().is_some();
        let list = tree.up(id).skip(1).find(|id| {
            let role = tree.get(*id).map(Node::role);
            role.is_some_and(|r| r != Role::GenericContainer)
                || (rows_of_tabs.contains(id) && role.is_some())
        });
        if role == Role::Tab
            && let Some(row) = tree.parent.get(&id).copied()
            && let Some(size) = size
        {
            rows_of_tabs.insert(row);
            sizes.insert(row, size);
        } else if let (true, Some(size), Some(list)) = (numbered, size, list) {
            sizes.insert(list, size);
        } else if role == Role::ListBoxOption
            && let Some(list) = list
        {
            entries.entry(list).or_default().push(id);
        }
    }
    for row in rows_of_tabs {
        if let Some(node) = tree.get_mut(row)
            && node.role() == Role::GenericContainer
        {
            node.set_role(Role::TabList);
        }
    }
    for (list, size) in sizes {
        let holds = |role: Role| {
            matches!(
                role,
                Role::ListBox | Role::List | Role::Tree | Role::TabList | Role::Menu
            )
        };
        if let Some(node) = tree.get_mut(list)
            && holds(node.role())
        {
            node.set_size_of_set(size);
        }
    }
    // A drop-down's own entries, which nobody has counted.
    for (list, _) in entries {
        if tree.get(list).is_none_or(|n| n.size_of_set().is_some()) {
            continue;
        }
        let inside = tree.inside(list, |_| false);
        let options: Vec<NodeId> = inside
            .into_iter()
            .filter(|id| {
                tree.get(*id)
                    .is_some_and(|n| n.role() == Role::ListBoxOption)
            })
            .collect();
        for (i, id) in options.iter().enumerate() {
            if let Some(node) = tree.get_mut(*id) {
                node.set_position_in_set(i);
            }
        }
        if let Some(node) = tree.get_mut(list) {
            node.set_size_of_set(options.len());
        }
    }
}

/// Puts the parts into the order in which they are read, wherever they were
/// drawn first.
fn order(tree: &mut Tree<'_>, notes: &Notes) {
    for id in &notes.backwards {
        if let Some(node) = tree.get_mut(*id) {
            let mut children = node.children().to_vec();
            children.reverse();
            node.set_children(children);
        }
    }
    for id in &notes.last {
        // (A panel is a few boxes, one in the other, with nothing else.)
        let mut whole = *id;
        while let Some(parent) = tree.parent.get(&whole).copied()
            && tree.children(parent).count() == 1
        {
            whole = parent;
        }
        let Some(parent) = tree.parent.get(&whole).copied() else {
            continue;
        };
        // (The dock's panels are beside the window's own box, not in it: last
        // is after them too.)
        let Some(window) = tree.up(parent).last() else {
            continue;
        };
        for (id, holds) in [(parent, false), (window, true)] {
            if let Some(node) = tree.get_mut(id) {
                let mut children = node.children().to_vec();
                children.retain(|c| *c != whole);
                children.extend(holds.then_some(whole));
                node.set_children(children);
            }
        }
        tree.parent.insert(whole, window);
    }
}

/// "open" or "closed", for what folds or opens a list.
pub(super) fn open_word(open: bool) -> &'static str {
    if open { tr("open") } else { tr("closed") }
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
