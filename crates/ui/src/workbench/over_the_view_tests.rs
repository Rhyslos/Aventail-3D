//! No press on anything drawn over the view reaches the model behind it:
//! every bar, row, list and window over it, in Paint, Sculpt and Model
//! mode. (The painter's review, B22: a click on the look row under the view
//! left a dab on the model.)

use super::paint_layers_tests::painting_the_cube;
use super::tests::{State, fresh};
use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::Queryable;
use glam::Vec3;

type H = egui_kittest::Harness<'static, State>;

/// A shape so big that it lies behind everything over the view, in `mode`.
fn wall(mode: Mode) -> H {
    let mut harness = match mode {
        Mode::Paint => painting_the_cube(),
        _ => fresh(),
    };
    let doc = harness.state_mut().workbench.document_mut();
    let shape = doc.scene().walk()[0].0;
    let mut place = doc.scene().object(shape).unwrap().transform;
    // Its back turned to the camera's place, which it then doesn't hold.
    place.scale = Vec3::splat(60.0);
    place.position = Vec3::new(-1500.0, 3300.0, -3000.0);
    doc.execute(Command::SetTransforms(vec![(shape, place)]))
        .unwrap();
    // Nothing chosen in the Model mode, where a click on it would.
    let chosen = (mode != Mode::Model).then_some(shape);
    doc.set_selection(chosen);
    harness.state_mut().workbench.mode = mode;
    harness.run();
    harness.run();
    harness
}

fn view(harness: &H) -> Rect {
    harness.get_by_label(crate::VIEWPORT_LABEL).rect()
}

/// The middles of what can be pressed over the view, and a spot just
/// inside each one's edge: (a name for it, where).
fn over_the_view(harness: &H) -> Vec<Pos2> {
    let view = view(harness);
    let own = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let mut spots: Vec<Pos2> = Vec::new();
    harness.ctx.viewport(|state| {
        for (_, widgets) in state.prev_pass.widgets.layers() {
            for w in widgets {
                let on_it = view.contains_rect(w.interact_rect) && w.interact_rect != own;
                let pressed = w.sense.senses_click() || w.sense.senses_drag();
                if on_it && pressed && w.interact_rect.is_positive() {
                    spots.push(w.interact_rect.center());
                    spots.push(w.interact_rect.left_top() + egui::vec2(1.5, 1.5));
                }
            }
        }
    });
    spots.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    spots.dedup_by(|a, b| a.distance(*b) < 1.0);
    spots
}

/// Presses and lets go at `at`. Whether a brush stroke began.
fn click(harness: &mut H, at: Pos2) -> bool {
    harness.event(Event::PointerMoved(at));
    harness.step();
    let mut stroked = false;
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
        stroked |= harness.state().workbench.viewport.stroking();
    }
    harness.step();
    harness.step();
    stroked
}

/// Whether a click reaches the shape: a stroke begins, it is painted, or it
/// is chosen.
fn reaches(harness: &mut H, mode: Mode, at: Pos2) -> bool {
    let stroked = click(harness, at);
    let doc = harness.state().workbench.document();
    match mode {
        Mode::Paint => stroked || doc.scene().paint().sets().next().is_some(),
        Mode::Sculpt => stroked,
        _ => !doc.selection().is_empty(),
    }
}

fn nothing_goes_through(mode: Mode, at_least: usize) {
    // The shape does lie behind everything: a press beside the bars
    // reaches it.
    let mut harness = wall(mode);
    let middle = view(&harness).center();
    let through = reaches(&mut harness, mode, middle);
    assert!(through, "{mode:?}: the view itself");
    let spots = over_the_view(&wall(mode));
    assert!(spots.len() >= at_least, "{mode:?}: {} spots", spots.len());
    let mut lists = Vec::new();
    for at in spots.iter().copied() {
        let mut harness = wall(mode);
        let through = reaches(&mut harness, mode, at);
        assert!(!through, "{mode:?}: pressed at {at}");
        if harness.state().workbench.mode != mode {
            continue;
        }
        // A list or window it opened, and what is in that.
        let opened: Vec<Pos2> = over_the_view(&harness)
            .into_iter()
            .filter(|p| !spots.iter().any(|s| s.distance(*p) < 1.0))
            .collect();
        if !opened.is_empty() && !lists.iter().any(|(_, o)| *o == opened) {
            lists.push((at, opened));
        }
    }
    for (opener, spots) in lists {
        // A few of each long list.
        let every = spots.len().div_ceil(8).max(1);
        for at in spots.into_iter().step_by(every) {
            let mut harness = wall(mode);
            click(&mut harness, opener);
            let through = reaches(&mut harness, mode, at);
            assert!(!through, "{mode:?}: opened at {opener}, pressed at {at}");
        }
    }
}

#[test]
fn no_press_over_the_view_paints() {
    nothing_goes_through(Mode::Paint, 20);
}

#[test]
fn no_press_over_the_view_sculpts() {
    nothing_goes_through(Mode::Sculpt, 12);
}

#[test]
fn no_press_over_the_view_selects_what_is_behind() {
    nothing_goes_through(Mode::Model, 6);
}

#[test]
fn the_gaps_between_a_rows_buttons_dont_paint_either() {
    let harness = wall(Mode::Paint);
    let row = harness
        .get_by_label(crate::viewport::paint_row::VIEW_CONTROLS_LABEL)
        .rect();
    for at in [
        row.left_top() + egui::vec2(1.0, 1.0),
        row.right_bottom() - egui::vec2(1.0, 1.0),
        egui::pos2(row.left() + 1.0, row.center().y),
    ] {
        let mut harness = wall(Mode::Paint);
        assert!(!reaches(&mut harness, Mode::Paint, at), "{at}");
        // Beside the row, it paints.
        let mut harness = wall(Mode::Paint);
        let beside = at - egui::vec2(0.0, row.height() + 60.0);
        assert!(reaches(&mut harness, Mode::Paint, beside));
    }
}
