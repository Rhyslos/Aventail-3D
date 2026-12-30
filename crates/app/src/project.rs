//! Saving and opening projects for the workbench: the native Open and
//! Save dialogs, and the `fileio` calls. The workbench says what it wants
//! ([`ui::WorkbenchAction`]); this carries it out and reports back.
//! Saving and exporting are done in two halves: the work itself, on a copy
//! of the document, which [`crate::file_work`] runs on another thread
//! (decision 0163), and the report to the workbench afterwards.

use crate::branding::{APP_NAME, PROJECT_EXTENSION};
use crate::reading::{Reading, Readings};
use fileio::on_disk::OnDisk;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ui::{FilePurpose, Workbench};
use words::{tr, trf};

/// What a system file window gave back.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked<T> {
    /// The person chose this.
    Chosen(T),
    /// The person closed the window without choosing.
    Closed,
    /// No window came: nothing came back at once (see [`NO_WINDOW_WITHIN`]).
    NoWindow,
}

/// How soon a file window that gives nothing back counts as never shown.
/// The windows only say "nothing chosen", whether the person closed the
/// window or it couldn't open (on Linux it needs the desktop's file portal
/// or the zenity program); but hardly anybody sees a window and closes it
/// within two seconds, while one that can't open comes back quickly: on a
/// busy computer that took more than half a second, so the export did
/// nothing and said nothing (a review found it). If a person does close
/// one that fast, they are offered a path to type, which they can close.
pub const NO_WINDOW_WITHIN: Duration = Duration::from_secs(2);

/// What a file window that gave back `result` after `took` means.
pub fn asked<T>(result: Option<T>, took: Duration) -> Asked<T> {
    match result {
        Some(chosen) => Asked::Chosen(chosen),
        None if took < NO_WINDOW_WITHIN => Asked::NoWindow,
        None => Asked::Closed,
    }
}

/// Shows a file window with `show` and says what came of it.
fn ask<T>(show: impl FnOnce() -> Option<T>) -> Asked<T> {
    let start = Instant::now();
    let result = show();
    asked(result, start.elapsed())
}

/// The home folder, to start typing a path from when there's no project
/// folder.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Where typing a path starts: `folder` (or the home folder) and `name`.
fn typed_start(folder: Option<&Path>, name: Option<&str>) -> Option<PathBuf> {
    let folder = folder.map(Path::to_path_buf).or_else(home)?;
    Some(match name {
        Some(name) => folder.join(name),
        None => folder,
    })
}

/// `path` ending in `.avtl`: added if the name typed in the Save dialog
/// left it out (other dots in the name are kept).
pub fn with_extension(path: PathBuf) -> PathBuf {
    let has_it = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(PROJECT_EXTENSION));
    if has_it {
        path
    } else {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(PROJECT_EXTENSION);
        path.with_file_name(name)
    }
}

/// The dialogs' file type filter: "Aventail 3D project (*.avtl)".
fn filter_name() -> String {
    trf!("{} project", APP_NAME)
}

/// The project file name to offer: the project's own, or Untitled.
fn project_name(current: Option<&Path>) -> String {
    current.and_then(Path::file_name).map_or_else(
        || trf!("Untitled.{}", PROJECT_EXTENSION),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Asks where to save, starting in the project's folder with its name.
fn ask_where_to_save(current: Option<&Path>) -> Asked<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(tr("Save project"))
        .add_filter(filter_name(), &[PROJECT_EXTENSION])
        .set_file_name(project_name(current));
    if let Some(folder) = current.and_then(Path::parent) {
        dialog = dialog.set_directory(folder);
    }
    match ask(|| dialog.save_file()) {
        Asked::Chosen(path) => Asked::Chosen(with_extension(path)),
        other => other,
    }
}

/// Asks which project to open.
fn ask_which_to_open(current: Option<&Path>) -> Asked<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(tr("Open project"))
        .add_filter(filter_name(), &[PROJECT_EXTENSION]);
    if let Some(folder) = current.and_then(Path::parent) {
        dialog = dialog.set_directory(folder);
    }
    ask(|| dialog.pick_file())
}

/// Where to save the workbench's document: `path`, or where the user
/// chooses; `None` if they close the dialog (and the workbench told), or
/// if it couldn't open (the workbench then asks for the path itself).
pub fn where_to_save(workbench: &mut Workbench, path: Option<PathBuf>) -> Option<PathBuf> {
    if path.is_some() {
        return path;
    }
    let current = workbench.project_path().map(Path::to_path_buf);
    match ask_where_to_save(current.as_deref()) {
        Asked::Chosen(path) => Some(path),
        Asked::Closed => {
            workbench.save_cancelled();
            None
        }
        Asked::NoWindow => {
            let name = project_name(current.as_deref());
            let start = typed_start(current.as_deref().and_then(Path::parent), Some(&name));
            workbench.file_window_missing(
                FilePurpose::SaveProject {
                    extension: PROJECT_EXTENSION.to_string(),
                },
                start,
            );
            None
        }
    }
}

/// How a save went: whether the project was saved, and how the export
/// into its game project folder that follows every save went, if it has
/// one (decision 0076).
#[derive(Debug)]
pub struct SaveOutcome {
    /// Saved, or why not.
    pub result: Result<(), ui::SaveTrouble>,
    /// The export after it, if any (only once saved).
    pub export: Option<ui::TargetOutcome>,
    /// The file as it was left, once saved.
    pub on_disk: Option<OnDisk>,
    /// Nothing was saved, because somebody else changed the file.
    pub changed: bool,
}

