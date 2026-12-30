//! That long work has ended ([decision 0368](../../../../docs/decisions/0368-nothing-lost.md)):
//! somebody who waits minutes for a bake looks elsewhere meanwhile, and the
//! word that it is done was one grey line which the next one wrote over.
//! After work of more than ten seconds that line stays until it has been in
//! sight, in whichever tab is in use, and the window's button in the taskbar
//! is lit once if the window isn't in front.

use super::Workbench;
use crate::text::tr;
use egui::{UserAttentionType, ViewportCommand};
use std::time::{Duration, Instant};

/// Work shorter than this is waited for: its end is seen.
const LONG: Duration = Duration::from_secs(10);

/// How long (seconds) the word stays in front, with the window in front,
/// before the next note may take its place.
const IN_SIGHT: f64 = 3.0;

/// The work being watched, and the word that some ended.
#[derive(Debug, Clone)]
pub(super) struct Finished {
    /// What is under way, and since when.
    work: Option<(String, Instant)>,
    /// It has ended: what it came to is said within a frame.
    ending: bool,
    /// The note while it was under way: another one is what it came to.
    note: Option<String>,
    /// The word that work has ended, until it is seen.
    pub(super) words: Option<String>,
    /// Since when it has been in sight.
    seen_since: Option<f64>,
    /// What counts as long, shorter in tests.
    long: Duration,
}

impl Default for Finished {
    fn default() -> Self {
        Self {
            work: None,
            ending: false,
            note: None,
            words: None,
            seen_since: None,
            long: LONG,
        }
    }
}

impl Workbench {
    /// What takes long now, in words, if anything does.
    fn work_under_way(&self) -> Option<String> {
        if let Some(name) = self.long_work.doing() {
            return Some(name);
        }
        if let Some(work) = self.file_work() {
            return Some(work.doing().trim_end_matches('…').to_string());
        }
        if self.bakes.is_baking() || self.still_baking_to_files() {
            return Some(tr("Baking").to_string());
        }
        self.scripts.running.as_ref().map(|run| run.name.clone())
    }

    /// Each frame, for every tab, shown or not, and while the window is
    /// hidden: notices when work that took long has ended.
    pub(crate) fn watch_long_work(&mut self, ctx: &egui::Context) {
        if let Some(name) = self.work_under_way() {
            let since = self.finished.work.take().map_or_else(Instant::now, |w| w.1);
            self.finished.work = Some((name, since));
            self.finished.ending = false;
            self.finished.note.clone_from(&self.note);
            return;
        }
        let Some((name, since)) = self.finished.work.take() else {
            return;
        };
        if since.elapsed() < self.finished.long {
            return;
        }
        if !std::mem::replace(&mut self.finished.ending, true) {
            self.finished.work = Some((name, since));
            ctx.request_repaint();
            return;
        }
        self.finished.ending = false;
        let came_to = self
            .note
            .clone()
            .filter(|_| self.note != self.finished.note);
        self.finished.words = Some(came_to.unwrap_or_else(|| crate::trf!("{}: done.", name)));
        self.finished.seen_since = None;
        if !ctx.input(|i| i.focused) {
            let once = ViewportCommand::RequestUserAttention(UserAttentionType::Informational);
            ctx.send_viewport_cmd(once);
        }
        ctx.request_repaint();
    }

    /// The word that work has ended in this tab, for the one in use to say.
    pub(crate) fn take_ended_work(&mut self) -> Option<String> {
        self.finished.words.take()
    }

    /// Says what ended in another tab, until it is seen.
    pub(crate) fn keep_ended_work(&mut self, words: String) {
        self.finished.words = Some(words);
        self.finished.seen_since = None;
    }

    /// Whether the word that work has ended stands in the status bar now, in
    /// place of any later note but one about a mistake. Counts how long it
    /// has been in sight.
    pub(super) fn ended_work_stands(&mut self, ctx: &egui::Context) -> bool {
        if self.finished.words.is_none() || (self.note.is_some() && self.mistake == self.note) {
            return false;
        }
        let (focused, now) = ctx.input(|i| (i.focused, i.time));
        if !focused {
            self.finished.seen_since = None;
            return true;
        }
        let since = *self.finished.seen_since.get_or_insert(now);
        let left = IN_SIGHT - (now - since);
        if left <= 0.0 {
            // Seen. It goes on standing until there is something else.
            let words = self.finished.words.take();
            if self.note.is_none() || self.note == self.finished.note {
                self.note = words;
            }
            return false;
        }
        ctx.request_repaint_after(Duration::from_secs_f64(left));
        true
    }

    /// Has any work count as long, for tests.
    #[cfg(test)]
    pub(crate) fn all_work_is_long(&mut self) {
        self.finished.long = Duration::ZERO;
    }
}

#[cfg(test)]
#[path = "finished_tests.rs"]
mod tests;
