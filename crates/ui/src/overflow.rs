//! What has no room on a bar ([decision
//! 0370](../../../docs/decisions/0370-bars-that-fit.md)).
//!
//! With a larger interface or a smaller window a bar has less room than its
//! buttons need. Nothing is cut off then: the buttons used least go into a
//! list behind a **»** button at the bar's end, in the order they have on
//! the bar.
//!
//! - [`fitting`] says which things of a bar have room, by how wide they are
//!   and how much they are used.
//! - [`more`] draws the » button and the list it opens.
//! - [`menus`] draws a row of menus, the last ones inside » when they don't
//!   fit; whatever stands in such a row asks [`has_room`] first
//!   ([`crate::dialog::menu`] does).
//! - [`WordBar`] is a bar of words, which takes a second line instead.

use crate::focus::{InSight, When, WithKeys};
use crate::text::tr;
use crate::theme;
use egui::{Rect, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType, vec2};

/// The accessible name of a bar's » button.
pub(crate) const MORE_LABEL: &str = crate::text!("More buttons");
/// The accessible name of a menu line's » button.
pub(crate) const MORE_MENUS_LABEL: &str = crate::text!("More menus");

/// How much something on a bar is used: what goes into » last. Nothing of
/// [`Use::Always`] ever does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Use {
    /// What is in use now, and the way to everything else.
    Always,
    Often,
    Sometimes,
    Seldom,
}

/// Which of `things` (how long each is, with the gap after it, and how much
/// it is used) have a place on a bar `room` long. When all do, there is no »
/// button; otherwise `more` is kept for it, and those used least go first,
/// from the bar's end.
pub(crate) fn fitting(things: &[(f32, Use)], room: f32, more: f32) -> Vec<bool> {
    let mut shown = vec![true; things.len()];
    let mut long: f32 = things.iter().map(|(long, _)| long).sum();
    // (Half a point is only rounding.)
    if long <= room + 0.5 {
        return shown;
    }
    let mut last: Vec<usize> = (0..things.len())
        .filter(|i| things[*i].1 != Use::Always)
        .collect();
    last.sort_by_key(|i| std::cmp::Reverse((things[*i].1, *i)));
    for i in last {
        if long <= room - more + 0.5 {
            break;
        }
        shown[i] = false;
        long -= things[i].0;
    }
    shown
}

/// How tall a list opened from a bar may be, in points.
fn list_room(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().height() - 40.0).max(80.0)
}

/// The » button of a bar, `size` large, called `label`, and while it is open
/// the list of the rest, drawn by `add`. Gives back what `add` did.
pub(crate) fn more<R>(
    ui: &mut Ui,
    size: Vec2,
    label: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    more_at(ui, (rect, response), label, sign, add)
}

/// [`more`] for a bar that lays its buttons out itself: the button's place
/// and answer are given, and `picture` draws what is on it.
pub(crate) fn more_at<R>(
    ui: &Ui,
    (rect, response): (Rect, egui::Response),
    label: &str,
    picture: impl FnOnce(&egui::Painter, Rect),
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    crate::focus::tell_menu(&response);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if response.hovered() || open {
        ui.painter().rect_filled(rect, 5.0, theme::HOVER);
    }
    picture(ui.painter(), rect);
    let response = response.on_hover_text(label);
    let room = list_room(ui);
    egui::Popup::menu(&response)
        .gap(4.0)
        .style(crate::dialog::menu_style)
        .info(egui::UiStackInfo::new(egui::UiKind::Menu).with_tag_value(
            egui::containers::menu::MenuConfig::MENU_CONFIG_TAG,
            crate::dialog::menu_config(),
        ))
        .show_with_keys(|ui| {
            ui.set_max_height(room);
            egui::ScrollArea::vertical()
                .max_height(room)
                .show_in_sight(ui, |ui| {
                    ui.set_min_width(crate::dialog::MENU_WIDTH);
                    add(ui)
                })
                .inner
        })
        .map(|shown| shown.inner)
}

