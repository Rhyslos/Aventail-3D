//! Tests of opening and importing while the window goes on: what a file
//! read late does to a tab that was changed, closed, or left meanwhile.

use super::*;
use std::sync::mpsc::{Sender, channel};
use ui::Workbench;

fn workbench() -> Workbench {
    Workbench::new(crate::app_info(), None)
}

fn cubes(count: usize) -> scene::Document {
    let mut document = scene::Document::new();
    for _ in 0..count {
        add_cube(&mut document);
    }
    document
}

fn add_cube(document: &mut scene::Document) {
    let kind = scene::PrimitiveKind::Cube.standard();
    let create = scene::Command::Create(scene::ObjectKind::Primitive(kind));
    document.execute(create).unwrap();
}

/// A folder of its own holding `crate.avtl` (two cubes), `flag.obj` (a
/// triangle) and `dot.png`.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("app-reading-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        fileio::project::save(&folder.join("crate.avtl"), &cubes(2)).unwrap();
        std::fs::write(
            folder.join("flag.obj"),
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
        )
        .unwrap();
        Self(folder)
    }

    fn project(&self, new_tab: bool) -> Reading {
        let path = self.0.join("crate.avtl");
        Reading::Project { path, new_tab }
    }

    fn shapes(&self) -> Reading {
        Reading::Shapes(self.0.join("flag.obj"))
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Starts reading `what` for the tab in use, held until the sender given
/// back is used or dropped.
fn held(readings: &mut Readings, tabs: &mut SceneTabs, what: Reading) -> Sender<()> {
    let (go, wait) = channel::<()>();
    let tab = tabs.active_id();
    readings.begin(tabs, tab, what, move |what, size| {
        let _ = wait.recv();
        read(what, size)
    });
    readings.update(tabs);
    assert!(readings.busy());
    go
}

fn shapes(tabs: &SceneTabs, tab: TabId) -> usize {
    let scene = tabs.get(tab).unwrap().document().scene();
    scene.children(None).len()
}

#[test]
fn a_small_file_is_in_at_once_or_soon_after() {
    let files = Files::new("soon");
    let mut tabs = SceneTabs::new(workbench());
    let mut readings = Readings::default();
    let tab = tabs.active_id();
    readings.start(&mut tabs, tab, files.project(false));
    readings.wait(&mut tabs);
    readings.start(&mut tabs, tab, files.shapes());
    readings.wait(&mut tabs);
    assert_eq!(shapes(&tabs, tab), 3);
    let w = tabs.active();
    assert_eq!(w.file_work(), None);
    assert_eq!(w.project_path(), Some(files.0.join("crate.avtl").as_path()));
    assert_eq!(w.document().undo_steps(), 1, "the import is one step");
}

#[test]
fn shapes_read_late_join_the_changes_made_meanwhile() {
    let files = Files::new("import");
    let mut tabs = SceneTabs::new(workbench());
    let mut readings = Readings::default();
    let tab = tabs.active_id();
    let go = held(&mut readings, &mut tabs, files.shapes());
    let importing = FileWork::Importing(files.0.join("flag.obj"));
    assert_eq!(tabs.active().file_work(), Some(&importing));
    // A second file for the same tab waits, and says so.
    readings.start(&mut tabs, tab, files.project(false));
    assert!(tabs.active().note().unwrap().contains("Try again"));
    // Another tab in use, and changes of its own there.
    let other = tabs.add_tab();
    readings.start(&mut tabs, other, files.shapes());
    drop(go);
    readings.wait(&mut tabs);
    assert_eq!((shapes(&tabs, tab), shapes(&tabs, other)), (1, 1));
    assert_eq!(tabs.active_id(), other, "nobody is taken elsewhere");
}

#[test]
fn a_project_read_late_never_replaces_changes_made_meanwhile() {
    let files = Files::new("changed");
    let mut tabs = SceneTabs::new(workbench());
    let mut readings = Readings::default();
    let tab = tabs.active_id();
    let go = held(&mut readings, &mut tabs, files.project(false));
    // The person goes on, and a triangle comes in.
    let import = read_shapes(&files.0.join("flag.obj")).unwrap();
    let path = files.0.join("flag.obj");
    tabs.active_mut().imported(&path, import);
    drop(go);
    readings.wait(&mut tabs);
    assert_eq!(shapes(&tabs, tab), 1, "kept");
    assert_ne!(tabs.active_id(), tab, "opened beside it");
    assert_eq!(shapes(&tabs, tabs.active_id()), 2);
}

#[test]
fn stopping_leaves_everything_as_it_was() {
    let files = Files::new("stop");
    for what in [files.project(false), files.project(true), files.shapes()] {
        let mut tabs = SceneTabs::new(workbench());
        let mut readings = Readings::default();
        let tab = tabs.active_id();
        let go = held(&mut readings, &mut tabs, what);
        tabs.active_mut().stop_reading();
        drop(go);
        readings.update(&mut tabs);
        assert!(!readings.busy());
        assert_eq!((tabs.len(), shapes(&tabs, tab)), (1, 0));
        let w = tabs.active();
        assert_eq!((w.file_work(), w.project_path()), (None, None));
        assert!(w.note().unwrap().ends_with("Stopped."));
        // And it can be asked for again.
        readings.start(&mut tabs, tab, files.shapes());
        readings.wait(&mut tabs);
        assert_eq!(shapes(&tabs, tab), 1);
    }
}

#[test]
fn a_tab_closed_while_its_file_is_read_takes_it_along() {
    let files = Files::new("closed");
    let mut tabs = SceneTabs::new(workbench());
    let mut readings = Readings::default();
    let first = tabs.active_id();
    let reading = tabs.add_tab();
    let go = held(&mut readings, &mut tabs, files.project(false));
    // Nothing would be lost: it closes without waiting.
    tabs.close_tab(reading);
    assert!(tabs.get(reading).is_none());
    drop(go);
    readings.update(&mut tabs);
    assert!(!readings.busy());
    assert_eq!((tabs.len(), shapes(&tabs, first)), (1, 0));
    // Nor does the window wait.
    let _go = held(&mut readings, &mut tabs, files.shapes());
    assert!(tabs.request_close());
}

#[test]
fn a_project_opened_in_another_tab_meanwhile_is_gone_to() {
    let files = Files::new("twice");
    let mut tabs = SceneTabs::new(workbench());
    let mut readings = Readings::default();
    let go = held(&mut readings, &mut tabs, files.project(true));
    let other = tabs.add_tab();
    readings.start(&mut tabs, other, files.project(false));
    drop(go);
    readings.wait(&mut tabs);
    let path = files.0.join("crate.avtl");
    let with = |t: &&TabId| tabs.get(**t).unwrap().project_path() == Some(path.as_path());
    let all = tabs.ids();
    assert_eq!(all.iter().filter(with).count(), 1);
}

#[test]
fn a_fault_or_a_missing_file_is_said_and_changes_nothing() {
    let files = Files::new("fault");
    let mut tabs = SceneTabs::new(workbench());
    let mut readings = Readings::default();
    let tab = tabs.active_id();
    for what in [files.project(false), files.shapes()] {
        readings.begin(&mut tabs, tab, what, |_, _| panic!("a fault in reading"));
        readings.wait(&mut tabs);
        assert_eq!(tabs.active().file_work(), None);
        assert_eq!(shapes(&tabs, tab), 0);
        assert!(!tabs.active().note().unwrap().ends_with('…'));
    }
    let missing = Reading::Project {
        path: files.0.join("missing.avtl"),
        new_tab: true,
    };
    readings.start(&mut tabs, tab, missing);
    readings.wait(&mut tabs);
    assert_eq!((tabs.len(), tabs.active().file_work()), (1, None));
}
