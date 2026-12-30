//! A Colour change layer's settings ([decision 0348](../../../../docs/decisions/0348-colour-change-layers.md)):
//! what it works on, the ready looks, the sliders, the colours that become
//! others and the run of colours.

use crate::attributes::colour_picker;
use crate::attributes::section;
use crate::focus::{When, WhyNot};
use crate::number_field::NumberSlider;
use crate::text::tr;
use crate::theme;
use egui::{RichText, Ui, vec2};
use paint::colour_change::MAX_SWAPS;
use paint::{ColourChange, ColourLook, ColourSwap, TextureSet};

/// A new layer's name, and what its row says it is.
pub(crate) const COLOUR_CHANGE: &str = crate::text!("Colour change");

/// The list of ready looks.
pub(crate) const LOOK_LABEL: &str = crate::text!("Choose a look…");

/// The button that puts every slider back.
pub(crate) const MIDDLE_LABEL: &str = crate::text!("All to the middle");

/// The button that waits for a click on the model.
pub(crate) const PICK_LABEL: &str = crate::text!("+ Pick on the model");

/// The switch for the run of colours.
pub(crate) const RUN_LABEL: &str = crate::text!("Dark to light becomes these colours");

/// What was done to the settings: the undo step, and whether it is a drag
/// (one step however long it is).
pub(super) struct Did {
    pub(super) label: &'static str,
    pub(super) drag: bool,
}

/// What the rows are drawn from besides the settings.
pub(super) struct About<'a> {
    pub(super) set: &'a TextureSet,
    pub(super) path: &'a [usize],
    /// Tells this layer's swatches from another's.
    pub(super) id: egui::Id,
}

/// A look's name, as listed.
pub(crate) fn look_name(look: ColourLook) -> &'static str {
    match look {
        ColourLook::Warmer => tr("Warmer"),
        ColourLook::Cooler => tr("Cooler"),
        ColourLook::Stronger => tr("Stronger"),
        ColourLook::Faded => tr("Faded"),
        ColourLook::DarkerShadows => tr("Darker shadows"),
        ColourLook::Night => tr("Night"),
    }
}

/// What a look is good for.
fn look_hint(look: ColourLook) -> &'static str {
    match look {
        ColourLook::Warmer => tr("Everything a little towards orange, as in evening sun"),
        ColourLook::Cooler => tr("Everything a little towards blue"),
        ColourLook::Stronger => tr("Stronger colours and a little more contrast"),
        ColourLook::Faded => tr("Weaker colours, the dark parts gone pale: old cloth and paint"),
        ColourLook::DarkerShadows => tr("Deeper dark parts, the rest as it was"),
        ColourLook::Night => tr("Dark, cool and pale, as by moonlight"),
    }
}

/// What the layer at `path` works on, in a line.
pub(super) fn works_on(set: &TextureSet, path: &[usize]) -> String {
    let name = |path: &[usize]| set.layer(path).map(|l| l.name.clone()).unwrap_or_default();
    let Some((index, group)) = path.split_last() else {
        return String::new();
    };
    let at = |index: usize| [group, &[index]].concat();
    if set.layer(path).is_some_and(|l| l.clipped) {
        let mut under = (0..*index).rev().map(at);
        let base = under.find(|p| set.layer(p).is_some_and(|l| !l.clipped));
        return match base {
            Some(base) => crate::trf!("Changes the colours of {} only.", name(&base)),
            None => tr("Clipped, but there is no layer under it to change.").to_string(),
        };
    }
    if *index == 0 {
        return tr(
            "There is nothing under it to change yet: drag it above the layers it should change.",
        )
        .to_string();
    }
    if group.is_empty() {
        tr("Changes the colours of every layer under it.").to_string()
    } else {
        crate::trf!("Changes the colours under it in the group {}.", name(group))
    }
}

/// The settings' rows, under the layer's own. What was done, if anything.
pub(super) fn show(
    ui: &mut Ui,
    change: &mut ColourChange,
    about: &About<'_>,
    dragging: &mut bool,
) -> Option<Did> {
    let mut did = None;
    section(ui, tr(COLOUR_CHANGE));
    let mut told = works_on(about.set, about.path);
    if about.set.realism {
        told = format!(
            "{told} {}",
            tr("Roughness, metal, glow and height stay as they are.")
        );
    }
    ui.label(RichText::new(told).small().color(theme::TEXT_WEAK));
    ui.add_space(2.0);
    crate::fitting::settings_grid(
        ui,
        "paint_colour_change",
        (vec2(8.0, 4.0), crate::fitting::NARROW),
        |ui| {
            look_row(ui, change, &mut did);
            slider_rows(ui, change, dragging, &mut did);
        },
    );
    swap_rows(ui, change, about, dragging, &mut did);
    run_rows(ui, change, &mut did);
    did
}