/// Saves `document` to `path`, then exports it as `export` says if the
/// save succeeded. The work of a save: slow for heavy projects (the file
/// is opened again to check it), so run away from the window's thread.
/// Nothing is saved over a file that is no longer as `known` says.
pub fn save_work(
    document: &scene::Document,
    path: &Path,
    export: Option<&ui::TargetRequest>,
    known: Option<&OnDisk>,
) -> SaveOutcome {
    match fileio::project::save_over(path, document, known) {
        Ok(()) => SaveOutcome {
            result: Ok(()),
            on_disk: OnDisk::of(path),
            changed: false,
            export: export.map(|request| export_into_work(document, request)),
        },
        Err(error) => SaveOutcome {
            result: Err(ui::SaveTrouble {
                trouble: error.trouble(),
                would_not_open: matches!(error, fileio::project::ProjectError::WouldNotReopen(_)),
                why: error.to_string(),
            }),
            on_disk: None,
            changed: matches!(error, fileio::project::ProjectError::ChangedOnDisk),
            export: None,
        },
    }
}

/// Tells the workbench how the save of its document as it was at
/// `revision` to `path` went.
pub fn report_saved(workbench: &mut Workbench, path: PathBuf, revision: u64, outcome: SaveOutcome) {
    match outcome.result {
        Ok(()) => {
            workbench.saved_at(path, revision, outcome.export);
            workbench.set_on_disk(outcome.on_disk);
        }
        Err(_) if outcome.changed => workbench.save_would_replace(path),
        Err(why) => workbench.save_failed_because(why),
    }
}

/// Saves the workbench's document to `path` here, on this thread, and
/// reports back (the window saves on another thread, [`crate::file_work`]).
#[cfg(test)]
pub fn save_to(workbench: &mut Workbench, path: PathBuf) {
    let export = workbench.save_export_request(&path);
    let revision = workbench.document().revision();
    let known = workbench.expected_on_disk(&path);
    let outcome = save_work(workbench.document(), &path, export.as_ref(), known.as_ref());
    report_saved(workbench, path, revision, outcome);
}

/// Exports `document` into its game project folder as `request` says.
pub fn export_into_work(
    document: &scene::Document,
    request: &ui::TargetRequest,
) -> ui::TargetOutcome {
    fileio::engine::export_into(
        &request.folder,
        &request.name,
        document,
        request.preset,
        &request.options,
        &generator(),
        APP_NAME,
    )
    .map_err(|e| e.to_string())
}

/// The folder to export the kit pieces of `request` into: its own, or one
/// the user chooses (decision 0078); `None` if they close the dialog.
pub fn kit_folder(workbench: &mut Workbench, request: &ui::KitRequest) -> Option<PathBuf> {
    if let Some(folder) = &request.folder {
        return Some(folder.clone());
    }
    let mut dialog = rfd::FileDialog::new().set_title(tr("Export kit into"));
    let project_folder = workbench
        .project_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    if let Some(folder) = &project_folder {
        dialog = dialog.set_directory(folder);
    }
    match ask(|| dialog.pick_folder()) {
        Asked::Chosen(folder) => Some(folder),
        Asked::Closed => None,
        Asked::NoWindow => {
            workbench.file_window_missing(
                FilePurpose::ExportKit(Box::new(request.clone())),
                typed_start(project_folder.as_deref(), None),
            );
            None
        }
    }
}

/// Exports each piece of `request` into `folder`, from `document`.
pub fn kit_work(
    document: &scene::Document,
    request: &ui::KitRequest,
    folder: &Path,
) -> ui::KitOutcome {
    fileio::engine::export_kit(
        folder,
        document,
        &request.pieces,
        request.format,
        &request.options,
        &generator(),
        APP_NAME,
    )
    .map(|pieces| {
        pieces
            .into_iter()
            .map(|(name, result)| (name, result.map_err(|e| e.to_string())))
            .collect()
    })
    .map_err(|e| e.to_string())
}

/// Asks which folder of a game project to export into, starting at
/// `start`, and tells the workbench.
pub fn choose_export_folder(workbench: &mut Workbench, start: Option<PathBuf>) {
    let mut dialog = rfd::FileDialog::new().set_title(tr("Game project folder"));
    let start = start.filter(|s| s.is_dir());
    if let Some(start) = &start {
        dialog = dialog.set_directory(start);
    }
    match ask(|| dialog.pick_folder()) {
        Asked::Chosen(folder) => workbench.export_folder_chosen(folder),
        Asked::Closed => {}
        Asked::NoWindow => {
            workbench
                .file_window_missing(FilePurpose::GameFolder, typed_start(start.as_deref(), None));
        }
    }
}

/// Asks which folder to bake maps into (decision 0250), starting beside
/// the project, and starts the bake there.
pub fn choose_bake_folder(workbench: &mut Workbench) {
    let mut dialog = rfd::FileDialog::new().set_title(tr("Bake maps into"));
    let start = workbench
        .project_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    if let Some(start) = &start {
        dialog = dialog.set_directory(start);
    }
    match ask(|| dialog.pick_folder()) {
        Asked::Chosen(folder) => workbench.bake_into(folder),
        Asked::Closed => {}
        Asked::NoWindow => {
            workbench
                .file_window_missing(FilePurpose::BakeFolder, typed_start(start.as_deref(), None));
        }
    }
}

/// Asks which folder to export the Material mode's graph's textures into
/// (decision 0262), then exports them there.
pub fn choose_graph_textures_folder(workbench: &mut Workbench) {
    let mut dialog = rfd::FileDialog::new().set_title(tr("Export the textures into"));
    let start = workbench
        .project_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    if let Some(start) = &start {
        dialog = dialog.set_directory(start);
    }
    match ask(|| dialog.pick_folder()) {
        Asked::Chosen(folder) => workbench.export_graph_textures_into(folder),
        Asked::Closed => {}
        Asked::NoWindow => {
            workbench.file_window_missing(
                FilePurpose::GraphTextures,
                typed_start(start.as_deref(), None),
            );
        }
    }
}
/// The project to open: `path`, or the one the person chooses (the file
/// window starting in the open project's folder). `None` if they close
/// the window, or if no window came: then the workbench asks for the path
/// to be typed, for `purpose` (opening here, or in a new tab, decision
/// 0266).
pub fn which_to_open(
    workbench: &mut Workbench,
    path: Option<PathBuf>,
    purpose: FilePurpose,
) -> Option<PathBuf> {
    if path.is_some() {
        return path;
    }
    // The open project's folder, or else the last one opened or saved
    // (after New, there is no open project).
    let current = workbench
        .project_path()
        .or_else(|| workbench.recent_projects().first().map(PathBuf::as_path))
        .map(Path::to_path_buf);
    match ask_which_to_open(current.as_deref()) {
        Asked::Chosen(path) => Some(path),
        Asked::Closed => None,
        Asked::NoWindow => {
            let folder = current.as_deref().and_then(Path::parent);
            workbench.file_window_missing(purpose, typed_start(folder, None));
            None
        }
    }
}

