//! How the app takes what hands do ([decision 0365](../../../docs/decisions/0365-dangers-first.md)):
//! the one place that says how long and how far a press may go and still
//! be a click, and which keys go on working while they are held. It stands
//! before everything else that reads the mouse or the keys ([`install`]),
//! so a new button, tool or shortcut needs nothing of its own.
//!
//! - **A press may take as long as it takes.** The toolkit let go of one
//!   held over 0.8 seconds: a hand that is slow or can't let go quickly
//!   couldn't press a single button. Only a finger still opens the menu of
//!   the right button when it is held that long ([`FINGER_HOLD`]), as
//!   there is no other way to on a screen; on a button, which has none, it
//!   is a press all the same.
//! - **A click may slip by [`CLICK_SLIP`],** the same distance everywhere.
//!   On a button any slip will do that ends on the button, as in Windows;
//!   letting go beside it calls the press off.
//! - **A held key does its command once.** Only keys that mean "more of
//!   the same" go on: the arrows, Page Up and Down, the brush size keys,
//!   what is typed in a field, and undo and redo, those five times a
//!   second at most ([`UNDO_EVERY`]).

use egui::{Context, Event, Id, Key, Modifiers, PointerButton, RawInput, Rect, Ui};
use std::collections::HashMap;

/// How far (points) the mouse may slip between press and release for the
/// press to be a click, everywhere: more is a drag. The one number for it.
pub(crate) const CLICK_SLIP: f32 = 6.0;

/// How long a finger is held on something for the menu of the right
/// button, in seconds.
pub(crate) const FINGER_HOLD: f64 = 0.8;

/// The least time between two undos (or redos) while the keys are held, in
/// seconds: slow enough to see what goes, and to stop.
pub(crate) const UNDO_EVERY: f64 = 0.2;

/// Has `ctx` take the mouse and the keys as said above. Called each frame:
/// only the first time does anything.
pub(crate) fn install(ctx: &Context) {
    if ctx.with_plugin(|_: &mut Hands| ()).is_none() {
        ctx.add_plugin(Hands::default());
    }
}

/// A key held down.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    /// The text field that had the keyboard when it was pressed.
    typing: Option<Id>,
    /// When it last did anything, on the interface's clock.
    last: f64,
}

/// See the module's own words.
#[derive(Debug, Default)]
struct Hands {
    held: HashMap<Key, Held>,
    /// The button the mouse went down on, while it is held: only what takes
    /// clicks and no drags.
    button: Option<Rect>,
    /// The button a finger has been held on for so long that the toolkit
    /// gave up on it.
    slow_finger: Option<Rect>,
    /// Whether a finger or pen is on the screen.
    touching: bool,
}

/// What a held key does when it repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeats {
    /// Nothing.
    Never,
    /// The same again, each time.
    Freely,
    /// The same again, a few times a second.
    Slowly,
}

/// What `key` with `modifiers` does while it is held, `typing` in a text
/// field or not. `place` is the key's place on the keyboard.
fn repeats(key: Key, place: Option<Key>, modifiers: Modifiers, typing: bool) -> Repeats {
    let undo = modifiers.command && !modifiers.alt && matches!(key, Key::Z | Key::Y);
    if undo {
        return Repeats::Slowly;
    }
    match key {
        Key::ArrowUp
        | Key::ArrowDown
        | Key::ArrowLeft
        | Key::ArrowRight
        | Key::PageUp
        | Key::PageDown => Repeats::Freely,
        Key::OpenBracket | Key::CloseBracket if !modifiers.command => Repeats::Freely,
        // The same key on a German keyboard ([`crate::keyboard`]).
        Key::Plus if place == Some(Key::CloseBracket) && !modifiers.command => Repeats::Freely,
        // By words, too.
        Key::Backspace | Key::Delete if typing => Repeats::Freely,
        // Whatever types. (With Ctrl it is a command, but AltGr, which
        // says Ctrl and Alt, types as well.)
        _ if typing && (!modifiers.command || modifiers.alt) => Repeats::Freely,
        _ => Repeats::Never,
    }
}

impl Hands {
    /// Leaves out the repeats of held keys that do nothing more.
    fn keys(&mut self, events: &mut Vec<Event>, now: f64, typing: Option<Id>) {
        // Whether the last key event went through: the text it types comes
        // straight after it.
        let mut through = true;
        events.retain(|event| match event {
            Event::Key {
                key,
                physical_key,
                pressed: true,
                modifiers,
                ..
            } => {
                through = self.press(*key, *physical_key, *modifiers, now, typing);
                through
            }
            Event::Key {
                key,
                pressed: false,
                ..
            } => {
                self.held.remove(key);
                true
            }
            // The system hands these over in place of their keys.
            Event::Copy => self.press(Key::C, None, Modifiers::COMMAND, now, typing),
            Event::Cut => self.press(Key::X, None, Modifiers::COMMAND, now, typing),
            Event::Paste(_) => self.press(Key::V, None, Modifiers::COMMAND, now, typing),
            Event::Text(_) => std::mem::replace(&mut through, true),
            Event::WindowFocused(false) => {
                // What is let go of elsewhere is never heard of.
                self.held.clear();
                true
            }
            _ => true,
        });
    }