/// The sign » in the middle of `rect`.
pub(crate) fn sign(painter: &egui::Painter, rect: Rect) {
    for x in [-4.0, 1.0] {
        let tip = rect.center() + vec2(x + 3.5, 0.0);
        painter.line(
            vec![tip + vec2(-3.5, -4.0), tip, tip + vec2(-3.5, 4.0)],
            Stroke::new(1.5, theme::TEXT),
        );
    }
}

/// A bar's button as an entry of the list behind »: its name, with its
/// picture before it, drawn by `picture`. `ready` has why it can't be used
/// now, if it can't; `on` is whether it is on, for one that can be.
pub(crate) fn entry(
    ui: &mut Ui,
    name: &str,
    ready: Result<(), &str>,
    on: Option<bool>,
    picture: impl FnOnce(&egui::Painter, Rect),
) -> egui::Response {
    let lit = on == Some(true);
    let button = egui::Button::selectable(lit, format!("       {name}"));
    let response = ui.add_when(ready.is_ok(), ready.err().unwrap_or_default(), button);
    response.widget_info(|| match on {
        Some(on) => WidgetInfo::selected(WidgetType::Button, ready.is_ok(), on, name),
        None => WidgetInfo::labeled(WidgetType::Button, ready.is_ok(), name),
    });
    let middle = response.rect.left_center() + vec2(15.0, 0.0);
    picture(
        ui.painter(),
        Rect::from_center_size(middle, Vec2::splat(16.0)),
    );
    response
}

/// What is known of a row of menus from the last time it was drawn, kept
/// under its own id.
#[derive(Debug, Clone, Default)]
struct Known {
    /// How wide each is, the gap after it included.
    wide: Vec<f32>,
}

/// A row of menus being drawn, kept under its `Ui`'s id while it is.
#[derive(Debug, Clone, Default)]
struct Row {
    /// How many come before the next one.
    at: usize,
    /// How many have room on the line.
    shown: usize,
    /// Whether the rest is being drawn, in the list behind ».
    rest: bool,
    wide: Vec<f32>,
}

fn row_id(ui: &Ui) -> egui::Id {
    ui.id().with("a row of menus")
}

/// Whether the next thing of a row of menus, `wide` without its gap, is
/// drawn here: on the line if it has room there, or in the list behind » if
/// it has none. Always, where there is no such row. Called once for each.
pub(crate) fn has_room(ui: &Ui, wide: f32) -> bool {
    let gap = ui.spacing().item_spacing.x;
    ui.data_mut(|d| {
        let Some(mut row) = d.get_temp::<Row>(row_id(ui)) else {
            return true;
        };
        let here = (row.at < row.shown) != row.rest;
        row.at += 1;
        row.wide.push(wide + gap);
        d.insert_temp(row_id(ui), row);
        here
    })
}

/// How wide a menu's name is on a menu line.
pub(crate) fn menu_width(ui: &Ui, title: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = ui
        .painter()
        .layout_no_wrap(title.to_string(), font, theme::TEXT);
    words.size().x + 2.0 * ui.spacing().button_padding.x
}

/// How wide the » of a row of menus is, with its gap.
pub(crate) const MORE_WIDTH: f32 = 26.0;

