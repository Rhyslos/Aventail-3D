//! The status bar's two texts side by side: what is selected on the left,
//! the latest note (or how to move the view) on the right. When both don't
//! fit, each is cut short with "…" and shows in full when the mouse rests
//! on it, so a long note never runs over the text beside it.
//!
//! Both are told to screen readers as they change ([`crate::announcing`]):
//! the note as it stands, what is selected in fewer words.

use crate::announcing::{self, News};
use crate::text::tr;
use egui::{Label, RichText, TextStyle, Ui, WidgetText};

/// The gap kept between the two texts, in points.
const GAP: f32 = 24.0;
/// The share of the bar a long note may take when both are too long: the
/// note says what just happened, so it gets the larger part.
const NOTE_SHARE: f32 = 0.6;

/// How wide `text` would be on one line.
fn width_of(ui: &Ui, text: &WidgetText) -> f32 {
    text.clone()
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size()
        .x
}

/// How much room each text gets, as (left, note), from their own widths
/// and the bar's `full` width: each its own width when both fit; when they
/// don't, the note keeps what it needs up to [`NOTE_SHARE`] of the bar
/// (more if the left text is short), and the left text the rest.
pub(super) fn shares(full: f32, left: f32, note: f32) -> (f32, f32) {
    let room = (full - GAP).max(0.0);
    if left + note <= room {
        return (left, note);
    }
    let note_room = note.min((room * NOTE_SHARE).max(room - left)).max(0.0);
    ((room - note_room).max(0.0), note_room)
}

/// What the note and the scene were, to tell a new note from an old one,
/// and an answer from other news.
#[derive(Debug, Clone, Default)]
pub(super) struct NoteSeen {
    /// Where the note's words are kept: they are elsewhere when the same
    /// ones are said again.
    place: Option<usize>,
    /// When that last changed.
    changed: f64,
    /// When a key or a mouse button was last used, and how the scene was
    /// before.
    asked: f64,
    scene_before: u64,
    /// How the scene was last frame.
    scene: u64,
}

impl NoteSeen {
    /// The news in `note` at `now`: whether the same words are said anew, and
    /// whether they come at once, as the answer to a key or a click (`used`
    /// this frame) that changed nothing in the `scene`: "Nothing selected."
    pub(super) fn look(
        &mut self,
        note: Option<&str>,
        scene: u64,
        used: bool,
        now: f64,
    ) -> (bool, bool) {
        if used {
            self.asked = now;
            self.scene_before = self.scene;
        }
        self.scene = scene;
        let place = note.map(|n| n.as_ptr() as usize);
        // (A note set anew every frame of something isn't said anew.)
        let new = place != self.place;
        let again = new && note.is_some() && now - self.changed > announcing::ANSWERS_WITHIN;
        if new {
            self.place = place;
            self.changed = now;
        }
        let answers = now - self.asked <= announcing::ANSWERS_WITHIN;
        (again, answers && scene == self.scene_before)
    }
}

