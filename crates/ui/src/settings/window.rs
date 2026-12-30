//! The Settings window ([decision 0364](../../../../docs/decisions/0364-the-settings-window.md)):
//! the pages in their groups in a side list, a field that searches all of
//! them, and the rows, each drawn from its description alone
//! ([`super::rows`]). Changes apply at once and are undone one by one.
//!
//! It works on a copy of the settings ([`SettingsWindow::show`]); the
//! workbench puts what changed in it everywhere.

mod bars;
mod page;
mod pieces;
mod row;

use super::pages::{self, Extra, Page, PageOf, SectionOf, interface};
use super::restoring::{EVERYTHING_BACK, Ticks};
use super::rows::{Row, TARGET};
use super::searching::{Query, nearest};
use super::this_project;
use crate::dialog;
use crate::placed_window::{PlacedWindow, TITLE_HEIGHT};
use crate::text::tr;
use crate::theme;
use config::Settings;
use egui::{
    Align, Align2, Color32, Context, CursorIcon, FontId, Id, Key, Layout, Modifiers, Popup, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};
#[cfg(test)]
pub(in crate::settings) use pieces::group_heading_colour;
use pieces::*;
use std::path::{Path, PathBuf};

/// The window's title.
pub(crate) const SETTINGS_TITLE: &str = crate::text!("Settings");
/// The search field's name and hint.
pub(crate) const SEARCH: &str = crate::text!("Search settings");
/// The switch for showing only what isn't standard.
pub(crate) const CHANGED: &str = crate::text!("Changed");
/// One setting back to standard.
pub(crate) const BACK: &str = crate::text!("Back to standard");
/// A page back to standard.
pub(crate) const PAGE_BACK: &str = crate::text!("This page back to standard");
/// What the button that takes the last change back is called, for screen
/// readers.
pub(crate) const UNDO: &str = crate::text!("Undo the last change here");

/// Its size until a person chooses another.
const STANDARD: Vec2 = vec2(860.0, 640.0);
/// The least it is made.
const LEAST: Vec2 = vec2(420.0, 320.0);
/// How tall its foot is.
const FOOT: f32 = 52.0;
/// The side list folds into one button where the window is narrower.
const FOLDS_UNDER: f32 = 660.0;
/// A name goes above its control where the page is narrower.
const STACKS_UNDER: f32 = 480.0;
/// The space left of the names, where the dots are.
const GUTTER: f32 = 22.0;
/// How long a setting gone to is lit, in seconds.
const LIT_FOR: f64 = 1.6;
/// How long a change to a number has to go on before the window turns nearly
/// clear, and how long it stays so after an arrow key, in seconds. A click,
/// or one press of a key, never makes it blink.
const CLEARS_AFTER: f64 = 0.3;
const CLEAR_AFTER_KEY: f64 = 0.9;
/// How long turning clear, or back, takes.
const CLEARS_IN: f32 = 0.2;
/// How much of the window is seen while what it changes is watched.
const NEARLY_CLEAR: f32 = 0.06;

/// What the window shows besides the settings.
pub(crate) struct Around<'a> {
    /// What the undo history uses now: bytes and steps.
    pub(crate) history: (usize, usize),
    /// Where backup copies go, if known.
    pub(crate) backups: Option<&'a Path>,
    /// What the last look for a new version found, if anything.
    pub(crate) update: Option<&'a str>,
}

/// What the window asks the app for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Show this folder.
    Folder(PathBuf),
    /// Show the folder the settings are in.
    SettingsFolder,
    /// Keep a copy of the settings file as it is.
    KeepCopy,
    /// Every panel back in its place.
    ResetLayout,
    /// The Keys window, looking for this.
    Keys(String),
    ScriptManager,
    Export,
    /// The manual's page about the settings.
    Manual,
}

/// One change made in the window, to take back.
#[derive(Debug, Clone)]
struct Step {
    /// What changed, and whether in the project rather than the app.
    ids: Vec<&'static str>,
    project: bool,
    /// The settings before.
    before: Settings,
    /// What it was, in words.
    said: String,
}

/// Where the keyboard goes next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goto {
    Field,
    Side,
    Row(&'static str),
    FirstRow,
    Done,
}

/// A number being changed, by the mouse or the arrow keys, while the view
/// shows what it does.
#[derive(Debug, Clone, Copy, PartialEq)]
struct InHand {
    id: &'static str,
    since: f64,
    /// Until when after the last arrow key; `None` for a drag, which goes on
    /// until it is let go.
    until: Option<f64>,
}

