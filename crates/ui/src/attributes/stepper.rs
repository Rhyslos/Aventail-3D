//! Value fields with step arrows: drag the number, click and type one, or
//! click the small arrows beside it to nudge it up or down a step (Shift
//! for ten steps), for fine tuning.

use crate::number_field::NumberField;
use crate::text::tr;
use crate::theme;
use crate::units::Units;
use egui::{Rect, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};

/// Width of the number part of a field.
pub(super) const NUMBER_WIDTH: f32 = 110.0;
/// Height of a field.
const HEIGHT: f32 = 20.0;

/// What happened to a field this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Touched {
    /// The value changed.
    pub(crate) changed: bool,
    /// A new drag, typing or click began: a new undo step.
    pub(crate) began: bool,
}

/// A length field (stored in centimetres, shown in `units`), with step
/// arrows. Kept between `min` and `max` centimetres.
pub(crate) fn length(
    ui: &mut Ui,
    cm: &mut f32,
    (min, max): (f32, f32),
    units: Units,
    label: &str,
) -> Touched {
    let mut shown = units.from_cm(*cm);
    let range = units.from_cm(min)..=units.from_cm(max);
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(&mut shown)
                .range(range.clone())
                .speed(units.drag_speed())
                .max_decimals(units.decimals())
                .custom_formatter(move |value, _| units.number(value))
                .suffix(format!(" {}", units.symbol())),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            shown = (shown + units.step() * f64::from(steps)).clamp(*range.start(), *range.end());
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    if touched.changed {
        *cm = units.to_cm(shown);
    }
    touched
}

/// How a tool's amount is shown: what it is times `per`, with `sign` after
/// it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shown {
    /// Centimetres, in the project's units.
    Length(Units),
    /// A share, as a percentage.
    Percent,
}

impl Shown {
    fn of(self, value: f32) -> f64 {
        match self {
            Self::Length(units) => units.from_cm(value),
            Self::Percent => f64::from(value) * 100.0,
        }
    }

    fn back(self, shown: f64) -> f32 {
        match self {
            Self::Length(units) => units.to_cm(shown),
            Self::Percent => (shown / 100.0) as f32,
        }
    }

    /// `value` in words: "20 cm", "50%".
    pub(super) fn words(self, value: f32) -> String {
        match self {
            Self::Length(units) => units.format(value),
            Self::Percent => crate::trf!("{}%", whole_or_tenth(f64::from(value) * 100.0)),
        }
    }
}

/// What was done to an [`amount`] this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Entered {
    /// It is another number now.
    pub(super) changed: bool,
    /// Enter was pressed on it with nothing new typed: do it.
    pub(super) done: bool,
}

/// A number a tool works by, with step arrows ([decision 0374](../../../../docs/decisions/0374-tools-by-number.md)).
/// Steps and drags stop at `low` and `high`; a number typed outside them
/// isn't bent to fit but refused, with `refusal` (told whether it was too
/// low) saying why.
pub(super) fn amount(
    ui: &mut Ui,
    value: &mut f32,
    (low, high): (f32, f32),
    shown_as: Shown,
    label: &str,
    refusal: impl Fn(bool) -> String,
) -> Entered {
    let was = *value;
    let mut shown = shown_as.of(was);
    let (least, most) = (shown_as.of(low), shown_as.of(high));
    let mut out = Entered::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let field = NumberField::new(&mut shown);
        let field = match shown_as {
            Shown::Length(units) => field
                .speed(units.drag_speed())
                .max_decimals(units.decimals())
                .custom_formatter(move |value, _| units.number(value))
                .suffix(format!(" {}", units.symbol())),
            Shown::Percent => field
                .speed(0.5)
                .max_decimals(1)
                .custom_formatter(|v, _| whole_or_tenth(v))
                .suffix("%"),
        };
        let response = ui.add_sized(vec2(NUMBER_WIDTH, HEIGHT), field);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        let step = match shown_as {
            Shown::Length(units) => units.step(),
            Shown::Percent => 1.0,
        };
        let typed = response.changed() && !response.dragged() && !response.drag_stopped();
        if steps != 0 {
            shown += step * f64::from(steps);
        } else if typed && !(least..=most).contains(&shown) {
            let still = crate::trf!("It is still {}.", shown_as.words(was));
            crate::number_field::say(
                ui.ctx(),
                crate::trf!("{} {}", refusal(shown < least), still),
            );
            return;
        }
        if steps != 0 || response.changed() {
            *value = shown_as.back(shown.clamp(least, most));
            out.changed = *value != was;
        }
        out.done = response.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !out.changed
            && !crate::number_field::was_refused(ui.ctx());
    });
    out
}

/// An angle field in degrees with step arrows (a degree a step), kept
/// between `low` and `high`.
pub(super) fn degrees(
    ui: &mut Ui,
    value: &mut f32,
    (low, high): (f32, f32),
    label: &str,
) -> Touched {
    let mut shown = f64::from(*value);
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(&mut shown)
                .range(f64::from(low)..=f64::from(high))
                .speed(0.5)
                .max_decimals(1)
                .custom_formatter(|v, _| crate::units::degrees_text(v))
                .suffix("°"),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            shown = (shown + f64::from(steps)).clamp(f64::from(low), f64::from(high));
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    if touched.changed {
        *value = shown as f32;
    }
    touched
}

