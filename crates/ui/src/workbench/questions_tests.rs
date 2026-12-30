//! While a question is open, keys answer it and nothing behind it (the
//! December 2026 review: Delete behind "Save changes before closing?"
//! deleted the selected object).

use super::modelling_tests::{H, cube};
use super::tests::fresh;
use super::*;
use crate::project::Pending;
use crate::script_sharing::{AccessAsk, Then};
use crate::transforming::Tool;
use egui::Event;
use egui_kittest::kittest::Queryable;

fn press(harness: &mut H, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        harness.event(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
        harness.run();
    }
}

/// The standard cube, selected, with something copied and something to
/// undo; `ask` opens a question.
fn asking(ask: impl FnOnce(&mut Workbench)) -> H {
    let mut harness = fresh();
    let id = cube(&harness);
    harness
        .state_mut()
        .workbench
        .document_mut()
        .set_selection([id]);
    harness.run();
    harness.event(Event::Copy);
    harness.run();
    ask(&mut harness.state_mut().workbench);
    harness.run();
    harness.state_mut().actions.clear();
    harness
}

/// Presses keys that change the scene, the tool, the mode or the project,
/// and checks none of them did anything.
fn nothing_behind(harness: &mut H, what: &str) {
    let state = |harness: &H| {
        let w = &harness.state().workbench;
        (
            w.document().revision(),
            w.document().selection(),
            w.document().undo_steps(),
            w.tool,
            w.mode,
            w.settings.open,
        )
    };
    let before = state(harness);
    assert!(harness.state().workbench.question_open(), "{what}");
    let ctrl = Modifiers::COMMAND;
    for (modifiers, key) in [
        (Modifiers::NONE, Key::Delete),
        (Modifiers::NONE, Key::Backspace),
        (Modifiers::NONE, Key::W),
        (Modifiers::NONE, Key::Num2),
        (Modifiers::NONE, Key::Tab),
        (ctrl, Key::Z),
        (ctrl, Key::D),
        (ctrl, Key::N),
        (ctrl, Key::S),
        (ctrl, Key::Comma),
    ] {
        press(harness, modifiers, key);
        assert_eq!(state(harness), before, "{what}: {key:?}");
    }
    harness.event(Event::Paste("x".into()));
    harness.run();
    assert_eq!(state(harness), before, "{what}: paste");
    let actions = &harness.state().actions;
    assert!(actions.is_empty(), "{what}: {actions:?}");
    assert!(harness.state().workbench.question_open(), "{what}");
}

#[test]
fn keys_do_nothing_behind_any_question() {
    let mut harness = asking(|w| w.file.asking = Some(Pending::Quit));
    nothing_behind(&mut harness, "save changes");
    let mut harness = asking(|w| w.set_tabs_asking(true));
    nothing_behind(&mut harness, "several tabs");
    let mut harness = asking(|w| {
        w.material_name_taken = Some(super::material_renaming::TakenName {
            id: w.document().scene().walk()[0].0,
            slot: 0,
            name: "Wood".into(),
            free: "Wood 2".into(),
            just_asked: true,
        });
    });
    nothing_behind(&mut harness, "a painted name");
    let mut harness = asking(|w| {
        w.offer_update(UpdateOffer {
            build: 12,
            notes_url: "https://example.com".into(),
        });
        w.nothing_was_touched_for_a_minute();
    });
    nothing_behind(&mut harness, "update");
    let mut harness = asking(|w| {
        w.offer_recovery(vec![crate::RecoveryOffer {
            folder: "/b/1".into(),
            project: None,
            held: None,
            copies: vec![crate::RecoveryCopy {
                path: "/b/1/copy-1.avtl".into(),
                saved: std::time::SystemTime::now(),
            }],
            left_out: false,
        }]);
    });
    nothing_behind(&mut harness, "recovery");
    let mut harness = asking(|w| {
        w.scripts.asking_access = Some(AccessAsk {
            script: crate::script_sharing::ScriptId::Library("a.lsc".into()),
            name: "A script".into(),
            asks: Vec::new(),
            folder: None,
            then: Then::Nothing,
        });
    });
    nothing_behind(&mut harness, "script access");
}

#[test]
fn the_path_window_takes_typing_and_nothing_behind_it_does() {
    let mut harness = asking(|w| w.file_window_missing(FilePurpose::OpenProject, None));
    let objects = harness.state().workbench.document().scene().walk().len();
    press(&mut harness, Modifiers::NONE, Key::Delete);
    press(&mut harness, Modifiers::COMMAND, Key::N);
    harness.event(Event::Text("/work/w".into()));
    harness.run();
    let workbench = &harness.state().workbench;
    assert!(workbench.is_typing_a_path());
    assert_eq!(workbench.document().scene().walk().len(), objects);
    assert_eq!(workbench.tool, Tool::Select);
    assert!(harness.state().actions.is_empty());
    assert!(harness.query_all_by_value("/work/w").count() > 0, "typed");
    // Esc closes it, and the keys work again.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(!harness.state().workbench.question_open());
    press(&mut harness, Modifiers::NONE, Key::Delete);
    assert!(
        harness
            .state()
            .workbench
            .document()
            .scene()
            .walk()
            .is_empty()
    );
}