/// The Settings window's state.
#[derive(Debug, Clone, Default)]
pub(crate) struct SettingsWindow {
    pub(crate) open: bool,
    pub(crate) page: Page,
    /// Whether it was open last frame.
    was_open: bool,
    /// Whether the page was chosen by whoever opened it, rather than the
    /// one it was on.
    sent: bool,
    query: String,
    changed_only: bool,
    steps: Vec<Step>,
    question: Option<Ticks>,
    /// Whether the mouse was last pressed in it, so its keys are its own.
    front: bool,
    /// Whether the search field had the keyboard last frame.
    in_field: bool,
    /// Whether the keyboard, not the mouse, was used last.
    by_keyboard: bool,
    goto: Option<Goto>,
    /// `Tab` was just pressed: for how many frames more to look where it
    /// went, and whether it was with `Shift`.
    tabbed: Option<(u8, bool)>,
    /// The setting gone to, and since when.
    lit: Option<(&'static str, Option<f64>)>,
    /// The setting being changed with a held button or typed: one step.
    holding: Option<&'static str>,
    /// With the arrow keys, until when: a held key is one change.
    holding_until: f64,
    /// The setting being changed whose change is seen in the view.
    in_hand: Option<InHand>,
    /// Where the keyboard stopped last frame, row by row.
    stops: Vec<(&'static str, Id)>,
    /// Where it is while it is being moved.
    place: Option<Rect>,
    rect: Option<Rect>,
    undo_asked: bool,
}

/// What is drawn this frame, and with it.
struct Shown<'a> {
    settings: &'a mut Settings,
    project: &'a mut Settings,
    around: &'a Around<'a>,
    query: Query,
    stops: Vec<(&'static str, Id)>,
    asks: Vec<Ask>,
}

/// Takes the keys that would work on the scene behind the window: with it
/// in front, `Delete` or a letter is a slip. Keys with `Ctrl` go on (saving
/// works from anywhere), and with something in the window `focused` those
/// that work on that.
fn hold_back(ctx: &Context, focused: bool) {
    let ours = [
        Key::Tab,
        Key::Space,
        Key::Enter,
        Key::Backspace,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ];
    ctx.input_mut(|i| {
        i.events.retain(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => modifiers.command || *key == Key::Tab || (focused && ours.contains(key)),
            egui::Event::Text(_) => focused,
            _ => true,
        });
    });
}

/// The key a section's More is remembered by.
fn opened_key(page: Page, section: &SectionOf) -> String {
    format!("{page:?}/{}", section.name)
}

/// The quiet text colour of something that can't be used.
fn dim(color: Color32) -> Color32 {
    color.gamma_multiply(0.45)
}

impl SettingsWindow {
    /// Opens it, on the page it was left on.
    pub(crate) fn open(&mut self) {
        self.open = true;
    }

    /// Opens it on `page`.
    pub(crate) fn open_page(&mut self, page: Page) {
        self.open = true;
        self.sent = true;
        self.page = page;
        self.query.clear();
        self.changed_only = false;
        self.question = None;
    }

    /// Opens it at the setting called `id`, lit for a moment.
    pub(crate) fn open_at(&mut self, id: &'static str) {
        let page = pages::rows().find(|(_, _, row)| row.id() == id);
        let page = page.map_or(Page::Project, |(page, ..)| page.page);
        self.open_page(page);
        self.goto = Some(Goto::Row(id));
        self.lit = Some((id, None));
        self.by_keyboard = true;
    }

    /// The setting it was opened at, while that is lit.
    #[cfg(test)]
    pub(crate) fn lit(&self) -> Option<&'static str> {
        self.lit.map(|(id, _)| id)
    }

    /// Whether what is behind it is watched now, so it is nearly clear.
    #[cfg(test)]
    pub(crate) fn is_nearly_clear(&self, now: f64) -> bool {
        self.watched(now).is_some()
    }

