//! The Settings window and the preferences the app keeps between
//! sessions: undo memory, units, the accent colour and the view options.

use super::{Workbench, WorkbenchAction};
use crate::settings::pages::interface::SIZE;
use crate::settings::{Around, Ask, this_project};
use crate::theme::Accent;
use crate::undo_memory::UndoMemory;
use crate::units::Units;
use crate::viewport::ViewOptions;
use scene::{Command, Document};

impl Workbench {
    /// The project's units: metres or centimetres.
    pub fn units(&self) -> Units {
        self.document.scene().units().into()
    }

    /// The units new projects start with, for saving between sessions.
    pub fn new_project_units(&self) -> Units {
        self.new_units
    }

    /// An empty document for a new project, in the units chosen for new
    /// projects.
    pub(super) fn new_document(&self) -> Document {
        Document::from_scene(scene::Scene::new().with_units(self.new_units.into()), [])
    }

    /// Makes a change of units made in the panels or Settings this frame
    /// (from `shown`, what the frame started with) an undoable step.
    pub(super) fn keep_units(&mut self, shown: Units) {
        if self.units == shown || self.units == self.units() {
            return;
        }
        let units = self.units;
        self.note = Some(
            match self.document.execute(Command::SetUnits(units.into())) {
                Ok(()) => crate::trf!(
                    "This project is now in {}: lengths show and are typed in {}. Ctrl + Z \
                     takes it back.",
                    units.name().to_lowercase(),
                    units.symbol()
                ),
                Err(why) => crate::trf!("Couldn't change the units: {}.", why),
            },
        );
    }

    /// Whether the Settings window is open.
    pub fn is_settings_open(&self) -> bool {
        self.settings.open
    }

    /// Opens the Settings window.
    pub fn open_settings(&mut self) {
        self.settings.open();
    }

    /// The Settings window's state.
    #[cfg(test)]
    pub(crate) fn settings_state(&self) -> &crate::settings::SettingsWindow {
        &self.settings
    }

    #[cfg(test)]
    pub(crate) fn settings_state_mut(&mut self) -> &mut crate::settings::SettingsWindow {
        &mut self.settings
    }

    /// How strongly the picture over the views shows.
    #[cfg(test)]
    pub(crate) fn picture_strength(&self) -> f32 {
        self.attributes.projection.shown
    }

