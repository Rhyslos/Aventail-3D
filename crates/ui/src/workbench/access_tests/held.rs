//! Ctrl, Shift and Alt let go as soon as the mouse button is down: what
//! Windows' Sticky Keys may give (to be tried on Windows), and what a hand
//! that can't hold a key and drag does. Each drag must go by the keys held
//! as the button went down (`selecting::click_modifiers` does it for
//! clicks).

use super::H;
use super::places::with_cube;
use crate::palette::Mode;
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;

/// The middle of the first view.
fn view(harness: &H) -> egui::Rect {
    harness.get_by_label(crate::VIEWPORT_LABEL).rect()
}

/// Presses `button` at `from` with `keys` held, drags to `to`, and lets go
/// of the keys: right after the press with `early`, else at the end.
fn drag(
    harness: &mut H,
    (from, to): (Pos2, Pos2),
    button: PointerButton,
    keys: Modifiers,
    early: bool,
) {
    harness.event(Event::ModifiersChanged(keys));
    harness.event(Event::PointerMoved(from));
    harness.step();
    harness.event(Event::PointerButton {
        pos: from,
        button,
        pressed: true,
        modifiers: keys,
    });
    harness.step();
    if early {
        harness.event(Event::ModifiersChanged(Modifiers::NONE));
        harness.step();
    }
    for i in 1..=6 {
        harness.event(Event::PointerMoved(from + (to - from) * (i as f32 / 6.0)));
        harness.step();
    }
    harness.event(Event::PointerButton {
        pos: to,
        button,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run_steps(3);
}

/// Whether Ctrl + right drag made the brush bigger.
fn sizes_the_brush(early: bool) -> bool {
    let mut harness = with_cube(Mode::Paint);
    let radius = |h: &H| h.state().workbench.attributes.brush.brush.radius;
    let before = radius(&harness);
    let from = view(&harness).center();
    drag(
        &mut harness,
        (from, from + vec2(90.0, 0.0)),
        PointerButton::Secondary,
        Modifiers::COMMAND,
        early,
    );
    radius(&harness) > before
}

/// Whether Alt + left drag turned the view.
fn turns_the_view(early: bool) -> bool {
    let mut harness = with_cube(Mode::Model);
    let look = |h: &H| format!("{:?}", h.state().workbench.viewport().camera());
    let before = look(&harness);
    let from = view(&harness).left_top() + vec2(200.0, 120.0);
    drag(
        &mut harness,
        (from, from + vec2(90.0, 30.0)),
        PointerButton::Primary,
        Modifiers::ALT,
        early,
    );
    look(&harness) != before
}

#[test]
fn held_all_the_way_both_drags_work() {
    assert!(sizes_the_brush(false));
    assert!(turns_the_view(false));
}

#[test]
#[ignore = "F-161: a drag goes by the keys held as it sets off, not as it was pressed"]
fn ctrl_and_a_right_drag_size_the_brush_with_ctrl_let_go() {
    assert!(sizes_the_brush(true));
}

#[test]
#[ignore = "F-161: a drag goes by the keys held as it sets off, not as it was pressed"]
fn alt_and_a_left_drag_turn_the_view_with_alt_let_go() {
    assert!(turns_the_view(true));
}
