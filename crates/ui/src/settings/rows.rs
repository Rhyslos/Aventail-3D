//! How a setting's row is drawn and changed: by what kind of value it is,
//! so every switch, choice and number in the Settings window looks and
//! works the same.
//!
//! A row's control is one stop for `Tab`; what is inside it (the choices
//! side by side, a slider's number) is reached with the arrow keys or the
//! mouse. [`Row::step`] is what `Left` and `Right` do.

use super::choices::Choice;
use super::held::{At, Held, Own};
use crate::dialog;
use crate::number_field::{NumberField, NumberSlider};
use crate::text::tr;
use crate::theme;
use config::{Setting, Settings, Unit, Value};
use egui::{
    Color32, Response, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, vec2,
};

/// How wide a slider is.
const SLIDER_WIDTH: f32 = 150.0;
/// How wide a list of choices is.
const LIST_WIDTH: f32 = 236.0;
/// The least anything to click is, across and down, in points.
pub(super) const TARGET: f32 = 24.0;
/// The most choices shown side by side.
const SIDE_BY_SIDE: usize = 4;

/// A setting that has a row in the Settings window, whatever its type.
pub(crate) trait Row: Held {
    /// What stands under its name, in English; empty for nothing.
    fn says(&self) -> &'static str;
    /// More about it, in English; empty for nothing.
    fn tip(&self) -> &'static str;
    /// Other words for it, in English.
    fn words(&self) -> &'static str;
    /// Whether it waits under More.
    fn rare(&self) -> bool;
    /// Whether it does anything with the settings as they are.
    fn works(&self, settings: &Settings) -> bool;
    /// Its value in `settings`, in words.
    fn value(&self, settings: &Settings) -> String;
    /// Its choices with what they do, or what numbers it takes; empty for a
    /// switch or a colour.
    fn choices(&self) -> Vec<(String, &'static str)>;
    /// Draws its control and changes `settings` with it. What is given back
    /// is what the keyboard stops at.
    fn control(&self, ui: &mut Ui, settings: &mut Settings) -> Response;
    /// `Right` (`by` above nothing) or `Left`.
    fn step(&self, settings: &mut Settings, by: i32);

    /// Whether it is on or off.
    fn is_tick(&self) -> bool {
        self.choices().is_empty() && !self.standard().starts_with('#')
    }

    /// Its standard value, in words.
    fn standard(&self) -> String {
        self.value(&Settings::default())
    }
}

/// A kind of value that can be shown and changed in a row.
pub(crate) trait Shown: Value + Sync + 'static {
    /// In words.
    fn in_words(&self, setting: &Setting<Self>) -> String;
    /// See [`Row::choices`].
    fn every(setting: &Setting<Self>) -> Vec<(String, &'static str)>;
    /// See [`Row::control`].
    fn draw(&mut self, ui: &mut Ui, setting: &Setting<Self>) -> Response;
    /// See [`Row::step`].
    fn stepped(&mut self, setting: &Setting<Self>, by: i32);
}

macro_rules! rows {
    ($($kind:ident)+) => {$(
        impl<T: Shown> Row for $kind<T> {
            fn says(&self) -> &'static str {
                self.setting().says
            }
            fn tip(&self) -> &'static str {
                self.setting().tip
            }
            fn words(&self) -> &'static str {
                self.setting().words
            }
            fn rare(&self) -> bool {
                self.setting().rare
            }
            fn works(&self, settings: &Settings) -> bool {
                self.setting().works.is_none_or(|works| works(settings))
            }
            fn value(&self, settings: &Settings) -> String {
                let setting = self.setting();
                settings.get(&setting).in_words(&setting)
            }
            fn choices(&self) -> Vec<(String, &'static str)> {
                T::every(&self.setting())
            }
            fn control(&self, ui: &mut Ui, settings: &mut Settings) -> Response {
                let setting = self.setting();
                let shown = settings.get(&setting);
                let mut value = shown.clone();
                let response = value.draw(ui, &setting);
                if value != shown {
                    settings.set(&setting, value);
                }
                response
            }
            fn step(&self, settings: &mut Settings, by: i32) {
                let setting = self.setting();
                let shown = settings.get(&setting);
                let mut value = shown.clone();
                value.stepped(&setting, by);
                if value != shown {
                    settings.set(&setting, value);
                }
            }
        }
    )+};
}
rows!(Own At);