    /// The mode, by name.
    #[cfg(test)]
    pub(crate) fn mode_name(&self) -> &'static str {
        self.mode.name()
    }

    /// Whether the Keys window is open.
    #[cfg(test)]
    pub(crate) fn are_keys_open(&self) -> bool {
        self.shortcuts.open
    }

    /// How much memory the undo history may use.
    pub fn undo_memory(&self) -> UndoMemory {
        self.undo_memory
    }

    /// The workbench with a remembered undo memory choice restored.
    #[must_use]
    pub fn with_undo_memory(mut self, memory: UndoMemory) -> Self {
        self.set_undo_memory(memory);
        self
    }

    pub(super) fn set_undo_memory(&mut self, memory: UndoMemory) {
        self.undo_memory = memory;
        self.document.set_history_limit(memory.limit());
    }

    /// The workbench with the remembered units for new projects
    /// restored; the empty project it starts with gets them too.
    #[must_use]
    pub fn with_units(mut self, units: Units) -> Self {
        self.new_units = units;
        let untouched = self.document.scene().children(None).is_empty()
            && self.document.undo_steps() == 0
            && self.document.redo_steps() == 0;
        if untouched {
            self.replace_document(self.new_document());
        }
        self
    }

    /// The accent colour, for saving between sessions.
    pub fn accent(&self) -> Accent {
        self.accent
    }

    /// The workbench with a remembered accent colour restored.
    #[must_use]
    pub fn with_accent(mut self, accent: Accent) -> Self {
        self.accent = accent;
        self
    }

    /// Changes the accent colour (Settings → Interface → Accent colour).
    pub fn set_accent(&mut self, accent: Accent) {
        self.accent = accent;
    }

    /// The workbench with remembered display choices restored.
    #[must_use]
    pub fn with_view_options(mut self, options: ViewOptions) -> Self {
        *self.viewport.options_mut() = options.at_start();
        self
    }

    /// `Ctrl + Plus`, `Minus` and `0`: a larger or smaller interface, and
    /// back to 100% (decision 0362). They work while a question is asked
    /// or something is typed too: someone who can't read it needs them
    /// then.
    pub(super) fn interface_size_keys(&mut self, ctx: &egui::Context) {
        if let Some(change) = crate::interface_size::asked_with_keys(ctx) {
            self.change_interface_size(change);
        }
        crate::interface_size::apply(ctx, self.setting(&SIZE));
    }

    /// Makes the interface larger or smaller, and says how large.
    pub(super) fn change_interface_size(&mut self, change: crate::interface_size::Change) {
        let size = change.of(self.setting(&SIZE));
        self.change_setting(&SIZE, size);
        self.note = Some(if size == crate::interface_size::STANDARD {
            crate::trf!("Interface size: {}%, the standard.", size)
        } else {
            crate::trf!("Interface size: {}%. Ctrl + 0 goes back to 100%.", size)
        });
    }

    /// Draws the Settings window, if open, puts what it changed everywhere,
    /// and does what it asks for.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let before = self.kept_settings();
        let mut settings = before.clone();
        let project_before = this_project::of(self.document.scene());
        let mut project = project_before.clone();
        let backups = self.autosave_folder.clone();
        let update = self.updating.status.clone();
        let around = Around {
            history: (
                self.document.history_memory(),
                self.document.undo_steps() + self.document.redo_steps(),
            ),
            backups: backups.as_deref(),
            update: update.as_deref(),
        };
        let asks = self
            .settings
            .show(ctx, &mut settings, &mut project, &around);
        if settings != before {
            self.use_settings(settings);
            ctx.request_repaint();
        }
        if project != project_before {
            self.change_project_settings(&project_before, &project);
        }
        // (What is dragged is one step in the project's history.)
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            self.settings_step = None;
        }
        for ask in asks {
            self.do_for_settings(ctx, ask);
        }
    }

    /// Makes what the project keeps as it was changed in the Settings
    /// window: a step to undo for each change.
    fn change_project_settings(&mut self, before: &config::Settings, after: &config::Settings) {
        let key = match self.settings_step {
            Some(key) => key,
            None => {
                let key = self.new_step_key();
                self.settings_step = Some(key);
                key
            }
        };
        for command in this_project::commands(before, after) {
            if let Command::SetUnits(units) = command {
                // `keep_units` makes the step at the end of the frame, as
                // for the Attributes panel's own switch.
                self.units = units.into();
                continue;
            }
            if let Err(why) = self.document.execute_merging(command, key) {
                self.note = Some(crate::trf!("Couldn't change that: {}.", why));
                self.note_is_a_mistake();
            }
        }
    }

    /// Does what the Settings window asks the app for.
    fn do_for_settings(&mut self, ctx: &egui::Context, ask: Ask) {
        match ask {
            Ask::Folder(path) => self.queued.push(WorkbenchAction::OpenOutside { path }),
            Ask::SettingsFolder => self.queued.push(WorkbenchAction::OpenSettingsFolder),
            Ask::KeepCopy => self.queued.push(WorkbenchAction::KeepSettingsCopy),
            Ask::ResetLayout => self.reset_layout(),
            Ask::Keys(looked_for) => {
                self.shortcuts.open = true;
                self.shortcuts.filter = looked_for;
            }
            Ask::ScriptManager => self.scripts.manager.open = true,
            Ask::Export => self.exporting.open = true,
            Ask::Manual => self.open_manual(ctx),
        }
    }
}
