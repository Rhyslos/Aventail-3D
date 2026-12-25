//! Tests for the emergency copy: writing it, recovery finding it, and a
//! held or broken lock never holding the hook up.

use super::*;
use fileio::autosave::Session;

/// A fresh, empty folder for one test.
fn root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("app-emergency-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// A document with a cube in it.
fn cube() -> Document {
    let mut doc = Document::new();
    doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(
        scene::PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    doc
}

#[test]
fn a_crash_writes_the_snapshot_and_the_next_start_finds_it() {
    let _one = crate::one_at_a_time();
    let root = root("write");
    let session = Session::start(&root).unwrap();
    session.write(b"older backup", 5).unwrap();
    let emergency = Emergency::new();
    emergency.set_folder(Some(session.folder().to_path_buf()));
    emergency.keep(Some(cube()));
    // What the panic hook does, without a real panic.
    let copy = emergency.write_now(HOOK_WAIT).expect("written");
    assert!(copy.starts_with(session.folder()));
    // The app goes: its lock is let go, its folder stays.
    drop(session);
    let found = autosave::leftovers(&root);
    assert_eq!(found.len(), 1);
    let newest = &found[0].copies[0];
    assert_eq!(newest.path, copy);
    assert!(newest.emergency);
    assert_eq!(found[0].copies.len(), 2, "the older backup is kept");
    let reopened = fileio::project::open(&copy).unwrap();
    assert_eq!(
        reopened.scene().children(None).len(),
        1,
        "the cube is in it"
    );
    // The hook may run again later (another panic): it writes again.
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_crash_writes_every_tabs_copy_into_its_own_folder() {
    // Decision 0266: each tab has its own backup session and emergency
    // copy; the hook writes them all.
    let _one = crate::one_at_a_time();
    let root = root("tabs");
    let first = Session::start(&root).unwrap();
    let second = Session::start(&root).unwrap();
    let hook = Emergency::new();
    let tab_one = hook.child();
    let tab_two = hook.child();
    tab_one.set_folder(Some(first.folder().to_path_buf()));
    tab_two.set_folder(Some(second.folder().to_path_buf()));
    tab_one.keep(Some(cube()));
    tab_two.keep(Some(cube()));
    // A third tab, saved: nothing to write for it.
    let saved = hook.child();
    saved.set_folder(Some(first.folder().to_path_buf()));
    let written = hook.write_all_now(HOOK_WAIT);
    assert_eq!(written.len(), 2);
    assert!(written.iter().any(|p| p.starts_with(first.folder())));
    assert!(written.iter().any(|p| p.starts_with(second.folder())));
    // A closed tab is let go: the hook no longer knows it.
    drop(tab_two);
    // Its writing thread may hold on to it a moment after sending what it
    // wrote (seen on Windows CI), so give it a little while to finish.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while hook.children().len() > 2 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(hook.children().len(), 2);
    // A normal close forgets every tab's copy.
    hook.forget();
    assert!(hook.write_all_now(HOOK_WAIT).is_empty());
    drop(first);
    drop(second);
    let found = autosave::leftovers(&root);
    assert_eq!(found.len(), 2, "both tabs' copies are offered back");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn nothing_unsaved_or_nowhere_to_put_it_writes_nothing() {
    let _one = crate::one_at_a_time();
    let root = root("nothing");
    let session = Session::start(&root).unwrap();
    let emergency = Emergency::new();
    // No folder yet (the app is starting): nothing.
    emergency.keep(Some(cube()));
    assert_eq!(emergency.write_now(HOOK_WAIT), None);
    // A folder, but nothing unsaved: nothing.
    emergency.set_folder(Some(session.folder().to_path_buf()));
    emergency.keep(None);
    assert_eq!(emergency.write_now(HOOK_WAIT), None);
    // After a normal close: nothing.
    emergency.keep(Some(cube()));
    emergency.forget();
    assert_eq!(emergency.write_now(HOOK_WAIT), None);
    // A folder that has gone: nothing, and no crash.
    emergency.set_folder(Some(root.join("gone")));
    emergency.keep(Some(cube()));
    assert_eq!(emergency.write_now(HOOK_WAIT), None);
    session.end().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_held_lock_does_not_hold_the_hook_up() {
    let _one = crate::one_at_a_time();
    let root = root("held");
    let session = Session::start(&root).unwrap();
    let emergency = Emergency::new();
    emergency.set_folder(Some(session.folder().to_path_buf()));
    emergency.keep(Some(cube()));
    let held = emergency.shared.slot.lock().unwrap();
    let start = Instant::now();
    assert_eq!(emergency.write_now(HOOK_WAIT), None);
    assert!(start.elapsed() < Duration::from_secs(2), "gave up quickly");
    drop(held);
    // Once let go, it works, and the failed try left nothing stuck.
    assert!(emergency.write_now(HOOK_WAIT).is_some());
    session.end().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_broken_lock_still_gives_up_its_snapshot() {
    let _one = crate::one_at_a_time();
    let root = root("poisoned");
    let session = Session::start(&root).unwrap();
    let emergency = Emergency::new();
    emergency.set_folder(Some(session.folder().to_path_buf()));
    emergency.keep(Some(cube()));
    // A thread panics while holding the lock, which breaks ("poisons") it.
    let breaker = emergency.clone();
    let _ = std::thread::spawn(move || {
        let _held = breaker.shared.slot.lock().unwrap();
        panic!("broken on purpose");
    })
    .join();
    assert!(emergency.shared.slot.is_poisoned());
    assert!(emergency.write_now(HOOK_WAIT).is_some());
    // Keeping and forgetting work on a broken lock too.
    emergency.keep(None);
    emergency.forget();
    session.end().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn one_copy_at_a_time() {
    let _one = crate::one_at_a_time();
    let root = root("once");
    let session = Session::start(&root).unwrap();
    let emergency = Emergency::new();
    emergency.set_folder(Some(session.folder().to_path_buf()));
    emergency.keep(Some(cube()));
    // A copy being written (a panic in the writing itself runs the hook
    // again): the second doesn't start another.
    emergency.shared.writing.store(true, Ordering::SeqCst);
    assert_eq!(emergency.write_now(HOOK_WAIT), None);
    emergency.shared.writing.store(false, Ordering::SeqCst);
    assert!(emergency.write_now(HOOK_WAIT).is_some());
    assert!(!emergency.shared.writing.load(Ordering::SeqCst), "done");
    // The hook itself (without a panic) writes and says so.
    emergency.on_panic();
    session.end().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn snapshots_follow_changes_at_most_twice_a_second_and_clear_on_save() {
    let _one = crate::one_at_a_time();
    let emergency = Emergency::new();
    let mut snapshots = Snapshots::new(emergency.clone());
    let kept = || lock(&emergency.shared.slot).document.clone();
    let start = Instant::now();
    let mut doc = cube();
    // Unsaved work: kept at once.
    assert_eq!(snapshots.update(&doc, true, start), None);
    let first = kept().expect("kept");
    assert_eq!(first.revision(), 0, "a fresh copy, without the history");
    assert_eq!(first.scene().children(None).len(), 1);
    // Nothing changed: the same snapshot.
    assert_eq!(snapshots.update(&doc, true, start), None);
    assert!(Arc::ptr_eq(&first, &kept().unwrap()));
    // A change soon after: due a little later, and the app is told when.
    doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(
        scene::PrimitiveKind::Sphere.standard(),
    )))
    .unwrap();
    let soon = start + Duration::from_millis(100);
    assert_eq!(
        snapshots.update(&doc, true, soon),
        Some(SNAPSHOT_EVERY - Duration::from_millis(100))
    );
    assert_eq!(kept().unwrap().scene().children(None).len(), 1);
    // When it is due: taken.
    assert_eq!(snapshots.update(&doc, true, start + SNAPSHOT_EVERY), None);
    assert_eq!(kept().unwrap().scene().children(None).len(), 2);
    // Saved: nothing to rescue.
    assert_eq!(snapshots.update(&doc, false, start + SNAPSHOT_EVERY), None);
    assert!(kept().is_none());
    // The clock going backwards doesn't upset it.
    let _ = doc.undo();
    assert!(snapshots.update(&doc, true, start).is_some());
    assert!(
        snapshots.emergency().write_now(HOOK_WAIT).is_none(),
        "no folder"
    );
}

/// The child half of [`a_real_panic_saves_the_copy`]: installs the hook,
/// keeps a snapshot and panics. Does nothing unless run by that test.
#[test]
#[ignore = "run as a separate process by a_real_panic_saves_the_copy"]
fn panicking_child() {
    let _one = crate::one_at_a_time();
    let Some(folder) = std::env::var_os("EMERGENCY_CHILD_FOLDER") else {
        return;
    };
    let emergency = Emergency::new();
    emergency.install();
    emergency.set_folder(Some(PathBuf::from(folder)));
    emergency.keep(Some(cube()));
    panic!("a crash, on purpose");
}

#[test]
fn a_real_panic_saves_the_copy() {
    let _one = crate::one_at_a_time();
    // A panic hook is for the whole program, so the real one is tried in
    // a separate process: this test program again, running only the child.
    let root = root("real");
    let session = Session::start(&root).unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "emergency::tests::panicking_child",
            "--ignored",
            "--nocapture",
        ])
        .env("EMERGENCY_CHILD_FOLDER", session.folder())
        .output()
        .unwrap();
    assert!(!output.status.success(), "the child panicked");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("a crash, on purpose"),
        "the usual message: {said}"
    );
    assert!(said.contains("emergency copy"), "where it went: {said}");
    drop(session);
    let found = autosave::leftovers(&root);
    assert_eq!(found.len(), 1);
    assert!(found[0].copies[0].emergency);
    let reopened = fileio::project::open(&found[0].copies[0].path).unwrap();
    assert_eq!(reopened.scene().children(None).len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_fault_again_and_again_leaves_a_few_copies_and_never_two_of_the_same() {
    // S15: a background job that crashed was started again every frame,
    // each time writing another copy.
    let _one = crate::one_at_a_time();
    let root = root("bounded");
    let session = Session::start(&root).unwrap();
    let backup = session.write(b"a backup made before", 5).unwrap();
    let emergency = Emergency::new();
    emergency.set_folder(Some(session.folder().to_path_buf()));
    emergency.keep(Some(cube()));
    let first = emergency.write_now(HOOK_WAIT).expect("written");
    for _ in 0..20 {
        // The work hasn't changed: the copy there is stands.
        assert_eq!(emergency.write_now(HOOK_WAIT).as_ref(), Some(&first));
    }
    let copies = || {
        std::fs::read_dir(session.folder())
            .unwrap()
            .filter(|e| {
                let name = e.as_ref().unwrap().file_name();
                name.to_string_lossy().ends_with(".avtl")
            })
            .count()
    };
    assert_eq!(copies(), 2);
    let mut last = first.clone();
    for _ in 0..10 {
        emergency.keep(Some(cube()));
        last = emergency.write_now(HOOK_WAIT).expect("written");
    }
    assert_eq!(copies(), 1 + COPIES);
    assert!(!first.exists() && last.exists());
    assert!(backup.exists(), "a backup is never taken for one of them");
    drop(session);
    let found = autosave::leftovers(&root);
    assert_eq!(found[0].copies[0].path, last);
    assert!(found[0].copies[0].emergency);
    let _ = std::fs::remove_dir_all(&root);
}

/// The painted cube, and its paint's top left texel.
fn painted(shade: u8) -> Document {
    let mut doc = cube();
    let mut set = paint::TextureSet::new(64).unwrap();
    let mut image = paint::Image::new(64).unwrap();
    image.set_pixel(0, 0, [shade, 0, 0, 255]);
    set.layers.push(paint::Layer::paint("Paint", image));
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    doc
}

/// Changes the cube's shape, its paint not moved with it.
fn change_shape(doc: &mut Document) {
    let id = doc.scene().children(None)[0];
    let params = mesh::CubeParams {
        segments: [3, 3, 3],
        ..Default::default()
    };
    doc.execute(scene::Command::SetPrimitive {
        ids: vec![id],
        primitive: scene::Primitive::Cube(params),
    })
    .unwrap();
}

/// What a crash now leaves behind, opened again.
fn after_a_crash(snapshots: &Snapshots) -> Document {
    let path = snapshots.emergency().write_now(HOOK_WAIT).expect("a copy");
    fileio::project::open(&path).expect("it opens")
}

fn polygons(doc: &Document) -> usize {
    let id = doc.scene().children(None)[0];
    doc.scene().evaluated(id).unwrap().mesh.face_count()
}

#[test]
fn a_crash_while_paint_is_moved_leaves_the_last_whole_state() {
    let _one = crate::one_at_a_time();
    let root = root("half-way");
    let session = Session::start(&root).unwrap();
    // The work before the change saved, and not.
    for unsaved in [false, true] {
        let mut snapshots = Snapshots::new(Emergency::new());
        snapshots
            .emergency()
            .set_folder(Some(session.folder().to_path_buf()));
        let start = Instant::now();
        let mut doc = painted(200);
        assert_eq!(snapshots.update(&doc, unsaved, start), None);
        change_shape(&mut doc);
        assert_eq!(snapshots.half_way(), SNAPSHOT_EVERY);
        snapshots.half_way();
        let left = after_a_crash(&snapshots);
        assert_eq!(polygons(&left), 6, "the shape its paint belongs to");
        let set = left.scene().paint().set("Default").unwrap();
        let texel = set.layers[0].image().unwrap().pixel(0, 0);
        assert_eq!(texel, [200, 0, 0, 255]);
        // The paint in: the change is rescued from now on.
        assert_eq!(snapshots.update(&doc, true, start + SNAPSHOT_EVERY), None);
        assert_eq!(polygons(&after_a_crash(&snapshots)), 54);
    }
    drop(session);
    let _ = std::fs::remove_dir_all(&root);
}
