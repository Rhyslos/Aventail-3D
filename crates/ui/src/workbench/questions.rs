//! While a question waits for an answer, keys answer it and nothing else
//! (the December 2026 review found Delete, Ctrl + V and Ctrl + N still
//! working behind several of them).
//!
//! Rather than every key handler asking whether some question is open,
//! the keys pressed are put aside for as long as the window behind is
//! dealt with, and given back just before the questions are drawn. A new
//! question only has to be named in [`Workbench::question_open`].

use super::Workbench;
use egui::{Context, Event, Key};
use std::collections::HashSet;

/// The keys pressed and typed this frame, put aside.
#[derive(Debug, Default)]
pub(super) struct HeldKeys {
    events: Vec<Event>,
    down: HashSet<Key>,
}

/// Whether `event` comes from the keyboard.
fn from_keyboard(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::Text(_)
            | Event::Ime(_)
            | Event::Copy
            | Event::Cut
            | Event::Paste(_)
    )
}

impl HeldKeys {
    /// Puts this frame's keys aside.
    fn take(ctx: &Context) -> Self {
        ctx.input_mut(|i| {
            let (events, rest) = std::mem::take(&mut i.events)
                .into_iter()
                .partition(from_keyboard);
            i.events = rest;
            Self {
                events,
                down: std::mem::take(&mut i.keys_down),
            }
        })
    }

    /// Gives the keys back. Once: the second time does nothing.
    pub(super) fn give_back(&mut self, ctx: &Context) {
        let held = std::mem::take(self);
        if held.events.is_empty() && held.down.is_empty() {
            return;
        }
        ctx.input_mut(|i| {
            i.events.extend(held.events);
            i.keys_down.extend(held.down);
        });
    }
}

impl Workbench {
    /// Whether a question waits for an answer: every window drawn over a
    /// dimmed app, and the tabs' list of unsaved projects.
    pub(super) fn question_open(&self) -> bool {
        self.tabs_asking
            || self.file.asking.is_some()
            || self.file.changed.is_some()
            || self.dissolve_question.is_some()
            || self.paint_layers.asks_to_merge()
            || self.material_name_taken.is_some()
            || self.unwrap_history.asking.is_some()
            || self.sculpting.asking.is_some()
            || self.sculpting.remeshing.asking.is_some()
            || self.path_entry.is_some()
            || self.is_asking_to_recover()
            || self.update_window_shown()
            || self.scripts.asking()
    }

    /// The keys to put aside this frame: all of them while a question is
    /// open, otherwise none.
    pub(super) fn keys_for_questions(&self, ctx: &Context) -> HeldKeys {
        if self.question_open() {
            HeldKeys::take(ctx)
        } else {
            HeldKeys::default()
        }
    }

    /// The tabs are asking about unsaved changes in several projects
    /// (decision 0266), over this one.
    pub(crate) fn set_tabs_asking(&mut self, asking: bool) {
        self.tabs_asking = asking;
    }
}
