//! The hand that strokes: a mouse or a pen ([decision 0337](../../../../../docs/decisions/0337-strokes-follow-the-hand.md)).
//!
//! Every place the pointer was since the last frame counts, in order with
//! the presses and releases, and a pen's pressure goes with its own place.
//! A stroke belongs to whichever began it: a pen resting near the tablet
//! doesn't change what a mouse paints, and a pen lifted keeps the pressure
//! it had.

use super::{BrushCapture, BrushEvent, is_covered};
use crate::pen::{PenState, Tablet};
use egui::{Event, PointerButton, Pos2, Response, TouchPhase, Ui};
use std::collections::VecDeque;

/// How much harder a pen standing still must press to be told of.
const HARDER: f32 = 0.02;

/// What strokes, and where it is.
#[derive(Debug, Clone, Default)]
pub(super) struct Hand {
    /// The pen of the stroke under way, as last told of; none for a mouse.
    pen: Option<PenState>,
    /// How hard a pen through the system's touch presses.
    touch: Option<f32>,
    /// Where the stroke last was, and whether it has moved.
    at: Option<Pos2>,
    moved: bool,
    /// A press that may be a pen's or a mouse's: the pen is near but its
    /// pressure hasn't come yet. Told of in the next frame, when it has.
    held: Option<Held>,
}

/// A stroke held back for a frame.
#[derive(Debug, Clone)]
struct Held {
    press: Press,
    path: Vec<Pos2>,
    released: bool,
}

/// What a press begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    Stroke,
    /// With Shift: a line from the last stroke's end.
    Line,
    /// With Ctrl too.
    LockedLine,
}

/// What the pointer did, in order.
enum Did {
    Moved(Pos2),
    Pressed(Pos2),
    Released(Pos2),
    /// A pen through the system's touch presses this hard, or (none) has
    /// lifted.
    Touch(Option<f32>),
}

/// The events of a stroke, with places turned into what the view tells.
struct Tell<'a, P> {
    out: &'a mut Vec<BrushEvent<P>>,
    place: &'a dyn Fn(Pos2) -> P,
}

impl<P> Tell<'_, P> {
    fn begin(&mut self, hand: &mut Hand, press: Press, at: Pos2, pen: Option<PenState>) {
        hand.pen = pen;
        hand.at = Some(at);
        hand.moved = false;
        if pen.is_some() {
            self.out.push(BrushEvent::Pen(pen));
        }
        let at = (self.place)(at);
        self.out.push(match press {
            Press::Stroke => BrushEvent::Begin(at),
            Press::Line => BrushEvent::Line(at),
            Press::LockedLine => BrushEvent::LockedLine(at),
        });
    }

    /// On to `at`, the pen now as in `pen` (as it was if that says
    /// nothing).
    fn go(&mut self, hand: &mut Hand, at: Pos2, pen: Option<PenState>) {
        let still = hand.at == Some(at);
        let harder = |a: PenState| hand.pen.is_some_and(|b| a.pressure > b.pressure + HARDER);
        if still && !pen.is_some_and(harder) {
            return;
        }
        if pen.is_some() && pen != hand.pen {
            hand.pen = pen;
            self.out.push(BrushEvent::Pen(pen));
        }
        hand.moved |= !still;
        hand.at = Some(at);
        self.out.push(BrushEvent::Move((self.place)(at)));
    }

    fn end(&mut self) {
        self.out.push(BrushEvent::End);
    }
}

/// The hardest press among `run`.
fn hardest(run: &[PenState]) -> Option<PenState> {
    run.iter()
        .copied()
        .max_by(|a, b| a.pressure.total_cmp(&b.pressure))
}

/// A pen's states while it is pressed, shared out over the places it went
/// to meanwhile.
struct Share {
    run: Vec<PenState>,
    taken: usize,
    /// How many places are still to come.
    places: usize,
}

impl Share {
    fn new(run: Vec<PenState>, places: usize) -> Self {
        Self {
            run,
            taken: 0,
            places,
        }
    }

    /// The state at the next place.
    fn next(&mut self) -> Option<PenState> {
        let left = self.run.len() - self.taken;
        self.taken += left.div_ceil(self.places.max(1)).min(left);
        self.places = self.places.saturating_sub(1);
        self.taken.checked_sub(1).map(|i| self.run[i])
    }