/// Opens the project at `path` in a new tab of `tabs` (decision 0266),
/// asked for by the tab `from` (which says so if it can't be opened). A
/// project already open in a tab isn't opened twice: its tab is used.
/// Returns whether the project is open now.
pub fn open_in_new_tab(tabs: &mut ui::SceneTabs, from: ui::TabId, path: PathBuf) -> bool {
    if let Some(open) = tab_with(tabs, &path) {
        go_to_its_tab(tabs, open, &path);
        return true;
    }
    // Looked at before it is read: changed while it is, it counts as
    // changed since.
    let on_disk = OnDisk::of(&path);
    match fileio::project::open_noting(&path) {
        Ok((document, notes)) => {
            tabs.opened_in_new_tab(document, path, &notes);
            tabs.active_mut().set_on_disk(on_disk);
            true
        }
        Err(error) => {
            if let Some(workbench) = tabs.get_mut(from) {
                CantOpen::of(&path, &error).say(workbench, &path);
            }
            false
        }
    }
}

/// The tab that has the file at `path` open, however the path is written.
pub fn tab_with(tabs: &ui::SceneTabs, path: &Path) -> Option<ui::TabId> {
    tabs.tab_with_project(path)
        .or_else(|| tabs.tab_with_file(&OnDisk::of(path)?))
}

/// Goes to the tab `open`, which has the project at `path` open already.
pub(crate) fn go_to_its_tab(tabs: &mut ui::SceneTabs, open: ui::TabId, path: &Path) {
    tabs.switch_to(open);
    tabs.active_mut().set_note(trf!(
        "{} is open already: this is its tab.",
        file_name(path)
    ));
}

/// A file's name, for a message.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Reads the project at `path` (or one chosen now) into the tab `tab`, in
/// place of what it has, or into a new tab (`new_tab`); or, when another
/// tab has that project open, goes there instead, so that no two tabs save
/// over each other.
pub fn open_in(
    tabs: &mut ui::SceneTabs,
    readings: &mut Readings,
    tab: ui::TabId,
    path: Option<PathBuf>,
    new_tab: bool,
) {
    let Some(workbench) = tabs.get_mut(tab) else {
        return;
    };
    let purpose = if new_tab {
        FilePurpose::OpenProjectInNewTab
    } else {
        FilePurpose::OpenProject
    };
    let Some(path) = which_to_open(workbench, path, purpose) else {
        return;
    };
    match tab_with(tabs, &path).filter(|open| new_tab || *open != tab) {
        Some(open) => go_to_its_tab(tabs, open, &path),
        None => readings.start(tabs, tab, Reading::Project { path, new_tab }),
    }
}

/// Whether the project of the tab `tab` can be saved to `path`: not over
/// one that another tab has open (its name is then in the reason).
pub fn may_save_to(tabs: &ui::SceneTabs, tab: ui::TabId, path: &Path) -> Result<(), String> {
    let own = tabs.get(tab).and_then(Workbench::project_path);
    if own == Some(path) {
        return Ok(());
    }
    match tab_with(tabs, path).filter(|open| *open != tab) {
        None => Ok(()),
        Some(_) => Err(trf!(
            "{} is open in another tab. Save under another name, or close that tab first",
            file_name(path)
        )),
    }
}

/// Opens the project at `path` into the workbench and reports back.
pub fn open_from(workbench: &mut Workbench, path: PathBuf) {
    let on_disk = OnDisk::of(&path);
    match fileio::project::open_noting(&path) {
        Ok((document, notes)) => {
            workbench.opened_noting(document, path, &notes);
            workbench.set_on_disk(on_disk);
        }
        Err(error) => CantOpen::of(&path, &error).say(workbench, &path),
    }
}

/// Why a project can't be opened, and what else there is.
#[derive(Debug, Clone, Default)]
pub struct CantOpen {
    /// Why, in the app's or the system's words.
    pub why: String,
    /// Whether the file itself is no good.
    pub damaged: bool,
    /// The save before it, if that opens, and when it was made.
    pub before: Option<(PathBuf, std::time::SystemTime)>,
}

impl CantOpen {
    /// What `error` says about the project at `path`. Tries the save before
    /// it, so it is asked for where the project was read.
    pub fn of(path: &Path, error: &fileio::ProjectError) -> Self {
        let before = error
            .is_damage()
            .then(|| fileio::project::save_before(path))
            .flatten();
        // Any file at all can be chosen: one that isn't a project, with
        // nothing beside it, isn't a damaged one.
        let never_one = matches!(error, fileio::ProjectError::NotAProject) && before.is_none();
        Self {
            why: error.to_string(),
            damaged: error.is_damage() && !never_one,
            before,
        }
    }

    /// Has the workbench say so.
    pub fn say(self, workbench: &mut Workbench, path: &Path) {
        if self.damaged {
            workbench.project_damaged(path, &self.why, self.before);
        } else {
            workbench.open_failed(path, &self.why);
        }
    }
}

