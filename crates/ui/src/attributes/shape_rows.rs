//! The Shapes tool's settings and its section in the Paint tab
//! ([decision 0350](../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! which shape, whether it is filled or drawn round with the brush, its
//! corners, its edge and how many there are in a row.

use super::folds::fold;
use super::{AttributesPanel, BrushSettings, label, section, stepper};
use crate::icons::Icon;
use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme;
use egui::{RichText, Ui, WidgetInfo, WidgetType};
use paint::BrushKind;

/// A shape the tool draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShapeKind {
    /// Dragged from corner to corner.
    #[default]
    Rectangle,
    /// The same.
    Ellipse,
    /// Its corners clicked one after another.
    Polygon,
    /// Drawn round in one go.
    Lasso,
}

impl ShapeKind {
    /// Every kind, in the order shown.
    pub(crate) const ALL: [ShapeKind; 4] =
        [Self::Rectangle, Self::Ellipse, Self::Polygon, Self::Lasso];

    /// Its name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Rectangle => tr("Rectangle"),
            Self::Ellipse => tr("Ellipse"),
            Self::Polygon => tr("Polygon"),
            Self::Lasso => tr("Lasso"),
        }
    }

    /// How it is drawn.
    pub(crate) fn help(self) -> &'static str {
        match self {
            Self::Rectangle => tr("Drag from corner to corner: planks, panels, bands"),
            Self::Ellipse => tr("Drag from corner to corner: rivets, badges, rings"),
            Self::Polygon => {
                tr("Click corner after corner; click the first again, or press Enter, to close it")
            }
            Self::Lasso => tr("Draw round it freehand; letting go closes it"),
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::Rectangle => Icon::PaintRectangle,
            Self::Ellipse => Icon::PaintEllipse,
            Self::Polygon => Icon::PaintPolygon,
            Self::Lasso => Icon::PaintLasso,
        }
    }
}

/// What is painted of a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShapeLays {
    /// All of it, in the brush's colour.
    #[default]
    Filled,
    /// A stroke of the brush along its edge.
    Outline,
    /// Both, the outline in the second colour.
    Both,
}

impl ShapeLays {
    pub(crate) const ALL: [ShapeLays; 3] = [Self::Filled, Self::Outline, Self::Both];

    fn name(self) -> &'static str {
        match self {
            Self::Filled => tr("Filled"),
            Self::Outline => tr("Outline"),
            Self::Both => tr("Both"),
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::Filled => tr("Filled with the brush's colour"),
            Self::Outline => tr("The brush goes along its edge: its size, tip and hardness count"),
            Self::Both => tr("Filled with the brush's colour, its edge in the second colour"),
        }
    }

    pub(crate) fn fills(self) -> bool {
        self != Self::Outline
    }

    pub(crate) fn outlines(self) -> bool {
        self != Self::Filled
    }
}

/// The Shapes tool's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShapeSettings {
    pub(crate) kind: ShapeKind,
    pub(crate) lays: ShapeLays,
    /// How round a rectangle's corners are, 0 to 1.
    pub(crate) corner: f32,
    /// How soft the edge of its fill is, 0 to 1.
    pub(crate) soft: f32,
    /// Whether it grows from its middle, not from a corner.
    pub(crate) from_middle: bool,
    /// Whether it is as high as it is wide.
    pub(crate) even: bool,
    /// How many there are in a row.
    pub(crate) copies: u32,
}

impl Default for ShapeSettings {
    fn default() -> Self {
        Self {
            kind: ShapeKind::Rectangle,
            lays: ShapeLays::Filled,
            corner: 0.0,
            soft: 0.0,
            from_middle: false,
            even: false,
            copies: 1,
        }
    }
}

impl BrushSettings {
    /// Picks the Shapes tool, drawing `kind` or what it last drew. It lays
    /// paint, as the fill tool does, whatever the brush did before: nothing
    /// on screen would show that it erases.
    pub(crate) fn choose_shapes(&mut self, kind: Option<ShapeKind>) {
        self.tool = super::PaintTool::Shapes;
        self.shape.kind = kind.unwrap_or(self.shape.kind);
        self.brush.kind = BrushKind::Paint;
    }
}

