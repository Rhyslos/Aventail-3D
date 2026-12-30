//! The tools' amounts by number ([decision 0374](../../../../docs/decisions/0374-tools-by-number.md)):
//! what a drag in the view would set, as numbers at the top of the Tool
//! section, and the button **Do it**, which Enter presses. Also the points
//! of a line that is drawn by clicks (Slit, Draw curve), as X, Y and Z.
//!
//! The panel only says what was typed and asked; the workbench shows how it
//! would look and does it (`workbench/by_number.rs`).

use super::stepper::{Shown, amount};
use super::{AttributesPanel, label, stepper};
use crate::text::tr;
use crate::theme;
use crate::transforming::Tool;
use crate::units::Units;
use egui::{RichText, Ui};
use glam::Vec3;
use mesh::primitives::MAX_SIZE;
use scene::{Command, Document, ObjectId, Operation};

/// The button that does what the tool in use does, by its amounts.
pub(crate) const DO_IT: &str = crate::text!("Do it");
/// The same under the last edit, for once more.
pub(crate) const DO_IT_AGAIN: &str = crate::text!("Do it again");
/// Under the tool's settings while the result is only shown.
pub(crate) const NOT_DONE_YET: &str =
    crate::text!("Shown, not done yet: Enter or Do it does it, Esc lets go.");
/// How much room the button needs beside an amount.
const DO_IT_ROOM: f32 = 56.0;
/// Puts a line's points on what is selected.
pub(crate) const LINE_FROM_SELECTION: &str = crate::text!("Along the selection");
/// Adds a point to a line.
pub(crate) const ADD_POINT: &str = crate::text!("Add a point");
/// Takes a point out of a line.
pub(crate) const TAKE_POINT_OUT: &str = crate::text!("Take it out");
/// Joins a line's end to its beginning.
pub(crate) const CLOSE_LINE: &str = crate::text!("Close the line");

/// Each tool's amount as last typed or dragged. Lengths are the world's
/// centimetres, as a drag measures them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Amounts {
    pub(crate) extrude: f32,
    pub(crate) inset: f32,
    pub(crate) bevel: f32,
    /// Below 0 a groove, above 0 a ridge.
    pub(crate) groove: f32,
    /// Where Loop cut's cut sits across the edge, 0 to 1.
    pub(crate) position: f32,
    /// Which of the loops across the selected edges is cut, from 1.
    pub(crate) across: u32,
    /// Which of the selected points the others melt into, from 1.
    pub(crate) onto: u32,
}

impl Default for Amounts {
    /// Small enough to look right on a shape of a metre.
    fn default() -> Self {
        Self {
            extrude: 10.0,
            inset: 5.0,
            bevel: 2.0,
            groove: -1.0,
            position: 0.5,
            across: 1,
            onto: 1,
        }
    }
}

impl Amounts {
    /// How far `tool` goes, for the tools that go some way.
    pub(crate) fn distance(&self, tool: Tool) -> Option<f32> {
        match tool {
            Tool::Extrude => Some(self.extrude),
            Tool::Inset => Some(self.inset),
            Tool::Bevel => Some(self.bevel),
            Tool::Groove => Some(self.groove),
            _ => None,
        }
    }

    /// Has `tool` go `distance` next time.
    pub(crate) fn set_distance(&mut self, tool: Tool, distance: f32) {
        let amount = match tool {
            Tool::Extrude => &mut self.extrude,
            Tool::Inset => &mut self.inset,
            Tool::Bevel => &mut self.bevel,
            Tool::Groove => &mut self.groove,
            _ => return,
        };
        if distance.is_finite() {
            let (low, high) = range(tool);
            *amount = distance.clamp(low, high);
        }
    }
}

/// How far `tool` can go, in centimetres: as a drag, an inset and a bevel
/// go one way only.
fn range(tool: Tool) -> (f32, f32) {
    match tool {
        Tool::Inset | Tool::Bevel => (0.0, MAX_SIZE),
        _ => (-MAX_SIZE, MAX_SIZE),
    }
}

/// What is asked of a line's points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum LineAsk {
    /// A point on each selected element.
    AlongTheSelection,
    /// One more, after the one at this place.
    Add(usize),
    /// The one at this place goes there.
    Move(usize, Vec3),
    TakeOut(usize),
    Close,
}

