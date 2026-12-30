//! The Coordinates panel: the selection's position, size and rotation,
//! which can be typed or dragged ([decision 0030](../../../docs/decisions/0030-transform-gizmos.md)).
//!
//! What it shows:
//!
//! - **One object (Model mode):** where its axis is in the world, its own
//!   size (along its own axes, scale included), and its heading, pitch
//!   and bank.
//! - **Several objects:** the middle of their axes, and the size of the
//!   box around them all. No rotation.
//! - **Object mode:** the same, for the pivots; no size, because a pivot
//!   has none (decision 0068).
//! - **Points, edges or polygons:** the middle of the box around their
//!   points, and its size. No rotation.
//!
//! A change to a field is carried out by the workbench as a move, a scale
//! or a turn, one undo step per drag or typed value.

use crate::focus::WhyNot;
use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme::{self, tint};
use crate::transforming::Placed;
use crate::units::Units;
use egui::{Align2, FontId, RichText, Sense, Ui, WidgetInfo, WidgetType};
use glam::Vec3;
use scene::Document;

/// What the panel shows, worked out each frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct CoordinatesView {
    /// Where the selection is, in the world (centimetres).
    pub(crate) position: Option<Vec3>,
    /// Its size (centimetres).
    pub(crate) size: Option<Vec3>,
    /// Heading, pitch and bank, in degrees (one object only).
    pub(crate) rotation: Option<Vec3>,
}

impl CoordinatesView {
    /// The view of what sits at `placed`, if anything is selected.
    pub(crate) fn of(placed: Option<&Placed>, document: &Document) -> Self {
        let Some(target) = placed else {
            return Self::default();
        };
        match target.one {
            Some((id, transform)) => {
                let own = document
                    .scene()
                    .local_bounds(id)
                    .map_or(Vec3::ZERO, |b| b.size());
                Self {
                    position: Some(target.pivot),
                    // A pivot has no size (Object mode).
                    size: (!target.pivots).then(|| own * transform.scale.abs()),
                    rotation: Some(Vec3::new(
                        transform.rotation.x.to_degrees(),
                        transform.rotation.y.to_degrees(),
                        transform.rotation.z.to_degrees(),
                    )),
                }
            }
            None => Self {
                position: Some(target.pivot),
                size: (!target.pivots).then(|| target.bounds.size()),
                rotation: None,
            },
        }
    }
}

/// A field of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    /// Position along X, Y or Z.
    Position(usize),
    /// Size along X, Y or Z.
    Size(usize),
    /// Heading, pitch or bank.
    Rotation(usize),
}

/// A field changed by the user this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Edit {
    pub(crate) field: Field,
    /// The new value: centimetres, or degrees for a rotation.
    pub(crate) value: f32,
    /// Typed, rather than dragged.
    pub(crate) typed: bool,
}

/// What the user did in the panel this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Interaction {
    /// A field's new value, if one changed.
    pub(crate) edit: Option<Edit>,
    /// The field being dragged or typed in, if any: while it is the same,
    /// changes are one undo step.
    pub(crate) active: Option<Field>,
    /// A new drag or typing began this frame.
    pub(crate) began: bool,
}

/// One group of fields: its title, its axis letters and colours, its
/// values, and which field each row is.
type Group<'a> = (
    &'a str,
    [(&'a str, egui::Color32, usize); 3],
    Option<Vec3>,
    fn(usize) -> Field,
);

/// The narrowest a value field gets.
const MIN_FIELD_WIDTH: f32 = 44.0;
/// The widest a value field gets.
const MAX_FIELD_WIDTH: f32 = 110.0;
/// Height of a value field.
const FIELD_HEIGHT: f32 = 22.0;
/// Room for a group's name (Position, Size, Rotation) before its fields.
const GROUP_NAME_WIDTH: f32 = 58.0;
/// Room for an axis letter before its field.
const LETTER_WIDTH: f32 = 12.0;
/// Room kept for the word "World" at the right.
const WORLD_WIDTH: f32 = 48.0;

/// The gap between two groups, and between the things in one.
const GROUP_GAP: f32 = 16.0;
const FIELD_GAP: f32 = 4.0;
/// A group without its fields and its name: three letters, and a gap after
/// each thing.
const GROUP_REST: f32 = 3.0 * LETTER_WIDTH + 7.0 * FIELD_GAP + GROUP_GAP;

/// How the groups lie in a panel this wide.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lines {
    /// How many groups stand on one line.
    across: usize,
    /// Whether a group's name stands on a line of its own, over its fields.
    named_above: bool,
    field_width: f32,
}

