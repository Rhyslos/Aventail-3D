//! The bar that stays (F-702, F-706): what can't be missed stays until it is
//! over or closed, says what to do, does it, is told at once and reached by
//! keys.

use super::super::tests::{State, fresh, info, with_a_cube};
use super::*;
use crate::command_search::{MenuAction, SearchAction};
use egui::accesskit::Live;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, State>;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn full() -> SaveTrouble {
    SaveTrouble {
        trouble: Trouble::Full,
        would_not_open: false,
        why: "couldn't write /work/chair.avtl: No space left on device (os error 28)".into(),
    }
}

/// A save to `chair.avtl` that failed as the app reports it, asked for with
/// `Ctrl + S`.
fn a_save_failed(harness: &mut H) {
    harness.key_press_modifiers(Modifiers::COMMAND, Key::S);
    harness.run();
    let work = super::super::FileWork::Saving("/work/chair.avtl".into());
    bench(harness).file_work_started(work);
    bench(harness).save_failed_because(full());
    harness.run();
}

fn shown(harness: &H, words: &str) -> bool {
    harness.query_by_label_contains(words).is_some()
}

/// What a screen reader is told at once.
fn told_at_once(harness: &H) -> Vec<String> {
    harness
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Label)
        .filter(|n| n.accesskit_node().live() == Live::Assertive)
        .filter_map(|n| n.accesskit_node().value().or(n.accesskit_node().label()))
        .filter(|words| !words.is_empty())
        .collect()
}

#[test]
fn a_failed_save_stays_in_sight_until_it_is_saved() {
    let mut harness = fresh();
    a_save_failed(&mut harness);
    assert!(shown(
        &harness,
        "chair.avtl isn't saved: there is no room left on the disk."
    ));
    assert!(shown(&harness, "make room on the disk"), "and what to do");
    assert!(!shown(&harness, "os error"), "not in the system's words");
    // Whatever comes next: the note goes, the bar doesn't.
    harness.key_press(Key::Q);
    harness.run();
    bench(&mut harness).set_note("Something else.".into());
    harness.run();
    assert!(shown(&harness, "isn't saved"));
    // Its buttons do what it says.
    harness.state_mut().actions.clear();
    harness.get_by_label(TRY_AGAIN).click();
    harness.run();
    let again = WorkbenchAction::Save {
        path: Some("/work/chair.avtl".into()),
    };
    assert_eq!(harness.state().actions, [again]);
    harness.state_mut().actions.clear();
    harness.get_by_label("Save as…").click();
    harness.run();
    assert_eq!(
        harness.state().actions,
        [WorkbenchAction::Save { path: None }]
    );
    // The system's words, for who can use them.
    harness.get_by_label(DETAILS).click();
    harness.run();
    assert!(shown(&harness, "os error 28"));
    bench(&mut harness).saved("/work/chair.avtl".into());
    harness.run();
    assert!(!shown(&harness, "isn't saved"));
    assert!(!bench(&mut harness).has_news());
}

#[test]
fn it_can_be_closed_and_the_next_failure_is_said_again() {
    let mut harness = fresh();
    a_save_failed(&mut harness);
    harness.get_by_label(CLOSE_MESSAGE).click();
    harness.run();
    assert!(!shown(&harness, "isn't saved"));
    a_save_failed(&mut harness);
    assert!(shown(&harness, "isn't saved"));
    // Another project has nothing to do with it.
    let document = scene::Document::new();
    bench(&mut harness).opened(document, "/work/other.avtl".into());
    harness.run();
    assert!(!shown(&harness, "isn't saved"));
}

#[test]
fn a_reader_is_told_at_once_and_only_once() {
    let mut harness = fresh();
    a_save_failed(&mut harness);
    harness.run_steps(2);
    let told = told_at_once(&harness);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("chair.avtl isn't saved"));
    let bar = harness.get_by_label_contains("isn't saved");
    let way = bar.accesskit_node().description().unwrap();
    assert!(way.contains("Tab"), "and how to get there: {way}");
    // A second failure in the same words is news again: quiet for a frame.
    let work = super::super::FileWork::Saving("/work/chair.avtl".into());
    bench(&mut harness).file_work_started(work);
    bench(&mut harness).save_failed_because(full());
    harness.step();
    assert_eq!(told_at_once(&harness), Vec::<String>::new());
    harness.run_steps(2);
    assert_eq!(told_at_once(&harness).len(), 1);
}