/// A line being drawn with a tool, as the panel shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct LineView {
    /// Its points, in the world.
    pub(crate) points: Vec<Vec3>,
    /// How many at its beginning can't be moved: the end of the curve that
    /// is being carried on.
    pub(crate) fixed: usize,
}

/// The panel's part in doing things by number.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ByNumber {
    pub(crate) amounts: Amounts,
    /// The amounts as they were before those now only shown: Esc puts them
    /// back.
    pub(crate) settled: Amounts,
    /// An amount was changed this frame.
    pub(crate) touched: bool,
    /// Do it was pressed, or Enter.
    pub(crate) do_it: bool,
    /// The first amount drawn takes the keyboard.
    pub(crate) take_keyboard: bool,
    /// Whether the result is shown and not done yet (set by the workbench,
    /// as is all below).
    pub(crate) shown: bool,
    /// How many loops cross the selected edges.
    pub(crate) loops: usize,
    /// The places of the points the others can melt into.
    pub(crate) targets: Vec<Vec3>,
    pub(crate) line: LineView,
    /// The point of the line whose place is shown, from 1.
    pub(crate) point: u32,
    pub(crate) line_ask: Option<LineAsk>,
}

/// An amount's name, its name with the tool's (for a screen reader: the
/// object below may have a Width too), and what it does.
fn distance_words(tool: Tool) -> (&'static str, &'static str, &'static str) {
    match tool {
        Tool::Inset => (
            tr("Distance"),
            tr("Inset distance"),
            tr("How far the border goes in from the polygons' edges"),
        ),
        Tool::Bevel => (
            tr("Width"),
            tr("Bevel width"),
            tr("How far the bevel reaches into the polygons beside the edges or points"),
        ),
        Tool::Groove => (
            tr("Depth"),
            tr("Groove depth"),
            tr("How far it goes: below 0 a groove into the surface, above 0 a ridge out of it"),
        ),
        _ => (
            tr("Distance"),
            tr("Extrude distance"),
            tr("How far it goes out; below 0 it goes in"),
        ),
    }
}

/// Why a distance typed for `tool` can't be: too low, or too much.
fn distance_refusal(tool: Tool, too_low: bool, units: Units) -> String {
    match (tool, too_low) {
        (Tool::Inset, true) => {
            tr("An inset only goes inward: its distance can't be below 0.").into()
        }
        (Tool::Bevel, true) => tr("A bevel's width can't be below 0.").into(),
        _ => crate::trf!("The most a tool can go is {}.", units.format(MAX_SIZE)),
    }
}

impl AttributesPanel {
    /// When asked for, gives the keyboard to the first of the tool's numbers,
    /// drawn next.
    pub(super) fn take_the_keyboard(&mut self, ui: &Ui) {
        if has_amount(self.tool) && std::mem::take(&mut self.by_number.take_keyboard) {
            crate::number_field::keyboard_to_the_next(ui.ctx());
        }
    }

    /// The first rows of the Tool section: the amounts a drag would set.
    pub(super) fn amount_rows(&mut self, ui: &mut Ui, units: Units) {
        self.take_the_keyboard(ui);
        let tool = self.tool;
        let by = &mut self.by_number;
        if let Some(mut distance) = by.amounts.distance(tool) {
            let (name, told, help) = distance_words(tool);
            label(ui, name, help);
            self.with_do_it(ui, |ui, by| {
                let entered = amount(
                    ui,
                    &mut distance,
                    range(tool),
                    Shown::Length(units),
                    told,
                    |too_low| distance_refusal(tool, too_low, units),
                );
                by.amounts.set_distance(tool, distance);
                by.touched |= entered.changed;
                by.do_it |= entered.done;
            });
        } else if tool == Tool::LoopCut {
            label(
                ui,
                tr("Position"),
                tr(
                    "Where the cut sits across the selected edge: 50% is the middle. With \
                     several cuts, it slides them all together.",
                ),
            );
            self.with_do_it(ui, |ui, by| {
                let entered = amount(
                    ui,
                    &mut by.amounts.position,
                    (0.0, 1.0),
                    Shown::Percent,
                    tr("Position"),
                    |_| tr("A cut sits between 0% and 100% of the edge.").into(),
                );
                by.touched |= entered.changed;
                by.do_it |= entered.done;
            });
            let by = &mut self.by_number;
            if by.loops > 1 {
                label(
                    ui,
                    tr("Which loop"),
                    tr("The selected edges lie on more than one loop: the one that is cut"),
                );
                by.touched |= choose(ui, &mut by.amounts.across, by.loops, tr("Which loop"));
                ui.end_row();
            }
        } else if tool == Tool::Weld && by.targets.len() > 1 {
            label(
                ui,
                tr("Onto point"),
                tr("Which of the selected points the others melt into"),
            );
            by.touched |= choose(ui, &mut by.amounts.onto, by.targets.len(), tr("Onto point"));
            ui.end_row();
            if let Some(at) = by.targets.get((by.amounts.onto as usize).saturating_sub(1)) {
                label(ui, tr("It is at"), tr("Its place in the world"));
                ui.label(place_words(*at, units));
                ui.end_row();
            }
        }
    }