/// Opens `before`, the save before the damaged project at `path` made
/// `when`, in a tab of `tabs` where it replaces nothing: as work of that
/// project that isn't saved, so nothing is written until the person saves.
/// `from` is the tab that asked, which says so if it can't be opened.
pub fn open_save_before(
    tabs: &mut ui::SceneTabs,
    from: ui::TabId,
    path: PathBuf,
    before: &Path,
    when: &str,
) {
    match fileio::project::open(before) {
        Ok(document) => {
            tabs.recovered(document, Some(path), when);
        }
        Err(why) => tabs
            .get_or_active_mut(Some(from))
            .recovery_failed(&why.to_string()),
    }
}

/// The name the app writes into exported files: "Aventail 3D 0.0.1".
fn generator() -> String {
    // Written into files: the same in every language.
    format!("{} {}", APP_NAME, env!("CARGO_PKG_VERSION"))
}

/// `path` ending in `.extension`: added if the name typed left it out.
fn with_file_extension(path: PathBuf, extension: &str) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    {
        return path;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(extension);
    path.with_file_name(name)
}

/// Where to export as `request` says: its path, or where the user
/// chooses; `None` if they close the dialog.
pub fn export_path(workbench: &mut Workbench, request: &ui::ExportRequest) -> Option<PathBuf> {
    if let Some(path) = &request.path {
        return Some(path.clone());
    }
    let extension = request.format.extension();
    let mut dialog = rfd::FileDialog::new()
        .set_title(tr("Export"))
        .add_filter(request.format.name(), &[extension])
        .set_file_name(&request.suggested_name);
    let folder = workbench
        .project_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    if let Some(folder) = &folder {
        dialog = dialog.set_directory(folder);
    }
    match ask(|| dialog.save_file()) {
        Asked::Chosen(path) => Some(with_file_extension(path, extension)),
        Asked::Closed => {
            workbench.set_note(tr("Nothing exported: no file was chosen.").to_string());
            None
        }
        Asked::NoWindow => {
            workbench.file_window_missing(
                FilePurpose::Export(Box::new(request.clone())),
                typed_start(folder.as_deref(), Some(&request.suggested_name)),
            );
            None
        }
    }
}

/// Exports `document` to `path` as `request` says: the work of an export,
/// slow for heavy scenes, so run away from the window's thread.
pub fn export_work(
    document: &scene::Document,
    request: &ui::ExportRequest,
    path: &Path,
) -> Result<fileio::export::ExportSummary, ExportFailed> {
    fileio::export::export_to(
        path,
        document,
        request.format,
        &request.options,
        &generator(),
    )
    .map_err(|e| ExportFailed {
        merge: matches!(e, fileio::export::ExportError::Merge { .. }),
        why: e.to_string(),
    })
}

/// Why an export failed: in plain words, and whether it was merging an
/// STL file's shapes into one solid (decision 0298), which the Export
/// window then offers to do without.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportFailed {
    /// Why, in plain words.
    pub why: String,
    /// Whether merging the shapes failed.
    pub merge: bool,
}

/// Tells the workbench how the export of `request` to `path` went.
pub fn report_exported(
    workbench: &mut Workbench,
    request: &ui::ExportRequest,
    path: PathBuf,
    result: Result<fileio::export::ExportSummary, ExportFailed>,
) {
    match result {
        Ok(summary) => workbench.exported(request, path, summary),
        Err(failed) if failed.merge => workbench.merge_failed(request, path, &failed.why),
        Err(failed) => workbench.export_failed(&failed.why),
    }
}

/// Exports the workbench's document to `path` here, on this thread, and
/// reports back (the window exports on another thread).
#[cfg(test)]
pub fn export_to(workbench: &mut Workbench, request: &ui::ExportRequest, path: PathBuf) {
    let result = export_work(workbench.document(), request, &path);
    report_exported(workbench, request, path, result);
}

/// The file to import into the workbench's scene: `path`, or the one the
/// user chooses. `None` as for [`which_to_open`].
pub fn which_to_import(workbench: &mut Workbench, path: Option<PathBuf>) -> Option<PathBuf> {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Import"))
                .add_filter("OBJ", &["obj"]);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return None,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::Import,
                        typed_start(folder.as_deref(), None),
                    );
                    return None;
                }
            }
        }
    };
    Some(path)
}

/// The image to import as a paint layer on the texture set of `material`
/// (decision 0177): `path`, or the one the user chooses. `None` as for
/// [`which_to_open`].
pub fn which_paint_image(
    workbench: &mut Workbench,
    material: &str,
    path: Option<PathBuf>,
) -> Option<PathBuf> {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Import an image"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return None,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::PaintImage {
                            material: material.to_string(),
                        },
                        typed_start(folder.as_deref(), None),
                    );
                    return None;
                }
            }
        }
    };
    Some(path)
}

/// Reads a picture for projection painting (decision 0186), a stencil or a
/// decal (decision 0353): `path`, or
/// the one the user chooses.
pub fn choose_stencil(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Choose a picture"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::Stencil,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    match fileio::image_file::open_image(&path) {
        Ok(image) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            workbench.set_stencil(&name, &image);
        }
        Err(why) => workbench.import_failed(&path, &why),
    }
}

/// Reads a reference image for the shape canvas (decision 0273): `path`,
/// or the one the user chooses.
pub fn choose_reference(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Choose a reference image"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::Reference,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    match fileio::image_file::open_reference(&path) {
        Ok(image) => workbench.set_shape_reference(image),
        Err(why) => workbench.import_failed(&path, &why),
    }
}

/// Reads a photo or painting for an Image box (decision 0284): `path`,
/// or the one the user chooses.
pub fn choose_photo(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Bring in a picture"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::Photo,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    match fileio::image_file::open_photo(&path) {
        Ok(photo) => workbench.set_box_photo(photo),
        Err(why) => workbench.import_failed(&path, &why),
    }
}