#[test]
fn what_is_there_as_the_app_opens_is_told_too() {
    // (A damaged project given to the app as it starts.)
    let mut workbench = with_a_cube(super::super::Workbench::new(info(), None));
    workbench.project_damaged(Path::new("/work/a.avtl"), "its header is cut short", None);
    let mut harness = super::super::tests::harness_for(workbench);
    harness.run_steps(4);
    assert!(told_at_once(&harness)[0].contains("a.avtl is damaged"));
}

#[test]
fn tab_goes_to_its_buttons_and_round_in_it() {
    let mut harness = fresh();
    a_save_failed(&mut harness);
    // The tools' keys go on working meanwhile.
    harness.key_press(Key::W);
    harness.run();
    assert_eq!(bench(&mut harness).tool, crate::Tool::Move);
    for name in ["Save as…", TRY_AGAIN, DETAILS, CLOSE_MESSAGE, "Save as…"] {
        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_label(name).is_focused(), "{name}");
    }
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(harness.get_by_label(CLOSE_MESSAGE).is_focused());
    // Enter presses it.
    harness.key_press(Key::Enter);
    harness.run();
    assert!(!shown(&harness, "isn't saved"));
}

#[test]
fn esc_leaves_the_bar_and_tab_is_itself_again() {
    let mut harness = fresh();
    bench(&mut harness).mode = crate::Mode::Points;
    a_save_failed(&mut harness);
    harness.key_press(Key::Tab);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    // (On the view the keys are the app's: decision 0375.)
    assert!(crate::focus::on_a_view(&harness.ctx));
    assert_eq!(bench(&mut harness).mode, crate::Mode::Points);
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(bench(&mut harness).mode, crate::Mode::Model, "a step back");
    // The command search goes there whenever it is wanted.
    let ctx = harness.ctx.clone();
    let go = SearchAction::Menu(MenuAction::GoToMessage);
    bench(&mut harness).run_search(go, &ctx, &mut Vec::new(), &mut Vec::new());
    harness.run();
    assert!(harness.get_by_label("Save as…").is_focused());
}

#[test]
fn with_the_mouse_tab_stays_what_it_was() {
    let mut harness = fresh();
    bench(&mut harness).mode = crate::Mode::Points;
    let middle = harness.ctx.content_rect().center();
    harness.hover_at(middle);
    harness.run();
    harness.get_by_label("Create").click();
    harness.run();
    harness.get_by_label("Create").click();
    harness.run();
    bench(&mut harness).save_failed_because(full());
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(bench(&mut harness).mode, crate::Mode::Model);
    assert!(!harness.get_by_label("Save as…").is_focused());
    let ctx = harness.ctx.clone();
    bench(&mut harness).saved("/work/chair.avtl".into());
    harness.run();
    let go = SearchAction::Menu(MenuAction::GoToMessage);
    bench(&mut harness).run_search(go, &ctx, &mut Vec::new(), &mut Vec::new());
    harness.run();
    assert!(bench(&mut harness).note().unwrap().contains("no message"));
}