/// "On" or "Off".
fn on_or_off(on: bool) -> &'static str {
    if on { tr("On") } else { tr("Off") }
}

impl Shown for bool {
    fn in_words(&self, _: &Setting<Self>) -> String {
        on_or_off(*self).into()
    }
    fn every(_: &Setting<Self>) -> Vec<(String, &'static str)> {
        Vec::new()
    }
    fn draw(&mut self, ui: &mut Ui, setting: &Setting<Self>) -> Response {
        tick(ui, self, tr(setting.name))
    }
    fn stepped(&mut self, _: &Setting<Self>, by: i32) {
        *self = by > 0;
    }
}

/// A box to tick, called `name`: filled when it is ticked, outlined when
/// it isn't, to be seen on the window's grey.
pub(super) fn tick(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let accent = theme::accent(ui.ctx()).colors();
    let widgets = &mut ui.visuals_mut().widgets;
    if *on {
        // Filled, so a ticked box is told at a glance, and by its tick.
        let fill = theme::behind_white(accent.fill);
        for look in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            look.bg_fill = fill;
            look.bg_stroke = Stroke::new(1.0, accent.light);
            look.fg_stroke = Stroke::new(2.0, Color32::WHITE);
        }
    } else {
        widgets.inactive.bg_stroke = Stroke::new(1.0, theme::OUTLINE);
    }
    // (At least 24 points to click, either way.)
    ui.spacing_mut().interact_size.y = TARGET;
    let response = ui.checkbox(on, "");
    let on = *on;
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), on, name));
    response
}

impl Shown for [u8; 3] {
    fn in_words(&self, _: &Setting<Self>) -> String {
        let [r, g, b] = self;
        format!("#{r:02x}{g:02x}{b:02x}")
    }
    fn every(_: &Setting<Self>) -> Vec<(String, &'static str)> {
        Vec::new()
    }
    fn draw(&mut self, ui: &mut Ui, setting: &Setting<Self>) -> Response {
        ui.spacing_mut().interact_size = vec2(44.0, TARGET);
        let response = crate::number_field::colour_button(ui, self);
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::ColorButton, ui.is_enabled(), tr(setting.name))
        });
        response
    }
    fn stepped(&mut self, _: &Setting<Self>, _: i32) {}
}

/// A number's name, range, slider, unit and way of taking effect, whatever
/// its type.
struct Numbers {
    name: &'static str,
    range: (f64, f64),
    slider: (f64, f64, f64),
    whole: bool,
    unit: Unit,
    when_let_go: bool,
}

impl Numbers {
    fn of<T>(setting: &Setting<T>, whole: bool) -> Self {
        let range = setting.range.unwrap_or((0.0, 100.0));
        Self {
            name: setting.name,
            range,
            slider: setting.slider.unwrap_or((range.0, range.1, 1.0)),
            whole,
            unit: setting.unit,
            when_let_go: setting.when_let_go,
        }
    }

    /// `value` with its unit, as it is shown.
    fn in_words(&self, value: f64) -> String {
        /// Without zeros at its end.
        fn short(value: f64) -> String {
            let text = format!("{value:.2}");
            let text = text.trim_end_matches('0').trim_end_matches('.');
            if text == "-0" {
                "0".into()
            } else {
                text.into()
            }
        }
        match self.unit {
            Unit::None => short(value),
            Unit::Sign(sign) => format!("{}{}", short(value), tr(sign)),
            Unit::Share => format!("{}%", short((value * 100.0 * 10.0).round() / 10.0)),
            Unit::Seconds => {
                let n = value.max(0.0) as u32;
                if n >= 60 && n.is_multiple_of(60) {
                    crate::trf!("{} min", n / 60)
                } else {
                    crate::trf!("{} s", n)
                }
            }
        }
    }

    /// The step of the slider nearest `value`.
    fn on_step(&self, value: f64) -> f64 {
        let (least, most, step) = self.slider;
        let near = least + ((value - least) / step).round() * step;
        ((near * 1e4).round() / 1e4).clamp(least, most)
    }