impl Lines {
    /// Position, Size and Rotation on one line when there is room for them
    /// (decision 0126); otherwise on two or three, so that none is out of
    /// reach (decision 0370).
    fn of(width: f32) -> Self {
        let group = GROUP_NAME_WIDTH + GROUP_REST;
        let least = |across: usize| across as f32 * (group + 3.0 * MIN_FIELD_WIDTH);
        let one_line = least(3) + WORLD_WIDTH + 16.0;
        let (across, beside) = match width {
            w if w >= one_line => (3, WORLD_WIDTH + 16.0),
            w if w >= least(2) => (2, 0.0),
            _ => (1, 0.0),
        };
        let named_above = width < least(1);
        let names = if named_above { 0.0 } else { GROUP_NAME_WIDTH };
        // (The last thing on a line needs no gap after it.)
        let fixed = across as f32 * (names + GROUP_REST) + beside
            - if named_above {
                GROUP_GAP + FIELD_GAP
            } else {
                0.0
            };
        let field_width =
            ((width - fixed) / (3 * across) as f32).clamp(MIN_FIELD_WIDTH, MAX_FIELD_WIDTH);
        Self {
            across,
            named_above,
            field_width,
        }
    }

    /// How many lines there are.
    fn count(self) -> usize {
        3_usize.div_ceil(self.across) * if self.named_above { 2 } else { 1 }
    }
}

/// How much taller the panel is than with one line, when what is in it is
/// `width` wide.
pub(crate) fn more_height(width: f32) -> f32 {
    (Lines::of(width).count() - 1) as f32 * (FIELD_HEIGHT + FIELD_GAP)
}

/// Draws the panel: one slim line (decision 0126), Position, Size and
/// Rotation side by side, each with its X, Y and Z fields in a row; on two
/// or three lines in a narrow panel (decision 0370).
pub(crate) fn show(ui: &mut Ui, units: Units, view: &CoordinatesView) -> Interaction {
    let mut out = Interaction::default();
    // Each row: its letter, colour, and which value it shows.
    let position = [
        ("X", tint::AXIS_X, 0),
        ("Y", tint::AXIS_Y, 1),
        ("Z", tint::AXIS_Z, 2),
    ];
    // Rotation named by the axis it turns around, X, Y and Z, in the
    // axes' colours (decision 0126; it read H, P and B). The values are
    // stored as heading (around Z), pitch (around X) and bank (around Y).
    let rotation = [
        ("X", tint::AXIS_X, 1),
        ("Y", tint::AXIS_Y, 2),
        ("Z", tint::AXIS_Z, 0),
    ];
    let groups: [Group; 3] = [
        (tr("Position"), position, view.position, Field::Position),
        (tr("Size"), position, view.size, Field::Size),
        (tr("Rotation"), rotation, view.rotation, Field::Rotation),
    ];
    let lines = Lines::of(ui.available_width());
    let field_width = lines.field_width;
    ui.spacing_mut().item_spacing = egui::vec2(FIELD_GAP, FIELD_GAP);
    let last = 3_usize.div_ceil(lines.across) - 1;
    for (at, on_line) in groups.chunks(lines.across).enumerate() {
        if lines.named_above {
            for (title, ..) in on_line {
                group_name(ui, title);
            }
        }
        ui.horizontal(|ui| {
            for (title, axes, values, field_of) in on_line {
                if !lines.named_above {
                    group_name(ui, title);
                }
                for (axis, color, index) in *axes {
                    let (letter, _) = ui.allocate_exact_size(
                        egui::vec2(LETTER_WIDTH, FIELD_HEIGHT),
                        Sense::hover(),
                    );
                    ui.painter().text(
                        letter.center(),
                        Align2::CENTER_CENTER,
                        axis,
                        FontId::proportional(13.0),
                        color,
                    );
                    let field = field_of(index);
                    let label = crate::trf!("{} {}", title, axis);
                    let value = values.map(|v| v[index]);
                    field_widget(ui, &label, field, value, units, field_width, &mut out);
                }
                if !lines.named_above {
                    ui.add_space(GROUP_GAP);
                }
            }
            if lines.across == 3 || (at == last && ui.available_width() >= WORLD_WIDTH) {
                ui.label(RichText::new(tr("World")).color(theme::TEXT_WEAK))
                    .on_hover_text(tr(
                        "Positions are in the world. Type a value and press Enter, or drag \
                 the number sideways. Each change is one undo step.",
                    ));
            }
        });
    }
    out
}

/// The name of a group of fields.
fn group_name(ui: &mut Ui, title: &str) {
    let size = egui::vec2(GROUP_NAME_WIDTH, FIELD_HEIGHT);
    let (name, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().text(
        name.left_center(),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.0),
        theme::TEXT_WEAK,
    );
}