/// Draws a row of menus in `ui`, `room` wide: `add` draws them all, and is
/// called once more for the list behind » when some have no room (whatever
/// isn't a [`crate::dialog::menu`] asks [`has_room`]). The first one always
/// stands on the line. Returns how wide they came out.
pub(crate) fn menus(ui: &mut Ui, room: f32, mut add: impl FnMut(&mut Ui)) -> f32 {
    let id = row_id(ui);
    let known_id = id.with("known");
    let known: Known = ui.data(|d| d.get_temp(known_id)).unwrap_or_default();
    let used: Vec<(f32, Use)> = known
        .wide
        .iter()
        .enumerate()
        .map(|(i, wide)| (*wide, if i == 0 { Use::Always } else { Use::Often }))
        .collect();
    let gap = ui.spacing().item_spacing.x;
    let shown = match used.is_empty() {
        true => usize::MAX,
        false => match fitting(&used, room + gap, MORE_WIDTH) {
            all if all.iter().all(|s| *s) => usize::MAX,
            some => some.iter().filter(|s| **s).count(),
        },
    };
    let left = ui.cursor().left();
    let begin = |ui: &Ui, rest: bool| {
        let row = Row {
            shown,
            rest,
            ..Row::default()
        };
        ui.data_mut(|d| d.insert_temp(row_id(ui), row));
    };
    let end = |ui: &Ui| ui.data_mut(|d| d.remove_temp::<Row>(row_id(ui)));
    begin(ui, false);
    add(ui);
    let wide = end(ui).map(|row| row.wide).unwrap_or_default();
    if shown != usize::MAX {
        let size = vec2(MORE_WIDTH - gap, 20.0);
        more(ui, size, tr(MORE_MENUS_LABEL), |ui| {
            begin(ui, true);
            add(ui);
            end(ui);
        });
    }
    let same = wide.len() == known.wide.len()
        && wide
            .iter()
            .zip(&known.wide)
            .all(|(a, b)| (a - b).abs() < 0.1);
    if !same {
        // The first time, or another menu came: once more, now that it is
        // known how wide they are.
        ui.data_mut(|d| d.insert_temp(known_id, Known { wide }));
        ui.ctx().request_discard("a row of menus");
    }
    ui.cursor().left() - left - gap
}

/// The bar of words `id` across the top of a panel, whose words don't get
/// shorter and have no pictures to be known by: where they don't fit one
/// line, they take a second.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WordBar {
    id: egui::Id,
    /// How tall one line is.
    line: f32,
    /// The whole bar.
    pub(crate) rect: Rect,
    /// Whether its words have room on one line.
    pub(crate) one_line: bool,
}

/// What is kept of a [`WordBar`].
#[derive(Debug, Clone, Copy, Default)]
struct WordsKnown {
    /// The widest it was seen to be too narrow for one line.
    too_narrow: f32,
    /// How tall it was with more lines.
    tall: f32,
}

impl WordBar {
    /// The bar across the top of `panel`, as far as is known before it is
    /// drawn.
    pub(crate) fn across(ui: &Ui, id: &str, panel: Rect, line: f32) -> Self {
        let id = ui.id().with(("a bar of words", id));
        let known: WordsKnown = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let one_line = panel.width() > known.too_narrow + 0.5;
        let tall = if one_line { line } else { known.tall.max(line) };
        Self {
            id,
            line,
            rect: Rect::from_min_size(panel.min, vec2(panel.width(), tall)),
            one_line,
        }
    }

    /// Draws the words with `add`, side by side or on more lines, and has
    /// them drawn again if one line was too short (`add` says so too, where
    /// it lays some of them out from the right).
    pub(crate) fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> bool) {
        ui.painter().rect_filled(self.rect, 0.0, theme::HEADER);
        let inner = self.rect.shrink2(vec2(8.0, 3.0));
        let layout = match self.one_line {
            true => egui::Layout::left_to_right(egui::Align::Center),
            false => egui::Layout::top_down(egui::Align::Min),
        };
        let mut words = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(layout));
        let (fitted, used) = if self.one_line {
            let fitted = crate::focus::one_stop(&mut words, "bar", add);
            (fitted, words.min_rect())
        } else {
            words.spacing_mut().interact_size.y = self.line - 6.0;
            words.spacing_mut().item_spacing.y = 4.0;
            let lines = words.horizontal_wrapped(|ui| crate::focus::one_stop(ui, "bar", add));
            (lines.inner, lines.response.rect)
        };
        let mut known: WordsKnown = ui.data(|d| d.get_temp(self.id)).unwrap_or_default();
        if self.one_line {
            if fitted && used.right() <= inner.right() + 0.5 {
                return;
            }
            known.too_narrow = self.rect.width();
        } else {
            let tall = (used.bottom() - inner.top() + 6.0).max(self.line).ceil();
            if (tall - self.rect.height()).abs() <= 0.5 {
                return;
            }
            known.tall = tall;
        }
        ui.data_mut(|d| d.insert_temp(self.id, known));
        ui.ctx().request_discard("a bar of words");
    }
}

#[cfg(test)]
#[path = "overflow_tests.rs"]
mod tests;
