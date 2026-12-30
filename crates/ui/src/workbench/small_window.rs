//! The panels in a window too small for them side by side ([decision
//! 0370](../../../../docs/decisions/0370-bars-that-fit.md)), which is what a
//! large interface makes of a small screen.
//!
//! Small panels all round a small view help nobody: at 200% on a laptop the
//! view was 35 points high and Attributes showed its heading alone. So the
//! panels share one place then, with tabs: beside the view, or, in a still
//! smaller window, in the view's own place. **The person's own arrangement
//! is kept as it is** and comes back with a larger window; only which panel
//! is in front, and panels shown or put away meanwhile, are carried over.
//!
//! What fits is decided by the window's size in points, so that a larger
//! interface and a smaller window are the same thing here.
//!
//! [`Rows`] are the rows of tabs that are longer than their panel, in any
//! arrangement: the last ones are in a list behind ».

use super::Workbench;
use super::tabs::TABS_HEIGHT;
use crate::layout::{self, Fold};
use crate::overflow::{self, Use};
use crate::panel::Panel;
use crate::text::tr;
use crate::theme;
use egui::{Rect, Sense, Ui, vec2};
use egui_dock::DockState;

/// The arrangement put away while the panels are folded together.
#[derive(Debug)]
pub(super) struct Folded {
    /// The person's own.
    pub(super) kept: DockState<Panel>,
    how: Fold,
    /// How wide the window was when the side's width was last set.
    width: f32,
}

impl Workbench {
    /// Folds the panels together, or lays them out as they were, when the
    /// window has become too small for them or large enough again.
    pub(super) fn fit_panels(&mut self, ctx: &egui::Context) {
        let size = ctx.content_rect().size();
        let how = Fold::for_window(size);
        self.fold = how;
        let Some(folded) = &mut self.folded else {
            self.fold_panels(size.x);
            return;
        };
        // What was shown or put away since goes for both arrangements.
        let changed = layout::carry_over(&mut folded.kept, &self.dock);
        if let Some(shown) = changed {
            // (Whatever was in front stays there, and a panel put in front as
            // it was shown comes before it.)
            let mut front = layout::in_front(&self.dock);
            front.sort_by_key(|panel| shown.contains(panel));
            self.unfold_panels();
            self.fold_panels(size.x);
            let empty = DockState::new(Vec::new());
            self.dock = layout::with_front(std::mem::replace(&mut self.dock, empty), front);
        } else if folded.how != how {
            self.unfold_panels();
            self.fold_panels(size.x);
        } else if folded.width != size.x {
            folded.width = size.x;
            layout::fit_side(&mut self.dock, size.x);
        }
    }

    /// Puts the arrangement in use away, and all panels together, if the
    /// window asks for it.
    pub(super) fn fold_panels(&mut self, width: f32) {
        let how = self.fold;
        if how == Fold::No || self.folded.is_some() {
            return;
        }
        let small = layout::folded(&self.dock, how, width);
        let kept = std::mem::replace(&mut self.dock, small);
        self.folded = Some(Folded { kept, how, width });
    }

    /// Lays the panels out as the person has them again.
    pub(super) fn unfold_panels(&mut self) {
        if let Some(mut folded) = self.folded.take() {
            layout::carry_over(&mut folded.kept, &self.dock);
            self.dock = folded.kept;
        }
    }

    /// Changes the arrangement in use as a whole with `change`, which sees
    /// it as the person has it, whatever is on screen.
    pub(super) fn with_own_arrangement(&mut self, change: impl FnOnce(&mut Self)) {
        let width = self.folded.as_ref().map(|f| f.width);
        self.unfold_panels();
        change(self);
        if let Some(width) = width {
            self.fold_panels(width);
        }
    }
}

/// A row of tabs too long for its panel.
#[derive(Debug, Clone)]
pub(super) struct Row {
    tabs: Vec<Panel>,
    front: Panel,
}

/// The rows of tabs too long for their panels this frame.
#[derive(Debug, Default)]
pub(super) struct Rows {
    rows: Vec<Row>,
}

