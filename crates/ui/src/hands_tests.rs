//! How long and how far a press may go (F-501, F-506, F-507), and which
//! keys go on while held (F-504), with a few controls of the toolkit's; the
//! same in the whole app is tried in `workbench/hand_press_tests.rs`.

use super::*;
use egui::{Pos2, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2};
use egui_kittest::Harness;

/// What was pressed, and what was typed.
#[derive(Default)]
struct Seen {
    clicks: usize,
    beside: usize,
    menus: usize,
    dragged: usize,
    text: String,
}

const BUTTON: Rect = Rect {
    min: pos2(20.0, 20.0),
    max: pos2(180.0, 50.0),
};
/// Takes clicks and drags, as a view does.
const VIEW: Rect = Rect {
    min: pos2(20.0, 80.0),
    max: pos2(180.0, 180.0),
};
const FIELD: Rect = Rect {
    min: pos2(20.0, 200.0),
    max: pos2(180.0, 224.0),
};

/// A window with a button, something to click and drag, and a text field,
/// its frames a twentieth of a second apart.
fn window() -> Harness<'static, Seen> {
    let mut harness = Harness::builder()
        .with_step_dt(0.05)
        .with_size(Vec2::new(300.0, 300.0))
        .build_ui_state(
            |ui, seen: &mut Seen| {
                install(ui.ctx());
                if ui.put(BUTTON, egui::Button::new("Press")).clicked() {
                    seen.clicks += 1;
                }
                let view = ui.interact(VIEW, Id::new("view"), egui::Sense::click_and_drag());
                seen.beside += usize::from(view.clicked());
                seen.menus += usize::from(view.secondary_clicked());
                seen.dragged += usize::from(view.drag_started());
                ui.put(FIELD, egui::TextEdit::singleline(&mut seen.text));
            },
            Seen::default(),
        );
    harness.run_steps(3);
    harness
}

fn mouse(harness: &mut Harness<'static, Seen>, at: Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

/// Presses at the first of `way`, goes through the rest over `seconds`,
/// and lets go at the last.
fn press(harness: &mut Harness<'static, Seen>, way: &[Pos2], seconds: f32) {
    harness.event(Event::PointerMoved(way[0]));
    harness.step();
    mouse(harness, way[0], true);
    let frames = (seconds / 0.05) as usize;
    for frame in 0..frames.max(way.len()) {
        if let Some(at) = way.get(frame) {
            harness.event(Event::PointerMoved(*at));
        }
        harness.step();
    }
    mouse(harness, way[way.len() - 1], false);
    harness.run_steps(2);
}

#[test]
fn a_press_counts_however_long_it_is_held() {
    let mut harness = window();
    for seconds in [0.1, 0.9, 3.0, 20.0] {
        let before = (harness.state().clicks, harness.state().beside);
        press(&mut harness, &[BUTTON.center()], seconds);
        press(&mut harness, &[VIEW.center()], seconds);
        let now = (harness.state().clicks, harness.state().beside);
        assert_eq!(now, (before.0 + 1, before.1 + 1), "{seconds} s");
    }
    assert_eq!(harness.state().dragged, 0);
}

#[test]
fn a_shaking_hand_still_presses_the_button_it_is_on() {
    let mut harness = window();
    let c = BUTTON.center();
    let shake: Vec<Pos2> = [0.0, 9.0, -14.0, 12.0, -15.0, 13.0]
        .map(|x| c + Vec2::new(x, x * 0.6))
        .to_vec();
    press(&mut harness, &shake, 1.0);
    assert_eq!(harness.state().clicks, 1);
    // Out of it and back on the way: as in Windows.
    press(&mut harness, &[c, c + Vec2::new(0.0, 60.0), c], 1.0);
    assert_eq!(harness.state().clicks, 2);
    // Let go beside it: called off, however slowly.
    for seconds in [0.1, 2.0] {
        press(&mut harness, &[c, c + Vec2::new(0.0, 60.0)], seconds);
        assert_eq!(harness.state().clicks, 2, "{seconds}");
    }
    // Where a drag means something, the one distance tells them apart.
    let v = VIEW.center();
    press(
        &mut harness,
        &[v, v + Vec2::new(CLICK_SLIP - 0.5, 0.0)],
        1.0,
    );
    assert_eq!((harness.state().beside, harness.state().dragged), (1, 0));
    press(
        &mut harness,
        &[v, v + Vec2::new(CLICK_SLIP + 0.5, 0.0)],
        1.0,
    );
    assert_eq!((harness.state().beside, harness.state().dragged), (1, 1));
}

fn finger(harness: &mut Harness<'static, Seen>, at: Pos2, seconds: f32) {
    let touch = |phase| Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos: at,
        force: None,
    };
    harness.event(touch(TouchPhase::Start));
    harness.event(Event::PointerMoved(at));
    mouse(harness, at, true);
    harness.run_steps((seconds / 0.05) as usize);
    harness.event(touch(TouchPhase::End));
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.event(Event::PointerGone);
    harness.step();
    harness.run_steps(2);
}

#[test]
fn a_finger_held_still_opens_a_menu_and_a_slow_one_presses_a_button() {
    let mut harness = window();
    finger(&mut harness, VIEW.center(), 0.3);
    assert_eq!((harness.state().beside, harness.state().menus), (1, 0));
    finger(&mut harness, VIEW.center(), 1.5);
    assert_eq!((harness.state().beside, harness.state().menus), (1, 1));
    for (n, seconds) in [0.3, 1.5, 5.0].into_iter().enumerate() {
        finger(&mut harness, BUTTON.center(), seconds);
        assert_eq!(harness.state().clicks, n + 1, "{seconds} s");
    }
    // The mouse after it isn't a finger.
    press(&mut harness, &[VIEW.center()], 2.0);
    assert_eq!((harness.state().beside, harness.state().menus), (2, 1));
}