    /// `value` on the next step of the slider, `by` steps on. One already
    /// beyond the slider's ends is stepped back from, never jumped.
    fn stepped(&self, value: f64, by: i32) -> f64 {
        let (least, most, step) = self.slider;
        let steps = (value - least) / step;
        let next = if by > 0 {
            (steps + 1e-6).floor() + f64::from(by)
        } else {
            (steps - 1e-6).ceil() + f64::from(by)
        };
        let to = least + next * step;
        // (Two decimals and a bit: a tenth added ten times is one.)
        let to = (to * 1e4).round() / 1e4;
        if by > 0 {
            to.min(most.max(value))
        } else {
            to.max(least.min(value))
        }
    }

    /// The slider and its number; what is given back is the slider.
    fn draw(&self, ui: &mut Ui, value: &mut f64) -> Response {
        let held = ui.id().with(("a number, dragged", self.name));
        let waiting = ui.data(|d| d.get_temp::<f64>(held));
        let mut shown = waiting.unwrap_or(*value);
        let (least, most, step) = self.slider;
        let from = shown.clamp(least, most);
        let mut on_slider = from;
        ui.spacing_mut().slider_width = SLIDER_WIDTH.min((ui.available_width() - 90.0).max(60.0));
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.spacing_mut().interact_size.y = TARGET;
        // (The accent's own fill is too near the window's grey.)
        let light = theme::accent(ui.ctx()).colors().light;
        let fill = std::mem::replace(&mut ui.visuals_mut().selection.bg_fill, light);
        let slider = ui.add(
            NumberSlider::new(&mut on_slider, least..=most)
                .without_number()
                .trailing_fill(true),
        );
        ui.visuals_mut().selection.bg_fill = fill;
        // (egui's own steps would move a value between two of them just by
        // being shown.)
        if on_slider != from {
            let near = self.on_step(on_slider);
            let by_mouse = slider.dragged() || slider.is_pointer_button_down_on();
            shown = if by_mouse || near != self.on_step(from) {
                near
            } else {
                // A screen reader's step is a pixel of the slider's.
                self.stepped(shown, if on_slider > from { 1 } else { -1 })
            };
        }
        ui.ctx().accesskit_node_builder(slider.id, |node| {
            node.set_numeric_value_step(step);
        });
        slider.widget_info(|| WidgetInfo::slider(ui.is_enabled(), on_slider, tr(self.name)));
        let share = self.unit == Unit::Share;
        let factor = if share { 100.0 } else { 1.0 };
        let mut typed = shown * factor;
        let mut field = NumberField::new(&mut typed)
            .range(self.range.0 * factor..=self.range.1 * factor)
            .speed(step * factor / 4.0)
            .max_decimals(if self.whole { 0 } else { 2 });
        field = match self.unit {
            Unit::Sign(sign) => field.suffix(tr(sign)),
            Unit::Share => field.suffix("%"),
            Unit::None => field,
            Unit::Seconds => field
                .custom_formatter(|n, _| self.in_words(n))
                .custom_parser(super::parse_seconds),
        };
        ui.spacing_mut().interact_size.x = 64.0;
        let number = ui.add(field);
        number.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::DragValue,
                ui.is_enabled(),
                crate::trf!("{}, typed", tr(self.name)),
            )
        });
        if number.changed() {
            shown = typed / factor;
        }
        if self.whole {
            shown = shown.round();
        }
        if self.when_let_go && (slider.dragged() || number.dragged()) {
            ui.data_mut(|d| d.insert_temp(held, shown));
        } else {
            ui.data_mut(|d| d.remove_temp::<f64>(held));
            if on_slider != from || number.changed() || waiting.is_some() {
                *value = shown;
            }
        }
        slider
    }
}

/// `numbers!(u32: true)`: a type of number, and whether it is whole.
macro_rules! numbers {
    ($($type:ty: $whole:literal;)+) => {$(
        impl Shown for $type {
            fn in_words(&self, setting: &Setting<Self>) -> String {
                Numbers::of(setting, $whole).in_words(tidy(*self as f64))
            }
            fn every(setting: &Setting<Self>) -> Vec<(String, &'static str)> {
                let numbers = Numbers::of(setting, $whole);
                let (least, most) = numbers.range;
                vec![(
                    crate::trf!("{} to {}", numbers.in_words(least), numbers.in_words(most)),
                    "",
                )]
            }
            fn draw(&mut self, ui: &mut Ui, setting: &Setting<Self>) -> Response {
                let before = tidy(*self as f64);
                let mut value = before;
                let response = Numbers::of(setting, $whole).draw(ui, &mut value);
                if value != before {
                    *self = value as $type;
                }
                response
            }
            fn stepped(&mut self, setting: &Setting<Self>, by: i32) {
                *self = Numbers::of(setting, $whole).stepped(tidy(*self as f64), by) as $type;
            }
        }
    )+};
}
numbers! {
    u32: true;
    f32: false;
}

