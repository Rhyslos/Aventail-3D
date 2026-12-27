//! The rows for the brush's form in the Paint tab ([decision 0349](../../../../docs/decisions/0349-better-brushes.md)):
//! under Shape its picture, how flat it is and which way it lies, and how
//! rough a chalk or dry brush is; and a closed section for how its dabs
//! vary, so the many sliders are there for whoever looks for them.

use super::folds::fold;
use super::{BrushSettings, label};
use crate::number_field::NumberField;
use crate::paint_bar::{Shown, fill_field, weak};
use crate::sculpt_tab::{SculptSettings, alpha_name};
use crate::text::tr;
use egui::Ui;
use fileio::preset::TipRef;
use paint::{Form, Grain, Tip, Turns, Vary};
use sculpt::Alpha;
use sculpt::alpha::Made;
use std::sync::Arc;

/// The accessible names of the rows' fields.
pub(crate) const ROUNDNESS: &str = crate::text!("Brush roundness");
pub(crate) const ANGLE: &str = crate::text!("Brush angle");
pub(crate) const COARSE: &str = crate::text!("Brush grain coarseness");
pub(crate) const MUCH: &str = crate::text!("Brush grain amount");

/// A share as a bar: "50%".
const PERCENT: Shown = Shown {
    scale: 100.0,
    suffix: "%",
    decimals: 0,
    eased: false,
    size: false,
};

/// Every picture a tip can be: those made in code, then the person's own.
pub(crate) fn every_picture(sculpt: &SculptSettings) -> Vec<Arc<Alpha>> {
    let mut all: Vec<_> = Made::FOR_PAINTING.map(sculpt::alpha::made).into();
    all.extend(sculpt.own_alphas.iter().flatten().cloned());
    all
}

/// The picture the brush paints with, in the list of them all.
fn picture_row(ui: &mut Ui, settings: &mut BrushSettings, sculpt: &mut SculptSettings) {
    label(
        ui,
        tr("Picture"),
        tr(
            "The greyscale picture each dab stamps: white lays paint fully, black none. The \
             shelf's Tips tab shows them all, and takes pictures of your own",
        ),
    );
    let all = every_picture(sculpt);
    let chosen = settings.picture.and_then(|p| p.find(&all));
    let name = chosen.as_deref().map_or(tr("None"), alpha_name).to_string();
    egui::ComboBox::from_id_salt("brush_tip_picture")
        .selected_text(name)
        .show_ui(ui, |ui| {
            for alpha in &all {
                let this = Some(TipRef::of(alpha));
                ui.selectable_value(&mut settings.picture, this, alpha_name(alpha));
            }
            if ui.button(tr("Add a picture…")).clicked() {
                sculpt.alpha_asked = true;
                ui.close();
            }
        });
    ui.end_row();
}

/// A way of turning's name.
fn turns_name(turns: Turns) -> &'static str {
    match turns {
        Turns::Stroke => tr("With the stroke"),
        Turns::Fixed => tr("Stays as it is"),
        Turns::Pen => tr("With the pen"),
    }
}

/// What it does.
fn turns_help(turns: Turns) -> &'static str {
    match turns {
        Turns::Stroke => tr(
            "The tip's top points the way you stroke, so a flat brush always paints with its \
             whole width, and leaves lie along a branch",
        ),
        Turns::Fixed => tr(
            "The tip's top points up the view however you stroke: thick and thin lines, as with \
             a broad pen",
        ),
        Turns::Pen => tr(
            "The tip's top points where your pen leans. With a mouse, or a pen held upright, it \
             goes with the stroke",
        ),
    }
}

/// Picture, Roundness, Angle, Turns and the grain, under Shape.
pub(super) fn form_rows(ui: &mut Ui, settings: &mut BrushSettings, sculpt: &mut SculptSettings) {
    if settings.brush.tip == Tip::Picture {
        picture_row(ui, settings, sculpt);
    }
    label(
        ui,
        tr("Roundness"),
        tr(
            "How high the tip is beside its width: 100% as high as wide, 20% a flat brush. Flat \
             brushes leave the broad, plain strokes hand-painted textures are blocked in with",
        ),
    );
    let brush = &mut settings.brush;
    fill_field(
        ui,
        tr(ROUNDNESS),
        &mut brush.form.roundness,
        (Form::FLATTEST, 1.0),
        PERCENT,
    );
    ui.end_row();
    let round = brush.is_round();
    label(
        ui,
        tr("Angle"),
        tr(
            "How far the tip is turned from where it points. Ctrl + left drag up and down turns \
             it too",
        ),
    );
    ui.add_enabled_ui(!round, |ui| {
        let form = &mut settings.brush.form;
        let response = ui.add(
            NumberField::new(&mut form.angle)
                .range(-180.0..=180.0)
                .speed(1.0)
                .max_decimals(0)
                .suffix("°"),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, tr(ANGLE))
        });
        response.on_disabled_hover_text(tr("A round brush looks the same however it is turned"));
    });
    ui.end_row();
    label(
        ui,
        tr("Turns"),
        tr("Whether the tip turns as you paint, and with what"),
    );
    ui.add_enabled_ui(!round, |ui| {
        let turns = &mut settings.brush.form.turns;
        egui::ComboBox::from_id_salt("brush_turns")
            .selected_text(turns_name(*turns))
            .show_ui(ui, |ui| {
                for t in Turns::ALL {
                    ui.selectable_value(turns, t, turns_name(t))
                        .on_hover_text(turns_help(t));
                }
            })
            .response
            .on_hover_text(turns_help(settings.brush.form.turns))
            .on_disabled_hover_text(tr("A round brush looks the same however it is turned"));
    });
    ui.end_row();
    if matches!(settings.brush.tip, Tip::Chalk | Tip::DryBrush) {
        grain_row(ui, settings);
    }
}

