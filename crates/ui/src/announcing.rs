//! What the app says by itself, told to screen readers as it is said
//! ([decision 0367](../../../docs/decisions/0367-windows-by-keys.md)): the
//! status bar's note, what is selected, work that takes long, what a script
//! writes.
//!
//! A reader is told once, and only what matters: nothing while something is
//! dragged, nothing more often than it can be heard, and words that differ
//! only by a number once the number stands still. An answer to something a
//! person has just asked for, and a mistake, come at once.

use egui::accesskit::Live;
use egui::{Id, Rect, Sense, Ui, Vec2, WidgetInfo, WidgetType};

/// The least time (seconds) between two things told, and how long a number
/// stands still before it is told.
const APART: f64 = 1.0;
const STILL: f64 = 0.6;
/// How often (seconds) a number that goes on changing is told.
const EVERY: f64 = 10.0;
/// How long (seconds) after a key or a click something is its answer.
pub(crate) const ANSWERS_WITHIN: f64 = 0.5;

/// Something to tell.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct News<'a> {
    /// The words, or nothing.
    pub(crate) words: &'a str,
    /// Whether it comes at once, before what is being read.
    pub(crate) at_once: bool,
    /// Whether it is said anew, though it may be the same words as before.
    pub(crate) again: bool,
}

/// What has been told in one place, and what waits. The words themselves
/// always stand as they are now, for a reader that looks at them: what waits
/// is only that they are told.
#[derive(Debug, Clone, Default, PartialEq)]
struct Teller {
    told: String,
    /// When that was.
    at: f64,
    at_once: bool,
    /// The words that wait, and since when they read so.
    waiting: Option<(String, f64)>,
    /// Whether the same words are to be told again: they are quiet for one
    /// frame, as a reader is only told of changes.
    anew: bool,
    /// Whether anything was ever told: what is there as the app opens is
    /// no news.
    begun: bool,
}

/// `text` without its numbers.
fn without_numbers(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .filter(|c| !c.is_ascii_digit() && *c != '.' && *c != ',')
}

impl Teller {
    /// Takes in the news at `now`, while something is `held` with the mouse
    /// or not. Gives how long until it has to look again, if it does.
    fn hear(&mut self, news: News<'_>, held: bool, now: f64) -> Option<f64> {
        if !self.begun {
            self.begun = true;
            self.told = news.words.to_string();
            // (Told at once, all the same, if something follows.)
            self.at = f64::NEG_INFINITY;
            return None;
        }
        if std::mem::take(&mut self.anew) {
            return None;
        }
        if news.words == self.told && !news.again {
            self.waiting = None;
            return None;
        }
        if news.at_once || news.words.is_empty() {
            self.tell(news, now);
            return None;
        }
        let since = match &self.waiting {
            Some((words, since)) if words == news.words => *since,
            _ => now,
        };
        let number_only = news.words != self.told
            && !self.told.is_empty()
            && without_numbers(news.words).eq(without_numbers(&self.told));
        let due = if number_only {
            (since + STILL).min(self.at + EVERY)
        } else {
            self.at + APART
        };
        if !held && now >= due {
            self.tell(news, now);
            return None;
        }
        self.waiting = Some((news.words.to_string(), since));
        // (Letting go of the mouse draws a frame of its own.)
        (!held).then_some((due - now).max(0.0))
    }

    fn tell(&mut self, news: News<'_>, now: f64) {
        self.anew = news.words == self.told;
        self.told = news.words.to_string();
        self.at = now;
        self.at_once = news.at_once;
        self.waiting = None;
    }

    /// Whether, and how soon, a reader is told of the words as they stand.
    fn live(&self) -> Live {
        let quiet = self.told.is_empty()
            || self.at == f64::NEG_INFINITY
            || self.waiting.is_some()
            || self.anew;
        match self.at_once {
            _ if quiet => Live::Off,
            true => Live::Assertive,
            false => Live::Polite,
        }
    }
}

/// Has the words of `node`, a label that shows them, told as news. `key`
/// says which of the app's places for news it is.
pub(crate) fn tell(ui: &Ui, node: Id, key: &str, news: News<'_>) {
    let ctx = ui.ctx();
    let key = Id::new(("news", key));
    let (held, now) = ctx.input(|i| (i.pointer.any_down(), i.time));
    let mut teller: Teller = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    let wait = teller.hear(news, held, now);
    if let Some(wait) = wait {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait + 0.01));
    } else if teller.anew {
        ctx.request_repaint();
    }
    ctx.accesskit_node_builder(node, |n| n.set_live(teller.live()));
    ctx.data_mut(|d| d.insert_temp(key, teller));
}