fn look_row(ui: &mut Ui, change: &mut ColourChange, did: &mut Option<Did>) {
    let name = ui.label(tr("Look"));
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("paint_colour_look")
            .selected_text(tr(LOOK_LABEL))
            .show_ui(ui, |ui| {
                for look in ColourLook::ALL {
                    if ui
                        .selectable_label(look.on(change) == *change, look_name(look))
                        .on_hover_text(look_hint(look))
                        .clicked()
                    {
                        *change = look.on(change);
                        *did = Some(Did {
                            label: crate::text!("Choose a look"),
                            drag: false,
                        });
                    }
                }
            })
            .response
            .labelled_by(name.id)
            .on_hover_text(tr("A start: it sets the sliders, to go on from"));
        let middle = ColourChange {
            swaps: change.swaps.clone(),
            near: change.near,
            run_on: change.run_on,
            run: change.run,
            ..ColourChange::default()
        };
        if ui
            .add_when(
                middle != *change,
                tr("Every slider is at 0 already"),
                egui::Button::new(tr(MIDDLE_LABEL)),
            )
            .on_hover_text(tr("Every slider back to 0, where it changes nothing"))
            .clicked()
        {
            *change = middle;
            *did = Some(Did {
                label: crate::text!("Put the colour sliders back"),
                drag: false,
            });
        }
    });
    ui.end_row();
}

fn slider_rows(ui: &mut Ui, change: &mut ColourChange, dragging: &mut bool, did: &mut Option<Did>) {
    let mut row = |ui: &mut Ui, (name, hint): (&str, &str), value: &mut f32, most: f32, unit| {
        ui.label(name).on_hover_text(hint);
        // Whole numbers, so the slider's rounding isn't taken as a change.
        let shown = if unit == "°" { 1.0 } else { 100.0 };
        let mut number = (*value * shown).round();
        let response = ui.add(
            NumberSlider::new(&mut number, -most..=most)
                .suffix(unit)
                .max_decimals(0),
        );
        if response.dragged() || response.has_focus() {
            *dragging = true;
        }
        if response.changed() {
            *value = (number / shown).clamp(-most / shown, most / shown);
            *did = Some(Did {
                label: crate::text!("Change colours"),
                drag: true,
            });
        }
        ui.end_row();
    };
    let words = (
        tr("Hue"),
        tr("Turns every colour round the colour wheel: 180° is the opposite colour"),
    );
    row(ui, words, &mut change.hue, 180.0, "°");
    let words = [
        (
            tr("Saturation"),
            tr("How strong the colours are: -100% is grey"),
        ),
        (
            tr("Lightness"),
            tr("Lighter or darker. Black and white stay, and no two shades become one"),
        ),
        (
            tr("Contrast"),
            tr("Light and dark further apart, or closer together"),
        ),
        (
            tr("Warmth"),
            tr("Towards orange, or towards blue under 0, as light as before"),
        ),
        (
            tr("Dark parts"),
            tr("The dark parts alone, lighter or darker"),
        ),
        (
            tr("Light parts"),
            tr("The light parts alone, lighter or darker"),
        ),
    ];
    for (words, value) in words.into_iter().zip(change.sliders_mut()) {
        row(ui, words, value, 100.0, "%");
    }
}

/// The swatch showing a colour to change, of the `n`th pair.
fn from_id(layer: egui::Id, n: usize) -> egui::Id {
    layer.with(("swap_from", n))
}

/// Whether the colour picked next is one of this layer's to change: what
/// lies under the layer is what it goes by, not what it makes of it.
pub(super) fn picks_from_under(ctx: &egui::Context, layer: egui::Id) -> bool {
    let waits = |id| colour_picker::swatch_pick_waits_for(ctx, id);
    waits(layer.with("swap_new")) || (0..MAX_SWAPS).any(|n| waits(from_id(layer, n)))
}

