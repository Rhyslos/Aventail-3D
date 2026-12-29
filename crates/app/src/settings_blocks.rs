//! Reads one remembered setting's text, giving up as little as possible
//! ([decision 0362](../../../docs/decisions/0362-settings-faults-first.md)).
//!
//! Most settings are kept in blocks: one text with many values in it,
//! such as `(tab_sleep:Never,high_contrast:true)`. Read as a whole, one
//! value this version doesn't know (a choice a newer one wrote, a hand's
//! slip) fails the lot, and some sixty settings used to go back to
//! standard without a word. Here, a block that can't be read whole is
//! taken apart: each value is tried on its own, those that read are kept,
//! those that don't are looked into in the same way, and what is left out
//! is named, to be said to the person.
//!
//! It knows nothing of any setting. All it needs is that a block with
//! only one of its values is a whole block, which `#[serde(default)]`
//! gives them.

use serde::de::DeserializeOwned;
use std::collections::BTreeSet;
use words::{tr, trf};

/// How deep it looks into values within values.
const DEEPEST: usize = 8;
/// How many values a block may have for each to be left out in turn: the
/// largest has some sixty, and a long list is tried item by item instead.
const MOST_LEFT_OUT_IN_TURN: usize = 200;
/// How many of the values left out are named.
const NAMED: usize = 5;

/// A setting read from its text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Read<T> {
    /// What could be read (`None`: nothing).
    pub(crate) value: Option<T>,
    /// Where in the block the values left out were: empty for the block
    /// itself, `snap angle` for a value within a value.
    pub(crate) lost: Vec<String>,
}

/// Reads `text`, whole if that works, else value by value.
pub(crate) fn read<T: DeserializeOwned>(text: &str) -> Read<T> {
    if let Ok(value) = ron::from_str(text) {
        return Read {
            value: Some(value),
            lost: Vec::new(),
        };
    }
    let mut mending = Mending {
        reads: &|text| ron::from_str::<T>(text).is_ok(),
        lost: BTreeSet::new(),
    };
    let mended = mending.mend(text, &Around::default(), 0);
    let value = mended.and_then(|text| ron::from_str(&text).ok());
    if value.is_none() {
        mending.lost = BTreeSet::from([String::new()]);
    }
    Read {
        value,
        lost: mending.lost.into_iter().collect(),
    }
}

/// What stands round a value inside its block, so it can be tried on its
/// own: `(snap:(` before and `))` after.
#[derive(Debug, Clone, Default)]
struct Around {
    before: String,
    after: String,
    /// The names on the way in, for saying what was left out.
    name: String,
}

impl Around {
    fn with(&self, value: &str) -> String {
        format!("{}{value}{}", self.before, self.after)
    }

    /// Inside `parts`, at the value written `label` (`name:`, or nothing
    /// in a list).
    fn inside(&self, parts: &Parts<'_>, label: &str) -> Self {
        let own = label.trim_end_matches(':').trim().trim_matches('"');
        let name = match (self.name.is_empty(), own.is_empty()) {
            (_, true) => self.name.clone(),
            (true, false) => own.to_string(),
            (false, false) => format!("{} {own}", self.name),
        };
        Self {
            before: format!("{}{}{}{label}", self.before, parts.head, parts.open),
            after: format!("{}{}", parts.close, self.after),
            name,
        }
    }
}

struct Mending<'a> {
    /// Whether a whole block's text reads.
    reads: &'a dyn Fn(&str) -> bool,
    lost: BTreeSet<String>,
}

impl Mending<'_> {
    /// `text` without what can't be read in it; `None` if nothing is left.
    fn mend(&mut self, text: &str, around: &Around, depth: usize) -> Option<String> {
        let parts = (depth < DEEPEST).then(|| Parts::of(text)).flatten()?;
        let lost_before = self.lost.clone();
        let mended = self
            .mend_the_only_fault(&parts, around, depth)
            .or_else(|| self.mend_each(&parts, around, depth));
        if mended.is_none() {
            // Lost as a whole: its parts aren't named too.
            self.lost = lost_before;
        }
        mended
    }

    /// `parts` without the one that keeps it from reading, if it is only
    /// one: a value with others it can't do without (a brush and its name)
    /// can't be tried value by value.
    fn mend_the_only_fault(
        &mut self,
        parts: &Parts<'_>,
        around: &Around,
        depth: usize,
    ) -> Option<String> {
        if parts.parts.len() > MOST_LEFT_OUT_IN_TURN || parts.parts.iter().any(|p| p.cut) {
            return None;
        }
        let all: Vec<&str> = parts.parts.iter().map(|p| p.text).collect();
        (0..all.len()).rev().find_map(|at| {
            let mut texts = all.clone();
            let bad = texts.remove(at);
            let without = parts.joined(&texts);
            if texts.is_empty() || !(self.reads)(&around.with(&without)) {
                return None;
            }
            let (label, value) = named(bad);
            if !label.is_empty() && texts.iter().any(|t| named(t).0 == label) {
                // It is there twice: nothing is lost with the second.
                return Some(without);
            }
            let inside = around.inside(parts, label);
            let whole = self.mend(value, &inside, depth + 1).map(|value| {
                let text = format!("{label}{value}");
                let mut texts = all.clone();
                texts[at] = &text;
                parts.joined(&texts)
            });
            match whole.filter(|text| (self.reads)(&around.with(text))) {
                Some(whole) => Some(whole),
                None => {
                    self.lose(&inside);
                    Some(without)
                }
            }
        })
    }

    /// `parts` with those that read on their own, or could be mended.
    fn mend_each(&mut self, parts: &Parts<'_>, around: &Around, depth: usize) -> Option<String> {
        let mut kept: Vec<String> = Vec::new();
        let mut names = BTreeSet::new();
        for part in &parts.parts {
            let (label, value) = named(part.text);
            let inside = around.inside(parts, label);
            // The last value of a text that was cut off may have been cut
            // itself: 4 of 45.
            let good = if !part.cut && (self.reads)(&inside.with(value)) {
                Some(part.text.to_string())
            } else {
                let mended = self.mend(value, &inside, depth + 1);
                if mended.is_none() {
                    self.lose(&inside);
                }
                mended.map(|value| format!("{label}{value}"))
            };
            // A value written twice fails the block: the first one stays.
            if let Some(good) = good
                && (label.is_empty() || names.insert(label.trim()))
            {
                kept.push(good);
            }
        }
        let text = parts.joined(&kept);
        (!kept.is_empty() && (self.reads)(&around.with(&text))).then_some(text)
    }

    fn lose(&mut self, inside: &Around) {
        self.lost.insert(inside.name.replace('_', " "));
    }
}