/// Runs the script file at `path`, asking which first when `None`
/// (decision 0301): the workbench reads and runs it.
pub fn run_script(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Run a script file"))
                .add_filter(tr("Scripts"), &["lsc", "lua"]);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::Script,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    workbench.run_script_file(&path);
}

/// Shows the script file at `path` for installing, asking which first
/// when `None` (decision 0307): the workbench reads it and shows it.
pub fn install_script(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let dialog = rfd::FileDialog::new()
                .set_title(tr("Install a script"))
                .add_filter(tr("Scripts"), &["lsc", "lua"]);
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(FilePurpose::InstallScript, None);
                    return;
                }
            }
        }
    };
    workbench.install_script_file(&path);
}

/// Writes the script `file` (the project's when `kept`, else your
/// library's) to `path`, asking where first when `None` (decision 0307).
pub fn export_script(workbench: &mut Workbench, file: &str, kept: bool, path: Option<PathBuf>) {
    let Some(script) = workbench.script_to_export(file, kept) else {
        return;
    };
    let path = match path {
        Some(path) => path,
        None => {
            let ending = file.rsplit_once('.').map_or("lua", |(_, e)| e).to_string();
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Export the script"))
                .add_filter(tr("Scripts"), &[ending.as_str()])
                .set_file_name(file);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.save_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::ExportScript {
                            file: file.to_string(),
                            project: kept,
                        },
                        typed_start(folder.as_deref(), Some(file)),
                    );
                    return;
                }
            }
        }
    };
    let result =
        fileio::project::safe_write(&path, script.text.as_bytes()).map_err(|why| why.to_string());
    workbench.script_exported(&path, result);
}

/// Asks which folder a script may read and write (decision 0307), when
/// `path` is `None`, and hands it to the workbench.
pub fn choose_script_folder(
    workbench: &mut Workbench,
    path: Option<PathBuf>,
    start: Option<PathBuf>,
) {
    if let Some(path) = path {
        workbench.script_folder_chosen(path);
        return;
    }
    let mut dialog = rfd::FileDialog::new().set_title(tr("The folder the script may use"));
    let start = start.or_else(|| {
        workbench
            .project_path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    });
    if let Some(start) = &start {
        dialog = dialog.set_directory(start);
    }
    match ask(|| dialog.pick_folder()) {
        Asked::Chosen(folder) => workbench.script_folder_chosen(folder),
        Asked::Closed => {}
        Asked::NoWindow => workbench.file_window_missing(
            FilePurpose::ScriptFolder,
            typed_start(start.as_deref(), None),
        ),
    }
}

/// Reads a small picture for a Stamps box (decision 0285): `path`, or
/// the one the user chooses.
pub fn choose_stamp(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Add a stamp"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::Stamp,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    match fileio::image_file::open_stamp(&path) {
        Ok(stamp) => workbench.add_box_stamp(stamp),
        Err(why) => workbench.import_failed(&path, &why),
    }
}

/// Brings a picture in as a sculpting alpha of your own (decision 0308):
/// `path`, or the one the user chooses.
pub fn choose_alpha(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let dialog = rfd::FileDialog::new()
                .set_title(tr("Add an alpha"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(FilePurpose::Alpha, None);
                    return;
                }
            }
        }
    };
    workbench.bring_in_alpha(&path);
}

/// Reads a texture picture of your own (decision 0244): `path`, or the
/// one the user chooses.
pub fn choose_uv_texture(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Choose a texture picture"))
                .add_filter(tr("Images"), &fileio::image_file::IMAGE_EXTENSIONS);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::UvTexture,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    match fileio::image_file::open_image(&path) {
        Ok(image) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            workbench.set_uv_texture(&name, &image);
        }
        Err(why) => workbench.import_failed(&path, &why),
    }
}

/// Writes the UV layout (decision 0244) as SVG lines or a PNG picture:
/// to `path`, or where the user chooses.
pub fn export_uv_layout(workbench: &mut Workbench, svg: bool, path: Option<PathBuf>) {
    let Some(bytes) = workbench.uv_layout_file(svg) else {
        return;
    };
    let extension = if svg { "svg" } else { "png" };
    let path = match path {
        Some(path) => path,
        None => {
            let file = format!("UV layout.{extension}");
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Export the UV layout"))
                .add_filter(
                    if svg {
                        tr("SVG pictures")
                    } else {
                        tr("PNG pictures")
                    },
                    &[extension],
                )
                .set_file_name(file.clone());
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.save_file()) {
                Asked::Chosen(path) => with_file_extension(path, extension),
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::UvLayout { svg },
                        typed_start(folder.as_deref(), Some(&file)),
                    );
                    return;
                }
            }
        }
    };
    let result = fileio::project::safe_write(&path, &bytes).map_err(|why| why.to_string());
    workbench.uv_layout_exported(&path, result);
}

/// The largest palette file read, in bytes.
const MAX_PALETTE_FILE: u64 = 1 << 20;

/// Reads a GIMP palette file into the project's palettes (decision
/// 0183): `path`, or the one the user chooses.
pub fn import_palette(workbench: &mut Workbench, path: Option<PathBuf>) {
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Import a palette"))
                .add_filter(tr("GIMP palettes"), &["gpl"]);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::ImportPalette,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > MAX_PALETTE_FILE {
        return workbench.import_failed(&path, tr("it is too large for a palette"));
    }
    match std::fs::read(&path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            workbench.import_palette(&path, &text);
        }
        Err(why) => workbench.import_failed(&path, &why.to_string()),
    }
}

/// Writes the project's palette number `index` as a GIMP palette file
/// (decision 0183): to `path`, or where the user chooses.
pub fn export_palette(workbench: &mut Workbench, index: usize, path: Option<PathBuf>) {
    let Some((name, text)) = workbench.palette_file(index) else {
        return;
    };
    let path = match path {
        Some(path) => path,
        None => {
            let file: String = name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == ' ' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let file = format!("{}.gpl", file.trim());
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Export the palette"))
                .add_filter(tr("GIMP palettes"), &["gpl"])
                .set_file_name(file.clone());
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.save_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::ExportPalette { index },
                        typed_start(folder.as_deref(), Some(&file)),
                    );
                    return;
                }
            }
        }
    };
    let result = fileio::project::safe_write(&path, text.as_bytes()).map_err(|why| why.to_string());
    workbench.palette_exported(&path, result);
}

