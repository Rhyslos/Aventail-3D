//! What the app keeps for each scene tab (decision 0266), beside the
//! tab's workbench in `ui::SceneTabs`: the GPU renderer that draws its
//! views (meshes and textures on the GPU), its backup session and its
//! emergency copy. Made when a tab opens and let go when it closes, so a
//! closed tab's GPU memory and backup folder go with it.

use crate::backups::{Backups, Leftovers};
use crate::emergency::{Emergency, Snapshots};
use crate::gpu::GpuViewport;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ui::{NoRenderer, SceneTabs, TabId, ViewportRenderer, Workbench};
use words::{tr, trf};

/// One tab's share of the app.
pub struct TabParts {
    /// Draws the tab's views on the window's GPU.
    pub renderer: Box<dyn ViewportRenderer>,
    /// The tab's backup copies.
    pub backups: Backups,
    /// The tab's emergency copy, kept up to date.
    pub snapshots: Snapshots,
}

/// Every open tab's share, and how to make one for a new tab.
pub struct AllTabParts {
    parts: HashMap<TabId, TabParts>,
    /// The window's GPU, for new tabs' renderers (`None`: no GPU).
    gpu: Option<eframe::egui_wgpu::RenderState>,
    /// The emergency copy the panic hook holds; each tab's is its child.
    emergency: Emergency,
    /// Where tabs' backup sessions go; `None` for nowhere.
    folder: Option<PathBuf>,
    /// What earlier runs left behind.
    leftovers: Leftovers,
}

/// A renderer on the window's GPU, or one that says there is none.
pub fn renderer_for(gpu: Option<&eframe::egui_wgpu::RenderState>) -> Box<dyn ViewportRenderer> {
    match gpu {
        Some(state) => Box::new(GpuViewport::new(state)),
        None => Box::new(NoRenderer {
            reason: tr("the window has no GPU device").to_string(),
        }),
    }
}

impl AllTabParts {
    /// Starts with the first tab's `first` parts, and what earlier runs
    /// `left` in the backup `folder`.
    pub fn new(
        first: (TabId, TabParts),
        gpu: Option<eframe::egui_wgpu::RenderState>,
        emergency: Emergency,
        (folder, leftovers): (Option<PathBuf>, Leftovers),
    ) -> Self {
        Self {
            parts: HashMap::from([first]),
            gpu,
            emergency,
            folder,
            leftovers,
        }
    }

    /// Every tab draws on `gpu` from now on: another window's, opened in
    /// place of one whose graphics card was lost. All there was on the old
    /// one went with it, and is uploaded again as it is drawn.
    pub fn draw_on(&mut self, gpu: Option<eframe::egui_wgpu::RenderState>) {
        self.gpu = gpu;
        for parts in self.parts.values_mut() {
            parts.renderer = renderer_for(self.gpu.as_ref());
        }
    }

    /// Writes every tab's unsaved work, as it is this moment, as an
    /// emergency copy for the next start to offer back, waiting at most
    /// `wait`. Returns the files written.
    pub fn rescue(&mut self, tabs: &mut SceneTabs, wait: Duration) -> Vec<PathBuf> {
        for (id, workbench) in tabs.iter_mut() {
            if let Some(parts) = self.parts.get_mut(&id) {
                // Paint behind its shapes (decision 0330): the copy from
                // before the change it follows is the one to write.
                if workbench.paint_is_behind() {
                    parts.snapshots.half_way();
                    continue;
                }
                let unsaved = workbench.has_unsaved_changes();
                parts.snapshots.take_now(workbench.document(), unsaved);
            }
        }
        self.emergency.write_all_now(wait)
    }

    /// The tab `id`'s parts, if it has them.
    pub fn get_mut(&mut self, id: TabId) -> Option<&mut TabParts> {
        self.parts.get_mut(&id)
    }

    /// Makes parts for tabs that have just opened and lets go of closed
    /// tabs' (their backup copies are deleted: the work was saved or
    /// deliberately thrown away). Called every frame, before the tabs are
    /// shown.
    pub fn follow(&mut self, tabs: &mut SceneTabs) {
        for id in tabs.take_closed() {
            if let Some(mut gone) = self.parts.remove(&id) {
                gone.snapshots.emergency().forget();
                gone.backups.end();
            }
        }
        let folder = self.folder.clone();
        for (id, workbench) in tabs.iter_mut() {
            if !self.parts.contains_key(&id) {
                let parts = self.make(folder.as_deref(), workbench);
                self.parts.insert(id, parts);
            }
        }
    }

    /// Puts the tab `id`'s renderer to sleep (decision 0267): what it
    /// held for drawing is let go of. Returns what was freed.
    pub fn sleep_renderer(&mut self, id: TabId) -> ui::MemoryFreed {
        self.parts
            .get_mut(&id)
            .map(|parts| parts.renderer.sleep())
            .unwrap_or_default()
    }