#[test]
fn a_damaged_project_offers_the_save_before() {
    let mut harness = fresh();
    let path = PathBuf::from("/work/chair.avtl");
    let before = PathBuf::from("/work/chair.avtl.bak");
    let made = SystemTime::now() - std::time::Duration::from_secs(2 * 3_600);
    let why = "the file is damaged: its slit's view isn't real numbers";
    bench(&mut harness).project_damaged(&path, why, Some((before.clone(), made)));
    harness.run();
    assert!(shown(
        &harness,
        "The save before it, from 2 hours ago, is still there."
    ));
    assert!(!shown(&harness, "slit's view"));
    harness.get_by_label(DETAILS).click();
    harness.run();
    assert!(shown(&harness, "slit's view"));
    harness.state_mut().actions.clear();
    harness.get_by_label(OPEN_BEFORE).click();
    harness.run();
    let open = WorkbenchAction::OpenSaveBefore {
        path: path.clone(),
        before,
        when: "2 hours ago".into(),
    };
    assert_eq!(harness.state().actions, [open]);
    assert!(
        !shown(&harness, "The save before it"),
        "it has done its work"
    );
    // Without one there is nothing to offer, and it says so.
    bench(&mut harness).project_damaged(&path, why, None);
    harness.run();
    assert!(shown(&harness, "there is no save before it that can"));
    assert!(harness.query_by_label(OPEN_BEFORE).is_none());
}

#[test]
fn backups_that_cant_be_written_are_said_until_they_can() {
    let mut harness = fresh();
    let fails = |h: &mut H| {
        bench(h).autosave_failed_because(Trouble::Full, "No space left (os error 28)");
        h.run();
    };
    fails(&mut harness);
    assert!(shown(
        &harness,
        "No backup copies of Untitled can be written: there is no room"
    ));
    // Known by now: said again only once one was written.
    harness.get_by_label(CLOSE_MESSAGE).click();
    harness.run();
    fails(&mut harness);
    assert!(!shown(&harness, "No backup copies"));
    bench(&mut harness).autosaved();
    fails(&mut harness);
    assert!(shown(&harness, "No backup copies"));
    // Try again makes one at once, if there is something to copy.
    let object = scene::ObjectKind::Primitive(scene::PrimitiveKind::Cone.standard());
    bench(&mut harness)
        .document_mut()
        .execute(scene::Command::Create(object))
        .unwrap();
    harness.state_mut().actions.clear();
    harness.get_by_label(TRY_AGAIN).click();
    harness.run();
    let made = |a: &WorkbenchAction| matches!(a, WorkbenchAction::Autosave { .. });
    assert!(harness.state().actions.iter().any(made));
    bench(&mut harness).autosaved();
    harness.run();
    assert!(!bench(&mut harness).has_news());
}

#[test]
fn the_gravest_comes_first_and_the_rest_is_counted() {
    let mut harness = fresh();
    bench(&mut harness).autosave_failed("no folder");
    a_save_failed(&mut harness);
    assert!(shown(&harness, "isn't saved"));
    assert!(shown(&harness, "1 more message after this"));
    harness.get_by_label(CLOSE_MESSAGE).click();
    harness.run();
    assert!(shown(&harness, "No backup copies"));
    assert!(!shown(&harness, "after this"));
}

#[test]
fn a_file_that_wouldnt_open_again_is_to_be_reported() {
    let mut harness = fresh();
    bench(&mut harness).save_failed_because(SaveTrouble {
        trouble: Trouble::Other,
        would_not_open: true,
        why: "it wasn't saved, because the saved copy wouldn't open again (x)".into(),
    });
    harness.run();
    assert!(shown(&harness, "your last save is as it was"));
    harness
        .get_all_by_label(super::super::REPORT_ENTRY)
        .next()
        .unwrap()
        .click();
    harness.run();
    let text = bench(&mut harness).reporting.text.clone().unwrap();
    assert!(text.contains("wouldn't have opened again") && text.contains("(x)"));
}

#[test]
fn at_the_smallest_window_all_of_it_is_in_sight() {
    let mut harness = fresh();
    for size in [egui::vec2(480.0, 300.0), egui::vec2(427.0, 267.0)] {
        harness.set_size(size);
        harness.run();
        a_save_failed(&mut harness);
        let screen = harness.ctx.content_rect();
        for name in ["Save as…", TRY_AGAIN, DETAILS, CLOSE_MESSAGE] {
            let rect = harness.get_by_label(name).rect();
            assert!(screen.contains_rect(rect), "{name}: {rect:?} in {screen:?}");
        }
    }
}