    fn rest(&self) -> &[PenState] {
        &self.run[self.taken.min(self.run.len())..]
    }
}

impl BrushCapture {
    /// Turns the presses, moves and releases since the last frame into a
    /// stroke's events. The presses and releases are read one by one, in
    /// their order: when the app is slow, a press and its release (a click,
    /// a pen's tap), or a release and the next press, come in one frame,
    /// and the button then looks never or always held. A quick click
    /// painted nothing, and two strokes were joined into one (reviews found
    /// both).
    pub(super) fn strokes<P>(
        &mut self,
        ui: &Ui,
        response: &Response,
        place: &dyn Fn(Pos2) -> P,
        out: &mut Vec<BrushEvent<P>>,
    ) {
        let (ctrl, alt, shift) =
            ui.input(|i| (i.modifiers.command, i.modifiers.alt, i.modifiers.shift));
        let locks = self.locked_lines && ctrl && shift;
        let press = match shift {
            _ if locks => Press::LockedLine,
            true => Press::Line,
            false => Press::Stroke,
        };
        let tablet = Tablet::told(ui.ctx());
        let mut presses: VecDeque<Vec<PenState>> = tablet.presses().into();
        let mut tell = Tell { out, place };
        let mut did: Vec<Did> = ui.input(|i| i.events.iter().filter_map(Did::of).collect());
        // Sculpt mode takes only the last place of a frame.
        if self.ctrl_strokes {
            keep_the_last_moves(&mut did);
        }
        // Where the pointer is, should no event have told of it.
        let last = did.iter().rev().find_map(|d| match d {
            Did::Moved(at) | Did::Pressed(at) | Did::Released(at) => Some(*at),
            Did::Touch(_) => None,
        });
        if let Some(now) = ui.input(|i| i.pointer.latest_pos())
            && last != Some(now)
        {
            did.push(Did::Moved(now));
        }
        // How many places there are until the release, from event `i` on.
        let places = |did: &[Did], i: usize| {
            did[i..]
                .iter()
                .take_while(|d| !matches!(d, Did::Released(_)))
                .filter(|d| matches!(d, Did::Moved(_)))
                .count()
        };
        let mut share: Option<Share> = None;
        if let Some(held) = self.hand.held.take() {
            // The pen's pressure has come, or it was a mouse after all.
            let run = presses.pop_front();
            let pen = run.as_ref().and_then(|r| r.first().copied());
            tell.begin(&mut self.hand, held.press, held.path[0], pen);
            for at in &held.path[1..] {
                tell.go(&mut self.hand, *at, pen);
            }
            if held.released {
                if let (Some(run), Some(at)) = (&run, self.hand.at) {
                    tell.go(&mut self.hand, at, hardest(run));
                }
                tell.end();
                self.painting = false;
            } else {
                share = run.map(|run| Share::new(run, places(&did, 0)));
            }
        } else if self.painting && self.hand.pen.is_some() {
            // Still pressed as the frame began.
            let pressed = tablet.readings.first().is_none_or(|r| r.pressure > 0.0);
            let run = presses.pop_front().filter(|_| pressed);
            share = run.map(|run| Share::new(run, places(&did, 0)));
        }
        // Only a press made over this view counts: a press over a panel and
        // the move into the view can come in one frame, and that press
        // mustn't paint where the mouse ended up. Nor one on anything drawn
        // over the view (the painter's review found a click on the look row
        // left a dab on the model behind it).
        let pressed_here =
            |at: Pos2| response.interact_rect.contains(at) && !is_covered(ui.ctx(), response, at);
        for i in 0..did.len() {
            match did[i] {
                Did::Touch(force) => self.touched(force, &mut tell),
                Did::Moved(at) if self.painting => {
                    if let Some(held) = &mut self.hand.held {
                        if held.path.last() != Some(&at) {
                            held.path.push(at);
                        }
                        continue;
                    }
                    let pen = share.as_mut().and_then(Share::next).or(self.by_touch());
                    tell.go(&mut self.hand, at, pen);
                }
                Did::Moved(_) => {}
                Did::Pressed(at) => {
                    let mine = !self.painting && (!ctrl || self.ctrl_strokes || locks) && !alt;
                    if !mine || !pressed_here(at) {
                        continue;
                    }
                    self.painting = true;
                    if let Some(held) = self.hand.held.take() {
                        // Clicked again before the pen told anything.
                        held.told(&mut self.hand, &mut tell);
                    }
                    let run = presses.pop_front();
                    let touch = self.hand.touch.map(by_touch);
                    let pen = run.as_ref().and_then(|r| r.first().copied()).or(touch);
                    if pen.is_none() && tablet.now.is_some() {
                        self.hand.held = Some(Held {
                            press,
                            path: vec![at],
                            released: false,
                        });
                        ui.ctx().request_repaint();
                        continue;
                    }
                    tell.begin(&mut self.hand, press, at, pen);
                    share = run.map(|run| Share::new(run, places(&did, i)));
                }
                Did::Released(at) if self.painting => {
                    self.painting = false;
                    if let Some(held) = &mut self.hand.held {
                        if held.path.last() != Some(&at) {
                            held.path.push(at);
                        }
                        held.released = true;
                        continue;
                    }
                    let rest = share.take().map(|s| s.rest().to_vec()).unwrap_or_default();
                    // A tap is as strong as the pen was pressed at most;
                    // the end of a stroke as it was lifted.
                    let pen = if self.hand.moved {
                        rest.last().copied()
                    } else {
                        hardest(&rest)
                    };
                    tell.go(&mut self.hand, at, pen);
                    tell.end();
                }
                Did::Released(_) => {}
            }
        }
        if !self.painting || self.hand.held.is_some() {
            return;
        }
        // Standing still and pressed harder.
        if let (Some(share), Some(at)) = (&share, self.hand.at)
            && let Some(pen) = hardest(share.rest())
        {
            tell.go(&mut self.hand, at, Some(pen));
        }
        // The button let go without a word (the window lost it).
        if !ui.input(|i| i.pointer.primary_down()) {
            self.painting = false;
            tell.end();
        }
    }

