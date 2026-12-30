//! Backup copies for the workbench ([decision 0036](../../../docs/decisions/0036-autosave.md)):
//! where they go, writing them on another thread, and restoring or
//! discarding what a crash left behind. The workbench decides when; this
//! does the file work (`fileio::autosave`) and reports back.

use crate::branding;
use fileio::autosave::{self, Leftover, Session};
use fileio::trouble::Trouble;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::SystemTime;
use ui::{RecoveryCopy, RecoveryOffer, Workbench};
use words::{tr, trf};

/// Where backup copies go: the app's own folder, so project folders stay
/// tidy and unsaved scenes are covered too. On Windows that's the *local*
/// application data (`%LOCALAPPDATA%`), not the roaming one: copies of
/// heavy scenes are large and shouldn't travel between computers. On
/// macOS and Linux, the same folder as the app's other data.
pub fn folder() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| p.join(branding::APP_ID))
    } else {
        eframe::storage_dir(branding::APP_ID)
    };
    base.map(|b| b.join("autosave"))
}

/// The running app's backups.
#[derive(Debug, Default)]
pub struct Backups {
    /// This run's session; `None` if no folder could be made (backups are
    /// then off, and the workbench is told why).
    session: Option<Session>,
    /// The folder sessions are made in, to try again when none could be.
    root: Option<PathBuf>,
    /// A copy being written.
    writing: Option<JoinHandle<std::io::Result<PathBuf>>>,
    /// The project the session has noted.
    project: Option<PathBuf>,
}

/// What earlier runs left behind, one leftover for each tab a crash
/// closed, until its work is restored or discarded. It belongs to the
/// window, not to a tab: the work goes back into tabs of its own.
#[derive(Debug, Default)]
pub struct Leftovers(Vec<Leftover>);

impl Leftovers {
    /// Finds what earlier runs left in `folder` and offers it to the
    /// workbench, which asks about each in turn.
    pub fn find(folder: Option<&Path>, workbench: &mut Workbench) -> Self {
        let Some(folder) = folder else {
            return Self::default();
        };
        autosave::tidy_put_away(folder);
        // Leftovers whose project was saved after their last copy hold
        // nothing new: put away without asking (they may have been left
        // for later, and the project worked on since).
        let (leftovers, saved): (Vec<_>, Vec<_>) = autosave::leftovers(folder)
            .into_iter()
            .partition(|l| !autosave::saved_since(l));
        for leftover in &saved {
            let _ = autosave::put_away(leftover);
        }
        workbench.offer_recovery(leftovers.iter().map(offer).collect());
        Self(leftovers)
    }

    /// Reads `copy`, from the leftover in `folder`, and says how old it
    /// is ("Restored your work from …"). Nothing is deleted.
    pub fn read(&self, folder: &Path, copy: &Path) -> Result<(scene::Document, String), String> {
        let now = SystemTime::now();
        let listed = self.0.iter().flat_map(|l| &l.copies);
        let when = match listed.into_iter().find(|c| c.path == copy) {
            Some(listed) => restored_from(listed, now),
            None => std::fs::metadata(copy)
                .and_then(|m| m.modified())
                .map_or_else(
                    |_| tr("a backup copy").to_string(),
                    |saved| ui::ago(saved, now),
                ),
        };
        // If opening the copy closes the app, the next start won't offer
        // it again (decision 0045).
        let _ = autosave::mark_restoring(copy);
        let opened = fileio::project::open(copy);
        autosave::clear_restoring(folder);
        opened
            .map(|document| (document, when))
            .map_err(|error| error.to_string())
    }

    /// Has the workbench ask about the leftover in `folder` again: what
    /// was chosen didn't work out, and nothing was deleted.
    pub fn offer_again(&self, folder: &Path, workbench: &mut Workbench) {
        let again = self.0.iter().filter(|l| l.folder == folder);
        workbench.offer_recovery(again.map(offer).collect());
    }

    /// Puts the leftover in `folder` away, as the person asked: its copies
    /// are kept for a week. Gives the folder they are in now; `None` when
    /// there was no such leftover.
    pub fn put_away(&mut self, folder: &Path) -> Option<Result<PathBuf, String>> {
        let at = self.0.iter().position(|l| l.folder == folder)?;
        let leftover = self.0.remove(at);
        Some(autosave::put_away(&leftover).map_err(|error| error.to_string()))
    }

