//! What a crash left behind goes back into tabs of its own (the
//! December 2026 review): nothing restored replaces anything, every
//! restored tab is backed up again at once, and no leftover is deleted
//! before its work is safe.

use super::*;
use crate::emergency::HOOK_WAIT;
use fileio::autosave;

fn temporary(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("app-tabs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// A document holding `cubes` cubes, to tell projects apart.
fn cubes(cubes: usize) -> scene::Document {
    let mut doc = scene::Document::new();
    for _ in 0..cubes {
        doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(
            scene::PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
    }
    doc
}

/// What a tab with `count` cubes leaves in `root` when the app crashes.
fn crashed_tab(root: &Path, count: usize, project: Option<&Path>) {
    let session = autosave::Session::start(root).unwrap();
    session.set_project(project).unwrap();
    let bytes = fileio::project::to_bytes(&cubes(count)).unwrap();
    session.write(&bytes, 5).unwrap();
    // The newest is asked about first.
    std::thread::sleep(Duration::from_millis(20));
}

/// The app started with backups in `root`: its tabs and their parts.
fn started(root: &Path) -> (SceneTabs, AllTabParts) {
    let mut workbench = Workbench::new(crate::app_info(), None);
    let leftovers = Leftovers::find(Some(root), &mut workbench);
    let backups = Backups::start_session(Some(root), &mut workbench);
    let emergency = Emergency::new();
    let first = emergency.child();
    first.set_folder(backups.folder().map(Path::to_path_buf));
    let tabs = SceneTabs::new(workbench);
    let parts = TabParts {
        renderer: renderer_for(None),
        backups,
        snapshots: Snapshots::new(first),
    };
    let parts = AllTabParts::new(
        (tabs.active_id(), parts),
        None,
        emergency,
        (Some(root.to_path_buf()), leftovers),
    );
    (tabs, parts)
}

/// Presses Restore for the leftover `n` of `left`, newest copy.
fn restore(tabs: &mut SceneTabs, parts: &mut AllTabParts, left: &autosave::Leftover) {
    let from = tabs.active_id();
    parts.restore(
        tabs,
        from,
        &left.folder,
        &left.copies[0].path,
        left.project.clone(),
    );
}

fn count(workbench: &Workbench) -> usize {
    workbench.document().scene().children(None).len()
}

/// How many cubes each open tab holds.
fn counts(tabs: &SceneTabs) -> Vec<usize> {
    let ids = tabs.ids();
    ids.iter().map(|&id| count(tabs.get(id).unwrap())).collect()
}

#[test]
fn every_tab_a_crash_closed_comes_back_in_a_tab_of_its_own() {
    let _one = crate::one_at_a_time();
    let root = temporary("both");
    crashed_tab(&root, 1, None);
    crashed_tab(&root, 3, Some(Path::new("/work/crate.avtl")));
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    assert!(tabs.active().is_asking_to_recover());
    // The first goes into the empty tab, the second beside it.
    restore(&mut tabs, &mut parts, &left[0]);
    assert_eq!(counts(&tabs), [3]);
    assert_eq!(
        tabs.active().project_path(),
        Some(Path::new("/work/crate.avtl"))
    );
    restore(&mut tabs, &mut parts, &left[1]);
    assert_eq!(counts(&tabs), [3, 1], "both are open");
    assert!(tabs.ids().iter().all(|&id| {
        let tab = tabs.get(id).unwrap();
        tab.has_unsaved_changes()
    }));
    assert!(!left[0].folder.exists() && !left[1].folder.exists());
    // Both are backed up again, each in its own tab's session: a second
    // crash straight away offers both.
    drop(parts);
    drop(tabs);
    let again = autosave::leftovers(&root);
    assert_eq!(again.len(), 2);
    let projects: Vec<_> = again.iter().map(|l| l.project.is_some()).collect();
    assert_eq!(projects.iter().filter(|p| **p).count(), 1);
    for leftover in &again {
        let saved = fileio::project::open(&leftover.copies[0].path).unwrap();
        let expected = if leftover.project.is_some() { 3 } else { 1 };
        assert_eq!(saved.scene().children(None).len(), expected);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn work_open_in_the_tab_is_not_replaced_and_its_saved_project_is() {
    let _one = crate::one_at_a_time();
    let root = temporary("open");
    crashed_tab(&root, 2, Some(Path::new("/work/crate.avtl")));
    let left = autosave::leftovers(&root);
    // Started by opening another project: the work goes beside it.
    let (mut tabs, mut parts) = started(&root);
    tabs.active_mut()
        .opened(cubes(5), PathBuf::from("/work/other.avtl"));
    restore(&mut tabs, &mut parts, &left[0]);
    assert_eq!(counts(&tabs), [5, 2]);
    parts.end();
    // Started by opening the same project: the work takes its place.
    crashed_tab(&root, 2, Some(Path::new("/work/crate.avtl")));
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    tabs.active_mut()
        .opened(cubes(1), PathBuf::from("/work/crate.avtl"));
    restore(&mut tabs, &mut parts, &left[0]);
    assert_eq!(counts(&tabs), [2]);
    parts.end();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn two_versions_of_one_project_cannot_save_over_each_other() {
    let _one = crate::one_at_a_time();
    let root = temporary("versions");
    let project = Path::new("/work/crate.avtl");
    crashed_tab(&root, 1, Some(project));
    crashed_tab(&root, 2, Some(project));
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    restore(&mut tabs, &mut parts, &left[0]);
    restore(&mut tabs, &mut parts, &left[1]);
    assert_eq!(counts(&tabs), [2, 1]);
    let paths: Vec<_> = tabs
        .ids()
        .iter()
        .map(|&id| tabs.get(id).unwrap().project_path().is_some())
        .collect();
    assert_eq!(paths, [true, false], "the second asks where to save");
    let note = tabs.active().note().unwrap_or_default();
    assert!(note.contains("crate.avtl is open in another tab"), "{note}");
    parts.end();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn work_not_yet_offered_survives_a_normal_close() {
    let _one = crate::one_at_a_time();
    let root = temporary("not-offered");
    crashed_tab(&root, 1, None);
    crashed_tab(&root, 3, None);
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    restore(&mut tabs, &mut parts, &left[0]);
    // The second question is still open when the app is closed.
    parts.end();
    let still = autosave::leftovers(&root);
    assert_eq!(still.len(), 1);
    assert_eq!(still[0].folder, left[1].folder);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn work_that_cannot_be_backed_up_again_keeps_its_old_copy() {
    let _one = crate::one_at_a_time();
    let root = temporary("no-session");
    crashed_tab(&root, 2, None);
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    // This run's backup folder is gone (a full or missing disk).
    let own = parts.get_mut(tabs.active_id()).unwrap();
    std::fs::remove_dir_all(own.backups.folder().unwrap()).unwrap();
    restore(&mut tabs, &mut parts, &left[0]);
    assert_eq!(counts(&tabs), [2], "the work is back all the same");
    assert!(left[0].copies[0].path.exists(), "and its copy is kept");
    let note = tabs.active().note().unwrap_or_default();
    assert!(note.contains("the old backup copy is kept"), "{note}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_damaged_copy_is_reported_and_kept() {
    let _one = crate::one_at_a_time();
    let root = temporary("damaged");
    let session = autosave::Session::start(&root).unwrap();
    session.write(b"not a project", 5).unwrap();
    drop(session);
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    restore(&mut tabs, &mut parts, &left[0]);
    assert_eq!(tabs.len(), 1);
    let note = tabs.active().note().unwrap_or_default();
    assert!(note.starts_with("Couldn't restore"), "{note}");
    assert!(left[0].copies[0].path.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn open_as_saved_deletes_the_copies_only_once_the_project_has_opened() {
    let _one = crate::one_at_a_time();
    let root = temporary("as-saved");
    std::fs::create_dir_all(&root).unwrap();
    let project = root.join("crate.avtl");
    crashed_tab(&root, 2, Some(&project));
    let left = autosave::leftovers(&root);
    let (mut tabs, mut parts) = started(&root);
    // The question was answered: the workbench has let go of it.
    let from = tabs.active_id();
    // The project isn't there (a USB drive pulled out): nothing is lost.
    parts.open_as_saved(&mut tabs, from, &left[0].folder, project.clone());
    assert!(left[0].copies[0].path.exists(), "the backup is kept");
    let note = tabs.active().note().unwrap_or_default();
    assert!(note.starts_with("Couldn't open crate.avtl"), "{note}");
    assert!(note.contains("backup copies are kept"), "{note}");
    assert!(tabs.active().is_asking_to_recover(), "it is asked again");
    // There again: it opens, and the copies go.
    fileio::project::save(&project, &cubes(1)).unwrap();
    parts.open_as_saved(&mut tabs, from, &left[0].folder, project.clone());
    assert_eq!(counts(&tabs), [1]);
    assert!(!left[0].folder.exists());
    parts.end();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_emergency_copy_is_restored_and_named_as_one() {
    let _one = crate::one_at_a_time();
    let root = temporary("emergency");
    // First run: a crash, with an emergency copy of the cube.
    let mut bench = Workbench::new(crate::app_info(), None);
    let first = Backups::start_session(Some(&root), &mut bench);
    let emergency = Emergency::new();
    emergency.set_folder(first.folder().map(Path::to_path_buf));
    emergency.keep(Some(cubes(1)));
    emergency.write_now(HOOK_WAIT).expect("written");
    drop(first);
    let left = autosave::leftovers(&root);
    assert!(left[0].copies[0].emergency);
    let (mut tabs, mut parts) = started(&root);
    restore(&mut tabs, &mut parts, &left[0]);
    assert_eq!(counts(&tabs), [1]);
    let note = tabs.active().note().unwrap_or_default();
    assert!(note.contains("emergency copy"), "{note}");
    parts.end();
    let _ = std::fs::remove_dir_all(&root);
}
