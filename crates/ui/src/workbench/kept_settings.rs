//! The settings as the workbench holds them (decision 0363): what the
//! person chose ([`config::Settings`]), and the structs its parts read
//! them from ([`InUse`]), kept the same.

use super::Workbench;
use crate::settings::held::{self, InUse};
use crate::settings::restoring::{Asked, Restoring};
use crate::viewport::ViewOptions;
use config::{Setting, Settings, Value};

impl Workbench {
    /// Every setting as it is now, for keeping between sessions.
    pub fn kept_settings(&self) -> Settings {
        let mut settings = self.chosen.clone();
        held::take(&mut settings, &self.settings_in_use());
        settings
    }

    /// The workbench of an app that starts with `settings`.
    #[must_use]
    pub fn with_kept_settings(mut self, settings: Settings) -> Self {
        let new = InUse::of(&settings);
        self.chosen = settings;
        self.with_view_options(new.view)
            .with_accent(new.accent)
            .with_units(new.new_units)
            .with_undo_memory(new.undo_memory)
            .with_autosave(new.autosave)
            .with_tool_menu(new.tool_menu)
            .with_uv_settings(new.uv)
            .with_export_settings(new.export)
            .with_script_settings(new.scripts)
    }

    /// The value of one setting.
    pub(crate) fn setting<T: Value>(&self, setting: &Setting<T>) -> T {
        self.chosen.get(setting)
    }

    /// Changes one setting.
    pub(crate) fn change_setting<T: Value>(&mut self, setting: &Setting<T>, value: T) {
        let mut settings = self.kept_settings();
        settings.set(setting, value);
        self.use_settings(settings);
    }

    /// Makes the settings `settings`, everywhere.
    fn use_settings(&mut self, settings: Settings) {
        let mut new = self.settings_in_use();
        held::put(&settings, &mut new);
        self.chosen = settings;
        self.put_in_use(new);
    }

    /// At the end of each frame: what menus and panels changed in the
    /// structs goes into the settings.
    pub(super) fn keep_changed_settings(&mut self) {
        let now = self.settings_in_use();
        if now != self.settings_last_kept {
            held::take(&mut self.chosen, &now);
            self.settings_last_kept = now;
        }
    }

    /// The settings of `other`, the tab in use until now. Whether edges are
    /// drawn is each tab's own (its mode ticks it for itself, decision
    /// 0220).
    pub(super) fn take_settings_from(&mut self, other: &Workbench) {
        let show_edges = self.viewport.options().show_edges;
        self.chosen = other.kept_settings();
        self.put_in_use(other.settings_in_use());
        self.viewport.options_mut().show_edges = show_edges;
    }

    /// Does what was asked of Restore standard in the Settings window.
    pub(super) fn restore_settings(&mut self, asked: Asked) {
        let now = self.kept_settings();
        match asked {
            Asked::Nothing => {}
            Asked::Restore => {
                let standard = held::window_settings_from(&Settings::default(), now.clone());
                self.use_settings(standard);
                self.settings.restoring = Restoring::Done(now);
            }
            Asked::BringBack(before) => {
                self.use_settings(held::window_settings_from(&before, now));
            }
        }
    }

    /// The structs, as the workbench has them now.
    fn settings_in_use(&self) -> InUse {
        InUse {
            view: self.view_options(),
            accent: self.accent,
            new_units: self.new_units,
            undo_memory: self.undo_memory,
            autosave: self.autosaver.settings,
            tool_menu: self.tool_menu.settings,
            uv: self.uv_settings,
            export: self.exporting.remembered,
            scripts: self.scripts.settings.clone(),
        }
    }

    /// Gives every part its struct.
    fn put_in_use(&mut self, new: InUse) {
        // Edges ticked by the mode in use stay ticked, unless the choice
        // itself changes.
        let show_edges = if new.view.show_edges == self.chosen_show_edges() {
            self.viewport.options().show_edges
        } else {
            new.view.show_edges
        };
        *self.viewport.options_mut() = ViewOptions {
            show_edges,
            ..new.view
        };
        self.accent = new.accent;
        self.new_units = new.new_units;
        if self.undo_memory != new.undo_memory {
            self.set_undo_memory(new.undo_memory);
        }
        self.autosaver.settings = new.autosave;
        self.tool_menu.settings = new.tool_menu;
        self.uv_settings = new.uv;
        self.exporting.remembered = new.export;
        self.scripts.settings = new.scripts;
    }
}

#[cfg(test)]
#[path = "kept_settings_tests.rs"]
mod tests;