    /// Deletes the leftover in `folder`: its work is safe elsewhere.
    pub fn discard(&mut self, folder: &Path) {
        if let Some(at) = self.0.iter().position(|l| l.folder == folder) {
            let leftover = self.0.remove(at);
            let _ = autosave::discard(&leftover);
        }
    }
}

/// How restoring `copy` is described ("Restored your work from …").
fn restored_from(copy: &autosave::Copy, now: SystemTime) -> String {
    let ago = ui::ago(copy.saved, now);
    if copy.emergency {
        trf!("the emergency copy saved as the app crashed ({})", ago)
    } else {
        ago
    }
}

/// What a leftover looks like to the workbench.
fn offer(leftover: &Leftover) -> RecoveryOffer {
    RecoveryOffer {
        folder: leftover.folder.clone(),
        project: leftover.project.clone(),
        held: leftover.about.as_ref().map(|a| (a.name.clone(), a.objects)),
        copies: leftover
            .copies
            .iter()
            .map(|c| RecoveryCopy {
                path: c.path.clone(),
                saved: c.saved,
            })
            .collect(),
        left_out: leftover.left_out,
    }
}

impl Backups {
    /// Starts a tab's backups (decision 0266): a session of its own in
    /// `folder`. What earlier runs left is found apart ([`Leftovers`]).
    pub fn start_session(folder: Option<&Path>, workbench: &mut Workbench) -> Self {
        let Some(folder) = folder else {
            return Self::default();
        };
        workbench.set_autosave_folder(Some(folder.to_path_buf()));
        let mut backups = Self {
            root: Some(folder.to_path_buf()),
            ..Self::default()
        };
        backups.make_session(workbench);
        backups
    }

    /// Makes this tab's session, if it has none yet: the folder may be back,
    /// or have room again. The workbench is told when it can't be made.
    fn make_session(&mut self, workbench: &mut Workbench) {
        let (None, Some(folder)) = (&self.session, &self.root) else {
            return;
        };
        match Session::start(folder) {
            Ok(session) => self.session = Some(session),
            Err(error) => workbench.autosave_failed_because(
                Trouble::of(&error),
                &trf!(
                    "the backup folder {} can't be used ({})",
                    folder.display(),
                    error
                ),
            ),
        }
    }

    /// This run's backup folder, if backups are on (where an emergency
    /// copy goes; see [`crate::emergency`]).
    pub fn folder(&self) -> Option<&Path> {
        self.session.as_ref().map(Session::folder)
    }

    /// Writes a backup copy of `document` on another thread, keeping the
    /// newest `keep`.
    pub fn write(&mut self, document: scene::Document, keep: usize, workbench: &mut Workbench) {
        if self.root.is_none() {
            workbench.autosave_failed(tr("there is no folder for backup copies"));
            return;
        }
        self.make_session(workbench);
        let Some(session) = &self.session else {
            return;
        };
        let folder = session.folder().to_path_buf();
        // Which tab it was and how much it held, to tell several questions
        // after one crash apart.
        let about = autosave::About {
            name: workbench.project_name(),
            objects: document.scene().len(),
        };
        self.writing = Some(std::thread::spawn(move || {
            let bytes = fileio::project::to_bytes(&document).map_err(std::io::Error::other)?;
            let _ = autosave::note_about(&folder, &about);
            autosave::write_copy_in(&folder, &bytes, keep)
        }));
    }

    /// The project is about to be saved: copies made from now on may hold
    /// work that save doesn't, whenever it ends.
    pub fn save_begins(&self) {
        if let Some(session) = &self.session {
            let _ = autosave::note_saving(session.folder());
        }
    }