    /// The points of the line drawn with Slit or Draw curve, one at a time.
    pub(super) fn line_rows(&mut self, ui: &mut Ui, units: Units) {
        let by = &mut self.by_number;
        let count = by.line.points.len();
        if count == 0 {
            by.point = 1;
            return;
        }
        if std::mem::take(&mut by.take_keyboard) {
            crate::number_field::keyboard_to_the_next(ui.ctx());
        }
        label(
            ui,
            tr("Point"),
            tr("Which of the line's points the numbers below are the place of"),
        );
        choose(ui, &mut by.point, count, tr("Point"));
        ui.end_row();
        let at = (by.point as usize).saturating_sub(1);
        let Some(place) = by.line.points.get(at).copied() else {
            return;
        };
        for (axis, name) in [tr("Point X"), tr("Point Y"), tr("Point Z")]
            .into_iter()
            .enumerate()
        {
            label(ui, name, tr("Where the point is in the world"));
            if at < by.line.fixed {
                ui.label(units.format(place[axis])).on_hover_text(tr(
                    "The end of the curve that is carried on: it stays where it is.",
                ));
                ui.end_row();
                continue;
            }
            let mut value = place[axis];
            let entered = amount(
                ui,
                &mut value,
                (-MAX_SIZE, MAX_SIZE),
                Shown::Length(units),
                name,
                |_| {
                    crate::trf!(
                        "A point can be {} from the middle of the world at most.",
                        units.format(MAX_SIZE)
                    )
                },
            );
            if entered.changed {
                let mut to = place;
                to[axis] = value;
                by.line_ask = Some(LineAsk::Move(at, to));
            }
            by.do_it |= entered.done;
            ui.end_row();
        }
    }

    /// The buttons that add and take out a line's points.
    pub(super) fn line_buttons(&mut self, ui: &mut Ui) {
        let by = &mut self.by_number;
        let count = by.line.points.len();
        let at = (by.point.max(1) as usize - 1).min(count.saturating_sub(1));
        let mut ask = None;
        ui.horizontal_wrapped(|ui| {
            crate::focus::together(ui);
            if self.tool == Tool::Slit
                && count == 0
                && ui
                    .button(tr(LINE_FROM_SELECTION))
                    .on_hover_text(tr(
                        "Start a line with a point on each selected point, or in the middle of \
                         each selected edge or polygon, from one end to the other",
                    ))
                    .clicked()
            {
                ask = Some(LineAsk::AlongTheSelection);
            }
            if ui
                .button(tr(ADD_POINT))
                .on_hover_text(tr(
                    "Add a point after the one chosen, to be given its place by number",
                ))
                .clicked()
            {
                ask = Some(LineAsk::Add(at));
            }
            if count > by.line.fixed
                && at >= by.line.fixed
                && ui
                    .button(tr(TAKE_POINT_OUT))
                    .on_hover_text(tr("Take the chosen point out of the line"))
                    .clicked()
            {
                ask = Some(LineAsk::TakeOut(at));
            }
            if count >= 3
                && by.line.fixed == 0
                && ui
                    .button(tr(CLOSE_LINE))
                    .on_hover_text(tr("Join the last point to the first, and finish"))
                    .clicked()
            {
                ask = Some(LineAsk::Close);
            }
        });
        if ask.is_some() {
            by.line_ask = ask;
        }
    }