fn swap_rows(
    ui: &mut Ui,
    change: &mut ColourChange,
    about: &About<'_>,
    dragging: &mut bool,
    did: &mut Option<Did>,
) {
    ui.add_space(4.0);
    ui.label(tr("One colour becomes another")).on_hover_text(tr(
        "Pick a colour on the model, then choose what it should be. Its lighter and darker \
             shades, and what else is near it, go along",
    ));
    let mut gone = None;
    for (n, swap) in change.swaps.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let colours = [
                (&mut swap.from, tr("Colour to change"), from_id(about.id, n)),
                (&mut swap.to, tr("What it becomes"), to_id(about.id, n)),
            ];
            for (at, (colour, label, id)) in colours.into_iter().enumerate() {
                if at == 1 {
                    ui.label("→");
                }
                let mut rgba = [colour[0], colour[1], colour[2], 255];
                let label = crate::trf!("{} {}", label, n + 1);
                if colour_picker::swatch(ui, id, &mut rgba, &label) {
                    *colour = [rgba[0], rgba[1], rgba[2]];
                    *did = Some(Did {
                        label: crate::text!("Change a colour into another"),
                        drag: true,
                    });
                }
            }
            let leave = ui.small_button("×");
            if crate::focus::call(leave, crate::trf!("Leave colour {} as it was", n + 1))
                .on_hover_text(tr("Leave this colour as it was"))
                .clicked()
            {
                gone = Some(n);
            }
        });
    }
    if let Some(n) = gone {
        change.swaps.remove(n);
        *did = Some(Did {
            label: crate::text!("Leave a colour as it was"),
            drag: false,
        });
    }
    let new = about.id.with("swap_new");
    if let Some(colour) = colour_picker::take_swatch_pick(ui.ctx(), new)
        && change.swaps.len() < MAX_SWAPS
    {
        change.swaps.push(ColourSwap {
            from: colour,
            to: colour,
        });
        // What it becomes is chosen next.
        let id = to_id(about.id, change.swaps.len() - 1);
        colour_picker::open_swatch(ui.ctx(), id, colour);
        *did = Some(Did {
            label: crate::text!("Pick a colour to change"),
            drag: false,
        });
    }
    let waits = colour_picker::swatch_pick_waits_for(ui.ctx(), new);
    let words = if waits {
        tr("Click a colour on the model…")
    } else {
        tr(PICK_LABEL)
    };
    let full = change.swaps.len() >= MAX_SWAPS;
    if ui
        .add_enabled(
            !full,
            egui::Button::selectable(waits, words).frame_when_inactive(true),
        )
        .on_hover_text(tr(
            "Then click the colour on the model or in the UV Editor, and choose what it becomes",
        ))
        .greyed_because(tr(
            "A layer changes four colours at most: add another Colour change layer for more",
        ))
        .clicked()
    {
        if waits {
            colour_picker::cancel_swatch_pick(ui.ctx());
        } else {
            colour_picker::wait_for_swatch_pick(ui.ctx(), new);
        }
    }
    if !change.swaps.is_empty() {
        ui.horizontal(|ui| {
            ui.label(tr("How near")).on_hover_text(tr(
                "How like the picked colour something has to be to go along. Too little leaves \
                 its darkest or lightest shades behind; too much takes other things with it",
            ));
            let mut percent = (change.near * 100.0).round();
            let response = ui.add(
                NumberSlider::new(&mut percent, 0.0..=100.0)
                    .suffix("%")
                    .max_decimals(0),
            );
            if response.dragged() || response.has_focus() {
                *dragging = true;
            }
            if response.changed() {
                change.near = (percent / 100.0).clamp(0.0, 1.0);
                *did = Some(Did {
                    label: crate::text!("Change how near a colour has to be"),
                    drag: true,
                });
            }
        });
    }
}

/// The swatch showing what the `n`th colour becomes.
fn to_id(layer: egui::Id, n: usize) -> egui::Id {
    layer.with(("swap_to", n))
}

fn run_rows(ui: &mut Ui, change: &mut ColourChange, did: &mut Option<Did>) {
    ui.add_space(4.0);
    if ui
        .checkbox(&mut change.run_on, tr(RUN_LABEL))
        .on_hover_text(tr(
            "The darkest parts take the first colour, the lightest the last, and those between \
             the ones between, whatever they were painted with: a sepia look, a sunset, or one \
             colour scheme over everything",
        ))
        .changed()
    {
        *did = Some(Did {
            label: crate::text!("Turn the run of colours on or off"),
            drag: false,
        });
    }
    if change.run_on
        && let Some(run) = crate::material::box_rows::gradient_editor(
            ui,
            "colour_change_run",
            tr("What dark (left) to light (right) becomes"),
            change.run,
        )
    {
        change.run = run;
        *did = Some(Did {
            label: crate::text!("Change the run of colours"),
            drag: true,
        });
    }
}

/// The colours the row's picture shows changed: wood, metal and cloth.
const SAMPLES: [[u8; 3]; 3] = [[176, 116, 64], [120, 134, 156], [184, 52, 50]];

/// A Colour change layer's picture: three colours, and beside them what
/// they become.
pub(super) fn picture(painter: &egui::Painter, rect: egui::Rect, change: &ColourChange) {
    let height = rect.height() / SAMPLES.len() as f32;
    for (n, colour) in SAMPLES.into_iter().enumerate() {
        let top = rect.top() + height * n as f32;
        let to = (change.changed(colour.map(|v| f32::from(v) / 255.0)))
            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        for (colour, x) in [
            (colour, rect.left()..=rect.center().x),
            (to, rect.center().x..=rect.right()),
        ] {
            let part = egui::Rect::from_x_y_ranges(x, top..=top + height);
            painter.rect_filled(part, 0.0, colour_picker::to_color(colour));
        }
    }
}