    /// Reports a finished copy to the workbench, and notes the project the
    /// workbench has open (for recovery to name it). Called every frame.
    pub fn update(&mut self, workbench: &mut Workbench) {
        if self.writing.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(handle) = self.writing.take()
        {
            match handle.join() {
                Ok(Ok(_)) => workbench.autosaved(),
                Ok(Err(error)) => {
                    workbench.autosave_failed_because(Trouble::of(&error), &error.to_string());
                }
                Err(_) => workbench.autosave_failed(tr("the backup stopped unexpectedly")),
            }
        }
        let project = workbench.project_path().map(Path::to_path_buf);
        if project != self.project
            && let Some(session) = &self.session
        {
            let _ = session.set_project(project.as_deref());
            self.project = project;
        }
    }

    /// Keeps `copy`, whose work the workbench has just got back for
    /// `project`, as this session's newest backup straight away, so a
    /// second crash can't lose it. An error says why it couldn't be kept:
    /// the copy must then stay where it is.
    pub fn keep_restored(
        &mut self,
        copy: &Path,
        project: Option<&Path>,
        keep: usize,
    ) -> std::io::Result<()> {
        let Some(session) = &self.session else {
            return Err(std::io::Error::other(tr(
                "there is no folder for backup copies",
            )));
        };
        session.adopt(copy, keep)?;
        session.set_project(project)?;
        self.project = project.map(Path::to_path_buf);
        Ok(())
    }

    /// The app is closing normally: this run's copies are deleted (the
    /// work was saved, or deliberately thrown away). Waits for a copy
    /// being written first.
    pub fn end(&mut self) {
        if let Some(handle) = self.writing.take() {
            let _ = handle.join();
        }
        if let Some(session) = self.session.take() {
            let _ = session.end();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("app-backups-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    fn workbench() -> Workbench {
        Workbench::new(crate::app_info(), None)
    }

    fn wait_for_copy(backups: &mut Backups, workbench: &mut Workbench) {
        let start = std::time::Instant::now();
        while backups.writing.is_some() {
            backups.update(workbench);
            assert!(start.elapsed().as_secs() < 30, "the copy was never written");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn the_folder_is_the_apps_own() {
        let _one = crate::one_at_a_time();
        if let Some(folder) = folder() {
            assert!(folder.ends_with("autosave"));
            assert!(folder.to_string_lossy().contains(branding::APP_ID));
        }
    }

    #[test]
    fn restoring_says_how_old_the_copy_is() {
        let _one = crate::one_at_a_time();
        let now = SystemTime::now();
        let mut copy = autosave::Copy {
            path: PathBuf::from("copy-1.avtl"),
            saved: now - std::time::Duration::from_secs(240),
            emergency: false,
        };
        assert_eq!(restored_from(&copy, now), "4 minutes ago");
        copy.emergency = true;
        assert_eq!(
            restored_from(&copy, now),
            "the emergency copy saved as the app crashed (4 minutes ago)"
        );
    }

    #[test]
    fn discarding_and_a_missing_folder_are_handled() {
        let _one = crate::one_at_a_time();
        let root = temporary("discard");
        let mut bench = workbench();
        let mut first = Backups::start_session(Some(&root), &mut bench);
        first.write(scene::Document::new(), 5, &mut bench);
        wait_for_copy(&mut first, &mut bench);
        drop(first);
        let mut bench = workbench();
        let mut left = Leftovers::find(Some(&root), &mut bench);
        assert!(bench.is_asking_to_recover());
        let folder = left.0[0].folder.clone();
        // A copy that isn't there: an error, and the rest is kept.
        assert!(left.read(&folder, &root.join("missing.avtl")).is_err());
        assert!(folder.exists());
        // Put away: gone from where it was, kept whole elsewhere.
        let away = left.put_away(&folder).unwrap().unwrap();
        assert!(!folder.exists() && away.join("copy-1.avtl").exists());
        assert!(left.put_away(&folder).is_none(), "once");
        // No folder at all: nothing found, backups are off, and writing
        // or keeping says why.
        assert!(Leftovers::find(None, &mut bench).0.is_empty());
        let mut none = Backups::start_session(None, &mut bench);
        assert!(none.folder().is_none());
        none.write(scene::Document::new(), 5, &mut bench);
        none.update(&mut bench);
        assert!(none.keep_restored(&root, None, 5).is_err());
        none.end();
        let _ = std::fs::remove_dir_all(&root);
    }
}