    /// The setting whose change has gone on long enough to clear the window
    /// for it.
    fn watched(&self, now: f64) -> Option<&'static str> {
        let hand = self.in_hand?;
        (now - hand.since >= CLEARS_AFTER).then_some(hand.id)
    }

    fn close(&mut self) {
        self.open = false;
    }

    /// Takes the window's own keys, before the rest of the app sees them:
    /// only while it was the last thing clicked (or has just been opened),
    /// and no list of its is open.
    pub(crate) fn take_keys(&mut self, ctx: &Context) {
        if !self.open {
            return;
        }
        let popup = Popup::is_any_open(ctx);
        ctx.input(|i| {
            if i.pointer.any_pressed() {
                self.by_keyboard = false;
                if let (Some(at), Some(rect), false) = (i.pointer.interact_pos(), self.rect, popup)
                {
                    self.front = rect.contains(at);
                }
            }
            let keys = [
                Key::Tab,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::ArrowRight,
            ];
            if keys.iter().any(|k| i.key_pressed(*k)) {
                self.by_keyboard = true;
            }
        });
        // (It takes the keyboard as it opens: its first frame has no keys.)
        if !self.front || !self.was_open || popup {
            return;
        }
        let typing = ctx.text_edit_focused();
        let pressed = |mods, key| ctx.input_mut(|i| i.consume_key(mods, key));
        if pressed(Modifiers::COMMAND, Key::F) {
            self.goto = Some(Goto::Field);
        }
        if (!typing || (self.in_field && self.query.is_empty()))
            && pressed(Modifiers::COMMAND, Key::Z)
        {
            self.undo_asked = true;
        }
        // (egui has already taken the keyboard from a field when Esc is
        // pressed in it.)
        if typing && !self.in_field {
            return;
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            if self.question.is_some() {
                self.question = None;
            } else if !self.query.is_empty() || self.changed_only {
                self.query.clear();
                self.changed_only = false;
                self.goto = Some(Goto::Field);
            } else {
                self.close();
            }
        }
        if self.in_field {
            if pressed(Modifiers::NONE, Key::ArrowDown)
                || (!self.query.is_empty() && pressed(Modifiers::NONE, Key::Enter))
            {
                self.goto = Some(Goto::FirstRow);
                self.by_keyboard = true;
            } else if pressed(Modifiers::NONE, Key::Enter) {
                self.close();
            }
            if !typing {
                // What was typed in the same frame as Esc was the field's.
                hold_back(ctx, false);
            }
            return;
        }
        // Enter presses the button the keyboard is on; on a row, or
        // nowhere, it closes.
        let focused = ctx.memory(|m| m.focused());
        let on_row = focused.is_none_or(|id| self.stops.iter().any(|(_, stop)| *stop == id));
        if on_row && self.question.is_none() && pressed(Modifiers::NONE, Key::Enter) {
            self.close();
        }
        if focused.is_none() && pressed(Modifiers::NONE, Key::ArrowDown) {
            self.goto = Some(Goto::FirstRow);
        }
        hold_back(ctx, focused.is_some());
    }

    /// Draws the window, if open, and changes `settings` and `project` (the
    /// project's values, [`this_project::of`]) with it. Gives what it asks
    /// the app for.
    pub(crate) fn show(
        &mut self,
        ctx: &Context,
        settings: &mut Settings,
        project: &mut Settings,
        around: &Around<'_>,
    ) -> Vec<Ask> {
        if !self.open {
            if self.was_open {
                *self = Self {
                    page: self.page,
                    ..Self::default()
                };
            }
            return Vec::new();
        }
        if !self.was_open {
            self.was_open = true;
            self.front = true;
            if !self.sent {
                self.page = settings.get(&interface::SETTINGS_PAGE);
            }
            let kept = settings.get(&interface::SETTINGS_PLACE);
            self.place = kept.map(|[x, y, w, h]| Rect::from_min_size(pos2(x, y), vec2(w, h)));
            self.goto.get_or_insert(Goto::Field);
        }
        // A button let go, or a number no longer typed, ends a change.
        // (The frame it is let go in still belongs to the drag.)
        let held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let now = ctx.input(|i| i.time);
        let over = |hand: InHand| match hand.until {
            None => !held,
            Some(until) => now >= until,
        };
        if self.in_hand.is_some_and(over) {
            self.in_hand = None;
        }
        if self.in_hand.is_some() {
            ctx.request_repaint();
        }
        if !held && now >= self.holding_until && !ctx.text_edit_focused() {
            self.holding = None;
        }
        if std::mem::take(&mut self.undo_asked) {
            self.undo(settings, project);
        }
        let mut shown = Shown {
            query: Query::new(&self.query),
            settings,
            project,
            around,
            stops: Vec::new(),
            asks: Vec::new(),
        };
        let clear = ctx.animate_bool_with_time(
            Id::new("settings, nearly clear"),
            self.watched(now).is_some(),
            CLEARS_IN,
        );
        let window = PlacedWindow {
            id: Id::new("the settings window"),
            title: tr(SETTINGS_TITLE).to_string(),
            standard: STANDARD,
            least: LEAST,
            opacity: egui::lerp(1.0..=NEARLY_CLEAR, clear),
        };
        let mut place = self.place;
        let placed = window.show(ctx, &mut place, |ui, rect| self.parts(ui, rect, &mut shown));
        self.place = place;
        self.rect = Some(placed.rect);
        if placed.let_go
            && let Some(r) = self.place
        {
            let place = [r.min.x, r.min.y, r.width(), r.height()].map(f32::round);
            shown.settings.set(&interface::SETTINGS_PLACE, Some(place));
        }
        if shown.settings.get(&interface::SETTINGS_PAGE) != self.page {
            shown.settings.set(&interface::SETTINGS_PAGE, self.page);
        }
        self.stops = std::mem::take(&mut shown.stops);
        self.keep_the_keyboard(ctx, placed.layer);
        let asks = shown.asks;
        let leaves = |ask: &Ask| matches!(ask, Ask::Keys(_) | Ask::ScriptManager | Ask::Export);
        // Another window was clicked last: Esc and Enter as for any window.
        let (enter, escape) = if self.front {
            (false, false)
        } else {
            dialog::enter_or_escape(ctx)
        };
        if enter || escape || asks.iter().any(leaves) {
            self.close();
        }
        asks
    }

    /// `Tab` goes round in the window: from its last stop to its first,
    /// not into the app behind it.
    fn keep_the_keyboard(&mut self, ctx: &Context, layer: egui::LayerId) {
        // (From the last stop egui gives the keyboard to the first of the
        // frame after.)
        let (tab, back) = ctx.input(|i| (i.key_pressed(Key::Tab), i.modifiers.shift));
        if tab {
            self.tabbed = Some((2, back));
        }
        let Some((frames, back)) = self.tabbed else {
            return;
        };
        self.tabbed = (frames > 0).then(|| (frames - 1, back));
        if !self.front || Popup::is_any_open(ctx) {
            return;
        }
        let Some(focused) = ctx.memory(|m| m.focused()) else {
            return;
        };
        let outside = ctx
            .read_response(focused)
            .is_some_and(|r| r.layer_id != layer);
        if outside {
            self.goto = Some(if back { Goto::Done } else { Goto::Field });
            ctx.request_repaint();
        }
    }

    /// Keeps a change just made to `row` as a step to undo: one for a whole
    /// drag, and for a number typed.
    fn note_change(
        &mut self,
        ctx: &Context,
        row: &'static dyn Row,
        page: Page,
        before: Settings,
        shown: &Shown<'_>,
    ) {
        let project = page == Page::Project;
        let now = if project {
            &*shown.project
        } else {
            &*shown.settings
        };
        if *now == before {
            return;
        }
        let id = row.id();
        let said = format!("{}: {}", tr(row.name()), row.value(now));
        let held = ctx.input(|i| i.pointer.any_down());
        if self.holding == Some(id)
            && let Some(step) = self.steps.last_mut()
        {
            step.said = said;
        } else {
            self.steps.push(Step {
                ids: vec![id],
                project,
                before,
                said,
            });
        }
        let number = row.choices().len() == 1;
        if held || number || ctx.text_edit_focused() {
            self.holding = Some(id);
        }
        if number && !held {
            self.holding_until = ctx.input(|i| i.time) + CLEAR_AFTER_KEY;
        }
        let seen_behind = matches!(page, Page::Viewport | Page::Colours | Page::Interface);
        // (A tick or a choice is done at once; a number or a colour goes
        // on.)
        let goes_on = row.choices().len() == 1 || (held && row.standard().starts_with('#'));
        if seen_behind && goes_on {
            let time = ctx.input(|i| i.time);
            let since = match self.in_hand {
                Some(hand) if hand.id == id => hand.since,
                _ => time,
            };
            self.in_hand = Some(InHand {
                id,
                since,
                until: (!held).then_some(time + CLEAR_AFTER_KEY),
            });
            ctx.request_repaint();
        }
    }

    /// Puts the settings `ids` back to standard, as one step.
    fn put_back(&mut self, ids: &[&'static str], said: String, settings: &mut Settings) {
        self.steps.push(Step {
            ids: ids.to_vec(),
            project: false,
            before: settings.clone(),
            said,
        });
        for id in ids {
            settings.put_back(id);
        }
    }

    /// Takes the last change back: what it changed, and nothing changed
    /// elsewhere meanwhile.
    fn undo(&mut self, settings: &mut Settings, project: &mut Settings) {
        let Some(step) = self.steps.pop() else {
            return;
        };
        let store = if step.project { project } else { settings };
        for id in step.ids {
            store.take(id, &step.before);
        }
        self.holding = None;
        self.holding_until = 0.0;
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
pub(crate) mod tests;