/// The accessible names of what the section holds.
pub(crate) const LAY_IT: &str = crate::text!("Lay it");
pub(crate) const DROP_IT: &str = crate::text!("Drop it");
pub(crate) const COPIES: &str = crate::text!("Copies in a row");
pub(crate) const CORNERS: &str = crate::text!("Round corners");
pub(crate) const SOFT_EDGE: &str = crate::text!("Soft edge");

/// What a waiting shape is asked to do by a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShapeAsk {
    Lay,
    Drop,
}

/// The buttons of a waiting shape: Lay it and Drop it.
pub(crate) fn waiting_buttons(ui: &mut Ui) -> Option<ShapeAsk> {
    let mut asked = None;
    let lay = egui::Button::new(RichText::new(tr(LAY_IT)).color(egui::Color32::WHITE))
        .fill(theme::accent(ui.ctx()).colors().fill);
    if ui
        .add(lay)
        .on_hover_text(tr("Paint the shape that waits, as it is shown (Enter)"))
        .clicked()
    {
        asked = Some(ShapeAsk::Lay);
    }
    if ui
        .button(tr(DROP_IT))
        .on_hover_text(tr(
            "Take the shape that waits away; nothing is painted (Esc)",
        ))
        .clicked()
    {
        asked = Some(ShapeAsk::Drop);
    }
    asked
}

/// The kinds as small pictures, the one in use lit.
pub(crate) fn kind_buttons(ui: &mut Ui, kind: &mut ShapeKind) {
    ui.spacing_mut().item_spacing.x = 3.0;
    for each in ShapeKind::ALL {
        let on = *kind == each;
        let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, each.name()));
        let fill = if on {
            theme::accent(ui.ctx()).colors().fill
        } else if response.hovered() {
            theme::HOVER
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 4.0, fill);
        let ink = if on {
            egui::Color32::WHITE
        } else {
            theme::TEXT
        };
        crate::icons::paint(ui.painter(), rect.shrink(3.0), each.icon(), ink);
        if response
            .on_hover_text(format!("{}\n{}", each.name(), each.help()))
            .clicked()
        {
            *kind = each;
        }
    }
}

/// The Shapes tool's keys and clicks, as the Keys section lists them.
const SHAPE_KEYS: &[(&str, &str)] = &[
    (crate::text!("Drag"), crate::text!("Draw a shape")),
    (
        crate::text!("Enter"),
        crate::text!("Lay the shape that waits"),
    ),
    (crate::text!("Esc"), crate::text!("Drop it")),
    (
        crate::text!("Ctrl + wheel"),
        crate::text!("More or fewer copies in a row"),
    ),
];

impl AttributesPanel {
    /// The Shapes tool's section, in place of the brush's.
    pub(crate) fn shape_section(&mut self, ui: &mut Ui) {
        section(ui, tr("Shapes"));
        if self.shape_waits {
            ui.horizontal_wrapped(|ui| {
                if let Some(asked) = waiting_buttons(ui) {
                    self.shape_asked = Some(asked);
                }
            });
            ui.add_space(4.0);
        }
        let mut stay = self.brush;
        let erase = &mut self.brush.brush.kind;
        let shape = &mut self.brush.shape;
        fold(
            ui,
            "shape",
            crate::text!("Shape"),
            shape.kind.name(),
            true,
            |ui| {
                crate::fitting::settings_grid(
                    ui,
                    "attributes_shape",
                    (egui::vec2(8.0, 6.0), crate::fitting::NARROW),
                    |ui| {
                        shape_rows(ui, shape);
                        erase_row(ui, erase);
                        super::brush_rows::stay_on_row(ui, &mut stay);
                    },
                );
            },
        );
        self.brush.stay_on = stay.stay_on;
        let erases = self.brush.brush.kind == BrushKind::Erase;
        if self.realism && !erases {
            self.lays_down(ui);
        }
        if self.brush.shape.lays.outlines() {
            self.outline_brush(ui);
        }
        self.symmetry_rows(ui);
        self.stencil_section(ui);
        super::brush_rows::key_rows(ui, SHAPE_KEYS);
        self.target_lines(ui);
    }