/// How coarse a chalk or dry brush is, and how much of that shows.
fn grain_row(ui: &mut Ui, settings: &mut BrushSettings) {
    label(
        ui,
        tr("Grain"),
        tr(
            "How rough the brush is. The first number is how coarse: small for fine paper or \
             many thin hairs, large for rough stone or few thick ones. The second is how much of \
             it shows: 0% paints whole, 50% is the standard, 100% leaves most of the surface bare",
        ),
    );
    let Grain { coarse, much } = &mut settings.brush.form.grain;
    ui.horizontal(|ui| {
        let eased = Shown {
            eased: true,
            ..PERCENT
        };
        fill_field(ui, tr(COARSE), coarse, Grain::COARSE, eased)
            .on_hover_text(tr("How coarse the grain is"));
        fill_field(ui, tr(MUCH), much, (0.0, 1.0), PERCENT)
            .on_hover_text(tr("How much of the grain shows"));
    });
    ui.end_row();
}

/// What each slider of the section is called, what it does, and its field's
/// accessible name, in [`Vary::to_array`]'s order.
const VARIES: [(&str, &str, &str); 7] = [
    (
        crate::text!("Size"),
        crate::text!("How much smaller some dabs are: the biggest are the brush's own size"),
        crate::text!("Size varies"),
    ),
    (
        crate::text!("Angle"),
        crate::text!("How far dabs are turned either way: at 100% they lie every way"),
        crate::text!("Angle varies"),
    ),
    (
        crate::text!("Place"),
        crate::text!(
            "How far dabs land beside the stroke, in the brush's own widths: scattered leaves, \
             drops and gravel"
        ),
        crate::text!("Place varies"),
    ),
    (
        crate::text!("Strength"),
        crate::text!("How much weaker some dabs are"),
        crate::text!("Strength varies"),
    ),
    (
        crate::text!("Hue"),
        crate::text!(
            "How far dabs' colours go round the colour wheel, either way. A little (5%) makes \
             one green a hedge"
        ),
        crate::text!("Hue varies"),
    ),
    (
        crate::text!("Saturation"),
        crate::text!("How much stronger or greyer dabs' colours are"),
        crate::text!("Saturation varies"),
    ),
    (
        crate::text!("Lightness"),
        crate::text!("How much lighter or darker dabs' colours are"),
        crate::text!("Lightness varies"),
    ),
];

/// The section for how dabs vary, closed to start with: what varies is said
/// beside its name.
pub(super) fn vary_section(ui: &mut Ui, settings: &mut BrushSettings) {
    let paints = settings.brush.kind == paint::BrushKind::Paint;
    let mut all = settings.brush.form.vary.to_array();
    // Colours are for brushes that lay one.
    let shown = if paints { 7 } else { 4 };
    let mut on: Vec<String> = all[..4]
        .iter()
        .zip(VARIES)
        .filter(|(v, _)| **v > 0.0)
        .map(|(_, (name, ..))| tr(name).to_lowercase())
        .collect();
    // One word for the three, or the line is too long for the panel.
    if all[4..shown].iter().any(|v| *v > 0.0) {
        on.push(tr("Colour").to_lowercase());
    }
    let aside = if on.is_empty() {
        tr("off").to_string()
    } else {
        on.join(", ")
    };
    fold(
        ui,
        "vary",
        crate::text!("Varies from dab to dab"),
        &aside,
        false,
        |ui| {
            crate::fitting::settings_grid(
                ui,
                "attributes_vary",
                (egui::vec2(8.0, 6.0), 230.0),
                |ui| {
                    for (i, (name, help, field)) in VARIES.into_iter().enumerate().take(shown) {
                        label(ui, tr(name), tr(help));
                        let most = if i == 2 { Vary::MOST_PLACE } else { 1.0 };
                        // Mostly a little is wanted: the low end gets more
                        // of the bar.
                        let eased = Shown {
                            eased: true,
                            ..PERCENT
                        };
                        fill_field(ui, tr(field), &mut all[i], (0.0, most), eased)
                            .on_hover_text(tr(help));
                        ui.end_row();
                    }
                },
            );
            ui.horizontal(|ui| {
                let any = settings.brush.form.vary.is_any();
                if ui
                    .add_enabled(any, egui::Button::new(tr("All to 0")))
                    .on_hover_text(tr("Every dab like the brush again"))
                    .clicked()
                {
                    all = [0.0; 7];
                }
                weak(ui, tr("0% is not at all"));
            });
        },
    );
    settings.brush.form.vary = Vary::from_array(all);
}