    /// The system's touch tells of a pen's pressure: `None` when it lifts,
    /// which leaves the stroke with the pressure it had.
    fn touched<P>(&mut self, force: Option<f32>, tell: &mut Tell<'_, P>) {
        self.hand.touch = force;
        if self.painting
            && self.hand.held.is_none()
            && let (Some(pen), Some(at)) = (self.by_touch(), self.hand.at)
        {
            // (Where it goes comes with the pointer's own event.)
            if !self.hand.moved {
                tell.go(&mut self.hand, at, Some(pen));
            }
        }
    }

    /// The stroke's pen as the system's touch tells, if a pen began it.
    fn by_touch(&self) -> Option<PenState> {
        (self.hand.touch.filter(|_| self.hand.pen.is_some())).map(by_touch)
    }
}

fn by_touch(pressure: f32) -> PenState {
    PenState {
        pressure,
        tilt: None,
        eraser: false,
    }
}

impl Held {
    /// Told of as a mouse's.
    fn told<P>(self, hand: &mut Hand, tell: &mut Tell<'_, P>) {
        tell.begin(hand, self.press, self.path[0], None);
        for at in &self.path[1..] {
            tell.go(hand, *at, None);
        }
        tell.end();
    }
}

impl Did {
    fn of(event: &Event) -> Option<Self> {
        match event {
            Event::PointerMoved(at) => Some(Self::Moved(*at)),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                ..
            } => Some(if *pressed {
                Self::Pressed(*pos)
            } else {
                Self::Released(*pos)
            }),
            Event::Touch { phase, force, .. } => match phase {
                TouchPhase::End | TouchPhase::Cancel => Some(Self::Touch(None)),
                // A finger has no force: it paints as a mouse does.
                _ => force.map(|f| Self::Touch(Some(f.clamp(0.0, 1.0)))),
            },
            _ => None,
        }
    }
}

/// Leaves of each run of moves only the last.
fn keep_the_last_moves(did: &mut Vec<Did>) {
    let moves: Vec<bool> = did.iter().map(|d| matches!(d, Did::Moved(_))).collect();
    let mut i = 0;
    did.retain(|_| {
        i += 1;
        !(moves[i - 1] && moves.get(i) == Some(&true))
    });
}