/// One value field: a number to drag or type, or a dash when there is
/// nothing to show.
fn field_widget(
    ui: &mut Ui,
    label: &str,
    field: Field,
    value: Option<f32>,
    units: Units,
    width: f32,
    out: &mut Interaction,
) {
    let size = egui::vec2(width, FIELD_HEIGHT);
    let Some(value) = value.filter(|v| v.is_finite()) else {
        let response = ui.add_enabled(false, egui::Button::new("—").min_size(size));
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, false, label));
        crate::focus::tell_value(&response, tr("none"));
        response.greyed_because(match field {
            Field::Rotation(_) => {
                tr("Rotation shows for one object, in the Model mode or with Edit pivot on")
            }
            Field::Size(_) => tr("Size shows for a selection; a pivot (Edit pivot) has none"),
            _ => tr("Select something to see and type its coordinates"),
        });
        return;
    };
    let response = match field {
        Field::Rotation(_) => {
            let mut degrees = f64::from(value);
            let response = ui.add_sized(
                size,
                NumberField::new(&mut degrees)
                    .speed(0.5)
                    .max_decimals(2)
                    // Never "-0.0°" for a turn a hair below zero.
                    .custom_formatter(|v, _| crate::units::degrees_text(v))
                    .suffix("°"),
            );
            if response.changed() {
                out.edit = Some(Edit {
                    field,
                    value: degrees as f32,
                    typed: !response.dragged(),
                });
            }
            response
        }
        Field::Position(_) | Field::Size(_) => {
            let mut shown = units.from_cm(value);
            let mut drag = NumberField::new(&mut shown)
                .speed(units.drag_speed())
                .max_decimals(units.decimals())
                .custom_formatter(move |v, _| units.number(v))
                .suffix(format!(" {}", units.symbol()));
            if let Field::Size(_) = field {
                drag = drag.range(0.0..=f64::MAX);
            }
            let response = ui.add_sized(size, drag);
            if response.changed() {
                out.edit = Some(Edit {
                    field,
                    value: units.to_cm(shown),
                    typed: !response.dragged(),
                });
            }
            response
        }
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
    if response.dragged() || response.has_focus() || response.changed() {
        out.active = Some(field);
    }
    if response.drag_started() || response.gained_focus() {
        out.began = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::DrawingCache;
    use crate::palette::Mode;
    use scene::{Command, ObjectKind, PrimitiveKind, Transform};

    #[test]
    fn the_fields_take_as_many_lines_as_they_need_and_never_more_room_than_there_is() {
        // (F-301: the last ones were beside the panel, with no sign of it.)
        let mut before = usize::MAX;
        for width in 192..1400 {
            let width = width as f32;
            let lines = Lines::of(width);
            let names = if lines.named_above {
                0.0
            } else {
                GROUP_NAME_WIDTH
            };
            let fields = 3.0 * (LETTER_WIDTH + FIELD_GAP + lines.field_width + FIELD_GAP);
            let group = names
                + if lines.named_above {
                    0.0
                } else {
                    FIELD_GAP + GROUP_GAP
                };
            let world = if lines.across == 3 { WORLD_WIDTH } else { 0.0 };
            let long = lines.across as f32 * (group + fields) + world - FIELD_GAP;
            assert!(long <= width + 0.5, "{width}: {lines:?} is {long} long");
            assert!(lines.count() <= before, "{width}: more lines in more room");
            before = lines.count();
        }
        // The panel of an ordinary window has one line, as it always had.
        assert_eq!(before, 1);
        assert_eq!(Lines::of(960.0).count(), 1);
        assert_eq!(more_height(960.0), 0.0);
    }

    #[test]
    fn one_object_shows_its_place_size_and_turn() {
        let mut doc = Document::new();
        doc.execute(Command::Create(ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let cube = doc.selection()[0];
        let placed = Transform {
            position: Vec3::new(10.0, 20.0, 30.0),
            rotation: Vec3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
            scale: Vec3::new(2.0, 1.0, 1.0),
        };
        doc.execute(Command::SetTransforms(vec![(cube, placed)]))
            .unwrap();
        let mut cache = DrawingCache::default();
        let drawing = cache
            .update(&doc, None, &crate::drawing::Hidden::default())
            .drawing
            .clone();
        let target = Placed::of(&doc, &drawing, Mode::Model);
        let view = CoordinatesView::of(target.as_ref(), &doc);
        assert!(view.position.unwrap().abs_diff_eq(placed.position, 1e-3));
        assert!(
            view.size
                .unwrap()
                .abs_diff_eq(Vec3::new(200.0, 100.0, 100.0), 1e-2)
        );
        assert!((view.rotation.unwrap().x - 90.0).abs() < 1e-3);

        // Nothing selected: nothing to show.
        doc.clear_selection();
        let drawing = cache
            .update(&doc, None, &crate::drawing::Hidden::default())
            .drawing
            .clone();
        let target = Placed::of(&doc, &drawing, Mode::Model);
        assert_eq!(
            CoordinatesView::of(target.as_ref(), &doc),
            CoordinatesView::default()
        );
    }
}