/// Draws `left` on the left of the bar and `note` on its right (with a
/// turning wheel before it when `busy`), each cut short if need be, and at
/// the far right the button `back`, if there is something to bring back.
/// `reader` is what screen readers are told instead of the left text, what
/// more there is to it, and the news in the note. Whether the button was
/// pressed.
pub(super) fn two_sides(
    ui: &mut Ui,
    left: String,
    note: String,
    (short, about, news): (&str, &str, News<'_>),
    busy: bool,
    back: Option<&str>,
) -> bool {
    let left = WidgetText::from(left);
    let note = WidgetText::from(RichText::new(note).weak());
    let wheel = if busy { 12.0 + GAP / 2.0 } else { 0.0 };
    // The button whole, up to a third of the bar.
    let button = back.map_or(0.0, |words| {
        let padding = ui.spacing().button_padding.x * 2.0 + GAP / 2.0;
        (width_of(ui, &WidgetText::from(words)) + padding).min(ui.available_width() / 3.0)
    });
    let full = (ui.available_width() - wheel - button).max(0.0);
    let (left_room, note_room) = shares(full, width_of(ui, &left), width_of(ui, &note));
    let height = ui.available_height();
    ui.allocate_ui_with_layout(
        egui::vec2(left_room, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_max_width(left_room);
            let left = ui.add(Label::new(left).truncate());
            ui.ctx().accesskit_node_builder(left.id, |node| {
                node.set_value(short);
                node.set_description(about);
            });
            let news = News {
                words: short,
                at_once: false,
                again: false,
            };
            announcing::tell(ui, left.id, "selected", news);
        },
    );
    let mut pressed = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if let Some(words) = back {
            pressed = ui
                .scope(|ui| {
                    ui.set_max_width(button);
                    ui.add(egui::Button::new(words).truncate())
                        .on_hover_text(tr("Deleted by mistake? This puts it back where it was"))
                        .clicked()
                })
                .inner;
        }
        ui.allocate_ui_with_layout(
            egui::vec2(note_room, height),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.set_max_width(note_room);
                let note = ui.add(Label::new(note).truncate());
                announcing::tell(ui, note.id, "note", news);
            },
        );
        // A turning wheel while a save or export is done on another
        // thread (decision 0163).
        if busy {
            ui.add(egui::Spinner::new().size(12.0));
        }
    });
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_texts_keep_their_width_when_they_fit() {
        assert_eq!(shares(1000.0, 300.0, 400.0), (300.0, 400.0));
    }

    #[test]
    fn a_long_note_takes_the_room_the_left_text_leaves() {
        // A short left text: the note gets the rest of the bar.
        let (left, note) = shares(1000.0, 200.0, 2000.0);
        assert_eq!(left, 200.0);
        assert_eq!(note, 1000.0 - GAP - 200.0);
        // Both long: the note gets its larger share, and they never
        // overlap.
        let (left, note) = shares(1000.0, 900.0, 2000.0);
        assert!((note - (1000.0 - GAP) * NOTE_SHARE).abs() < 1e-3);
        assert!(left + note <= 1000.0 - GAP + 1e-3);
        // A short note keeps its width; the left text is cut.
        let (left, note) = shares(1000.0, 1500.0, 100.0);
        assert_eq!(note, 100.0);
        assert!((left - (1000.0 - GAP - 100.0)).abs() < 1e-3);
    }

    #[test]
    fn an_answer_that_changed_nothing_comes_at_once_and_again() {
        let mut seen = NoteSeen::default();
        let words = "Nothing selected.".to_string();
        assert_eq!(seen.look(None, 1, false, 1.0), (false, false));
        // A key was pressed, and nothing came of it.
        assert_eq!(seen.look(Some(&words), 1, true, 2.0), (true, true));
        assert_eq!(seen.look(Some(&words), 1, false, 2.1), (false, true));
        assert_eq!(seen.look(Some(&words), 1, false, 9.0), (false, false));
        // The same again.
        let anew = words.clone();
        assert_eq!(seen.look(Some(&anew), 1, true, 10.0), (true, true));
        // A key that did something: no hurry.
        let done = "Undone: Move.".to_string();
        assert_eq!(seen.look(Some(&done), 2, true, 12.0), (true, false));
    }

    #[test]
    fn a_note_set_every_frame_is_one_note() {
        let mut seen = NoteSeen::default();
        let mut again = 0;
        for i in 0..100 {
            let words = "Drawing a box.".to_string();
            let (anew, _) = seen.look(Some(&words), 1, false, 1.0 + f64::from(i) * 0.016);
            again += usize::from(anew);
            // Kept until the next has its place.
            std::mem::forget(words);
        }
        assert_eq!(again, 1);
    }

    #[test]
    fn a_tiny_bar_gives_nothing_below_zero() {
        let (left, note) = shares(10.0, 300.0, 400.0);
        assert!(left >= 0.0 && note >= 0.0);
    }
}