    /// Restores `copy` from the leftover backups in `folder`, asked for
    /// in the tab `from`: the work comes back as unsaved in a tab where it
    /// replaces nothing ([`SceneTabs::recovered`]), and is that tab's
    /// newest backup straight away. Only then is the leftover deleted; if
    /// it couldn't be backed up again, it stays for the next start.
    pub fn restore(
        &mut self,
        tabs: &mut SceneTabs,
        from: TabId,
        folder: &Path,
        copy: &Path,
        project: Option<PathBuf>,
    ) {
        let (document, when) = match self.leftovers.read(folder, copy) {
            Ok(read) => read,
            Err(why) => {
                tabs.get_or_active_mut(Some(from)).recovery_failed(&why);
                return;
            }
        };
        let tab = tabs.recovered(document, project, &when);
        // A tab made for it gets its own backup session now.
        self.follow(tabs);
        let (Some(parts), Some(workbench)) = (self.parts.get_mut(&tab), tabs.get_mut(tab)) else {
            return;
        };
        let keep = workbench.autosave_settings().clamped().copies as usize;
        let project = workbench.project_path().map(Path::to_path_buf);
        match parts.backups.keep_restored(copy, project.as_deref(), keep) {
            Ok(()) => self.leftovers.discard(folder),
            Err(why) => workbench.set_note(trf!(
                "Restored your work from {}, but it couldn't be backed up again ({}). Save it \
                 now: until you do, the old backup copy is kept.",
                when,
                why
            )),
        }
    }

    /// Opens the project at `path` as it was last saved, in place of the
    /// leftover backups in `folder`, asked for in the tab `from`. The
    /// backups are put away only once it has opened: if it can't be opened
    /// (moved, or on a drive that isn't there), they are the only copy, and
    /// the question is asked again.
    pub fn open_as_saved(
        &mut self,
        tabs: &mut SceneTabs,
        from: TabId,
        folder: &Path,
        path: PathBuf,
    ) {
        if crate::project::open_in_new_tab(tabs, from, path) {
            // (The project's own note stands: what it says is what was asked.)
            let _ = self.leftovers.put_away(folder);
            return;
        }
        let workbench = tabs.get_or_active_mut(Some(from));
        let note = workbench.note().unwrap_or_default().to_string();
        workbench.set_note(trf!("{} Its backup copies are kept.", note));
        self.leftovers.offer_again(folder, workbench);
    }

    /// Puts the leftover backups in `folder` away, as the person asked in
    /// the tab `from`, and says where they are kept for a week.
    pub fn discard_leftover(&mut self, tabs: &mut SceneTabs, from: TabId, folder: &Path) {
        let Some(done) = self.leftovers.put_away(folder) else {
            return;
        };
        let workbench = tabs.get_or_active_mut(Some(from));
        workbench.set_note(match done {
            Ok(away) => trf!(
                "Discarded. The copies are kept for a week, in {}.",
                away.display()
            ),
            Err(why) => trf!(
                "Couldn't put the backup copies away ({}). They stay, and you are asked about \
                 them at the next start.",
                why
            ),
        });
    }

    /// A new tab's parts.
    fn make(&self, folder: Option<&Path>, workbench: &mut Workbench) -> TabParts {
        let backups = Backups::start_session(folder, workbench);
        let emergency = self.emergency.child();
        emergency.set_folder(backups.folder().map(Path::to_path_buf));
        TabParts {
            renderer: renderer_for(self.gpu.as_ref()),
            backups,
            snapshots: Snapshots::new(emergency),
        }
    }

    /// After a frame: every tab's finished backup reported and its
    /// project noted, and its emergency snapshot kept up to date. Returns
    /// when to look again for a snapshot that is due, if one is.
    pub fn update(&mut self, tabs: &mut SceneTabs) -> Option<Duration> {
        let now = Instant::now();
        let mut wait: Option<Duration> = None;
        for (id, workbench) in tabs.iter_mut() {
            let Some(parts) = self.parts.get_mut(&id) else {
                continue;
            };
            parts.backups.update(workbench);
            let unsaved = workbench.has_unsaved_changes();
            let due = if workbench.paint_is_behind() {
                Some(parts.snapshots.half_way())
            } else {
                parts.snapshots.update(workbench.document(), unsaved, now)
            };
            if let Some(due) = due {
                wait = Some(wait.map_or(due, |w| w.min(due)));
            }
        }
        wait
    }

    /// A normal close: no tab's backup copies are needed any more.
    pub fn end(&mut self) {
        self.emergency.forget();
        for parts in self.parts.values_mut() {
            parts.snapshots.emergency().forget();
            parts.backups.end();
        }
    }
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