/// Writes the box file of your own box (decision 0263): to `path`, or
/// where the user chooses.
pub fn save_box_file(workbench: &mut Workbench, path: Option<PathBuf>) {
    use fileio::own_box_file::BOX_EXTENSION;
    let Some((name, text)) = workbench.box_file() else {
        return;
    };
    let path = match path {
        Some(path) => path,
        None => {
            let file = format!("{}.{BOX_EXTENSION}", safe_file_name(&name));
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Save the box file"))
                .add_filter(box_filter(), &[BOX_EXTENSION])
                .set_file_name(file.clone());
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.save_file()) {
                Asked::Chosen(path) => with_file_extension(path, BOX_EXTENSION),
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::SaveBoxFile,
                        typed_start(folder.as_deref(), Some(&file)),
                    );
                    return;
                }
            }
        }
    };
    let result = fileio::project::safe_write(&path, text.as_bytes()).map_err(|why| why.to_string());
    workbench.box_file_saved(&path, result);
}

/// Reads a box file into your library (decision 0263): `path`, or the
/// one the user chooses.
pub fn load_box_file(workbench: &mut Workbench, path: Option<PathBuf>) {
    use fileio::own_box_file::{BOX_EXTENSION, MAX_BOX_FILE};
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Bring in a box file"))
                .add_filter(box_filter(), &[BOX_EXTENSION]);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::LoadBoxFile,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > MAX_BOX_FILE {
        return workbench.import_failed(&path, tr("it is too large to be a box file"));
    }
    match std::fs::read(&path) {
        Ok(bytes) => workbench.load_box_file(&path, &bytes),
        Err(why) => workbench.import_failed(&path, &why.to_string()),
    }
}

/// Writes the pack chosen in the library browser (decision 0292): to
/// `path`, or where the user chooses.
pub fn save_pack(workbench: &mut Workbench, path: Option<PathBuf>) {
    use fileio::pack_file::PACK_EXTENSION;
    let Some((name, text)) = workbench.pack_file() else {
        return;
    };
    let path = match path {
        Some(path) => path,
        None => {
            let file = format!("{}.{PACK_EXTENSION}", safe_file_name(&name));
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Save the pack"))
                .add_filter(tr("Packs"), &[PACK_EXTENSION])
                .set_file_name(file.clone());
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.save_file()) {
                Asked::Chosen(path) => with_file_extension(path, PACK_EXTENSION),
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::SavePack,
                        typed_start(folder.as_deref(), Some(&file)),
                    );
                    return;
                }
            }
        }
    };
    let result = fileio::project::safe_write(&path, text.as_bytes()).map_err(|why| why.to_string());
    workbench.pack_saved(&path, result);
}

/// Reads a pack, graph file or box file into your library (decision
/// 0292): `path`, or the one the user chooses.
pub fn bring_into_library(workbench: &mut Workbench, path: Option<PathBuf>) {
    use fileio::graph_file::{GRAPH_EXTENSION, MAX_GRAPH_FILE};
    use fileio::own_box_file::{BOX_EXTENSION, MAX_BOX_FILE};
    use fileio::pack_file::{MAX_PACK_FILE, PACK_EXTENSION};
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Bring into your library"))
                .add_filter(
                    tr("Packs, graph files and box files"),
                    &[PACK_EXTENSION, GRAPH_EXTENSION, BOX_EXTENSION],
                );
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::BringIntoLibrary,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    let most = MAX_PACK_FILE.max(MAX_GRAPH_FILE).max(MAX_BOX_FILE);
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > most {
        return workbench.import_failed(&path, tr("it is too large to bring in"));
    }
    match std::fs::read(&path) {
        Ok(bytes) => workbench.bring_into_library(&path, &bytes),
        Err(why) => workbench.import_failed(&path, &why.to_string()),
    }
}

/// The filter name of box files in the file windows.
fn box_filter() -> &'static str {
    tr("Box files")
}

/// The filter name of preset files in the file windows.
fn preset_filter() -> &'static str {
    tr("Presets")
}

/// `name` made safe for a file name.
fn safe_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Writes a preset file of `kind` (decision 0206): to `path`, or where
/// the user chooses.
pub fn save_preset(workbench: &mut Workbench, kind: ui::PresetKind, path: Option<PathBuf>) {
    use fileio::preset::PRESET_EXTENSION;
    let Some((name, text)) = workbench.preset_file(kind) else {
        return;
    };
    let path = match path {
        Some(path) => path,
        None => {
            let file = format!("{}.{PRESET_EXTENSION}", safe_file_name(&name));
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Save the preset"))
                .add_filter(preset_filter(), &[PRESET_EXTENSION])
                .set_file_name(file.clone());
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.save_file()) {
                Asked::Chosen(path) => with_file_extension(path, PRESET_EXTENSION),
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::SavePreset { kind },
                        typed_start(folder.as_deref(), Some(&file)),
                    );
                    return;
                }
            }
        }
    };
    let result = fileio::project::safe_write(&path, text.as_bytes()).map_err(|why| why.to_string());
    workbench.preset_saved(&path, result);
}