    /// Whether this press of `key` (its first, or a repeat) counts.
    fn press(
        &mut self,
        key: Key,
        place: Option<Key>,
        modifiers: Modifiers,
        now: f64,
        typing: Option<Id>,
    ) -> bool {
        let Some(held) = self.held.get_mut(&key) else {
            self.held.insert(key, Held { typing, last: now });
            return true;
        };
        // A key still held from before a field took the keyboard (Space
        // opened the search) doesn't type in it.
        let typing = held.typing == typing && typing.is_some();
        match repeats(key, place, modifiers, typing) {
            Repeats::Never => false,
            Repeats::Freely => true,
            Repeats::Slowly => {
                let again = now - held.last >= UNDO_EVERY - 1e-3 || now < held.last;
                if again {
                    held.last = now;
                }
                again
            }
        }
    }

    /// How long and how far a press may go this frame, and what a button
    /// makes of being let go of.
    fn presses(&mut self, ctx: &Context, events: &mut Vec<Event>) {
        let mut finger_up = None;
        for event in events.iter() {
            if let Event::Touch { phase, pos, .. } = event {
                match phase {
                    egui::TouchPhase::Start => {
                        self.touching = true;
                        self.slow_finger = None;
                    }
                    egui::TouchPhase::End => finger_up = Some(*pos),
                    egui::TouchPhase::Move | egui::TouchPhase::Cancel => {}
                }
            }
        }
        let release = events.iter().position(|e| {
            matches!(
                e,
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                }
            )
        });
        let mut slip = CLICK_SLIP;
        let button = self.button.filter(|_| !self.touching);
        match (button, release) {
            // Held on a button, with nothing else dragged by it (a window
            // is, by a press anywhere on it).
            (Some(_), None) if ctx.dragged_id().is_none() => slip = f32::INFINITY,
            (Some(rect), Some(at)) if ctx.dragged_id().is_none() => {
                if let Some(Event::PointerButton { pos, .. }) = events.get(at) {
                    let pos = *pos;
                    if rect.contains(pos) {
                        // However the hand shook on the way.
                        let mut i = 0;
                        events.retain(|e| {
                            i += 1;
                            i > at || !matches!(e, Event::PointerMoved(_))
                        });
                    } else {
                        // The toolkit looks at moves only.
                        events.insert(at, Event::PointerMoved(pos));
                    }
                }
            }
            _ => {}
        }
        let long = if self.touching {
            FINGER_HOLD
        } else {
            f64::INFINITY
        };
        ctx.options_mut(|o| {
            let input = &mut o.input_options;
            input.max_click_dist = slip;
            input.max_click_duration = long;
            // Double-clicks as forgiving as Windows' standard (the
            // toolkit's is 0.3 s).
            input.max_double_click_delay = crate::DOUBLE_CLICK_SECONDS;
        });
        if let Some(pos) = finger_up {
            // A slow finger on a button that opened nothing: a press.
            let pressed = self
                .slow_finger
                .take()
                .is_some_and(|rect| rect.contains(pos) && !egui::Popup::is_any_open(ctx));
            if pressed {
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                let gone = events.iter().rposition(|e| *e == Event::PointerGone);
                let at = gone.unwrap_or(events.len());
                events.splice(at..at, [button(true), button(false)]);
            }
        }
    }
}

/// The place of `id` if it takes clicks and no drags.
fn button_at(ctx: &Context, id: Id) -> Option<Rect> {
    let response = ctx.read_response(id)?;
    let only_clicks = response.sense.senses_click() && !response.sense.senses_drag();
    (only_clicks && response.enabled()).then_some(response.interact_rect)
}

impl egui::Plugin for Hands {
    fn debug_name(&self) -> &'static str {
        "hands"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let now = input
            .time
            .unwrap_or_else(|| ctx.input(|i| i.time) + f64::from(input.predicted_dt));
        let typing = ctx
            .text_edit_focused()
            .then(|| ctx.memory(|m| m.focused()))
            .flatten();
        self.keys(&mut input.events, now, typing);
        self.presses(ctx, &mut input.events);
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let (pressed, down, touching) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.any_touches(),
            )
        });
        if pressed && down {
            let under = ctx.interaction_snapshot(|s| s.contains_pointer.clone());
            self.button = under.into_iter().find_map(|id| {
                let held = ctx
                    .read_response(id)
                    .is_some_and(|r| r.is_pointer_button_down_on());
                button_at(ctx, id).filter(|_| held)
            });
        } else if !down {
            self.button = None;
        }
        if let Some(id) = ctx.interaction_snapshot(|s| s.long_touched) {
            self.slow_finger = button_at(ctx, id);
        }
        if !touching {
            self.touching = false;
        }
    }
}

#[cfg(test)]
#[path = "hands_tests.rs"]
mod tests;