/// A value taken apart: `Some(` or `(`, what is between its commas, `)`.
#[derive(Debug, PartialEq)]
struct Parts<'a> {
    /// What stands before the bracket: `Some`, a struct's name, nothing.
    head: &'a str,
    open: char,
    close: char,
    parts: Vec<Part<'a>>,
}

#[derive(Debug, PartialEq)]
struct Part<'a> {
    text: &'a str,
    /// Whether the text ended before it did.
    cut: bool,
}

impl<'a> Parts<'a> {
    /// `parts` put together as this value was.
    fn joined<T: AsRef<str>>(&self, parts: &[T]) -> String {
        let parts: Vec<&str> = parts.iter().map(AsRef::as_ref).collect();
        format!(
            "{}{}{}{}",
            self.head,
            self.open,
            parts.join(","),
            self.close
        )
    }

    /// `text` taken apart, unless it is a single value.
    fn of(text: &'a str) -> Option<Self> {
        let text = text.trim();
        let start = text.find(['(', '[', '{'])?;
        let (head, rest) = text.split_at(start);
        let name = |c: char| c.is_alphanumeric() || c == '_' || c.is_whitespace();
        if !head.chars().all(name) {
            return None;
        }
        let mut letters = rest.char_indices();
        let (_, open) = letters.next()?;
        let close = match open {
            '(' => ')',
            '[' => ']',
            _ => '}',
        };
        let mut parts = Vec::new();
        let mut depth = 0usize;
        let mut quote = None;
        let mut from = open.len_utf8();
        let mut add = |text: &'a str, cut| {
            let text = text.trim();
            if !text.is_empty() {
                parts.push(Part { text, cut });
            }
        };
        let mut closed = false;
        while let Some((at, c)) = letters.next() {
            match (quote, c) {
                (Some(_), '\\') => {
                    letters.next();
                }
                (Some(q), _) if c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '(' | '[' | '{') => depth += 1,
                (None, ')' | ']' | '}') if depth > 0 => depth -= 1,
                (None, ')' | ']' | '}') => {
                    add(&rest[from..at], false);
                    closed = true;
                    break;
                }
                (None, ',') if depth == 0 => {
                    add(&rest[from..at], false);
                    from = at + c.len_utf8();
                }
                _ => {}
            }
        }
        if !closed {
            add(&rest[from..], true);
        }
        Some(Self {
            head: head.trim(),
            open,
            close,
            parts,
        })
    }
}

/// `name:value` as `name:` and `value`; a value without a name whole.
fn named(part: &str) -> (&str, &str) {
    let mut quoted = false;
    let mut before = '\0';
    for (at, c) in part.char_indices() {
        match c {
            '"' if before != '\\' => quoted = !quoted,
            ':' if !quoted => return part.split_at(at + 1),
            '(' | '[' | '{' if !quoted => break,
            _ => {}
        }
        before = c;
    }
    ("", part)
}

/// What to say of the values left out while reading the settings, if any:
/// `lost` has each block's plain name (empty for the one with most of the
/// app's settings, whose values speak for themselves) and where in it they
/// were.
pub(crate) fn note(lost: &[(&str, String)]) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for (block, place) in lost {
        let name = match (block.is_empty(), place.is_empty()) {
            (true, true) => tr("the settings").to_string(),
            (true, false) => place.clone(),
            (false, true) => (*block).to_string(),
            (false, false) => format!("{block} ({place})"),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let more = names.len().saturating_sub(NAMED);
    names.truncate(NAMED);
    let list = names.join(", ");
    match (list.is_empty(), more) {
        (true, _) => None,
        (false, 0) => Some(trf!(
            "Some settings couldn't be read, so they are the standard ones: {}. All your other \
             settings are as you left them.",
            list
        )),
        (false, more) => Some(trf!(
            "Some settings couldn't be read, so they are the standard ones: {} and {} more. All \
             your other settings are as you left them.",
            list,
            more
        )),
    }
}

#[cfg(test)]
#[path = "settings_blocks_tests.rs"]
mod tests;