    /// The brush an outline is drawn with, for when the brush bar isn't
    /// showing.
    fn outline_brush(&mut self, ui: &mut Ui) {
        if self.brush_bar_shown {
            return;
        }
        let settings = &mut self.brush;
        fold(ui, "shape_brush", crate::text!("Outline"), "", true, |ui| {
            crate::fitting::settings_grid(
                ui,
                "attributes_shape_brush",
                (egui::vec2(8.0, 6.0), 200.0),
                |ui| {
                    label(
                        ui,
                        tr("Size"),
                        tr("How wide the brush is that draws the edge"),
                    );
                    ui.horizontal(|ui| super::brush_rows::size_number(ui, settings));
                    ui.end_row();
                },
            );
        });
    }
}

/// The Erase row, as the fill tool has it.
fn erase_row(ui: &mut Ui, kind: &mut BrushKind) {
    label(
        ui,
        tr("Erase"),
        tr("Take paint away in the shape instead of laying it"),
    );
    let mut erase = *kind == BrushKind::Erase;
    if ui.checkbox(&mut erase, "").changed() {
        *kind = if erase {
            BrushKind::Erase
        } else {
            BrushKind::Paint
        };
    }
    ui.end_row();
}

fn shape_rows(ui: &mut Ui, shape: &mut ShapeSettings) {
    label(
        ui,
        tr("Draw"),
        tr(
            "Which shape. It waits with handles round it until you lay it with Enter: drag it to \
             move it, its handles to size it, the round one above it to turn it",
        ),
    );
    ui.horizontal(|ui| kind_buttons(ui, &mut shape.kind));
    ui.end_row();
    label(
        ui,
        tr("Paint"),
        tr(
            "Filled with the brush's colour, an outline drawn with the brush, or both, the \
             outline in the second colour",
        ),
    );
    ui.horizontal_wrapped(|ui| {
        for lays in ShapeLays::ALL {
            ui.selectable_value(&mut shape.lays, lays, lays.name())
                .on_hover_text(lays.help());
        }
    });
    ui.end_row();
    if shape.kind == ShapeKind::Rectangle {
        label(
            ui,
            tr("Corners"),
            tr("How round the corners are: 0% sharp, 100% as round as they go"),
        );
        stepper::percent(ui, &mut shape.corner, (0.0, 1.0), tr(CORNERS));
        ui.end_row();
    }
    if shape.lays.fills() {
        label(
            ui,
            tr("Soft edge"),
            tr(
                "How far in from its edge the paint fades: 0% is clean, 100% fades all the way \
                 from the middle",
            ),
        );
        stepper::percent(ui, &mut shape.soft, (0.0, 1.0), tr(SOFT_EDGE));
        ui.end_row();
    }
    if matches!(shape.kind, ShapeKind::Rectangle | ShapeKind::Ellipse) {
        label(
            ui,
            tr("Drawn"),
            tr(
                "From the middle: it grows evenly round where you press. Even sides: a square or \
                 a circle",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut shape.from_middle, tr("From the middle"));
            ui.checkbox(&mut shape.even, tr("Even sides"));
        });
        ui.end_row();
    }
    label(
        ui,
        tr("Copies"),
        tr(
            "How many in a row, evenly spaced: rivets, planks. Drag the last one to where the \
             row ends. Ctrl + wheel changes it",
        ),
    );
    let field = ui.add(NumberField::new(&mut shape.copies).range(1..=paint::figure::MAX_COPIES));
    field.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, tr(COPIES)));
    ui.end_row();
}