impl Rows {
    /// Finds them, and has the docked panels leave their own rows away.
    /// (Each panel's place is the last frame's.)
    pub(super) fn find(ui: &Ui, dock: &mut DockState<Panel>) -> Self {
        let mut rows = Vec::new();
        for (_, leaf) in dock.iter_leaves_mut() {
            let wide = leaf.rect.width();
            let known = wide.is_finite() && wide > 0.0;
            if leaf.tabs.len() < 2 || !known || leaf.tab_bar_hidden {
                continue;
            }
            let long: f32 = leaf.tabs.iter().map(|panel| tab_width(ui, *panel)).sum();
            if long <= wide {
                continue;
            }
            let Some(front) = leaf.tabs.get(leaf.active.0).copied() else {
                continue;
            };
            leaf.tab_bar_hidden = true;
            rows.push(Row {
                tabs: leaf.tabs.clone(),
                front,
            });
        }
        Self { rows }
    }

    /// The row that `panel` stands under.
    pub(super) fn of(&self, panel: Panel) -> Option<Row> {
        self.rows.iter().find(|row| row.front == panel).cloned()
    }
}

/// How wide a panel's tab is: its name and egui_dock's space round it.
fn tab_width(ui: &Ui, panel: Panel) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = ui
        .painter()
        .layout_no_wrap(panel.title().to_string(), font, theme::TEXT);
    words.size().x + 16.0
}

/// The accessible name of a row of tabs' » button.
pub(crate) const MORE_PANELS_LABEL: &str = crate::text!("More panels");

/// Draws a row of tabs in `line`, looking as the docked panels' own; those
/// that have no room are in the list behind ». Returns the one chosen.
pub(super) fn row_of_tabs(ui: &mut Ui, line: Rect, row: &Row) -> Option<Panel> {
    const MORE: f32 = 26.0;
    ui.painter().rect_filled(line, 0.0, theme::HEADER);
    let long: Vec<(f32, Use)> = row
        .tabs
        .iter()
        .map(|panel| {
            let used = match *panel == row.front {
                true => Use::Always,
                false => Use::Often,
            };
            (tab_width(ui, *panel), used)
        })
        .collect();
    let shown = overflow::fitting(&long, line.width(), MORE);
    let mut chosen = None;
    let mut x = line.left();
    let tabs = row.tabs.iter().zip(&long).zip(&shown).enumerate();
    for (at, ((panel, (wide, _)), _)) in tabs.filter(|(_, (_, shown))| **shown) {
        let front = *panel == row.front;
        let rect = Rect::from_min_size(egui::pos2(x, line.top()), vec2(*wide, TABS_HEIGHT));
        x += wide;
        let id = ui.id().with(("tab", *panel));
        let tab = ui.interact(rect, id, Sense::click());
        tab.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, panel.title())
        });
        crate::focus::tell_tab(&tab, at, row.tabs.len(), front);
        let (fill, ink) = match (front, tab.hovered()) {
            (true, _) => (theme::ACTIVE_TAB, theme::TEXT_STRONG),
            (false, true) => (theme::HEADER, theme::TEXT_STRONG),
            (false, false) => (theme::HEADER, theme::TEXT_WEAK),
        };
        let corners = egui::CornerRadius {
            nw: 4,
            ne: 4,
            sw: 0,
            se: 0,
        };
        ui.painter().rect_filled(rect, corners, fill);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            panel.title(),
            egui::TextStyle::Button.resolve(ui.style()),
            ink,
        );
        if tab.clicked() {
            chosen = Some(*panel);
        }
    }
    if shown.contains(&false) {
        let place = Rect::from_min_size(egui::pos2(x, line.top()), vec2(MORE, TABS_HEIGHT));
        let id = ui.id().with("more tabs");
        let button = ui.interact(place, id, Sense::click());
        let more = overflow::more_at(
            ui,
            (place, button),
            tr(MORE_PANELS_LABEL),
            overflow::sign,
            |ui| {
                let mut chosen = None;
                for (panel, _) in row.tabs.iter().zip(&shown).filter(|(_, shown)| !**shown) {
                    if ui.button(panel.title()).clicked() {
                        chosen = Some(*panel);
                    }
                }
                chosen
            },
        );
        chosen = chosen.or(more.flatten());
    }
    chosen
}
