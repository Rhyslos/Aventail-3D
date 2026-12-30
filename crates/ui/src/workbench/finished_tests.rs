//! That long work has ended is said until it is seen, whatever else is said
//! meanwhile, and once in the taskbar (F-551).

use super::super::FileWork;
use super::super::tests::{State, fresh};
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, State>;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn in_front(harness: &mut H, front: bool) {
    harness.input_mut().focused = front;
    harness.step();
}

/// Whether the window's button in the taskbar was lit in the last frame.
fn lit(harness: &H) -> bool {
    let out = &harness.output().viewport_output;
    out.values()
        .flat_map(|v| &v.commands)
        .any(|c| *c == ViewportCommand::RequestUserAttention(UserAttentionType::Informational))
}

/// An export that took long, ended while another window was in front.
fn exported_unseen(harness: &mut H) -> usize {
    bench(harness).all_work_is_long();
    bench(harness).file_work_started(FileWork::Exporting("chair.glb".into()));
    in_front(harness, false);
    bench(harness).file_work_done();
    bench(harness).set_note("Exported chair.glb.".into());
    let mut times = 0;
    for _ in 0..6 {
        harness.step();
        times += usize::from(lit(harness));
    }
    times
}

#[test]
fn the_word_outlives_other_notes_until_it_is_seen() {
    let mut harness = fresh();
    assert_eq!(exported_unseen(&mut harness), 1, "lit once, not blinking");
    bench(&mut harness).set_note("Something else.".into());
    harness.run_steps(40);
    assert!(harness.query_by_label("Exported chair.glb.").is_some());
    assert!(harness.query_by_label("Something else.").is_none());
    // Looked at for a few seconds, it gives way.
    in_front(&mut harness, true);
    harness.run_steps(4);
    assert!(harness.query_by_label("Exported chair.glb.").is_some());
    harness.run_steps(16);
    assert!(harness.query_by_label("Exported chair.glb.").is_none());
    assert!(harness.query_by_label("Something else.").is_some());
}

#[test]
fn with_nothing_else_to_say_it_stays() {
    let mut harness = fresh();
    exported_unseen(&mut harness);
    in_front(&mut harness, true);
    harness.run_steps(60);
    assert!(harness.query_by_label("Exported chair.glb.").is_some());
}

#[test]
fn a_mistake_is_never_kept_waiting() {
    let mut harness = fresh();
    exported_unseen(&mut harness);
    bench(&mut harness).export_failed("no folder");
    harness.run_steps(2);
    assert!(harness.query_by_label_contains("Couldn't export").is_some());
}

#[test]
fn work_nobody_waited_for_is_an_ordinary_note() {
    let mut harness = fresh();
    in_front(&mut harness, false);
    bench(&mut harness).file_work_started(FileWork::Exporting("chair.glb".into()));
    harness.step();
    bench(&mut harness).file_work_done();
    bench(&mut harness).set_note("Exported chair.glb.".into());
    for _ in 0..4 {
        harness.step();
        assert!(!lit(&harness));
    }
    bench(&mut harness).set_note("Something else.".into());
    harness.run_steps(2);
    assert!(harness.query_by_label("Something else.").is_some());
}

#[test]
fn work_that_says_nothing_itself_is_said_to_be_done() {
    let mut harness = fresh();
    bench(&mut harness).all_work_is_long();
    bench(&mut harness).file_work_started(FileWork::Exporting("chair.glb".into()));
    harness.step();
    bench(&mut harness).file_work_done();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Exporting chair.glb: done.")
            .is_some()
    );
}
