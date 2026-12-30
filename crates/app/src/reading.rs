//! Opening projects and importing files on another thread
//! ([decision 0330](../../../docs/decisions/0330-long-work-in-the-background.md)):
//! reading a big one takes seconds, and the window goes on meanwhile. The
//! status bar says what is being read, with Stop, once it takes longer
//! than a moment. What was read goes into the tab it was asked for in; if
//! that tab was closed meanwhile, nowhere.

use crate::project::{CantOpen, go_to_its_tab, tab_with};
use fileio::on_disk::OnDisk;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ui::{FileWork, SceneTabs, TabId, Task};
use words::tr;

/// How long the window waits for a file: most are read by then, and open
/// as if at once.
const PATIENCE: Duration = Duration::from_millis(50);

/// What is asked to be read.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// A project, into the tab it is asked for in, or a new one.
    Project {
        /// Which.
        path: PathBuf,
        /// Into a new tab.
        new_tab: bool,
    },
    /// Shapes from an OBJ file.
    Shapes(PathBuf),
    /// A picture, as a paint layer on this material.
    Picture(PathBuf, String),
}

/// What was read, or why it couldn't be.
enum Read {
    Project(
        Option<OnDisk>,
        Result<Box<(scene::Document, Vec<String>)>, CantOpen>,
    ),
    Shapes(Result<fileio::obj::ObjImport, String>),
    Picture(Result<(fileio::image_file::ReadImage, Option<paint::Image>), String>),
}

/// A file being read for a tab.
struct Running {
    tab: TabId,
    what: Reading,
    /// The tab's document when it was asked for: one changed since isn't
    /// replaced.
    revision: u64,
    task: Task<Read>,
}

/// The files being read, at most one for each tab.
#[derive(Default)]
pub struct Readings {
    running: Vec<Running>,
}

impl Readings {
    /// Whether anything is being read.
    pub fn busy(&self) -> bool {
        !self.running.is_empty()
    }

    /// Reads `what` for `tab`: in at once if it is quick. Refused (the
    /// workbench says why) while other file work is under way there.
    pub fn start(&mut self, tabs: &mut SceneTabs, tab: TabId, what: Reading) {
        self.begin(tabs, tab, what, read);
        self.take(tabs, PATIENCE);
    }

    /// Starts reading `what` for `tab`, as `reads` does it.
    fn begin(
        &mut self,
        tabs: &mut SceneTabs,
        tab: TabId,
        what: Reading,
        reads: impl FnOnce(&Reading, Option<u32>) -> Read + Send + 'static,
    ) {
        let Some(workbench) = tabs.get_mut(tab) else {
            return;
        };
        if workbench.file_work().is_some() {
            workbench.file_work_refused();
            return;
        }
        let size = match &what {
            Reading::Picture(_, material) => Some(workbench.paint_size(material)),
            _ => None,
        };
        let revision = workbench.document().revision();
        workbench.file_work_started(match &what {
            Reading::Project { path, .. } => FileWork::Opening(path.clone()),
            Reading::Shapes(path) | Reading::Picture(path, _) => FileWork::Importing(path.clone()),
        });
        let asked = what.clone();
        let task = Task::start(move || reads(&asked, size));
        self.running.push(Running {
            tab,
            what,
            revision,
            task,
        });
    }

    /// Takes in what has been read, and ends what was stopped or whose tab
    /// is gone. Called every frame; not while a mouse button is held, as a
    /// drag builds on the last step and nothing may come between.
    pub fn update(&mut self, tabs: &mut SceneTabs) {
        self.take(tabs, Duration::ZERO);
    }

    /// Waits for everything being read, and takes it in.
    #[cfg(test)]
    pub(crate) fn wait(&mut self, tabs: &mut SceneTabs) {
        while self.busy() {
            self.take(tabs, Duration::from_secs(60));
        }
    }

    fn take(&mut self, tabs: &mut SceneTabs, patience: Duration) {
        let until = Instant::now() + patience;
        let mut at = 0;
        while let Some(running) = self.running.get(at) {
            let Some(workbench) = tabs.get_mut(running.tab) else {
                self.running.remove(at);
                continue;
            };
            if workbench.take_reading_stopped() {
                self.running.remove(at);
                continue;
            }
            let left = until.saturating_duration_since(Instant::now());
            let Some(done) = running.task.finished(left) else {
                let watch = running.task.watch();
                workbench.file_work_at(watch.share(), watch.doing());
                at += 1;
                continue;
            };
            let running = self.running.remove(at);
            if let Some(workbench) = tabs.get_mut(running.tab) {
                workbench.reading_done();
            }
            running.land(tabs, done);
        }
    }
}