/// [`tell`] for words that aren't shown as they are told: a label only
/// screen readers find.
pub(crate) fn tell_unseen(ui: &Ui, key: &str, news: News<'_>) {
    let at = Rect::from_min_size(ui.cursor().min, Vec2::ZERO);
    let told = ui.interact(at, Id::new(("news label", key)), Sense::hover());
    told.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, news.words));
    tell(ui, told.id, key, news);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news(words: &str) -> News<'_> {
        News {
            words,
            at_once: false,
            again: false,
        }
    }

    fn begun(words: &str) -> Teller {
        let mut teller = Teller::default();
        assert_eq!(teller.hear(news(words), false, 0.0), None);
        teller
    }

    #[test]
    fn something_new_is_told_once_and_what_was_there_first_isnt() {
        let mut teller = begun("Hello");
        assert_eq!(teller.live(), Live::Off, "nothing told yet");
        assert_eq!(teller.hear(news("Undone: Move."), false, 5.0), None);
        assert_eq!((teller.told.as_str(), teller.at), ("Undone: Move.", 5.0));
        let before = teller.clone();
        assert_eq!(teller.hear(news("Undone: Move."), false, 9.0), None);
        assert_eq!(teller, before);
    }

    #[test]
    fn nothing_is_told_while_something_is_dragged_and_the_last_after() {
        let mut teller = begun("");
        for i in 0..50 {
            let words = format!("Moved {i} cm");
            let wait = teller.hear(news(&words), true, 1.0 + f64::from(i) * 0.1);
            assert_eq!((wait, teller.live()), (None, Live::Off));
        }
        teller.hear(news("Moved 49 cm"), false, 6.1);
        assert_eq!(teller.told, "Moved 49 cm");
        assert_eq!(teller.live(), Live::Polite);
    }

    #[test]
    fn a_number_is_told_once_it_stands_still_or_now_and_then() {
        let mut teller = begun("");
        teller.hear(news("Unwrap: 1%"), false, 1.0);
        assert_eq!(teller.told, "Unwrap: 1%");
        let mut told = 0;
        for i in 2..=100 {
            let before = teller.told.clone();
            teller.hear(news(&format!("Unwrap: {i}%")), false, f64::from(i) * 0.3);
            told += usize::from(teller.told != before);
        }
        assert_eq!(told, 2, "every ten seconds of thirty");
        let wait = teller.hear(news("Unwrap: 100%"), false, 30.1).unwrap();
        assert!(wait < STILL);
        teller.hear(news("Unwrap: 100%"), false, 30.1 + STILL);
        assert_eq!(teller.told, "Unwrap: 100%");
    }

    #[test]
    fn many_words_in_a_row_are_a_second_apart_and_the_last_is_never_lost() {
        let mut teller = begun("");
        teller.hear(news("One."), false, 1.0);
        assert!(teller.hear(news("Two."), false, 1.1).is_some());
        let wait = teller.hear(news("Three."), false, 1.2).unwrap();
        assert_eq!(teller.told, "One.");
        assert_eq!(teller.hear(news("Three."), false, 1.2 + wait), None);
        assert_eq!(teller.told, "Three.");
    }

    #[test]
    fn a_mistake_comes_at_once_even_in_a_drag() {
        let mut teller = begun("");
        teller.hear(news("One."), false, 1.0);
        let mistake = News {
            at_once: true,
            ..news("Couldn't save.")
        };
        assert_eq!(teller.hear(mistake, true, 1.1), None);
        assert_eq!(
            (teller.told.as_str(), teller.at_once),
            ("Couldn't save.", true)
        );
    }

    #[test]
    fn the_same_words_said_again_are_news_again() {
        let mut teller = begun("");
        let said = News {
            at_once: true,
            ..news("Nothing selected.")
        };
        teller.hear(said, false, 1.0);
        assert_eq!(teller.live(), Live::Assertive);
        let again = News {
            again: true,
            ..said
        };
        teller.hear(again, false, 3.0);
        assert_eq!(teller.live(), Live::Off, "for one frame");
        teller.hear(said, false, 3.02);
        assert_eq!(teller.live(), Live::Assertive);
        teller.hear(said, false, 3.04);
        assert_eq!(teller.live(), Live::Assertive);
    }

    #[test]
    fn nothing_left_to_say_is_not_told() {
        let mut teller = begun("");
        teller.hear(news("One."), false, 1.0);
        teller.hear(news(""), false, 1.1);
        assert_eq!(teller.told, "");
        // The same as before that is new again.
        teller.hear(news("One."), false, 3.0);
        assert_eq!(teller.told, "One.");
    }
}
