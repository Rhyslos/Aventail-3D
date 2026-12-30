//! What a person has chosen.

use crate::{Setting, Value};
use std::collections::BTreeMap;

/// The settings a person has changed, each on its own: the setting's id,
/// and its value as text (RON).
///
/// - **Only what differs from the standard is here**, so a better standard
///   reaches everyone who never chose another value.
/// - **What this version can't read stays as it is:** a value from a newer
///   version, or a setting it doesn't know. The standard is used meanwhile,
///   and going back to that version finds the value still there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    chosen: BTreeMap<String, String>,
}

impl Settings {
    /// The value in use: the one chosen, or the standard.
    pub fn get<T: Value>(&self, setting: &Setting<T>) -> T {
        self.chosen(setting)
            .unwrap_or_else(|| setting.standard.clone())
    }

    /// The value chosen; `None` for one that never was, or can't be read.
    pub fn chosen<T: Value>(&self, setting: &Setting<T>) -> Option<T> {
        setting.read(self.chosen.get(setting.id)?)
    }

    /// Whether there is a value for `setting` that can't be read.
    pub fn is_unreadable<T: Value>(&self, setting: &Setting<T>) -> bool {
        self.chosen.contains_key(setting.id) && self.chosen(setting).is_none()
    }

    /// Chooses `value`. The standard isn't kept: it is what there is when
    /// nothing is chosen.
    pub fn set<T: Value>(&mut self, setting: &Setting<T>, value: T) {
        if value == setting.standard {
            self.chosen.remove(setting.id);
        } else if let Some(text) = Setting::write(&value) {
            self.chosen.insert(setting.id.to_string(), text);
        }
    }

    /// Makes the setting called `id` what it is in `other`: chosen or not.
    pub fn take(&mut self, id: &str, other: &Self) {
        match other.chosen.get(id) {
            Some(text) => self.chosen.insert(id.to_string(), text.clone()),
            None => self.chosen.remove(id),
        };
    }

    /// Whether the setting called `id` has a value of the person's, even
    /// one that can't be read.
    pub fn is_changed(&self, id: &str) -> bool {
        self.chosen.contains_key(id)
    }

    /// Puts the setting called `id` back to standard.
    pub fn put_back(&mut self, id: &str) {
        self.chosen.remove(id);
    }

    /// Everything chosen, as the file keeps it: each setting's id and its
    /// value as text.
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.chosen.iter().map(|(id, text)| (&**id, &**text))
    }
}

impl<I: Into<String>, V: Into<String>> FromIterator<(I, V)> for Settings {
    /// The settings kept as these ids and texts.
    fn from_iter<A: IntoIterator<Item = (I, V)>>(texts: A) -> Self {
        Self {
            chosen: texts
                .into_iter()
                .map(|(id, text)| (id.into(), text.into()))
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