impl Running {
    /// Puts what was read into the tab it was asked for in.
    fn land(self, tabs: &mut SceneTabs, done: Result<Read, String>) {
        let Some(workbench) = tabs.get_mut(self.tab) else {
            return;
        };
        match (self.what, done) {
            (Reading::Project { path, .. }, Err(why)) => workbench.open_failed(&path, &why),
            (Reading::Project { path, .. }, Ok(Read::Project(_, Err(why)))) => {
                // Said where the person is by now, not where it was asked:
                // it is about a file, not about the work in that tab.
                why.say(tabs.active_mut(), &path);
            }
            (Reading::Shapes(path) | Reading::Picture(path, _), Err(why))
            | (Reading::Shapes(path), Ok(Read::Shapes(Err(why))))
            | (Reading::Picture(path, _), Ok(Read::Picture(Err(why)))) => {
                workbench.import_failed(&path, &why);
            }
            (Reading::Shapes(path), Ok(Read::Shapes(Ok(import)))) => {
                workbench.imported(&path, import);
            }
            (Reading::Picture(path, material), Ok(Read::Picture(Ok((image, fitted))))) => {
                workbench.import_fitted_image(&path, &material, &image, fitted);
            }
            (Reading::Project { path, new_tab }, Ok(Read::Project(on_disk, Ok(opened)))) => {
                let (document, notes) = *opened;
                // Changed since it was asked to make way: it stays, and the
                // project opens beside it.
                let changed =
                    workbench.document().revision() != self.revision || workbench.working_long();
                // Opened in another tab meanwhile: two tabs must not save
                // over each other.
                if let Some(open) = tab_with(tabs, &path).filter(|t| new_tab || *t != self.tab) {
                    go_to_its_tab(tabs, open, &path);
                    return;
                }
                let into = if new_tab || changed {
                    tabs.opened_in_new_tab(document, path, &notes)
                } else {
                    if let Some(workbench) = tabs.get_mut(self.tab) {
                        workbench.opened_noting(document, path, &notes);
                    }
                    self.tab
                };
                if let Some(workbench) = tabs.get_mut(into) {
                    workbench.set_on_disk(on_disk);
                }
            }
            // What is read is always of the kind asked for.
            _ => {}
        }
    }
}

/// Reads `what` (a picture fitted to a texture `size` pixels across).
fn read(what: &Reading, size: Option<u32>) -> Read {
    match what {
        Reading::Project { path, .. } => read_project(path),
        Reading::Shapes(path) => Read::Shapes(read_shapes(path)),
        Reading::Picture(path, _) => {
            Read::Picture(fileio::image_file::open_image(path).map(|image| {
                let fitted = size.and_then(|size| {
                    paint::Image::from_rgba(size, image.width, image.height, &image.rgba)
                });
                (image, fitted)
            }))
        }
    }
}

/// Reads the project at `path`, with every shape worked out from its
/// recorded edits, so its first frame has that behind it.
fn read_project(path: &Path) -> Read {
    // Looked at before it is read: changed while it is, it counts as
    // changed since.
    let on_disk = OnDisk::of(path);
    mesh::watch::stage(tr("reading the file"), 0.0, 0.5);
    let read = fileio::project::open_noting(path).map_err(|why| CantOpen::of(path, &why));
    if let Ok((document, _)) = &read {
        let scene = document.scene();
        mesh::watch::stage(tr("getting the shapes ready"), 0.5, 1.0);
        let all = scene.walk();
        let counting = mesh::watch::counting(all.len());
        for (id, _) in all {
            counting.step();
            if mesh::watch::stopped() {
                break;
            }
            scene.evaluated(id);
        }
    }
    Read::Project(on_disk, read.map(Box::new))
}

/// Reads the shapes in the OBJ file at `path`, with its materials' files.
pub(crate) fn read_shapes(path: &Path) -> Result<fileio::obj::ObjImport, String> {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size > fileio::limits::MAX_UNPACKED {
        return Err(ui::text::tr(fileio::limits::TOO_MUCH).to_string());
    }
    mesh::watch::stage(tr("reading the file"), 0.0, 0.1);
    let bytes = std::fs::read(path).map_err(|why| why.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    mesh::watch::stage(tr("making the shapes"), 0.1, 0.9);
    let mut import = fileio::obj::read_obj(
        &text,
        fileio::export::FileUnits::Metres,
        fileio::export::UpAxis::Y,
    )
    .map_err(|why| why.to_string())?;
    import.colour_from_files(path.parent().unwrap_or(Path::new(".")));
    Ok(import)
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
