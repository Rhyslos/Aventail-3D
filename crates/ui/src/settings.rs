//! The Settings window: every app-wide setting in one place, on pages in
//! four groups, with a search over all of them. Opened from Edit →
//! Settings… or with `Ctrl + ,`.
//!
//! - [`pages`]: the settings, each described once;
//! - `choices` and `rows`: how each kind of value is shown and changed;
//! - `window`: the window, with search (`searching`) and the question that
//!   puts everything back (`restoring`);
//! - `this_project`: the page with what the project keeps;
//! - [`held`]: the bridge to the structs parts of the app read them from.
//!
//! Switches you flip while working stay where you use them too (the units
//! in Attributes, the navigation picker in the viewport's corner, the grid
//! button); they show the same values here.

#[macro_use]
pub(crate) mod held;
pub(crate) mod choices;
pub(crate) mod pages;
pub(crate) mod restoring;
pub(crate) mod rows;
mod searching;
pub(crate) mod this_project;
pub(crate) mod window;

pub use held::{InUse, name_to_tell, settings_in, unreadable};
pub(crate) use window::{Around, Ask, SettingsWindow};

use egui::{Key, KeyboardShortcut, Modifiers};

/// Opens the Settings window.
pub const SETTINGS_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);

/// Forgets the skipped version.
pub(crate) const ASK_AGAIN: &str = crate::text!("Ask about it again");

/// Seconds typed as `90`, `90 s`, `2 min` or `2m`.
pub(crate) fn parse_seconds(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let (number, minutes) = match text.strip_suffix(r"min").or_else(|| text.strip_suffix('m')) {
        Some(number) => (number, true),
        None => (text.strip_suffix('s').unwrap_or(&text), false),
    };
    let n = crate::number_field::read(number)?;
    let n = if minutes { n * 60.0 } else { n };
    n.is_finite().then_some(n)
}

#[cfg(test)]
mod described_tests;
#[cfg(test)]
mod manual_table_tests;
