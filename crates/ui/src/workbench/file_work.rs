//! Saving and exporting on another thread ([decision 0163](../../../../docs/decisions/0163-saving-and-exporting-in-the-background.md)):
//! what the workbench knows while the app does that work. The status bar
//! says what is being done, with a turning wheel; another save, export,
//! open or new project waits until it is done (the user is told so); the
//! app keeps the window open until it is finished.

use super::{Workbench, WorkbenchAction};
use crate::project::Pending;
use crate::text::tr;
use std::path::{Path, PathBuf};

/// The file work the app is doing on another thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileWork {
    /// Saving the project to this file (and exporting it into its game
    /// project folder afterwards, if it does that on every save).
    Saving(PathBuf),
    /// Exporting to this file.
    Exporting(PathBuf),
    /// Exporting into the project's game project folder.
    ExportingToGame,
    /// Exporting kit pieces, each as a file of its own.
    ExportingKit,
    /// Reading this project, to open it.
    Opening(PathBuf),
    /// Reading this file, to add what is in it to the project.
    Importing(PathBuf),
}

impl FileWork {
    /// What the status bar says while it is done.
    pub(crate) fn doing(&self) -> String {
        match self {
            Self::Saving(path) => crate::trf!("Saving {}…", file_name(path)),
            Self::Exporting(path) => crate::trf!("Exporting {}…", file_name(path)),
            Self::ExportingToGame => tr("Exporting into the game project…").to_string(),
            Self::ExportingKit => tr("Exporting the kit…").to_string(),
            Self::Opening(path) => crate::trf!("Opening {}…", file_name(path)),
            Self::Importing(path) => crate::trf!("Importing {}…", file_name(path)),
        }
    }

    /// Whether it only reads: it can be stopped, and nothing is lost when
    /// its tab or the window closes.
    pub fn reads(&self) -> bool {
        matches!(self, Self::Opening(_) | Self::Importing(_))
    }
}

/// A file's name, for notes.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

impl Workbench {
    /// The app has started `work` on another thread: the status bar says
    /// so until it reports back (with [`Workbench::saved_at`],
    /// [`Workbench::save_failed`], [`Workbench::exported`],
    /// [`Workbench::export_failed`], [`Workbench::target_exported`] or
    /// [`Workbench::kit_exported`]).
    pub fn file_work_started(&mut self, work: FileWork) {
        self.note = Some(work.doing());
        self.file.reading_since = work.reads().then(std::time::Instant::now);
        self.file.stop_reading = false;
        self.file.busy = Some(work);
    }

    /// The file work under way, if any.
    pub fn file_work(&self) -> Option<&FileWork> {
        self.file.busy.as_ref()
    }

    /// The work under way is over (it reported back).
    pub(super) fn file_work_done(&mut self) {
        self.file.busy = None;
    }

    /// The reading under way ([`FileWork::reads`]) is over: what it gave is
    /// reported next.
    pub fn reading_done(&mut self) {
        self.file.stop_reading = false;
        self.file_work_done();
    }

    /// Whether Stop was pressed for the reading under way, which is then
    /// over: nothing it gives is wanted any more.
    pub fn take_reading_stopped(&mut self) -> bool {
        if !std::mem::take(&mut self.file.stop_reading) {
            return false;
        }
        if let Some(work) = self.file.busy.take_if(|w| w.reads()) {
            self.note = Some(crate::trf!("{} Stopped.", work.doing()));
        }
        true
    }

    /// Stop for a file being read, once it has taken longer than a moment.
    pub(super) fn reading_status(&mut self, ui: &mut egui::Ui) {
        let since = self.file.reading_since;
        let reads = self.file.busy.as_ref().is_some_and(FileWork::reads);
        if !reads || since.is_none_or(|s| s.elapsed() < super::long_work::SHOW_AFTER) {
            return;
        }
        if ui
            .small_button(tr("Stop"))
            .on_hover_text(tr("Stop reading the file: everything stays as it is"))
            .clicked()
        {
            self.stop_reading();
        }
    }

    /// Stop for the file being read: the app ends it on its next frame.
    pub fn stop_reading(&mut self) {
        self.file.stop_reading = self.file.busy.as_ref().is_some_and(FileWork::reads);
    }

    /// The window will close once the work under way is done: the status
    /// bar says so.
    pub fn closing_after_file_work(&mut self) {
        if let Some(work) = &self.file.busy {
            self.note = Some(crate::trf!(
                "{} The app closes when it's done.",
                work.doing()
            ));
        }
    }

    /// Whether starting `next` must wait for the work under way: a new
    /// project, or opening one, while saving (the save would be reported
    /// on the wrong project) or reading a file for this one. Says so.
    pub(super) fn waits_for_file_work(&mut self, next: &Pending) -> bool {
        let work = self.file.busy.as_ref();
        let waits = work.is_some_and(|w| w.reads() || matches!(w, FileWork::Saving(_)));
        if waits && matches!(next, Pending::New | Pending::Open(_)) {
            self.say_still_busy();
            return true;
        }
        false
    }

    /// Takes out of `actions` the file work that must wait for the work
    /// under way (one save or export at a time; nothing replaces the
    /// project while it is saved), saying so. Closing is left for the app,
    /// which waits.
    pub(super) fn hold_file_actions(&mut self, actions: &mut Vec<WorkbenchAction>) {
        if self.file.busy.is_none() {
            return;
        }
        let before = actions.len();
        actions.retain(|action| {
            !matches!(
                action,
                WorkbenchAction::Save { .. }
                    | WorkbenchAction::Open { .. }
                    | WorkbenchAction::Export(_)
                    | WorkbenchAction::ExportToTarget(_)
                    | WorkbenchAction::ExportKit(_)
                    | WorkbenchAction::Import { .. }
            )
        });
        if actions.len() != before {
            // Whatever waited for a save that won't happen now doesn't
            // happen either.
            self.file.after_save = None;
            self.say_still_busy();
        }
    }

    /// The app refused to start more file work while some is under way:
    /// says so, and whatever waited for a save doesn't happen.
    pub fn file_work_refused(&mut self) {
        self.file.after_save = None;
        self.say_still_busy();
    }

    /// The status bar says the work under way must finish first.
    fn say_still_busy(&mut self) {
        if let Some(work) = &self.file.busy {
            self.note = Some(crate::trf!("{} Try again when it's done.", work.doing()));
        }
    }
}