/// A number from a shorter type without what it picked up on the way: 0.1
/// is 0.1, not 0.10000000149.
fn tidy(value: f64) -> f64 {
    (value * 1e5).round() / 1e5
}

impl<T: Choice> Shown for T {
    fn in_words(&self, _: &Setting<Self>) -> String {
        self.name().into()
    }
    fn every(_: &Setting<Self>) -> Vec<(String, &'static str)> {
        let all = T::all().iter();
        all.map(|c| (c.name().to_string(), c.help())).collect()
    }
    fn draw(&mut self, ui: &mut Ui, setting: &Setting<Self>) -> Response {
        let label = tr(setting.name);
        if self.swatch().is_some() {
            return swatches(ui, self, label);
        }
        let font = egui::FontId::proportional(12.5);
        let width: f32 = T::all()
            .iter()
            .map(|c| {
                let text = c.name().to_string();
                let laid = ui.painter().layout_no_wrap(text, font.clone(), theme::TEXT);
                laid.size().x + 26.0
            })
            .sum();
        if T::all().len() <= SIDE_BY_SIDE && width + 6.0 <= ui.available_width() {
            return dialog::choice_box(ui, self, label, |c| (c.name(), c.help()));
        }
        list(ui, self, label)
    }
    fn stepped(&mut self, _: &Setting<Self>, by: i32) {
        let all = T::all();
        let now = all.iter().position(|c| c == self).unwrap_or(0) as i32;
        let next = (now + by.signum()).clamp(0, all.len() as i32 - 1);
        *self = all[next as usize];
    }
}

/// Every choice in a list that opens.
fn list<T: Choice>(ui: &mut Ui, value: &mut T, label: &str) -> Response {
    let chosen = *value;
    let width = LIST_WIDTH.min(ui.available_width());
    let response = dialog::drop_down(ui, label, chosen.name(), "", width, |ui| {
        for choice in T::all() {
            let entry = dialog::drop_down_entry(ui, *choice == chosen, choice.name(), "");
            let entry = if choice.help().is_empty() {
                entry
            } else {
                entry.on_hover_text(choice.help())
            };
            if entry.clicked() {
                *value = *choice;
                ui.close();
            }
        }
    });
    if chosen.help().is_empty() {
        response
    } else {
        response.on_hover_text(chosen.help())
    }
}

/// Every choice as its colour, the chosen one framed.
fn swatches<T: Choice>(ui: &mut Ui, value: &mut T, label: &str) -> Response {
    let chosen = *value;
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        for choice in T::all() {
            let sense = if ui.is_enabled() {
                Sense::CLICK
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(vec2(26.0, TARGET), sense);
            let name = choice.name();
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, *choice == chosen, name)
            });
            let fill = choice.swatch().unwrap_or(Color32::TRANSPARENT);
            let rect = rect.shrink2(vec2(0.0, 2.0));
            ui.painter().rect_filled(rect.shrink(1.0), 4.0, fill);
            if *choice == chosen {
                let frame = Stroke::new(1.5, theme::TEXT_STRONG);
                ui.painter()
                    .rect_stroke(rect.expand(1.5), 6.0, frame, StrokeKind::Middle);
            } else {
                let color = if response.hovered() {
                    theme::TEXT_WEAK
                } else {
                    theme::OUTLINE
                };
                ui.painter()
                    .rect_stroke(rect, 4.0, Stroke::new(1.0, color), StrokeKind::Inside);
            }
            if response.on_hover_text(name).clicked() {
                *value = *choice;
            }
        }
        // By its name too: not everyone tells the colours apart.
        let name = RichText::new(chosen.name()).font(dialog::help_font());
        ui.add(egui::Label::new(name.color(theme::TEXT_WEAK)).truncate());
    });
    dialog::keyboard_stop(ui, row.response.rect, label, chosen.name())
}