/// How often `key` gets through while it is held for `seconds`, its system
/// repeating it 30 times a second.
fn held(key: Key, modifiers: Modifiers, seconds: f64, typing: bool) -> usize {
    let mut hands = Hands::default();
    let field = typing.then(|| Id::new("field"));
    let mut through = 0;
    for frame in 0..(seconds * 30.0) as usize {
        let mut events = vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }];
        hands.keys(&mut events, frame as f64 / 30.0, field);
        through += events.len();
    }
    through
}

#[test]
fn only_more_of_the_same_goes_on_while_a_key_is_held() {
    let goes_on = [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::PageUp,
        Key::PageDown,
        Key::OpenBracket,
        Key::CloseBracket,
    ];
    for key in Key::ALL {
        for modifiers in [
            Modifiers::NONE,
            Modifiers::SHIFT,
            Modifiers::ALT,
            Modifiers::COMMAND,
            Modifiers::COMMAND | Modifiers::SHIFT,
        ] {
            let times = held(*key, modifiers, 1.0, false);
            let undo = modifiers.command && matches!(key, Key::Z | Key::Y);
            let bracket = matches!(key, Key::OpenBracket | Key::CloseBracket);
            if undo {
                assert!((2..=6).contains(&times), "{key:?}: {times}");
            } else if goes_on.contains(key) && !(bracket && modifiers.command) {
                assert_eq!(times, 30, "{key:?} {modifiers:?}");
            } else {
                assert_eq!(times, 1, "{key:?} {modifiers:?}");
            }
        }
    }
}

#[test]
fn undo_held_takes_back_five_steps_a_second_at_most() {
    for modifiers in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
        let times = held(Key::Z, modifiers, 10.0, false);
        assert!((40..=51).contains(&times), "{times}");
    }
}

#[test]
fn in_a_text_field_typing_goes_on_and_commands_dont() {
    for (key, modifiers, times) in [
        (Key::A, Modifiers::NONE, 30),
        (Key::Backspace, Modifiers::NONE, 30),
        (Key::Backspace, Modifiers::COMMAND, 30),
        (Key::Delete, Modifiers::NONE, 30),
        (Key::Enter, Modifiers::NONE, 30),
        // AltGr + 7: { on many keyboards.
        (Key::Num7, Modifiers::COMMAND | Modifiers::ALT, 30),
        (Key::Enter, Modifiers::COMMAND, 1),
        (Key::S, Modifiers::COMMAND, 1),
    ] {
        assert_eq!(held(key, modifiers, 1.0, true), times, "{key:?}");
    }
}

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

#[test]
fn paste_held_pastes_once_and_again_when_pressed_again() {
    let mut hands = Hands::default();
    let mut pasted = 0;
    for _ in 0..3 {
        for frame in 0..45 {
            // The system gives the text, not the key.
            let mut events = vec![Event::Paste("cube".into())];
            hands.keys(&mut events, f64::from(frame) / 30.0, None);
            pasted += events.len();
        }
        // Ctrl let go first: the V still held isn't the V tool's.
        let mut events = vec![key(Key::V, true, Modifiers::NONE)];
        hands.keys(&mut events, 1.6, None);
        assert_eq!(events, []);
        hands.keys(&mut vec![key(Key::V, false, Modifiers::NONE)], 1.7, None);
    }
    assert_eq!(pasted, 3);
    // Another window in front meanwhile: its letting go was never heard.
    hands.keys(&mut vec![Event::Paste("cube".into())], 2.0, None);
    hands.keys(&mut vec![Event::WindowFocused(false)], 2.1, None);
    let mut events = vec![Event::Paste("cube".into())];
    hands.keys(&mut events, 5.0, None);
    assert_eq!(events.len(), 1);
}

#[test]
fn a_key_that_opened_a_field_doesnt_type_in_it_while_held() {
    let mut hands = Hands::default();
    let space = || {
        vec![
            key(Key::Space, true, Modifiers::NONE),
            Event::Text(" ".into()),
        ]
    };
    let mut events = space();
    hands.keys(&mut events, 0.0, None);
    assert_eq!(events.len(), 2, "the first opens the search");
    let search = Some(Id::new("search"));
    let mut events = space();
    hands.keys(&mut events, 0.5, search);
    assert_eq!(events, []);
    // Other keys type, held or not.
    for frame in 0..3 {
        let mut events = vec![key(Key::B, true, Modifiers::NONE), Event::Text("b".into())];
        hands.keys(&mut events, 1.0 + f64::from(frame) * 0.03, search);
        assert_eq!(events.len(), 2);
    }
}

#[test]
fn the_brush_size_key_of_a_german_keyboard_goes_on_too() {
    let plus = |place| {
        let mut hands = Hands::default();
        let press = Event::Key {
            key: Key::Plus,
            physical_key: Some(place),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut events = vec![press; 10];
        hands.keys(&mut events, 0.0, None);
        events.len()
    };
    assert_eq!(plus(Key::CloseBracket), 10);
    assert_eq!(plus(Key::Equals), 1);
}