/// A small length field shown in millimetres whatever the units (stored
/// in centimetres, kept between `min` and `max` centimetres), with step
/// arrows of a tenth of a millimetre: for distances too small for the
/// usual length fields, such as Weld by distance's (decision 0152).
pub(super) fn millimetres(
    ui: &mut Ui,
    cm: &mut f32,
    (min, max): (f32, f32),
    label: &str,
) -> Touched {
    let mut shown = f64::from(*cm) * 10.0;
    let (low, high) = (f64::from(min) * 10.0, f64::from(max) * 10.0);
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(&mut shown)
                .range(low..=high)
                .speed(0.01)
                .max_decimals(2)
                .suffix(format!(" {}", tr("mm"))),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            shown = (shown + 0.1 * f64::from(steps)).clamp(low, high);
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    if touched.changed {
        *cm = (shown / 10.0) as f32;
    }
    touched
}

/// A percentage as it reads best: "100", or "12.5" when it has a tenth.
fn whole_or_tenth(percent: f64) -> String {
    if (percent - percent.round()).abs() < 0.05 {
        format!("{percent:.0}")
    } else {
        format!("{percent:.1}")
    }
}

/// A share shown as a percentage with step arrows (a percent a step),
/// kept between `low` and `high` (as shares: 1 is 100%).
pub(crate) fn percent(
    ui: &mut Ui,
    value: &mut f32,
    (low, high): (f32, f32),
    label: &str,
) -> Touched {
    let mut shown = f64::from(*value) * 100.0;
    let (low, high) = (f64::from(low) * 100.0, f64::from(high) * 100.0);
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(&mut shown)
                .range(low..=high)
                .speed(0.5)
                .max_decimals(1)
                .custom_formatter(|v, _| whole_or_tenth(v))
                .suffix("%"),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            shown = (shown + f64::from(steps)).clamp(low, high);
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    if touched.changed {
        *value = (shown / 100.0) as f32;
    }
    touched
}

/// A number field with step arrows (`step` a step, `decimals` shown),
/// kept between `low` and `high`.
pub(super) fn number(
    ui: &mut Ui,
    value: &mut f32,
    (low, high): (f32, f32),
    (step, decimals): (f32, usize),
    label: &str,
) -> Touched {
    let mut shown = f64::from(*value);
    let (low, high) = (f64::from(low), f64::from(high));
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(&mut shown)
                .range(low..=high)
                .speed(f64::from(step) / 4.0)
                .max_decimals(decimals),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            shown = (shown + f64::from(step) * f64::from(steps)).clamp(low, high);
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    if touched.changed {
        *value = shown as f32;
    }
    touched
}

/// A whole-number field with step arrows, kept between `low` and `high`.
pub(super) fn count(ui: &mut Ui, value: &mut u32, (low, high): (u32, u32), label: &str) -> Touched {
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(value).range(low..=high).speed(0.05),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            let moved = i64::from(*value) + i64::from(steps);
            *value = u32::try_from(moved.clamp(i64::from(low), i64::from(high))).unwrap_or(low);
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    touched
}

/// A large whole-number field (thousands or millions: a triangle count)
/// with step arrows of `step`, kept between `low` and `high`. A drag
/// moves it by about half a percent of its value a point, so it is quick
/// at any size.
pub(super) fn big_count(
    ui: &mut Ui,
    value: &mut u32,
    (low, high): (u32, u32),
    step: u32,
    label: &str,
) -> Touched {
    let mut touched = Touched::default();
    crate::fitting::next_line_under(ui, super::FIELD_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let speed = (f64::from(*value) * 0.005).max(1.0);
        let response = ui.add_sized(
            vec2(NUMBER_WIDTH, HEIGHT),
            NumberField::new(value).range(low..=high).speed(speed),
        );
        touched = touched_by(&response);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::DragValue, true, label));
        let steps = arrows(ui, label, response.id);
        if steps != 0 {
            let moved = i64::from(*value) + i64::from(steps) * i64::from(step);
            *value = u32::try_from(moved.clamp(i64::from(low), i64::from(high))).unwrap_or(low);
            touched = Touched {
                changed: true,
                began: true,
            };
        }
    });
    touched
}

fn touched_by(response: &egui::Response) -> Touched {
    Touched {
        changed: response.changed(),
        began: response.drag_started() || response.gained_focus() || response.clicked(),
    }
}

/// Two small arrows stacked beside a field: up adds a step, down takes
/// one away (ten with Shift held). Returns the steps clicked this frame.
/// Their ids come from `field`, the id of the number beside them, so two
/// fields with the same name in one place (each level's "Shown from")
/// never share arrows.
fn arrows(ui: &mut Ui, label: &str, field: egui::Id) -> i32 {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, HEIGHT), Sense::hover());
    let half = rect.height() / 2.0;
    let up = Rect::from_min_size(rect.min, vec2(rect.width(), half));
    let down = Rect::from_min_size(
        pos2(rect.min.x, rect.min.y + half),
        vec2(rect.width(), half),
    );
    let shift = ui.input(|i| i.modifiers.shift);
    let size = if shift { 10 } else { 1 };
    let mut steps = 0;
    for (area, sign, name) in [(up, 1, tr("Increase")), (down, -1, tr("Decrease"))] {
        let response = ui.interact(area, field.with(("arrow", sign)), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, true, crate::trf!("{} {}", name, label))
        });
        // (The arrow keys do it with the keyboard on the number.)
        crate::focus::for_the_mouse(&response);
        let color = if response.hovered() {
            theme::TEXT_STRONG
        } else {
            theme::TEXT_WEAK
        };
        let c = area.center();
        let (tip, base) = if sign > 0 { (-2.5, 2.0) } else { (2.5, -2.0) };
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + vec2(-3.5, base),
                c + vec2(3.5, base),
                c + vec2(0.0, tip),
            ],
            color,
            Stroke::NONE,
        ));
        let clicked = response
            .on_hover_text(crate::trf!("{} by one step (Shift: ten steps)", name))
            .clicked();
        if clicked {
            steps += sign * size;
        }
    }
    steps
}
