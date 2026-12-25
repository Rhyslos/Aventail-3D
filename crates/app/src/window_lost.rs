//! The graphics card lost while the app runs: a driver updated or reset, a
//! laptop changing cards, a remote session taking over the screen.
//!
//! Everything the app had on the card is gone then, and eframe can't take
//! up another one: a window keeps the card it opened with. But it can open
//! one window after another, so the lost window closes and another opens,
//! with a card found anew. The app itself (every tab with its undo steps,
//! a save under way, the backups) is kept outside the window ([`super::Slot`])
//! and goes on in the new one, which uploads everything again as it draws.
//! A card that keeps being lost is given up on ([`Losses`]): the unsaved
//! work is written as emergency copies, which the next start offers back,
//! and the app says so and ends.

use super::App;
use crate::branding;
use crate::emergency::HOOK_WAIT;
use render::Trouble;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use words::{tr, trf};

/// Losses this close together count as one trouble.
const TOGETHER: Duration = Duration::from_secs(120);
/// How long to wait before opening the window again after the first loss,
/// the second and so on: a driver being updated is away for some seconds.
/// One more loss than there are waits here is given up on.
const WAITS: [Duration; 4] = [
    Duration::from_millis(200),
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(6),
];

/// The card's losses lately.
#[derive(Debug, Default)]
pub(super) struct Losses(VecDeque<Instant>);

impl Losses {
    /// The card was lost (again) at `now`. How long to wait before trying
    /// another window, or `None` if it has been too often.
    pub(super) fn another(&mut self, now: Instant) -> Option<Duration> {
        self.0
            .retain(|then| now.saturating_duration_since(*then) < TOGETHER);
        let wait = WAITS.get(self.0.len()).copied();
        self.0.push_back(now);
        wait
    }
}

/// Listens for trouble on the graphics card of the window `cc` makes.
pub(super) fn listen(cc: &eframe::CreationContext<'_>) -> Option<Arc<Trouble>> {
    cc.wgpu_render_state
        .as_ref()
        .map(|gpu| Trouble::listen(&gpu.device))
}

impl App {
    /// Whether the window's graphics card is lost.
    pub(super) fn card_lost(&self) -> bool {
        self.trouble.as_ref().is_some_and(|trouble| trouble.lost())
    }

    /// Whether the app goes on in another window once this one has closed:
    /// its card was lost, and the person hadn't closed the app.
    pub(super) fn wants_another_window(&self) -> bool {
        self.card_lost() && !self.closing
    }

    /// Goes on in the new window `cc` makes, in place of one whose card
    /// was lost.
    pub(super) fn go_on(&mut self, cc: &eframe::CreationContext<'_>) {
        self.trouble = listen(cc);
        self.parts.draw_on(cc.wgpu_render_state.clone());
        self.tabs.move_to_a_new_window();
        // What belonged to the window itself is asked for again.
        self.title = String::new();
        self.tablet = crate::tablet::Tablet::default();
        self.refusal_said = false;
        self.tabs.active_mut().set_note(
            tr(
                "The graphics card stopped answering (its driver was updated or restarted, \
                 perhaps), so the window was opened again. Nothing is lost.",
            )
            .to_string(),
        );
    }

    /// The card is lost again and again: writes what is unsaved as
    /// emergency copies and returns what to tell the person before the app
    /// ends.
    pub(super) fn give_up(&mut self) -> String {
        // A save under way is finished first.
        let workbench = self.tabs.get_or_active_mut(self.files_tab);
        self.files.finish(workbench);
        let unsaved = self
            .tabs
            .iter_mut()
            .filter(|(_, workbench)| workbench.has_unsaved_changes())
            .count();
        let rescued = self.parts.rescue(&mut self.tabs, HOOK_WAIT).len();
        gave_up(unsaved, rescued)
    }

    /// Says once what the graphics card refused, instead of ending the
    /// app: a view may look wrong, the project is as it was.
    pub(super) fn say_what_was_refused(&mut self) {
        let Some(what) = self.trouble.as_ref().and_then(|t| t.take_refused()) else {
            return;
        };
        if std::mem::replace(&mut self.refusal_said, true) {
            return;
        }
        let note = trf!(
            "The graphics card refused something, so a view may look wrong. Your project isn't \
             harmed. Please report this: {}",
            what.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        crate::emergency::say(&note);
        self.tabs.active_mut().set_note(note);
    }
}

/// What to say when the card is given up on, with `unsaved` tabs of
/// unsaved work of which `rescued` were written as emergency copies.
fn gave_up(unsaved: usize, rescued: usize) -> String {
    let why = trf!(
        "The graphics card keeps stopping, so {} had to close. Restarting the computer or \
         updating the graphics driver usually helps.",
        branding::APP_NAME
    );
    let work = if unsaved == 0 {
        tr("Everything was saved.")
    } else if rescued >= unsaved {
        tr("Your unsaved work was kept, and the next start offers it back.")
    } else {
        tr(
            "Not all of your unsaved work could be kept. The next start offers back what was, \
             and the backup copies made while you worked.",
        )
    };
    [why.as_str(), work].join(" ")
}

/// For the window test, in builds made for testing only: loses the card
/// when the file named by `LOSE_GRAPHICS_FILE` appears, and deletes it;
/// `late` in the frame, when only eframe's own drawing is left to stumble
/// over it, for the same name with `-late` after it.
#[cfg(debug_assertions)]
pub(super) fn lose_the_card_when_told(frame: &eframe::Frame, late: bool) {
    let Some(mut file) = std::env::var_os("LOSE_GRAPHICS_FILE") else {
        return;
    };
    if late {
        file.push("-late");
    }
    if std::fs::remove_file(file).is_ok()
        && let Some(gpu) = frame.wgpu_render_state()
    {
        gpu.device.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_lost_now_and_then_is_always_tried_again() {
        let mut losses = Losses::default();
        let start = Instant::now();
        for hour in 0..50 {
            let now = start + Duration::from_secs(3_600 * hour);
            assert_eq!(losses.another(now), Some(WAITS[0]));
        }
    }

    #[test]
    fn a_card_lost_again_and_again_is_waited_for_longer_and_then_given_up() {
        let mut losses = Losses::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let waits: Vec<_> = (0..6).map(|i| losses.another(at(i))).collect();
        assert_eq!(waits[..4], WAITS.map(Some));
        assert_eq!(waits[4..], [None, None]);
        // Quiet for a while: tried again.
        assert_eq!(losses.another(at(500)), Some(WAITS[0]));
    }

    #[test]
    fn giving_up_says_what_became_of_the_work() {
        assert!(gave_up(0, 0).ends_with("Everything was saved."));
        assert!(gave_up(2, 2).contains("the next start offers it back"));
        assert!(gave_up(2, 1).contains("Not all of your unsaved work"));
        assert!(gave_up(1, 1).contains(branding::APP_NAME));
    }
}
