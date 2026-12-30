//! The bridge between the settings, each on its own
//! ([`config::Settings`]), and the structs that parts of the app read them
//! from ([`InUse`]: [`ViewOptions`] and eight others), which are older.
//!
//! The lists in [`pages`] say which value is where. [`put`] fills the
//! structs from the settings and [`take`] brings back what was changed in
//! them, so menus and panels go on changing a field, and nothing else
//! needs to know.

use super::pages;
use crate::autosave::AutosaveSettings;
use crate::script_commands::ScriptSettings;
use crate::theme::Accent;
use crate::tool_menu::ToolMenuSettings;
use crate::undo_memory::UndoMemory;
use crate::units::Units;
use crate::viewport::ViewOptions;
use crate::workbench::{ExportSettings, UvSettings};
use config::{Setting, Settings, Value};
use std::sync::LazyLock;

/// The settings where the app reads them: everything that is one for the
/// whole app and not a list of things a person made. The tabs hand it to
/// each other whole.
#[derive(Debug, Clone, PartialEq)]
pub struct InUse {
    /// What the view shows, and most of the Settings window.
    pub view: ViewOptions,
    /// The accent colour.
    pub accent: Accent,
    /// The units new projects start with.
    pub new_units: Units,
    /// How much memory the undo history may fill.
    pub undo_memory: UndoMemory,
    /// How backup copies are made.
    pub autosave: AutosaveSettings,
    /// How the tool menu looks and opens.
    pub tool_menu: ToolMenuSettings,
    /// What the UV tools are set to.
    pub uv: UvSettings,
    /// The last export's choices.
    pub export: ExportSettings,
    /// What is set up for scripts.
    pub scripts: ScriptSettings,
    /// How strongly the picture over the views shows while painting, 0 to
    /// 1 (decision 0353).
    pub picture_shown: f32,
}

impl Default for InUse {
    fn default() -> Self {
        Self {
            view: ViewOptions::default(),
            accent: Accent::default(),
            new_units: Units::default(),
            undo_memory: UndoMemory::default(),
            autosave: AutosaveSettings::default(),
            tool_menu: ToolMenuSettings::default(),
            uv: UvSettings::default(),
            export: ExportSettings::default(),
            scripts: ScriptSettings::default(),
            picture_shown: pages::painting::PICTURE_SHOWN.standard,
        }
    }
}

impl InUse {
    /// The structs of an app that starts with `settings`.
    pub fn of(settings: &Settings) -> Self {
        let mut places = Self::default();
        put(settings, &mut places);
        places
    }
}

/// What the structs start with.
static STANDARD: LazyLock<InUse> = LazyLock::new(InUse::default);

/// One value the app keeps, whatever its type.
pub(crate) trait Held: Sync {
    /// Its id in the settings file.
    fn id(&self) -> &'static str;
    /// Its name, in English.
    fn name(&self) -> &'static str;
    /// Whether putting everything back to standard puts it back: a setting
    /// in the Settings window, not what is remembered from elsewhere or
    /// what the person made.
    fn in_window(&self) -> bool;
    /// Whether it is something the person made, with a row in the window.
    fn is_made(&self) -> bool {
        false
    }
    /// Whether its value in `settings` can't be read.
    fn is_unreadable(&self, settings: &Settings) -> bool;
    /// Fills its place in the structs, if it has one, from `settings`.
    fn put(&self, settings: &Settings, places: &mut InUse);
    /// Brings its value in the structs back into `settings`, if it
    /// changed there. What can't be read, or is out of range, stays as it
    /// is until something else is chosen.
    fn take(&self, settings: &mut Settings, places: &InUse);
}

/// A setting read from the settings themselves: every new one.
pub(crate) struct Own<T: 'static>(pub(crate) &'static Setting<T>);

/// A value kept in the settings themselves that isn't one to set, such as
/// where a window was left.
pub(crate) struct Quiet<T: 'static>(pub(crate) &'static Setting<T>);

/// A value that has a place in the structs.
pub(crate) struct At<T: 'static> {
    pub(crate) what: What<T>,
    pub(crate) get: fn(&InUse) -> T,
    pub(crate) set: fn(&mut InUse, T),
}

/// What a value with a place is.
pub(crate) enum What<T: 'static> {
    /// A setting in the Settings window.
    Described(&'static Setting<T>),
    /// Changed and remembered elsewhere in the app, with this id and name.
    /// Its standard is what the structs start with.
    Remembered(&'static str, &'static str),
}

/// `own!(SIZE)`: see [`Own`].
macro_rules! own {
    ($setting:path) => {
        &$crate::settings::held::Own(&$setting)
    };
}

/// `quiet!(PLACE)`: see [`Quiet`].
macro_rules! quiet {
    ($setting:path) => {
        &$crate::settings::held::Quiet(&$setting)
    };
}

/// `at!(ACCENT, accent)`: a setting, and its place in [`InUse`].
macro_rules! at {
    ($setting:path, $($field:ident).+) => {
        &$crate::settings::held::At {
            what: $crate::settings::held::What::Described(&$setting),
            get: |all| Clone::clone(&all.$($field).+),
            set: |all, value| all.$($field).+ = value,
        }
    };
}

/// `flipped!(CAVITY, view.hide_cavity)`: a switch whose place says the
/// opposite.
macro_rules! flipped {
    ($setting:path, $($field:ident).+) => {
        &$crate::settings::held::At {
            what: $crate::settings::held::What::Described(&$setting),
            get: |all| !all.$($field).+,
            set: |all, value: bool| all.$($field).+ = !value,
        }
    };
}