    /// A row's amount, drawn by `field`, and **Do it** beside it, or under it
    /// where there is no room.
    fn with_do_it(&mut self, ui: &mut Ui, field: impl FnOnce(&mut Ui, &mut ByNumber)) {
        if ui.layout().main_wrap() {
            field(ui, &mut self.by_number);
            self.do_it_button(ui);
        } else if ui.available_width() >= super::FIELD_WIDTH + DO_IT_ROOM {
            ui.horizontal(|ui| {
                field(ui, &mut self.by_number);
                self.do_it_button(ui);
            });
        } else {
            field(ui, &mut self.by_number);
            ui.end_row();
            ui.label("");
            self.do_it_button(ui);
        }
        ui.end_row();
    }

    /// **Do it**, in the accent colour while the result is shown and still to
    /// be done.
    pub(super) fn do_it_button(&mut self, ui: &mut Ui) {
        let button = if self.by_number.shown {
            let accent = theme::accent(ui.ctx()).colors();
            egui::Button::new(RichText::new(tr(DO_IT)).color(egui::Color32::WHITE))
                .fill(theme::behind_white(accent.fill))
        } else {
            egui::Button::new(tr(DO_IT))
        };
        let button = ui.add(button).on_hover_text(crate::trf!(
            "{}, by these numbers. Enter does it too.",
            self.tool.name()
        ));
        if button.clicked() {
            self.by_number.do_it = true;
        }
    }

    /// Under the last edit of a tool whose selection goes on (Extrude,
    /// Inset): once more, by the same numbers.
    pub(super) fn again_button(&mut self, ui: &mut Ui) {
        if !matches!(self.tool, Tool::Extrude | Tool::Inset) {
            return;
        }
        let button = ui.button(tr(DO_IT_AGAIN)).on_hover_text(crate::trf!(
            "{} once more, by the same numbers. Enter does it too.",
            self.tool.name()
        ));
        if button.clicked() {
            self.by_number.do_it = true;
        }
    }

    /// What was changed on the last edit is the tool's amount for the next
    /// use, as its other settings are.
    pub(super) fn keep_changed_amount(&mut self, doc: &Document, id: ObjectId, asked: &Command) {
        let Command::ReplaceOperation { operation, .. } = asked else {
            return;
        };
        let scale = crate::workbench::average_scale(doc.scene().shape_matrix(id));
        self.by_number.keep(self.tool, operation, scale);
    }
}

impl ByNumber {
    /// Takes over the amount `operation` was made by, if `tool` makes such
    /// edits, on an object `scale` times its own size.
    pub(crate) fn keep(&mut self, tool: Tool, operation: &Operation, scale: f32) {
        let settings = operation.settings();
        if let Some(settings) = settings.filter(|_| super::made_by(operation, tool)) {
            if let Some(distance) = settings.distance {
                self.amounts.set_distance(tool, distance * scale);
            }
            if let (Tool::LoopCut, Some(position)) = (tool, settings.position) {
                self.amounts.position = position.clamp(0.0, 1.0);
            }
        }
    }
}

/// Whether `tool` has an amount to type before it is used.
pub(crate) fn has_amount(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Extrude | Tool::Inset | Tool::Bevel | Tool::Groove | Tool::LoopCut
    )
}

/// A number from 1 to `count`. Whether it is another now.
fn choose(ui: &mut Ui, chosen: &mut u32, count: usize, name: &str) -> bool {
    let most = u32::try_from(count).unwrap_or(u32::MAX).max(1);
    let was = *chosen;
    *chosen = was.clamp(1, most);
    stepper::count(ui, chosen, (1, most), name);
    *chosen != was
}

/// A place in words: "X 50, Y -50, Z 100 cm".
pub(crate) fn place_words(at: Vec3, units: Units) -> String {
    let [x, y, z] = at.to_array().map(|v| units.number(units.from_cm(v)));
    crate::trf!("X {}, Y {}, Z {} {}", x, y, z, units.symbol())
}