/// Reads a preset file (decision 0206): `path`, or the one the user
/// chooses.
pub fn load_preset(workbench: &mut Workbench, path: Option<PathBuf>) {
    use fileio::preset::{MAX_PRESET_FILE, PRESET_EXTENSION};
    let path = match path {
        Some(path) => path,
        None => {
            let mut dialog = rfd::FileDialog::new()
                .set_title(tr("Load a preset"))
                .add_filter(preset_filter(), &[PRESET_EXTENSION]);
            let folder = workbench
                .project_path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            if let Some(folder) = &folder {
                dialog = dialog.set_directory(folder);
            }
            match ask(|| dialog.pick_file()) {
                Asked::Chosen(path) => path,
                Asked::Closed => return,
                Asked::NoWindow => {
                    workbench.file_window_missing(
                        FilePurpose::LoadPreset,
                        typed_start(folder.as_deref(), None),
                    );
                    return;
                }
            }
        }
    };
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > MAX_PRESET_FILE {
        return workbench.import_failed(&path, tr("it is too large for a preset"));
    }
    match std::fs::read(&path) {
        Ok(bytes) => workbench.load_preset(&path, &bytes),
        Err(why) => workbench.import_failed(&path, &why.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workbench() -> Workbench {
        Workbench::new(crate::app_info(), None)
    }

    #[test]
    fn the_extension_is_added_when_left_out() {
        assert_eq!(
            with_extension(PathBuf::from("/w/crate")),
            PathBuf::from("/w/crate.avtl")
        );
        assert_eq!(
            with_extension(PathBuf::from("/w/crate.v2")),
            PathBuf::from("/w/crate.v2.avtl")
        );
        assert_eq!(
            with_extension(PathBuf::from("/w/crate.AVTL")),
            PathBuf::from("/w/crate.AVTL")
        );
    }

    #[test]
    fn a_file_window_that_gives_nothing_at_once_never_showed() {
        // Nothing chosen at once: no window came (no portal, no zenity).
        assert_eq!(
            asked::<PathBuf>(None, Duration::from_millis(3)),
            Asked::NoWindow
        );
        // Nothing chosen after a while: the person closed it.
        assert_eq!(
            asked::<PathBuf>(None, Duration::from_secs(3)),
            Asked::Closed
        );
        // A choice is a choice, however quick.
        let path = PathBuf::from("/w/crate.avtl");
        assert_eq!(
            asked(Some(path.clone()), Duration::ZERO),
            Asked::Chosen(path)
        );
    }

    #[test]
    fn typing_starts_in_the_folder_given_with_the_name() {
        assert_eq!(
            typed_start(Some(Path::new("/w")), Some("crate.glb")),
            Some(PathBuf::from("/w/crate.glb"))
        );
        assert_eq!(
            typed_start(Some(Path::new("/w")), None),
            Some(PathBuf::from("/w"))
        );
        assert_eq!(project_name(None), format!("Untitled.{PROJECT_EXTENSION}"));
        assert_eq!(
            project_name(Some(Path::new("/w/barrel.avtl"))),
            "barrel.avtl"
        );
    }

    fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// What the person keeps is written with `safe_write`, never in place:
    /// a full disk would leave the file it replaces empty (the December
    /// 2026 review's S16).
    #[test]
    fn no_file_is_written_in_place() {
        // The backup folder's own small notes, made anew each time.
        let own_notes = ["autosave.rs"];
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files = Vec::new();
        for name in ["app", "bake", "fileio", "script", "ui"] {
            rust_files(&crates.join(name).join("src"), &mut files);
        }
        assert!(files.len() > 200, "{}", files.len());
        let mut wrong = Vec::new();
        for path in files {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // `text_checks` writes the language package, asked for by hand.
            let tests = name.contains("tests") || name == "text_checks.rs";
            if tests || own_notes.contains(&name.as_str()) {
                continue;
            }
            // (Windows checks files out with its own line ends.)
            let source = std::fs::read_to_string(&path).unwrap();
            let source = source.replace("\r\n", "\n");
            // A file's tests stand last.
            let code = source.split("#[cfg(test)]\nmod tests {").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                if line.contains("fs::write(") && !line.trim_start().starts_with("//") {
                    wrong.push(format!("{}:{}", path.display(), n + 1));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "use fileio::project::safe_write: {wrong:#?}"
        );
    }

    #[test]
    fn the_filter_uses_the_apps_name() {
        assert!(filter_name().starts_with(APP_NAME));
    }

    fn temporary(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("app-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Adds an object to the project, as importing one does.
    fn add_shape(workbench: &mut Workbench, folder: &Path) {
        let model = folder.join("triangle.obj");
        fileio::project::safe_write(&model, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let import = crate::reading::read_shapes(&model).unwrap();
        workbench.imported(&model, import);
        assert!(workbench.has_unsaved_changes(), "{:?}", workbench.note());
    }

    fn shapes_in(path: &Path) -> usize {
        let document = fileio::project::open(path).unwrap();
        document.scene().children(None).len()
    }

    #[test]
    fn a_project_saved_by_another_window_meanwhile_isnt_replaced_unasked() {
        // S8: each save replaced the other's work, and the second one
        // after that the only backup too.
        let folder = temporary("two-windows");
        let path = folder.join("crate.avtl");
        let mut first = workbench();
        save_to(&mut first, path.clone());
        let mut second = workbench();
        open_from(&mut second, path.clone());
        add_shape(&mut second, &folder);
        // Its own saves, one after another, ask nothing.
        save_to(&mut second, path.clone());
        add_shape(&mut second, &folder);
        save_to(&mut second, path.clone());
        assert!(!second.is_asking_about_a_changed_file());
        assert_eq!(shapes_in(&path), 2);
        // The first window's would replace them.
        save_to(&mut first, path.clone());
        assert!(first.is_asking_about_a_changed_file());
        assert_eq!(shapes_in(&path), 2, "nothing was replaced");
        assert!(!folder.join("crate.avtl.unreadable").exists());
        // Saved elsewhere, nothing is asked, and it goes on from there.
        let other = folder.join("other.avtl");
        save_to(&mut first, other.clone());
        add_shape(&mut first, &folder);
        save_to(&mut first, other.clone());
        assert_eq!((shapes_in(&other), shapes_in(&path)), (1, 2));
        // Deleted meanwhile, there is nothing to lose.
        std::fs::remove_file(&path).unwrap();
        save_to(&mut second, path.clone());
        assert_eq!(shapes_in(&path), 2);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_project_open_in_a_tab_is_gone_to_not_opened_twice_or_saved_over() {
        let folder = temporary("two-tabs");
        std::fs::create_dir_all(folder.join("inner")).unwrap();
        let path = folder.join("crate.avtl");
        let mut made = workbench();
        save_to(&mut made, path.clone());
        let mut tabs = ui::SceneTabs::new(workbench());
        let first = tabs.active_id();
        assert!(open_in_new_tab(&mut tabs, first, path.clone()));
        let holds = tabs.active_id();
        add_shape(tabs.active_mut(), &folder);
        let empty = tabs.add_tab();
        assert_eq!(tabs.active_id(), empty);
        // The same file by another way of writing its path.
        let round = folder.join("inner").join("..").join("crate.avtl");
        for asked in [&path, &round] {
            tabs.switch_to(empty);
            let mut readings = Readings::default();
            open_in(&mut tabs, &mut readings, empty, Some(asked.clone()), false);
            assert!(!readings.busy(), "nothing to read");
            assert_eq!(tabs.active_id(), holds, "its tab");
            assert!(tabs.active().note().unwrap().contains("open already"));
            assert!(tabs.active().has_unsaved_changes(), "left as it was");
            assert_eq!(tabs.get(empty).unwrap().project_path(), None);
            assert!(open_in_new_tab(&mut tabs, empty, asked.clone()));
            assert_eq!(tabs.active_id(), holds);
            // Nor saved over from the other tab; its own save is fine.
            let why = may_save_to(&tabs, empty, asked).unwrap_err();
            assert!(why.contains("open in another tab"), "{why}");
        }
        assert_eq!(may_save_to(&tabs, holds, &path), Ok(()));
        assert_eq!(may_save_to(&tabs, empty, &folder.join("new.avtl")), Ok(()));
        // Opened again in its own tab, it is read again.
        let mut readings = Readings::default();
        open_in(&mut tabs, &mut readings, holds, Some(path.clone()), false);
        readings.wait(&mut tabs);
        assert!(!tabs.active().has_unsaved_changes());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn saving_and_opening_go_through_the_workbench() {
        let folder = std::env::temp_dir().join(format!("app-project-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("crate.avtl");

        let mut first = workbench();
        save_to(&mut first, path.clone());
        assert_eq!(first.project_path(), Some(path.as_path()));
        assert!(!first.has_unsaved_changes());
        assert!(first.title().starts_with("crate.avtl — "));

        let mut second = workbench();
        open_from(&mut second, path.clone());
        assert_eq!(second.project_path(), Some(path.as_path()));
        assert_eq!(second.recent_projects(), std::slice::from_ref(&path));

        let mut third = workbench();
        open_from(&mut third, folder.join("missing.avtl"));
        assert_eq!(third.project_path(), None);

        let mut fourth = workbench();
        save_to(&mut fourth, folder.join("no such folder").join("x.avtl"));
        assert_eq!(fourth.project_path(), None, "a failed save changes nothing");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn exporting_and_importing_go_through_the_workbench() {
        let folder = std::env::temp_dir().join(format!("app-export-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut first = workbench();
        let mut doc = scene::Document::new();
        doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(
            scene::PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        first.opened(doc, folder.join("crate.avtl"));
        let request = ui::ExportRequest {
            preset: None,
            format: fileio::export::ExportFormat::Obj,
            options: fileio::export::ExportOptions::default(),
            path: None,
            suggested_name: "Untitled.obj".into(),
        };
        let path = folder.join("crate.obj");
        export_to(&mut first, &request, path.clone());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(&format!("# {APP_NAME} ")));
        // Its materials beside it.
        assert!(text.contains("mtllib crate.mtl"));
        assert!(folder.join("crate.mtl").exists());
        assert_eq!(with_file_extension(folder.join("crate"), "obj"), path);

        let mut second = ui::SceneTabs::new(workbench());
        let mut readings = Readings::default();
        for from in [path, folder.join("missing.obj")] {
            let tab = second.active_id();
            readings.start(&mut second, tab, Reading::Shapes(from));
            readings.wait(&mut second);
            let scene = second.active().document().scene();
            assert_eq!(scene.children(None).len(), 1);
        }

        // A game project folder: every save exports there too, named after
        // the project.
        let game = folder.join("game");
        std::fs::create_dir_all(game.join("models")).unwrap();
        std::fs::write(game.join("project.godot"), "").unwrap();
        first.export_folder_chosen(game.join("models"));
        save_to(&mut first, folder.join("crate.avtl"));
        let glb = game.join("models/crate.glb");
        assert!(glb.exists());
        assert!(fileio::engine::may_replace(&glb, APP_NAME));
        // Someone else's file of that name is left alone, and the save
        // still happens.
        std::fs::write(game.join("models/barrel.glb"), "theirs").unwrap();
        save_to(&mut first, folder.join("barrel.avtl"));
        assert!(folder.join("barrel.avtl").exists());
        assert_eq!(
            std::fs::read_to_string(game.join("models/barrel.glb")).unwrap(),
            "theirs"
        );

        // A kit: each selected piece its own file, into the game folder.
        let kit = first.kit_request().expect("the cube is selected");
        assert_eq!(kit.folder.as_deref(), Some(game.join("models").as_path()));
        let outcome = kit_work(first.document(), &kit, &game.join("models")).unwrap();
        assert_eq!(outcome.len(), 1);
        assert!(game.join("models/Cube.glb").exists());

        // Nothing to export: nothing written.
        let mut empty = workbench();
        export_to(&mut empty, &request, folder.join("empty.obj"));
        assert!(!folder.join("empty.obj").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