/// `remembered!("view.edges", text!("Edges"), view.show_edges)`: a value
/// changed elsewhere than in the Settings window, and remembered.
macro_rules! remembered {
    ($id:literal, $name:expr, $($field:ident).+ $(,)?) => {
        &$crate::settings::held::At {
            what: $crate::settings::held::What::Remembered($id, $name),
            get: |all| Clone::clone(&all.$($field).+),
            set: |all, value| all.$($field).+ = value,
        }
    };
}

impl<T: Value + Sync> Held for Own<T> {
    fn id(&self) -> &'static str {
        self.0.id
    }
    fn name(&self) -> &'static str {
        self.0.name
    }
    fn in_window(&self) -> bool {
        !self.0.made
    }
    fn is_made(&self) -> bool {
        self.0.made
    }
    fn is_unreadable(&self, settings: &Settings) -> bool {
        settings.is_unreadable(self.0)
    }
    fn put(&self, _: &Settings, _: &mut InUse) {}
    fn take(&self, _: &mut Settings, _: &InUse) {}
}

impl<T: Value + Sync> Held for Quiet<T> {
    fn id(&self) -> &'static str {
        self.0.id
    }
    fn name(&self) -> &'static str {
        self.0.name
    }
    fn in_window(&self) -> bool {
        false
    }
    fn is_unreadable(&self, settings: &Settings) -> bool {
        settings.is_unreadable(self.0)
    }
    fn put(&self, _: &Settings, _: &mut InUse) {}
    fn take(&self, _: &mut Settings, _: &InUse) {}
}

impl<T: Value> Own<T> {
    pub(super) fn setting(&self) -> Setting<T> {
        self.0.clone()
    }
}

impl<T: Value> At<T> {
    pub(super) fn setting(&self) -> Setting<T> {
        match self.what {
            What::Described(setting) => setting.clone(),
            What::Remembered(id, name) => Setting::new(id, name, (self.get)(&STANDARD)),
        }
    }
}

impl<T: Value + Sync> Held for At<T> {
    fn id(&self) -> &'static str {
        match self.what {
            What::Described(setting) => setting.id,
            What::Remembered(id, _) => id,
        }
    }
    fn name(&self) -> &'static str {
        match self.what {
            What::Described(setting) => setting.name,
            What::Remembered(_, name) => name,
        }
    }
    fn in_window(&self) -> bool {
        matches!(self.what, What::Described(setting) if !setting.made)
    }
    fn is_made(&self) -> bool {
        matches!(self.what, What::Described(setting) if setting.made)
    }
    fn is_unreadable(&self, settings: &Settings) -> bool {
        settings.is_unreadable(&self.setting())
    }
    fn put(&self, settings: &Settings, places: &mut InUse) {
        (self.set)(places, settings.get(&self.setting()));
    }
    fn take(&self, settings: &mut Settings, places: &InUse) {
        let (setting, now) = (self.setting(), (self.get)(places));
        if settings.get(&setting) != now {
            settings.set(&setting, now);
        }
    }
}

/// Every value the app keeps, page by page: the rows of the Settings
/// window, then what is only remembered.
pub(crate) fn all() -> impl Iterator<Item = &'static dyn Held> {
    let rows = pages::rows().map(|(_, _, row)| row as &'static dyn Held);
    rows.chain(
        pages::REMEMBERED
            .iter()
            .flat_map(|list| list.iter().copied()),
    )
}

/// Fills `places` from `settings`. What has no setting stays as it is.
pub(crate) fn put(settings: &Settings, places: &mut InUse) {
    for held in all() {
        held.put(settings, places);
    }
}

/// Brings what was changed in `places` back into `settings`.
pub(crate) fn take(settings: &mut Settings, places: &InUse) {
    for held in all() {
        held.take(settings, places);
    }
}

/// The settings that `places` hold, read from the file of an app before
/// each setting was on its own (decision 0363).
pub fn settings_in(mut places: InUse) -> Settings {
    let mut settings = Settings::default();
    places.view = places.view.migrated();
    // Everything was written then, chosen or not: the standard of the time
    // is no choice.
    if places.uv.padding == crate::workbench::PADDING_BEFORE {
        places.uv.padding = crate::workbench::STANDARD_PADDING;
    }
    if let Some(size) = places.view.legacy_interface_size {
        settings.set(&pages::interface::SIZE, crate::interface_size::within(size));
    }
    take(&mut settings, &places);
    settings
}

/// The names (English) of the values in `settings` that can't be read, so
/// that the standard ones are used.
pub fn unreadable(settings: &Settings) -> Vec<&'static str> {
    all()
        .filter(|held| held.is_unreadable(settings))
        .map(|held| held.name())
        .collect()
}

/// The name (English) of what the settings file calls `id`, if it is worth
/// a word when two windows changed it: something set on purpose. What is
/// only remembered (the last export, the view's switches) changes all the
/// time (decision 0320).
pub fn name_to_tell(id: &str) -> Option<&'static str> {
    all()
        .find(|held| held.id() == id)
        .filter(|held| held.in_window() || id.starts_with("scripts."))
        .map(|held| held.name())
}

#[cfg(test)]
#[path = "held_tests.rs"]
pub(crate) mod tests;
