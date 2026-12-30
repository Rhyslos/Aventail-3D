//! Long work (decision 0330) in tabs: it goes on in a tab left for
//! another and lands there, and ends with its tab; quitting doesn't wait
//! for a command, and a save waits for paint.

use super::strip::{NEW_TAB, close_label};
use super::tests::{H, add_cube, harness, new_tab, objects, quits, tab};
use super::*;
use crate::WorkbenchAction;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// A tab with a cube being unwrapped, its work waiting at the gate.
fn unwrapping() -> (H, TabId, Arc<AtomicBool>) {
    let mut harness = harness();
    add_cube(&mut harness);
    let id = harness.state().tabs.active_id();
    let gate = harness.state_mut().tabs.active_mut().gate_long_work();
    let bench = harness.state_mut().tabs.active_mut();
    bench.run_uv_tool(crate::workbench::UvTool::Unwrap);
    harness.run_steps(2);
    assert!(harness.state().tabs.active().working_long());
    (harness, id, gate)
}

fn edits(harness: &H, tab: TabId) -> usize {
    let scene = harness.state().tabs.get(tab).unwrap().document().scene();
    let id = scene.children(None)[0];
    scene.object(id).unwrap().stack.operation_count()
}

fn until(harness: &mut H, done: impl Fn(&H) -> bool) {
    let start = Instant::now();
    while !done(harness) {
        assert!(start.elapsed().as_secs() < 120, "never");
        std::thread::sleep(Duration::from_millis(2));
        harness.run_steps(1);
    }
}

#[test]
fn work_in_a_tab_left_for_another_lands_there() {
    let (mut harness, first, gate) = unwrapping();
    harness.get_by_label(NEW_TAB).click();
    harness.run_steps(3);
    let second = harness.state().tabs.active_id();
    assert_ne!(first, second);
    assert_eq!(objects(&harness), 0);
    gate.store(true, Relaxed);
    until(&mut harness, |h| edits(h, first) == 1);
    assert_eq!(objects(&harness), 0, "and only there");
    assert_eq!(harness.state().tabs.active_id(), second);
    tab(&harness, "Untitled").click();
    harness.run_steps(3);
    assert_eq!(harness.state().tabs.active_id(), first);
    assert_eq!(edits(&harness, first), 1);
}

#[test]
fn closing_its_tab_ends_the_work() {
    let (mut harness, first, gate) = unwrapping();
    harness.get_by_label(NEW_TAB).click();
    harness.run_steps(3);
    harness.get_by_label(&close_label("Untitled")).click();
    harness.run_steps(3);
    harness.get_by_label("Don't save").click();
    harness.run_steps(3);
    assert!(harness.state().tabs.get(first).is_none());
    // The work's own hold on the gate goes with its thread.
    let start = Instant::now();
    while Arc::strong_count(&gate) > 1 {
        assert!(start.elapsed().as_secs() < 60, "it never stopped");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn quitting_doesnt_wait_for_a_command() {
    let (mut harness, first, _gate) = unwrapping();
    let bench = harness.state_mut().tabs.get_mut(first).unwrap();
    bench.saved("/work/crate.avtl".into());
    assert!(harness.state_mut().tabs.request_close(), "nothing to lose");
    // With changes it asks, as ever, and work under way changes nothing.
    let (mut harness, _, _gate) = unwrapping();
    assert!(!harness.state_mut().tabs.request_close());
    harness.run_steps(2);
    harness.get_by_label("Don't save").click();
    harness.run_steps(3);
    assert_eq!(quits(&harness), 1);
}

#[test]
fn a_save_before_closing_waits_for_the_paint() {
    let mut harness = harness();
    add_cube(&mut harness);
    new_tab(&mut harness);
    tab(&harness, "Untitled").click();
    harness.run();
    let first = harness.state().tabs.active_id();
    // The cube painted, then its texture made another size.
    let bench = harness.state_mut().tabs.active_mut();
    let mut set = paint::TextureSet::new(2048).unwrap();
    set.layers.push(paint::Layer::fill("Fill", [9, 9, 9, 255]));
    let put = scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    };
    bench.document_mut().execute(put).unwrap();
    harness.run();
    let gate = harness.state_mut().tabs.active_mut().gate_long_work();
    let bench = harness.state_mut().tabs.active_mut();
    let mut texture = bench.document().scene().texture();
    texture.size = 1024;
    let size = scene::Command::SetTexture(texture);
    bench.document_mut().execute(size).unwrap();
    harness.run_steps(2);
    assert!(harness.state().tabs.active().paint_is_behind());
    harness.get_by_label(&close_label("Untitled")).click();
    harness.run_steps(3);
    harness.get_by_label("Save").click();
    harness.run_steps(5);
    let ask = (first, WorkbenchAction::Save { path: None });
    assert!(
        harness.state().actions.contains(&ask),
        "asked where at once"
    );
    let write = WorkbenchAction::Save {
        path: Some("/work/crate.avtl".into()),
    };
    harness
        .state_mut()
        .tabs
        .active_mut()
        .go_on_with(write.clone());
    harness.run_steps(5);
    let save = (first, write);
    assert!(!harness.state().actions.contains(&save), "it waits");
    // Looking at another tab meanwhile doesn't lose it.
    tab(&harness, "Untitled 2").click();
    harness.run_steps(3);
    assert_ne!(harness.state().tabs.active_id(), first);
    gate.store(true, Relaxed);
    until(&mut harness, |h| h.state().actions.contains(&save));
    let bench = harness.state_mut().tabs.get_mut(first).unwrap();
    let set = bench.document().scene().paint().set("Default").unwrap();
    assert_eq!(set.size, 1024, "the paint is in it");
    bench.saved("/work/crate.avtl".into());
    harness.state_mut().tabs.switch_to(first);
    harness.run_steps(3);
    assert!(harness.state().tabs.get(first).is_none(), "and it closes");
}
